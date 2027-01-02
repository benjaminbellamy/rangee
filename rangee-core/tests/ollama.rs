//! Getting Ollama ready, with stand-ins: no installer and no model is ever
//! downloaded here.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use rangee_core::Error;
use rangee_core::ollama::{Came, Said, install, pull, version};

/// Answers every request with these lines; gives its address.
fn stand_in(lines: &'static [&'static str]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut asked = BufReader::new(stream.try_clone().unwrap());
            // All of it: Windows throws an answer away with a question that
            // was not read whole.
            let mut length = 0;
            loop {
                let mut line = String::new();
                asked.read_line(&mut line).unwrap();
                let line = line.trim().to_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(told) = line.strip_prefix("content-length:") {
                    length = told.trim().parse().unwrap();
                }
            }
            asked.read_exact(&mut vec![0; length]).unwrap();
            let head = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
            // Cut short when nobody reads any more.
            let _ = stream.write_all((head.to_string() + &lines.join("\n")).as_bytes());
        }
    });
    address
}

fn why<T: std::fmt::Debug>(result: rangee_core::Result<T>) -> String {
    match result {
        Err(Error::Ollama(why)) => why,
        other => panic!("{other:?}"),
    }
}

const DOWNLOAD: &[&str] = &[
    r#"{"status":"pulling manifest"}"#,
    r#"{"status":"pulling a","digest":"sha256:a","total":300}"#,
    r#"{"status":"pulling a","digest":"sha256:a","total":300,"completed":300}"#,
    r#"{"status":"pulling b","digest":"sha256:b","total":100,"completed":50}"#,
    r#"{"status":"verifying sha256 digest"}"#,
    r#"{"status":"success"}"#,
];

#[test]
fn a_model_comes_with_all_its_files_counted() {
    let mut told = Vec::new();
    let go_on = AtomicBool::new(false);
    let address = stand_in(DOWNLOAD);
    assert!(pull(&address, "some:1", &go_on, &mut |came| told.push(came)).unwrap());
    let came = |bytes, of| Came { bytes, of };
    assert_eq!(told, [came(0, 300), came(300, 300), came(350, 400)]);
}

#[test]
fn a_download_stops_when_asked_and_tells_what_went_wrong() {
    let stop = AtomicBool::new(false);
    let stopped = pull(&stand_in(DOWNLOAD), "some:1", &stop, &mut |_| {
        stop.store(true, Ordering::Relaxed);
    });
    assert!(!stopped.unwrap());
    let go_on = AtomicBool::new(false);
    let none = stand_in(&[r#"{"error":"no such model"}"#]);
    assert_eq!(
        why(pull(&none, "some:1", &go_on, &mut |_| {})),
        "no such model"
    );
    let cut = stand_in(&[r#"{"status":"pulling manifest"}"#]);
    assert!(why(pull(&cut, "some:1", &go_on, &mut |_| {})).contains("before"));
}

#[test]
fn only_ollama_tells_its_version() {
    assert_eq!(
        version(&stand_in(&[r#"{"version":"0.40.26"}"#])).unwrap(),
        "0.40.26"
    );
    assert_eq!(
        why(version(&stand_in(&[r#"{"hello":1}"#]))),
        "this is not Ollama"
    );
}

/// Has a shell run this in place of the installer.
fn installed(script: &str) -> (rangee_core::Result<()>, Vec<Said>) {
    let mut told = Vec::new();
    let mut shell = Command::new("sh");
    shell.arg("-s");
    let done = install(shell, script, &mut |said| told.push(said));
    (done, told)
}

#[test]
fn the_installer_tells_what_it_does() {
    let (done, told) = installed(
        "echo '>>> Downloading' >&2; printf '\\r#  12.5%%\\r######## 100.0%%\\n' >&2; \
         echo '>>> Done' >&2\n",
    );
    done.unwrap();
    let doing = |text: &str| Said::Doing(text.to_string());
    assert_eq!(
        told,
        [
            doing("Downloading"),
            Said::Downloaded(0.125),
            Said::Downloaded(1.0),
            doing("Done")
        ]
    );
}

#[test]
fn an_installer_that_fails_says_why() {
    let (done, _) = installed("echo 'ERROR: This version requires zstd'; exit 1\n");
    assert_eq!(why(done), "ERROR: This version requires zstd");
    let (done, _) = installed("echo 'not allowed' >&2; exit 126\n");
    assert_eq!(why(done), "not allowed");
}
