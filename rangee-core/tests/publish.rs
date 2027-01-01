// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{card, import_card, jpeg, picture, raf, taken_by, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::drives::Folder;
use rangee_core::folder_db::FolderDb;
use rangee_core::immich::{Held, HeldAlbum, Immich};
use rangee_core::library_db::Library;
use rangee_core::marks::{Drawn, Marks, Placement, Text};
use rangee_core::publish::{Destination, Files, NotPublished, Published, Service, publish};
use rangee_core::rights::{Licence, Rights};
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
                    .map(|(n, (name, photos))| {
                        json!({
                            "id": format!("album-{n}"), "albumName": name,
                            "createdAt": format!("2026-12-{:02}T10:00:00.000Z", n + 1),
                            "assetCount": photos.len()
                        })
                    })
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
                let held = (0..self.assets.len()).map(|n| json!(format!("asset-{n}")));
                let held: Vec<Value> = held.collect();
                let asked = sent["assetIds"].as_array().unwrap();
                if asked.iter().any(|id| !held.contains(id)) {
                    return (
                        400,
                        json!({ "message": "Not found or no asset.update access" }),
                    );
                }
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

/// The folders of these photos, on their drive.
fn on_drive(library: &Library, photos: &[(String, Vec<String>)]) -> Vec<(Folder, Vec<String>)> {
    let photos = photos.iter();
    photos
        .map(|(folder, stems)| (Folder::new(library.root(), folder.as_str()), stems.clone()))
        .collect()
}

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
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
        &immich,
        Files::BestOnly,
        Some(&Destination::Named("Lunch".to_string())),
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
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
        &immich,
        Files::WithRaw,
        Some(&Destination::Named("Lunch".to_string())),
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
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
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
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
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
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
        &refused,
        Files::BestOnly,
        Some(&Destination::Named("Lunch".to_string())),
        &AtomicBool::new(false),
        &mut |_| {},
    );
    assert!(matches!(outcome, Err(Error::Publishing(_))));

    // Stopped after the first photo: it is sent, recorded and in the
    // album; the second is left for another time.
    let cancel = AtomicBool::new(false);
    let report = publish(
        &on_drive(&library, &photos(&["DSCF0001", "DSCF0002"])),
        &Immich::new(&address, KEY),
        Files::BestOnly,
        Some(&Destination::Named("Lunch".to_string())),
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

#[test]
fn a_licence_is_written_in_the_jpeg_sent_and_not_in_the_raw_file_nor_on_the_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    let before = std::fs::read(album.join("DSCF0001.JPG")).unwrap();
    let (address, server) = stand_in();
    let signed = Immich::new(&address, KEY).signed(Some(Rights {
        author: "Ada".to_string(),
        licence: Licence::ByNc,
    }));
    let send = || {
        let never = AtomicBool::new(false);
        let wanted = photos(&["DSCF0001"]);
        let files = Files::WithRaw;
        let report = publish(
            &on_drive(&library, &wanted),
            &signed,
            files,
            None,
            &never,
            &mut |_| {},
        );
        let report = report.unwrap();
        (report.new, report.already)
    };
    assert_eq!(send(), (1, 0));
    // The same again: Immich holds it.
    assert_eq!(send(), (0, 1));

    let server = server.lock().unwrap();
    let uploads = server
        .asked
        .iter()
        .filter(|(request, ..)| request == "POST /api/assets");
    let named: Vec<bool> = uploads
        .map(|(.., body)| holds(body, "© Ada, CC BY-NC 4.0"))
        .collect();
    assert_eq!(named, [true, false]);
    assert_eq!(std::fs::read(album.join("DSCF0001.JPG")).unwrap(), before);
}

#[test]
fn immich_is_told_the_author_a_photo_names() {
    let dir = tempfile::tempdir().unwrap();
    let photo = taken_by(&picture(300, 200, [90, 90, 90], 1), "Grace");
    let photos_on = card(&dir.path().join("card"), &[("DSCF0001.JPG", photo)]);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos_on, &target(2026, 8, "Shoot"));
    let (address, server) = stand_in();
    let signed = Immich::new(&address, KEY).signed(Some(Rights {
        author: "Ada".to_string(),
        licence: Licence::By,
    }));
    assert_eq!(send_first_with(&library, &signed), (1, 0));
    let server = server.lock().unwrap();
    let sent = server
        .asked
        .iter()
        .find(|(request, ..)| request == "POST /api/assets");
    let (.., body) = sent.unwrap();
    assert!(holds(body, "© Grace, CC BY 4.0") && !holds(body, "Ada"));
}

