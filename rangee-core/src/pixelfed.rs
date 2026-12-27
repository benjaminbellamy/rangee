//! Sharing on Pixelfed (<https://pixelfed.org>), where photos are shown in
//! posts: a few photos with one text. A server is an address, and a key it
//! gives once the user said yes in their browser.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use ureq::unversioned::multipart::{Form, Part};

use crate::folder_db::{FolderDb, listed_exports};
use crate::hash::to_hex;
use crate::image_copy::{CopyAs, Metadata, jpeg_of};
use crate::metadata::{read_edited_with, read_exposure_bias, read_how_taken};
use crate::places::PlaceName;
use crate::publish::{Files, Published, files_to_send};
use crate::{Error, Result, now_utc};

/// The name the albums keep of this service.
pub const NAME: &str = "pixelfed";
/// Where rangée listens while an account is connected, when no other program
/// does. The same each time: a server that looks at new apps before taking
/// them tells them apart by it.
const PORT: u16 = 47813;
const BETWEEN_LOOKS: Duration = Duration::from_millis(100);
const BROWSER_TIMEOUT: Duration = Duration::from_secs(2);
/// The most read of what a browser says, in bytes.
const HEAD_MOST: u64 = 64 * 1024;
const SCOPES: &str = "read write";
/// How long to wait for the server to be reached. Sending a photo has no
/// limit: it takes minutes on a slow line.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const QUALITY: u8 = 90;
/// The longer sides tried, in pixels, until the server takes the weight of
/// the photo: first all it has.
const SIDES: [Option<u32>; 4] = [None, Some(4096), Some(2048), Some(1080)];
/// How many times a post is asked for when the answer is lost. The server
/// makes a single one of them: they all carry the same mark.
const TRIES: u32 = 3;
const BETWEEN_TRIES: Duration = Duration::from_secs(2);

fn refused(reason: impl Into<String>) -> Error {
    Error::Publishing(reason.into())
}

fn failed(error: ureq::Error) -> Error {
    refused(error.to_string())
}

/// The address of a server, from how it is typed: the page of an account
/// there, or `@name@server`, tells it as well. The key goes with each
/// question: only a protected line is taken, except to this computer itself.
fn tidy(typed: &str) -> Result<String> {
    let (scheme, rest) = typed
        .trim()
        .split_once("://")
        .unwrap_or(("https", typed.trim()));
    let server = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let server = server.rsplit('@').next().unwrap_or_default();
    if server.is_empty() {
        return Err(refused("no address of a Pixelfed server"));
    }
    if scheme != "https" && !(scheme == "http" && server.split(':').next() == Some("127.0.0.1")) {
        return Err(refused(format!(
            "{typed}: the address must start with https://"
        )));
    }
    Ok(format!("{scheme}://{server}"))
}

/// What a server says is wrong, from what it answered.
fn refusal(status: u16, answer: &Value) -> String {
    // The details of what it does not take say more than its message.
    let detail = answer["errors"]
        .as_object()
        .and_then(|errors| errors.values().next())
        .and_then(|told| told.get(0).unwrap_or(told).as_str());
    let message = detail
        .or_else(|| answer["message"].as_str())
        .or_else(|| answer["error_description"].as_str())
        .or_else(|| answer["error"].as_str())
        .unwrap_or_default();
    match message {
        "" => format!("Pixelfed answered {status}"),
        message => format!("Pixelfed answered {status}: {message}"),
    }
}

/// Something the server names, by a number or by a text.
fn name_in(value: &Value) -> Option<String> {
    match value {
        Value::String(name) if !name.is_empty() => Some(name.clone()),
        Value::Number(name) => Some(name.to_string()),
        _ => None,
    }
}

struct Line {
    agent: ureq::Agent,
    address: String,
}

type Answered = std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>;

impl Line {
    fn to(address: &str) -> Result<Line> {
        Ok(Line {
            agent: ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT_TIMEOUT))
                // What the server says is wrong is in what it answers.
                .http_status_as_error(false)
                .build()
                .into(),
            address: tidy(address)?,
        })
    }

    /// The status and what the server answered; an answer that is not JSON
    /// reads as nothing.
    fn answered(&self, response: Answered) -> Result<(u16, Value)> {
        let mut response = response.map_err(failed)?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(failed)?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }

    /// What the server answers to a question it must accept.
    fn accepted(&self, response: Answered) -> Result<Value> {
        let (status, answer) = self.answered(response)?;
        match status {
            ..400 => Ok(answer),
            _ => Err(refused(refusal(status, &answer))),
        }
    }

    fn unexpected(&self) -> Error {
        refused(format!("{} does not answer as Pixelfed does", self.address))
    }
}

