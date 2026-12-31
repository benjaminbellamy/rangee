//! Sharing on a stand-in for Pixelfed.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{card, import_card, jpeg_at, jpeg_taken_with, picture, target};
use rangee_core::drives::Folder;
use rangee_core::folder_db::FolderDb;
use rangee_core::library_db::Library;
use rangee_core::marks::{CODE_LETTERS, Corner, Drawn, Marks, Names};
use rangee_core::pixelfed::{
    Camera, CameraField, Comments, Connecting, Pixelfed, Post, QuotedBy, Says, SeenBy, Shown,
    TooMuch, share, too_much,
};
use rangee_core::rights::{Licence, Rights};
use rangee_core::sign_in::Said;
use rangee_core::traced::{by_code, by_picture};
use serde_json::{Value, json};

const ALBUM: &str = "2026/2026-08 Shoot";
const DATE: &str = "2026:08:12 20:22:40";

/// A question: the method and the address, its mark, and what was sent.
struct Asked {
    request: String,
    mark: Option<String>,
    body: Vec<u8>,
}

#[derive(Default)]
struct Server {
    asked: Vec<Asked>,
    /// The mark of each post made.
    posts: Vec<String>,
    /// How many answers to a post are lost on the way.
    lose: usize,
    bytes: u64,
    /// What it answers about cameras; nothing on an older server.
    cameras: Option<&'static str>,
}

impl Server {
    fn bodies(&self, request: &str) -> Vec<&[u8]> {
        self.asked
            .iter()
            .filter(|asked| asked.request == request)
            .map(|asked| asked.body.as_slice())
            .collect()
    }

    /// `None` for an answer that is lost.
    fn answer(&mut self, asked: &Asked, key: Option<&str>) -> Option<(u16, Value)> {
        let sent = String::from_utf8_lossy(&asked.body).into_owned();
        let open = ["POST /api/v1/apps", "POST /oauth/token"];
        if !open.contains(&asked.request.as_str()) && key != Some("Bearer the-key") {
            return Some((401, json!({ "error": "Unauthenticated." })));
        }
        Some(match asked.request.as_str() {
            "POST /api/v1/apps" => (200, json!({ "client_id": 12, "client_secret": "hush" })),
            "POST /oauth/token" if sent.contains("code=abc") => {
                (200, json!({ "access_token": "the-key" }))
            }
            "POST /oauth/token" => (400, json!({ "error": "invalid_grant" })),
            "GET /api/v1/accounts/verify_credentials" => (200, json!({ "username": "ada" })),
            "GET /api/v1/instance" => (
                200,
                json!({ "configuration": {
                    "statuses": { "max_characters": 20, "max_media_attachments": 2 },
                    "media_attachments": { "image_size_limit": self.bytes },
                } }),
            ),
            "POST /api/v1/media" => {
                let sent = self.bodies("POST /api/v1/media").len();
                (200, json!({ "id": format!("photo-{sent}") }))
            }
            "POST /api/v1/statuses" => {
                let mark = asked.mark.clone().unwrap();
                if !self.posts.contains(&mark) {
                    self.posts.push(mark);
                }
                if self.lose > 0 {
                    self.lose -= 1;
                    return None;
                }
                (200, json!({ "id": "1", "url": "https://there/p/ada/1" }))
            }
            "GET /api/v1.2/media/camera?ids[]=1" => match self.cameras {
                Some(mode) => (200, json!({ "data": [], "mode": mode })),
                None => (404, json!({ "error": "Not found" })),
            },
            "GET /api/v1.1/compose/search/location?q=Aix%20en%20Provence" => (
                200,
                json!([{ "id": 7, "name": "Aix-en-Provence", "state": null, "country": "France" }]),
            ),
            path if path.starts_with("PUT /api/v1.2/media/") => (200, json!({})),
            _ => (404, json!({ "error": "Not found" })),
        })
    }
}

