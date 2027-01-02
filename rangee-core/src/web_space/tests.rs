//! Web spaces that are folders of this computer: servers that answer by SFTP
//! and by FTP, protected or not, and a website that shows the folder.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use russh::keys::PublicKey;
use russh::server::{Auth, Msg, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, Disconnect};
use russh_sftp::protocol::{Attrs, Data, ExtendedReply, File, FileAttributes, Name, OpenFlags};
use russh_sftp::protocol::{Handle as FileHandle, Status as Said};
use russh_sftp::protocol::{Packet, Version};
use russh_sftp::protocol::{SftpHandle, SftpString};
use suppaftp::rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use suppaftp::rustls::{ServerConfig, ServerConnection, StreamOwned};

use super::*;
use crate::import::import;
use crate::library_db::{AlbumTarget, Library};
use crate::link::{Chosen, SharedAlbum, With, read, share, stop};
use crate::link_change::{Address, edit, rename};
use crate::scan::scan_card;

mod store;

/// Made for these tests and good for nothing else.
const CERTIFICATE: &[u8] = include_bytes!("stand-in.crt");
const ITS_KEY: &[u8] = include_bytes!("stand-in.key");
const PASSWORD: &str = "sesame";

/// Shows a folder as a website does: the page of a folder, or else the list
/// of what it holds.
fn website(root: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut header = String::new();
            while reader.read_line(&mut header).unwrap() > 2 {
                header.clear();
            }
            let Some(asked) = line.split(' ').nth(1) else {
                continue;
            };
            let path = root.join(asked.trim_start_matches('/'));
            let page = if path.is_dir() {
                fs::read(path.join(PAGE)).ok().or_else(|| {
                    let names = fs::read_dir(&path).unwrap().map(|entry| {
                        let name = entry.unwrap().file_name();
                        format!("<a>{}</a>", name.to_string_lossy())
                    });
                    Some(names.collect::<String>().into_bytes())
                })
            } else {
                fs::read(&path).ok()
            };
            let (status, body) = page.map_or((404, Vec::new()), |page| (200, page));
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status} Said\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    address
}

/// What a stand-in server is, and what it is told to do.
#[derive(Clone)]
struct Server {
    root: PathBuf,
    /// Hangs up in place of doing what is asked, that many questions from
    /// now; 0 for never.
    hang_up_in: Arc<AtomicUsize>,
    /// Asks for the password in place of taking it at once.
    only_asks: Arc<AtomicBool>,
    /// Changes a byte of the next files it receives, that many times.
    damages: Arc<AtomicUsize>,
    /// Has no room left.
    is_full: Arc<AtomicBool>,
    /// The key it lets in.
    knows: Arc<Mutex<Option<PublicKey>>>,
}

/// A line to a visitor by FTP.
enum Spoken {
    Clear(TcpStream),
    Protected(Box<StreamOwned<ServerConnection, TcpStream>>),
}

impl Spoken {
    fn new(stream: TcpStream, config: Option<&Arc<ServerConfig>>) -> Spoken {
        match config {
            None => Spoken::Clear(stream),
            Some(config) => {
                let line = ServerConnection::new(config.clone()).unwrap();
                Spoken::Protected(Box::new(StreamOwned::new(line, stream)))
            }
        }
    }

    fn end(&mut self) {
        if let Spoken::Protected(line) = self {
            line.conn.send_close_notify();
        }
        self.flush().unwrap();
    }
}

impl Read for Spoken {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Spoken::Clear(line) => line.read(into),
            Spoken::Protected(line) => line.read(into),
        }
    }
}

impl Write for Spoken {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        match self {
            Spoken::Clear(line) => line.write(bytes),
            Spoken::Protected(line) => line.write(bytes),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Spoken::Clear(line) => line.flush(),
            Spoken::Protected(line) => line.flush(),
        }
    }
}

impl Server {
    fn new(root: &Path) -> Server {
        Server {
            root: root.to_path_buf(),
            hang_up_in: Arc::default(),
            only_asks: Arc::default(),
            damages: Arc::default(),
            is_full: Arc::default(),
            knows: Arc::default(),
        }
    }