/// rangée, as a server knows it while the user connects their account. Once
/// the user said yes, the server sends the browser back to this computer,
/// where rangée listens, with a code to ask for the key with.
pub struct Connecting {
    line: Line,
    id: String,
    secret: String,
    listener: TcpListener,
    back: String,
    /// Known to the page rangée opened only: another page cannot connect
    /// the account of someone else.
    mark: String,
}

/// What the browser shows once it is sent back to rangée.
pub struct Said {
    pub connected: String,
    pub not_connected: String,
}

impl Connecting {
    /// Tells the server at `address` of rangée.
    pub fn start(address: &str) -> Result<Connecting> {
        let line = Line::to(address)?;
        let here = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        let listening = |error: io::Error| refused(error.to_string());
        let listener = here(PORT).or_else(|_| here(0)).map_err(listening)?;
        // Looked at from time to time, to be stopped in between.
        listener.set_nonblocking(true).map_err(listening)?;
        let back = format!("http://{}/", listener.local_addr().map_err(listening)?);
        let made = line.accepted(
            line.agent
                .post(format!("{}/api/v1/apps", line.address))
                .header("Accept", "application/json")
                .send_form([
                    ("client_name", "rangée"),
                    ("redirect_uris", &back),
                    ("scopes", SCOPES),
                ]),
        )?;
        let id = name_in(&made["client_id"])
            // It goes in an address the browser opens.
            .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        let (Some(id), Some(secret)) = (id, name_in(&made["client_secret"])) else {
            return Err(line.unexpected());
        };
        let mut mark = [0; 16];
        getrandom::fill(&mut mark).map_err(|error| refused(error.to_string()))?;
        Ok(Connecting {
            line,
            id,
            secret,
            listener,
            back,
            mark: to_hex(&mark),
        })
    }

    /// The address of the server, as it is to be kept.
    pub fn address(&self) -> &str {
        &self.line.address
    }

    /// The page where the user says yes.
    pub fn page(&self) -> String {
        format!(
            "{}/oauth/authorize?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}",
            self.line.address,
            self.id,
            self.back.replace(':', "%3A").replace('/', "%2F"),
            SCOPES.replace(' ', "+"),
            self.mark,
        )
    }

    /// Waits for the user to answer on that page, and returns the key the
    /// server then gives: `None` when they said no, or when it was stopped.
    pub fn key(&self, said: &Said, stop: &AtomicBool) -> Result<Option<String>> {
        while !stop.load(Ordering::Relaxed) {
            let mut browser = match self.listener.accept() {
                Ok((browser, _)) => browser,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(BETWEEN_LOOKS);
                    continue;
                }
                Err(error) => return Err(refused(error.to_string())),
            };
            // Browsers also open lines they say nothing on, and ask for an
            // icon: neither is the answer waited for.
            let Some(answer) = asked_for(&mut browser).and_then(|asked| self.answer_in(&asked))
            else {
                show(&mut browser, "404 Not Found", "");
                continue;
            };
            let key = answer.map(|code| self.key_for(&code)).transpose();
            let told = match &key {
                Ok(Some(_)) => &said.connected,
                _ => &said.not_connected,
            };
            show(&mut browser, "200 OK", told);
            return key;
        }
        Ok(None)
    }

    /// What the server had the browser bring back in this address: the
    /// code, or nothing for a no. `None` when it is another address.
    fn answer_in(&self, asked: &str) -> Option<Option<String>> {
        let brought = asked.strip_prefix("/?")?;
        let of = |name: &str| {
            brought
                .split('&')
                .filter_map(|part| part.split_once('='))
                .find(|(named, _)| *named == name)
                .map(|(_, value)| value)
        };
        if of("state") != Some(&self.mark) {
            return None;
        }
        match of("code") {
            Some(code) => Some(Some(code.to_string())),
            None => of("error").map(|_| None),
        }
    }

    fn key_for(&self, code: &str) -> Result<String> {
        let given = self.line.accepted(
            self.line
                .agent
                .post(format!("{}/oauth/token", self.line.address))
                .header("Accept", "application/json")
                .send_form([
                    ("grant_type", "authorization_code"),
                    ("client_id", &self.id),
                    ("client_secret", &self.secret),
                    ("redirect_uri", &self.back),
                    ("code", code),
                ]),
        )?;
        name_in(&given["access_token"]).ok_or_else(|| self.line.unexpected())
    }
}