/// Something that answers like Pixelfed on this computer, until the test
/// ends. Returns its address.
fn stand_in() -> (String, Arc<Mutex<Server>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let server = Arc::new(Mutex::new(Server {
        bytes: 1_000_000,
        ..Server::default()
    }));
    let shared = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let request = first.rsplit_once(' ').unwrap().0.to_string();
            let (mut length, mut key, mut mark) = (0, None, None);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let Some((name, value)) = line.split_once(':') else {
                    break;
                };
                let value = value.trim().to_string();
                match name.to_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap(),
                    "authorization" => key = Some(value),
                    "idempotency-key" => mark = Some(value),
                    "transfer-encoding" => panic!("the stand-in wants a length"),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let asked = Asked {
                request,
                mark,
                body,
            };
            let mut server = shared.lock().unwrap();
            let answer = server.answer(&asked, key.as_deref());
            server.asked.push(asked);
            let Some((status, answer)) = answer else {
                continue;
            };
            let answer = answer.to_string();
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

/// A drive with one album of two photos, the first with where it was
/// taken, the second with what took it.
fn two_photos(root: &Path) {
    let with = |said: Vec<u8>, colour: [u8; 3]| {
        let shown = picture(300, 200, colour, 1);
        [&said[..said.len() - 2], &shown[2..]].concat()
    };
    let lens = jpeg_taken_with(DATE, ("FUJIFILM", "X-T4"), "XF35mmF2", 400);
    let from = card(
        &root.join("card"),
        &[
            (
                "A.JPG",
                with(jpeg_at(DATE, 48.868, 2.3478, b""), [90, 60, 60]),
            ),
            ("B.JPG", with(lens, [60, 90, 60])),
        ],
    );
    let mut library = Library::open_or_create(&root.join("drive")).unwrap();
    import_card(&mut library, &from, &target(2026, 8, "Shoot"));
}

/// A post of photos of the drive that is in `dir`.
fn post(dir: &Path, stems: &[&str], text: &str) -> Post {
    Post {
        photos: stems
            .iter()
            .map(|stem| Shown {
                folder: Folder::new(dir.join("drive"), ALBUM),
                stem: stem.to_string(),
                described: format!("photo {stem}"),
                camera: None,
            })
            .collect(),
        text: text.to_string(),
        language: "fr".to_string(),
        seen_by: SeenBy::Followers,
        quoted_by: QuotedBy::Usual,
        only_here: false,
        place: None,
        sensitive: None,
        comments: Comments::Open,
        rights: None,
        marks: None,
        largest: None,
        quality: 90,
    }
}

#[test]
fn a_copy_is_no_larger_than_asked() {
    let dir = tempfile::tempdir().unwrap();
    let from = card(
        &dir.path().join("card"),
        &[("A.JPG", picture(1500, 1000, [90, 60, 60], 1))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &from, &target(2026, 8, "Shoot")).album_dir;
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let mut asked = post(dir.path(), &["A"], "Hello");
    let folder = album.strip_prefix(library.root()).unwrap();
    asked.photos[0].folder = Folder::new(library.root(), folder.to_string_lossy());
    for largest in [None, Some(1080), Some(4096)] {
        asked.largest = largest;
        let never = AtomicBool::new(false);
        share(&asked, &account, &never, &mut |_| {}).unwrap();
    }
    let server = server.lock().unwrap();
    let wide: Vec<u16> = server
        .bodies("POST /api/v1/media")
        .into_iter()
        .map(|body| {
            let copy = jpeg_in(body);
            let mut read = jpeg_decoder::Decoder::new(&copy[..]);
            read.read_info().unwrap();
            read.info().unwrap().width
        })
        .collect();
    assert_eq!(wide, [1500, 1080, 1500]);
}

#[test]
fn each_photo_of_a_post_has_its_own_code() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let letter = Drawn {
        width: 20,
        height: 20,
        covered: vec![255; 400],
    };
    let asked = Post {
        marks: Some(Marks {
            corner: Corner::BottomRight,
            names: Some(Names {
                typed: Some(letter.clone()),
                ..Names::default()
            }),
            letters: Some(vec![letter; CODE_LETTERS.len()]),
            hidden: false,
        }),
        ..post(dir.path(), &["A", "B"], "Hello")
    };
    let never = AtomicBool::new(false);
    let drive = dir.path().join("drive");
    share(&asked, &account, &never, &mut |_| {}).unwrap();

    let recorded = FolderDb::open_read_only(&drive.join(ALBUM)).unwrap();
    let recorded = recorded.published().unwrap();
    let codes: Vec<&String> = recorded
        .iter()
        .map(|(_, one)| one.code.as_ref().unwrap())
        .collect();
    assert_eq!(codes.len(), 2);
    assert_ne!(codes[0], codes[1]);
    let server = server.lock().unwrap();
    for body in server.bodies("POST /api/v1/media") {
        let rgb = jpeg_decoder::Decoder::new(&jpeg_in(body)[..])
            .decode()
            .unwrap();
        let at = |x: usize, y: usize| rgb[(y * 300 + x) * 3];
        assert!(at(288, 188) > 180 && at(5, 5) < 120);
    }
}

/// A photo with something to see everywhere, never the same for another
/// `seed`.
fn scene(width: u32, height: u32, seed: f32) -> Vec<u8> {
    let mut rgb = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (x, y) = (x as f32 / width as f32, y as f32 / width as f32);
            let mut light = 128.0;
            for wave in 1..9 {
                let wave = wave as f32;
                let across = x * wave * (9.0 + seed) + (y * wave * 7.0 + seed).sin() * 2.0;
                light += 60.0 / wave * (across + y * wave * wave * seed).sin();
            }
            rgb.extend([light, light * 0.8, 255.0 - light].map(|value| value as u8));
        }
    }
    rgb
}

