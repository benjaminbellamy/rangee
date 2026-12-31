//! Publishing to Immich (<https://immich.app>), a photo server people run
//! themselves, through the interface its versions 3.4.3 and 4.0.0
//! describe: an address, and a key the user makes in their account there.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use ureq::unversioned::multipart::{Form, Part};

use crate::hash::{CHUNK_SIZE, to_hex};
use crate::image_copy::{CopyAs, Metadata, marked_jpeg_of};
use crate::lens_ratio;
use crate::marks::{Borne, Marks};
use crate::names::split_extension;
use crate::publish::{Destination, NotPublished, Outgoing, OutgoingFile, Sends, Sent, Service};
use crate::rights::Rights;
use crate::xmp::{Annotations, DC, RDF, XMP, escaped, packet};
use crate::{Error, Result};

/// The name the albums keep of this service.
pub const NAME: &str = "immich";
const DIGIKAM: &str = "http://www.digikam.org/ns/1.0/";
/// How long to wait for the server to be reached. Sending a file has no
/// limit: a raw file on a slow line takes minutes.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// What an account holds, at a glance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Its photos and films.
    pub count: u64,
    /// The small pictures of its latest ones, the latest first, as the
    /// server makes them.
    pub latest: Vec<Vec<u8>>,
}

/// An album of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAlbum {
    /// What Immich calls it.
    pub id: String,
    pub name: String,
    /// The photos and films in it.
    pub count: u64,
}

/// Of the copies sent in place of the files.
pub const COPY_QUALITY: u8 = 95;

/// An account on an Immich server.
pub struct Immich {
    agent: ureq::Agent,
    address: String,
    key: String,
    rights: Option<Rights>,
    marks: Option<Marks>,
    largest: Option<u32>,
    quality: u8,
}

/// Told by its first bytes: raw files are not read whole for it.
fn is_jpeg(file: &Path) -> Result<bool> {
    let mut first = Vec::new();
    File::open(file)
        .and_then(|file| file.take(2).read_to_end(&mut first))
        .map_err(Error::io(file))?;
    Ok(first == [0xFF, 0xD8])
}

fn failed(error: ureq::Error) -> Error {
    Error::Publishing(error.to_string())
}

/// What a server says is wrong, from what it answered.
fn refusal(status: u16, answer: &Value) -> String {
    let message = match &answer["message"] {
        Value::String(message) => message.clone(),
        Value::Array(messages) => messages
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("; "),
        _ => String::new(),
    };
    if message.is_empty() {
        format!("Immich answered {status}")
    } else {
        format!("Immich answered {status}: {message}")
    }
}

/// The address of a server as it is typed, without what follows it when
/// it was copied from the address of its interface.
fn tidy(address: &str) -> String {
    let address = address.trim().trim_end_matches('/');
    address
        .strip_suffix("/api")
        .unwrap_or(address)
        .trim_end_matches('/')
        .to_string()
}

