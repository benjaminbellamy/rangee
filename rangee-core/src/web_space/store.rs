//! A folder of a server as the place of a backup. No server tells what it
//! received: each file is read back before it has its name.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use sha2::{Digest, Sha256};

use super::{Done, Failed, Line, PART, Refusal, WebAccess, WebSpace, refused, unless_missing};
use crate::s3::WAITS;
use crate::store::{Arrived, Arriving, Place, Store, Stored};
use crate::{Error, Result};

/// What is read at once.
const READ_AT_ONCE: usize = 8 * 1024 * 1024;
/// What a file is called while another one takes its place, where a server
/// does not do both at once.
const BEFORE: &str = ".before";
/// What the names of files end with: the others are those of folders.
const SEALED: &str = ".age";

impl Place for WebAccess {
    fn store(&self) -> Result<Box<dyn Store>> {
        Ok(Box::new(WebSpace::server_only(self)?))
    }
}

impl WebSpace {
    /// As [`WebSpace::on_line`], waiting for a line that fails a moment:
    /// sending a library takes hours.
    fn patiently<T>(&self, act: impl Fn(&mut Line) -> Done<T>) -> Result<Option<T>> {
        let mut waits = WAITS.iter();
        loop {
            match (self.on_line(&act), waits.next()) {
                (Err(Error::Unreachable(_)), Some(wait)) => thread::sleep(*wait),
                (done, _) => return done,
            }
        }
    }

    fn names(&self, folder: &str) -> Result<Vec<String>> {
        let path = self.path(folder);
        let listed = self.patiently(|line| line.list(path.trim_end_matches('/')))?;
        let mut names = listed.unwrap_or_default();
        names.sort();
        Ok(names)
    }

    fn read_at(&self, path: &str, at: u64) -> Result<Option<Vec<u8>>> {
        self.patiently(|line| line.read_at(path, at, READ_AT_ONCE))
    }

    /// Reads the beginning of a file that should be there, once it has its
    /// name again when the line was cut while it was replaced.
    fn begin_reading(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let path = self.path(key);
        if let Some(first) = self.read_at(&path, 0)? {
            return Ok(Some(first));
        }
        let (folder, name) = key.rsplit_once('/').unwrap_or(("", key));
        let names = self.names(folder)?;
        // Servers refuse in the same words what is not there and what they
        // keep closed.
        if names.iter().any(|held| held == name) {
            return Err(refused(format!("the server does not let {path} be read")));
        }
        let before = format!("{path}{BEFORE}");
        if !names.contains(&format!("{name}{BEFORE}")) {
            return Ok(None);
        }
        self.patiently(|line| line.rename_plainly(&before, &path))?;
        self.read_at(&path, 0)
    }

    fn put_whole(&self, key: &str, body: &[u8]) -> Result<()> {
        let never = AtomicBool::new(false);
        match self.send_whole(key, "", body, &never)? {
            Arrived::Whole => Ok(()),
            _ => Err(refused("what the server holds is not what was sent")),
        }
    }
}

impl Store for WebSpace {
    fn keys_in(&self, folder: &str) -> Result<Vec<String>> {
        let mut keys = Vec::new();
        for name in self.names(folder)? {
            if name.ends_with(SEALED) {
                keys.push(format!("{folder}{name}"));
            } else if !name.contains('.') {
                let held = self.names(&format!("{folder}{name}"))?;
                let held = held.iter().filter(|held| held.ends_with(SEALED));
                keys.extend(held.map(|held| format!("{folder}{name}/{held}")));
            }
        }
        Ok(keys)
    }

    fn read(&self, key: &str) -> Result<Option<Box<dyn Stored + '_>>> {
        let Some(first) = self.begin_reading(key)? else {
            return Ok(None);
        };
        Ok(Some(Box::new(FromServer {
            space: self,
            path: self.path(key),
            next: first.len() as u64,
            held: first,
            given: 0,
            failure: None,
        })))
    }

    fn put(&self, key: &str, body: &[u8]) -> Result<()> {
        self.put_whole(key, body)
    }

    fn put_new(&self, key: &str, body: &[u8]) -> Result<()> {
        let (folder, name) = key.rsplit_once('/').unwrap_or(("", key));
        if self.names(folder)?.iter().any(|held| held == name) {
            return Ok(());
        }
        self.put_whole(key, body)
    }

    fn begin(&self, key: &str, _: &str) -> Result<Box<dyn Arriving + '_>> {
        let path = self.path(key);
        self.make_folders(&path)?;
        Ok(Box::new(ToServer {
            space: self,
            part: format!("{path}{PART}"),
            path,
            sent: 0,
            hasher: Sha256::new(),
        }))
    }

    fn send_whole(
        &self,
        key: &str,
        class: &str,
        body: &[u8],
        cancel: &AtomicBool,
    ) -> Result<Arrived> {
        let mut arriving = self.begin(key, class)?;
        match arriving.send(body) {
            Ok(()) => arriving.finish(cancel),
            Err(error) => {
                // Why it was not sent matters more than what is left of it.
                let _ = arriving.drop_it();
                Err(error)
            }
        }
    }
}