fn jpeg_of(rgb: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 85)
        .encode(
            rgb,
            width as u16,
            height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .unwrap();
    jpeg
}

#[test]
fn a_part_of_a_shared_copy_tells_which_photo_it_is_and_where_it_was_shared() {
    let dir = tempfile::tempdir().unwrap();
    let from = card(
        &dir.path().join("card"),
        &[
            ("A.JPG", jpeg_of(&scene(900, 600, 1.3), 900, 600)),
            ("B.JPG", jpeg_of(&scene(900, 600, 2.9), 900, 600)),
        ],
    );
    let drive = dir.path().join("drive");
    let mut library = Library::open_or_create(&drive).unwrap();
    let album = import_card(&mut library, &from, &target(2026, 8, "Shoot")).album_dir;
    let folder = album.strip_prefix(library.root()).unwrap();
    let folder = folder.to_string_lossy().into_owned();
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let mut asked = post(dir.path(), &["A", "B"], "Hello");
    for photo in &mut asked.photos {
        photo.folder = Folder::new(drive.as_path(), folder.as_str());
    }
    asked.marks = Some(Marks {
        corner: Corner::BottomRight,
        names: None,
        letters: None,
        hidden: true,
    });
    let never = AtomicBool::new(false);
    share(&asked, &account, &never, &mut |_| {}).unwrap();
    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();

    let copy = jpeg_in(server.lock().unwrap().bodies("POST /api/v1/media")[0]);
    let copy = jpeg_decoder::Decoder::new(&copy[..]).decode().unwrap();
    let part: Vec<u8> = copy
        .chunks(900 * 3)
        .skip(60)
        .take(450)
        .flat_map(|row| &row[150 * 3..750 * 3])
        .copied()
        .collect();
    let found = dir.path().join("found.jpg");
    std::fs::write(&found, jpeg_of(&part, 600, 450)).unwrap();

    let search = by_picture(&drive, &found, &never).unwrap().unwrap();
    assert_eq!((search.compared, search.unread), (2, 0));
    let photo = search.found.unwrap();
    assert_eq!((&photo.folder, photo.stem.as_str()), (&folder, "A"));
    let place = photo.copy.clone().unwrap();
    assert_eq!(photo.shared, std::slice::from_ref(&place));

    // The same by the code, however it is typed.
    let code = place.code.unwrap().to_lowercase();
    let typed = format!(" {} {}", &code[..2], &code[2..]);
    assert_eq!(by_code(&drive, &typed).unwrap(), Some(photo));
    assert_eq!(by_code(&drive, "").unwrap(), None);
    let stopped = by_picture(&drive, &found, &AtomicBool::new(true)).unwrap();
    assert_eq!(stopped, None);
}