    fn hangs_up(&self) -> bool {
        let left = self.hang_up_in.load(Ordering::SeqCst);
        self.hang_up_in
            .store(left.saturating_sub(1), Ordering::SeqCst);
        left == 1
    }

    /// Writes what was received where it goes in a file.
    fn receive(&self, path: &Path, at: u64, body: &[u8]) -> std::io::Result<()> {
        if self.is_full.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("no room left"));
        }
        let mut body = body.to_vec();
        let damages = self.damages.load(Ordering::SeqCst);
        if damages > 0 && !body.is_empty() {
            self.damages.store(damages - 1, Ordering::SeqCst);
            body[0] ^= 1;
        }
        let mut how = fs::OpenOptions::new();
        let mut file = how.write(true).create(true).truncate(false).open(path)?;
        file.seek(SeekFrom::Start(at))?;
        file.write_all(&body)
    }

    /// The names a folder holds.
    fn names(&self, folder: &str) -> std::io::Result<Vec<String>> {
        fs::read_dir(self.root.join(folder))?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    /// A file as FTP servers list it.
    fn told(&self, folder: &str, name: &str) -> String {
        let about = fs::metadata(self.root.join(folder).join(name)).unwrap();
        let kind = if about.is_dir() { "d" } else { "-" };
        format!(
            "{kind}rw-r--r-- 1 me me {} Dec 31 01:53 {name}\r\n",
            about.len()
        )
    }

    fn start_sftp(&self) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let mut random = [0; 32];
        getrandom::fill(&mut random).unwrap();
        let pair = russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&random);
        let mut config = russh::server::Config::default();
        config.auth_rejection_time = Duration::from_millis(10);
        config.keys = vec![russh::keys::PrivateKey::from(pair)];
        let (config, server) = (Arc::new(config), self.clone());
        std::thread::spawn(move || {
            runtime().unwrap().block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    let (stream, _) = listener.accept().await.unwrap();
                    let session = SshSession {
                        server: server.clone(),
                        channels: HashMap::new(),
                    };
                    let running = russh::server::run_stream(config.clone(), stream, session).await;
                    if let Ok(running) = running {
                        tokio::spawn(running);
                    }
                }
            });
        });
        address
    }

    fn start_ftp(&self, protected: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = self.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (server, stream) = (server.clone(), stream.unwrap());
                std::thread::spawn(move || server.speak_ftp(stream, protected));
            }
        });
        address
    }

    /// Answers a visitor by FTP until they leave, or are left.
    fn speak_ftp(&self, stream: TcpStream, protected: bool) {
        let provider = Arc::new(crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(CERTIFICATE)],
                PrivatePkcs8KeyDer::from(ITS_KEY).into(),
            )
            .unwrap();
        let config = protected.then(|| Arc::new(config));

        let mut stream = stream;
        stream.write_all(b"220 Welcome\r\n").unwrap();
        if protected {
            // In clear, only the wish to be protected is heard.
            let mut asked = Vec::new();
            while !asked.ends_with(b"\n") {
                let mut byte = [0];
                if stream.read(&mut byte).unwrap_or(0) == 0 {
                    return;
                }
                asked.push(byte[0]);
            }
            assert_eq!(asked, b"AUTH TLS\r\n");
            stream.write_all(b"234 Go on\r\n").unwrap();
        }

        let mut line = BufReader::new(Spoken::new(stream, config.as_ref()));
        let mut folder = String::new();
        let mut data: Option<TcpListener> = None;
        let mut from = String::new();
        let mut at = 0;
        loop {
            let mut asked = String::new();
            if line.read_line(&mut asked).unwrap_or(0) == 0 {
                return;
            }
            let (word, of) = asked
                .trim_end()
                .split_once(' ')
                .unwrap_or((asked.trim_end(), ""));
            let path = self.root.join(of.trim_start_matches('/'));
            let done = |done: std::io::Result<()>| match done {
                Ok(()) => "250 Done",
                Err(_) => "550 No",
            };
            if matches!(word, "STOR" | "RETR" | "NLST" | "LIST" | "DELE" | "RNTO")
                && self.hangs_up()
            {
                return;
            }
            let answer = match word {
                "PBSZ" | "PROT" | "TYPE" => "200 Yes".to_string(),
                "USER" => "331 And the password?".to_string(),
                "PASS" if of == PASSWORD => "230 Come in".to_string(),
                "PASS" => "530 No".to_string(),
                "PWD" => "257 \"/\" is here".to_string(),
                "CWD" if path.is_dir() => {
                    folder = of.trim_start_matches('/').to_string();
                    "250 There".to_string()
                }
                "CWD" => "550 No such folder".to_string(),
                "PASV" => {
                    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                    let port = listener.local_addr().unwrap().port();
                    data = Some(listener);
                    // An address of its own, as servers behind a router give.
                    format!("227 At (10,0,0,1,{},{})", port / 256, port % 256)
                }
                "REST" => {
                    at = of.parse().unwrap();
                    "350 From there".to_string()
                }
                "RETR" if !path.is_file() => "550 No".to_string(),
                "STOR" | "RETR" | "NLST" | "LIST" => {
                    line.get_mut().write_all(b"150 Now\r\n").unwrap();
                    let (stream, _) = data.take().unwrap().accept().unwrap();
                    let mut data = Spoken::new(stream, config.as_ref());
                    if word == "STOR" {
                        let mut body = Vec::new();
                        data.read_to_end(&mut body).unwrap();
                        let from = std::mem::take(&mut at);
                        if from == 0 {
                            let _ = fs::write(&path, b"");
                        }
                        match self.receive(&path, from, &body) {
                            Ok(()) => "226 Done".to_string(),
                            Err(error) => format!("452 {error}"),
                        }
                    } else if word == "RETR" {
                        let held = fs::read(&path).unwrap();
                        // The visitor may leave before the end.
                        let sent = data.write_all(&held[std::mem::take(&mut at) as usize..]);
                        if sent.is_ok() {
                            data.end();
                            "226 Done".to_string()
                        } else {
                            "426 You left".to_string()
                        }
                    } else {
                        let names = self.names(&folder).unwrap();
                        let listed: String = match word {
                            "LIST" => std::iter::once("total 8\r\n".to_string())
                                .chain(names.iter().map(|name| self.told(&folder, name)))
                                .collect(),
                            _ => names.iter().map(|n| format!("{n}\r\n")).collect(),
                        };
                        data.write_all(listed.as_bytes()).unwrap();
                        data.end();
                        let empty = names.is_empty();
                        // Some servers say so of an empty folder.
                        if empty { "550 No files" } else { "226 Done" }.to_string()
                    }
                }
                "FEAT" => "211-These:\r\n AVBL\r\n UTF8\r\n211 End".to_string(),
                "AVBL" if self.is_full.load(Ordering::SeqCst) => "213 0".to_string(),
                "AVBL" if path.is_dir() => "213 512000".to_string(),
                "AVBL" => "550 No such folder".to_string(),
                "MKD" if path.exists() => "550 It is there".to_string(),
                "MKD" => done(fs::create_dir(path)).replace("250 Done", "257 \"it\" is made"),
                "DELE" => done(fs::remove_file(path)).to_string(),
                "RMD" => done(fs::remove_dir(path)).to_string(),
                "RNFR" => {
                    from = of.to_string();
                    "350 To what?".to_string()
                }
                "RNTO" if path.exists() => "553 It is there".to_string(),
                "RNTO" => done(fs::rename(
                    self.root.join(from.trim_start_matches('/')),
                    path,
                ))
                .to_string(),
                _ => "502 Unknown".to_string(),
            };
            line.get_mut()
                .write_all(format!("{answer}\r\n").as_bytes())
                .unwrap();
            line.get_mut().flush().unwrap();
        }
    }
}

