//! Sharing albums by a link on a stand-in for an S3 storage.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use common::{card, import_card, jpeg_at, picture, raf_holding, taken_by, target};
use rangee_core::albums::Change;
use rangee_core::folder_db::FolderDb;
use rangee_core::heif::Pixels;
use rangee_core::library_db::Library;
use rangee_core::link::{
    Chosen, Map, NAME, Report, SharedAlbum, Town, With, keep_on_computer, link_now, read, share,
    still_shown, stop, towns_of, towns_on, weight,
};
use rangee_core::link_change::{Address, edit, rename, small_picture};
use rangee_core::marks::{Drawn, Marks, Placement, Text};
use rangee_core::places::PlaceName;
use rangee_core::publish::{Published, shared_together};
use rangee_core::rights::{Licence, Rights, authors_of};
use rangee_core::s3::{Access, Bucket};
use rangee_core::sync::{start_copy, sync};
use sha2::{Digest, Sha256};

const ALBUM: &str = "2026/2026-08 Shoot";
const DATE: &str = "2026:08:12 20:22:40";

struct Object {
    body: Vec<u8>,
    kind: String,
    open: bool,
}

#[derive(Default)]
struct Server {
    objects: BTreeMap<String, Object>,
    /// The keys sent, in order.
    sent: Vec<String>,
    /// Refuses what is sent once that many objects were taken.
    full_at: Option<usize>,
    /// Whether it takes objects for all to read but keeps them closed.
    closed: bool,
}

impl Server {
    fn answer(
        &mut self,
        method: &str,
        key: &str,
        query: &str,
        headers: &BTreeMap<String, String>,
        body: Vec<u8>,
    ) -> (u16, Vec<u8>) {
        let signed = headers.contains_key("authorization");
        match method {
            "GET" if !signed => match self.objects.get(key) {
                Some(object) if object.open => (200, object.body.clone()),
                _ => (403, Vec::new()),
            },
            "GET" => {
                let prefix = query.rsplit_once("prefix=").unwrap().1.replace("%2F", "/");
                let listed: String = self
                    .objects
                    .iter()
                    .filter(|(key, _)| key.starts_with(&prefix))
                    .map(|(key, object)| {
                        let size = object.body.len();
                        format!("<Contents><Key>{key}</Key><Size>{size}</Size></Contents>")
                    })
                    .collect();
                let list = format!("<ListBucketResult>{listed}</ListBucketResult>");
                (200, list.into_bytes())
            }
            "PUT" => {
                if self.full_at.is_some_and(|most| self.sent.len() >= most) {
                    let refusal = "<Error><Code>QuotaExceeded</Code></Error>";
                    return (403, refusal.as_bytes().to_vec());
                }
                if let Some(from) = headers.get("x-amz-copy-source") {
                    let from = from.strip_prefix("/shared/").unwrap();
                    let copied = &self.objects[from];
                    let object = Object {
                        body: copied.body.clone(),
                        kind: copied.kind.clone(),
                        open: headers["x-amz-acl"] == "public-read",
                    };
                    self.sent.push(key.to_string());
                    self.objects.insert(key.to_string(), object);
                    let done = b"<CopyObjectResult></CopyObjectResult>";
                    return (200, done.to_vec());
                }
                self.sent.push(key.to_string());
                let object = Object {
                    body,
                    kind: headers["content-type"].clone(),
                    open: headers["x-amz-acl"] == "public-read" && !self.closed,
                };
                self.objects.insert(key.to_string(), object);
                (200, Vec::new())
            }
            "DELETE" => {
                self.objects.remove(key);
                (204, Vec::new())
            }
            _ => panic!("{method} {key} is never asked"),
        }
    }

    /// The page of an album, and its photos in the order it shows them.
    fn page(&self, album: &SharedAlbum) -> (String, Vec<&Object>) {
        let page = &self.objects[&format!("{}/index.html", album.id)];
        assert!(page.open && page.kind.starts_with("text/html"));
        let page = String::from_utf8(page.body.clone()).unwrap();
        let photos = page
            .split("<a href=\"")
            .skip(1)
            .map(|rest| {
                let name = rest.split('"').next().unwrap();
                &self.objects[&format!("{}/{name}", album.id)]
            })
            .collect();
        (page, photos)
    }
}

/// Something that answers like an S3 storage on this computer.
fn stand_in() -> (Bucket, Arc<Mutex<Server>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let bucket = Bucket::new(&Access {
        address: format!("http://{}", listener.local_addr().unwrap()),
        bucket: "shared".to_string(),
        key_id: "the-id".to_string(),
        secret: "the-secret".to_string(),
    });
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
            let length = headers.get("content-length");
            let mut body = vec![0; length.map_or(0, |length| length.parse().unwrap())];
            reader.read_exact(&mut body).unwrap();
            let (path, query) = address.split_once('?').unwrap_or((address, ""));
            let key = path.strip_prefix("/shared/").unwrap();
            let mut server = shared.lock().unwrap();
            let (status, answer) = server.answer(method, key, query, &headers, body);
            let mut stream = reader.into_inner();
            let length = answer.len();
            write!(
                stream,
                "HTTP/1.1 {status} Said\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            stream.write_all(&answer).unwrap();
        }
    });
    (bucket, server)
}