/// The address a browser asks for on this line, if it asks for one.
fn asked_for(browser: &mut TcpStream) -> Option<String> {
    browser.set_nonblocking(false).ok()?;
    browser.set_read_timeout(Some(BROWSER_TIMEOUT)).ok()?;
    let mut head = BufReader::new(browser).take(HEAD_MOST);
    let mut first = String::new();
    head.read_line(&mut first).ok()?;
    // All it says is read: a line closed before is an error to a browser.
    let mut line = String::new();
    while head.read_line(&mut line).ok()? > 2 {
        line.clear();
    }
    let mut words = first.split(' ');
    (words.next() == Some("GET")).then(|| words.next().map(str::to_string))?
}

/// Shows a line of text in the browser. It may be gone: nothing is lost.
fn show(browser: &mut TcpStream, status: &str, text: &str) {
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\">\
         <title>rangée</title><body style=\"font: 20px sans-serif; text-align: center; margin: 20vh 2em\">\
         <p>{text}</p>"
    );
    let _ = write!(
        browser,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    );
}

/// What a server takes in a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub photos: usize,
    /// The letters of the text.
    pub letters: usize,
    /// The letters of what describes a photo, when the server tells.
    pub described: Option<usize>,
    /// The weight of a photo, in bytes.
    pub bytes: u64,
    /// What a post can say beside, which older servers would leave out
    /// without a word.
    pub says: Says,
}

/// What a server lets a post say beside its text and its photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// An older server: neither who may quote it or comment on it, nor to
    /// stay on that server, nor the camera.
    Little,
    /// All but the camera, which its owner turned off.
    NoCamera,
    All,
}

/// Who sees a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeenBy {
    Everyone,
    /// Who has the link, and the followers.
    Unlisted,
    Followers,
}

impl SeenBy {
    fn as_str(self) -> &'static str {
        match self {
            SeenBy::Everyone => "public",
            SeenBy::Unlisted => "unlisted",
            SeenBy::Followers => "private",
        }
    }
}

/// Who may show a post in one of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotedBy {
    /// As the account is set on the server.
    Usual,
    Everyone,
    Followers,
    Nobody,
}

impl QuotedBy {
    fn as_str(self) -> Option<&'static str> {
        match self {
            QuotedBy::Usual => None,
            QuotedBy::Everyone => Some("public"),
            QuotedBy::Followers => Some("followers"),
            QuotedBy::Nobody => Some("nobody"),
        }
    }
}

/// A place the server knows, as it calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub id: u64,
    pub name: String,
    pub region: String,
    pub country: String,
}

