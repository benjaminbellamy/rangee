// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{card, import_card, jpeg, raf, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::folder_db::FolderDb;
use rangee_core::immich::{Held, Immich};
use rangee_core::library_db::Library;
use rangee_core::publish::{Files, NotPublished, Service, publish};
use serde_json::{Value, json};

const AUGUST: &str = "2026:08:12 20:22:40";
const KEY: &str = "the-key";

/// What a stand-in for Immich was asked and what it holds.
#[derive(Default)]
struct Server {
    /// Each question: the method and the address, the checksum told in
    /// its heading, and what was sent.
    asked: Vec<(String, Option<String>, Vec<u8>)>,
    /// The checksum of each file held, in the order they came: the file
    /// at place `n` is called `asset-n`.
    assets: Vec<String>,
    stacks: Vec<Value>,
    /// The name of each album and the photos in it; the album at place
    /// `n` is called `album-n`.
    albums: Vec<(String, Vec<Value>)>,
}

impl Server {
    fn answer(&mut self, request: &str, checksum: Option<&str>, body: &[u8]) -> (u16, Value) {
        let sent: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        match request {
            "GET /api/server/version" => (200, json!({ "major": 4, "minor": 0, "patch": 0 })),
            "GET /api/assets/statistics" => (
                200,
                json!({ "images": self.assets.len(), "videos": 0, "total": self.assets.len() }),
            ),
            // The latest first, as many as asked.
            "POST /api/search/metadata" => {
                assert_eq!(
                    sent["orderBy"],
                    json!({ "field": "fileCreatedAt", "direction": "desc" })
                );
                let items: Vec<Value> = (0..self.assets.len())
                    .rev()
                    .take(sent["size"].as_u64().unwrap() as usize)
                    .map(|n| json!({ "id": format!("asset-{n}"), "type": "IMAGE" }))
                    .collect();
                (
                    200,
                    json!({ "assets": { "count": items.len(), "items": items, "nextCursor": null } }),
                )
            }
            "GET /api/albums" => (
                200,
                self.albums
                    .iter()
                    .enumerate()
                    .map(|(n, (name, _))| json!({ "id": format!("album-{n}"), "albumName": name }))
                    .collect(),
            ),
            "POST /api/assets/bulk-upload-check" => {
                let asset = &sent["assets"][0];
                let held = self
                    .assets
                    .iter()
                    .position(|held| asset["checksum"] == held.as_str());
                let name = asset["id"].as_str().unwrap();
                let result = match held {
                    Some(n) => json!({
                        "id": name, "action": "reject", "reason": "duplicate",
                        "assetId": format!("asset-{n}"), "isTrashed": false
                    }),
                    None if name.ends_with(".tif") => json!({
                        "id": name, "action": "reject", "reason": "unsupported-format"
                    }),
                    None => json!({ "id": name, "action": "accept" }),
                };
                (200, json!({ "results": [result] }))
            }
            "POST /api/assets" => {
                self.assets.push(checksum.unwrap().to_string());
                (
                    201,
                    json!({ "id": format!("asset-{}", self.assets.len() - 1), "status": "created" }),
                )
            }
            "POST /api/stacks" => {
                self.stacks.push(sent["assetIds"].clone());
                (201, json!({ "id": "stack" }))
            }
            "POST /api/albums" => {
                self.albums.push((
                    sent["albumName"].as_str().unwrap().to_string(),
                    sent["assetIds"].as_array().unwrap().clone(),
                ));
                (
                    201,
                    json!({ "id": format!("album-{}", self.albums.len() - 1) }),
                )
            }
            "PUT /api/albums/album-0/assets" => {
                let mut answers = Vec::new();
                for id in sent["ids"].as_array().unwrap() {
                    let held = self.albums[0].1.contains(id);
                    if !held {
                        self.albums[0].1.push(id.clone());
                    }
                    answers.push(if held {
                        json!({ "id": id, "success": false, "error": "duplicate" })
                    } else {
                        json!({ "id": id, "success": true })
                    });
                }
                (200, Value::Array(answers))
            }
            _ => (404, json!({ "message": format!("Cannot {request}") })),
        }
    }
}