/// A drive with an album of three photos, the first one captioned.
fn library(dir: &Path) -> Library {
    let photos = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", picture(900, 600, [200, 30, 30], 1)),
            ("DSCF0002.JPG", picture(900, 600, [30, 200, 30], 1)),
            ("DSCF0003.JPG", picture(900, 600, [30, 30, 200], 1)),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    let caption = Change {
        caption: Some("Ada <b>& Bo</b>".to_string()),
        ..Change::default()
    };
    library
        .annotate(
            &target(2026, 8, "Shoot"),
            &["DSCF0001".to_string()],
            &caption,
        )
        .unwrap();
    library
}

fn chosen(numbers: &[u32]) -> Vec<Chosen> {
    numbers
        .iter()
        .map(|number| Chosen {
            folder: ALBUM.to_string(),
            stem: format!("DSCF{number:04}"),
        })
        .collect()
}

fn send(root: &Path, bucket: &Bucket, album: &SharedAlbum, numbers: &[u32]) -> Report {
    let never = AtomicBool::new(false);
    share(
        root,
        bucket,
        album,
        &chosen(numbers),
        With::default(),
        &never,
        &mut |_| {},
    )
    .unwrap()
}

fn an_album(bucket: &Bucket) -> SharedAlbum {
    SharedAlbum {
        whole: Some("Shoot".to_string()),
        marks: "bottom-right name".to_string(),
        largest: Some(800),
        download: true,
        dates: false,
        places: false,
        ..SharedAlbum::new(bucket, "Summer & \"sun\"").unwrap()
    }
}

#[test]
fn an_album_is_a_page_anyone_opens_with_photos_that_say_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (bucket, server) = stand_in();
    let album = SharedAlbum {
        rights: Some(Rights {
            author: "Amélie".to_string(),
            licence: Licence::Reserved,
        }),
        ..an_album(&bucket)
    };

    let report = send(library.root(), &bucket, &album, &[2, 1]);

    assert_eq!((report.sent, report.kept, report.stopped), (2, 0, false));
    assert!(report.left_out.is_empty());
    assert_eq!(ureq::get(&album.link).call().unwrap().status(), 200);
    let server = server.lock().unwrap();
    assert!(server.sent.last().unwrap().ends_with("/index.html"));
    assert!(server.objects.values().all(|object| object.open));
    let (page, photos) = server.page(&album);
    assert!(page.contains("<title>Summer &amp; &quot;sun&quot;</title>"));
    assert!(page.contains("<figcaption><p>Ada &lt;b&gt;&amp; Bo&lt;/b&gt;</p></figcaption>"));
    assert!(page.contains("© Amélie"));
    assert!(page.contains("noindex"));
    // The one script and the one style are those the page lets in.
    for (opening, closing) in [("<style>", "</style>"), ("<script>", "</script>")] {
        let held = page.split_once(opening).unwrap().1;
        let held = held.split_once(closing).unwrap().0;
        let sum = BASE64.encode(Sha256::digest(held));
        assert!(page.contains(&format!("'sha256-{sum}'")));
    }
    // Nothing on the page tells what the drive calls the photos.
    assert!(!page.contains("DSCF") && !page.contains("2026"));
    let colours: Vec<Vec<u8>> = photos
        .iter()
        .map(|photo| {
            assert_eq!(photo.kind, "image/jpeg");
            let mut decoder = jpeg_decoder::Decoder::new(photo.body.as_slice());
            let pixels = decoder.decode().unwrap();
            let info = decoder.info().unwrap();
            assert_eq!((info.width, info.height), (800, 533));
            pixels[..3].to_vec()
        })
        .collect();
    assert!(colours[0][1] > 150 && colours[1][0] > 150);

    let known = read(library.root()).unwrap();
    assert_eq!(known.len(), 1);
    assert_eq!(
        known[0],
        SharedAlbum {
            photos: 2,
            complete: true,
            changed: known[0].changed.clone(),
            on_page: known[0].on_page.clone(),
            ..album.clone()
        }
    );
    let folder = FolderDb::open_read_only(&library.root().join(ALBUM)).unwrap();
    let kept: Vec<(String, String, String)> = folder
        .published()
        .unwrap()
        .into_iter()
        .map(|(stem, one)| (stem, one.service, one.link))
        .collect();
    let link = |stem: &str| (stem.to_string(), NAME.to_string(), album.link.clone());
    assert_eq!(kept, [link("DSCF0001"), link("DSCF0002")]);
}

#[test]
fn the_page_says_when_and_where_photos_were_taken_only_if_asked() {
    let dir = tempfile::tempdir().unwrap();
    let mut photo = picture(900, 600, [90, 90, 90], 1);
    let said = jpeg_at(DATE, 48.85, 2.35, b"");
    let length = usize::from(u16::from_be_bytes([said[4], said[5]])) + 2;
    photo.splice(2..2, said[2..2 + length].iter().copied());
    let photos = card(&dir.path().join("card"), &[("DSCF0001.JPG", photo)]);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    let titled = Change {
        title: Some("<Paris>".to_string()),
        ..Change::default()
    };
    let photo = ["DSCF0001".to_string()];
    library
        .annotate(&target(2026, 8, "Shoot"), &photo, &titled)
        .unwrap();
    let (bucket, server) = stand_in();
    let album = SharedAlbum::new(&bucket, "Shoot").unwrap();
    let page_of = |album: &SharedAlbum| {
        send(library.root(), &bucket, album, &[1]);
        server.lock().unwrap().page(album).0
    };

    let page = page_of(&album);
    assert!(page.contains("<strong>&lt;Paris&gt;</strong>"));
    assert!(page.contains("<time datetime=\"2026-08-12T20:22:40\">"));
    // No name is kept for the place yet: that of the town, never where the
    // photo was taken.
    assert!(page.contains("<span>Paris</span>") && !page.contains("48.85"));

    let place = library.places_to_name("en").unwrap()[0];
    let name = PlaceName {
        country: "France".to_string(),
        city: "Lutetia".to_string(),
        district: String::new(),
    };
    library.remember_place(place, "en", &name).unwrap();
    assert!(page_of(&album).contains("<span>Lutetia</span>"));

    let silent = SharedAlbum {
        dates: false,
        texts: false,
        places: false,
        ..album
    };
    let page = page_of(&silent);
    assert!(!page.contains("2026") && !page.contains("48.85") && !page.contains("Paris"));
    assert!(!page.contains("<figcaption>"));
}