impl Spot {
    pub fn label(&self) -> String {
        [&self.name, &self.region, &self.country]
            .into_iter()
            .filter(|part| !part.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Which of the places the server `found` is the one photos were taken at.
/// Towns of several countries share a name: unless the country is the same,
/// or the only one, it is for the user to say.
pub fn same_place(found: &[Spot], taken_at: &PlaceName) -> Option<usize> {
    let country = taken_at.country.to_lowercase();
    let theirs = |spot: &Spot| spot.country.to_lowercase() == country;
    found.iter().position(theirs).or_else(|| {
        let first = found.first()?;
        // Its name may be in another language here than there.
        let only = found.iter().all(|spot| spot.country == first.country);
        only.then_some(0)
    })
}

/// What took a photo, as a post tells it: written as the server takes it,
/// and empty where nothing is told.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Camera {
    pub camera: String,
    pub lens: String,
    /// In millimetres.
    pub focal_length: String,
    /// The f-number.
    pub aperture: String,
    /// In seconds, as `1/250` or `2.5`.
    pub shutter: String,
    pub iso: String,
    /// In steps of exposure.
    pub exposure: String,
    pub flash: Option<bool>,
    /// The software the photo was edited with.
    pub edited_with: String,
}

/// A field of [`Camera`], to say which one the server would not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraField {
    Camera,
    Lens,
    FocalLength,
    Aperture,
    Shutter,
    Iso,
    Exposure,
    EditedWith,
}

/// The most letters of a text about the camera.
const CAMERA_LETTERS: usize = 64;

/// A number without the zeros that say nothing.
fn short(number: f64) -> String {
    // Adding nothing takes the sign away from a zero.
    let text = format!("{:.2}", (number * 100.0).round() / 100.0 + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A time as cameras show it.
fn shutter(seconds: f64) -> String {
    // Longer ones are shown in seconds: 0.3 and not 1/3.
    if seconds > 0.0 && seconds < 0.26 {
        format!("1/{}", (1.0 / seconds).round())
    } else {
        short(seconds)
    }
}

fn is_shutter(text: &str) -> bool {
    let digits = |text: &str, most: usize| {
        (1..=most).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    };
    match text.strip_prefix("1/") {
        Some(part) => digits(part, 6) && !part.starts_with('0'),
        None => match text.split_once('.') {
            Some((whole, rest)) => digits(whole, 4) && digits(rest, 2),
            None => digits(text, 4),
        },
    }
}

impl Camera {
    /// What the files of a photo say of what took it: the lens the user said
    /// stands before the one its file names.
    pub fn of(album_dir: &Path, stem: &str) -> Result<Camera> {
        let photos = FolderDb::open_read_only(album_dir)?.files_by_photo()?;
        let photo = photos
            .iter()
            .find(|files| files[0].stem == stem)
            .ok_or_else(|| Error::NoSuchPhoto {
                album: album_dir.to_path_buf(),
                stem: stem.to_string(),
            })?;
        let sent = files_to_send(
            album_dir,
            photo,
            &listed_exports(album_dir)?,
            Files::BestOnly,
        )?;
        let Some(sent) = sent.first().map(|file| &file.path) else {
            return Ok(Camera::default());
        };
        // Other software may leave this out of the copies it makes.
        let own = album_dir.join(&photo[0].name);
        let taken = read_how_taken(&own).map_err(Error::io(&own))?;
        let bias = read_exposure_bias(&own).map_err(Error::io(&own))?;
        let edited_with = match *sent == own {
            true => None,
            false => read_edited_with(sent).map_err(Error::io(sent))?,
        };
        let said = crate::lens_ratio::said_beside(&own);
        let (lens, focal) = match said {
            Some(lens) => (lens.name.clone(), lens.focal_length()),
            None => (taken.lens.unwrap_or_default(), taken.focal_length),
        };
        let text = |text: String| text.chars().take(CAMERA_LETTERS).collect::<String>();
        let positive = |number: Option<f64>| number.filter(|number| *number > 0.0);
        Ok(Camera {
            camera: text(taken.camera.unwrap_or_default()),
            lens: text(lens),
            focal_length: positive(focal).map(short).unwrap_or_default(),
            aperture: positive(taken.aperture).map(short).unwrap_or_default(),
            shutter: positive(taken.exposure_time)
                .map(shutter)
                .unwrap_or_default(),
            iso: taken
                .iso
                .filter(|iso| *iso > 0)
                .map(|iso| iso.to_string())
                .unwrap_or_default(),
            exposure: bias.map(short).unwrap_or_default(),
            flash: taken.flash_fired,
            edited_with: text(edited_with.unwrap_or_default()),
        })
    }

    /// The first field the server would not take, if there is one.
    pub fn wrong(&self) -> Option<CameraField> {
        let long = |text: &str| text.chars().count() > CAMERA_LETTERS;
        let number = |text: &str, from: f64, to: f64| {
            text.is_empty()
                || text
                    .parse::<f64>()
                    .is_ok_and(|number| (from..=to).contains(&number))
        };
        [
            (CameraField::Camera, long(&self.camera)),
            (CameraField::Lens, long(&self.lens)),
            (
                CameraField::FocalLength,
                !number(&self.focal_length, 0.1, 5000.0),
            ),
            (CameraField::Aperture, !number(&self.aperture, 0.5, 128.0)),
            (
                CameraField::Shutter,
                !self.shutter.is_empty() && !is_shutter(&self.shutter),
            ),
            (
                CameraField::Iso,
                !self.iso.is_empty()
                    && !self
                        .iso
                        .parse::<u32>()
                        .is_ok_and(|iso| (1..=10_000_000).contains(&iso)),
            ),
            (CameraField::Exposure, !number(&self.exposure, -20.0, 20.0)),
            (CameraField::EditedWith, long(&self.edited_with)),
        ]
        .into_iter()
        .find_map(|(field, wrong)| wrong.then_some(field))
    }

    /// As the server is told: what is empty is told as nothing.
    fn told(&self) -> Value {
        let told = |text: &str| match text {
            "" => Value::Null,
            text => json!(text),
        };
        json!({
            "camera": told(&self.camera),
            "lens": told(&self.lens),
            "focal_length": told(&self.focal_length),
            "aperture": told(&self.aperture),
            "shutter": told(&self.shutter),
            "iso": told(&self.iso),
            "exposure_bias": told(&self.exposure),
            "flash": self.flash,
            "software": told(&self.edited_with),
        })
    }
}

/// A photo of a post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Its folder, by its place on the drive.
    pub folder: String,
    pub stem: String,
    /// What it shows, for who cannot see it.
    pub described: String,
    /// What took it, when the post tells.
    pub camera: Option<Camera>,
}

/// What to post: the photos in their order, and what goes with them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub photos: Vec<Shown>,
    pub text: String,
    /// The code of the language of the text, such as `fr`.
    pub language: String,
    pub seen_by: SeenBy,
    pub quoted_by: QuotedBy,
    /// Whether it stays on the server of the account.
    pub only_here: bool,
    /// What the server calls the place it was taken at.
    pub place: Option<u64>,
    /// Hidden behind a warning, which may be empty.
    pub sensitive: Option<String>,
    pub comments: Comments,
}

/// What becomes of what others write under a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comments {
    Open,
    /// Shown once the user let each in.
    Protected,
    Closed,
}

