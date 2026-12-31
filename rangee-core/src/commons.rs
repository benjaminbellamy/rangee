//! Sharing on Wikimedia Commons (<https://commons.wikimedia.org>), where
//! anyone may see and reuse a photo. Each has a page of its own, named by its
//! title, that says what it shows, who took it, and under which licence.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::NaiveDateTime;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use ureq::unversioned::multipart::{Form, Part};

use crate::folder_db::{FileRecord, FolderDb, listed_exports};
use crate::image_copy::{CopyAs, Metadata, marked_jpeg_of};
use crate::lens_ratio;
use crate::marks::{Borne, Codes, Marks};
use crate::metadata::{read_shot, without_place};
use crate::publish::{Files, Published, files_to_send};
use crate::sign_in::{Said, Waiting};
use crate::{Error, Result, now_utc};

/// The name the albums keep of this service.
pub const NAME: &str = "commons";
/// The same for the site made to try on: what is there is not on Commons.
pub const TEST_NAME: &str = "commons-test";
/// How long to wait for the server to be reached. Sending a photo has no
/// limit: it takes minutes on a slow line.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How well a photo is kept that has to be made a JPEG: Commons is where the
/// best there is of it is to be.
const QUALITY: u8 = 95;
/// The most bytes in the name of a file, which its title is.
const NAME_BYTES: usize = 240;
/// The page the browser comes back to: Wikimedia refuses an address that ends
/// at the port.
const BACK: &str = "/connected";
const EXTENSION: &str = ".jpg";
/// The most letters Commons takes in a caption.
pub const CAPTION_LETTERS: usize = 250;
/// How many times a photo is sent when Wikimedia says that they come too
/// fast: the last wait is then of four minutes.
const TRIES: usize = 6;
/// How often it is looked at, while waiting, whether to stop.
const STOP_SEEN: Duration = Duration::from_millis(200);
/// The property of Wikidata that holds the picture of a subject.
const PICTURE: &str = "P18";
/// How the names of the banners of WikiPortraits start.
const BANNER: &str = "WikiPortraits ";
/// The most a search proposes.
const FOUND_MOST: &str = "7";

fn refused(reason: impl Into<String>) -> Error {
    Error::Publishing(reason.into())
}

fn failed(error: ureq::Error) -> Error {
    refused(error.to_string())
}

/// Where photos go, and where accounts are signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// What the albums call it: [`NAME`] or [`TEST_NAME`].
    pub service: &'static str,
    /// The address of the wiki.
    pub wiki: String,
    /// Where subjects are searched for.
    pub wikidata: String,
    /// The wiki whose categories are proposed: the site to try on has few.
    pub categories: String,
    /// The address of the wiki that knows the accounts.
    pub accounts: String,
    /// What Wikimedia calls rangée. No secret: that the key asked for goes
    /// to who asked is proven otherwise.
    pub client: String,
    /// Where rangée listens for the browser to come back: Wikimedia sends it
    /// nowhere else, once told.
    pub port: u16,
    /// How long to wait the first time it says that photos come too fast;
    /// twice as long each time after.
    pub wait: Duration,
    /// What rangée says it is, as Wikimedia wants programs to.
    pub identity: String,
}

/// What lets rangée act for an account: a key that lasts a few hours, and
/// what the next one is asked for with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    access: String,
    refresh: String,
}

impl Keys {
    /// As one text, for the keyring.
    pub fn to_text(&self) -> String {
        json!({ "access": self.access, "refresh": self.refresh }).to_string()
    }

    /// `None` for a text that [`Keys::to_text`] did not write.
    pub fn parse(text: &str) -> Option<Keys> {
        let kept: Value = serde_json::from_str(text).ok()?;
        Some(Keys {
            access: kept["access"].as_str()?.to_string(),
            refresh: kept["refresh"].as_str()?.to_string(),
        })
    }

    fn given(answer: &Value) -> Result<Keys> {
        let text = |name: &str| answer[name].as_str().map(str::to_string);
        match (text("access_token"), text("refresh_token")) {
            (Some(access), Some(refresh)) => Ok(Keys { access, refresh }),
            _ => Err(refused("Wikimedia gave no key")),
        }
    }
}

struct Line {
    agent: ureq::Agent,
    site: Site,
}

type Answered = std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>;

/// What Wikimedia says is wrong, from what it answered.
fn refusal(status: u16, answer: &Value) -> String {
    let message = answer["error"]["info"]
        .as_str()
        .or_else(|| answer["error_description"].as_str())
        .or_else(|| answer["httpReason"].as_str())
        .or_else(|| answer["error"].as_str())
        .unwrap_or_default();
    match message {
        "" => format!("Wikimedia answered {status}"),
        message => format!("Wikimedia answered: {message}"),
    }
}

impl Line {
    fn to(site: Site) -> Line {
        Line {
            agent: ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT_TIMEOUT))
                // What is wrong is in what is answered.
                .http_status_as_error(false)
                .user_agent(&site.identity)
                .build()
                .into(),
            site,
        }
    }

    fn answered(&self, response: Answered) -> Result<(u16, Value)> {
        let mut response = response.map_err(failed)?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(failed)?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }

    /// The answer to a question that must be accepted. The wiki also says
    /// no in answers that look like a yes.
    fn accepted(&self, response: Answered) -> Result<Value> {
        let (status, answer) = self.answered(response)?;
        Line::agreed(status, answer)
    }

    fn agreed(status: u16, answer: Value) -> Result<Value> {
        if status >= 400 || !answer["error"].is_null() || answer.is_null() {
            return Err(refused(refusal(status, &answer)));
        }
        Ok(answer)
    }

    /// The answer to a question that must be accepted, asked again after a
    /// while when Wikimedia says that they come too fast. `None` once
    /// stopped.
    fn accepted_in_time(
        &self,
        stop: &AtomicBool,
        waits: &dyn Fn(Duration),
        ask: impl Fn() -> Result<Answered>,
    ) -> Result<Option<Value>> {
        let mut wait = self.site.wait;
        for _ in 1..TRIES {
            let (status, answer) = self.answered(ask()?)?;
            if status != 429 && answer["error"]["code"] != "ratelimited" {
                return Line::agreed(status, answer).map(Some);
            }
            waits(wait);
            let until = Instant::now() + wait;
            while Instant::now() < until {
                if stop.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                thread::sleep(wait.min(STOP_SEEN));
            }
            wait *= 2;
        }
        self.accepted(ask()?).map(Some)
    }

    fn api(&self) -> String {
        format!("{}/w/api.php", self.site.wiki)
    }

    fn sign_in(&self, page: &str) -> String {
        format!("{}/w/rest.php/oauth2/{page}", self.site.accounts)
    }
}