#[test]
fn each_photo_is_signed_with_the_name_it_holds_and_the_page_names_all_authors() {
    let dir = tempfile::tempdir().unwrap();
    let plain = |colour| picture(900, 600, colour, 1);
    let photos = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", taken_by(&plain([20, 20, 20]), " Grace ")),
            // Only its raw file kept the name.
            ("DSCF0002.JPG", plain([20, 20, 20])),
            (
                "DSCF0002.RAF",
                raf_holding(&taken_by(&plain([20, 20, 20]), "Grace"), b""),
            ),
            ("DSCF0003.JPG", taken_by(&plain([20, 20, 20]), " ")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    let root = library.root();
    let asked = [3, 1, 2].map(|at| (root.join(ALBUM), format!("DSCF{at:04}")));
    let grace = Some("Grace".to_string());
    assert_eq!(
        authors_of(&asked).unwrap(),
        [None, grace.clone(), grace.clone()]
    );

    let (bucket, server) = stand_in();
    let album = SharedAlbum {
        rights: Some(Rights {
            author: "Ada".to_string(),
            licence: Licence::By,
        }),
        ..an_album(&bucket)
    };
    let marks = Marks {
        text: Some(Text {
            drawn: Drawn {
                width: 400,
                height: 40,
                covered: vec![255; 16_000],
            },
            placement: Placement::TopLeft,
            size: 38,
            colour: None,
            opacity: 85,
        }),
        hidden: false,
    };
    let never = AtomicBool::new(false);
    let photos = chosen(&[1, 2, 3]);
    let with = With {
        marks: Some(&marks),
        map: None,
    };
    share(root, &bucket, &album, &photos, with, &never, &mut |_| {}).unwrap();

    {
        let server = server.lock().unwrap();
        let (page, copies) = server.page(&album);
        assert!(page.contains("© Grace, Ada, CC BY 4.0"));
        for (copy, (own, other)) in copies.into_iter().zip([
            ("© Grace, CC BY 4.0", "Ada"),
            ("© Grace, CC BY 4.0", "Ada"),
            ("© Ada, CC BY 4.0", "Grace"),
        ]) {
            let holds = |text: &str| {
                copy.body
                    .windows(text.len())
                    .any(|at| at == text.as_bytes())
            };
            assert!(holds(own) && !holds(other));
            // The same text is written on all the photos.
            let rgb = jpeg_decoder::Decoder::new(&copy.body[..]).decode().unwrap();
            assert!(rgb[(30 * 800 + 200) * 3] > 128);
            assert!(rgb[(30 * 800 + 30) * 3] > 128);
        }
    }
    // The page forgets who took the photos that left it.
    let known = read(root).unwrap().remove(0);
    let last = known.on_page[2].name.clone();
    edit(root, &bucket, &known, &[last], None).unwrap();
    let server = server.lock().unwrap();
    assert!(server.page(&album).0.contains("© Grace, CC BY 4.0"));
}

#[test]
fn the_copies_say_neither_where_nor_when_nor_with_what() {
    let dir = tempfile::tempdir().unwrap();
    let mut photo = picture(900, 600, [90, 90, 90], 1);
    let said = jpeg_at(DATE, 48.85, 2.35, b"");
    // The part of the file that says it, put in a picture.
    let length = usize::from(u16::from_be_bytes([said[4], said[5]])) + 2;
    assert_eq!(said[2..4], [0xFF, 0xE1]);
    photo.splice(2..2, said[2..2 + length].iter().copied());
    let photos = card(&dir.path().join("card"), &[("DSCF0001.JPG", photo)]);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    let (bucket, server) = stand_in();
    let album = an_album(&bucket);

    send(library.root(), &bucket, &album, &[1]);

    let server = server.lock().unwrap();
    let copies: Vec<&Object> = server
        .objects
        .values()
        .filter(|object| object.kind == "image/jpeg")
        .collect();
    assert_eq!(copies.len(), 2);
    for copy in copies {
        let holds = |text: &[u8]| copy.body.windows(text.len()).any(|part| part == text);
        assert!(!holds(b"Exif") && !holds(b"2026"));
    }
}

#[test]
fn an_album_shared_again_sends_what_changed_and_takes_away_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let root = library.root().to_path_buf();
    let (bucket, server) = stand_in();
    let album = an_album(&bucket);
    send(&root, &bucket, &album, &[1, 2]);
    let before = server.lock().unwrap().objects.len();
    server.lock().unwrap().sent.clear();
    library
        .mark_photos(&target(2026, 8, "Shoot"), &["DSCF0001".to_string()], true)
        .unwrap();

    let album = SharedAlbum {
        title: "Autumn".to_string(),
        ..read(&root).unwrap().remove(0)
    };
    let report = send(&root, &bucket, &album, &[1, 2, 3]);

    assert_eq!((report.sent, report.kept), (1, 1));
    assert_eq!(report.left_out.len(), 1);
    assert_eq!(report.left_out[0].name, "DSCF0001");
    let server = server.lock().unwrap();
    // The new photo in two sizes, and the page.
    assert_eq!(server.sent.len(), 3);
    assert_eq!(server.objects.len(), before);
    let (page, photos) = server.page(&album);
    assert!(page.contains("<h1>Autumn</h1>"));
    assert_eq!(photos.len(), 2);
    let known = read(&root).unwrap();
    assert_eq!((known.len(), known[0].photos), (1, 2));
    assert_eq!(known[0].link, album.link);
}

