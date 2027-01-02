// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use age::secrecy::SecretString;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use common::{card, import_card, jpeg, raf, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::backup::look::{BroughtBack, Look, NAME_TAKEN, days_kept, forget};
use rangee_core::backup::{
    Albums, Backup, BackupEvent, Day, List, NOT_AS_SENT, NOT_THERE, Report, StorageClass, as_of,
    can_restore_in, random_passphrase,
};
use rangee_core::disk::DiskKind;
use rangee_core::elsewhere::{exchange, remember};
use rangee_core::identity::Identity;
use rangee_core::kept_albums::KeptAlbums;
use rangee_core::library_db::Library;
use rangee_core::s3::{Access, Bucket};
use rangee_core::sync::{SyncEvent, start_copy, sync};
use rangee_core::tally::{DriveSeen, Seen};
use rangee_core::thumbs::ThumbStore;
use sha2::{Digest, Sha256};

const AUGUST: &str = "2026:08:12 20:22:40";
const PASSPHRASE: &str = "four plain words together";
const SHOOT: &str = "2026/2026-08 Shoot";
const LUNCH: &str = "2026/2026-08 Lunch";

/// What a stand-in for an S3 storage holds.
#[derive(Default)]
struct Server {
    objects: BTreeMap<String, Vec<u8>>,
    /// The parts of each object being sent, by its key.
    uploads: BTreeMap<String, Vec<Vec<u8>>>,
    /// Each question: its method and its address.
    asked: Vec<String>,
    /// How many of the next questions get no answer, and how many are told
    /// that the server is busy.
    cut: usize,
    busy: usize,
    versions: bool,
    /// How each object is to be kept, for those that said it.
    classes: BTreeMap<String, String>,
    /// Stops the backup once that many objects are held.
    stop_at: Option<(usize, Arc<AtomicBool>)>,
}

fn refusal(status: u16, code: &str) -> (u16, String, Vec<u8>) {
    let text = format!("<Error><Code>{code}</Code><Message>As asked</Message></Error>");
    (status, String::new(), text.into_bytes())
}

impl Server {
    fn answer(
        &mut self,
        method: &str,
        key: &str,
        query: &BTreeMap<String, String>,
        headers: &BTreeMap<String, String>,
        body: Vec<u8>,
    ) -> (u16, String, Vec<u8>) {
        if self.busy > 0 {
            self.busy -= 1;
            return refusal(503, "SlowDown");
        }
        let signed = headers["authorization"].starts_with("AWS4-HMAC-SHA256 Credential=the-id/")
            && headers.contains_key("x-amz-date");
        assert!(signed);
        let checksum = BASE64.encode(Sha256::digest(&body));
        if let Some(told) = headers.get("x-amz-checksum-sha256")
            && *told != checksum
        {
            return refusal(400, "BadDigest");
        }
        if let Some(class) = headers.get("x-amz-storage-class") {
            self.classes.insert(key.to_string(), class.clone());
        }
        let ok = |headers: &str, body: &str| (200, headers.to_string(), body.as_bytes().to_vec());
        let kept = format!("ETag: \"part\"\r\nx-amz-checksum-sha256: {checksum}\r\n");
        match (method, query.contains_key("uploadId")) {
            ("GET", _) if query.contains_key("list-type") => {
                // Two at a time, for the pages to be asked for.
                let after = query.get("continuation-token").cloned().unwrap_or_default();
                let mut keys = self
                    .objects
                    .iter()
                    .filter(|(key, _)| key.starts_with(&query["prefix"]) && **key > after);
                let page: Vec<_> = keys.by_ref().take(2).collect();
                let more = keys.next().is_some();
                let listed: String = page
                    .iter()
                    .map(|(key, body)| {
                        format!(
                            "<Contents><Key>{key}</Key><Size>{}</Size></Contents>",
                            body.len()
                        )
                    })
                    .collect();
                let next = page.last().map(|(key, _)| key.as_str()).unwrap_or("");
                ok(
                    "",
                    &format!(
                        "<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">\
                         <IsTruncated>{more}</IsTruncated>{listed}\
                         <NextContinuationToken>{next}</NextContinuationToken></ListBucketResult>"
                    ),
                )
            }
            ("GET", _) if query.contains_key("versioning") => match self.versions {
                true => ok(
                    "",
                    "<VersioningConfiguration><Status>Enabled</Status></VersioningConfiguration>",
                ),
                false => ok("", "<VersioningConfiguration/>"),
            },
            ("GET", _) => {
                let Some(object) = self.objects.get(key) else {
                    return refusal(404, "NoSuchKey");
                };
                let (from, to) = headers["range"]
                    .strip_prefix("bytes=")
                    .and_then(|range| range.split_once('-'))
                    .unwrap();
                let (from, to): (usize, usize) = (from.parse().unwrap(), to.parse().unwrap());
                let to = object.len().min(to + 1);
                (
                    206,
                    format!(
                        "Content-Range: bytes {from}-{}/{}\r\n",
                        to - 1,
                        object.len()
                    ),
                    object[from..to].to_vec(),
                )
            }
            ("PUT", true) => {
                assert!(headers.contains_key("x-amz-checksum-sha256"));
                let parts = self.uploads.get_mut(key).unwrap();
                assert_eq!(query["partNumber"], (parts.len() + 1).to_string());
                parts.push(body);
                ok(&kept, "")
            }
            ("PUT", false) => {
                assert!(headers.contains_key("x-amz-checksum-sha256"));
                if headers.contains_key("if-none-match") && self.objects.contains_key(key) {
                    return refusal(412, "PreconditionFailed");
                }
                self.objects.insert(key.to_string(), body);
                ok(&kept, "")
            }
            ("POST", false) => {
                self.uploads.insert(key.to_string(), Vec::new());
                ok(
                    "",
                    "<InitiateMultipartUploadResult><UploadId>an upload</UploadId></InitiateMultipartUploadResult>",
                )
            }
            ("POST", true) => {
                let parts = self.uploads.remove(key).unwrap();
                let told = String::from_utf8(body).unwrap();
                for (index, part) in parts.iter().enumerate() {
                    // As the protocol has it, but for the last one.
                    assert!(index + 1 == parts.len() || part.len() >= 5 * 1024 * 1024);
                    assert!(told.contains(&BASE64.encode(Sha256::digest(part))));
                }
                self.objects.insert(key.to_string(), parts.concat());
                ok("", "<CompleteMultipartUploadResult/>")
            }
            ("DELETE", true) => {
                self.uploads.remove(key).unwrap();
                (204, String::new(), Vec::new())
            }
            _ => panic!("{method} {key} is never asked"),
        }
    }

    fn files(&self) -> usize {
        self.objects
            .keys()
            .filter(|key| key.starts_with("files/"))
            .count()
    }
}

/// Starts the stand-in, and tells how to reach it.
fn stand_in() -> (Access, Arc<Mutex<Server>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let access = Access {
        address: format!("http://{}", listener.local_addr().unwrap()),
        bucket: "photos".to_string(),
        key_id: "the-id".to_string(),
        secret: "the-secret".to_string(),
    };
    let server = Arc::new(Mutex::new(Server::default()));
    let shared = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                continue;
            }
            let mut words = line.split(' ');
            let (method, address) = (words.next().unwrap(), words.next().unwrap());
            let mut headers = BTreeMap::new();
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                let Some((name, value)) = header.trim_end().split_once(": ") else {
                    break;
                };
                headers.insert(name.to_lowercase(), value.to_string());
            }
            let length = headers
                .get("content-length")
                .map_or(0, |length| length.parse().unwrap());
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();

            let (path, query) = address.split_once('?').unwrap_or((address, ""));
            let query = query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(name, value)| (name.to_string(), value.replace("%2F", "/")))
                .collect();
            let key = path.strip_prefix("/photos/").unwrap();
            let mut server = shared.lock().unwrap();
            server.asked.push(format!("{method} {address}"));
            if server.cut > 0 {
                server.cut -= 1;
                continue;
            }
            let (status, more, answer) = server.answer(method, key, &query, &headers, body);
            if let Some((count, stop)) = &server.stop_at
                && server.objects.len() >= *count
            {
                stop.store(true, Ordering::Relaxed);
            }
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status} Said\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n",
                answer.len()
            )
            .unwrap();
            stream.write_all(&answer).unwrap();
        }
    });
    (access, server)
}