#[test]
fn the_copies_name_their_author_and_nothing_else_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let asked = Post {
        rights: Some(Rights {
            author: "Ada".to_string(),
            licence: Licence::BySa,
        }),
        ..post(dir.path(), &["A"], "Hello")
    };
    let never = AtomicBool::new(false);
    share(&asked, &account, &never, &mut |_| {}).unwrap();

    let server = server.lock().unwrap();
    let copy = jpeg_in(server.bodies("POST /api/v1/media")[0]);
    assert!(holds(&copy, "© Ada, CC BY-SA 4.0"));
    assert!(!holds(&copy, "FUJIFILM") && !holds(&copy, "2026"));
}

fn holds(body: &[u8], text: &str) -> bool {
    body.windows(text.len()).any(|part| part == text.as_bytes())
}

/// The picture in a form, from its first bytes to its last.
fn jpeg_in(body: &[u8]) -> Vec<u8> {
    let find = |mark: &[u8]| body.windows(mark.len()).position(|part| part == mark);
    let start = find(&[0xFF, 0xD8, 0xFF]).unwrap();
    let end = body
        .windows(2)
        .rposition(|part| part == [0xFF, 0xD9])
        .unwrap();
    body[start..end + 2].to_vec()
}

fn links(root: &Path) -> Vec<(String, String, String)> {
    FolderDb::open_read_only(&root.join("drive").join(ALBUM))
        .unwrap()
        .published()
        .unwrap()
        .into_iter()
        .map(|(stem, at)| (stem, at.service, at.link))
        .collect()
}

/// What a browser is shown at `path` where rangée listens.
fn browse(back: &str, path: &str) -> (u16, String) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let mut shown = agent.get(format!("{back}{path}")).call().unwrap();
    let text = shown.body_mut().read_to_string().unwrap();
    (shown.status().as_u16(), text)
}

/// Where the browser is sent back, and the mark it is to bring.
fn back_and_mark(page: &str) -> (String, String) {
    let of = |name: &str| {
        let (_, rest) = page.split_once(&format!("{name}=")).unwrap();
        rest.split('&').next().unwrap().to_string()
    };
    let back = of("redirect_uri").replace("%3A", ":").replace("%2F", "/");
    (back, of("state"))
}

fn said() -> Said {
    Said {
        connected: "Connected".to_string(),
        not_connected: "Not connected".to_string(),
    }
}

#[test]
fn an_account_is_connected_once_the_browser_comes_back() {
    let (address, server) = stand_in();
    let connecting = Connecting::start(&format!("{address}/@ada")).unwrap();
    assert_eq!(connecting.address(), address);
    let page = connecting.page();
    assert!(page.starts_with(&format!("{address}/oauth/authorize?client_id=12&")));
    let (back, mark) = back_and_mark(&page);
    assert!(back.starts_with("http://127.0.0.1:"));

    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let key = scope.spawn(|| connecting.key(&said(), &stop));
        // A line with nothing said, an icon, and a page that does not know
        // the mark are not the answer.
        drop(std::net::TcpStream::connect(back[7..].trim_end_matches('/')).unwrap());
        assert_eq!(browse(&back, "favicon.ico").0, 404);
        assert_eq!(browse(&back, "?code=theirs&state=guessed").0, 404);
        let (status, shown) = browse(&back, &format!("?code=abc&state={mark}"));
        assert_eq!(status, 200);
        assert!(shown.contains("<p>Connected</p>"));
        assert_eq!(key.join().unwrap().unwrap().as_deref(), Some("the-key"));
    });
    let server = server.lock().unwrap();
    let asked = server.bodies("POST /oauth/token");
    assert_eq!(asked.len(), 1);
    assert!(holds(asked[0], "client_secret=hush"));
    assert!(!holds(asked[0], "theirs"));

    drop(server);
    let account = Pixelfed::new(&address, "the-key").unwrap();
    assert_eq!(account.check().unwrap(), "ada");
    let refused = Pixelfed::new(&address, "another").unwrap().check();
    assert!(refused.unwrap_err().to_string().contains("401"));
}