/// Something that answers like Immich on this computer, until the test
/// ends, to who holds the key. Returns its address.
fn stand_in() -> (String, Arc<Mutex<Server>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let server = Arc::new(Mutex::new(Server::default()));
    let shared = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let request = first.rsplit_once(' ').unwrap().0.to_string();
            let (mut length, mut key, mut checksum) = (0, None, None);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                let (name, value) = line.split_once(':').unwrap();
                let value = value.trim().to_string();
                match name.to_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap(),
                    "x-api-key" => key = Some(value),
                    "x-immich-checksum" => checksum = Some(value),
                    "transfer-encoding" => panic!("the stand-in wants a length"),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let mut server = shared.lock().unwrap();
            let (status, answer) =
                if request == "GET /api/server/version" || key.as_deref() == Some(KEY) {
                    server.answer(&request, checksum.as_deref(), &body)
                } else {
                    (401, json!({ "message": "Invalid API key" }))
                };
            // A small picture is answered as it is, not as JSON.
            let picture = request
                .strip_prefix("GET /api/assets/")
                .and_then(|rest| rest.strip_suffix("/thumbnail?size=thumbnail"))
                .filter(|_| status == 404);
            let (status, answer) = match picture {
                Some(asset) => (200, format!("picture of {asset}")),
                None => (status, answer.to_string()),
            };
            server.asked.push((request, checksum, body));
            write!(
                reader.get_mut(),
                "HTTP/1.1 {status} Said\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
        }
    });
    (address, server)
}

/// A drive with one album: a photo with a JPEG and a raw file, one with a
/// JPEG only.
fn album_of_two(dir: &std::path::Path) -> (Library, PathBuf) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    (library, album)
}

const ALBUM: &str = "2026/2026-08 Shoot";

fn photos(names: &[&str]) -> Vec<(String, Vec<String>)> {
    vec![(
        ALBUM.to_string(),
        names.iter().map(|name| name.to_string()).collect(),
    )]
}

fn holds(body: &[u8], text: &str) -> bool {
    body.windows(text.len()).any(|part| part == text.as_bytes())
}

#[test]
fn photos_are_sent_once_with_what_is_said_of_them_and_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_two(dir.path());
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
    let (address, server) = stand_in();
    let immich = Immich::new(&format!("{address}/api/"), KEY);
    assert_eq!(immich.check().unwrap(), "Immich 4.0.0");

    let mut seen = Vec::new();
    let report = publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &immich,
        Files::BestOnly,
        Some("Lunch"),
        &AtomicBool::new(false),
        &mut |done| seen.push(done),
    )
    .unwrap();
    library.refresh_album(&shoot).unwrap();

    assert_eq!((report.new, report.already), (2, 0));
    assert!(report.not_published.is_empty());
    assert_eq!(report.album, Some(format!("{address}/albums/album-0")));
    assert_eq!(seen, [1, 2]);
    {
        let server = server.lock().unwrap();
        // Only the JPEG of each photo went, and no stack was made.
        let uploads: Vec<_> = server
            .asked
            .iter()
            .filter(|(request, ..)| request == "POST /api/assets")
            .collect();
        assert_eq!(uploads.len(), 2);
        let (_, checksum, first) = uploads[0];
        // The checksum told is the SHA-1 of the file, in hexadecimal.
        assert_eq!(checksum.as_ref().unwrap().len(), 40);
        assert_eq!(*checksum.as_ref().unwrap(), server.assets[0]);
        for field in [
            "name=\"assetData\"; filename=\"DSCF0001.JPG\"",
            "name=\"fileCreatedAt\"",
            "name=\"fileModifiedAt\"",
            "name=\"sidecarData\"; filename=\"DSCF0001.JPG.xmp\"",
            "Lunch &amp; sushi",
            "xmp:Rating=\"4\"",
        ] {
            assert!(holds(first, field), "{field} is missing");
        }
        // Nothing is said of the second photo: no XMP text goes with it.
        assert!(holds(&uploads[1].2, "filename=\"DSCF0002.JPG\""));
        assert!(!holds(&uploads[1].2, "sidecarData"));
        assert!(server.stacks.is_empty());
        assert_eq!(
            server.albums,
            [(
                "Lunch".to_string(),
                vec![json!("asset-0"), json!("asset-1")]
            )]
        );
    }
    // The album and the master record where each photo went.
    let published = library.published().unwrap();
    assert_eq!(published.len(), 2);
    assert_eq!(
        (published[0].0.as_str(), published[0].1.as_str()),
        (ALBUM, "DSCF0001")
    );
    assert_eq!(published[0].2.service, "immich");
    assert_eq!(published[0].2.link, format!("{address}/photos/asset-0"));
    assert_eq!(published[1].2.link, format!("{address}/photos/asset-1"));
    let recorded = FolderDb::open_or_create(&album)
        .unwrap()
        .published()
        .unwrap();
    assert_eq!(recorded[0].1, published[0].2);

    // Sent again, with the raw files this time: what the server holds is
    // not sent, the raw file is, and the two files of the photo are put
    // together, the JPEG first. The record of the first time stays.
    let report = publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &immich,
        Files::WithRaw,
        Some("Lunch"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    library.refresh_album(&shoot).unwrap();
    assert_eq!((report.new, report.already), (1, 1));
    let server = server.lock().unwrap();
    let uploads: Vec<_> = server
        .asked
        .iter()
        .filter(|(request, ..)| request == "POST /api/assets")
        .collect();
    assert_eq!(uploads.len(), 3);
    assert!(holds(&uploads[2].2, "filename=\"DSCF0001.RAF\""));
    assert_eq!(server.stacks, [json!(["asset-0", "asset-2"])]);
    assert_eq!(
        server.albums,
        [(
            "Lunch".to_string(),
            vec![json!("asset-0"), json!("asset-1")]
        )]
    );
    assert_eq!(library.published().unwrap(), published);
}