/// A drive with two albums, things said of a photo, and one in the trash.
fn library(dir: &Path) -> Library {
    let shoot = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
            ("DSCF0003.JPG", jpeg(AUGUST, b"three")),
        ],
    );
    let lunch = card(
        &dir.join("other card"),
        &[("DSCF0009.JPG", jpeg(AUGUST, b"nine"))],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let album = import_card(&mut library, &shoot, &target(2026, 8, "Shoot")).album_dir;
    let developed = album.join("raw/darktable_exported");
    fs::create_dir(&developed).unwrap();
    fs::write(developed.join("DSCF0001.jpg"), b"developed").unwrap();
    import_card(&mut library, &lunch, &target(2026, 8, "Lunch"));
    let shoot = target(2026, 8, "Shoot");
    library
        .annotate(
            &shoot,
            &["DSCF0001".to_string()],
            &Change {
                caption: Some("Lunch & sushi".to_string()),
                stars: Some(4),
                ..Change::default()
            },
        )
        .unwrap();
    library
        .trash_photos(&shoot, &["DSCF0003".to_string()], "2026-12-27T10:00:00Z")
        .unwrap();
    library
}

/// Every file under `root`, with what it holds and when it was changed.
fn tree(root: &Path) -> BTreeMap<String, (Vec<u8>, std::time::SystemTime)> {
    fn walk(
        root: &Path,
        dir: &Path,
        found: &mut BTreeMap<String, (Vec<u8>, std::time::SystemTime)>,
    ) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                let name = name.replace('\\', "/");
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                found.insert(name, (fs::read(&path).unwrap(), modified));
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(root, root, &mut found);
    found
}

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

fn send(backup: &Backup, root: &Path, when: &str) -> Report {
    backup
        .send_library(root, &Albums::all(), when, &never(), &mut |_| {})
        .unwrap()
}

fn last_list(backup: &Backup) -> List {
    backup
        .list(backup.lists().unwrap().last().unwrap())
        .unwrap()
}

fn restore(backup: &Backup, folders: Option<&BTreeSet<String>>, to: &Path) -> Report {
    fs::create_dir_all(to).unwrap();
    backup
        .restore(&last_list(backup), folders, to, &never(), &mut |_| {})
        .unwrap()
}

const FIRST: &str = "2026-12-27T20:00:00Z";
const SECOND: &str = "2026-12-28T20:00:00Z";

#[test]
fn a_library_comes_back_the_same_from_the_passphrase_alone() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let before = tree(root);
    let (access, server) = stand_in();

    assert!(Backup::open(&access, PASSPHRASE).unwrap().is_none());
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let (mut told, mut sent) = ((0, 0), 0);
    let report = backup
        .send_library(
            root,
            &Albums::all(),
            FIRST,
            &never(),
            &mut |event| match event {
                BackupEvent::ToDo { files, bytes } => told = (files, bytes),
                BackupEvent::Bytes(bytes) if told.0 > 0 => sent += bytes,
                _ => {}
            },
        )
        .unwrap();
    assert_eq!((report.failed.len(), report.stopped), (0, false));
    assert_eq!(report.lacking, Some(BTreeSet::new()));
    // The four files of the albums and the one in the trash.
    assert_eq!(told.0, 5);
    assert_eq!(sent, told.1);
    assert_eq!(tree(root), before, "backing up wrote on the drive");

    // The storage learns neither a name nor what a file holds.
    for (key, body) in &server.lock().unwrap().objects {
        assert!(body.starts_with(b"age-encryption.org/v1\n"), "{key}");
        // Long enough not to be met by chance among encrypted letters.
        for known in ["2026-08 Shoot", "DSCF000", "Lunch & sushi", "Exif\0\0"] {
            assert!(
                before.values().any(|(content, _)| content
                    .windows(known.len())
                    .any(|part| part == known.as_bytes())),
                "{known} is nowhere on the drive"
            );
            assert!(!key.contains(known));
            let found = body
                .windows(known.len())
                .any(|part| part == known.as_bytes());
            assert!(!found, "{known} is in {key}");
        }
    }

    // As on a new computer: only what is needed to reach it, and the words.
    let backup = Backup::open(&access, PASSPHRASE).unwrap().unwrap();
    let new = dir.path().join("new");
    let report = restore(&backup, None, &new);
    assert_eq!((report.failed.len(), report.stopped), (0, false));
    let after = tree(&new);
    // What is only true of one drive.
    let own = |name: &String| {
        !name.starts_with(".rangee/library.db")
            && !name.ends_with("IDENTITY")
            && !name.ends_with("SYNCED")
    };
    let expected: Vec<_> = before.iter().filter(|(name, _)| own(name)).collect();
    let found: Vec<_> = after.iter().filter(|(name, _)| own(name)).collect();
    let names = |files: &[(&String, &(Vec<u8>, std::time::SystemTime))]| {
        files
            .iter()
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&found), names(&expected));
    assert!(found == expected, "a file is not the same");

    let restored = Library::open_or_create(&new).unwrap();
    assert_eq!(
        restored.album_paths().unwrap(),
        library.album_paths().unwrap()
    );
    assert_eq!(restored.annotated().unwrap(), library.annotated().unwrap());
    assert_eq!(restored.identity().library, library.identity().library);
    assert_ne!(restored.identity().copy, library.identity().copy);
    assert!(KeptAlbums::read(&new).unwrap().is_whole());
}

#[test]
fn the_file_of_a_speed_test_is_not_sent() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    fs::write(library.root().join(".rangee/speed-test.tmp"), "noise").unwrap();
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);

    let new = dir.path().join("new");
    restore(&backup, None, &new);

    assert!(new.join(".rangee").is_dir());
    assert!(!new.join(".rangee/speed-test.tmp").exists());
}

#[test]
fn what_is_there_is_never_sent_again_even_moved() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let root = library.root().to_path_buf();
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, &root, FIRST);

    let held = server.lock().unwrap().files();
    assert_eq!(send(&backup, &root, SECOND).files, 0);
    assert_eq!(server.lock().unwrap().files(), held);
    let days = backup.lists().unwrap();
    let whens: Vec<&str> = days.iter().map(|day| day.when.as_str()).collect();
    assert_eq!(whens, ["2026-12-27T20-00-00Z", "2026-12-28T20-00-00Z"]);

    library.rename_album("Shoot", "Portraits").unwrap();
    library
        .trash_photos(
            &target(2026, 8, "Lunch"),
            &["DSCF0009".to_string()],
            "2026-12-28T21:00:00Z",
        )
        .unwrap();
    let mut photos = None;
    backup
        .send_library(
            &root,
            &Albums::all(),
            "2026-12-29T20:00:00Z",
            &never(),
            &mut |event| {
                if let BackupEvent::ToDo { files, .. } = event {
                    photos = Some(files);
                }
            },
        )
        .unwrap();
    assert_eq!(photos, Some(0));
    let folders = last_list(&backup);
    let folders: Vec<&str> = folders.folders().collect();
    assert_eq!(folders, [LUNCH, "2026/2026-08 Portraits"]);

    // An earlier backup still tells the library as it was.
    let first = backup.list(&days[0]).unwrap();
    let old = dir.path().join("old");
    fs::create_dir(&old).unwrap();
    let report = backup
        .restore(&first, None, &old, &never(), &mut |_| {})
        .unwrap();
    assert!(report.failed.is_empty());
    assert!(old.join(SHOOT).join("DSCF0001.JPG").is_file());
}

#[test]
fn a_backup_is_refused_where_it_could_not_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);

    assert!(matches!(
        Backup::open_or_start(&access, "other words"),
        Err(Error::WrongPassphrase)
    ));

    // Its key gone, no other one is put there.
    server.lock().unwrap().objects.remove("key.age");
    assert!(Backup::open_or_start(&access, PASSPHRASE).is_err());
    assert!(!server.lock().unwrap().objects.contains_key("key.age"));
}

#[test]
fn a_backup_stopped_goes_on_and_what_was_sent_can_be_restored() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let mut done = Vec::new();
    let cancel = never();
    let mut photos = false;
    let report = backup
        .send_library(
            library.root(),
            &Albums::all(),
            FIRST,
            &cancel,
            &mut |event| match event {
                BackupEvent::ToDo { .. } => photos = true,
                BackupEvent::Done(place) if photos => {
                    done.push(place.to_string());
                    cancel.store(true, Ordering::Relaxed);
                }
                _ => {}
            },
        )
        .unwrap();
    assert!(report.stopped);
    assert_eq!(done, [format!("{LUNCH}/DSCF0009.JPG")]);
    // What the dashboard counts: a photo is there with all its files.
    let lacking = report.lacking.unwrap();
    assert_eq!(lacking.len(), 4);
    let held = |lacking: &BTreeSet<String>| {
        let seen = DriveSeen::online(&library, "a bucket", lacking, &[]).unwrap();
        assert_eq!(seen.disk.kind, DiskKind::Online);
        assert_eq!(DriveSeen::from_text(&seen.to_text()), Some(seen.clone()));
        seen.photos.len()
    };
    assert_eq!(held(&lacking), 1);
    assert_eq!(held(&BTreeSet::new()), 3);
    let raw = BTreeSet::from([format!("{SHOOT}/raw/DSCF0001.RAF")]);
    assert!(lacking.is_superset(&raw));
    assert_eq!(held(&raw), 2);

    let new = dir.path().join("new");
    let report = restore(&backup, None, &new);
    assert_eq!(report.failed.len(), 4);
    assert!(
        report
            .failed
            .iter()
            .all(|(_, why)| why == "it is not in this storage")
    );
    assert!(new.join(LUNCH).join("DSCF0009.JPG").is_file());

    let held = server.lock().unwrap().files();
    let report = send(&backup, library.root(), SECOND);
    assert_eq!((report.files, report.stopped), (4, false));
    assert_eq!(server.lock().unwrap().files(), held + 4);
    assert!(
        restore(&backup, None, &dir.path().join("whole"))
            .failed
            .is_empty()
    );
}

