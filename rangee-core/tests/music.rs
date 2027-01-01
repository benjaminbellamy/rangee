//! Downloading the music of the slideshows, from a stand-in for the website
//! on this computer.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use rangee_core::music::{Piece, delete, fetch, kept, missing, read};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Answers each request with the file of that name; gives the address of its
/// list.
fn website(files: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            lines.find(|line| line.as_ref().unwrap().is_empty());
            let asked = first.split(' ').nth(1).unwrap().to_string();
            let found = files.iter().find(|(name, _)| asked == format!("/m/{name}"));
            let (status, body) = match found {
                Some((_, body)) => ("200 OK", &body[..]),
                None => ("404 Not Found", &b""[..]),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            // Cut short when nobody reads any more.
            let _ = stream
                .write_all(head.as_bytes())
                .and_then(|()| stream.write_all(body));
        }
    });
    format!("http://127.0.0.1:{port}/m/music.json")
}

fn told(file: &str, bytes: &[u8]) -> Value {
    let hash = Sha256::digest(bytes);
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    json!({
        "file": file, "title": format!("About {file}"), "artist": "Somebody", "album": null,
        "licence": "CC BY 4.0", "terms": "https://creativecommons.org/licenses/by/4.0/",
        "page": "https://example.org/", "size": bytes.len(), "sha256": hash,
    })
}

fn list(pieces: &[Value]) -> Vec<u8> {
    json!({ "pieces": pieces }).to_string().into_bytes()
}

fn get(address: &str, pieces: &[Piece], folder: &Path) -> rangee_core::Result<bool> {
    let go_on = AtomicBool::new(false);
    fetch(address, "test", pieces, folder, &go_on, &mut |_| {})
}

fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_pieces_come_whole_and_are_then_kept() {
    let (one, two) = (vec![1; 200_000], vec![2; 300]);
    let all = list(&[told("a.mp3", &one), told("b.mp3", &two)]);
    let address = website(vec![
        ("music.json", all),
        ("a.mp3", one.clone()),
        ("b.mp3", two),
    ]);
    let folder = tempfile::tempdir().unwrap();
    let pieces = read(&address, "test").unwrap();
    assert!(kept(folder.path()).unwrap().is_empty());
    let mut came = 0;
    let go_on = AtomicBool::new(false);
    let whole = fetch(
        &address,
        "test",
        &pieces,
        folder.path(),
        &go_on,
        &mut |more| {
            came += more;
        },
    );
    assert!(whole.unwrap());
    assert_eq!(came, 200_300);
    assert_eq!(kept(folder.path()).unwrap(), pieces);
    assert!(missing(&pieces, &kept(folder.path()).unwrap()).is_empty());
    assert_eq!(fs::read(folder.path().join("a.mp3")).unwrap(), one);
    assert_eq!(names(folder.path()), ["a.mp3", "b.mp3", "music.json"]);
}

#[test]
fn a_file_that_is_not_the_one_of_the_list_is_refused() {
    for wrong in [vec![9; 300], vec![2; 299], vec![2; 5000]] {
        let (one, two) = (vec![1; 300], vec![2; 300]);
        let all = list(&[told("a.mp3", &one), told("b.mp3", &two)]);
        let address = website(vec![("music.json", all), ("a.mp3", one), ("b.mp3", wrong)]);
        let folder = tempfile::tempdir().unwrap();
        let pieces = read(&address, "test").unwrap();
        let error = get(&address, &pieces, folder.path()).unwrap_err();
        assert!(error.to_string().contains("About b.mp3"), "{error}");
        // The one before stays, and only the other is still to come.
        assert_eq!(names(folder.path()), ["a.mp3", "music.json"]);
        let left = missing(&pieces, &kept(folder.path()).unwrap());
        assert_eq!(left, pieces[1..]);
    }
}

#[test]
fn a_piece_that_is_not_on_the_website_is_told() {
    let all = list(&[told("a.mp3", b"sound")]);
    let address = website(vec![("music.json", all)]);
    let folder = tempfile::tempdir().unwrap();
    let pieces = read(&address, "test").unwrap();
    let error = get(&address, &pieces, folder.path()).unwrap_err();
    assert!(error.to_string().contains("404"), "{error}");
}

