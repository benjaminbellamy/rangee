//! A bucket of an online storage that speaks the S3 protocol, OVH at
//! first: the few requests a backup needs, signed as version 4 of the
//! protocol's signature asks.

use std::io::{self, Read};
use std::net::IpAddr;
use std::thread;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::hash::to_hex;
use crate::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one request may take to send what it holds, and the server to
/// answer. Nothing sent or received at once is larger than a part: a line
/// too slow for this would not carry a backup.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2 * 60);
/// How long to wait before each new try, when the line or the server fails.
pub(crate) const WAITS: [Duration; 3] = [
    Duration::from_millis(500),
    Duration::from_secs(3),
    Duration::from_secs(10),
];
/// What is asked at once of an object that is read.
const READ_AT_ONCE: u64 = 8 * 1024 * 1024;
/// The largest answer accepted: a list of a thousand objects is far less.
const LARGEST_ANSWER: u64 = 64 * 1024 * 1024;
/// The region told to a storage whose address names none.
const USUAL_REGION: &str = "us-east-1";

/// What the user is given by the storage provider.
#[derive(Clone)]
pub struct Access {
    /// Such as `https://s3.gra.io.cloud.ovh.net`.
    pub address: String,
    pub bucket: String,
    pub key_id: String,
    pub secret: String,
}

/// An object of a bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub key: String,
    pub size: u64,
}

/// A large object being sent in parts.
pub struct Upload {
    key: String,
    id: String,
    /// What the server calls each part, and its checksum.
    parts: Vec<(String, String)>,
}

pub struct Bucket {
    agent: ureq::Agent,
    /// `https` or `http`, the name of the server, and what comes before
    /// the key of an object.
    scheme: String,
    host: String,
    base: String,
    name: String,
    region: String,
    key_id: String,
    secret: String,
}

/// What is asked of the server.
struct Request<'a> {
    method: &'a str,
    key: &'a str,
    /// Sorted by name, as the signature wants them.
    query: &'a [(&'a str, &'a str)],
    /// Headers besides those every request has, in lower case.
    headers: &'a [(&'a str, &'a str)],
    body: &'a [u8],
}

struct Answer {
    status: u16,
    headers: ureq::http::HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    /// The text of the first element of that name in what was answered.
    fn text_of(&self, name: &str) -> Option<String> {
        let text = std::str::from_utf8(&self.body).ok()?;
        let document = roxmltree::Document::parse(text).ok()?;
        let element = document
            .descendants()
            .find(|node| node.tag_name().name() == name)?;
        element.text().map(str::to_string)
    }

    fn refusal(&self) -> Error {
        Error::Storage {
            code: self
                .text_of("Code")
                .unwrap_or_else(|| self.status.to_string()),
            message: self.text_of("Message").unwrap_or_default(),
        }
    }

    fn accepted(self) -> Result<Answer> {
        // A server that began to answer before it was done says in the
        // answer itself that it failed.
        if self.status >= 300 || self.text_of("Code").is_some() {
            return Err(self.refusal());
        }
        Ok(self)
    }
}

fn unexpected(what: &str) -> Error {
    Error::Unreachable(format!("its answer has no {what}"))
}