#[test]
fn an_account_is_not_connected_after_a_no_or_a_stop() {
    let (address, _) = stand_in();
    let stop = AtomicBool::new(false);
    for (brought, fails) in [("error=access_denied", false), ("code=wrong", true)] {
        let connecting = Connecting::start(&address).unwrap();
        let (back, mark) = back_and_mark(&connecting.page());
        std::thread::scope(|scope| {
            let key = scope.spawn(|| connecting.key(&said(), &stop));
            let (_, shown) = browse(&back, &format!("?{brought}&state={mark}"));
            assert!(shown.contains("<p>Not connected</p>"));
            match key.join().unwrap() {
                Ok(key) => assert!(key.is_none() && !fails),
                Err(_) => assert!(fails),
            }
        });
    }
    let connecting = Connecting::start(&address).unwrap();
    stop.store(true, Ordering::Relaxed);
    assert!(connecting.key(&said(), &stop).unwrap().is_none());
}

#[test]
fn photos_go_in_one_post_in_their_order_and_the_albums_keep_its_address() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let mut told = Vec::new();

    let link = share(
        &post(dir.path(), &["B", "A"], "Hello"),
        &account,
        &AtomicBool::new(false),
        &mut |sent| told.push(sent),
    )
    .unwrap();

    assert_eq!(link.as_deref(), Some("https://there/p/ada/1"));
    assert_eq!(told, [1, 2]);
    let server = server.lock().unwrap();
    let media = server.bodies("POST /api/v1/media");
    assert!(holds(media[0], "photo B") && holds(media[1], "photo A"));
    let made: Value = serde_json::from_slice(server.bodies("POST /api/v1/statuses")[0]).unwrap();
    assert_eq!(
        made,
        json!({
            "status": "Hello", "visibility": "private", "media_ids": ["photo-0", "photo-1"],
            "language": "fr", "sensitive": false, "local_only": false, "comments_disabled": false
        })
    );
    let link = "https://there/p/ada/1";
    let kept = |stem: &str| (stem.to_string(), "pixelfed".to_string(), link.to_string());
    assert_eq!(links(dir.path()), [kept("A"), kept("B")]);
}

#[test]
fn a_copy_says_nothing_and_the_camera_is_told_apart_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    server.lock().unwrap().cameras = Some("optin");
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let drive = dir.path().join("drive");
    let camera = Camera::of(&drive.join(ALBUM), "B").unwrap();
    assert_eq!(
        camera,
        Camera {
            camera: "FUJIFILM X-T4".to_string(),
            lens: "XF35mmF2".to_string(),
            iso: "400".to_string(),
            ..camera.clone()
        }
    );
    let mut asked = post(dir.path(), &["A", "B"], "");
    asked.photos[1].camera = Some(Camera {
        lens: String::new(),
        shutter: "1/250".to_string(),
        ..camera
    });
    let never = AtomicBool::new(false);
    share(&asked, &account, &never, &mut |_| {}).unwrap();

    let server = server.lock().unwrap();
    let copied = dir.path().join("copy.jpg");
    for body in server.bodies("POST /api/v1/media") {
        // The name of the file on the drive is not told either.
        assert!(!holds(body, "A.JPG") && !holds(body, "B.JPG"));
        std::fs::write(&copied, jpeg_in(body)).unwrap();
        let fields = rangee_core::metadata::read_all_fields(&copied).unwrap();
        assert!(fields.is_empty(), "{fields:?}");
    }
    let told = |request: &str| -> Vec<Value> {
        let bodies = server.bodies(request).into_iter();
        bodies
            .map(|body| serde_json::from_slice(body).unwrap())
            .collect()
    };
    assert!(told("PUT /api/v1.2/media/photo-0/camera").is_empty());
    let told_of_b = &told("PUT /api/v1.2/media/photo-1/camera")[0];
    assert_eq!(told_of_b["camera"], "FUJIFILM X-T4");
    assert_eq!(told_of_b["shutter"], "1/250");
    assert!(told_of_b["lens"].is_null());
    assert_eq!(
        told("PUT /api/v1.2/media/camera"),
        [
            json!({ "ids": ["photo-0"], "hidden": true }),
            json!({ "ids": ["photo-1"], "hidden": false }),
        ]
    );
}