#[test]
fn an_album_taken_away_leaves_nothing_but_what_the_photos_remember() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let (bucket, server) = stand_in();
    let (gone, stays) = (an_album(&bucket), an_album(&bucket));
    send(root, &bucket, &gone, &[1, 2]);
    send(root, &bucket, &stays, &[1]);

    stop(root, &bucket, &gone).unwrap();

    let objects = &server.lock().unwrap().objects;
    assert_eq!(objects.len(), 3);
    assert!(objects.keys().all(|key| key.starts_with(&stays.id)));
    let stopped = |id: &str| {
        let known = read(root).unwrap();
        known.iter().find(|album| album.id == id).unwrap().stopped
    };
    assert!(stopped(&gone.id) && !stopped(&stays.id));
    let shown = |album: &SharedAlbum, service: &str| {
        let place = Published {
            service: service.to_string(),
            at: album.made.clone(),
            link: album.link.clone(),
            code: None,
        };
        still_shown(&place, &read(root).unwrap())
    };
    assert!(shown(&stays, "link") && !shown(&gone, "link"));
    assert!(shown(&gone, "immich"));
    let folder = FolderDb::open_read_only(&root.join(ALBUM)).unwrap();
    assert_eq!(folder.published().unwrap().len(), 3);
}

#[test]
fn an_album_taken_away_is_not_shared_again_nor_from_another_container() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let ((bucket, server), (other, other_server)) = (stand_in(), stand_in());
    let album = an_album(&bucket);
    send(root, &bucket, &album, &[1]);
    let never = AtomicBool::new(false);
    let again = |bucket: &Bucket, album: &SharedAlbum| {
        share(
            root,
            bucket,
            album,
            &chosen(&[2]),
            With::default(),
            &never,
            &mut |_| {},
        )
    };

    assert!(again(&other, &album).is_err());
    assert!(stop(root, &other, &album).is_err());
    // A name that is not one rangée drew could stand for anything there.
    let everything = SharedAlbum {
        id: String::new(),
        link: bucket.address_of("/index.html"),
        ..album.clone()
    };
    assert!(stop(root, &bucket, &everything).is_err());
    assert!(other_server.lock().unwrap().objects.is_empty());
    assert_eq!(server.lock().unwrap().objects.len(), 3);

    stop(root, &bucket, &album).unwrap();
    assert!(again(&bucket, &album).is_err());
    assert!(server.lock().unwrap().objects.is_empty());
}

#[test]
fn an_album_stopped_on_the_way_leaves_nothing_or_what_was_there() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let (bucket, server) = stand_in();
    let album = an_album(&bucket);
    let sent_until = |album: &SharedAlbum, numbers: &[u32], last: usize| {
        let cancel = AtomicBool::new(false);
        let mut on_photo = |count| cancel.store(count == last, Ordering::Relaxed);
        share(
            root,
            &bucket,
            album,
            &chosen(numbers),
            With::default(),
            &cancel,
            &mut on_photo,
        )
        .unwrap()
    };

    assert!(sent_until(&album, &[1, 2], 1).stopped);
    assert!(server.lock().unwrap().objects.is_empty());
    assert!(read(root).unwrap()[0].stopped);
    let folder = FolderDb::open_read_only(&root.join(ALBUM)).unwrap();
    assert!(folder.published().unwrap().is_empty());

    let album = an_album(&bucket);
    send(root, &bucket, &album, &[1]);
    assert!(sent_until(&album, &[2, 3], 1).stopped);
    let server = server.lock().unwrap();
    assert_eq!(server.objects.len(), 3);
    assert_eq!(server.page(&album).1.len(), 1);
}