struct SshSession {
    server: Server,
    channels: HashMap<ChannelId, Channel<Msg>>,
}

impl russh::server::Handler for SshSession {
    type Error = russh::Error;

    async fn auth_password(
        &mut self,
        _user: &str,
        password: &str,
    ) -> std::result::Result<Auth, russh::Error> {
        let asks = self.server.only_asks.load(Ordering::SeqCst);
        Ok(match password == PASSWORD && !asks {
            true => Auth::Accept,
            false => Auth::reject(),
        })
    }

    async fn auth_publickey(
        &mut self,
        _user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> std::result::Result<Auth, russh::Error> {
        let knows = self.server.knows.lock().unwrap();
        Ok(match &*knows {
            Some(known) if known.key_data() == key.public_key.key_data() => Auth::Accept,
            _ => Auth::reject(),
        })
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        _user: &str,
        _ways: &str,
        response: Option<russh::server::Response<'a>>,
    ) -> std::result::Result<Auth, russh::Error> {
        let Some(mut answers) = response else {
            return Ok(Auth::Partial {
                name: "".into(),
                instructions: "".into(),
                prompts: vec![("Password: ".into(), false)].into(),
            });
        };
        let right = answers
            .next()
            .is_some_and(|answer| *answer == *PASSWORD.as_bytes());
        Ok(
            match right && self.server.only_asks.load(Ordering::SeqCst) {
                true => Auth::Accept,
                false => Auth::reject(),
            },
        )
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: russh::server::ChannelOpenHandle,
        _session: &mut Session,
    ) -> std::result::Result<(), russh::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> std::result::Result<(), russh::Error> {
        assert_eq!(name, "sftp");
        let channel = self.channels.remove(&id).unwrap();
        session.channel_success(id)?;
        let files = Files {
            server: self.server.clone(),
            line: session.handle(),
            listed: HashMap::new(),
        };
        russh_sftp::server::run(channel.into_stream(), files).await;
        Ok(())
    }
}

/// What the SFTP stand-in does with the files of the folder.
struct Files {
    server: Server,
    line: russh::server::Handle,
    listed: HashMap<String, Vec<String>>,
}

impl Files {
    async fn told(
        &self,
        id: u32,
        done: std::io::Result<()>,
    ) -> std::result::Result<Said, StatusCode> {
        if self.server.hangs_up() {
            let bye = String::new();
            let _ = self
                .line
                .disconnect(Disconnect::ByApplication, bye.clone(), bye)
                .await;
            return std::future::pending().await;
        }
        done.map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => StatusCode::NoSuchFile,
            _ => StatusCode::Failure,
        })?;
        Ok(Said {
            id,
            status_code: StatusCode::Ok,
            error_message: String::new(),
            language_tag: String::new(),
        })
    }

    fn at(&self, path: &SftpString) -> PathBuf {
        self.server.root.join(path)
    }

    fn of(&self, handle: &SftpHandle) -> PathBuf {
        let name = String::from_utf8(handle.as_bytes().to_vec()).unwrap();
        self.server.root.join(name)
    }
}