#[test]
fn an_account_tells_how_much_it_holds_and_shows_its_latest_photos() {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = album_of_two(dir.path());
    let (address, server) = stand_in();
    let immich = Immich::new(&address, KEY);

    // An account that holds nothing has nothing to show.
    assert_eq!(
        immich.glance(4).unwrap(),
        Held {
            count: 0,
            latest: Vec::new()
        }
    );

    publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &immich,
        Files::WithRaw,
        None,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    let held = server.lock().unwrap().assets.len();
    assert_eq!(held, 3);
    let glance = immich.glance(2).unwrap();
    assert_eq!(glance.count, 3);
    assert_eq!(
        glance.latest,
        [
            b"picture of asset-2".to_vec(),
            b"picture of asset-1".to_vec()
        ]
    );

    // A key the server refuses is told, not taken for an empty account.
    let refused = Immich::new(&address, "another key").glance(4);
    assert!(
        matches!(&refused, Err(Error::Publishing(said)) if said.contains("Invalid API key")),
        "{refused:?}"
    );
}

#[test]
fn an_exported_copy_goes_first_and_a_format_immich_refuses_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    std::fs::create_dir(album.join("exported")).unwrap();
    std::fs::write(album.join("exported/DSCF0001.jpg"), b"edited").unwrap();
    std::fs::write(album.join("exported/DSCF0002.tif"), b"edited too").unwrap();
    let (address, server) = stand_in();

    // No album is named: the photos go to the timeline only.
    let report = publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &Immich::new(&address, KEY),
        Files::BestOnly,
        None,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!((report.new, report.already), (1, 0));
    assert_eq!(report.album, None);
    assert_eq!(
        report.not_published,
        [NotPublished {
            name: "DSCF0002".to_string(),
            reason: "DSCF0002.tif: Immich does not take this format".to_string(),
        }]
    );
    let server = server.lock().unwrap();
    let uploads: Vec<_> = server
        .asked
        .iter()
        .filter(|(request, ..)| request == "POST /api/assets")
        .collect();
    assert_eq!(uploads.len(), 1);
    assert!(holds(&uploads[0].2, "filename=\"DSCF0001.jpg\""));
    assert!(holds(&uploads[0].2, "edited"));
    assert!(server.albums.is_empty());
    let recorded = FolderDb::open_or_create(&album)
        .unwrap()
        .published()
        .unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, "DSCF0001");
}

#[test]
fn a_refused_key_stops_everything_and_a_stop_is_no_error() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    let (address, server) = stand_in();

    let refused = Immich::new(&address, "another key");
    assert!(matches!(
        refused.check(),
        Err(Error::Publishing(reason)) if reason == "Immich answered 401: Invalid API key"
    ));
    let outcome = publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &refused,
        Files::BestOnly,
        Some("Lunch"),
        &AtomicBool::new(false),
        &mut |_| {},
    );
    assert!(matches!(outcome, Err(Error::Publishing(_))));

    // Stopped after the first photo: it is sent, recorded and in the
    // album; the second is left for another time.
    let cancel = AtomicBool::new(false);
    let report = publish(
        library.root(),
        &photos(&["DSCF0001", "DSCF0002"]),
        &Immich::new(&address, KEY),
        Files::BestOnly,
        Some("Lunch"),
        &cancel,
        &mut |_| cancel.store(true, Ordering::Relaxed),
    )
    .unwrap();
    assert_eq!((report.new, report.already), (1, 0));
    let server = server.lock().unwrap();
    assert_eq!(server.assets.len(), 1);
    assert_eq!(
        server.albums,
        [("Lunch".to_string(), vec![json!("asset-0")])]
    );
    let recorded = FolderDb::open_or_create(&album)
        .unwrap()
        .published()
        .unwrap();
    assert_eq!(recorded.len(), 1);
}
