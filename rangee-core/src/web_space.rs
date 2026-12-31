//! The web space a hosting company gives, as a place for shared albums: files
//! go there by SFTP, or by FTP on a protected line or in clear, and are seen
//! through the website of the user.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{Read, SeekFrom, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{
    HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key,
};
use russh_sftp::client::SftpSession;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::fs::File as SftpFile;
use russh_sftp::protocol::{OpenFlags, StatusCode};
use suppaftp::list::ListParser;
use suppaftp::rustls::{ClientConfig, RootCertStore, crypto};
use suppaftp::types::FileType;
use suppaftp::{FtpError, RustlsConnector, RustlsFtpStream, Status, TlsStream, TransferStream};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::runtime::Runtime;

use crate::backup::{FILES, LISTS};
use crate::hash::to_hex;
use crate::link::{Host, is_ours};
use crate::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// How long an answer, or the sending of one file, may take.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// What a file is called until all of it is there.
pub(crate) const PART: &str = ".part";
const PAGE: &str = "index.html";
/// The most that is read of a page of the website.
const LARGEST_PAGE: u64 = 1024 * 1024;

/// How files go to the web space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Sftp,
    /// FTP on a line protected as that of a website.
    Ftps,
    /// FTP in clear: whoever is on the way can read the password and the
    /// files. Some servers know no other.
    Ftp,
}

impl Way {
    pub const ALL: [Way; 3] = [Way::Sftp, Way::Ftps, Way::Ftp];

    pub fn code(self) -> &'static str {
        match self {
            Way::Sftp => "sftp",
            Way::Ftps => "ftps",
            Way::Ftp => "ftp",
        }
    }

    pub fn parse(code: &str) -> Option<Way> {
        Way::ALL.into_iter().find(|way| way.code() == code)
    }

    /// The port servers usually answer on.
    pub fn port(self) -> u16 {
        match self {
            Way::Sftp => 22,
            Way::Ftps | Way::Ftp => 21,
        }
    }
}

/// What the user is given by the hosting company, and where albums go.
#[derive(Clone)]
pub struct WebAccess {
    pub way: Way,
    /// Its name, with a port when it is not the usual one.
    pub server: String,
    pub user: String,
    /// The password of the user, or else what opens `key_file`; empty for a
    /// key that needs nothing.
    pub password: String,
    /// The private SSH key to sign in with in place of the password, for
    /// SFTP.
    pub key_file: Option<PathBuf>,
    /// The folder of the shared albums, from the one the server opens on.
    pub folder: String,
    /// The address that shows this folder, such as
    /// `https://photos.example.org`.
    pub site: String,
    /// The fingerprint of the server the user accepted, for SFTP: another
    /// server that answers in its place gets no password.
    pub server_key: Option<String>,
}

/// Why something was not done.
enum Failed {
    /// There is no such file, nor folder.
    Missing,
    Refused(String),
    /// The line is cut: another one may do.
    Lost(String),
}

type Done<T> = std::result::Result<T, Failed>;

/// Why a web space is not used, for the user to put it right.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0:?} is no address of a website")]
    NoSite(String),
    #[error("{0:?} is no name of a server")]
    NoServer(String),
    #[error("{0:?} is no folder of the web space")]
    NoFolder(String),
    #[error("the server was not accepted yet")]
    NotAccepted,
    /// With the key it shows now.
    #[error("another server may be answering: its key is now {0}")]
    OtherServer(String),
    #[error("the server refuses the user or the password")]
    WrongPassword,
    #[error("the server refuses the user or the key")]
    WrongKey,
    #[error("the key is protected by another passphrase")]
    KeyLocked,
    /// With its path, and why.
    #[error("{0} holds no key that can be used: {1}")]
    NoKey(String, String),
    #[error("no room is left on the server")]
    Full,
    #[error("the page is there, but others cannot open it")]
    Closed,
    /// With the address of the website.
    #[error("the files go to the server, but {0} does not show them")]
    NotShown(String),
    /// With what the server says.
    #[error("{0}")]
    Other(String),
}

fn refused(reason: impl Into<String>) -> Error {
    Error::WebSpace(Refusal::Other(reason.into()))
}

fn unreachable(error: impl ToString) -> Error {
    Error::Unreachable(error.to_string())
}

/// Notes the key of the server, and goes on only with the one expected.
struct Expects {
    key: Option<String>,
    seen: std::sync::mpsc::Sender<String>,
}

impl client::Handler for Expects {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, russh::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Ok(false);
        };
        let seen = key.fingerprint(HashAlg::Sha256).to_string();
        let same = self.key.as_ref() == Some(&seen);
        // Nobody listens when only the connection matters.
        let _ = self.seen.send(seen);
        Ok(same)
    }
}