impl russh_sftp::server::Handler for Files {
    type Error = StatusCode;

    fn unimplemented(&self) -> StatusCode {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _: u32,
        _: HashMap<String, String>,
    ) -> std::result::Result<Version, StatusCode> {
        let mut version = Version::new();
        let tells = ("statvfs@openssh.com".to_string(), "2".to_string());
        version.extensions.extend([tells]);
        Ok(version)
    }

    async fn extended(
        &mut self,
        id: u32,
        request: String,
        _: Vec<u8>,
    ) -> std::result::Result<Packet, StatusCode> {
        assert_eq!(request, "statvfs@openssh.com");
        // Blocks of 512 bytes, 1000 of them free for the user, 4000 in all.
        let free = match self.server.is_full.load(Ordering::SeqCst) {
            true => 0,
            false => 1000,
        };
        let told: [u64; 11] = [4096, 512, 9000, 4000, free, 0, 0, 0, 0, 0, 255];
        let data = told.iter().flat_map(|told| told.to_be_bytes()).collect();
        Ok(Packet::ExtendedReply(ExtendedReply { id, data }))
    }

    async fn open(
        &mut self,
        id: u32,
        name: SftpString,
        how: OpenFlags,
        _: FileAttributes,
    ) -> std::result::Result<FileHandle, StatusCode> {
        let path = self.at(&name);
        let opened = if how.contains(OpenFlags::TRUNCATE) {
            fs::write(path, b"")
        } else {
            fs::metadata(path).map(|_| ())
        };
        self.told(id, opened).await?;
        Ok(FileHandle {
            id,
            handle: name.to_string().into(),
        })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        data: Vec<u8>,
    ) -> std::result::Result<Said, StatusCode> {
        let received = self.server.receive(&self.of(&handle), offset, &data);
        self.told(id, received).await
    }