#[test]
fn an_album_the_line_cut_is_remembered_and_goes_on_with_the_same_codes() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let (bucket, server) = stand_in();
    let album = an_album(&bucket);
    let marks = Marks {
        text: None,
        hidden: true,
    };
    let never = AtomicBool::new(false);
    let attempt = || {
        share(
            root,
            &bucket,
            &album,
            &chosen(&[1, 2]),
            With {
                marks: Some(&marks),
                map: None,
            },
            &never,
            &mut |_| {},
        )
    };
    // The first photo in both sizes, and half of the second.
    server.lock().unwrap().full_at = Some(3);

    assert!(attempt().is_err());
    let known = read(root).unwrap();
    assert!(!known[0].complete && !known[0].stopped);

    server.lock().unwrap().full_at = None;
    let report = attempt().unwrap();
    assert_eq!((report.sent, report.kept), (1, 1));
    assert!(read(root).unwrap()[0].complete);
    // Two photos in two sizes and the page: nothing is left of the first try.
    assert_eq!(server.lock().unwrap().objects.len(), 5);
    let mut library = Library::open_or_create(root).unwrap();
    library.sync().unwrap();
    let folder = FolderDb::open_read_only(&root.join(ALBUM)).unwrap();
    let known = library.published().unwrap();
    let recorded = folder.published().unwrap();
    assert_eq!(known.len(), recorded.len());
    for ((_, known_stem, known), (stem, one)) in known.iter().zip(&recorded) {
        assert_eq!((known_stem, known), (stem, one));
        assert!(one.code.is_some());
        assert_eq!(one.link, album.link);
    }
}

#[test]
fn a_storage_that_keeps_the_album_closed_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (bucket, server) = stand_in();
    server.lock().unwrap().closed = true;
    let album = an_album(&bucket);
    let never = AtomicBool::new(false);

    let outcome = share(
        library.root(),
        &bucket,
        &album,
        &chosen(&[1]),
        With::default(),
        &never,
        &mut |_| {},
    );

    assert!(outcome.unwrap_err().to_string().contains("open it"));
    assert!(!read(library.root()).unwrap()[0].complete);
}

#[test]
fn a_photo_that_cannot_be_read_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let photos = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", common::jpeg(DATE, b"no picture")),
            ("DSCF0002.JPG", picture(900, 600, [30, 200, 30], 1)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    let (bucket, _server) = stand_in();

    let report = send(library.root(), &bucket, &an_album(&bucket), &[1, 2]);

    assert_eq!((report.sent, report.left_out.len()), (1, 1));
}

#[test]
fn a_copy_of_the_drive_knows_the_same_albums() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let (here, there) = (library.root().to_path_buf(), dir.path().join("copy"));
    let (bucket, _server) = stand_in();
    let album = an_album(&bucket);
    send(&here, &bucket, &album, &[1]);
    let never = AtomicBool::new(false);
    std::fs::create_dir(&there).unwrap();
    start_copy(&here, &there).unwrap();
    let together = || sync(&here, &there, "2026-12-29T10:00:00Z", &never, &mut |_| {}).unwrap();

    together();
    assert_eq!(read(&there).unwrap(), read(&here).unwrap());

    // Taken away from the copy: the first drive must not offer it any more.
    stop(&there, &bucket, &read(&there).unwrap()[0]).unwrap();
    together();
    assert!(read(&here).unwrap()[0].stopped);
}

#[test]
fn what_the_copies_weigh_is_told_from_a_few_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    let root = library.root();
    let photos = chosen(&[1, 2, 3]);
    let all = weight(root, &photos, None, 88).unwrap();
    assert!(all > 0);
    assert!(weight(root, &photos[..1], None, 88).unwrap() < all);
    assert_eq!(weight(root, &[], None, 88).unwrap(), 0);
    assert!(weight(root, &photos, None, 20).unwrap() < all);
}

#[test]
fn an_album_renamed_since_is_still_the_one_that_is_shared() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library(dir.path());
    let root = library.root().to_path_buf();
    let (bucket, _server) = stand_in();
    let chosen_alone = SharedAlbum {
        whole: None,
        ..an_album(&bucket)
    };
    let album = an_album(&bucket);
    send(&root, &bucket, &album, &[1]);
    send(&root, &bucket, &chosen_alone, &[2]);

    library.rename_album("Shoot", "Portraits").unwrap();

    let whole = |id: &str| {
        let known = read(&root).unwrap();
        let album = known.into_iter().find(|album| album.id == id);
        album.unwrap().whole
    };
    assert_eq!(whole(&album.id).as_deref(), Some("Portraits"));
    assert_eq!(whole(&chosen_alone.id), None);
}

/// Two photos shared, and what the computer remembers of it without the
/// drive.
fn shared_and_away(dir: &Path, bucket: &Bucket) -> (Library, PathBuf, SharedAlbum) {
    let library = library(dir);
    let album = an_album(bucket);
    send(library.root(), bucket, &album, &[1, 2]);
    let kept = keep_on_computer(library.root(), &dir.join("shares")).unwrap();
    let album = read(&kept).unwrap().remove(0);
    assert_eq!(album, read(library.root()).unwrap()[0]);
    (library, kept, album)
}

fn to(words: &str, letters: bool, leads: bool) -> Address {
    Address {
        words: words.to_string(),
        letters,
        leads,
    }
}

fn keys(server: &Arc<Mutex<Server>>) -> Vec<String> {
    server.lock().unwrap().objects.keys().cloned().collect()
}