#[test]
fn a_backup_stopped_before_its_list_is_there_leaves_the_last_one() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let cancel = Arc::new(never());
    server.lock().unwrap().stop_at = Some((3, cancel.clone()));
    let report = backup
        .send_library(library.root(), &Albums::all(), FIRST, &cancel, &mut |_| {})
        .unwrap();
    assert!(report.stopped);
    assert_eq!(report.lacking, None);
    assert!(backup.lists().unwrap().is_empty());
}

#[test]
fn a_photo_damaged_on_the_drive_is_told_and_not_sent() {
    let dir = tempfile::tempdir().unwrap();
    let film = vec![7u8; 20 * 1024 * 1024];
    let photos = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, &film)),
            ("DSCF0002.JPG", jpeg(AUGUST, &film[1..])),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    // One byte changes at the end, and the drive does not tell.
    let path = library.root().join(SHOOT).join("DSCF0002.JPG");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let mut bytes = fs::read(&path).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&path, bytes).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();

    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let report = send(&backup, library.root(), FIRST);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0, format!("{SHOOT}/DSCF0002.JPG"));
    {
        let server = server.lock().unwrap();
        // Both went in parts, and those of the damaged one were dropped.
        let asked = |start: &str, end: &str| {
            let one = |asked: &&String| asked.starts_with(start) && asked.contains(end);
            server.asked.iter().filter(one).count()
        };
        assert_eq!(asked("POST", "?uploads="), 2);
        assert_eq!(asked("PUT", "partNumber=3"), 1);
        assert_eq!(asked("DELETE", "uploadId"), 1);
        assert!(server.uploads.is_empty());
    }
    // The large one that was whole comes back in several pieces.
    let new = dir.path().join("new");
    assert_eq!(restore(&backup, None, &new).failed.len(), 1);
    let whole = |root: &Path| fs::read(root.join(SHOOT).join("DSCF0001.JPG")).unwrap();
    assert!(whole(&new) == whole(library.root()));
}

#[test]
fn a_line_that_fails_a_moment_stops_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    server.lock().unwrap().cut = 1;
    let mut again = false;
    let report = backup
        .send_library(
            library.root(),
            &Albums::all(),
            FIRST,
            &never(),
            &mut |event| {
                if let BackupEvent::ToDo { .. } = event {
                    server.lock().unwrap().busy = 1;
                    again = true;
                }
            },
        )
        .unwrap();
    assert!(again && report.failed.is_empty() && !report.stopped);
    server.lock().unwrap().cut = 1;
    assert!(
        restore(&backup, None, &dir.path().join("new"))
            .failed
            .is_empty()
    );
}

#[test]
fn a_photo_thrown_away_meanwhile_is_told_and_stops_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let report = backup
        .send_library(root, &Albums::all(), FIRST, &never(), &mut |event| {
            if let BackupEvent::ToDo { .. } = event {
                fs::remove_file(root.join(SHOOT).join("DSCF0002.JPG")).unwrap();
            }
        })
        .unwrap();
    let gone = format!("{SHOOT}/DSCF0002.JPG");
    assert_eq!(
        report.failed,
        [(gone.clone(), "it is no longer there".to_string())]
    );
    assert_eq!(report.lacking, Some(BTreeSet::from([gone])));
}

#[test]
fn another_passphrase_opens_the_same_backup() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let before = server.lock().unwrap().objects.clone();

    // Who does not know the passphrase changes nothing.
    assert!(matches!(
        Backup::change_passphrase(&access, "other words", "newer words"),
        Err(Error::WrongPassphrase)
    ));
    assert_eq!(server.lock().unwrap().objects, before);

    let backup = Backup::change_passphrase(&access, PASSPHRASE, "newer words").unwrap();
    let after = server.lock().unwrap().objects.clone();
    let changed: Vec<&String> = after
        .iter()
        .filter(|(key, body)| before.get(*key) != Some(body))
        .map(|(key, _)| key)
        .collect();
    assert_eq!(changed, ["key.age"]);
    assert_eq!(after.len(), before.len());
    assert!(matches!(
        Backup::open(&access, PASSPHRASE),
        Err(Error::WrongPassphrase)
    ));
    let to = dir.path().join("to");
    fs::create_dir(&to).unwrap();
    let report = restore(&backup, None, &to);
    assert!(report.failed.is_empty());
    assert!(to.join(SHOOT).join("DSCF0001.JPG").is_file());

    // An emptied bucket begins again, with the new one.
    server.lock().unwrap().objects.clear();
    Backup::change_passphrase(&access, "newer words", "the last words").unwrap();
    assert!(Backup::open(&access, "the last words").unwrap().is_some());
}

#[test]
fn only_the_albums_chosen_are_sent_and_what_was_sent_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let root = library.root().to_path_buf();
    let (access, _) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let send_only = |albums: &Albums, when: &str| {
        let mut told = Vec::new();
        let report = backup
            .send_library(&root, albums, when, &never(), &mut |event| {
                if let BackupEvent::Album(name) = event {
                    told.push(name.map(str::to_string));
                }
            })
            .unwrap();
        (report, told)
    };
    let lunch = Albums::only("Lunch");
    let (report, told) = send_only(&lunch, FIRST);
    assert!(report.failed.is_empty());
    assert_eq!(told, [Some("Lunch".to_string())]);
    let photo = format!("{SHOOT}/DSCF0001.JPG");
    let lacking = report.lacking.unwrap();
    assert!(lacking.contains(&photo));
    assert!(lacking.iter().all(|place| place.starts_with(SHOOT)));
    assert_eq!(last_list(&backup).folders().collect::<Vec<_>>(), [LUNCH]);
    let held = DriveSeen::online(&library, "a bucket", &lacking, &[]).unwrap();
    assert_eq!(held.photos, library.photos_seen_in(&lunch).unwrap());
    assert_eq!(held.photos.len(), 1);
    // One that goes with neither: what was said of it wins.
    let mut albums = Albums::all();
    albums.say(Some("Shoot"), Some(false));
    assert!(albums.wants(Some("Lunch")) && !albums.wants(Some("Shoot")));
    assert!(albums.wants(None));
    albums.say(Some("Shoot"), None);
    assert_eq!(albums, Albums::all());

    // Another one sent instead: what was sent of the first is restored too.
    let shoot = Albums::only("Shoot");
    let (report, told) = send_only(&shoot, SECOND);
    assert_eq!(told, [Some("Shoot".to_string())]);
    assert_eq!(report.lacking, Some(BTreeSet::new()));
    let new = dir.path().join("new");
    let report = restore(&backup, None, &new);
    assert!(report.failed.is_empty());
    assert_eq!(tree(&new.join(LUNCH)), tree(&root.join(LUNCH)));
    assert!(new.join(&photo).is_file());

    // A photo moved to the album left out is found where it went.
    library
        .move_photos(
            &target(2026, 8, "Shoot"),
            &["DSCF0002".to_string()],
            Some("Lunch"),
        )
        .unwrap();
    let (report, _) = send_only(&shoot, "2026-12-29T20:00:00Z");
    assert_eq!(report.lacking, Some(BTreeSet::new()));
    let moved = dir.path().join("moved");
    assert!(restore(&backup, None, &moved).failed.is_empty());
    assert!(moved.join(LUNCH).join("DSCF0002.JPG").is_file());
    assert!(!moved.join(SHOOT).join("DSCF0002.JPG").exists());
}

/// Two drives of one library: the first holds both albums, the second only
/// Lunch.
fn two_drives(dir: &Path) -> (Library, Library) {
    let whole = library(dir);
    let there = dir.join("some");
    fs::create_dir(&there).unwrap();
    start_copy(whole.root(), &there).unwrap();
    let choice = KeptAlbums::new(Albums::only("Lunch"), BTreeSet::new());
    choice.write(&there).unwrap();
    let synced = sync(whole.root(), &there, FIRST, &never(), &mut |_| {}).unwrap();
    assert_eq!(synced.to_there.files, 1);
    let some = Library::open_or_create(&there).unwrap();
    assert_eq!(some.album_paths().unwrap(), [LUNCH]);
    (whole, some)
}

