//! Files a list on a website tells of, downloaded from beside that list and
//! checked before they count.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::hash::to_hex;
use crate::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// What a list says of a file.
pub struct Told<'a> {
    pub file: &'a str,
    /// In bytes.
    pub size: u64,
    pub sha256: &'a str,
}

/// Tells whether a name is one of a file beside the list, that an address
/// can hold as it is: what a website says never leads out of the folder.
pub fn is_plain(name: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
    !name.is_empty() && !name.starts_with('.') && name.chars().all(plain)
}

pub struct Site<'a> {
    agent: ureq::Agent,
    /// The address of the folder of the list.
    folder: &'a str,
}

impl<'a> Site<'a> {
    /// The site of the list at `address`. Each file may take as long as
    /// `patience`.
    pub fn of(address: &'a str, identity: &str, patience: Duration) -> Site<'a> {
        let agent = ureq::Agent::config_builder()
            .user_agent(identity)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(CONNECT_TIMEOUT))
            .timeout_recv_body(Some(patience))
            .https_only(address.starts_with("https://"))
            .build()
            .into();
        let folder = address
            .rsplit_once('/')
            .map_or(address, |(folder, _)| folder);
        Site { agent, folder }
    }

    /// Downloads a file to `to`, whole or not at all. False when it was
    /// cancelled. `on_bytes` is told how much more came, and `failed` makes
    /// the error of what went wrong on the way.
    pub fn fetch(
        &self,
        told: &Told,
        to: &Path,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
        failed: &dyn Fn(String) -> Error,
    ) -> Result<bool> {
        let mut part = to.as_os_str().to_owned();
        part.push(".part");
        let part = Path::new(&part);
        let got = self.fetch_part(told, part, cancel, on_bytes, failed);
        if !matches!(got, Ok(true)) {
            // A part of a file is of no use; that none was written is no
            // trouble, and another one is told below.
            let _ = fs::remove_file(part);
            return got;
        }
        fs::rename(part, to).map_err(Error::io(to))?;
        Ok(true)
    }

    fn fetch_part(
        &self,
        told: &Told,
        part: &Path,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
        failed: &dyn Fn(String) -> Error,
    ) -> Result<bool> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let answer = self
            .agent
            .get(format!("{}/{}", self.folder, told.file))
            .call();
        let answer = answer.map_err(|error| failed(error.to_string()))?;
        // One byte more than told is enough to know that it is another file.
        let mut body = answer.into_body().into_reader().take(told.size + 1);
        let mut file = File::create(part).map_err(Error::io(part))?;
        let (mut hash, mut block) = (Sha256::new(), vec![0; 64 * 1024]);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let read = body.read(&mut block);
            let read = read.map_err(|error| failed(error.to_string()))?;
            if read == 0 {
                break;
            }
            hash.update(&block[..read]);
            file.write_all(&block[..read]).map_err(Error::io(part))?;
            on_bytes(read as u64);
        }
        file.sync_all().map_err(Error::io(part))?;
        match to_hex(&hash.finalize()).eq_ignore_ascii_case(told.sha256) {
            true => Ok(true),
            false => Err(failed("what came is not the file of the list".to_string())),
        }
    }
}