/// rangée, waiting for the user to say yes in their browser.
pub struct Connecting {
    line: Line,
    waiting: Waiting,
    /// Only who holds it gets the key, whoever sees the code pass.
    proof: String,
}

impl Connecting {
    pub fn start(site: Site) -> Result<Connecting> {
        let mut bytes = [0; 48];
        getrandom::fill(&mut bytes).map_err(|error| refused(error.to_string()))?;
        Ok(Connecting {
            waiting: Waiting::soon_on(site.port, BACK)?,
            line: Line::to(site),
            proof: URL_SAFE_NO_PAD.encode(bytes),
        })
    }

    /// The page where the user says yes.
    pub fn page(&self) -> String {
        format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&state={}&code_challenge={}&code_challenge_method=S256",
            self.line.sign_in("authorize"),
            self.line.site.client,
            self.waiting.back_in_address(),
            self.waiting.mark,
            URL_SAFE_NO_PAD.encode(Sha256::digest(&self.proof)),
        )
    }

    /// Waits for the user to answer on that page, and returns the keys then
    /// given: `None` when they said no, or when it was stopped.
    pub fn keys(&self, said: &Said, stop: &AtomicBool) -> Result<Option<Keys>> {
        self.waiting.answer(said, stop, |code| {
            let given = self.line.accepted(
                self.line
                    .agent
                    .post(self.line.sign_in("access_token"))
                    .send_form([
                        ("grant_type", "authorization_code"),
                        ("client_id", &self.line.site.client),
                        ("redirect_uri", &self.waiting.back),
                        ("code", code),
                        ("code_verifier", &self.proof),
                        ("code_challenge_method", "S256"),
                    ]),
            )?;
            Keys::given(&given)
        })
    }
}

/// The licences proposed for one's own photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Licence {
    /// Reuse with the author named, under the same licence.
    #[default]
    BySa4,
    /// Reuse with the author named.
    By4,
    /// Reuse in any way.
    Zero,
}

impl Licence {
    pub const ALL: [Licence; 3] = [Licence::BySa4, Licence::By4, Licence::Zero];

    /// As Commons calls it.
    pub fn code(self) -> &'static str {
        match self {
            Licence::BySa4 => "cc-by-sa-4.0",
            Licence::By4 => "cc-by-4.0",
            Licence::Zero => "cc-zero",
        }
    }

    pub fn parse(code: &str) -> Option<Licence> {
        Licence::ALL
            .into_iter()
            .find(|licence| licence.code() == code)
    }

    /// Its name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Licence::BySa4 => "CC BY-SA 4.0",
            Licence::By4 => "CC BY 4.0",
            Licence::Zero => "CC0",
        }
    }
}

/// What is said of a photo in a language, given by its code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub language: String,
    /// One line on what the photo shows. Commons gives it away under CC0,
    /// whatever the licence of the photo.
    pub caption: String,
    /// The longer text; the caption when it is empty.
    pub description: String,
}

/// Something that a search found, or that was chosen of it: a subject of
/// Wikidata, by its number, or a category of Commons, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub name: String,
    /// What Wikidata says of it, to tell those of one name apart.
    pub what: String,
}

/// A photo to share, and all its page is to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The album, by its place on the drive.
    pub folder: String,
    pub stem: String,
    pub title: String,
    /// One for each language.
    pub texts: Vec<Told>,
    /// Who and what is on the photo.
    pub subjects: Vec<Found>,
    /// Those of the subjects, by their numbers, whose page on Wikidata is to
    /// show this photo.
    pub shown_for: Vec<String>,
    pub categories: Vec<Found>,
    /// The events of WikiPortraits it was taken at, by the banners Commons
    /// has for them.
    pub events: Vec<Found>,
    /// When it was taken, as typed; empty when nobody knows.
    pub taken: String,
    /// How the author is to be named.
    pub author: String,
    pub licence: Licence,
    /// Latitude and longitude. `None` also takes the place out of the file.
    pub position: Option<(f64, f64)>,
    /// Whether a code no one sees is hidden in the photo, which is then sent
    /// as a JPEG made of it.
    pub hidden_code: bool,
}

/// Why a title cannot name a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrongTitle {
    Empty,
    TooLong,
    /// It holds this sign, that no title may.
    Sign(char),
}

const FORBIDDEN: &str = "#<>[]|{}:/\\";

/// A title as Commons keeps it: single spaces, and no extension, which
/// rangée adds.
fn tidy(title: &str) -> String {
    let title = title.replace('_', " ");
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let bare = [".jpg", ".jpeg"].into_iter().find_map(|extension| {
        let at = title.len().checked_sub(extension.len())?;
        title
            .get(at..)?
            .eq_ignore_ascii_case(extension)
            .then(|| title[..at].trim_end().to_string())
    });
    bare.unwrap_or(title)
}