#[test]
fn a_page_is_changed_without_the_drive_and_a_photo_taken_out_stays_out() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let (library, kept, album) = shared_and_away(dir.path(), &bucket);
    let wanted = SharedAlbum {
        title: "Autumn".to_string(),
        text: "By the lake".to_string(),
        texts: false,
        ..album.clone()
    };

    let changed = edit(
        &kept,
        &bucket,
        &wanted,
        &[album.on_page[0].name.clone()],
        None,
    )
    .unwrap();

    assert_eq!((changed.photos, changed.taken_out.len()), (1, 1));
    {
        let server = server.lock().unwrap();
        // The page, and the one photo left in two sizes.
        assert_eq!(server.objects.len(), 3);
        let (page, photos) = server.page(&album);
        assert!(page.contains("<h1>Autumn</h1>") && page.contains("By the lake"));
        assert!(!page.contains("Ada"));
        assert_eq!(photos.len(), 1);
    }
    // What the page left out is still known: it can be told again.
    let told = SharedAlbum {
        texts: true,
        ..changed.clone()
    };
    edit(&kept, &bucket, &told, &[], None).unwrap();
    let last = [changed.on_page[0].name.clone()];
    assert!(edit(&kept, &bucket, &told, &last, None).is_err());

    // The drive comes back, and learns of it: its photo is not sent again.
    keep_on_computer(library.root(), &dir.path().join("shares")).unwrap();
    let known = read(library.root()).unwrap().remove(0);
    assert_eq!(known.title, "Autumn");
    let report = send(library.root(), &bucket, &known, &[1, 2]);
    assert_eq!((report.sent, report.kept, report.left_out.len()), (0, 1, 1));
    assert_eq!(server.lock().unwrap().page(&known).1.len(), 1);
}

#[test]
fn an_album_takes_another_address_and_the_old_one_shows_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let (library, kept, album) = shared_and_away(dir.path(), &bucket);

    let (moved, left) = rename(&kept, &bucket, &album, &to("Été 2026 !", false, false)).unwrap();

    left.unwrap();
    assert_eq!(moved.id, "ete-2026");
    assert_eq!((moved.words(), moved.letters), ("ete-2026", false));
    assert!(to("ÉTÉ 2026", false, false).is_of(&moved));
    assert_eq!(keys(&server).len(), 5);
    assert!(keys(&server).iter().all(|key| key.starts_with("ete-2026/")));
    assert_eq!(server.lock().unwrap().page(&moved).1.len(), 2);
    assert_eq!(ureq::get(&moved.link).call().unwrap().status(), 200);
    assert!(ureq::get(&album.link).call().is_err());
    // The photos keep the first link, which tells the one of now.
    keep_on_computer(library.root(), &dir.path().join("shares")).unwrap();
    let known = read(library.root()).unwrap();
    let folder = FolderDb::open_read_only(&library.root().join(ALBUM)).unwrap();
    let place = folder.published().unwrap().remove(0).1;
    assert_eq!(place.link, album.link);
    assert!(still_shown(&place, &known));
    assert_eq!(link_now(&place, &known), moved.link);

    // Shared again from the drive, it stays where it is.
    let report = send(library.root(), &bucket, &known[0], &[1, 2]);
    assert_eq!((report.sent, report.kept), (0, 2));
    assert_eq!(keys(&server).len(), 5);
    // As it was known before, it would be sent to the address it left.
    let never = AtomicBool::new(false);
    let old = share(
        library.root(),
        &bucket,
        &album,
        &chosen(&[1]),
        With::default(),
        &never,
        &mut |_| {},
    );
    assert!(old.is_err());
}

#[test]
fn old_addresses_lead_to_the_album_only_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let (_library, kept, first) = shared_and_away(dir.path(), &bucket);
    let at = |link: &str| {
        let mut answer = ureq::get(link).call().ok()?;
        answer.body_mut().read_to_string().ok()
    };

    let (second, _) = rename(&kept, &bucket, &first, &to("second", true, true)).unwrap();
    assert!(second.id.starts_with("second-") && second.id.len() == "second-".len() + 10);
    assert!(at(&first.link).unwrap().contains(&second.link));

    // Both lead straight to the third.
    let (third, _) = rename(&kept, &bucket, &second, &to("third", false, true)).unwrap();
    for old in [&first, &second] {
        assert!(at(&old.link).unwrap().contains(&third.link));
    }
    assert_eq!(keys(&server).len(), 5 + 2);

    // Back to the second, which led there.
    let again = to(&second.id, false, true);
    let (back, _) = rename(&kept, &bucket, &third, &again).unwrap();
    assert_eq!(back.link, second.link);
    assert!(at(&third.link).unwrap().contains(&back.link));

    // An address meant to be left leaves nothing that leads to the new one.
    let (last, _) = rename(&kept, &bucket, &back, &to("last", true, false)).unwrap();
    assert_eq!(keys(&server).len(), 5);
    for old in [&first, &second, &third] {
        assert!(at(&old.link).is_none());
    }

    let (led, _) = rename(&kept, &bucket, &last, &to("led", true, true)).unwrap();
    stop(&kept, &bucket, &led).unwrap();
    assert!(keys(&server).is_empty());
}