/// A file of the server that is open, to be read or written piece by piece.
struct Open<F> {
    path: String,
    /// Where the next piece starts.
    at: u64,
    file: F,
}

/// Hands over the open file when it is the one to go on with; another one is
/// closed.
fn to_go_on<F>(open: &mut Option<Open<F>>, path: &str, at: u64) -> Option<Open<F>> {
    open.take()
        .filter(|open| (open.path.as_str(), open.at) == (path, at))
}

/// A file on its way by FTP. The server says whether all is well only once
/// it is finished.
trait Transfer: Read + Write {
    fn finish(self: Box<Self>) -> std::result::Result<(), FtpError>;
}

impl<T: TlsStream> Transfer for TransferStream<T> {
    fn finish(self: Box<Self>) -> std::result::Result<(), FtpError> {
        TransferStream::finish(*self)
    }
}

/// An open line to the server.
enum Line {
    Sftp {
        open: Option<Open<Box<SftpFile>>>,
        runtime: Runtime,
        /// The line lives as long as this does.
        _session: Box<Handle<Expects>>,
        files: SftpSession,
    },
    Ftp {
        open: Option<Open<Box<dyn Transfer>>>,
        /// The folder the server opens on.
        home: String,
        files: RustlsFtpStream,
    },
}

fn of_sftp(error: SftpError) -> Failed {
    match error {
        SftpError::Status(status) => match status.status_code {
            StatusCode::NoSuchFile => Failed::Missing,
            StatusCode::NoConnection | StatusCode::ConnectionLost => {
                Failed::Lost(status.error_message)
            }
            code => Failed::Refused(format!("{code}: {}", status.error_message)),
        },
        other => Failed::Lost(other.to_string()),
    }
}

/// What went wrong with an open file: what a server says of it comes as bare
/// words, unlike a line that is cut.
fn of_file(error: std::io::Error) -> SftpError {
    match error.downcast::<SftpError>() {
        Ok(error) => error,
        Err(said) => SftpError::Status(russh_sftp::protocol::Status {
            id: 0,
            status_code: StatusCode::Failure,
            error_message: said.to_string(),
            language_tag: String::new(),
        }),
    }
}

fn of_ftp(error: FtpError) -> Failed {
    match error {
        FtpError::UnexpectedResponse(answer) if answer.status == Status::NotAvailable => {
            Failed::Lost(answer.to_string())
        }
        FtpError::UnexpectedResponse(answer) if answer.status == Status::FileUnavailable => {
            Failed::Missing
        }
        FtpError::UnexpectedResponse(answer) => Failed::Refused(answer.to_string()),
        other => Failed::Lost(other.to_string()),
    }
}

/// Goes on when there is nothing to do.
fn unless_missing(done: Done<()>) -> Done<()> {
    match done {
        Err(Failed::Missing) => Ok(()),
        done => done,
    }
}

/// The lines a server lists a folder in, in one way or another.
fn listed_in(
    files: &mut RustlsFtpStream,
    home: &str,
    folder: &str,
    list: impl Fn(&mut RustlsFtpStream) -> std::result::Result<Vec<String>, FtpError>,
) -> Done<Vec<String>> {
    // Servers list an empty folder and one that is not there in the same
    // words, but only go into one that is there.
    files.cwd(folder).map_err(of_ftp)?;
    let listed = list(files).map_err(of_ftp);
    files.cwd(home).map_err(of_ftp)?;
    match listed {
        Err(Failed::Missing) => Ok(Vec::new()),
        listed => listed,
    }
}

impl Line {
    fn within<T>(
        runtime: &Runtime,
        act: impl Future<Output = std::result::Result<T, SftpError>>,
    ) -> Done<T> {
        let act = async { tokio::time::timeout(ANSWER_TIMEOUT, act).await };
        match runtime.block_on(act) {
            Ok(done) => done.map_err(of_sftp),
            Err(_) => Err(Failed::Lost("it does not answer".to_string())),
        }
    }

    /// The names of what a folder holds.
    fn list(&mut self, folder: &str) -> Done<Vec<String>> {
        match self {
            Line::Sftp { runtime, files, .. } => {
                let held = Line::within(runtime, files.read_dir(folder))?;
                Ok(held.map(|entry| entry.file_name().to_string()).collect())
            }
            Line::Ftp { home, files, .. } => {
                let listed = listed_in(files, home, folder, |files| files.nlst(None))?;
                Ok(listed
                    .iter()
                    .filter_map(|name| name.trim_end().rsplit('/').next())
                    .filter(|name| !matches!(*name, "" | "." | ".."))
                    .map(str::to_string)
                    .collect())
            }
        }
    }