/// The name of the file of this title on Commons, that starts all of them
/// with a capital.
pub fn file_name(title: &str) -> String {
    let title = tidy(title);
    let mut letters = title.chars();
    let first = letters.next().map(|first| match first.to_uppercase() {
        capital if capital.len() == 1 => capital.to_string(),
        _ => first.to_string(),
    });
    format!(
        "{}{}{EXTENSION}",
        first.unwrap_or_default(),
        letters.as_str()
    )
}

/// What is wrong with a title, if anything is.
pub fn wrong_title(title: &str) -> Option<WrongTitle> {
    let title = tidy(title);
    if title.is_empty() {
        return Some(WrongTitle::Empty);
    }
    if let Some(sign) = title
        .chars()
        .find(|sign| FORBIDDEN.contains(*sign) || sign.is_control())
    {
        return Some(WrongTitle::Sign(sign));
    }
    // A percent sign before two digits stands for another sign in an
    // address, three tildes for a signature.
    let bytes = title.as_bytes();
    let stands_for = |three: &[u8]| {
        three[0] == b'%' && three[1].is_ascii_hexdigit() && three[2].is_ascii_hexdigit()
    };
    if bytes.windows(3).any(stands_for) {
        return Some(WrongTitle::Sign('%'));
    }
    if title.contains("~~~") {
        return Some(WrongTitle::Sign('~'));
    }
    (title.len() + EXTENSION.len() > NAME_BYTES).then_some(WrongTitle::TooLong)
}

/// A title made of a text that says what a photo shows, and of its date so
/// that others like it have another one. Empty without a text.
pub fn title_from(text: &str, taken_at: Option<NaiveDateTime>) -> String {
    /// Longer ones are hard to read in lists.
    const LETTERS: usize = 120;
    let first = text.lines().next().unwrap_or_default();
    let clean: String = first
        .chars()
        .map(|sign| match FORBIDDEN.contains(sign) || sign.is_control() {
            true => ' ',
            false => sign,
        })
        .collect();
    let clean = tidy(&clean);
    let mut title = String::new();
    for word in clean.split(' ') {
        if title.chars().count() + word.chars().count() >= LETTERS {
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    let title = title.trim_end_matches(['.', ',', ';']);
    match taken_at {
        Some(at) if !title.is_empty() => format!("{title}, {}", at.format("%Y-%m-%d")),
        _ => title.to_string(),
    }
}

/// A text as the wiki is to show it: letter for letter, whatever its signs
/// mean there.
fn as_is(text: &str) -> String {
    let mut shown = String::new();
    for sign in text.trim().chars() {
        match sign {
            '&' | '<' | '>' | '[' | ']' | '{' | '}' | '|' | '~' | '\'' => {
                shown.push_str(&format!("&#{};", u32::from(sign)));
            }
            '\n' => shown.push_str("<br>"),
            '\r' => {}
            _ => shown.push(sign),
        }
    }
    shown
}

/// The text of the page of a photo, for the account of this name.
fn page_text(page: &Page, account: &str) -> String {
    let description: String = page
        .texts
        .iter()
        .map(|told| {
            let text = match told.description.trim() {
                "" => &told.caption,
                text => text,
            };
            format!("{{{{{}|1={}}}}}", told.language, as_is(text))
        })
        .collect();
    let categories: String = page
        .categories
        .iter()
        .map(|category| format!("\n[[Category:{}]]", category.name))
        .collect();
    // A banner also puts the photo in the category of its event.
    let banners: String = page
        .events
        .iter()
        .map(|event| format!("{{{{{}}}}}\n", event.id))
        .collect();
    let taken = match page.taken.trim() {
        "" => "{{Other date|?}}".to_string(),
        taken => as_is(taken),
    };
    let author = match page.author.trim() {
        "" => account,
        author => author,
    };
    let place = page
        .position
        .map_or(String::new(), |(latitude, longitude)| {
            format!("{{{{Location|{latitude:.6}|{longitude:.6}}}}}\n")
        });
    format!(
        "=={{{{int:filedesc}}}}==\n\
         {{{{Information\n\
         |description={description}\n\
         |date={taken}\n\
         |source={{{{own}}}}\n\
         |author=[[User:{account}|{author}]]\n\
         }}}}\n\
         {place}{banners}\n\
         =={{{{int:license-header}}}}==\n\
         {{{{self|{licence}}}}}\n{categories}",
        author = as_is(author),
        licence = page.licence.code(),
    )
}

/// Something of Wikidata, as a value.
fn item(id: &str) -> Value {
    json!({ "type": "wikibase-entityid", "value": { "entity-type": "item", "id": id } })
}

fn claim(property: &str, value: Value) -> Value {
    json!({
        "type": "statement",
        "rank": "normal",
        "mainsnak": { "snaktype": "value", "property": property, "datavalue": value },
    })
}

/// The day, month or year a date starts with, as Wikidata writes it. `None`
/// for a date told in words.
fn time_of(taken: &str) -> Option<Value> {
    let start = taken.split([' ', 'T']).next().unwrap_or_default();
    let whole = match start.len() {
        4 => format!("{start}-01-01"),
        7 => format!("{start}-01"),
        _ => start.to_string(),
    };
    chrono::NaiveDate::parse_from_str(&whole, "%Y-%m-%d").ok()?;
    let (time, precision) = match start.len() {
        4 => (format!("{start}-00-00"), 9),
        7 => (format!("{start}-00"), 10),
        10 => (start.to_string(), 11),
        _ => return None,
    };
    Some(json!({ "type": "time", "value": {
        "time": format!("+{time}T00:00:00Z"),
        "timezone": 0,
        "before": 0,
        "after": 0,
        "precision": precision,
        "calendarmodel": "http://www.wikidata.org/entity/Q1985727",
    } }))
}

/// What Commons keeps of a photo as data, beside its page: the captions, and
/// when `with_claims` its subjects, licence, author, date and place, in the
/// properties of Wikidata.
fn data_of(page: &Page, account: &str, with_claims: bool) -> Value {
    let labels: serde_json::Map<String, Value> = page
        .texts
        .iter()
        .map(|told| {
            let label = json!({ "language": told.language, "value": told.caption.trim() });
            (told.language.clone(), label)
        })
        .collect();
    let mut data = json!({ "labels": labels });
    if !with_claims {
        return data;
    }
    // Depicts.
    let mut claims: Vec<Value> = page
        .subjects
        .iter()
        .map(|subject| claim("P180", item(&subject.id)))
        .collect();
    // Copyright licence, and copyright status: CC0 gives the rights up.
    let (licence, status) = match page.licence {
        Licence::BySa4 => ("Q18199165", "Q50423863"),
        Licence::By4 => ("Q20007257", "Q50423863"),
        Licence::Zero => ("Q6938433", "Q88088423"),
    };
    claims.push(claim("P275", item(licence)));
    claims.push(claim("P6216", item(status)));
    // Source: original creation by the uploader.
    claims.push(claim("P7482", item("Q66458942")));
    // Creator: nobody Wikidata knows, but a name and an account.
    let author = match page.author.trim() {
        "" => account,
        author => author,
    };
    let text = |property: &str, text: &str| {
        json!([{
            "snaktype": "value",
            "property": property,
            "datavalue": { "type": "string", "value": text },
        }])
    };
    claims.push(json!({
        "type": "statement",
        "rank": "normal",
        "mainsnak": { "snaktype": "somevalue", "property": "P170" },
        "qualifiers": { "P2093": text("P2093", author), "P4174": text("P4174", account) },
    }));
    // Inception.
    claims.extend(time_of(page.taken.trim()).map(|time| claim("P571", time)));
    // Coordinates of the point of view.
    claims.extend(page.position.map(|(latitude, longitude)| {
        claim(
            "P1259",
            json!({ "type": "globecoordinate", "value": {
                "latitude": latitude,
                "longitude": longitude,
                "precision": 0.000001,
                "globe": "http://www.wikidata.org/entity/Q2",
            } }),
        )
    }));
    data["claims"] = claims.into();
    data
}

/// What the files of a photo say of when and where it was taken: the first
/// that knows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Taken {
    pub at: Option<NaiveDateTime>,
    pub position: Option<(f64, f64)>,
}

fn files_of(dir: &Path, stem: &str) -> Result<Vec<FileRecord>> {
    FolderDb::open_read_only(dir)?
        .files_by_photo()?
        .into_iter()
        .find(|files| files[0].stem == stem)
        .ok_or_else(|| Error::NoSuchPhoto {
            album: dir.to_path_buf(),
            stem: stem.to_string(),
        })
}

impl Taken {
    pub fn of(dir: &Path, stem: &str) -> Result<Taken> {
        let mut taken = Taken::default();
        for file in files_of(dir, stem)? {
            let path = dir.join(&file.name);
            let shot = read_shot(&path).map_err(Error::io(&path))?;
            taken.at = taken.at.or(shot.taken_at);
            taken.position = taken.position.or(shot.position);
        }
        Ok(taken)
    }
}

/// The picture to send of a photo file: the file itself when it is a JPEG
/// that shows as it should, a JPEG made of it otherwise. The inner `Err` says
/// why there is none.
fn picture_of(
    path: &Path,
    with_place: bool,
    code: Option<&str>,
) -> Result<std::result::Result<Vec<u8>, String>> {
    let own = std::fs::read(path).map_err(Error::io(path))?;
    let as_it_is = code.is_none() && own.starts_with(&[0xFF, 0xD8]);
    if as_it_is && lens_ratio::copy_put_right(path)?.is_none() {
        if with_place {
            return Ok(Ok(own));
        }
        if let Some(bare) = without_place(&own) {
            return Ok(Ok(bare));
        }
    }
    let copy = CopyAs {
        longest: None,
        quality: QUALITY,
        metadata: match with_place {
            true => Metadata::All,
            false => Metadata::AllButPlace,
        },
    };
    let unseen = Marks::unseen();
    let marks = code.map(|code| Borne {
        marks: &unseen,
        code: Some(code),
        author: None,
    });
    Ok(marked_jpeg_of(path, &copy, marks)?.ok_or_else(|| "it holds no picture".to_string()))
}

/// A photo now on Commons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    /// The address of its page.
    pub link: String,
    /// Why Commons did not take the captions and the data, if it did not.
    pub without_data: Option<String>,
    /// The subjects whose page on Wikidata was not given the photo as asked,
    /// each with why.
    pub not_shown_for: Vec<String>,
}