    async fn read(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        most: u32,
    ) -> std::result::Result<Data, StatusCode> {
        let mut file = fs::File::open(self.of(&handle)).unwrap();
        file.seek(SeekFrom::Start(offset)).unwrap();
        let mut data = vec![0; most as usize];
        match file.read(&mut data).unwrap() {
            0 => Err(StatusCode::Eof),
            read => {
                self.told(id, Ok(())).await?;
                data.truncate(read);
                Ok(Data { id, data })
            }
        }
    }

    async fn close(&mut self, id: u32, _: SftpHandle) -> std::result::Result<Said, StatusCode> {
        self.told(id, Ok(())).await
    }

    async fn stat(&mut self, id: u32, path: SftpString) -> std::result::Result<Attrs, StatusCode> {
        let held = fs::metadata(self.at(&path)).map_err(|_| StatusCode::NoSuchFile)?;
        let attrs = FileAttributes {
            size: Some(held.len()),
            ..FileAttributes::default()
        };
        Ok(Attrs { id, attrs })
    }

    async fn opendir(
        &mut self,
        id: u32,
        path: SftpString,
    ) -> std::result::Result<FileHandle, StatusCode> {
        let names = self.server.names(&path.to_string());
        let names = names.map_err(|_| StatusCode::NoSuchFile)?;
        self.listed.insert(path.to_string(), names);
        Ok(FileHandle {
            id,
            handle: path.to_string().into(),
        })
    }

    async fn readdir(
        &mut self,
        id: u32,
        handle: SftpHandle,
    ) -> std::result::Result<Name, StatusCode> {
        let folder = String::from_utf8(handle.into_bytes()).unwrap();
        let names = self.listed.remove(&folder).ok_or(StatusCode::Eof)?;
        let about = |name: &str| {
            let about = fs::metadata(self.server.root.join(&folder).join(name)).unwrap();
            FileAttributes::from(&about)
        };
        let files = names
            .iter()
            .map(|name| File::new(name, about(name)))
            .collect();
        Ok(Name { id, files })
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: SftpString,
        _: FileAttributes,
    ) -> std::result::Result<Said, StatusCode> {
        self.told(id, fs::create_dir(self.at(&path))).await
    }

    async fn rmdir(&mut self, id: u32, path: SftpString) -> std::result::Result<Said, StatusCode> {
        self.told(id, fs::remove_dir(self.at(&path))).await
    }

    async fn remove(&mut self, id: u32, path: SftpString) -> std::result::Result<Said, StatusCode> {
        self.told(id, fs::remove_file(self.at(&path))).await
    }

    async fn rename(
        &mut self,
        id: u32,
        from: SftpString,
        to: SftpString,
    ) -> std::result::Result<Said, StatusCode> {
        let to = self.at(&to);
        // SFTP never puts a file in place of another.
        let done = match to.exists() {
            true => Err(std::io::Error::other("it is there")),
            false => fs::rename(self.at(&from), to),
        };
        self.told(id, done).await
    }
}

/// A web space of this computer, its folder, its server, and how it is
/// reached.
struct Stand {
    dir: tempfile::TempDir,
    server: Server,
    access: WebAccess,
}

impl Stand {
    fn new(way: Way) -> Stand {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("www")).unwrap();
        let server = Server::new(dir.path());
        let address = match way {
            Way::Sftp => server.start_sftp(),
            Way::Ftps => server.start_ftp(true),
            Way::Ftp => server.start_ftp(false),
        };
        let mut access = WebAccess {
            way,
            server: address,
            user: "ann".to_string(),
            password: PASSWORD.to_string(),
            key_file: None,
            folder: "www/albums".to_string(),
            site: website(dir.path().join("www/albums")),
            server_key: None,
        };
        access.server_key = reached(&access).unwrap().server_key().unwrap();
        Stand {
            dir,
            server,
            access,
        }
    }

    fn space(&self) -> WebSpace {
        reached(&self.access).unwrap()
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("www/albums")
    }
}