/// The SHA-1 of a file, in hexadecimal: what Immich tells files by.
fn sha1_of(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(Error::io(path))?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; CHUNK_SIZE];
    loop {
        let read = file.read(&mut buffer).map_err(Error::io(path))?;
        if read == 0 {
            return Ok(to_hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

/// A time of a file as Immich wants it.
fn time_of(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .unwrap_or_default()
        .to_rfc3339()
}

/// What is said of a photo, as an XMP text in the fields Immich reads: the
/// caption, the stars, and as tags the keywords then the people. Nothing
/// when nothing is said that Immich reads.
pub fn sidecar_for(said: &Annotations) -> Option<String> {
    let mut tags: Vec<&String> = Vec::new();
    for tag in said.keywords.iter().chain(&said.people) {
        if !tags.iter().any(|kept| kept.eq_ignore_ascii_case(tag)) {
            tags.push(tag);
        }
    }
    if said.stars == 0 && said.caption.is_empty() && tags.is_empty() {
        return None;
    }
    let mut rating = String::new();
    if said.stars > 0 {
        rating = format!(" xmp:Rating=\"{}\"", said.stars);
    }
    let mut lists = String::new();
    if !said.caption.is_empty() {
        lists.push_str(&format!(
            "   <dc:description>\n    <rdf:Alt>\n     <rdf:li xml:lang=\"x-default\">{}</rdf:li>\n    </rdf:Alt>\n   </dc:description>\n",
            escaped(&said.caption)
        ));
    }
    if !tags.is_empty() {
        lists.push_str("   <digiKam:TagsList>\n    <rdf:Seq>\n");
        for tag in tags {
            lists.push_str(&format!("     <rdf:li>{}</rdf:li>\n", escaped(tag)));
        }
        lists.push_str("    </rdf:Seq>\n   </digiKam:TagsList>\n");
    }
    Some(packet(&format!(
        "  <rdf:Description rdf:about=\"\"\n    \
         xmlns:rdf=\"{RDF}\"\n    \
         xmlns:xmp=\"{XMP}\"\n    \
         xmlns:dc=\"{DC}\"\n    \
         xmlns:digiKam=\"{DIGIKAM}\"\n   {rating}>\n\
         {lists}  \
         </rdf:Description>\n "
    )))
}

/// What became of a file of a photo.
enum Taken {
    /// Immich holds it under this name; `new` when it was just sent.
    Held {
        id: String,
        new: bool,
    },
    LeftOut(String),
}

impl Immich {
    pub fn new(address: &str, key: &str) -> Immich {
        Immich {
            agent: ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT_TIMEOUT))
                // What the server says is wrong is in what it answers.
                .http_status_as_error(false)
                .build()
                .into(),
            address: tidy(address),
            key: key.trim().to_string(),
            rights: None,
            marks: None,
            largest: None,
            quality: COPY_QUALITY,
        }
    }

    /// Has the JPEG files sent say this of their author. The others are sent
    /// as they are.
    pub fn signed(self, rights: Option<Rights>) -> Immich {
        Immich { rights, ..self }
    }

    /// Has copies with these marks sent in place of the files.
    pub fn marked(self, marks: Option<Marks>) -> Immich {
        Immich { marks, ..self }
    }

    /// Has copies sent in place of the files, their longer side no more than
    /// this many pixels.
    pub fn no_larger_than(self, largest: Option<u32>) -> Immich {
        Immich { largest, ..self }
    }

    /// Has the copies, where some are sent, made in this quality, from 1 to
    /// 100.
    pub fn of_quality(self, quality: u8) -> Immich {
        Immich { quality, ..self }
    }

    /// What is sent in place of a file, when it is not the file itself.
    fn copy_of(&self, file: &Path, photo: &Outgoing) -> Result<Option<Vec<u8>>> {
        let author = photo.author.as_deref();
        let copy = match self.sends() {
            Sends::Copies | Sends::CodedCopies => {
                let copy = CopyAs {
                    longest: self.largest,
                    quality: self.quality,
                    metadata: Metadata::All,
                };
                // Never sent without the marks that were asked for.
                let borne = self.marks.as_ref().map(|marks| Borne {
                    marks,
                    code: photo.code.as_deref(),
                    author,
                });
                let marked = marked_jpeg_of(file, &copy, borne)?;
                Some(marked.ok_or_else(|| Error::Picture {
                    path: file.to_path_buf(),
                    reason: "it holds no picture to copy".to_string(),
                })?)
            }
            // Immich knows nothing of lenses that squeeze: it is given a
            // copy that shows as it should.
            Sends::Files => lens_ratio::copy_put_right(file)?,
        };
        let Some(rights) = &self.rights else {
            return Ok(copy);
        };
        let jpeg = match copy {
            Some(copy) => copy,
            None if is_jpeg(file)? => fs::read(file).map_err(Error::io(file))?,
            None => return Ok(None),
        };
        let signed = rights.naming([author]).written_in(&jpeg);
        Ok(Some(signed.unwrap_or(jpeg)))
    }

    /// The status and what the server answered; an answer that is not
    /// JSON reads as nothing.
    fn answered(
        &self,
        response: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<(u16, Value)> {
        let mut response = response.map_err(failed)?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(failed)?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }

    /// What the server answers to a question it must accept.
    fn accepted(&self, (status, answer): (u16, Value)) -> Result<Value> {
        if status >= 400 {
            return Err(Error::Publishing(refusal(status, &answer)));
        }
        Ok(answer)
    }

    fn get(&self, path: &str) -> Result<Value> {
        let response = self
            .agent
            .get(format!("{}/api{path}", self.address))
            .header("x-api-key", &self.key)
            .call();
        self.accepted(self.answered(response)?)
    }

    fn send_json(&self, put: bool, path: &str, body: Value) -> Result<Value> {
        let address = format!("{}/api{path}", self.address);
        let request = if put {
            self.agent.put(address)
        } else {
            self.agent.post(address)
        };
        let response = request.header("x-api-key", &self.key).send_json(body);
        self.accepted(self.answered(response)?)
    }

    /// What the server answers in bytes to a question it must accept.
    fn get_bytes(&self, path: &str) -> Result<Vec<u8>> {
        let mut response = self
            .agent
            .get(format!("{}/api{path}", self.address))
            .header("x-api-key", &self.key)
            .call()
            .map_err(failed)?;
        let status = response.status().as_u16();
        let bytes = response.body_mut().read_to_vec().map_err(failed)?;
        if status >= 400 {
            let answer = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            return Err(Error::Publishing(refusal(status, &answer)));
        }
        Ok(bytes)
    }

    /// How much the account holds, and the small pictures of its latest
    /// photos, `pictures` at most, whoever sent them there.
    pub fn glance(&self, pictures: usize) -> Result<Held> {
        let unexpected =
            || Error::Publishing(format!("{} does not answer as Immich does", self.address));
        let count = self.get("/assets/statistics")?["total"]
            .as_u64()
            .ok_or_else(unexpected)?;
        let found = self.send_json(
            false,
            "/search/metadata",
            json!({
                "size": pictures,
                "orderBy": { "field": "fileCreatedAt", "direction": "desc" },
            }),
        )?;
        let mut latest = Vec::new();
        for asset in found["assets"]["items"].as_array().ok_or_else(unexpected)? {
            let id = asset["id"].as_str().ok_or_else(unexpected)?;
            latest.push(self.get_bytes(&format!("/assets/{id}/thumbnail?size=thumbnail"))?);
        }
        Ok(Held { count, latest })
    }

    /// The albums of the account, the last made first.
    pub fn albums(&self) -> Result<Vec<HeldAlbum>> {
        let unexpected =
            || Error::Publishing(format!("{} does not answer as Immich does", self.address));
        let held = self.get("/albums")?;
        let mut albums = Vec::new();
        for album in held.as_array().ok_or_else(unexpected)? {
            let text = |field: &str| album[field].as_str().ok_or_else(unexpected);
            let made = chrono::DateTime::parse_from_rfc3339(text("createdAt")?)
                .map_err(|_| unexpected())?;
            albums.push((
                made,
                HeldAlbum {
                    id: text("id")?.to_string(),
                    name: text("albumName")?.to_string(),
                    count: album["assetCount"].as_u64().ok_or_else(unexpected)?,
                },
            ));
        }
        albums.sort_by_key(|(made, _)| std::cmp::Reverse(*made));
        Ok(albums.into_iter().map(|(_, album)| album).collect())
    }

    /// Puts the files of one photo together, the first on top, and under
    /// them what was sent of it `before`, with all that was under that.
    fn stack(&self, ids: &[String], before: Option<&str>) -> Result<()> {
        if let Some(before) = before {
            let all: Vec<&str> = ids.iter().map(String::as_str).chain([before]).collect();
            let response = self
                .agent
                .post(format!("{}/api/stacks", self.address))
                .header("x-api-key", &self.key)
                .send_json(json!({ "assetIds": all }));
            let answered = self.answered(response)?;
            // Refused as a bad request when the server no longer holds what
            // was sent before: the photo then goes without it.
            if answered.0 != 400 {
                return self.accepted(answered).map(|_| ());
            }
        }
        if ids.len() > 1 {
            self.send_json(false, "/stacks", json!({ "assetIds": ids }))?;
        }
        Ok(())
    }

    /// The version of the server, as `4.0.0`.
    pub fn version(&self) -> Result<String> {
        let version = self.get("/server/version")?;
        match (
            version["major"].as_u64(),
            version["minor"].as_u64(),
            version["patch"].as_u64(),
        ) {
            (Some(major), Some(minor), Some(patch)) => Ok(format!("{major}.{minor}.{patch}")),
            _ => Err(Error::Publishing(format!(
                "{} does not answer as Immich does",
                self.address
            ))),
        }
    }

    /// Sends a file of a photo, unless the server holds it or does not
    /// take its format.
    fn take(&self, file: &OutgoingFile, photo: &Outgoing, sidecar: Option<&str>) -> Result<Taken> {
        let copy = match self.copy_of(&file.path, photo) {
            Err(Error::Picture { reason, .. }) => return Ok(Taken::LeftOut(reason)),
            copy => copy?,
        };
        let (checksum, name) = match &copy {
            Some(copy) => (
                to_hex(&Sha1::digest(copy)),
                format!("{}.jpg", split_extension(&file.name).0),
            ),
            None => (sha1_of(&file.path)?, file.name.clone()),
        };
        let checked = self.send_json(
            false,
            "/assets/bulk-upload-check",
            json!({ "assets": [{ "id": name, "checksum": checksum }] }),
        )?;
        let result = &checked["results"][0];
        if result["action"] == "reject" {
            return Ok(
                match (result["reason"].as_str(), result["assetId"].as_str()) {
                    (Some("duplicate"), Some(_)) if result["isTrashed"] == true => {
                        Taken::LeftOut("it is in the trash of Immich".to_string())
                    }
                    (Some("duplicate"), Some(id)) => Taken::Held {
                        id: id.to_string(),
                        new: false,
                    },
                    (Some("unsupported-format"), _) => {
                        Taken::LeftOut("Immich does not take this format".to_string())
                    }
                    (reason, _) => Taken::LeftOut(format!(
                        "Immich refuses it: {}",
                        reason.unwrap_or("it does not say why")
                    )),
                },
            );
        }
        let (created, modified) = (time_of(file.mtime), time_of(file.mtime));
        let sidecar_name = format!("{name}.xmp");
        let mut form = Form::new()
            .part(
                "assetData",
                match &copy {
                    Some(copy) => Part::bytes(copy),
                    None => Part::file(&file.path).map_err(Error::io(&file.path))?,
                }
                .file_name(&name),
            )
            // Immich reads the date of the photo in the file itself; these
            // are what it falls back on.
            .text("fileCreatedAt", &created)
            .text("fileModifiedAt", &modified);
        if let Some(sidecar) = sidecar {
            form = form.part(
                "sidecarData",
                Part::bytes(sidecar.as_bytes())
                    .file_name(&sidecar_name)
                    .mime_str("application/xml")
                    .map_err(failed)?,
            );
        }
        let response = self
            .agent
            .post(format!("{}/api/assets", self.address))
            .header("x-api-key", &self.key)
            .header("x-immich-checksum", &checksum)
            .send(form);
        let (status, answer) = self.answered(response)?;
        match (status, answer["id"].as_str()) {
            (200 | 201, Some(id)) => Ok(Taken::Held {
                id: id.to_string(),
                new: answer["status"] != "duplicate",
            }),
            // The key is refused, or the server is in trouble: the next
            // file would fare no better.
            (401 | 403 | 500.., _) => Err(Error::Publishing(refusal(status, &answer))),
            _ => Ok(Taken::LeftOut(refusal(status, &answer))),
        }
    }
}

impl Service for Immich {
    fn name(&self) -> &'static str {
        NAME
    }

    fn sends(&self) -> Sends {
        match (&self.marks, self.largest) {
            (None, None) => Sends::Files,
            (Some(marks), _) if marks.coded() => Sends::CodedCopies,
            _ => Sends::Copies,
        }
    }

    fn shows(&self, link: &str) -> bool {
        link.strip_prefix(&self.address)
            .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Listing the albums is something the key must be allowed to do
    /// anyway: it tells whether the server takes it.
    fn check(&self) -> Result<String> {
        let version = self.version()?;
        self.get("/albums")?;
        Ok(format!("Immich {version}"))
    }

    fn send(&self, photo: &Outgoing) -> Result<std::result::Result<Sent, String>> {
        let sidecar = sidecar_for(&photo.said);
        let mut ids = Vec::new();
        let mut new = false;
        let mut left_out = Vec::new();
        for file in &photo.files {
            match self.take(file, photo, sidecar.as_deref())? {
                Taken::Held { id, new: sent } => {
                    new |= sent;
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                Taken::LeftOut(reason) => left_out.push(NotPublished {
                    name: file.name.clone(),
                    reason,
                }),
            }
        }
        let Some(id) = ids.first().cloned() else {
            return Ok(Err(left_out
                .iter()
                .map(|file| format!("{}: {}", file.name, file.reason))
                .collect::<Vec<_>>()
                .join("; ")));
        };
        let before = photo
            .before
            .as_deref()
            .and_then(|link| link.rsplit_once("/photos/"))
            .map(|(_, before)| before)
            .filter(|before| !ids.iter().any(|id| id == before));
        self.stack(&ids, before)?;
        Ok(Ok(Sent {
            link: format!("{}/photos/{id}", self.address),
            id,
            new,
            left_out,
        }))
    }

    fn gather(&self, album: &Destination, ids: &[String]) -> Result<String> {
        let existing = match album {
            Destination::Held(id) => Ok(id.clone()),
            Destination::Named(name) => self
                .albums()?
                .into_iter()
                .find(|held| held.name == *name)
                .map(|held| held.id)
                .ok_or(name),
        };
        let id = match existing {
            Ok(id) => {
                let added =
                    self.send_json(true, &format!("/albums/{id}/assets"), json!({ "ids": ids }))?;
                // A photo the album holds already is where it should be.
                let refused = added
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|photo| photo["success"] != true && photo["error"] != "duplicate")
                    .count();
                if refused > 0 {
                    return Err(Error::Publishing(format!(
                        "Immich did not put {refused} of {} photos into the album",
                        ids.len()
                    )));
                }
                id
            }
            Err(name) => {
                let made = self.send_json(
                    false,
                    "/albums",
                    json!({ "albumName": name, "assetIds": ids }),
                )?;
                made["id"]
                    .as_str()
                    .ok_or_else(|| {
                        Error::Publishing(format!("Immich did not make the album {name}"))
                    })?
                    .to_string()
            }
        };
        Ok(format!("{}/albums/{id}", self.address))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_taken_as_typed_or_as_copied_from_the_interface() {
        assert_eq!(
            tidy(" https://photos.example.org/ "),
            "https://photos.example.org"
        );
        assert_eq!(
            tidy("http://192.168.1.2:2283/api"),
            "http://192.168.1.2:2283"
        );
        assert_eq!(
            tidy("http://192.168.1.2:2283/api/"),
            "http://192.168.1.2:2283"
        );
    }

    #[test]
    fn what_is_said_of_a_photo_goes_in_the_fields_immich_reads() {
        assert_eq!(sidecar_for(&Annotations::default()), None);
        // A title is not something Immich reads.
        assert_eq!(
            sidecar_for(&Annotations {
                title: "Lunch".to_string(),
                ..Annotations::default()
            }),
            None
        );
        let text = sidecar_for(&Annotations {
            stars: 4,
            caption: "Tom & Lou <at lunch>".to_string(),
            keywords: vec!["sushi".to_string(), "Lou".to_string()],
            people: vec!["lou".to_string(), "Sarah B.".to_string()],
            ..Annotations::default()
        })
        .unwrap();
        let read = roxmltree::Document::parse(&text).unwrap();
        let description = read
            .descendants()
            .find(|node| node.has_tag_name((RDF, "Description")))
            .unwrap();
        assert_eq!(description.attribute((XMP, "Rating")), Some("4"));
        let caption = description
            .children()
            .find(|node| node.has_tag_name((DC, "description")))
            .unwrap();
        let caption: Vec<_> = caption
            .descendants()
            .filter(|node| node.has_tag_name((RDF, "li")))
            .filter_map(|node| node.text())
            .collect();
        assert_eq!(caption, ["Tom & Lou <at lunch>"]);
        // Keywords, then people, each once whatever the case.
        let tags = description
            .children()
            .find(|node| node.has_tag_name((DIGIKAM, "TagsList")))
            .unwrap();
        let tags: Vec<_> = tags
            .descendants()
            .filter(|node| node.has_tag_name((RDF, "li")))
            .filter_map(|node| node.text())
            .collect();
        assert_eq!(tags, ["sushi", "Lou", "Sarah B."]);
    }

    #[test]
    fn what_a_server_says_is_wrong_is_told() {
        assert_eq!(
            refusal(401, &json!({ "message": "Invalid API key" })),
            "Immich answered 401: Invalid API key"
        );
        assert_eq!(
            refusal(400, &json!({ "message": ["a is wrong", "b is missing"] })),
            "Immich answered 400: a is wrong; b is missing"
        );
        assert_eq!(refusal(502, &Value::Null), "Immich answered 502");
    }
}