/// A word as Pixelfed links it: `black and white` is `#BlackAndWhite`.
/// Nothing for a word it would not link.
pub fn hashtag(word: &str) -> Option<String> {
    let mut tag = String::from("#");
    let parts: Vec<&str> = word
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    for part in &parts {
        let mut letters = part.chars();
        match letters.next() {
            Some(first) if parts.len() > 1 => {
                tag.extend(first.to_uppercase());
                tag.push_str(letters.as_str());
            }
            _ => tag.push_str(part),
        }
    }
    tag.chars().any(char::is_alphabetic).then_some(tag)
}

/// An account on a Pixelfed server.
pub struct Pixelfed {
    line: Line,
    key: String,
}

impl Pixelfed {
    pub fn new(address: &str, key: &str) -> Result<Pixelfed> {
        Ok(Pixelfed {
            line: Line::to(address)?,
            key: format!("Bearer {}", key.trim()),
        })
    }

    fn get(&self, path: &str) -> Result<Value> {
        self.line.accepted(
            self.line
                .agent
                .get(format!("{}{path}", self.line.address))
                .header("Accept", "application/json")
                .header("Authorization", &self.key)
                .call(),
        )
    }

    /// The name of the account, which tells that the server takes the key.
    pub fn check(&self) -> Result<String> {
        let account = self.get("/api/v1/accounts/verify_credentials")?;
        name_in(&account["username"]).ok_or_else(|| self.line.unexpected())
    }

    pub fn limits(&self) -> Result<Limits> {
        let server = self.get("/api/v1/instance")?;
        let of = &server["configuration"];
        let number = |value: &Value| value.as_u64().ok_or_else(|| self.line.unexpected());
        // Only Pixelfed tells this one, on a page its older versions lack.
        let described = self
            .get("/api/v2.1/config")
            .ok()
            .and_then(|config| config["limits"]["media"]["max_alt_text_length"].as_u64());
        // A server does not list what a post may say. The page about cameras
        // came with the last of it, and is asked about no photo of ours.
        let (status, cameras) = self.line.answered(
            self.line
                .agent
                .get(format!(
                    "{}/api/v1.2/media/camera?ids[]=1",
                    self.line.address
                ))
                .header("Accept", "application/json")
                .header("Authorization", &self.key)
                .call(),
        )?;
        let says = match (status, cameras["mode"].as_str()) {
            (..400, Some("shown" | "optin")) => Says::All,
            (..400, Some(_)) => Says::NoCamera,
            _ => Says::Little,
        };
        Ok(Limits {
            photos: number(&of["statuses"]["max_media_attachments"])? as usize,
            letters: number(&of["statuses"]["max_characters"])? as usize,
            described: described.map(|letters| letters as usize),
            bytes: number(&of["media_attachments"]["image_size_limit"])?,
            says,
        })
    }