#[test]
fn a_drive_with_some_albums_leaves_those_of_another_in_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let (mut whole, mut some) = two_drives(dir.path());
    let (access, _) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, whole.root(), FIRST);

    let new = target(2026, 9, "Fair");
    let fair = card(
        &dir.path().join("third card"),
        &[("DSCF0010.JPG", jpeg(AUGUST, b"ten"))],
    );
    import_card(&mut some, &fair, &new);
    let report = send(&backup, some.root(), SECOND);
    assert!(report.failed.is_empty());
    assert_eq!(report.lacking, Some(BTreeSet::new()));
    // The 3-2-1 rule counts what both drives sent.
    let seen = DriveSeen::online(&some, "a bucket", &BTreeSet::new(), &report.photos).unwrap();
    assert_eq!(seen.photos.len(), 4);
    let ids = |photos: Vec<Seen>| photos.iter().map(|one| one.id).collect::<BTreeSet<_>>();
    let all = ids(seen.photos);
    assert!(all.is_superset(&ids(whole.photos_seen().unwrap())));
    let held = backup.held_of(some.root()).unwrap().unwrap();
    assert_eq!(ids(held.photos), all);

    let new = dir.path().join("new");
    assert!(restore(&backup, None, &new).failed.is_empty());
    let album = |root: &Path| tree(&root.join(SHOOT));
    assert_eq!(album(&new), album(whole.root()));
    assert!(new.join("2026/2026-09 Fair/DSCF0010.JPG").is_file());
    assert!(KeptAlbums::read(&new).unwrap().is_whole());

    // Deleted or renamed where it is, an album is no longer in the backup
    // as it was.
    some.rename_album("Lunch", "Meal").unwrap();
    some.trash_album("Fair", "2026-12-29T10:00:00Z").unwrap();
    send(&backup, some.root(), "2026-12-29T20:00:00Z");
    let folders = |list: List| list.folders().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(folders(last_list(&backup)), ["2026/2026-08 Meal", SHOOT]);
    whole.trash_album("Shoot", "2026-12-29T21:00:00Z").unwrap();
    send(&backup, whole.root(), "2026-12-29T22:00:00Z");
    assert!(!folders(last_list(&backup)).contains(&SHOOT.to_string()));
}

#[test]
fn what_another_drive_said_since_the_last_sync_is_told_before_it_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let (mut whole, mut some) = two_drives(dir.path());
    let (access, _) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let lunch = target(2026, 8, "Lunch");
    let say = |library: &mut Library, caption: &str| {
        let change = Change {
            caption: Some(caption.to_string()),
            ..Change::default()
        };
        let photo = ["DSCF0009".to_string()];
        library.annotate(&lunch, &photo, &change).unwrap();
    };
    let newer = |root: &Path| backup.newer_there(root, &Albums::all()).unwrap();
    // What was said is dated now, which these syncs come after or before.
    let (long_ago, later) = ("2020-01-01T00:00:00Z", "2100-01-01T00:00:00Z");
    let sync_at = |when: &str| {
        sync(
            &dir.path().join("drive"),
            &dir.path().join("some"),
            when,
            &never(),
            &mut |_| {},
        )
        .unwrap();
    };
    assert!(newer(some.root()).is_empty(), "nothing was ever sent");
    sync_at(long_ago);
    say(&mut whole, "Noodles");
    send(&backup, whole.root(), &rangee_core::now_utc());

    assert!(newer(whole.root()).is_empty(), "it sent it itself");
    let told = newer(some.root());
    // Shoot is newer too, but that drive does not hold it.
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].album.as_deref(), Some("Lunch"));
    assert_eq!(told[0].copy, whole.identity().copy);
    let others = Albums::only("Shoot");
    assert!(backup.newer_there(some.root(), &others).unwrap().is_empty());

    // Synced since: what is said here afterwards is the latest.
    sync_at(later);
    assert!(newer(some.root()).is_empty());
    say(&mut some, "Soup");
    assert!(newer(some.root()).is_empty());

    // Brought back from the backup, a drive knows what was sent until then.
    let new = dir.path().join("new");
    restore(&backup, None, &new);
    let mut new = Library::open_or_create(&new).unwrap();
    say(&mut new, "Rice");
    assert!(newer(new.root()).is_empty());
}

#[test]
fn a_backup_after_a_sync_cut_short_keeps_the_photos_that_did_not_come() {
    let dir = tempfile::tempdir().unwrap();
    let mut whole = library(dir.path());
    let (access, _) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, whole.root(), FIRST);
    let there = dir.path().join("cut");
    fs::create_dir(&there).unwrap();
    start_copy(whole.root(), &there).unwrap();
    let cancel = never();
    let stopped = sync(whole.root(), &there, FIRST, &cancel, &mut |event| {
        if let SyncEvent::Brought(file) = event
            && file.folder == SHOOT
            && file.name == "DSCF0001.JPG"
        {
            cancel.store(true, Ordering::Relaxed);
        }
    });
    assert!(stopped.unwrap().to_there.stopped);
    assert!(there.join(SHOOT).join("DSCF0001.JPG").is_file());
    assert!(!there.join(SHOOT).join("DSCF0002.JPG").exists());

    let report = send(&backup, &there, SECOND);
    assert_eq!(report.lacking, Some(BTreeSet::new()));
    assert_eq!(report.photos.len(), 3);
    let new = dir.path().join("new");
    assert!(restore(&backup, None, &new).failed.is_empty());
    for photo in ["DSCF0001.JPG", "DSCF0002.JPG", "raw/DSCF0001.RAF"] {
        assert!(new.join(SHOOT).join(photo).is_file(), "{photo}");
    }

    // A photo thrown away where it was does not come back.
    let two = ["DSCF0002".to_string()];
    let shoot = target(2026, 8, "Shoot");
    whole
        .trash_photos(&shoot, &two, "2026-12-29T10:00:00Z")
        .unwrap();
    send(&backup, whole.root(), "2026-12-29T20:00:00Z");
    let after = dir.path().join("after");
    restore(&backup, None, &after);
    assert!(!after.join(SHOOT).join("DSCF0002.JPG").exists());
}

#[test]
fn each_album_is_summed_up() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let sums = library.album_sums().unwrap();
    let told: Vec<_> = sums
        .iter()
        .map(|sum| (sum.name.as_deref(), sum.folders.clone(), sum.photos))
        .collect();
    assert_eq!(
        told,
        [
            (Some("Lunch"), vec![LUNCH.to_string()], 1),
            (Some("Shoot"), vec![SHOOT.to_string()], 2)
        ]
    );
    let shoot = &sums[1];
    let on_disk: u64 = tree(&library.root().join(SHOOT))
        .into_iter()
        // The photos of the album, not what is said of them nor its trash.
        .filter(|(path, _)| !path.starts_with(".rangee"))
        .filter(|(path, _)| path.ends_with(".JPG") || path.ends_with(".RAF"))
        .map(|(_, (bytes, _))| bytes.len() as u64)
        .sum();
    assert_eq!(shoot.bytes, on_disk);
    assert_eq!((shoot.analysed, shoot.marked), (0, 0));
    let day = chrono::NaiveDate::from_ymd_opt(2026, 8, 12).unwrap();
    assert_eq!(shoot.days(), Some((day, day)));
    let marked = ["DSCF0002".to_string()];
    library
        .mark_photos(&target(2026, 8, "Shoot"), &marked, true)
        .unwrap();
    assert_eq!(library.album_sums().unwrap()[1].marked, 1);
}

#[test]
fn photos_are_kept_as_asked_and_the_rest_as_usual() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE)
        .unwrap()
        .stored_as(StorageClass::InfrequentAccess);
    send(&backup, library.root(), FIRST);
    let classes = server.lock().unwrap().classes.clone();
    let (lists, files): (Vec<_>, Vec<_>) = classes
        .iter()
        .partition(|(key, _)| key.starts_with("lists/"));
    assert!(!lists.is_empty() && lists.iter().all(|(_, class)| *class == "STANDARD"));
    assert!(files.iter().any(|(_, class)| *class == "STANDARD_IA"));
}