/// A subject that Wikidata lacks, to create there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSubject {
    pub name: String,
    /// What it is, in a few words, to tell it from others of its name.
    pub what: String,
    /// The language both are in, by its code.
    pub language: String,
    pub is_person: bool,
}

/// An account on Commons.
pub struct Commons {
    line: Line,
    key: String,
    name: String,
    /// Told how long it waits before it asks again.
    waits: Box<dyn Fn(Duration)>,
}

impl Commons {
    /// Opens an account with the keys kept. When the key is too old, a new
    /// one is asked for: the keys returned are then to be kept, the others
    /// open nothing any longer.
    pub fn open(site: Site, keys: &Keys) -> Result<(Commons, Option<Keys>)> {
        let line = Line::to(site);
        if let Some(name) = name_of(&line, &keys.access)? {
            let key = format!("Bearer {}", keys.access);
            return Ok((
                Commons {
                    line,
                    key,
                    name,
                    waits: Box::new(|_| {}),
                },
                None,
            ));
        }
        let given = line.accepted(line.agent.post(line.sign_in("access_token")).send_form([
            ("grant_type", "refresh_token"),
            ("client_id", &line.site.client),
            ("refresh_token", &keys.refresh),
        ]))?;
        let new = Keys::given(&given)?;
        let name = name_of(&line, &new.access)?
            .ok_or_else(|| refused("Wikimedia refuses the key it just gave"))?;
        let key = format!("Bearer {}", new.access);
        Ok((
            Commons {
                line,
                key,
                name,
                waits: Box::new(|_| {}),
            },
            Some(new),
        ))
    }