    /// The places of this name the server knows.
    pub fn places(&self, name: &str) -> Result<Vec<Spot>> {
        let found = self.line.accepted(
            self.line
                .agent
                .get(format!(
                    "{}/api/v1.1/compose/search/location",
                    self.line.address
                ))
                .query("q", name)
                .header("Accept", "application/json")
                .header("Authorization", &self.key)
                .call(),
        )?;
        let found = found.as_array().ok_or_else(|| self.line.unexpected())?;
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        Ok(found
            .iter()
            .filter_map(|spot| {
                Some(Spot {
                    id: name_in(&spot["id"])?.parse().ok()?,
                    name: text(&spot["name"]),
                    region: text(&spot["state"]),
                    country: text(&spot["country"]),
                })
            })
            .collect())
    }

    fn put(&self, path: &str, told: Value) -> Result<()> {
        self.line
            .accepted(
                self.line
                    .agent
                    .put(format!("{}{path}", self.line.address))
                    .header("Accept", "application/json")
                    .header("Authorization", &self.key)
                    .send_json(told),
            )
            .map(|_| ())
    }

    /// Tells what took each photo sent, before it is in a post.
    fn tell_cameras(&self, photos: &[Shown], ids: &[String]) -> Result<()> {
        for (photo, id) in photos.iter().zip(ids) {
            if let Some(camera) = &photo.camera {
                self.put(&format!("/api/v1.2/media/{id}/camera"), camera.told())?;
            }
            // Some servers show it only when asked to.
            self.put(
                "/api/v1.2/media/camera",
                json!({ "ids": [id], "hidden": photo.camera.is_none() }),
            )?;
        }
        Ok(())
    }

    /// Sends the copy of a photo, which nobody sees before it is in a post.
    /// Returns what the server calls it.
    fn send(&self, name: &str, jpeg: &[u8], described: &str) -> Result<String> {
        let mut form = Form::new().part(
            "file",
            Part::bytes(jpeg)
                .file_name(name)
                .mime_str("image/jpeg")
                .map_err(failed)?,
        );
        if !described.is_empty() {
            form = form.text("description", described);
        }
        let taken = self.line.accepted(
            self.line
                .agent
                .post(format!("{}/api/v1/media", self.line.address))
                .header("Accept", "application/json")
                .header("Authorization", &self.key)
                .send(form),
        )?;
        name_in(&taken["id"]).ok_or_else(|| self.line.unexpected())
    }

    /// Makes the post of photos the server holds. Returns its address.
    fn post(&self, post: &Post, ids: &[String]) -> Result<String> {
        let mut mark = [0u8; 16];
        getrandom::fill(&mut mark).map_err(|error| refused(error.to_string()))?;
        let mark = to_hex(&mark);
        let mut told = json!({
            "status": post.text,
            "media_ids": ids,
            "visibility": post.seen_by.as_str(),
            "language": post.language,
            "sensitive": post.sensitive.is_some(),
            "local_only": post.only_here,
            "comments_disabled": post.comments == Comments::Closed,
        });
        // What is not asked for is left out: a server refuses it empty, or
        // when it does not offer it.
        if let Some(warning) = post.sensitive.as_deref().filter(|told| !told.is_empty()) {
            told["spoiler_text"] = json!(warning);
        }
        if let Some(place) = post.place {
            told["place_id"] = json!(place);
        }
        if let Some(quoted_by) = post.quoted_by.as_str() {
            told["quote_approval_policy"] = json!(quoted_by);
        }
        if post.comments == Comments::Protected {
            told["protected_comments"] = json!(true);
        }
        let mut tried = 0;
        let made = loop {
            tried += 1;
            let answer = self.line.answered(
                self.line
                    .agent
                    .post(format!("{}/api/v1/statuses", self.line.address))
                    .header("Accept", "application/json")
                    .header("Authorization", &self.key)
                    .header("Idempotency-Key", &mark)
                    .send_json(&told),
            );
            match answer {
                Ok((..400, made)) => break made,
                // 409: the post asked for before is still being made.
                Err(_) | Ok((409, _)) if tried < TRIES => thread::sleep(BETWEEN_TRIES),
                Ok((status, answer)) if status != 409 => {
                    return Err(refused(refusal(status, &answer)));
                }
                Ok(_) => return Err(refused(MAY_BE_THERE)),
                Err(error) => return Err(refused(format!("{MAY_BE_THERE} ({error})"))),
            }
        };
        // The post is made: an answer that does not say where is no
        // failure, or it would be made again.
        Ok(name_in(&made["url"])
            .or_else(|| name_in(&made["uri"]))
            .unwrap_or_else(|| self.line.address.clone()))
    }
}

const MAY_BE_THERE: &str =
    "Pixelfed did not confirm the post: look at your account before sharing again";