/// As addresses and signatures want it.
fn percent_encoded(text: &str, keep_slashes: bool) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            b'/' if keep_slashes => encoded.push('/'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

pub(crate) fn keyed_hash(key: &[u8], text: &[u8]) -> Vec<u8> {
    let mut hash = Hmac::<Sha256>::new_from_slice(key).expect("a key of any length is accepted");
    hash.update(text);
    hash.finalize().into_bytes().to_vec()
}

/// The region an address such as `s3.gra.io.cloud.ovh.net` names.
fn region_of(host: &str) -> &str {
    let mut labels = host.split('.');
    match (labels.next(), labels.next(), labels.next()) {
        (Some("s3"), Some(region), Some(_)) => region,
        _ => USUAL_REGION,
    }
}

impl Bucket {
    pub fn new(access: &Access) -> Bucket {
        let address = access.address.trim().trim_end_matches('/');
        let (scheme, host) = address.split_once("://").unwrap_or(("https", address));
        let bucket = access.bucket.trim();
        let name = host.split(':').next().unwrap_or(host);
        // The provider gives each bucket a name of its own on the network;
        // a server known by a number, or this computer, cannot.
        let alone = name.parse::<IpAddr>().is_ok() || name == "localhost";
        let (full_host, base) = match alone {
            true => (host.to_string(), format!("/{bucket}/")),
            false => (format!("{bucket}.{host}"), "/".to_string()),
        };
        Bucket {
            agent: ureq::Agent::config_builder()
                .timeout_connect(Some(CONNECT_TIMEOUT))
                .timeout_send_body(Some(TRANSFER_TIMEOUT))
                .timeout_recv_response(Some(ANSWER_TIMEOUT))
                .timeout_recv_body(Some(TRANSFER_TIMEOUT))
                // The signature is for one address only.
                .max_redirects(0)
                // What the server says is wrong is in what it answers.
                .http_status_as_error(false)
                .build()
                .into(),
            scheme: scheme.to_string(),
            host: full_host,
            base,
            name: bucket.to_string(),
            region: region_of(host).to_string(),
            key_id: access.key_id.trim().to_string(),
            secret: access.secret.trim().to_string(),
        }
    }

    /// The value of the `authorization` header of a request made at `now`.
    /// `headers` are all those signed, sorted by name.
    fn signature(
        &self,
        method: &str,
        path: &str,
        query: &str,
        headers: &[(&str, &str)],
        body_hash: &str,
        now: DateTime<Utc>,
    ) -> String {
        let listed: String = headers
            .iter()
            .map(|(name, value)| format!("{name}:{}\n", value.trim()))
            .collect();
        let names: Vec<&str> = headers.iter().map(|(name, _)| *name).collect();
        let names = names.join(";");
        let request = format!("{method}\n{path}\n{query}\n{listed}\n{names}\n{body_hash}");

        let day = now.format("%Y%m%d").to_string();
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
            now.format("%Y%m%dT%H%M%SZ"),
            to_hex(&Sha256::digest(request.as_bytes()))
        );
        let key = [self.region.as_str(), "s3", "aws4_request"].iter().fold(
            keyed_hash(format!("AWS4{}", self.secret).as_bytes(), day.as_bytes()),
            |key, part| keyed_hash(&key, part.as_bytes()),
        );
        format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope},SignedHeaders={names},Signature={}",
            self.key_id,
            to_hex(&keyed_hash(&key, to_sign.as_bytes()))
        )
    }

    /// Asks once.
    fn ask_once(&self, request: &Request) -> std::result::Result<Answer, ureq::Error> {
        let now = Utc::now();
        let path = percent_encoded(&format!("{}{}", self.base, request.key), true);
        let query: Vec<String> = request
            .query
            .iter()
            .map(|(name, value)| {
                format!(
                    "{}={}",
                    percent_encoded(name, false),
                    percent_encoded(value, false)
                )
            })
            .collect();
        let query = query.join("&");
        let body_hash = to_hex(&Sha256::digest(request.body));
        let time = now.format("%Y%m%dT%H%M%SZ").to_string();
        let mut headers = vec![
            ("host", self.host.as_str()),
            ("x-amz-content-sha256", &body_hash),
            ("x-amz-date", &time),
        ];
        headers.extend(request.headers);
        headers.sort();
        let signature = self.signature(request.method, &path, &query, &headers, &body_hash, now);

        let mut built = ureq::http::Request::builder()
            .method(request.method)
            .uri(format!("{}://{}{path}?{query}", self.scheme, self.host))
            .header("authorization", signature);
        for (name, value) in headers {
            built = built.header(name, value);
        }
        let mut response = match request.method {
            "GET" | "DELETE" => self.agent.run(built.body(())?)?,
            _ => self.agent.run(built.body(request.body)?)?,
        };
        Ok(Answer {
            status: response.status().as_u16(),
            headers: response.headers().clone(),
            body: response
                .body_mut()
                .with_config()
                .limit(LARGEST_ANSWER)
                .read_to_vec()?,
        })
    }

    /// Asks again when the line fails or the server is too busy: either
    /// happens in the days a first backup takes.
    fn ask(&self, request: &Request) -> Result<Answer> {
        let mut waits = WAITS.iter();
        loop {
            let outcome = self.ask_once(request);
            let again = match &outcome {
                Ok(answer) => answer.status >= 500 || answer.status == 429,
                Err(error) => !matches!(error, ureq::Error::Http(_) | ureq::Error::BadUri(_)),
            };
            match waits.next().filter(|_| again) {
                Some(wait) => thread::sleep(*wait),
                None => return outcome.map_err(|error| Error::Unreachable(error.to_string())),
            }
        }
    }

    /// Checks that the server says it holds what was sent, by its checksum.
    fn check_held(answer: &Answer, sent: &str) -> Result<()> {
        match answer.header("x-amz-checksum-sha256") {
            Some(held) if held != sent => Err(Error::Storage {
                code: "BadDigest".to_string(),
                message: "what the server holds is not what was sent".to_string(),
            }),
            // A server that says nothing of it was still told the checksum,
            // twice, and refuses what does not match.
            _ => Ok(()),
        }
    }

    /// Sends a small object, written over the one of the same key.
    pub fn put(&self, key: &str, body: &[u8]) -> Result<()> {
        self.put_with(key, body, &[])?.accepted().map(|_| ())
    }

    /// The same, for the storage to keep it as one of its classes.
    pub fn put_as(&self, key: &str, body: &[u8], class: &str) -> Result<()> {
        self.put_with(key, body, &[("x-amz-storage-class", class)])?
            .accepted()
            .map(|_| ())
    }

    /// Sends a small object unless there is one of that key; tells whether
    /// it was sent.
    pub fn put_new(&self, key: &str, body: &[u8]) -> Result<bool> {
        let answer = self.put_with(key, body, &[("if-none-match", "*")])?;
        if answer.status == 412 {
            return Ok(false);
        }
        answer.accepted().map(|_| true)
    }

    /// Sends a small object that anyone who knows its address can read.
    pub fn put_open(&self, key: &str, body: &[u8], kind: &str, kept: &str) -> Result<()> {
        let headers = [
            ("cache-control", kept),
            ("content-type", kind),
            ("x-amz-acl", "public-read"),
        ];
        self.put_with(key, body, &headers)?.accepted().map(|_| ())
    }

    /// Has the storage copy an object that anyone can read to another key,
    /// where anyone can read it too.
    pub fn copy_open(&self, from: &str, to: &str) -> Result<()> {
        let source = percent_encoded(&format!("/{}/{from}", self.name), true);
        self.ask(&Request {
            method: "PUT",
            key: to,
            query: &[],
            headers: &[("x-amz-acl", "public-read"), ("x-amz-copy-source", &source)],
            body: &[],
        })?
        .accepted()
        .map(|_| ())
    }

    /// The address of an object, for those who can read it.
    pub fn address_of(&self, key: &str) -> String {
        let path = percent_encoded(&format!("{}{key}", self.base), true);
        format!("{}://{}{path}", self.scheme, self.host)
    }

    /// Whether anyone can read an object: it is asked for without the keys.
    pub fn is_open(&self, key: &str) -> Result<bool> {
        let answer = self
            .agent
            .get(self.address_of(key))
            .call()
            .map_err(|error| Error::Unreachable(error.to_string()))?;
        Ok(answer.status().is_success())
    }

    /// Deletes an object; one that is not there is no error.
    pub fn delete(&self, key: &str) -> Result<()> {
        self.ask(&Request {
            method: "DELETE",
            key,
            query: &[],
            headers: &[],
            body: &[],
        })?
        .accepted()
        .map(|_| ())
    }

    fn put_with(&self, key: &str, body: &[u8], more: &[(&str, &str)]) -> Result<Answer> {
        let checksum = BASE64.encode(Sha256::digest(body));
        let mut headers = vec![("x-amz-checksum-sha256", checksum.as_str())];
        headers.extend(more);
        let answer = self.ask(&Request {
            method: "PUT",
            key,
            query: &[],
            headers: &headers,
            body,
        })?;
        Self::check_held(&answer, &checksum)?;
        Ok(answer)
    }

    /// Begins to send a large object in parts.
    pub fn start_upload(&self, key: &str, class: &str) -> Result<Upload> {
        let answer = self
            .ask(&Request {
                method: "POST",
                key,
                query: &[("uploads", "")],
                headers: &[
                    ("x-amz-checksum-algorithm", "SHA256"),
                    ("x-amz-storage-class", class),
                ],
                body: &[],
            })?
            .accepted()?;
        Ok(Upload {
            key: key.to_string(),
            id: answer
                .text_of("UploadId")
                .ok_or_else(|| unexpected("UploadId"))?,
            parts: Vec::new(),
        })
    }

    /// Sends the next part. Every part but the last is at least 5 MiB, and
    /// there are 10,000 at most.
    pub fn send_part(&self, upload: &mut Upload, body: &[u8]) -> Result<()> {
        let checksum = BASE64.encode(Sha256::digest(body));
        let number = (upload.parts.len() + 1).to_string();
        let answer = self
            .ask(&Request {
                method: "PUT",
                key: &upload.key,
                query: &[("partNumber", &number), ("uploadId", &upload.id)],
                headers: &[("x-amz-checksum-sha256", &checksum)],
                body,
            })?
            .accepted()?;
        Self::check_held(&answer, &checksum)?;
        let name = answer.header("etag").ok_or_else(|| unexpected("ETag"))?;
        upload.parts.push((name.to_string(), checksum));
        Ok(())
    }

    /// Has the server make one object of the parts sent.
    pub fn finish_upload(&self, upload: Upload) -> Result<()> {
        let parts: String = upload
            .parts
            .iter()
            .enumerate()
            .map(|(index, (name, checksum))| {
                format!(
                    "<Part><PartNumber>{}</PartNumber><ETag>{}</ETag>\
                     <ChecksumSHA256>{checksum}</ChecksumSHA256></Part>",
                    index + 1,
                    crate::xmp::escaped(name)
                )
            })
            .collect();
        let body = format!(
            "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">\
             {parts}</CompleteMultipartUpload>"
        );
        self.ask(&Request {
            method: "POST",
            key: &upload.key,
            query: &[("uploadId", &upload.id)],
            headers: &[],
            body: body.as_bytes(),
        })?
        .accepted()
        .map(|_| ())
    }

    /// Has the server forget the parts sent, which are paid for otherwise.
    pub fn drop_upload(&self, upload: Upload) -> Result<()> {
        self.ask(&Request {
            method: "DELETE",
            key: &upload.key,
            query: &[("uploadId", &upload.id)],
            headers: &[],
            body: &[],
        })?
        .accepted()
        .map(|_| ())
    }

    /// Whether an object deleted by mistake can be brought back; `None` when
    /// the server does not let these keys know.
    pub fn keeps_versions(&self) -> Result<Option<bool>> {
        let answer = self.ask(&Request {
            method: "GET",
            key: "",
            query: &[("versioning", "")],
            headers: &[],
            body: &[],
        })?;
        match answer.accepted() {
            Ok(answer) => Ok(Some(answer.text_of("Status").as_deref() == Some("Enabled"))),
            Err(_) => Ok(None),
        }
    }

    /// The objects whose keys begin with `prefix`, sorted by key.
    pub fn list(&self, prefix: &str) -> Result<Vec<Object>> {
        let mut objects = Vec::new();
        let mut next: Option<String> = None;
        loop {
            let mut query = vec![("list-type", "2"), ("prefix", prefix)];
            if let Some(next) = &next {
                query.insert(0, ("continuation-token", next));
            }
            let answer = self
                .ask(&Request {
                    method: "GET",
                    key: "",
                    query: &query,
                    headers: &[],
                    body: &[],
                })?
                .accepted()?;
            let text = std::str::from_utf8(&answer.body).map_err(|_| unexpected("text"))?;
            let document = roxmltree::Document::parse(text).map_err(|_| unexpected("list"))?;
            let list = document.root_element();
            if list.tag_name().name() != "ListBucketResult" {
                return Err(unexpected("list"));
            }
            for held in list
                .children()
                .filter(|node| node.tag_name().name() == "Contents")
            {
                let value = |name: &str| {
                    held.children()
                        .find(|node| node.tag_name().name() == name)
                        .and_then(|node| node.text())
                };
                objects.push(Object {
                    key: value("Key").ok_or_else(|| unexpected("Key"))?.to_string(),
                    size: value("Size")
                        .and_then(|size| size.parse().ok())
                        .ok_or_else(|| unexpected("Size"))?,
                });
            }
            let more = answer.text_of("IsTruncated").as_deref() == Some("true");
            if !more {
                return Ok(objects);
            }
            next = Some(
                answer
                    .text_of("NextContinuationToken")
                    .ok_or_else(|| unexpected("NextContinuationToken"))?,
            );
        }
    }

    /// Opens an object to read it; `None` when there is none of that key.
    pub fn read(&self, key: &str) -> Result<Option<Reading<'_>>> {
        let mut reading = Reading {
            bucket: self,
            key: key.to_string(),
            held: Vec::new(),
            given: 0,
            next: 0,
            size: 0,
            failure: None,
        };
        match reading.fetch() {
            Ok(()) => Ok(Some(reading)),
            Err(Error::Storage { code, .. }) if code == "NoSuchKey" => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// An object being read, a piece at a time: a line that fails costs one
/// piece, not what was already read.
pub struct Reading<'a> {
    bucket: &'a Bucket,
    key: String,
    held: Vec<u8>,
    /// How much of `held` was handed over.
    given: usize,
    /// Where the next piece starts, and where the object ends.
    next: u64,
    size: u64,
    failure: Option<Error>,
}