    /// The name of the account.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Has this told how long rangée waits, each time Wikimedia says that
    /// photos come too fast.
    pub fn tell_waits(&mut self, tell: impl Fn(Duration) + 'static) {
        self.waits = Box::new(tell);
    }

    /// Leave to write on the wiki at this address.
    fn token(&self, wiki: &str) -> Result<String> {
        let answer = self.line.accepted(
            self.line
                .agent
                .get(format!("{wiki}/w/api.php"))
                .header("Authorization", &self.key)
                .query_pairs([
                    ("action", "query"),
                    ("meta", "tokens"),
                    ("type", "csrf"),
                    ("format", "json"),
                ])
                .call(),
        )?;
        answer["query"]["tokens"]["csrftoken"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| refused("Wikimedia gave no leave to write"))
    }

    /// Asks the wiki at this address to write something.
    fn write(&self, wiki: &str, fields: &[(&str, &str)], token: &str) -> Answered {
        let last = [
            ("format", "json"),
            ("summary", "Written with rangée"),
            ("token", token),
        ];
        self.line
            .agent
            .post(format!("{wiki}/w/api.php"))
            .header("Authorization", &self.key)
            .send_form(fields.iter().copied().chain(last))
    }

    /// Creates a subject in Wikidata, where everyone sees it at once. The
    /// site to try on has none of its own: nothing is created for it.
    pub fn create_subject(&self, new: &NewSubject) -> Result<Found> {
        let site = &self.line.site;
        if site.service != NAME {
            return Err(refused("no subject is created for the test site"));
        }
        let (name, what) = (new.name.trim(), new.what.trim());
        if name.is_empty() || what.is_empty() {
            return Err(refused("a subject needs a name and what it is"));
        }
        let told = |text: &str| {
            let language = &new.language;
            json!({ language: { "language": language, "value": text } })
        };
        // Instance of: human.
        let claims: Vec<Value> = new
            .is_person
            .then(|| claim("P31", item("Q5")))
            .into_iter()
            .collect();
        let data = json!({
            "labels": told(name),
            "descriptions": told(what),
            "claims": claims,
        })
        .to_string();
        let token = self.token(&site.wikidata)?;
        let fields = [
            ("action", "wbeditentity"),
            ("new", "item"),
            ("data", data.as_str()),
        ];
        let answer = self
            .line
            .accepted(self.write(&site.wikidata, &fields, &token))?;
        let id = answer["entity"]["id"]
            .as_str()
            .ok_or_else(|| refused("Wikidata did not say what it created"))?;
        Ok(Found {
            id: id.to_string(),
            name: name.to_string(),
            what: what.to_string(),
        })
    }

    /// Has the page of a subject on Wikidata show a file of Commons, if it
    /// still shows none.
    fn show_for(&self, id: &str, name: &str, stop: &AtomicBool) -> Result<()> {
        if pictured(&self.line, id)? {
            return Err(refused("someone gave it a picture since"));
        }
        let wikidata = &self.line.site.wikidata;
        let token = self.token(wikidata)?;
        let value = json!(name).to_string();
        let fields = [
            ("action", "wbcreateclaim"),
            ("entity", id),
            ("property", PICTURE),
            ("snaktype", "value"),
            ("value", value.as_str()),
        ];
        let written = self.line.accepted_in_time(stop, &self.waits, || {
            Ok(self.write(wikidata, &fields, &token))
        })?;
        written.map(|_| ()).ok_or_else(|| refused("stopped"))
    }

    /// Sends a picture with the text of its page. Returns the address of
    /// the page; `None` when it was stopped before Commons took it.
    fn send(
        &self,
        name: &str,
        picture: &[u8],
        text: &str,
        stop: &AtomicBool,
    ) -> Result<Option<String>> {
        let token = self.token(&self.line.site.wiki)?;
        let form = || -> Result<Form<'_>> {
            Ok(Form::new()
                .text("action", "upload")
                .text("format", "json")
                .text("filename", name)
                .text("comment", "Uploaded with rangée")
                .text("text", text)
                .part(
                    "file",
                    Part::bytes(picture)
                        .file_name("photo.jpg")
                        .mime_str("image/jpeg")
                        .map_err(failed)?,
                )
                // Last: a question cut short is then never taken for a whole one.
                .text("token", &token))
        };
        let answer = self.line.accepted_in_time(stop, &self.waits, || {
            Ok(self
                .line
                .agent
                .post(self.line.api())
                .header("Authorization", &self.key)
                .send(form()?))
        })?;
        let Some(answer) = answer else {
            return Ok(None);
        };
        let upload = &answer["upload"];
        if upload["result"] != "Success" {
            return Err(refused(warned(&upload["warnings"])));
        }
        // It is there: an answer that does not say where is no failure.
        Ok(Some(
            upload["imageinfo"]["descriptionurl"]
                .as_str()
                .map_or_else(|| self.line.site.wiki.clone(), str::to_string),
        ))
    }

    /// Writes the captions and the data of a file that was just sent.
    fn describe(&self, name: &str, data: &Value, stop: &AtomicBool) -> Result<()> {
        let found = page_named(&self.line, name)?;
        let id = found["pageid"]
            .as_u64()
            .ok_or_else(|| refused("the page of the photo is not found"))?;
        let wiki = &self.line.site.wiki;
        let token = self.token(wiki)?;
        let (id, data) = (format!("M{id}"), data.to_string());
        let fields = [
            ("action", "wbeditentity"),
            ("id", id.as_str()),
            ("data", data.as_str()),
        ];
        let written = self
            .line
            .accepted_in_time(stop, &self.waits, || Ok(self.write(wiki, &fields, &token)))?;
        written.map(|_| ()).ok_or_else(|| refused("stopped"))
    }
}