#[test]
fn a_container_filled_by_the_storage_tells_alone_what_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let (second, copy) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let copy_all = |but: &str| {
        let mut objects = server.lock().unwrap().objects.clone();
        objects.retain(|key, _| but.is_empty() || !key.starts_with(but));
        copy.lock().unwrap().objects = objects;
    };
    // Opening it begins nothing: the key of the first is still to come.
    assert!(Backup::open(&second, PASSPHRASE).unwrap().is_none());
    assert!(copy.lock().unwrap().objects.is_empty());
    copy_all("");
    let there = Backup::open(&second, PASSPHRASE).unwrap().unwrap();
    let lacking = || {
        let held = there.held_of(library.root()).unwrap();
        held.map(|held| held.lacking)
    };
    assert_eq!(lacking(), None);

    send(&backup, library.root(), FIRST);
    copy_all("");
    assert_eq!(lacking(), Some(BTreeSet::new()));
    // Files no list there tells of could not be found again.
    copy_all("lists/");
    assert_eq!(lacking(), None);

    // Any one content that did not arrive, named by its place: a photo, or
    // what goes with the photos.
    let mut named = BTreeSet::new();
    let keys: Vec<String> = server.lock().unwrap().objects.keys().cloned().collect();
    let files = keys.iter().filter(|key| key.starts_with("files/"));
    for key in files.clone() {
        copy_all(key);
        let one = lacking().unwrap();
        assert!(!one.is_empty(), "{key}");
        named.extend(one);
    }
    assert!(named.len() >= files.count());
    assert!(named.iter().any(|place| place.ends_with(".JPG")));

    // The first is gone for good: the backup goes on with the second.
    server.lock().unwrap().objects.clear();
    send(&there, library.root(), "2026-12-28T09:00:00Z");
    assert_eq!(lacking(), Some(BTreeSet::new()));
    let new = dir.path().join("new");
    assert!(restore(&there, None, &new).failed.is_empty());
}

#[test]
fn a_passphrase_drawn_is_six_words_never_the_same() {
    let list = include_str!("../words/passphrase.txt");
    let known: BTreeSet<&str> = list.lines().collect();
    // A power of two, so that no word is drawn more often than another.
    assert_eq!((list.lines().count(), known.len()), (2048, 2048));
    let drawn: BTreeSet<String> = (0..50).map(|_| random_passphrase().unwrap()).collect();
    assert_eq!(drawn.len(), 50);
    for passphrase in &drawn {
        let words: Vec<&str> = passphrase.split(' ').collect();
        assert_eq!(words.len(), 6);
        assert!(words.iter().all(|word| known.contains(word)));
    }
}

#[test]
fn a_bucket_tells_whether_it_keeps_versions() {
    let (access, server) = stand_in();
    let bucket = Bucket::new(&access);
    assert_eq!(bucket.keeps_versions().unwrap(), Some(false));
    server.lock().unwrap().versions = true;
    assert_eq!(bucket.keeps_versions().unwrap(), Some(true));
}

#[test]
fn a_restore_stopped_goes_on_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let list = last_list(&backup);
    let new = dir.path().join("new");
    fs::create_dir(&new).unwrap();

    let cancel = never();
    let report = backup
        .restore(&list, None, &new, &cancel, &mut |event| {
            if let BackupEvent::Done(_) = event {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
    assert_eq!((report.files, report.stopped), (1, true));
    assert!(Identity::read(&new).unwrap().is_none());
    let begun = can_restore_in(&new).unwrap().unwrap();
    assert_eq!((begun.when.as_str(), begun.folders), (FIRST, None));
    // Not with something else asked for.
    let lunch = BTreeSet::from([LUNCH.to_string()]);
    assert!(matches!(
        backup.restore(&list, Some(&lunch), &new, &never(), &mut |_| {}),
        Err(Error::NotEmpty(_))
    ));

    let (mut all, mut left) = (0, 0);
    let count = |to: &mut usize, event: BackupEvent| {
        if let BackupEvent::ToDo { files, .. } = event {
            *to = files;
        }
    };
    let report = backup
        .restore(&list, None, &new, &never(), &mut |event| {
            count(&mut left, event)
        })
        .unwrap();
    assert_eq!((report.files, report.stopped), (left, false));
    let whole = dir.path().join("whole");
    fs::create_dir(&whole).unwrap();
    backup
        .restore(&list, None, &whole, &never(), &mut |event| {
            count(&mut all, event)
        })
        .unwrap();
    assert_eq!(left, all - 1);

    // Finished, the folder is a library like another: not written over.
    assert!(matches!(
        backup.restore(&list, None, &new, &never(), &mut |_| {}),
        Err(Error::NotEmpty(_))
    ));
}

#[test]
fn a_restore_of_some_albums_stopped_tells_which() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let new = dir.path().join("new");
    fs::create_dir(&new).unwrap();
    let lunch = BTreeSet::from([LUNCH.to_string()]);
    backup
        .restore(
            &last_list(&backup),
            Some(&lunch),
            &new,
            &AtomicBool::new(true),
            &mut |_| {},
        )
        .unwrap();
    let begun = can_restore_in(&new).unwrap().unwrap();
    assert_eq!(begun.folders, Some(lunch.clone()));
    assert!(restore(&backup, Some(&lunch), &new).failed.is_empty());
    assert_eq!(tree(&new.join(LUNCH)), tree(&library.root().join(LUNCH)));
}

#[test]
fn a_library_is_restored_only_where_nothing_is() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    // A disk just formatted, that photos were once deleted from.
    let disk = dir.path().join("disk");
    for name in ["lost+found", ".Trash-1000"] {
        fs::create_dir_all(disk.join(name)).unwrap();
    }
    assert_eq!(can_restore_in(&disk).unwrap(), None);
    fs::write(disk.join("a letter"), b"mine").unwrap();
    assert!(matches!(can_restore_in(&disk), Err(Error::NotEmpty(_))));

    let inside = library.root().join("2026/new");
    fs::create_dir(&inside).unwrap();
    assert!(matches!(can_restore_in(&inside), Err(Error::InALibrary(_))));
}

#[test]
fn a_backup_tells_the_albums_that_can_be_restored() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let list = last_list(&backup);
    let albums = backup.restorable(&list).unwrap();
    let told: Vec<_> = albums
        .iter()
        .map(|album| (album.name.as_deref(), album.photos, album.lacking))
        .collect();
    // Neither the photo in the trash, nor the picture made of another one.
    assert_eq!(told, [(Some("Lunch"), 1, 0), (Some("Shoot"), 2, 0)]);
    assert_eq!(albums[0].folders, [LUNCH]);
    let weigh = |folder: &str| -> u64 {
        let files = tree(&library.root().join(folder));
        files.values().map(|(body, _)| body.len() as u64).sum()
    };
    assert_eq!(albums[0].bytes, weigh(LUNCH));
    assert_eq!(albums[1].bytes, weigh(SHOOT));

    // What the storage lost is not promised.
    server
        .lock()
        .unwrap()
        .objects
        .retain(|key, _| !key.starts_with("files/"));
    let albums = backup.restorable(&list).unwrap();
    assert_eq!((albums[1].photos, albums[1].lacking), (0, 2));
    assert_eq!(albums[1].bytes, 0);
}

#[test]
fn a_backup_is_looked_at_without_bringing_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let shoot = library.root().join(SHOOT);
    let pictures = ThumbStore::open_or_create(&shoot).unwrap();
    pictures.put("DSCF0001", b"small one").unwrap();
    drop(pictures);
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let before = server.lock().unwrap().objects.clone();
    let kept = dir.path().join("kept");
    assert!(days_kept(&kept).unwrap().is_empty());

    let day = backup.lists().unwrap().pop().unwrap();
    let look = look_at(&backup, &day, &kept);
    assert_eq!(look.when(), FIRST);
    let list = last_list(&backup);
    assert_eq!(look.albums(), backup.restorable(&list).unwrap());
    assert!(!look.is_kept(SHOOT));
    let mut brought = 0;
    let mut count = |event: BackupEvent| {
        if let BackupEvent::ToDo { files, .. } = event {
            brought += files;
        }
    };
    assert!(look.bring(&backup, SHOOT, &never(), &mut count).unwrap());
    assert!(look.bring(&backup, SHOOT, &never(), &mut count).unwrap());
    // Its texts and its small pictures, once.
    assert_eq!(brought, 2);

    let photos = look.photos(SHOOT).unwrap();
    let told: Vec<(&str, usize, &str, u8)> = photos
        .iter()
        .map(|photo| {
            let said = &photo.said;
            let first = &photo.files[0];
            (&*first.stem, photo.files.len(), &*said.caption, said.stars)
        })
        .collect();
    // Without the one in the trash.
    assert_eq!(
        told,
        [("DSCF0001", 2, "Lunch & sushi", 4), ("DSCF0002", 1, "", 0)]
    );
    assert_eq!(photos[0].files[0].name, "DSCF0001.JPG");
    let pictures = look.pictures(SHOOT).unwrap();
    assert_eq!(pictures, [("DSCF0001".to_string(), b"small one".to_vec())]);

    // A photo comes when it is asked for, and only once.
    let seen = dir.path().join("seen");
    let raw = photos[0].files[1].name.as_str();
    let ask =
        |look: &Look, name: &str| look.file(&backup, SHOOT, name, &seen, &never(), &mut |_| {});
    let file = ask(&look, raw).unwrap().unwrap();
    assert_eq!(fs::read(&file).unwrap(), fs::read(shoot.join(raw)).unwrap());
    let asked = server.lock().unwrap().asked.len();
    assert_eq!(ask(&look, raw).unwrap(), Some(file));
    assert_eq!(server.lock().unwrap().asked.len(), asked);
    assert_eq!(server.lock().unwrap().objects, before);

    // The same without the storage.
    assert_eq!(days_kept(&kept).unwrap(), std::slice::from_ref(&day));
    let again = Look::at_kept(&day, &kept).unwrap();
    assert_eq!(again.albums(), look.albums());
    assert!(again.is_kept(SHOOT) && !again.is_kept(LUNCH));
    assert_eq!(again.photos(SHOOT).unwrap(), photos);
    assert_eq!(server.lock().unwrap().asked.len(), asked);
    forget(&kept).unwrap();
    assert!(!kept.exists() && days_kept(&kept).unwrap().is_empty());
}