impl Reading<'_> {
    fn fetch(&mut self) -> Result<()> {
        let range = format!("bytes={}-{}", self.next, self.next + READ_AT_ONCE - 1);
        let answer = self
            .bucket
            .ask(&Request {
                method: "GET",
                key: &self.key,
                query: &[],
                headers: &[("range", &range)],
                body: &[],
            })?
            .accepted_object()?;
        let size = answer
            .header("content-range")
            .and_then(|range| range.rsplit('/').next()?.parse().ok())
            .ok_or_else(|| unexpected("Content-Range"))?;
        if answer.body.is_empty() || (self.next > 0 && size != self.size) {
            return Err(Error::Unreachable(format!("{} changed", self.key)));
        }
        self.size = size;
        self.next += answer.body.len() as u64;
        self.held = answer.body;
        self.given = 0;
        Ok(())
    }

    /// Why the storage could no longer be read, once reading failed.
    pub fn failure(&mut self) -> Option<Error> {
        self.failure.take()
    }
}

impl Answer {
    /// As `accepted`, for an answer that is an object and may be anything.
    fn accepted_object(self) -> Result<Answer> {
        match self.status {
            200..300 => Ok(self),
            _ => Err(self.refusal()),
        }
    }
}

impl Read for Reading<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.given == self.held.len() {
            if self.next >= self.size {
                return Ok(0);
            }
            if let Err(error) = self.fetch() {
                let told = io::Error::other(error.to_string());
                self.failure = Some(error);
                return Err(told);
            }
        }
        let count = buffer.len().min(self.held.len() - self.given);
        buffer[..count].copy_from_slice(&self.held[self.given..][..count]);
        self.given += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn bucket(address: &str, name: &str) -> Bucket {
        // The keys and the bucket of the examples Amazon publishes.
        Bucket::new(&Access {
            address: address.to_string(),
            bucket: name.to_string(),
            key_id: "AKIAIOSFODNN7EXAMPLE".to_string(),
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
        })
    }

    #[test]
    fn a_request_is_signed_as_in_the_published_example() {
        let example = bucket("https://s3.amazonaws.com", "examplebucket");
        let example = Bucket {
            region: "us-east-1".to_string(),
            ..example
        };
        let nothing = to_hex(&Sha256::digest(b""));
        let signature = example.signature(
            "GET",
            "/test.txt",
            "",
            &[
                ("host", "examplebucket.s3.amazonaws.com"),
                ("range", "bytes=0-9"),
                ("x-amz-content-sha256", &nothing),
                ("x-amz-date", "20130524T000000Z"),
            ],
            &nothing,
            Utc.with_ymd_and_hms(2013, 5, 24, 0, 0, 0).unwrap(),
        );
        assert_eq!(
            signature,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,\
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date,\
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn a_bucket_has_its_own_name_on_the_network_but_on_a_numbered_server() {
        let online = bucket(" s3.gra.io.cloud.ovh.net/ ", "photos");
        assert_eq!(online.scheme, "https");
        assert_eq!(online.host, "photos.s3.gra.io.cloud.ovh.net");
        assert_eq!(online.base, "/");
        assert_eq!(online.region, "gra");
        let local = bucket("http://127.0.0.1:9000", "photos");
        assert_eq!(local.host, "127.0.0.1:9000");
        assert_eq!(local.base, "/photos/");
        assert_eq!(local.region, USUAL_REGION);
    }

    #[test]
    fn what_an_address_cannot_hold_is_encoded() {
        assert_eq!(percent_encoded("a b/é+", true), "a%20b/%C3%A9%2B");
        assert_eq!(percent_encoded("files/", false), "files%2F");
    }
}