/// The name of the account a key is for; `None` when it opens none.
fn name_of(line: &Line, key: &str) -> Result<Option<String>> {
    let (status, answer) = line.answered(
        line.agent
            .get(line.sign_in("resource/profile"))
            .header("Authorization", format!("Bearer {key}"))
            .call(),
    )?;
    match (status, answer["username"].as_str()) {
        (401, _) => Ok(None),
        (200, Some(name)) => Ok(Some(name.to_string())),
        _ => Err(refused(refusal(status, &answer))),
    }
}

/// What the wiki did not like of a photo, in words.
fn warned(warnings: &Value) -> String {
    let duplicate = &warnings["duplicate"][0];
    if let Some(name) = duplicate.as_str() {
        return format!("Commons already holds this very picture, as {name}");
    }
    if !warnings["exists"].is_null() {
        return "Commons already holds a file of this title".to_string();
    }
    let named: Vec<&str> = warnings
        .as_object()
        .map(|warnings| warnings.keys().map(String::as_str).collect())
        .unwrap_or_default();
    match named.is_empty() {
        true => "Commons did not take the photo".to_string(),
        false => format!("Commons did not take the photo: {}", named.join(", ")),
    }
}

/// What the wiki says of the page of the file called `name`.
fn page_named(line: &Line, name: &str) -> Result<Value> {
    let title = format!("File:{name}");
    let answer = line.accepted(
        line.agent
            .get(line.api())
            .query_pairs([
                ("action", "query"),
                ("titles", title.as_str()),
                ("format", "json"),
                ("formatversion", "2"),
            ])
            .call(),
    )?;
    Ok(answer["query"]["pages"][0].clone())
}

/// Whether nobody took this title on Commons yet. No account is needed.
pub fn is_free(site: Site, title: &str) -> Result<bool> {
    let found = page_named(&Line::to(site), &file_name(title))?;
    if let Some(reason) = found["invalidreason"].as_str() {
        return Err(refused(reason));
    }
    Ok(found["missing"] == true)
}

/// What a search of Wikidata finds for a text, told in this language. No
/// account is needed.
pub fn search_subjects(site: Site, text: &str, language: &str) -> Result<Vec<Found>> {
    let line = Line::to(site);
    let answer = line.accepted(
        line.agent
            .get(format!("{}/w/api.php", line.site.wikidata))
            .query_pairs([
                ("action", "wbsearchentities"),
                ("search", text),
                ("language", language),
                ("uselang", language),
                ("type", "item"),
                ("limit", FOUND_MOST),
                ("format", "json"),
            ])
            .call(),
    )?;
    Ok(answer["search"]
        .as_array()
        .into_iter()
        .flatten()
        .map(found_item)
        .collect())
}

/// One of the things a search of Wikidata found.
fn found_item(found: &Value) -> Found {
    let said = |what: &str| found[what].as_str().unwrap_or_default().to_string();
    let id = said("id");
    Found {
        name: match said("label") {
            empty if empty.is_empty() => id.clone(),
            name => name,
        },
        what: said("description"),
        id,
    }
}

/// Whether the page of a subject on Wikidata shows a picture already.
fn pictured(line: &Line, id: &str) -> Result<bool> {
    let answer = line.accepted(
        line.agent
            .get(format!("{}/w/api.php", line.site.wikidata))
            .query_pairs([
                ("action", "wbgetclaims"),
                ("entity", id),
                ("property", PICTURE),
                ("format", "json"),
            ])
            .call(),
    )?;
    Ok(answer["claims"][PICTURE]
        .as_array()
        .is_some_and(|pictures| !pictures.is_empty()))
}

/// Whether the page of a subject on Wikidata shows a picture already. No
/// account is needed.
pub fn is_pictured(site: Site, id: &str) -> Result<bool> {
    pictured(&Line::to(site), id)
}

/// The events WikiPortraits has a banner for on Commons, whose names hold
/// words that start so. Banners are named in no fixed way, so that one cannot
/// be told from the name of its event. No account is needed.
pub fn search_events(site: Site, text: &str) -> Result<Vec<Found>> {
    let words: String = text
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!(" intitle:{word}*"))
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let line = Line::to(site);
    let answer = line.accepted(
        line.agent
            .get(format!("{}/w/api.php", line.site.categories))
            .query_pairs([
                ("action", "query"),
                ("list", "search"),
                ("srsearch", &format!("intitle:{}{words}", BANNER.trim())),
                // Templates.
                ("srnamespace", "10"),
                ("srlimit", FOUND_MOST),
                ("srprop", ""),
                ("format", "json"),
                ("formatversion", "2"),
            ])
            .call(),
    )?;
    Ok(answer["query"]["search"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|page| page["title"].as_str()?.split_once(':'))
        .map(|(_, banner)| banner)
        // The pages that explain a banner lie under it.
        .filter(|banner| !banner.ends_with("/doc") && !banner.ends_with(".css"))
        .filter_map(|banner| {
            Some(Found {
                id: banner.to_string(),
                name: banner.strip_prefix(BANNER)?.to_string(),
                what: String::new(),
            })
        })
        .collect())
}