/// The web space, trusting the certificate of the stand-in.
fn reached(access: &WebAccess) -> Result<WebSpace> {
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(CERTIFICATE)).unwrap();
    WebSpace::trusting(access, roots)
}

fn reason<T>(done: Result<T>) -> String {
    match done {
        Ok(_) => panic!("it was done"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn files_are_put_replaced_listed_and_deleted() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        assert!(space.names_in("summer-1").unwrap().is_empty());

        // More than one packet holds.
        let large: Vec<u8> = (0..700_000_u32).map(|n| (n % 251) as u8).collect();
        space.put("summer-1/a.jpg", &large, "", "").unwrap();
        space.put("summer-1/index.html", b"one", "", "").unwrap();
        space.put("summer-1/index.html", b"two\n", "", "").unwrap();
        let folder = stand.folder().join("summer-1");
        assert!(fs::read(folder.join("a.jpg")).unwrap() == large, "{way:?}");
        assert_eq!(fs::read(folder.join("index.html")).unwrap(), b"two\n");
        let mut names = space.names_in("summer-1").unwrap();
        names.sort();
        assert_eq!(names, ["a.jpg", "index.html"], "{way:?}");

        assert!(space.is_open("summer-1/index.html").unwrap());
        space.delete("summer-1/a.jpg").unwrap();
        space.delete("summer-1/a.jpg").unwrap();
        // It still holds a page.
        space.drop_folder("summer-1").unwrap();
        assert!(folder.exists());
        space.delete("summer-1/index.html").unwrap();
        assert!(space.names_in("summer-1").unwrap().is_empty());
        space.drop_folder("summer-1").unwrap();
        assert!(!folder.exists());
        assert!(!space.is_open("summer-1/index.html").unwrap());
    }
}

#[test]
fn a_server_tells_the_space_that_is_left() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        // Also before the first album makes the folder.
        assert_eq!(stand.space().space_left().unwrap(), Some(512_000));
        stand.space().put("one/a.txt", b"a", "", "").unwrap();
        assert_eq!(stand.space().space_left().unwrap(), Some(512_000));
    }
}

#[test]
fn only_what_rangee_put_there_is_weighed() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let backups = ["safe".to_string(), "other/safe".to_string()];
        // Before anything is there, not even the folders.
        assert_eq!(stand.space().taken(&backups).unwrap(), 0);
        let root = stand.dir.path();
        let photos = root.join(&stand.access.folder);
        let photo = format!("{}.jpg", "0a".repeat(16));
        for (path, size) in [
            (photos.join("summer 1").join(&photo), 1000),
            (photos.join("summer 1/index.html"), 200),
            (photos.join("summer 1/theirs.zip"), 5000),
            (photos.join("theirs.jpg"), 5000),
            (root.join("safe/files/0a/0a1.age"), 30),
            (root.join("safe/lists/one.age"), 4),
            (root.join("safe/theirs.txt"), 5000),
        ] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![0; size]).unwrap();
        }
        assert_eq!(stand.space().taken(&[]).unwrap(), 1200, "{way:?}");
        assert_eq!(stand.space().taken(&backups).unwrap(), 1234, "{way:?}");
    }
}

#[test]
fn a_line_the_server_cuts_is_opened_again() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        space.put("a/one", b"one", "", "").unwrap();
        stand.server.hang_up_in.store(1, Ordering::SeqCst);
        space.put("a/two", b"two", "", "").unwrap();
        let mut names = space.names_in("a").unwrap();
        names.sort();
        assert_eq!(names, ["one", "two"], "{way:?}");
        assert_eq!(fs::read(stand.folder().join("a/two")).unwrap(), b"two");
    }
}

#[test]
fn a_wrong_password_is_told() {
    for way in Way::ALL {
        let mut stand = Stand::new(way);
        stand.access.password = "wrong".to_string();
        let told = reason(stand.space().put("a/one", b"one", "", ""));
        assert!(told.contains("the user or the password"), "{told}");
    }
}

#[test]
fn a_server_that_asks_for_the_password_gets_it() {
    let stand = Stand::new(Way::Sftp);
    stand.server.only_asks.store(true, Ordering::SeqCst);
    stand.space().put("one", b"one", "", "").unwrap();
    assert!(stand.folder().join("one").exists());
}