    /// What a folder holds, with how many bytes each file takes; `None` for
    /// a folder.
    fn weigh(&mut self, folder: &str) -> Done<Vec<(String, Option<u64>)>> {
        match self {
            Line::Sftp { runtime, files, .. } => {
                let folder = if folder.is_empty() { "." } else { folder };
                let held = Line::within(runtime, files.read_dir(folder))?;
                Ok(held
                    .map(|entry| {
                        let about = entry.metadata();
                        let size = (!about.is_dir()).then(|| about.size.unwrap_or(0));
                        (entry.file_name().to_string(), size)
                    })
                    .collect())
            }
            Line::Ftp { home, files, .. } => {
                let folder = if folder.is_empty() {
                    home.as_str()
                } else {
                    folder
                };
                let listed = listed_in(files, home, folder, |files| files.list(None))?;
                let told = listed.iter().map(|line| line.trim_end());
                // Many begin with how many blocks are taken in all.
                told.filter(|line| !line.is_empty() && !line.starts_with("total "))
                    .map(|line| {
                        let file = ListParser::parse_posix(line)
                            .or_else(|_| ListParser::parse_dos(line))
                            .map_err(|error| Failed::Refused(format!("{line}: {error}")))?;
                        let size = (!file.is_directory()).then_some(file.size() as u64);
                        Ok((file.name().to_string(), size))
                    })
                    .filter(|held| !matches!(held, Ok((name, _)) if name == "." || name == ".."))
                    .collect()
            }
        }
    }