/// The categories of Commons whose name starts so. Those only its own
/// upkeep uses are left out. No account is needed.
pub fn search_categories(site: Site, text: &str) -> Result<Vec<Found>> {
    let line = Line::to(site);
    let answer = line.accepted(
        line.agent
            .get(format!("{}/w/api.php", line.site.categories))
            .query_pairs([
                ("action", "query"),
                ("generator", "prefixsearch"),
                ("gpssearch", text),
                ("gpsnamespace", "14"),
                ("gpslimit", FOUND_MOST),
                ("prop", "categoryinfo"),
                ("format", "json"),
                ("formatversion", "2"),
            ])
            .call(),
    )?;
    let mut pages: Vec<&Value> = answer["query"]["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|page| page["categoryinfo"]["hidden"] != true)
        .collect();
    pages.sort_by_key(|page| page["index"].as_u64());
    Ok(pages
        .into_iter()
        .filter_map(|page| page["title"].as_str()?.split_once(':'))
        .map(|(_, name)| Found {
            id: name.to_string(),
            name: name.to_string(),
            what: String::new(),
        })
        .collect())
}

/// Tells which names Commons and Wikidata know. No account is needed. Asked
/// too much, Wikimedia is asked again after a while; `None` once stopped.
pub struct Lookup {
    line: Line,
}

impl Lookup {
    pub fn new(site: Site) -> Lookup {
        Lookup {
            line: Line::to(site),
        }
    }

    fn asked(
        &self,
        address: &str,
        question: &[(&str, &str)],
        stop: &AtomicBool,
    ) -> Result<Option<Value>> {
        self.line.accepted_in_time(stop, &|_| {}, || {
            Ok(self
                .line
                .agent
                .get(format!("{address}/w/api.php"))
                .query_pairs(question.iter().copied())
                .call())
        })
    }

    /// The category of each of these names, or else of its plural, where
    /// Commons has one that holds something and is not only for its own
    /// upkeep.
    pub fn categories(
        &self,
        names: &[String],
        stop: &AtomicBool,
    ) -> Result<Option<Vec<Option<Found>>>> {
        // Signs no title may hold would make one name of two.
        let titles: Vec<Option<String>> = names
            .iter()
            .map(|name| match wrong_title(name) {
                None => {
                    let name = file_name(name);
                    Some(name.trim_end_matches(EXTENSION).to_string())
                }
                Some(_) => None,
            })
            .collect();
        let asked: Vec<String> = titles
            .iter()
            .flatten()
            .flat_map(|title| [format!("Category:{title}"), format!("Category:{title}s")])
            .collect();
        if asked.is_empty() {
            return Ok(Some(vec![None; names.len()]));
        }
        let question = [
            ("action", "query"),
            ("titles", &asked.join("|")),
            ("prop", "categoryinfo"),
            ("format", "json"),
            ("formatversion", "2"),
        ];
        let Some(answer) = self.asked(&self.line.site.categories, &question, stop)? else {
            return Ok(None);
        };
        let there: Vec<&str> = answer["query"]["pages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|page| {
                page["missing"] != true
                    && page["categoryinfo"]["hidden"] != true
                    && page["categoryinfo"]["size"].as_u64() > Some(0)
            })
            .filter_map(|page| page["title"].as_str()?.split_once(':'))
            .map(|(_, name)| name)
            .collect();
        let found = |title: Option<String>| {
            let title = title?;
            [title.clone(), format!("{title}s")]
                .into_iter()
                .find(|title| there.contains(&title.as_str()))
                .map(|name| Found {
                    id: name.clone(),
                    name,
                    what: String::new(),
                })
        };
        Ok(Some(titles.into_iter().map(found).collect()))
    }

    /// What Wikidata first has under this very name in English, told in the
    /// language `told_in`.
    pub fn subject(
        &self,
        name: &str,
        told_in: &str,
        stop: &AtomicBool,
    ) -> Result<Option<Option<Found>>> {
        let question = [
            ("action", "wbsearchentities"),
            ("search", name),
            ("language", "en"),
            ("uselang", told_in),
            ("type", "item"),
            ("limit", "1"),
            ("format", "json"),
        ];
        let answer = self.asked(&self.line.site.wikidata, &question, stop)?;
        Ok(answer.map(|answer| {
            let first = &answer["search"][0];
            let matched = &first["match"];
            let same = matched["type"] == "label"
                && matched["text"]
                    .as_str()
                    .is_some_and(|text| text.to_lowercase() == name.to_lowercase());
            same.then(|| found_item(first))
        }))
    }
}