#[test]
fn a_post_says_all_that_is_chosen_beside_its_text() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let asked = Post {
        seen_by: SeenBy::Everyone,
        quoted_by: QuotedBy::Nobody,
        only_here: true,
        place: Some(7),
        sensitive: Some("Blood".to_string()),
        comments: Comments::Protected,
        ..post(dir.path(), &["A"], "Hello")
    };
    let never = AtomicBool::new(false);
    share(&asked, &account, &never, &mut |_| {}).unwrap();

    let server = server.lock().unwrap();
    let made: Value = serde_json::from_slice(server.bodies("POST /api/v1/statuses")[0]).unwrap();
    assert_eq!(
        made,
        json!({
            "status": "Hello", "visibility": "public", "media_ids": ["photo-0"],
            "language": "fr", "sensitive": true, "spoiler_text": "Blood", "local_only": true,
            "comments_disabled": false, "protected_comments": true, "place_id": 7,
            "quote_approval_policy": "nobody"
        })
    );
}

#[test]
fn an_older_server_is_known_and_places_are_found_by_name() {
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    for (cameras, says) in [
        (None, Says::Little),
        (Some("off"), Says::NoCamera),
        (Some("shown"), Says::All),
    ] {
        server.lock().unwrap().cameras = cameras;
        assert_eq!(account.limits().unwrap().says, says);
    }
    let found = account.places("Aix en Provence").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, 7);
    assert_eq!(found[0].label(), "Aix-en-Provence, France");
}

#[test]
fn a_camera_or_a_warning_the_server_would_refuse_is_told_with_its_photo() {
    let (address, _) = stand_in();
    let limits = Pixelfed::new(&address, "the-key")
        .unwrap()
        .limits()
        .unwrap();
    let mut asked = post(Path::new(""), &["A", "B"], "");
    asked.photos[1].camera = Some(Camera {
        iso: "fast".to_string(),
        ..Camera::default()
    });
    assert_eq!(
        too_much(&asked, &limits),
        Some(TooMuch::Camera("B".to_string(), CameraField::Iso))
    );
    asked.sensitive = Some("x".repeat(141));
    assert_eq!(too_much(&asked, &limits), Some(TooMuch::Warning(140)));
}

#[test]
fn what_the_server_would_not_take_is_told_before_anything_is_sent() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();
    let refused = |post: &Post| {
        share(post, &account, &AtomicBool::new(false), &mut |_| {})
            .unwrap_err()
            .to_string()
    };
    assert!(refused(&post(dir.path(), &["A", "B", "A"], "")).contains("takes 2 photos"));
    assert!(refused(&post(dir.path(), &["A"], &"é".repeat(21))).contains("20 letters"));
    server.lock().unwrap().bytes = 10;
    assert!(refused(&post(dir.path(), &["A"], "")).contains("too heavy"));
    assert!(
        server
            .lock()
            .unwrap()
            .bodies("POST /api/v1/media")
            .is_empty()
    );
    assert_eq!(links(dir.path()), []);
}

#[test]
fn a_lost_answer_does_not_make_a_second_post_and_a_stop_makes_none() {
    let dir = tempfile::tempdir().unwrap();
    two_photos(dir.path());
    let (address, server) = stand_in();
    let account = Pixelfed::new(&address, "the-key").unwrap();

    let stop = AtomicBool::new(false);
    let stopped = share(
        &post(dir.path(), &["A", "B"], ""),
        &account,
        &stop,
        &mut |_| stop.store(true, Ordering::Relaxed),
    );
    assert_eq!(stopped.unwrap(), None);
    assert!(server.lock().unwrap().posts.is_empty());
    assert_eq!(links(dir.path()), []);

    server.lock().unwrap().lose = 1;
    let made = share(
        &post(dir.path(), &["A"], ""),
        &account,
        &AtomicBool::new(false),
        &mut |_| {},
    );
    assert!(made.unwrap().is_some());
    let server = server.lock().unwrap();
    assert_eq!(server.bodies("POST /api/v1/statuses").len(), 2);
    assert_eq!(server.posts.len(), 1);
}