#[test]
fn an_address_in_use_is_refused_and_one_left_can_be_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let (library, kept, album) = shared_and_away(dir.path(), &bucket);
    let plain = |words: &str| {
        let album = SharedAlbum::at(&bucket, "Shoot", words, false).unwrap();
        send(library.root(), &bucket, &album, &[3]);
        keep_on_computer(library.root(), &dir.path().join("shares")).unwrap();
        album
    };
    let other = plain("lake");

    assert!(rename(&kept, &bucket, &album, &to("Lake", false, false)).is_err());
    assert!(rename(&kept, &bucket, &album, &to("!?", false, false)).is_err());
    // The backup has these folders in a container that serves both.
    for taken in ["Files", "lists"] {
        assert!(rename(&kept, &bucket, &album, &to(taken, false, false)).is_err());
        assert!(SharedAlbum::at(&bucket, taken, taken, false).is_err());
        assert_eq!(to(taken, false, false).shown(&bucket), None);
        SharedAlbum::at(&bucket, taken, taken, true).unwrap();
    }
    assert_eq!(read(&kept).unwrap().len(), 2);
    assert_eq!(server.lock().unwrap().page(&album).1.len(), 2);

    stop(&kept, &bucket, &other).unwrap();
    let (at_lake, _) = rename(&kept, &bucket, &album, &to("lake", false, false)).unwrap();
    let (left, _) = rename(&kept, &bucket, &at_lake, &to("hill", false, false)).unwrap();
    keep_on_computer(library.root(), &dir.path().join("shares")).unwrap();
    let newcomer = plain("lake");
    // Taking the first one away leaves the one that has its old address.
    stop(&kept, &bucket, &left).unwrap();
    assert_eq!(server.lock().unwrap().page(&newcomer).1.len(), 1);
    assert_eq!(keys(&server).len(), 3);
}

#[test]
fn an_address_that_cannot_be_given_leaves_the_album_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let (_library, kept, album) = shared_and_away(dir.path(), &bucket);
    let before = keys(&server);
    let sent = server.lock().unwrap().sent.len();
    server.lock().unwrap().full_at = Some(sent + 2);

    assert!(rename(&kept, &bucket, &album, &to("lake", false, true)).is_err());

    assert_eq!(keys(&server), before);
    let known = read(&kept).unwrap().remove(0);
    assert_eq!((&known.link, known.stopped), (&album.link, false));
    server.lock().unwrap().full_at = None;
    let (moved, left) = rename(&kept, &bucket, &known, &to("lake", false, false)).unwrap();
    left.unwrap();
    assert_eq!(moved.id, "lake");
}

#[test]
fn an_album_shared_before_addresses_could_change_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".rangee")).unwrap();
    let line = r#"{"id":"summer-abcdefghjk","link":"https://a.example/summer-abcdefghjk/","title":"Summer","text":"","whole":null,"licence":null,"author":null,"marks":"","largest":null,"download":false,"dates":true,"texts":true,"places":true,"language":"en","made":"2026-12-29T10:00:00Z","changed":"2026-12-29T10:00:00Z","photos":3,"complete":true,"stopped":false}"#;
    std::fs::write(dir.path().join(".rangee/LINKS"), line).unwrap();

    let known = read(dir.path()).unwrap().remove(0);

    assert_eq!(known.uid, known.id);
    assert_eq!((known.words(), known.letters), ("summer", true));
    assert!(known.on_page.is_empty() && known.former.is_empty());
}

#[test]
fn an_address_is_shown_before_it_is_given() {
    let (bucket, _server) = stand_in();
    let shown = |words: &str, letters| to(words, letters, false).shown(&bucket);
    let of = |id: &str| bucket.address_of("ID/index.html").replace("ID", id);
    assert_eq!(shown("Été !", false), Some(of("ete")));
    assert_eq!(shown("Été !", true), Some(of("ete-…")));
    assert_eq!(shown("", true), Some(of("…")));
    assert_eq!(shown("!", false), None);
}

#[test]
fn the_pictures_of_a_page_are_seen_without_the_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, _server) = stand_in();
    let (_library, _kept, album) = shared_and_away(dir.path(), &bucket);
    let picture = small_picture(&album, &album.on_page[0]).unwrap();
    let mut decoder = jpeg_decoder::Decoder::new(picture.as_slice());
    decoder.decode().unwrap();
    assert_eq!(decoder.info().unwrap().width, 640);
}

#[test]
fn what_was_shared_of_an_album_is_told_by_place() {
    let place = |service: &str, link: &str, at: &str| Published {
        service: service.to_string(),
        at: at.to_string(),
        link: link.to_string(),
        code: None,
    };
    let places = [
        place("immich", "https://i.example/1", "2026-12-01T10:00:00Z"),
        place("immich", "https://i.example/2", "2026-12-01T10:00:05Z"),
        place("immich", "https://i.example/3", "2026-12-02T10:00:00Z"),
        place("pixelfed", "https://p.example/a", "2026-12-03T10:00:00Z"),
        place("pixelfed", "https://p.example/b", "2026-12-03T11:00:00Z"),
        place("pixelfed", "https://p.example/a", "2026-12-03T10:00:00Z"),
    ];
    let told: Vec<(String, usize)> = shared_together(&places)
        .into_iter()
        .map(|share| (share.link, share.photos))
        .collect();
    let link = |link: &str, photos| (format!("https://{link}"), photos);
    assert_eq!(
        told,
        [
            link("p.example/b", 1),
            link("p.example/a", 2),
            link("i.example/3", 1),
            link("i.example/1", 2),
        ]
    );
}

/// A library whose photos were taken there, and its album shared already.
fn taken_at(dir: &Path, bucket: &Bucket, at: &[(f64, f64)]) -> (Library, SharedAlbum) {
    let photos: Vec<(String, Vec<u8>)> = (at.iter().enumerate())
        .map(|(number, (latitude, longitude))| {
            let mut photo = picture(900, 600, [90, 90, number as u8 * 50], 1);
            let said = jpeg_at(DATE, *latitude, *longitude, b"");
            let length = usize::from(u16::from_be_bytes([said[4], said[5]])) + 2;
            photo.splice(2..2, said[2..2 + length].iter().copied());
            (format!("DSCF{:04}.JPG", number + 1), photo)
        })
        .collect();
    let photos: Vec<(&str, Vec<u8>)> = (photos.iter())
        .map(|(name, photo)| (name.as_str(), photo.clone()))
        .collect();
    let photos = card(&dir.join("card"), &photos);
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    import_card(&mut library, &photos, &target(2026, 8, "Shoot"));
    (library, SharedAlbum::new(bucket, "Shoot").unwrap())
}