#[test]
fn stopping_leaves_no_part_of_a_piece() {
    let sound = vec![1; 400_000];
    let all = list(&[told("a.mp3", &sound)]);
    let address = website(vec![("music.json", all), ("a.mp3", sound)]);
    let folder = tempfile::tempdir().unwrap();
    let pieces = read(&address, "test").unwrap();
    let stop = AtomicBool::new(false);
    let whole = fetch(&address, "test", &pieces, folder.path(), &stop, &mut |_| {
        stop.store(true, Ordering::Relaxed);
    });
    assert!(!whole.unwrap());
    assert!(names(folder.path()).is_empty());
}

#[test]
fn another_file_under_the_same_name_is_to_be_downloaded_again() {
    let old = list(&[told("a.mp3", b"old sound")]);
    let new = list(&[told("a.mp3", b"new sound")]);
    let before = website(vec![("music.json", old), ("a.mp3", b"old sound".to_vec())]);
    let after = website(vec![("music.json", new), ("a.mp3", b"new sound".to_vec())]);
    let folder = tempfile::tempdir().unwrap();
    get(&before, &read(&before, "test").unwrap(), folder.path()).unwrap();
    let pieces = read(&after, "test").unwrap();
    let left = missing(&pieces, &kept(folder.path()).unwrap());
    assert_eq!(left, pieces);
    get(&after, &left, folder.path()).unwrap();
    assert_eq!(kept(folder.path()).unwrap(), pieces);
    assert_eq!(fs::read(folder.path().join("a.mp3")).unwrap(), b"new sound");
}

#[test]
fn how_loud_to_play_a_piece_is_kept_and_has_a_limit() {
    let read_with = |volume: Value| {
        let mut piece = told("a.mp3", b"sound");
        piece["volume"] = volume;
        let files = vec![("music.json", list(&[piece])), ("a.mp3", b"sound".to_vec())];
        let address = website(files);
        read(&address, "test").map(|pieces| (address, pieces))
    };
    let (address, pieces) = read_with(json!(0.3)).unwrap();
    let folder = tempfile::tempdir().unwrap();
    assert!(get(&address, &pieces, folder.path()).unwrap());
    assert_eq!(kept(folder.path()).unwrap()[0].volume, 0.3);
    assert_eq!(read_with(Value::Null).unwrap().1[0].volume, 1.0);
    for wrong in [json!(50), json!(-1), json!("loud")] {
        assert!(read_with(wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn a_list_that_leads_elsewhere_is_refused() {
    let mut wrong: Vec<Value> = [
        "../a.mp3",
        "/etc/passwd",
        "b/a.mp3",
        "..",
        "",
        "music.json",
        "a b",
    ]
    .iter()
    .map(|file| told(file, b"sound"))
    .collect();
    let mut link = told("a.mp3", b"sound");
    link["terms"] = json!("file:///etc/passwd");
    wrong.push(link);
    for piece in wrong {
        let address = website(vec![("music.json", list(std::slice::from_ref(&piece)))]);
        assert!(read(&address, "test").is_err(), "{piece}");
    }
}

#[test]
fn deleting_takes_the_pieces_and_nothing_else() {
    let all = list(&[told("a.mp3", b"sound")]);
    let address = website(vec![("music.json", all), ("a.mp3", b"sound".to_vec())]);
    let folder = tempfile::tempdir().unwrap();
    get(&address, &read(&address, "test").unwrap(), folder.path()).unwrap();
    fs::write(folder.path().join("mine.mp3"), "mine").unwrap();
    delete(folder.path()).unwrap();
    assert_eq!(names(folder.path()), ["mine.mp3", "music.json"]);
    assert!(kept(folder.path()).unwrap().is_empty());
}

#[test]
fn a_piece_deleted_by_hand_is_not_told() {
    let all = list(&[told("a.mp3", b"sound")]);
    let address = website(vec![("music.json", all), ("a.mp3", b"sound".to_vec())]);
    let folder = tempfile::tempdir().unwrap();
    get(&address, &read(&address, "test").unwrap(), folder.path()).unwrap();
    fs::remove_file(folder.path().join("a.mp3")).unwrap();
    assert!(kept(folder.path()).unwrap().is_empty());
}