/// A key drawn for the test, protected when there is a passphrase, in a file.
fn key_in(file: &Path, passphrase: &str) -> PublicKey {
    let mut random = [0; 32];
    getrandom::fill(&mut random).unwrap();
    let pair = russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&random);
    let key = PrivateKey::from(pair);
    let mut held = Vec::new();
    match passphrase {
        "" => russh::keys::encode_pkcs8_pem(&key, &mut held),
        words => russh::keys::encode_pkcs8_pem_encrypted(&key, words.as_bytes(), 10, &mut held),
    }
    .unwrap();
    fs::write(file, held).unwrap();
    key.public_key().clone()
}

#[test]
fn a_key_opens_a_server_in_place_of_the_password() {
    let mut stand = Stand::new(Way::Sftp);
    let file = stand.dir.path().join("key");
    let public = key_in(&file, "");
    stand.access.key_file = Some(file.clone());
    stand.access.password.clear();
    let told = reason(stand.space().sign_in());
    assert!(told.contains("the user or the key"), "{told}");

    stand.server.knows.lock().unwrap().replace(public);
    stand.space().put("one", b"one", "", "").unwrap();
    assert!(stand.folder().join("one").exists());

    // One that needs a passphrase.
    let public = key_in(&file, "open");
    stand.server.knows.lock().unwrap().replace(public);
    for wrong in ["", "shut"] {
        stand.access.password = wrong.to_string();
        let told = reason(stand.space().sign_in());
        assert!(told.contains("passphrase"), "{told}");
    }
    stand.access.password = "open".to_string();
    stand.space().sign_in().unwrap();
}

#[test]
fn a_file_that_is_no_private_key_is_told() {
    let mut stand = Stand::new(Way::Sftp);
    let file = stand.dir.path().join("key.pub");
    stand.access.key_file = Some(file.clone());
    let told = reason(stand.space().sign_in());
    assert!(told.contains("key.pub"), "{told}");
    fs::write(&file, "ssh-ed25519 AAAA ann@example.org\n").unwrap();
    let told = reason(stand.space().sign_in());
    assert!(told.contains("no key that can be used"), "{told}");
}

#[test]
fn a_protected_line_is_never_given_up_for_one_in_clear() {
    let mut stand = Stand::new(Way::Ftp);
    stand.access.way = Way::Ftps;
    reason(stand.space().sign_in());
    stand.access.way = Way::Ftp;
    stand.space().sign_in().unwrap();
}

#[test]
fn a_server_not_accepted_or_that_changed_gets_no_password() {
    let mut stand = Stand::new(Way::Sftp);
    let key = stand.access.server_key.take().unwrap();
    assert!(key.starts_with("SHA256:"), "{key}");
    let told = reason(stand.space().put("one", b"one", "", ""));
    assert!(told.contains("not accepted"), "{told}");

    stand.access.server_key = Some("SHA256:another".to_string());
    let told = reason(stand.space().put("one", b"one", "", ""));
    assert!(told.contains(&key), "{told}");
    assert!(!stand.folder().exists());
}

#[test]
fn signing_in_needs_no_website_and_writes_nothing() {
    let mut stand = Stand::new(Way::Sftp);
    stand.access.site.clear();
    let sign_in = |access: &WebAccess| WebSpace::server_only(access).unwrap().sign_in();
    sign_in(&stand.access).unwrap();
    assert!(!stand.folder().exists());
    stand.access.password = "another".to_string();
    let told = reason(sign_in(&stand.access));
    assert!(told.contains("refuses the user"), "{told}");
}

#[test]
fn a_certificate_nobody_vouches_for_is_refused() {
    let stand = Stand::new(Way::Ftps);
    let space = WebSpace::new(&stand.access).unwrap();
    let told = reason(space.put("one", b"one", "", ""));
    assert!(told.contains("certificate"), "{told}");
    assert!(!stand.folder().exists());
}