    fn make_folder(&mut self, folder: &str) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => Line::within(runtime, files.create_dir(folder)),
            Line::Ftp { files, .. } => files.mkdir(folder).map_err(of_ftp),
        }
    }

    fn write(&mut self, path: &str, body: &[u8]) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => {
                let failed = |error: std::io::Error| SftpError::IO(error.to_string());
                let held = Line::within(runtime, async {
                    let mut file = files.create(path).await?;
                    file.write_all(body).await.map_err(failed)?;
                    file.close().await.map_err(failed)?;
                    files.metadata(path).await
                })?;
                match held.size {
                    Some(size) if size != body.len() as u64 => Err(Failed::Refused(format!(
                        "{path}: only {size} bytes are there"
                    ))),
                    _ => Ok(()),
                }
            }
            Line::Ftp { files, .. } => {
                let mut body = body;
                files.put_file(path, &mut body).map_err(of_ftp)?;
                Ok(())
            }
        }
    }

    /// Reads a piece of a file; one that is not full is the last.
    fn read_at(&mut self, path: &str, at: u64, most: usize) -> Done<Vec<u8>> {
        let mut piece = Vec::new();
        match self {
            Line::Sftp {
                open,
                runtime,
                files,
                ..
            } => {
                let mut going = match to_go_on(open, path, at) {
                    Some(going) => going,
                    None => {
                        let mut file = Box::new(Line::within(runtime, files.open(path))?);
                        Line::within(runtime, async {
                            file.seek(SeekFrom::Start(at)).await.map_err(of_file)
                        })?;
                        let path = path.to_string();
                        Open { path, at, file }
                    }
                };
                Line::within(runtime, async {
                    let mut rest = (&mut going.file).take(most as u64);
                    rest.read_to_end(&mut piece).await.map_err(of_file)
                })?;
                going.at += piece.len() as u64;
                if piece.len() == most {
                    *open = Some(going);
                }
            }
            Line::Ftp { open, files, .. } => {
                let mut going = match to_go_on(open, path, at) {
                    Some(going) => going,
                    None => {
                        files.resume_transfer(at as usize).map_err(of_ftp)?;
                        let file: Box<dyn Transfer> =
                            Box::new(files.retr_as_stream(path).map_err(of_ftp)?);
                        let path = path.to_string();
                        Open { path, at, file }
                    }
                };
                (&mut going.file)
                    .take(most as u64)
                    .read_to_end(&mut piece)
                    .map_err(|error| Failed::Lost(error.to_string()))?;
                going.at += piece.len() as u64;
                if piece.len() == most {
                    *open = Some(going);
                } else {
                    // A line that is cut looks like the end of the file.
                    let ended = going.file.finish();
                    ended.map_err(|error| Failed::Lost(error.to_string()))?;
                }
            }
        }
        Ok(piece)
    }

    /// Writes a piece of a file, which stays open for the next one; the first
    /// replaces what was there.
    fn write_at(&mut self, path: &str, at: u64, piece: &[u8]) -> Done<()> {
        match self {
            Line::Sftp {
                open,
                runtime,
                files,
                ..
            } => {
                let mut going = match to_go_on(open, path, at) {
                    Some(going) => going,
                    None => {
                        let mut how = OpenFlags::CREATE | OpenFlags::WRITE;
                        if at == 0 {
                            how |= OpenFlags::TRUNCATE;
                        }
                        let file = Line::within(runtime, files.open_with_flags(path, how))?;
                        let mut file = Box::new(file);
                        Line::within(runtime, async {
                            file.seek(SeekFrom::Start(at)).await.map_err(of_file)
                        })?;
                        let path = path.to_string();
                        Open { path, at, file }
                    }
                };
                Line::within(runtime, async {
                    going.file.write_all(piece).await.map_err(of_file)
                })?;
                going.at += piece.len() as u64;
                *open = Some(going);
            }
            Line::Ftp { open, files, .. } => {
                let mut going = match to_go_on(open, path, at) {
                    Some(going) => going,
                    None => {
                        files.resume_transfer(at as usize).map_err(of_ftp)?;
                        let file: Box<dyn Transfer> =
                            Box::new(files.put_with_stream(path).map_err(of_ftp)?);
                        let path = path.to_string();
                        Open { path, at, file }
                    }
                };
                let written = going.file.write_all(piece);
                written.map_err(|error| Failed::Lost(error.to_string()))?;
                going.at += piece.len() as u64;
                *open = Some(going);
            }
        }
        Ok(())
    }

    /// Closes the file being written, if there is one.
    fn end_writing(&mut self) -> Done<()> {
        match self {
            Line::Sftp { open, runtime, .. } => match open.take() {
                Some(open) => {
                    Line::within(runtime, async { open.file.close().await.map_err(of_file) })
                }
                None => Ok(()),
            },
            Line::Ftp { open, .. } => match open.take() {
                Some(open) => open.file.finish().map_err(of_ftp),
                None => Ok(()),
            },
        }
    }

    /// Gives a file its name, in place of the one that had it if the server
    /// does that.
    fn rename_over(&mut self, from: &str, to: &str) -> Done<()> {
        if let Line::Sftp { runtime, files, .. } = self
            && Line::within(runtime, files.posix_rename(from, to))?
        {
            return Ok(());
        }
        self.rename_plainly(from, to)
    }

    /// Gives a file its name, in place of the one that had it.
    fn rename(&mut self, from: &str, to: &str) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => {
                if Line::within(runtime, files.posix_rename(from, to))? {
                    return Ok(());
                }
                unless_missing(Line::within(runtime, files.remove_file(to)))?;
                Line::within(runtime, files.rename(from, to))
            }
            Line::Ftp { files, .. } => match files.rename(from, to).map_err(of_ftp) {
                Err(Failed::Refused(_) | Failed::Missing) => {
                    files.rm(to).map_err(of_ftp)?;
                    files.rename(from, to).map_err(of_ftp)
                }
                done => done,
            },
        }
    }

    /// Gives a file or a folder another name, which nothing has.
    fn rename_plainly(&mut self, from: &str, to: &str) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => Line::within(runtime, files.rename(from, to)),
            Line::Ftp { files, .. } => files.rename(from, to).map_err(of_ftp),
        }
    }

    /// How many bytes can still be written in a folder, where servers tell.
    fn space_left(&mut self, folder: &str) -> Done<Option<u64>> {
        match self {
            Line::Sftp { runtime, files, .. } => {
                let folder = if folder.is_empty() { "." } else { folder };
                let told = match Line::within(runtime, files.fs_info(folder)) {
                    // Sharing does without.
                    Err(Failed::Refused(_)) => None,
                    told => told?,
                };
                Ok(told.map(|told| {
                    // Older servers fill in only one of the two sizes.
                    let block = match told.fragment_size {
                        0 => told.block_size,
                        size => size,
                    };
                    told.blocks_avail.saturating_mul(block)
                }))
            }
            Line::Ftp { files, .. } => {
                let untold = |error: FtpError| match error {
                    FtpError::UnexpectedResponse(_) | FtpError::BadResponse => Ok(None),
                    error => Err(of_ftp(error)),
                };
                match files.feat() {
                    Ok(known) if known.contains_key("AVBL") => {}
                    Ok(_) => return Ok(None),
                    Err(error) => return untold(error),
                }
                match files.custom_command(format!("AVBL {folder}").trim_end(), &[Status::File]) {
                    Ok(answer) => Ok(String::from_utf8_lossy(&answer.body)
                        .split_whitespace()
                        .nth(1)
                        .and_then(|bytes| bytes.parse().ok())),
                    Err(error) => untold(error),
                }
            }
        }
    }

    fn remove(&mut self, path: &str) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => Line::within(runtime, files.remove_file(path)),
            Line::Ftp { files, .. } => files.rm(path).map_err(of_ftp),
        }
    }

    fn remove_folder(&mut self, folder: &str) -> Done<()> {
        match self {
            Line::Sftp { runtime, files, .. } => Line::within(runtime, files.remove_dir(folder)),
            Line::Ftp { files, .. } => files.rmdir(folder).map_err(of_ftp),
        }
    }
}