#[test]
fn an_earlier_backup_shows_a_photo_thrown_away_since() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let gone = ["DSCF0002".to_string()];
    let when = "2026-12-28T10:00:00Z";
    library
        .trash_photos(&target(2026, 8, "Shoot"), &gone, when)
        .unwrap();
    send(&backup, library.root(), "2026-12-28T20:00:00Z");
    let kept = dir.path().join("kept");
    let stems = |look: &Look| -> Vec<String> {
        assert!(look.bring(&backup, SHOOT, &never(), &mut |_| {}).unwrap());
        let photos = look.photos(SHOOT).unwrap().into_iter();
        photos.map(|photo| photo.files[0].stem.clone()).collect()
    };
    let days = backup.lists().unwrap();
    let [first, last] = [0, 1].map(|at| look_at(&backup, &days[at], &kept));
    assert_eq!(stems(&last), ["DSCF0001"]);
    assert_eq!(stems(&first), ["DSCF0001", "DSCF0002"]);
    // One day of each album is kept: the last looked at.
    assert!(first.is_kept(SHOOT) && !last.is_kept(SHOOT));
    assert!(last.photos(SHOOT).is_err() && last.pictures(SHOOT).is_err());
}

#[test]
fn a_look_tells_what_the_storage_lost_and_leaves_nothing_when_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let kept = dir.path().join("kept");
    let day = backup.lists().unwrap().pop().unwrap();
    let raw = fs::read(library.root().join(SHOOT).join("raw/DSCF0001.RAF")).unwrap();
    {
        let mut server = server.lock().unwrap();
        let key = key_of(&server);
        let is_raw = |body: &Vec<u8>| age::decrypt(&key, body).is_ok_and(|open| open == raw);
        server.objects.retain(|_, body| !is_raw(body));
    }
    let look = look_at(&backup, &day, &kept);
    assert_eq!((look.albums()[1].photos, look.albums()[1].lacking), (1, 1));
    let stopped = AtomicBool::new(true);
    assert!(!look.bring(&backup, SHOOT, &stopped, &mut |_| {}).unwrap());
    assert!(!look.is_kept(SHOOT));
    let albums = kept.join(&library.identity().library).join("albums");
    assert_eq!(fs::read_dir(albums).unwrap().count(), 0);

    assert!(look.bring(&backup, SHOOT, &never(), &mut |_| {}).unwrap());
    let photos = look.photos(SHOOT).unwrap();
    assert_eq!(photos[0].lacking, ["raw/DSCF0001.RAF"]);
    let seen = dir.path().join("seen");
    let ask = |name: &str, cancel: &AtomicBool| {
        look.file(&backup, SHOOT, name, &seen, cancel, &mut |_| {})
    };
    let refused = ask("raw/DSCF0001.RAF", &never()).unwrap_err();
    assert!(refused.to_string().contains("not in this storage"));
    assert_eq!(ask("DSCF0001.JPG", &stopped).unwrap(), None);
    assert!(ask("DSCF0001.JPG", &never()).unwrap().is_some());
}

fn look_at(backup: &Backup, day: &Day, kept: &Path) -> Look {
    let looks = Look::at(backup, std::slice::from_ref(day), kept).unwrap();
    looks.into_iter().next().unwrap()
}

/// The last backup, looked at with the photos of these folders brought.
fn looked(backup: &Backup, dir: &Path, folders: &[&str]) -> Look {
    let day = backup.lists().unwrap().pop().unwrap();
    let look = look_at(backup, &day, &dir.join("kept"));
    for folder in folders {
        assert!(look.bring(backup, folder, &never(), &mut |_| {}).unwrap());
    }
    look
}

fn wanted(folder: &str, stems: &[&str]) -> BTreeMap<String, Vec<String>> {
    let stems = stems.iter().map(|stem| stem.to_string()).collect();
    BTreeMap::from([(folder.to_string(), stems)])
}

fn bring_back(look: &Look, backup: &Backup, library: &mut Library, stems: &[&str]) -> BroughtBack {
    look.bring_back(
        backup,
        library,
        &wanted(SHOOT, stems),
        &never(),
        &mut |_| {},
    )
    .unwrap()
}

fn back(photos: usize) -> BroughtBack {
    BroughtBack {
        photos,
        ..BroughtBack::default()
    }
}

#[test]
fn an_album_does_not_come_back_when_another_drive_uses_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let look = looked(&backup, dir.path(), &[SHOOT]);
    library
        .trash_album("Shoot", "2026-12-28T10:00:00Z")
        .unwrap();
    let other = other_shoot(dir.path());
    let known = dir.path().join("known");
    remember(&other, &known, 100).unwrap();
    exchange(&known, library.root(), &library.identity().copy).unwrap();

    let photo = wanted(SHOOT, &["DSCF0001"]);
    let refused = look.bring_back(&backup, &mut library, &photo, &never(), &mut |event| {
        assert!(!matches!(event, BackupEvent::Failed(..)));
    });

    let Err(Error::AlbumNamedElsewhere { name, drive }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!((name.as_str(), drive.as_path()), ("Shoot", other.root()));
    assert!(!library.root().join(SHOOT).exists());
    assert!(!library.root().join(".rangee/coming-back").exists());
}

/// A drive with an album of the same name, and another photo in it.
fn other_shoot(dir: &Path) -> Library {
    let mut other = Library::open_or_create(&dir.join("another")).unwrap();
    let photos = card(
        &dir.join("another card"),
        &[("DSCF7000.JPG", jpeg(AUGUST, b"another"))],
    );
    import_card(&mut other, &photos, &target(2026, 8, "Shoot"));
    other
}

#[test]
fn a_photo_deleted_for_good_comes_back_as_it_was_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let root = library.root().to_path_buf();
    let shoot = root.join(SHOOT);
    ThumbStore::open_or_create(&shoot)
        .unwrap()
        .put("DSCF0001", b"small one")
        .unwrap();
    // Another drive holds the same photos.
    let other = dir.path().join("other");
    fs::create_dir(&other).unwrap();
    start_copy(&root, &other).unwrap();
    let sync_at = |when: &str| {
        sync(&root, &other, when, &never(), &mut |_: SyncEvent| {}).unwrap();
    };
    sync_at("2026-12-27T19:00:00Z");
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, &root, FIRST);
    let before = server.lock().unwrap().objects.clone();
    let album = target(2026, 8, "Shoot");
    let photo_files = || -> BTreeMap<String, Vec<u8>> {
        let names = [
            "DSCF0001.JPG",
            "raw/DSCF0001.RAF",
            "raw/darktable_exported/DSCF0001.jpg",
        ];
        names
            .iter()
            .filter_map(|name| Some((name.to_string(), fs::read(shoot.join(name)).ok()?)))
            .collect()
    };
    let files = photo_files();
    assert_eq!(files.len(), 3);
    let row = |library: &Library| library.photos_in_album(SHOOT).unwrap()[0].clone();
    let said = library.annotated().unwrap();
    let first = row(&library);

    let gone = ["DSCF0001".to_string()];
    library
        .trash_photos(&album, &gone, "2026-12-28T10:00:00Z")
        .unwrap();
    library.empty_trash(&album).unwrap();
    assert!(photo_files().is_empty());

    let look = looked(&backup, dir.path(), &[SHOOT]);
    let report = bring_back(&look, &backup, &mut library, &["DSCF0001"]);
    assert_eq!(report, back(1));
    assert_eq!(photo_files(), files);
    assert_eq!(library.annotated().unwrap(), said);
    assert_eq!(row(&library).stem, first.stem);
    let small = ThumbStore::open_or_create(&shoot).unwrap().get("DSCF0001");
    assert_eq!(small.unwrap().unwrap(), b"small one");
    assert!(!root.join(".rangee/coming-back").exists());
    assert_eq!(server.lock().unwrap().objects, before);

    // Neither the other drive, nor this one, throws it away again.
    sync_at("2026-12-29T10:00:00Z");
    assert_eq!(photo_files(), files);
    assert!(other.join(SHOOT).join("DSCF0001.JPG").exists());
    library.rebuild().unwrap();
    assert_eq!(library.annotated().unwrap(), said);

    // It is there: asked again, nothing is downloaded.
    let asked = server.lock().unwrap().asked.len();
    let again = bring_back(&look, &backup, &mut library, &["DSCF0001"]);
    assert_eq!((again.photos, again.already), (0, 1));
    assert_eq!(server.lock().unwrap().asked.len(), asked);
}