/// The copy of a photo to send, light enough for the server.
/// Its file says nothing beside the picture: what files say can name their
/// owner, the people on them, and where they were.
fn copy_of(path: &Path, bytes: u64) -> Result<std::result::Result<Vec<u8>, String>> {
    for side in SIDES {
        let copy = CopyAs {
            longest: side,
            quality: QUALITY,
            metadata: Metadata::None,
        };
        let Some(jpeg) = jpeg_of(path, &copy)? else {
            return Ok(Err("it holds no picture".to_string()));
        };
        if jpeg.len() as u64 <= bytes {
            return Ok(Ok(jpeg));
        }
    }
    Ok(Err("it is too heavy for the server".to_string()))
}

/// What of a post is over what the server takes, which is told with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TooMuch {
    Photos(usize),
    Letters(usize),
    /// The description of the photo of this name.
    Described(String, usize),
    /// The warning before a sensitive post.
    Warning(usize),
    /// A field about the camera of the photo of this name.
    Camera(String, CameraField),
}

impl std::fmt::Display for TooMuch {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            TooMuch::Photos(most) => write!(f, "the server takes {most} photos in a post"),
            TooMuch::Letters(most) => write!(f, "the server takes a text of {most} letters"),
            TooMuch::Described(stem, most) => {
                write!(f, "the server describes {stem} in {most} letters at most")
            }
            TooMuch::Warning(most) => write!(f, "the server takes a warning of {most} letters"),
            TooMuch::Camera(stem, field) => {
                write!(f, "the server does not take this of {stem}: {field:?}")
            }
        }
    }
}

const WARNING_LETTERS: usize = 140;

/// Why the server would not take this post, if it would not.
pub fn too_much(post: &Post, limits: &Limits) -> Option<TooMuch> {
    if post.photos.len() > limits.photos {
        return Some(TooMuch::Photos(limits.photos));
    }
    if post.text.chars().count() > limits.letters {
        return Some(TooMuch::Letters(limits.letters));
    }
    let warning = post.sensitive.as_deref().unwrap_or_default();
    if warning.chars().count() > WARNING_LETTERS {
        return Some(TooMuch::Warning(WARNING_LETTERS));
    }
    let wrong = post.photos.iter().find_map(|photo| {
        let field = photo.camera.as_ref()?.wrong()?;
        Some(TooMuch::Camera(photo.stem.clone(), field))
    });
    if wrong.is_some() {
        return wrong;
    }
    let most = limits.described?;
    post.photos
        .iter()
        .find(|photo| photo.described.chars().count() > most)
        .map(|photo| TooMuch::Described(photo.stem.clone(), most))
}