/// The web space, reached when it is first needed.
pub struct WebSpace {
    access: WebAccess,
    trusted: Arc<ClientConfig>,
    agent: ureq::Agent,
    line: RefCell<Option<Line>>,
    /// The folders known to be there.
    folders: RefCell<HashSet<String>>,
}

/// The addresses protected lines may be answered from: those browsers trust.
fn usual_roots() -> RootCertStore {
    RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    }
}

fn trusting(roots: RootCertStore) -> Arc<ClientConfig> {
    let provider = Arc::new(crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the usual versions are known")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
}

impl WebSpace {
    pub fn new(access: &WebAccess) -> Result<WebSpace> {
        WebSpace::trusting(access, usual_roots())
    }

    /// The server alone, to sign in there: nothing of a website is needed.
    pub fn server_only(access: &WebAccess) -> Result<WebSpace> {
        WebSpace::shown_by(String::new(), access, usual_roots())
    }

    fn trusting(access: &WebAccess, roots: RootCertStore) -> Result<WebSpace> {
        let site = access.site.trim().trim_end_matches('/');
        let site = match site.split_once("://") {
            _ if site.is_empty() => return Err(Error::WebSpace(Refusal::NoSite(String::new()))),
            Some(("http" | "https", _)) => site.to_string(),
            Some(_) => return Err(Error::WebSpace(Refusal::NoSite(site.to_string()))),
            None => format!("https://{site}"),
        };
        WebSpace::shown_by(site, access, roots)
    }

    fn shown_by(site: String, access: &WebAccess, roots: RootCertStore) -> Result<WebSpace> {
        let server = access.server.trim();
        let server = server
            .split_once("://")
            .map_or(server, |(_, server)| server);
        let server = server.trim_end_matches('/').to_string();
        if server.is_empty() {
            return Err(Error::WebSpace(Refusal::NoServer(server)));
        }
        let folder = access.folder.trim().trim_end_matches('/');
        if folder.split('/').any(|part| part == "..") {
            return Err(Error::WebSpace(Refusal::NoFolder(folder.to_string())));
        }
        Ok(WebSpace {
            access: WebAccess {
                server,
                user: access.user.trim().to_string(),
                folder: folder.to_string(),
                site,
                ..access.clone()
            },
            trusted: trusting(roots),
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(CONNECT_TIMEOUT * 2))
                .http_status_as_error(false)
                .build()
                .into(),
            line: RefCell::default(),
            folders: RefCell::default(),
        })
    }

    /// The name of the server, and its port.
    fn server(&self) -> Result<(&str, u16)> {
        let server = self.access.server.as_str();
        match server.rsplit_once(':') {
            None => Ok((server, self.access.way.port())),
            Some((name, port)) => match port.parse() {
                Ok(port) => Ok((name, port)),
                Err(_) => Err(Error::WebSpace(Refusal::NoServer(server.to_string()))),
            },
        }
    }

    /// Reaches an SFTP server; returns its key with the line, which is there
    /// only when that key is the expected one.
    fn reach(&self, runtime: &Runtime) -> Result<(String, Option<Handle<Expects>>)> {
        let (seen, sees) = std::sync::mpsc::channel();
        let expects = Expects {
            key: self.access.server_key.clone(),
            seen,
        };
        let mut config = client::Config::default();
        config.nodelay = true;
        let reached = runtime.block_on(async {
            let reached = client::connect(Arc::new(config), self.server()?, expects);
            match tokio::time::timeout(CONNECT_TIMEOUT, reached).await {
                Ok(reached) => Ok(reached),
                Err(_) => Err(unreachable("it does not answer")),
            }
        })?;
        match (sees.try_recv(), reached) {
            (Ok(key), Ok(session)) => Ok((key, Some(session))),
            (Ok(key), Err(russh::Error::UnknownKey)) => Ok((key, None)),
            (_, Err(error)) => Err(unreachable(error)),
            (Err(_), Ok(_)) => Err(unreachable("it showed no key")),
        }
    }

    /// The fingerprint of an SFTP server, for the user to accept it: no
    /// password is sent. `None` for FTP: certificates tell, or nothing does.
    pub fn server_key(&self) -> Result<Option<String>> {
        match self.access.way {
            Way::Sftp => self.reach(&runtime()?).map(|(key, _)| Some(key)),
            Way::Ftps | Way::Ftp => Ok(None),
        }
    }

    fn connect(&self) -> Result<Line> {
        match self.access.way {
            Way::Sftp => self.connect_sftp(),
            Way::Ftps => self.connect_ftp(true),
            Way::Ftp => self.connect_ftp(false),
        }
    }

    fn connect_sftp(&self) -> Result<Line> {
        let own_key = match &self.access.key_file {
            Some(file) => Some(Arc::new(private_key(file, &self.access.password)?)),
            None => None,
        };
        let refusal = match own_key {
            Some(_) => Refusal::WrongKey,
            None => Refusal::WrongPassword,
        };
        let runtime = runtime()?;
        let (key, session) = self.reach(&runtime)?;
        let Some(mut session) = session else {
            return Err(Error::WebSpace(match self.access.server_key {
                None => Refusal::NotAccepted,
                Some(_) => Refusal::OtherServer(key),
            }));
        };
        let (user, password) = (&self.access.user, &self.access.password);
        let opened = runtime.block_on(async {
            tokio::time::timeout(CONNECT_TIMEOUT, async {
                let signed_in = match own_key {
                    Some(key) => signed_in_with_key(&mut session, user, key).await?,
                    None => signed_in(&mut session, user, password).await?,
                };
                if !signed_in {
                    return Ok(None);
                }
                let channel = session.channel_open_session().await?;
                channel.request_subsystem(true, "sftp").await?;
                Ok::<_, russh::Error>(Some(SftpSession::new(channel.into_stream()).await))
            })
            .await
        });
        match opened {
            Err(_) => Err(unreachable("it does not answer")),
            Ok(Err(error)) => Err(unreachable(error)),
            Ok(Ok(None)) => Err(Error::WebSpace(refusal)),
            Ok(Ok(Some(Err(error)))) => Err(unreachable(error)),
            Ok(Ok(Some(Ok(files)))) => {
                files.set_timeout(ANSWER_TIMEOUT.as_secs());
                Ok(Line::Sftp {
                    open: None,
                    runtime,
                    _session: Box::new(session),
                    files,
                })
            }
        }
    }

    fn connect_ftp(&self, protected: bool) -> Result<Line> {
        let (name, port) = self.server()?;
        let mut last = unreachable("it has no address");
        for address in (name, port).to_socket_addrs().map_err(unreachable)? {
            let stream = match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                Ok(stream) => stream,
                Err(error) => {
                    last = unreachable(error);
                    continue;
                }
            };
            stream
                .set_read_timeout(Some(ANSWER_TIMEOUT))
                .and_then(|()| stream.set_write_timeout(Some(ANSWER_TIMEOUT)))
                .map_err(unreachable)?;
            let mut files = RustlsFtpStream::connect_with_stream(stream).map_err(unreachable)?;
            if protected {
                let connector = RustlsConnector::from(self.trusted.clone());
                files = files.into_secure(connector, name).map_err(unreachable)?;
            }
            // Behind a router, a server may tell an address of its own.
            files.set_passive_nat_workaround(true);
            files
                .login(self.access.user.as_str(), self.access.password.as_str())
                .map_err(|error| match of_ftp(error) {
                    Failed::Lost(reason) => unreachable(reason),
                    _ => Error::WebSpace(Refusal::WrongPassword),
                })?;
            files.transfer_type(FileType::Binary).map_err(unreachable)?;
            let home = files.pwd().map_err(unreachable)?;
            return Ok(Line::Ftp {
                open: None,
                home,
                files,
            });
        }
        Err(last)
    }

    /// Does something on the server; once more on a new line when the line is
    /// lost, as servers hang up on who is quiet for a while.
    fn on_line<T>(&self, act: impl Fn(&mut Line) -> Done<T>) -> Result<Option<T>> {
        let mut held = self.line.borrow_mut();
        let mut again = held.is_some();
        loop {
            let mut line = match held.take() {
                Some(line) => line,
                None => self.connect()?,
            };
            let failed = match act(&mut line) {
                Err(Failed::Lost(reason)) => reason,
                done => {
                    *held = Some(line);
                    return match done {
                        Ok(done) => Ok(Some(done)),
                        Err(Failed::Refused(reason)) => Err(refused(reason)),
                        Err(_) => Ok(None),
                    };
                }
            };
            if !again {
                return Err(unreachable(failed));
            }
            again = false;
        }
    }

    /// The place of something of the shared albums on the server.
    fn path(&self, key: &str) -> String {
        match self.access.folder.as_str() {
            "" => key.to_string(),
            folder => format!("{folder}/{key}"),
        }
    }

    /// Makes the folder of a file, and those it is in.
    fn make_folders(&self, path: &str) -> Result<()> {
        let ends = path.match_indices('/').map(|(at, _)| at);
        for end in ends.filter(|at| *at > 0) {
            let folder = &path[..end];
            if self.folders.borrow().contains(folder) {
                continue;
            }
            // Most are there, which servers refuse in many words: writing
            // the file tells whether they are.
            self.on_line(|line| match line.make_folder(folder) {
                Err(Failed::Lost(reason)) => Err(Failed::Lost(reason)),
                _ => Ok(()),
            })?;
            self.folders.borrow_mut().insert(folder.to_string());
        }
        Ok(())
    }

    /// What the website shows at an address, when it shows something.
    fn shown_at(&self, address: &str) -> Result<Option<String>> {
        let mut answer = self.agent.get(address).call().map_err(unreachable)?;
        if !answer.status().is_success() {
            return Ok(None);
        }
        let read = answer.body_mut().with_config().limit(LARGEST_PAGE);
        Ok(read.read_to_string().ok())
    }

    /// How many bytes rangée put there itself: the albums shared from this
    /// folder, and the backups in the others. The rest of a website is not
    /// looked at.
    pub fn taken(&self, backups: &[String]) -> Result<u64> {
        let held_in = |folder: &str| -> Result<Vec<(String, Option<u64>)>> {
            Ok(self.on_line(|line| line.weigh(folder))?.unwrap_or_default())
        };
        let within = |folder: &str, name: &str| match folder.trim_end_matches('/') {
            "" => name.to_string(),
            folder => format!("{folder}/{name}"),
        };
        let shared = self.access.folder.as_str();
        let mut taken = 0;
        for (name, size) in held_in(shared)? {
            if size.is_none() {
                let album = held_in(&within(shared, &name))?;
                let ours = album.iter().filter(|(name, _)| is_ours(name));
                taken += ours.filter_map(|(_, size)| *size).sum::<u64>();
            }
        }
        for backup in backups {
            for folder in [FILES, LISTS] {
                let mut folders = vec![within(backup, folder.trim_end_matches('/'))];
                while let Some(folder) = folders.pop() {
                    for (name, size) in held_in(&folder)? {
                        match size {
                            Some(size) => taken += size,
                            None => folders.push(within(&folder, &name)),
                        }
                    }
                }
            }
        }
        Ok(taken)
    }

    /// How many bytes the server says can still be written, if it does. It
    /// may be what is left of a disk shared with others, whatever the user
    /// is allowed: it only tells when a server is full.
    fn space_left(&self) -> Result<Option<u64>> {
        let folder = self.access.folder.as_str();
        match self.on_line(|line| line.space_left(folder))?.flatten() {
            // The folder is made by the first album.
            None => Ok(self.on_line(|line| line.space_left(""))?.flatten()),
            left => Ok(left),
        }
    }

    /// Whether the server takes the user and the password. Nothing is written
    /// there.
    pub fn sign_in(&self) -> Result<()> {
        let line = self.connect()?;
        self.line.replace(Some(line));
        Ok(())
    }

    /// Puts a small page there, looks at it through the website, and takes it
    /// away: tells whether albums can be shared so.
    pub fn check(&self) -> Result<()> {
        let mut drawn = [0; 16];
        getrandom::fill(&mut drawn).map_err(|error| refused(error.to_string()))?;
        let word = to_hex(&drawn);
        let folder = format!("rangee-{word}");
        let key = format!("{folder}/{PAGE}");
        let shown = self
            .put(&key, word.as_bytes(), "", "")
            .and_then(|()| self.shown_at(&self.address_of(&key)));
        self.delete(&key)?;
        self.drop_folder(&folder)?;
        match shown? {
            Some(page) if page.trim() == word => Ok(()),
            _ => Err(Error::WebSpace(Refusal::NotShown(self.address_of("")))),
        }
    }
}

