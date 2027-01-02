//! Getting Ollama ready: whether it runs, its installer, and the models it
//! downloads. What is asked of the models is in `describe`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Error, Result, news};

const INSTALLER: &str = "https://ollama.com/install.sh";
/// What to type in a terminal to do the same as `install`.
pub const BY_HAND: &str = "curl -fsSL https://ollama.com/install.sh | sh";
const TIMEOUT: Duration = Duration::from_secs(5);
/// For Ollama to say something of a download: it may check gigabytes
/// without a word.
const SILENCE: Duration = Duration::from_secs(10 * 60);

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Ollama(error.to_string())
}

/// Which version answers at this address.
pub fn version(address: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let address = address.trim_end_matches('/');
    let told: Value = agent
        .get(format!("{address}/api/version"))
        .call()
        .map_err(failed)?
        .body_mut()
        .read_json()
        .map_err(failed)?;
    let version = told["version"].as_str();
    Ok(version
        .ok_or_else(|| failed("this is not Ollama"))?
        .to_string())
}

/// How far a download is: how many bytes came, and of how many, as far as
/// it is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Came {
    pub bytes: u64,
    pub of: u64,
}

/// Has Ollama download a model. False when it was cancelled: Ollama keeps
/// what came, and goes on from there the next time.
pub fn pull(
    address: &str,
    model: &str,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Came),
) -> Result<bool> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(TIMEOUT))
        .timeout_recv_response(Some(SILENCE))
        .build()
        .into();
    let address = address.trim_end_matches('/');
    let answer = agent
        .post(format!("{address}/api/pull"))
        .send_json(json!({ "model": model }))
        .map_err(failed)?;
    // A model is several files, each told by its digest.
    let mut files: HashMap<String, Came> = HashMap::new();
    for line in BufReader::new(answer.into_body().into_reader()).lines() {
        // Leaving closes the connection, which stops Ollama.
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let told: Value = serde_json::from_str(&line.map_err(failed)?).map_err(failed)?;
        if let Some(why) = told["error"].as_str() {
            return Err(failed(why));
        }
        if told["status"] == "success" {
            return Ok(true);
        }
        if let (Some(digest), Some(of)) = (told["digest"].as_str(), told["total"].as_u64()) {
            let bytes = told["completed"].as_u64().unwrap_or(0);
            files.insert(digest.to_string(), Came { bytes, of });
            on_progress(files.values().fold(Came::default(), |all, file| Came {
                bytes: all.bytes + file.bytes,
                of: all.of + file.of,
            }));
        }
    }
    Err(failed("the download ended before the model was whole"))
}

/// The installer of Ollama, a script for `sh`.
pub fn installer(identity: &str) -> Result<String> {
    let script = news::page(INSTALLER, identity).map_err(|error| match error {
        Error::News(why) => Error::Ollama(why),
        other => other,
    })?;
    match script.starts_with("#!") {
        true => Ok(script),
        false => Err(failed("what came is not the installer")),
    }
}

/// What the installer says as it goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Doing(String),
    /// The part of the present download that came, from 0 to 1.
    Downloaded(f64),
}

/// Has `shell`, which reads its orders from what it is sent, run the
/// installer. The script is never a file, that another program could change
/// before the administrator runs it.
pub fn install(mut shell: Command, script: &str, on_said: &mut dyn FnMut(Said)) -> Result<()> {
    let mut running = shell
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let mut orders = running.stdin.take().expect("piped above");
    let mut out = running.stdout.take().expect("piped above");
    let told = running.stderr.take().expect("piped above");
    let script = script.to_string();
    let (sent, errors) = std::thread::scope(|scope| {
        let sending = scope.spawn(move || orders.write_all(script.as_bytes()));
        // The installer tells its errors there.
        let errors = scope.spawn(move || {
            let mut text = Vec::new();
            out.read_to_end(&mut text).map(|_| text)
        });
        let mut last = String::new();
        // The progress is one long line, written over and over.
        let mut pieces = BufReader::new(told);
        let mut piece = Vec::new();
        while let Ok(Some(byte)) = pieces.by_ref().bytes().next().transpose() {
            if byte != b'\r' && byte != b'\n' {
                piece.push(byte);
                continue;
            }
            let text = String::from_utf8_lossy(&piece).trim().to_string();
            piece.clear();
            match said(&text) {
                Some(said) => on_said(said),
                None if !text.is_empty() => last = text,
                None => {}
            }
        }
        let errors = errors.join().expect("reading does not panic");
        let errors = String::from_utf8_lossy(&errors.unwrap_or_default()).to_string();
        let why = errors.lines().rev().find(|line| !line.trim().is_empty());
        let why = why.map_or(last, |line| line.trim().to_string());
        (sending.join().expect("writing does not panic"), why)
    });
    let ended = running.wait().map_err(failed)?;
    if !ended.success() {
        return Err(failed(match errors.is_empty() {
            true => ended.to_string(),
            false => errors,
        }));
    }
    sent.map_err(failed)
}

fn said(line: &str) -> Option<Said> {
    if let Some(doing) = line.strip_prefix(">>> ") {
        return Some(Said::Doing(doing.to_string()));
    }
    let percent = line.strip_suffix('%')?.rsplit(['#', ' ']).next()?;
    let percent: f64 = percent.parse().ok()?;
    Some(Said::Downloaded((percent / 100.0).clamp(0.0, 1.0)))
}
