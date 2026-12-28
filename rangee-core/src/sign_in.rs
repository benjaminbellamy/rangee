//! Connecting an account of a service through the browser: rangée opens a page
//! of the service, the user says yes there, and the service sends the browser
//! back to this computer, where rangée listens, with a code to ask for the
//! key with.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::hash::to_hex;
use crate::{Error, Result};

const BETWEEN_LOOKS: Duration = Duration::from_millis(100);
const LOOKS_FOR_PORT: u32 = 20;
const BROWSER_TIMEOUT: Duration = Duration::from_secs(2);
/// The most read of what a browser says, in bytes.
const HEAD_MOST: u64 = 64 * 1024;

fn refused(error: impl ToString) -> Error {
    Error::Publishing(error.to_string())
}

/// What the browser shows once it is sent back to rangée.
pub struct Said {
    pub connected: String,
    pub not_connected: String,
}

/// rangée, listening for the browser to come back.
pub(crate) struct Waiting {
    listener: TcpListener,
    page: &'static str,
    /// The address the browser is to be sent back to.
    pub back: String,
    /// Known to the page rangée opened only: another page cannot connect
    /// the account of someone else.
    pub mark: String,
}

impl Waiting {
    /// Listens on `port`, or on one no other program listens on when it is 0,
    /// for the browser to come back to this page.
    pub fn on(port: u16, page: &'static str) -> Result<Waiting> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(refused)?;
        // Looked at from time to time, to be stopped in between.
        listener.set_nonblocking(true).map_err(refused)?;
        let mut mark = [0; 16];
        getrandom::fill(&mut mark).map_err(refused)?;
        Ok(Waiting {
            back: format!("http://{}{page}", listener.local_addr().map_err(refused)?),
            listener,
            page,
            mark: to_hex(&mark),
        })
    }

    /// Listens on `port`, once a wait that was just stopped has left it.
    pub fn soon_on(port: u16, page: &'static str) -> Result<Waiting> {
        for _ in 0..LOOKS_FOR_PORT {
            if let Ok(waiting) = Waiting::on(port, page) {
                return Ok(waiting);
            }
            thread::sleep(BETWEEN_LOOKS);
        }
        Waiting::on(port, page)
    }

    /// The address to come back to, as it is written inside another one.
    pub fn back_in_address(&self) -> String {
        self.back.replace(':', "%3A").replace('/', "%2F")
    }

    /// Waits for the user to answer, and returns what `key_for` makes of the
    /// code the browser brings: `None` when they said no, or when it was
    /// stopped.
    pub fn answer<K>(
        &self,
        said: &Said,
        stop: &AtomicBool,
        key_for: impl Fn(&str) -> Result<K>,
    ) -> Result<Option<K>> {
        while !stop.load(Ordering::Relaxed) {
            let mut browser = match self.listener.accept() {
                Ok((browser, _)) => browser,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(BETWEEN_LOOKS);
                    continue;
                }
                Err(error) => return Err(refused(error)),
            };
            // Browsers also open lines they say nothing on, and ask for an
            // icon: neither is the answer waited for.
            let Some(answer) = asked_for(&mut browser).and_then(|asked| self.answer_in(&asked))
            else {
                show(&mut browser, "404 Not Found", "");
                continue;
            };
            let key = answer.map(|code| key_for(&code)).transpose();
            let told = match &key {
                Ok(Some(_)) => &said.connected,
                _ => &said.not_connected,
            };
            show(&mut browser, "200 OK", told);
            return key;
        }
        Ok(None)
    }

    /// What the service had the browser bring back in this address: the
    /// code, or nothing for a no. `None` when it is another address.
    fn answer_in(&self, asked: &str) -> Option<Option<String>> {
        let brought = asked.strip_prefix(self.page)?.strip_prefix('?')?;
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