fn runtime() -> Result<Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| refused(error.to_string()))
}

/// Reads a private key, with the passphrase that protects it if one does.
fn private_key(file: &Path, passphrase: &str) -> Result<PrivateKey> {
    let useless = |why: String| Error::WebSpace(Refusal::NoKey(file.display().to_string(), why));
    let text = std::fs::read_to_string(file).map_err(|error| useless(error.to_string()))?;
    let bare = match decode_secret_key(&text, None) {
        Ok(key) => return Ok(key),
        Err(error) => error,
    };
    match decode_secret_key(&text, Some(passphrase)) {
        Ok(key) => Ok(key),
        Err(_) if is_protected(&text, &bare) => Err(Error::WebSpace(Refusal::KeyLocked)),
        Err(_) => Err(useless(bare.to_string())),
    }
}

/// Whether a key that cannot be read as it is only lacks its passphrase:
/// not every kind of file has the error say so.
fn is_protected(text: &str, error: &russh::keys::Error) -> bool {
    matches!(error, russh::keys::Error::KeyIsEncrypted)
        || text.contains("BEGIN ENCRYPTED PRIVATE KEY")
        || (text.starts_with("PuTTY-User-Key-File-") && !text.contains("\nEncryption: none"))
}

async fn signed_in_with_key(
    session: &mut Handle<Expects>,
    user: &str,
    key: Arc<PrivateKey>,
) -> std::result::Result<bool, russh::Error> {
    // Only the old RSA keys can be signed with in several ways.
    let hash = match key.algorithm().is_rsa() {
        true => session.best_supported_rsa_hash().await?.flatten(),
        false => None,
    };
    let key = PrivateKeyWithHashAlg::new(key, hash);
    Ok(session.authenticate_publickey(user, key).await?.success())
}