#[test]
fn a_photo_in_the_trash_leaves_it_and_nothing_is_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let album = target(2026, 8, "Shoot");
    let gone = ["DSCF0002".to_string()];
    library
        .trash_photos(&album, &gone, "2026-12-28T10:00:00Z")
        .unwrap();
    let look = looked(&backup, dir.path(), &[SHOOT]);
    let asked = server.lock().unwrap().asked.len();
    let report = bring_back(&look, &backup, &mut library, &["DSCF0002"]);
    assert_eq!(report, back(1));
    assert_eq!(server.lock().unwrap().asked.len(), asked);
    let trash: Vec<String> = library
        .trashed_photos(&album)
        .unwrap()
        .into_iter()
        .map(|photo| photo.stem)
        .collect();
    assert_eq!(trash, ["DSCF0003"]);
    assert_eq!(library.photos_in_album(SHOOT).unwrap().len(), 2);
}

#[test]
fn photos_come_back_to_an_album_that_was_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    library
        .trash_album("Shoot", "2026-12-28T10:00:00Z")
        .unwrap();
    let look = looked(&backup, dir.path(), &[SHOOT]);
    let report = bring_back(&look, &backup, &mut library, &["DSCF0001", "DSCF0002"]);
    assert_eq!(report, back(2));
    let stems: Vec<String> = library
        .photos_in_album(SHOOT)
        .unwrap()
        .into_iter()
        .map(|photo| photo.stem)
        .collect();
    assert_eq!(stems, ["DSCF0001", "DSCF0002"]);
}

#[test]
fn a_photo_does_not_take_the_place_of_another() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let album = target(2026, 8, "Shoot");
    let gone = ["DSCF0002".to_string()];
    library
        .trash_photos(&album, &gone, "2026-12-28T10:00:00Z")
        .unwrap();
    library.empty_trash(&album).unwrap();
    let newer = jpeg(AUGUST, b"of another card");
    let card = card(
        &dir.path().join("third"),
        &[("DSCF0002.JPG", newer.clone())],
    );
    import_card(&mut library, &card, &album);
    let look = looked(&backup, dir.path(), &[SHOOT]);
    let report = bring_back(&look, &backup, &mut library, &["DSCF0002"]);
    assert_eq!(report.photos, 0);
    let place = format!("{SHOOT}/DSCF0002");
    assert_eq!(report.failed, [(place, NAME_TAKEN.to_string())]);
    let kept = fs::read(library.root().join(SHOOT).join("DSCF0002.JPG"));
    assert_eq!(kept.unwrap(), newer);
}

#[test]
fn a_file_deleted_without_rangee_is_put_back_in_its_place() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let raw = library.root().join(SHOOT).join("raw/DSCF0001.RAF");
    let content = fs::read(&raw).unwrap();
    fs::remove_file(&raw).unwrap();
    let look = looked(&backup, dir.path(), &[SHOOT]);
    let report = bring_back(&look, &backup, &mut library, &["DSCF0001"]);
    assert_eq!(report, back(1));
    assert_eq!(fs::read(&raw).unwrap(), content);
}

#[test]
fn only_whole_files_come_back_and_a_stop_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let shoot = library.root().join(SHOOT);
    let raw = fs::read(shoot.join("raw/DSCF0001.RAF")).unwrap();
    {
        let mut server = server.lock().unwrap();
        let key = key_of(&server);
        let is_raw = |body: &Vec<u8>| age::decrypt(&key, body).is_ok_and(|open| open == raw);
        server.objects.retain(|_, body| !is_raw(body));
    }
    let album = target(2026, 8, "Shoot");
    let gone = ["DSCF0001".to_string()];
    library
        .trash_photos(&album, &gone, "2026-12-28T10:00:00Z")
        .unwrap();
    library.empty_trash(&album).unwrap();
    let look = looked(&backup, dir.path(), &[SHOOT]);
    let asked = wanted(SHOOT, &["DSCF0001"]);
    let stopped = AtomicBool::new(true);
    let report = look
        .bring_back(&backup, &mut library, &asked, &stopped, &mut |_| {})
        .unwrap();
    assert!(report.stopped && report.photos == 0);
    assert!(!library.root().join(".rangee/coming-back").exists());
    assert_eq!(library.photos_in_album(SHOOT).unwrap().len(), 1);

    let report = bring_back(&look, &backup, &mut library, &["DSCF0001"]);
    assert_eq!(report.photos, 1);
    let place = format!("{SHOOT}/raw/DSCF0001.RAF");
    assert_eq!(report.failed, [(place, NOT_THERE.to_string())]);
    assert!(shoot.join("DSCF0001.JPG").exists());
    assert!(!shoot.join("raw/DSCF0001.RAF").exists());
}

#[test]
fn the_photos_that_stand_for_a_storage_are_some_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let photos = |albums: &Albums| -> Vec<String> {
        let held = library.photos_seen_in(albums).unwrap();
        let held = held.iter().map(|photo| photo.id).collect();
        let files = library.cover_files_among(&held).unwrap();
        let name = |file: &PathBuf| file.file_name().unwrap().to_str().unwrap().to_string();
        files.iter().map(name).collect()
    };
    assert_eq!(photos(&Albums::only("Lunch")), ["DSCF0009.JPG"]);
    assert_eq!(
        photos(&Albums::all()),
        ["DSCF0009.JPG", "DSCF0002.JPG", "DSCF0001.JPG"]
    );
    assert!(photos(&Albums::default()).is_empty());
}

#[test]
fn a_file_damaged_on_the_storage_is_told_and_not_restored() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let before: BTreeSet<String> = {
        let mut before = BTreeSet::new();
        backup
            .send_library(
                library.root(),
                &Albums::all(),
                FIRST,
                &never(),
                &mut |event| {
                    if let BackupEvent::ToDo { .. } = event {
                        before = server.lock().unwrap().objects.keys().cloned().collect();
                    }
                },
            )
            .unwrap();
        before
    };
    {
        // A byte of one photo changed, and one put for another of its size.
        let mut server = server.lock().unwrap();
        let key = key_of(&server);
        let mut photos: Vec<(usize, String)> = server
            .objects
            .iter()
            .filter(|(name, _)| !before.contains(*name))
            .map(|(name, body)| (age::decrypt(&key, body).unwrap().len(), name.clone()))
            .collect();
        photos.sort();
        let twins = photos.windows(2).position(|two| two[0].0 == two[1].0);
        let (_, one) = photos.remove(twins.unwrap());
        let (_, twin) = photos.remove(twins.unwrap());
        let other = server.objects[&twin].clone();
        server.objects.insert(one, other);
        let changed = server.objects.get_mut(&photos[0].1).unwrap();
        *changed.last_mut().unwrap() ^= 1;
    }
    let new = dir.path().join("new");
    let report = restore(&backup, None, &new);
    assert_eq!(report.failed.len(), 2, "{:?}", report.failed);
    for (place, why) in &report.failed {
        assert!(!new.join(place).exists());
        assert_eq!(why, NOT_AS_SENT);
    }
}

#[test]
fn only_the_albums_asked_for_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let new = dir.path().join("new");
    let report = restore(&backup, Some(&BTreeSet::from([LUNCH.to_string()])), &new);
    assert!(report.failed.is_empty());
    let restored = Library::open_or_create(&new).unwrap();
    assert_eq!(restored.album_paths().unwrap(), [LUNCH]);
    // A copy of some albums: a sync does not fill it, nor is it backed up
    // as if the others were gone.
    let kept = KeptAlbums::read(&new).unwrap();
    assert_eq!(kept.albums, Albums::only("Lunch"));
}

#[test]
fn a_database_that_cannot_be_read_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let db = library.root().join(LUNCH).join(".rangee/folder.db");
    fs::write(&db, b"this is no database at all, whatever its name says").unwrap();
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    let report = send(&backup, library.root(), FIRST);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0, LUNCH);
    let restored = dir.path().join("new");
    restore(&backup, None, &restored);
    assert!(restored.join(SHOOT).join("DSCF0001.JPG").is_file());
}