#[test]
fn a_photo_made_smaller_goes_as_a_copy_that_immich_knows_again() {
    let dir = tempfile::tempdir().unwrap();
    let said = jpeg(AUGUST, b"");
    let large = [
        &said[..said.len() - 2],
        &picture(1500, 1000, [90, 60, 60], 1)[2..],
    ]
    .concat();
    let from = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", large),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &from, &target(2026, 8, "Shoot"));
    let (address, server) = stand_in();
    let smaller = Immich::new(&address, KEY).no_larger_than(Some(1080));
    let send = || {
        let never = AtomicBool::new(false);
        let wanted = photos(&["DSCF0001"]);
        let files = Files::WithRaw;
        let sent = publish(
            &on_drive(&library, &wanted),
            &smaller,
            files,
            None,
            &never,
            &mut |_| {},
        );
        let sent = sent.unwrap();
        (sent.new, sent.already)
    };
    assert_eq!((send(), send()), ((1, 0), (0, 1)));
    let server = server.lock().unwrap();
    let uploads: Vec<&Vec<u8>> = server
        .asked
        .iter()
        .filter(|(request, ..)| request == "POST /api/assets")
        .map(|(.., body)| body)
        .collect();
    assert_eq!(uploads.len(), 1);
    let start = uploads[0]
        .windows(3)
        .position(|part| part == [0xFF, 0xD8, 0xFF]);
    let mut read = jpeg_decoder::Decoder::new(&uploads[0][start.unwrap()..]);
    read.read_info().unwrap();
    assert_eq!(read.info().unwrap().width, 1080);
}

#[test]
fn marked_copies_go_without_the_raw_files_each_with_a_code_the_drive_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let shown = |colour| {
        let said = jpeg(AUGUST, b"");
        [&said[..said.len() - 2], &picture(400, 300, colour, 1)[2..]].concat()
    };
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", shown([20, 20, 20])),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", shown([230, 230, 230])),
            // It holds no picture: it is not sent without its marks.
            ("DSCF0003.JPG", jpeg(AUGUST, b"three")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let (address, server) = stand_in();
    let marked = Immich::new(&address, KEY).marked(Some(Marks {
        text: Some(Text {
            drawn: covering(),
            placement: Placement::TopLeft,
            size: 5,
            colour: None,
            opacity: 85,
        }),
        hidden: true,
    }));
    let send = || {
        let never = AtomicBool::new(false);
        let wanted = photos(&["DSCF0001", "DSCF0002", "DSCF0003"]);
        let files = Files::WithRaw;
        publish(
            &on_drive(&library, &wanted),
            &marked,
            files,
            None,
            &never,
            &mut |_| {},
        )
        .unwrap()
    };
    let report = send();
    assert_eq!((report.new, report.already), (2, 0));
    assert_eq!(report.not_published[0].name, "DSCF0003");

    let recorded = FolderDb::open_or_create(&album)
        .unwrap()
        .published()
        .unwrap();
    let codes: Vec<&String> = recorded
        .iter()
        .map(|(_, one)| one.code.as_ref().unwrap())
        .collect();
    assert_eq!(codes.len(), 2);
    assert_ne!(codes[0], codes[1]);
    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();
    let known = library.published().unwrap();
    assert_eq!(known[0].2.code.as_ref(), Some(codes[0]));

    let server = server.lock().unwrap();
    let uploads = server
        .asked
        .iter()
        .filter(|(request, ..)| request == "POST /api/assets");
    // Light on the dark photo, dark on the light one, in the corner only.
    let seen: Vec<(bool, bool)> = uploads
        .map(|(.., body)| {
            let start = body.windows(3).position(|part| part == [0xFF, 0xD8, 0xFF]);
            let mut read = jpeg_decoder::Decoder::new(&body[start.unwrap()..]);
            let rgb = read.decode().unwrap();
            let at = |x: usize, y: usize| rgb[(y * 400 + x) * 3];
            (at(12, 12) > 128, at(380, 280) > 128)
        })
        .collect();
    assert_eq!(seen, [(true, false), (false, true)]);
}

/// A text that covers all its room.
fn covering() -> Drawn {
    Drawn {
        width: 20,
        height: 20,
        covered: vec![255; 400],
    }
}

/// Sends the first photo of the album of [`album_of_two`].
fn send_first(library: &Library, address: &str) -> (usize, usize) {
    send_first_with(library, &Immich::new(address, KEY))
}