/// Signs in with a password, given at once or as the answer to a question:
/// some servers only ask.
async fn signed_in(
    session: &mut Handle<Expects>,
    user: &str,
    password: &str,
) -> std::result::Result<bool, russh::Error> {
    if session
        .authenticate_password(user, password)
        .await?
        .success()
    {
        return Ok(true);
    }
    let mut answer = session
        .authenticate_keyboard_interactive_start(user, None)
        .await?;
    let mut given = false;
    loop {
        match answer {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. }
                if prompts.is_empty() || (prompts.len() == 1 && !given) =>
            {
                given |= !prompts.is_empty();
                let answers = prompts.iter().map(|_| password.to_string()).collect();
                answer = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await?;
            }
            // Refused, or asked for more than a password.
            _ => return Ok(false),
        }
    }
}

impl Host for WebSpace {
    fn address_of(&self, key: &str) -> String {
        // A website shows the page of a folder at the address of the folder.
        let key = key.strip_suffix(PAGE).unwrap_or(key);
        format!("{}/{key}", self.access.site)
    }

    fn names_in(&self, folder: &str) -> Result<Vec<String>> {
        let listed = self.on_line(|line| line.list(&self.path(folder)))?;
        Ok(listed.unwrap_or_default())
    }

    fn put(&self, key: &str, body: &[u8], _: &str, _: &str) -> Result<()> {
        let path = self.path(key);
        let part = format!("{path}{PART}");
        self.make_folders(&path)?;
        // A file has its name only once it is whole: a line cut on the way
        // leaves nothing that looks like a photo.
        let done = self.on_line(|line| {
            line.write(&part, body)?;
            line.rename(&part, &path)
        })?;
        done.ok_or_else(|| refused(format!("the server does not let {path} be written")))
    }