/// Shares a photo of the drive at `root`, and records it in its album.
/// `None` when it was stopped before it was sent.
pub fn share(
    root: &Path,
    page: &Page,
    account: &Commons,
    cancel: &AtomicBool,
) -> Result<Option<Shared>> {
    if let Some(wrong) = wrong_title(&page.title) {
        return Err(refused(format!("this title cannot be used: {wrong:?}")));
    }
    if page.texts.is_empty() || page.texts.iter().any(|told| told.caption.trim().is_empty()) {
        return Err(refused("a photo is not shared without a caption"));
    }
    let dir = root.join(&page.folder);
    let photo = files_of(&dir, &page.stem)?;
    let files = files_to_send(&dir, &photo, &listed_exports(&dir)?, Files::BestOnly)?;
    let code = match page.hidden_code {
        true => Some(Codes::of(root)?.another()?),
        false => None,
    };
    let picture = match files.first() {
        Some(file) => picture_of(&file.path, page.position.is_some(), code.as_deref())?,
        None => Err("it has no picture file".to_string()),
    }
    .map_err(|reason| refused(format!("{}: {reason}", page.stem)))?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let name = file_name(&page.title);
    let text = page_text(page, account.name());
    let Some(link) = account.send(&name, &picture, &text, cancel)? else {
        return Ok(None);
    };
    // Recorded before anything else is asked: all can see it from now on.
    let folder = FolderDb::open_whatever_the_lock(&dir)?;
    folder.set_published(
        &page.stem,
        &Published {
            service: account.line.site.service.to_string(),
            at: now_utc(),
            link: link.clone(),
            code,
        },
    )?;
    folder.write_manifest_and_state()?;
    // The site to try on knows nothing of the properties of Wikidata.
    let with_claims = account.line.site.service == NAME;
    let why = |error: Error| match error {
        Error::Publishing(reason) => reason,
        error => error.to_string(),
    };
    let without_data = account
        .describe(&name, &data_of(page, account.name(), with_claims), cancel)
        .err()
        .map(why);
    let not_shown_for = page
        .subjects
        .iter()
        .filter(|subject| with_claims && page.shown_for.contains(&subject.id))
        .filter_map(|subject| {
            let error = account.show_for(&subject.id, &name, cancel).err()?;
            Some(format!("{}: {}", subject.name, why(error)))
        })
        .collect();
    Ok(Some(Shared {
        link,
        without_data,
        not_shown_for,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_no_file_can_have_is_told() {
        assert_eq!(wrong_title("Lake at dawn"), None);
        assert_eq!(wrong_title(" .jpg "), Some(WrongTitle::Empty));
        assert_eq!(wrong_title("Paris: a lake"), Some(WrongTitle::Sign(':')));
        assert_eq!(wrong_title("a%20b"), Some(WrongTitle::Sign('%')));
        assert_eq!(wrong_title("100% wool"), None);
        assert_eq!(wrong_title("by me ~~~~"), Some(WrongTitle::Sign('~')));
        // The most is counted in bytes, the extension with them.
        assert_eq!(wrong_title(&"é".repeat(118)), None);
        assert_eq!(wrong_title(&"é".repeat(119)), Some(WrongTitle::TooLong));
    }

    #[test]
    fn a_file_is_named_as_commons_names_it() {
        assert_eq!(file_name(" été  au_lac.JPG "), "Été au lac.jpg");
        assert_eq!(file_name("Lake"), file_name("lake"));
        assert_ne!(file_name("Big Lake"), file_name("Big lake"));
        // Two letters would take the place of one.
        assert_eq!(file_name("ßa"), "ßa.jpg");
    }

    #[test]
    fn a_title_is_proposed_from_what_is_said_and_the_date() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 8, 12)
            .unwrap()
            .and_hms_opt(20, 22, 40);
        assert_eq!(
            title_from("A lake: at dawn.\nMore", day),
            "A lake at dawn, 2026-08-12"
        );
        assert_eq!(title_from("Lake", None), "Lake");
        assert_eq!(title_from("", day), "");
        let long = title_from(&"word ".repeat(60), day);
        assert_eq!(wrong_title(&long), None);
        assert!(long.starts_with("word word") && long.ends_with("word, 2026-08-12"));
    }

    #[test]
    fn the_page_says_all_and_no_sign_typed_breaks_it() {
        let mut page = Page {
            folder: String::new(),
            stem: String::new(),
            title: "Lake".to_string(),
            texts: vec![Told {
                language: "fr".to_string(),
                caption: "Un lac".to_string(),
                description: "Un {{lac}} | l'été\nle soir".to_string(),
            }],
            subjects: Vec::new(),
            shown_for: Vec::new(),
            categories: Vec::new(),
            events: Vec::new(),
            taken: "2026-08-12 20:22:40".to_string(),
            author: "Ada L.".to_string(),
            licence: Licence::BySa4,
            position: Some((43.5, -5.25)),
            hidden_code: false,
        };
        assert_eq!(
            page_text(&page, "Ada"),
            "=={{int:filedesc}}==\n\
             {{Information\n\
             |description={{fr|1=Un &#123;&#123;lac&#125;&#125; &#124; l&#39;été<br>le soir}}\n\
             |date=2026-08-12 20:22:40\n\
             |source={{own}}\n\
             |author=[[User:Ada|Ada L.]]\n\
             }}\n\
             {{Location|43.500000|-5.250000}}\n\
             \n\
             =={{int:license-header}}==\n\
             {{self|cc-by-sa-4.0}}\n"
        );
        page.texts[0].description.clear();
        page.texts.push(Told {
            language: "en".to_string(),
            caption: "A lake".to_string(),
            description: String::new(),
        });
        page.categories = ["Lakes", "Evenings"]
            .map(|name| Found {
                id: name.to_string(),
                name: name.to_string(),
                what: String::new(),
            })
            .to_vec();
        page.events = vec![Found {
            id: "WikiPortraits 2026 WFC".to_string(),
            name: "2026 WFC".to_string(),
            what: String::new(),
        }];
        page.taken.clear();
        page.author.clear();
        page.position = None;
        page.licence = Licence::Zero;
        let text = page_text(&page, "Ada");
        assert!(
            text.contains("|description={{fr|1=Un lac}}{{en|1=A lake}}\n|date={{Other date|?}}\n")
        );
        assert!(text.contains("[[User:Ada|Ada]]"));
        assert!(!text.contains("Location"));
        assert!(text.contains("}}\n{{WikiPortraits 2026 WFC}}\n\n=="));
        assert!(text.ends_with("{{self|cc-zero}}\n\n[[Category:Lakes]]\n[[Category:Evenings]]"));
    }

    #[test]
    fn a_date_is_as_exact_as_it_was_typed() {
        let exact = |taken: &str| {
            time_of(taken).map(|time| {
                let value = &time["value"];
                let time = value["time"].as_str().unwrap().to_string();
                (time, value["precision"].as_u64().unwrap())
            })
        };
        let day = Some(("+2026-08-12T00:00:00Z".to_string(), 11));
        assert_eq!(exact("2026-08-12 20:22:40"), day);
        assert_eq!(
            exact("2026-08"),
            Some(("+2026-08-00T00:00:00Z".to_string(), 10))
        );
        assert_eq!(
            exact("2026"),
            Some(("+2026-00-00T00:00:00Z".to_string(), 9))
        );
        for told in ["", "summer 2026", "2026-13-01", "about", "2026-8-1"] {
            assert_eq!(exact(told), None, "{told}");
        }
    }

    #[test]
    fn keys_are_read_back_as_they_were_kept() {
        let keys = Keys {
            access: "a.b.c".to_string(),
            refresh: "d".to_string(),
        };
        assert_eq!(Keys::parse(&keys.to_text()), Some(keys));
        assert_eq!(Keys::parse("something else"), None);
    }
}