/// Shares photos of the drive at `root` in one post, and records it in
/// their albums. Returns the address of the post, or `None` when it was
/// stopped before: a post is made with all its photos or not at all.
/// `on_photo` is told, after each photo, how many are sent.
pub fn share(
    root: &Path,
    post: &Post,
    account: &Pixelfed,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Option<String>> {
    if post.photos.is_empty() {
        return Err(refused("no photo to share"));
    }
    let limits = account.limits()?;
    if let Some(reason) = too_much(post, &limits) {
        return Err(refused(reason.to_string()));
    }
    let mut ids = Vec::new();
    for (at, shown) in post.photos.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let dir = root.join(&shown.folder);
        let photos = FolderDb::open_read_only(&dir)?.files_by_photo()?;
        let photo = photos
            .iter()
            .find(|files| files[0].stem == shown.stem)
            .ok_or_else(|| Error::NoSuchPhoto {
                album: dir.clone(),
                stem: shown.stem.clone(),
            })?;
        let files = files_to_send(&dir, photo, &listed_exports(&dir)?, Files::BestOnly)?;
        let copy = match files.first() {
            Some(file) => copy_of(&file.path, limits.bytes)?,
            None => Err("it has no picture file".to_string()),
        }
        .map_err(|reason| refused(format!("{}: {reason}", shown.stem)))?;
        // The name of the file says nothing to who sees the post.
        let name = format!("{}.jpg", at + 1);
        ids.push(account.send(&name, &copy, shown.described.trim())?);
        on_photo(at + 1);
    }
    if limits.says == Says::All {
        account.tell_cameras(&post.photos, &ids)?;
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let link = account.post(post, &ids)?;
    let published = Published {
        service: NAME.to_string(),
        at: now_utc(),
        link: link.clone(),
    };
    for shown in &post.photos {
        let folder = FolderDb::open_or_create(&root.join(&shown.folder))?;
        folder.set_published(&shown.stem, &published)?;
        folder.write_manifest_and_state()?;
    }
    Ok(Some(link))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_taken_as_typed_on_a_protected_line_only() {
        let same = "https://pixelfed.example.org";
        assert_eq!(tidy(" pixelfed.example.org/ ").unwrap(), same);
        assert_eq!(tidy("https://pixelfed.example.org/").unwrap(), same);
        for account in [
            "https://pixelfed.example.org/@ada",
            "@ada@pixelfed.example.org",
            "pixelfed.example.org/i/web?page=2",
        ] {
            assert_eq!(tidy(account).unwrap(), same);
        }
        assert!(tidy("http://pixelfed.example.org").is_err());
        assert!(tidy("http://127.0.0.1.example.org").is_err());
        assert!(tidy(" ").is_err());
    }

    #[test]
    fn a_keyword_becomes_a_word_pixelfed_links() {
        assert_eq!(hashtag("sushi").as_deref(), Some("#sushi"));
        assert_eq!(
            hashtag("black and white").as_deref(),
            Some("#BlackAndWhite")
        );
        assert_eq!(hashtag("fête d’été").as_deref(), Some("#FêteDÉté"));
        assert_eq!(hashtag("2026"), None);
        assert_eq!(hashtag("…"), None);
    }

    #[test]
    fn a_time_is_written_as_cameras_show_it_and_as_the_server_takes_it() {
        for (seconds, told) in [
            (0.004, "1/250"),
            (1.0 / 8000.0, "1/8000"),
            (0.25, "1/4"),
            (0.3333, "0.33"),
            (2.5, "2.5"),
            (30.0, "30"),
        ] {
            assert_eq!(shutter(seconds), told);
            assert!(is_shutter(told), "{told}");
        }
        for wrong in ["1/0", "1/", "2/3", "1.", "12345", "1/250 s", "-1"] {
            assert!(!is_shutter(wrong), "{wrong}");
        }
    }

    #[test]
    fn what_the_server_would_not_take_of_a_camera_is_named() {
        let fine = Camera {
            camera: "Pentax K1000".to_string(),
            focal_length: "50".to_string(),
            aperture: "2.8".to_string(),
            shutter: "1/125".to_string(),
            iso: "400".to_string(),
            exposure: "-0.67".to_string(),
            ..Camera::default()
        };
        assert_eq!(fine.wrong(), None);
        assert_eq!(Camera::default().wrong(), None);
        let wrong = |change: fn(&mut Camera)| {
            let mut camera = fine.clone();
            change(&mut camera);
            camera.wrong()
        };
        assert_eq!(
            wrong(|camera| camera.lens = "x".repeat(65)),
            Some(CameraField::Lens)
        );
        assert_eq!(
            wrong(|camera| camera.aperture = "f/2".to_string()),
            Some(CameraField::Aperture)
        );
        assert_eq!(
            wrong(|camera| camera.iso = "0".to_string()),
            Some(CameraField::Iso)
        );
        assert_eq!(
            wrong(|camera| camera.exposure = "NaN".to_string()),
            Some(CameraField::Exposure)
        );
    }

    #[test]
    fn a_town_is_chosen_only_when_its_country_leaves_no_doubt() {
        let spot = |id, country: &str| Spot {
            id,
            name: "Paris".to_string(),
            region: String::new(),
            country: country.to_string(),
        };
        let taken_at = |country: &str| PlaceName {
            country: country.to_string(),
            city: "Paris".to_string(),
            district: String::new(),
        };
        let both = [spot(1, "United States"), spot(2, "France")];
        assert_eq!(same_place(&both, &taken_at("France")), Some(1));
        assert_eq!(same_place(&both, &taken_at("Frankreich")), None);
        assert_eq!(same_place(&both[1..], &taken_at("Frankreich")), Some(0));
        assert_eq!(same_place(&[], &taken_at("France")), None);
    }

    #[test]
    fn what_a_server_says_is_wrong_is_told() {
        let told = refusal(
            422,
            &json!({ "message": "Wrong", "errors": { "file": ["The file is too big."] } }),
        );
        assert_eq!(told, "Pixelfed answered 422: The file is too big.");
        assert_eq!(
            refusal(403, &json!({ "error": "Not here" })),
            "Pixelfed answered 403: Not here"
        );
        assert_eq!(refusal(502, &Value::Null), "Pixelfed answered 502");
    }
}