fn send_first_with(library: &Library, account: &Immich) -> (usize, usize) {
    let report = publish(
        &on_drive(library, &photos(&["DSCF0001"])),
        account,
        Files::BestOnly,
        None,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert!(report.not_published.is_empty());
    (report.new, report.already)
}

#[test]
fn a_new_version_of_a_photo_goes_on_top_of_the_one_sent_before() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    let (address, server) = stand_in();
    assert_eq!(send_first(&library, &address), (1, 0));
    std::fs::create_dir(album.join("exported")).unwrap();
    std::fs::write(album.join("exported/DSCF0001.jpg"), b"edited").unwrap();
    assert_eq!(send_first(&library, &address), (1, 0));
    // Nothing changed since: nothing is sent, nothing is put together.
    assert_eq!(send_first(&library, &address), (0, 1));

    let server = server.lock().unwrap();
    assert_eq!(server.assets.len(), 2);
    assert_eq!(server.stacks, [json!(["asset-1", "asset-0"])]);
    let recorded = FolderDb::open_or_create(&album)
        .unwrap()
        .published()
        .unwrap();
    let links: Vec<&str> = recorded.iter().map(|(_, one)| one.link.as_str()).collect();
    assert_eq!(
        links,
        [
            format!("{address}/photos/asset-1"),
            format!("{address}/photos/asset-0")
        ]
    );
}

#[test]
fn a_photo_sent_to_two_servers_follows_what_each_of_them_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    let ((first, first_server), (second, second_server)) = (stand_in(), stand_in());
    send_first(&library, &first);
    send_first(&library, &second);
    let links = || -> Vec<String> {
        let folder = FolderDb::open_read_only(&album).unwrap();
        let published = folder.published().unwrap().into_iter();
        published.map(|(_, place)| place.link).collect()
    };
    let sent_twice = links();
    assert_eq!(sent_twice.len(), 2);
    assert!(sent_twice[0].starts_with(&second) && sent_twice[1].starts_with(&first));
    // The first server holds it: nothing was sent, and the latest address
    // stays that of the second.
    assert_eq!(send_first(&library, &first), (0, 1));
    assert_eq!(links(), sent_twice);
    // Neither was asked to put it over what the other holds.
    for server in [first_server, second_server] {
        assert!(server.lock().unwrap().stacks.is_empty());
    }
}

#[test]
fn a_photo_whose_version_sent_before_is_gone_is_sent_all_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let (library, album) = album_of_two(dir.path());
    let (address, server) = stand_in();
    FolderDb::open_or_create(&album)
        .unwrap()
        .set_published(
            "DSCF0001",
            &Published {
                service: "immich".to_string(),
                at: "2026-12-01T10:00:00Z".to_string(),
                link: format!("{address}/photos/removed-there"),
                code: None,
            },
        )
        .unwrap();
    assert_eq!(send_first(&library, &address), (1, 0));
    assert!(server.lock().unwrap().stacks.is_empty());
}

#[test]
fn photos_go_to_the_album_chosen_among_those_held_each_once() {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = album_of_two(dir.path());
    let (address, server) = stand_in();
    // Two albums of the same name: the one chosen is the one that counts.
    server.lock().unwrap().albums = vec![
        ("Lunch".to_string(), Vec::new()),
        ("Winter".to_string(), vec![json!("other")]),
        ("Lunch".to_string(), Vec::new()),
    ];
    let immich = Immich::new(&address, KEY);
    let album = |n: usize, name: &str, count: u64| HeldAlbum {
        id: format!("album-{n}"),
        name: name.to_string(),
        count,
    };
    assert_eq!(
        immich.albums().unwrap(),
        [
            album(2, "Lunch", 0),
            album(1, "Winter", 1),
            album(0, "Lunch", 0)
        ]
    );

    let mut twice = photos(&["DSCF0001"]);
    twice.extend(photos(&["DSCF0001"]));
    let report = publish(
        &on_drive(&library, &twice),
        &immich,
        Files::BestOnly,
        Some(&Destination::Held("album-0".to_string())),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(report.album, Some(format!("{address}/albums/album-0")));
    let server = server.lock().unwrap();
    assert_eq!(server.assets.len(), 1);
    assert_eq!(server.albums.len(), 3);
    assert_eq!(server.albums[0].1, [json!("asset-0")]);
    let (_, _, sent) = server.asked.last().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(sent).unwrap(),
        json!({ "ids": ["asset-0"] })
    );
}

#[test]
fn a_photo_of_a_locked_drive_can_be_shared_and_keeps_its_link() {
    let (address, server) = stand_in();
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = album_of_two(dir.path());
    rangee_core::lock::set(library.root(), true).unwrap();

    assert_eq!(send_first(&library, &address), (1, 0));
    // The link kept on the drive tells that it is there already.
    assert_eq!(send_first(&library, &address), (0, 1));
    assert_eq!(server.lock().unwrap().assets.len(), 1);
}