struct FromServer<'a> {
    space: &'a WebSpace,
    path: String,
    held: Vec<u8>,
    /// How much of `held` was handed over.
    given: usize,
    /// Where the next piece starts.
    next: u64,
    failure: Option<Error>,
}

impl Read for FromServer<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        // A piece that is not full is the last one.
        if self.given == self.held.len() && self.held.len() == READ_AT_ONCE {
            let fetched = self
                .space
                .read_at(&self.path, self.next)
                .and_then(|piece| piece.ok_or_else(|| refused(format!("{} left", self.path))));
            match fetched {
                Ok(piece) => {
                    self.next += piece.len() as u64;
                    self.held = piece;
                    self.given = 0;
                }
                Err(error) => {
                    let told = io::Error::other(error.to_string());
                    self.failure = Some(error);
                    return Err(told);
                }
            }
        }
        let count = buffer.len().min(self.held.len() - self.given);
        buffer[..count].copy_from_slice(&self.held[self.given..][..count]);
        self.given += count;
        Ok(count)
    }
}

impl Stored for FromServer<'_> {
    fn failure(&mut self) -> Option<Error> {
        self.failure.take()
    }
}

impl Drop for FromServer<'_> {
    fn drop(&mut self) {
        // The server may still be sending the rest.
        if self.held.len() == READ_AT_ONCE {
            self.space.line.take();
        }
    }
}

struct ToServer<'a> {
    space: &'a WebSpace,
    path: String,
    part: String,
    sent: u64,
    hasher: Sha256,
}

impl ToServer<'_> {
    /// Servers seldom say that they are full when they refuse a file.
    fn or_full(&self, error: Error, wanted: u64) -> Error {
        let is_refused = matches!(error, Error::WebSpace(Refusal::Other(_)));
        match self.space.space_left() {
            Ok(Some(left)) if is_refused && left < wanted => Error::WebSpace(Refusal::Full),
            _ => error,
        }
    }

    fn remove_part(&self) -> Result<()> {
        // Whatever is still open is of no use, and may be what is removed.
        self.space.line.take();
        self.space
            .patiently(|line| unless_missing(line.remove(&self.part)))
            .map(|_| ())
    }

    /// Whether the server holds what was sent; `None` when stopped before it
    /// was known.
    fn is_whole(&self, cancel: &AtomicBool) -> Result<Option<bool>> {
        let mut hasher = Sha256::new();
        let mut at = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let piece = self
                .space
                .read_at(&self.part, at)?
                .ok_or_else(|| refused(format!("the server does not let {} be read", self.part)))?;
            hasher.update(&piece);
            at += piece.len() as u64;
            if piece.len() < READ_AT_ONCE {
                break;
            }
        }
        Ok(Some(hasher.finalize() == self.hasher.clone().finalize()))
    }
}

impl Arriving for ToServer<'_> {
    fn send(&mut self, part: &[u8]) -> Result<()> {
        self.space
            .patiently(|line| line.write_at(&self.part, self.sent, part))
            .and_then(|sent| {
                sent.ok_or_else(|| {
                    refused(format!("the server does not let {} be written", self.path))
                })
            })
            .map_err(|error| self.or_full(error, part.len() as u64))?;
        self.hasher.update(part);
        self.sent += part.len() as u64;
        Ok(())
    }

    fn finish(self: Box<Self>, cancel: &AtomicBool) -> Result<Arrived> {
        // Whether the end arrived, when the line was cut there, is seen by
        // reading the file.
        let outcome = self
            .space
            .patiently(Line::end_writing)
            .and_then(|_| self.is_whole(cancel));
        match outcome {
            Ok(Some(true)) => {}
            Ok(seen) => {
                self.remove_part()?;
                return Ok(match seen {
                    None => Arrived::Stopped,
                    Some(_) => Arrived::Damaged,
                });
            }
            Err(error) => {
                let error = self.or_full(error, self.sent);
                // Why matters more than what is left of the file.
                let _ = self.remove_part();
                return Err(error);
            }
        }
        let before = format!("{}{BEFORE}", self.path);
        self.space
            .patiently(|line| line.replace(&self.part, &self.path, &before))?
            .ok_or_else(|| refused(format!("the server does not let {} be renamed", self.part)))?;
        Ok(Arrived::Whole)
    }

    fn drop_it(self: Box<Self>) -> Result<()> {
        self.remove_part()
    }
}

impl Line {
    /// Puts a file in place of another without a moment when neither is
    /// there: `before` is then the name of the other.
    fn replace(&mut self, from: &str, to: &str, before: &str) -> Done<()> {
        let refusal = match self.rename_over(from, to) {
            Err(refusal @ (Failed::Refused(_) | Failed::Missing)) => refusal,
            done => return done,
        };
        // Refused for another reason than the file that is there.
        if let Err(error) = self.rename_plainly(to, before) {
            return Err(match error {
                Failed::Lost(_) => error,
                _ => refusal,
            });
        }
        if let Err(error) = self.rename_plainly(from, to) {
            self.rename_plainly(before, to)?;
            return Err(error);
        }
        unless_missing(self.remove(before))
    }
}