#[test]
fn a_web_space_is_checked_through_its_website() {
    for way in Way::ALL {
        let mut stand = Stand::new(way);
        stand.space().check().unwrap();
        assert_eq!(fs::read_dir(stand.folder()).unwrap().count(), 0);

        // The website of another folder.
        stand.access.folder = "www".to_string();
        let told = reason(stand.space().check());
        assert!(told.contains("does not show"), "{told}");
        assert_eq!(
            fs::read_dir(stand.dir.path().join("www")).unwrap().count(),
            1
        );
    }
}

#[test]
fn what_is_no_web_space_is_refused() {
    let stand = Stand::new(Way::Ftps);
    let wrong = |change: fn(&mut WebAccess)| {
        let mut access = stand.access.clone();
        change(&mut access);
        reason(reached(&access))
    };
    wrong(|access| access.site = " ".to_string());
    wrong(|access| access.site = "ftp://example.org".to_string());
    wrong(|access| access.server = String::new());
    wrong(|access| access.folder = "www/../..".to_string());

    let mut access = stand.access.clone();
    access.site = "photos.example.org/".to_string();
    let space = reached(&access).unwrap();
    assert_eq!(
        space.address_of("summer-1/index.html"),
        "https://photos.example.org/summer-1/"
    );
}

#[test]
fn an_album_goes_to_a_web_space_and_leaves_it() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        let library = tempfile::tempdir().unwrap();
        let root = library.path();
        let mut photos = Library::open_or_create(&root.join("drive")).unwrap();
        let root = &root.join("drive");
        let card = library.path().join("DCIM");
        fs::create_dir(&card).unwrap();
        let mut photo = Vec::new();
        jpeg_encoder::Encoder::new(&mut photo, 90)
            .encode(&[90; 3 * 64 * 48], 64, 48, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        fs::write(card.join("DSCF0001.JPG"), photo).unwrap();
        let album = AlbumTarget::Album {
            year: 2026,
            month: 8,
            name: "Aix".to_string(),
        };
        let files = scan_card(library.path()).unwrap();
        import(
            &mut photos,
            files,
            &album,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        let album = SharedAlbum::new(&space, "Été à Aix !").unwrap();
        assert!(album.id.starts_with("ete-a-aix-"), "{}", album.id);
        assert_eq!(album.id.len(), "ete-a-aix-".len() + 10);
        assert_eq!(album.link, format!("{}/{}/", stand.access.site, album.id));

        let chosen = [Chosen {
            folder: "2026/2026-08 Aix".to_string(),
            stem: "DSCF0001".to_string(),
        }];
        share(
            root,
            &space,
            &album,
            &chosen,
            With::default(),
            &AtomicBool::new(false),
            &mut |_| (),
        )
        .unwrap();
        let page = space.shown_at(&album.link).unwrap().unwrap();
        assert!(page.contains("Été à Aix !"));
        assert_eq!(space.names_in(&album.id).unwrap().len(), 3);
        // The website would list its albums: an empty page stops that.
        let listed = space.shown_at(&stand.access.site).unwrap().unwrap();
        assert!(!listed.contains(&album.id), "{listed}");

        // The folder takes another name, and the page the drive is not
        // needed for another title.
        let address = Address {
            words: "Lac".to_string(),
            letters: false,
            leads: true,
        };
        let (moved, left) = rename(root, &space, &album, &address).unwrap();
        left.unwrap();
        assert_eq!(moved.link, format!("{}/lac/", stand.access.site));
        assert_eq!(space.names_in("lac").unwrap().len(), 3);
        let old = space.shown_at(&album.link).unwrap().unwrap();
        assert!(old.contains(&moved.link));
        let titled = SharedAlbum {
            title: "Le lac".to_string(),
            ..moved
        };
        let album = edit(root, &space, &titled, &[], None).unwrap();
        let page = space.shown_at(&album.link).unwrap().unwrap();
        assert!(page.contains("Le lac"));

        // What the user put there is neither counted nor deleted.
        let theirs = stand.folder().join(&album.id).join("notes.txt");
        fs::write(&theirs, "mine").unwrap();
        stop(root, &space, &album).unwrap();
        assert!(theirs.exists());
        assert!(!stand.folder().join(&album.id).join(PAGE).exists());
        assert_eq!(space.names_in(&album.former[0].id).unwrap().len(), 0);
        assert!(read(root).unwrap()[0].stopped);
    }
}