    fn delete(&self, key: &str) -> Result<()> {
        let path = self.path(key);
        self.on_line(|line| unless_missing(line.remove(&path)))?;
        Ok(())
    }

    /// The folder itself takes the new name, at once and with all it holds.
    fn bring(&self, from: &str, to: &str, _: &[String]) -> Result<()> {
        let (old, new) = (self.path(from), self.path(to));
        self.folders.borrow_mut().remove(&old);
        self.on_line(|line| line.rename_plainly(&old, &new))?
            .ok_or_else(|| refused(format!("the server does not let {old} be renamed")))
    }

    fn drop_folder(&self, folder: &str) -> Result<()> {
        let path = self.path(folder);
        self.folders.borrow_mut().remove(&path);
        // One that holds files of someone else is refused, and stays.
        self.on_line(|line| match line.remove_folder(&path) {
            Err(Failed::Lost(reason)) => Err(Failed::Lost(reason)),
            _ => Ok(()),
        })?;
        Ok(())
    }

    fn is_open(&self, key: &str) -> Result<bool> {
        self.shown_at(&self.address_of(key))
            .map(|page| page.is_some())
    }

    /// Many websites list what a folder without a page holds, and so would
    /// give the links of all the albums: an empty page stops that.
    fn keep_unlisted(&self, folder: &str) -> Result<()> {
        let listed = self.shown_at(&self.address_of(""))?;
        if listed.is_some_and(|page| page.contains(folder)) {
            self.put(PAGE, b"<!doctype html>\n", "", "")?;
        }
        Ok(())
    }
}

mod store;
#[cfg(test)]
mod tests;