/// The key a backup holds, opened as the age tool does.
fn key_of(server: &Server) -> age::pq::Identity {
    let words = age::scrypt::Identity::new(SecretString::from(PASSPHRASE.to_string()));
    let key = age::decrypt(&words, &server.objects["key.age"]).unwrap();
    let key = String::from_utf8(key).unwrap();
    assert!(key.starts_with("AGE-SECRET-KEY-PQ-1"));
    key.trim().parse().unwrap()
}

/// What the documentation promises: the age tool alone opens a backup.
#[test]
fn a_backup_opens_without_rangee() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, library.root(), FIRST);
    let server = server.lock().unwrap();
    let key = key_of(&server);
    let photo = fs::read(library.root().join(SHOOT).join("DSCF0002.JPG")).unwrap();
    let found = server
        .objects
        .iter()
        .filter(|(name, _)| name.starts_with("files/"))
        .any(|(_, object)| age::decrypt(&key, object).unwrap() == photo);
    assert!(found);
}

/// Puts the lists of the backup where an earlier rangée did, as it wrote them.
fn as_an_earlier_rangee(server: &mut Server) {
    let key = key_of(server);
    let lists: Vec<String> = (server.objects.keys())
        .filter(|key| key.starts_with("lists/"))
        .cloned()
        .collect();
    for list in lists {
        let body = server.objects.remove(&list).unwrap();
        let mut told: serde_json::Value =
            serde_json::from_slice(&age::decrypt(&key, &body).unwrap()).unwrap();
        told.as_object_mut().unwrap().remove("drive").unwrap();
        let body = age::encrypt(&key.to_public(), told.to_string().as_bytes()).unwrap();
        let (_, when) = list.rsplit_once('/').unwrap();
        server.objects.insert(format!("lists/{when}"), body);
    }
}

fn restore_day(backup: &Backup, day: &Day, to: &Path) {
    fs::create_dir(to).unwrap();
    let list = backup.list(day).unwrap();
    let report = backup.restore(&list, None, to, &never(), &mut |_| {});
    assert_eq!(report.unwrap().failed, []);
}

#[test]
fn a_backup_of_one_drive_takes_in_a_second_one() {
    let dir = tempfile::tempdir().unwrap();
    let first = library(dir.path());
    let own = first.identity().library.clone();
    let (access, server) = stand_in();
    send(
        &Backup::open_or_start(&access, PASSPHRASE).unwrap(),
        first.root(),
        FIRST,
    );
    as_an_earlier_rangee(&mut server.lock().unwrap());
    let earlier = server.lock().unwrap().objects.clone();

    let backup = Backup::open(&access, PASSPHRASE).unwrap().unwrap();
    let days = backup.lists().unwrap();
    assert_eq!((days.len(), &days[0].library), (1, &own));
    assert_eq!(backup.list(&days[0]).unwrap().drive, None);
    let whole = |to: &Path, of: &Library| {
        for album in of.album_paths().unwrap() {
            assert_eq!(tree(&to.join(&album)), tree(&of.root().join(&album)));
        }
        let library = Identity::read(to).unwrap().unwrap().library;
        assert_eq!(library, of.identity().library);
    };
    let to = dir.path().join("before");
    restore_day(&backup, &days[0], &to);
    whole(&to, &first);
    assert_eq!(
        backup.held_of(first.root()).unwrap().unwrap().lacking.len(),
        0
    );

    // The second drive has an album of a folder of the same name.
    let second = other_shoot(dir.path());
    let held = backup.held_of(second.root()).unwrap().unwrap();
    assert!(!held.lacking.is_empty());
    assert_eq!(held.photos.len(), 3);
    let report = send(&backup, second.root(), SECOND);
    assert!(report.files > 0 && report.failed.is_empty());
    assert_eq!(report.lacking.unwrap().len(), 0);
    // The photos of both are there.
    assert_eq!(report.photos.len(), 4);
    let held = backup.held_of(first.root()).unwrap().unwrap();
    assert_eq!((held.lacking.len(), held.photos.len()), (0, 4));

    // What was there did not change, and none of it is sent again.
    {
        let server = server.lock().unwrap();
        for (key, body) in &earlier {
            assert_eq!(server.objects.get(key), Some(body), "{key}");
        }
    }
    assert_eq!(send(&backup, first.root(), "2026-12-29T20:00:00Z").files, 0);

    let days = backup.lists().unwrap();
    let of: Vec<&String> = days.iter().map(|day| &day.library).collect();
    let other = &second.identity().library;
    assert_eq!(of, [&own, other, &own]);
    assert_eq!(as_of(&days, &days[0].when), days[..1]);
    assert_eq!(as_of(&days, &days[1].when), days[..2]);
    assert_eq!(as_of(&days, &days[2].when), days[1..]);
    let drive = backup.list(&days[1]).unwrap().drive;
    assert_eq!(drive.as_deref(), Some("another"));
    for (at, of) in [&first, &second, &first].into_iter().enumerate() {
        let to = dir.path().join(format!("after {at}"));
        restore_day(&backup, &days[at], &to);
        whole(&to, of);
    }
}

#[test]
fn a_restore_stopped_does_not_go_on_with_another_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (library(dir.path()), other_shoot(dir.path()));
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    // At the very same time.
    send(&backup, first.root(), FIRST);
    send(&backup, second.root(), FIRST);
    let days = backup.lists().unwrap();
    let of = |library: &Library| {
        let day = days
            .iter()
            .find(|day| day.library == library.identity().library);
        day.unwrap()
    };
    let to = dir.path().join("to");
    fs::create_dir(&to).unwrap();
    let list = backup.list(of(&first)).unwrap();
    backup
        .restore(&list, None, &to, &AtomicBool::new(true), &mut |_| {})
        .unwrap();
    let begun = can_restore_in(&to).unwrap().unwrap();
    assert!(begun.is_of(of(&first)) && !begun.is_of(of(&second)));
    let other = backup.list(of(&second)).unwrap();
    assert!(matches!(
        backup.restore(&other, None, &to, &never(), &mut |_| {}),
        Err(Error::NotEmpty(_))
    ));
    // As an earlier rangée noted it.
    fs::write(to.join(".rangee/RESTORING"), FIRST).unwrap();
    let begun = can_restore_in(&to).unwrap().unwrap();
    assert!(begun.is_of(of(&first)));
    let report = backup.restore(&list, None, &to, &never(), &mut |_| {});
    assert!(!report.unwrap().stopped);
}

#[test]
fn the_albums_of_two_drives_are_looked_at_together() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (library(dir.path()), other_shoot(dir.path()));
    // A photo of the same name, in a folder of the same name.
    let mut second = second;
    let photos = card(
        &dir.path().join("third card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"not the same"))],
    );
    import_card(&mut second, &photos, &target(2026, 8, "Shoot"));
    let (access, _server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, first.root(), FIRST);
    send(&backup, second.root(), SECOND);
    let kept = dir.path().join("kept");
    let days = backup.lists().unwrap();
    let looks = Look::at(&backup, &days, &kept).unwrap();
    assert_eq!(looks[1].library(), second.identity().library);
    assert_eq!(looks[1].drive(), Some("another"));
    let seen = dir.path().join("seen");
    for (look, library) in looks.iter().zip([&first, &second]) {
        assert!(look.bring(&backup, SHOOT, &never(), &mut |_| {}).unwrap());
        let name = "DSCF0001.JPG";
        let file = look.file(&backup, SHOOT, name, &seen, &never(), &mut |_| {});
        let there = fs::read(library.root().join(SHOOT).join(name)).unwrap();
        assert_eq!(fs::read(file.unwrap().unwrap()).unwrap(), there);
    }
    // Neither took the place of the other.
    assert!(looks.iter().all(|look| look.is_kept(SHOOT)));
    assert_eq!(days_kept(&kept).unwrap(), days);
    assert_eq!(
        Look::at_kept(&days[1], &kept).unwrap().albums(),
        looks[1].albums()
    );
}

#[test]
fn the_list_of_another_drive_that_is_damaged_is_told_and_stops_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (library(dir.path()), other_shoot(dir.path()));
    let (access, server) = stand_in();
    let backup = Backup::open_or_start(&access, PASSPHRASE).unwrap();
    send(&backup, first.root(), FIRST);
    {
        let mut server = server.lock().unwrap();
        let mut lists = server.objects.iter_mut();
        let list = lists.find(|(key, _)| key.starts_with("lists/")).unwrap();
        *list.1 = b"damaged".to_vec();
    }
    let report = send(&backup, second.root(), SECOND);
    assert_eq!(report.failed.len(), 1);
    assert!(report.failed[0].0.starts_with("lists/"));
    assert_eq!(report.lacking.unwrap().len(), 0);
}