fn drawn(towns: Vec<Town>) -> Map {
    let picture = Pixels {
        width: 30,
        height: 20,
        rgb: vec![200; 30 * 20 * 3],
    };
    Map::of(&picture, towns, (47.123_456, 3.5), 6).unwrap()
}

fn send_with(library: &Library, bucket: &Bucket, album: &SharedAlbum, map: Option<&Map>) -> Report {
    let never = AtomicBool::new(false);
    let count = (library.root().join(ALBUM).read_dir().unwrap())
        .filter(|file| file.as_ref().unwrap().path().extension().is_some())
        .count() as u32;
    let with = With { marks: None, map };
    let photos = chosen(&(1..=count).collect::<Vec<_>>());
    share(
        library.root(),
        bucket,
        album,
        &photos,
        with,
        &never,
        &mut |_| {},
    )
    .unwrap()
}

#[test]
fn a_map_shows_the_towns_and_never_where_a_photo_was_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    // Two in Paris, one in Lyon, one on the high seas.
    let at = [
        (48.8712, 2.3391),
        (48.8423, 2.3217),
        (45.7712, 4.8531),
        (30.0, -40.0),
    ];
    let (library, album) = taken_at(dir.path(), &bucket, &at);
    let towns = towns_of(library.root(), &chosen(&[1, 2, 3, 4]), &[], "fr").unwrap();
    let names: Vec<&str> = towns.iter().map(|town| town.name.as_str()).collect();
    assert_eq!(names, ["Paris", "Lyon"]);

    let map = drawn(towns.clone());
    let report = send_with(&library, &bucket, &album, Some(&map));
    assert!(report.left_out.is_empty());

    let known = read(library.root()).unwrap().remove(0);
    let on_page = known.map.clone().unwrap();
    assert_eq!(on_page.towns, towns);
    assert_eq!(towns_on(&known.on_page, "fr"), towns);
    {
        let server = server.lock().unwrap();
        let (page, _) = server.page(&album);
        let picture = &server.objects[&format!("{}/{}", album.id, on_page.name)];
        assert!(picture.open && picture.kind == "image/jpeg");
        assert!(page.contains(&format!(
            "<img src=\"{}\" width=\"30\" height=\"20\"",
            on_page.name
        )));
        assert!(page.contains("https://www.openstreetmap.org/#map=6/47.1235/3.5000"));
        assert!(page.contains("© OpenStreetMap contributors"));
        for town in &towns {
            let (latitude, longitude) = town.at;
            let link = format!("?mlat={latitude:.4}&amp;mlon={longitude:.4}#map=");
            assert!(page.contains(&link) && page.contains(&format!(">{}</a>", town.name)));
        }
        for exact in ["48.87", "2.33", "48.842", "2.32", "45.77", "4.853", "-40"] {
            assert!(!page.contains(exact), "{exact}");
        }
    }

    // Shared again without it, the map goes.
    send_with(&library, &bucket, &known, None);
    assert!(read(library.root()).unwrap()[0].map.is_none());
    let server = server.lock().unwrap();
    assert!(
        !server
            .objects
            .contains_key(&format!("{}/{}", album.id, on_page.name))
    );
    assert!(!server.page(&album).0.contains("openstreetmap"));
}

#[test]
fn a_map_is_added_to_a_page_and_follows_the_photos_taken_out() {
    let dir = tempfile::tempdir().unwrap();
    let (bucket, server) = stand_in();
    let at = [(48.8712, 2.3391), (45.7712, 4.8531)];
    let (library, album) = taken_at(dir.path(), &bucket, &at);
    send_with(&library, &bucket, &album, None);
    let root = library.root();
    let known = read(root).unwrap().remove(0);
    assert!(known.map.is_none());

    let both = drawn(towns_on(&known.on_page, "en"));
    let known = edit(root, &bucket, &known, &[], Some(&both)).unwrap();
    let first = known.map.clone().unwrap();
    assert!(server.lock().unwrap().page(&album).0.contains(&first.name));

    // A map that still shows the town of a photo taken out is refused.
    let out = [known.on_page[1].name.clone()];
    assert!(edit(root, &bucket, &known, &out, Some(&both)).is_err());
    let left = towns_on(&known.on_page[..1], "en");
    let smaller = Pixels {
        width: 20,
        height: 20,
        rgb: vec![100; 20 * 20 * 3],
    };
    let one = Map::of(&smaller, left, (48.8, 2.3), 8).unwrap();
    let known = edit(root, &bucket, &known, &out, Some(&one)).unwrap();

    let second = known.map.clone().unwrap();
    assert_eq!(second.towns.len(), 1);
    // The page, one photo in two sizes, and the map.
    assert_eq!(keys(&server).len(), 4);
    edit(root, &bucket, &known, &[], None).unwrap();
    assert_eq!(keys(&server).len(), 3);
}
