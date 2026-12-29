//! Sharing on a stand-in for Wikimedia Commons.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{card, import_card, jpeg_at, picture, target};
use rangee_core::commons::{
    Commons, Connecting, Found, Keys, Licence, NAME, NewSubject, Page, Site, TEST_NAME, Taken,
    Told, is_free, is_pictured, search_categories, search_events, search_subjects, share,
};
use rangee_core::folder_db::FolderDb;
use rangee_core::library_db::Library;
use rangee_core::metadata::read_shot;
use rangee_core::sign_in::Said;
use serde_json::{Value, json};

const ALBUM: &str = "2026/2026-08 Shoot";
const DATE: &str = "2026:08:12 20:22:40";

/// A question: the method and the address, and what was sent.
struct Asked {
    request: String,
    body: Vec<u8>,
}

#[derive(Default)]
struct Server {
    asked: Vec<Asked>,
    /// What it finds wrong with a photo.
    warnings: Option<Value>,
    refuses_captions: bool,
    /// Whether the page of a lake on Wikidata shows a picture.
    lake_pictured: bool,
    /// How many times it still says that photos come too fast.
    too_fast: usize,
}

fn holds(body: &[u8], text: &str) -> bool {
    body.windows(text.len()).any(|part| part == text.as_bytes())
}

impl Server {
    fn bodies(&self, holding: &str) -> Vec<&[u8]> {
        self.asked
            .iter()
            .map(|asked| asked.body.as_slice())
            .filter(|body| holds(body, holding))
            .collect()
    }

    fn answer(&mut self, asked: &Asked, key: Option<&str>) -> (u16, Value) {
        if self.too_fast > 0 && asked.request == "POST /w/api.php" {
            self.too_fast -= 1;
            return (
                200,
                json!({ "error": { "code": "ratelimited", "info": "Too fast" } }),
            );
        }
        let sent = |text: &str| holds(&asked.body, text);
        let signed = key == Some("Bearer new");
        match asked.request.as_str() {
            "POST /w/rest.php/oauth2/access_token"
                if sent("code=abc") || sent("refresh_token=again") =>
            {
                (
                    200,
                    json!({ "access_token": "new", "refresh_token": "next" }),
                )
            }
            "POST /w/rest.php/oauth2/access_token" => (
                400,
                json!({ "error": "invalid_grant", "error_description": "The token is invalid" }),
            ),
            "GET /w/rest.php/oauth2/resource/profile" if signed => {
                (200, json!({ "username": "Ada" }))
            }
            "GET /w/rest.php/oauth2/resource/profile" => (401, json!({ "error": "access_denied" })),
            page if page.contains("wbsearchentities") => {
                assert!(page.contains("search=phare&language=fr"));
                (
                    200,
                    json!({ "search": [
                        { "id": "Q39715", "label": "phare", "description": "tour" },
                        { "id": "Q1" },
                    ] }),
                )
            }
            page if page.contains("list=search") => {
                assert!(
                    page.contains("srnamespace=10")
                        && as_typed(page)
                            .contains("intitle:WikiPortraits intitle:Cannes* intitle:2026*&"),
                    "{page}"
                );
                (
                    200,
                    json!({ "query": { "search": [
                        { "title": "Template:WikiPortraits Cannes Film Festival 2026" },
                        { "title": "Template:WikiPortraits Cannes Film Festival 2026/doc" },
                        { "title": "Template:WikiPortraits/Report" },
                    ] } }),
                )
            }
            page if page.contains("wbgetclaims") => {
                assert!(page.contains("entity=Q23397&property=P18"));
                match self.lake_pictured {
                    true => (200, json!({ "claims": { "P18": [{}] } })),
                    false => (200, json!({ "claims": {} })),
                }
            }
            page if page.contains("prefixsearch") => (
                200,
                json!({ "query": { "pages": [
                    { "index": 3, "title": "Category:Lakes: big", "categoryinfo": { "hidden": false } },
                    { "index": 2, "title": "Category:Lakes to sort", "categoryinfo": { "hidden": true } },
                    { "index": 1, "title": "Category:Lakes" },
                ] } }),
            ),
            page if page.contains("titles=File%3ATaken.jpg") => {
                (200, json!({ "query": { "pages": [{ "pageid": 7 }] } }))
            }
            page if page.contains("titles=File%3ALake.jpg") => match self.bodies("upload").len() {
                0 => (200, json!({ "query": { "pages": [{ "missing": true }] } })),
                _ => (200, json!({ "query": { "pages": [{ "pageid": 42 }] } })),
            },
            _ if !signed => (200, json!({ "error": { "info": "Not signed in" } })),
            page if page.contains("meta=tokens") => (
                200,
                json!({ "query": { "tokens": { "csrftoken": "leave+\\" } } }),
            ),
            "POST /w/api.php" if sent("new=item") => {
                (200, json!({ "entity": { "id": "Q900" }, "success": 1 }))
            }
            "POST /w/api.php" if sent("wbcreateclaim") => {
                self.lake_pictured = true;
                (200, json!({ "success": 1 }))
            }
            "POST /w/api.php" if sent("wbeditentity") => match self.refuses_captions {
                true => (200, json!({ "error": { "info": "Too long" } })),
                false => (200, json!({ "success": 1 })),
            },
            "POST /w/api.php" => match &self.warnings {
                Some(warnings) => (
                    200,
                    json!({ "upload": { "result": "Warning", "warnings": warnings } }),
                ),
                None => (
                    200,
                    json!({ "upload": { "result": "Success", "imageinfo": {
                        "descriptionurl": "https://there/wiki/File:Lake.jpg",
                    } } }),
                ),
            },
            _ => (404, json!({})),
        }
    }
}

/// Something that answers like Commons on this computer, until the test ends.
fn stand_in() -> (Site, Arc<Mutex<Server>>) {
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
            let (mut length, mut key) = (0, None);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let Some((name, value)) = line.split_once(':') else {
                    break;
                };
                match name.to_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().unwrap(),
                    "authorization" => key = Some(value.trim().to_string()),
                    "user-agent" => assert_eq!(value.trim(), "tests of rangee"),
                    "transfer-encoding" => panic!("the stand-in wants a length"),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let asked = Asked { request, body };
            let mut server = shared.lock().unwrap();
            let (status, answer) = server.answer(&asked, key.as_deref());
            server.asked.push(asked);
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
    let site = Site {
        service: TEST_NAME,
        wiki: address.clone(),
        wikidata: address.clone(),
        categories: address.clone(),
        accounts: address,
        client: "rangee-here".to_string(),
        port: 0,
        wait: Duration::from_millis(1),
        identity: "tests of rangee".to_string(),
    };
    (site, server)
}

fn keys(access: &str, refresh: &str) -> Keys {
    Keys::parse(&json!({ "access": access, "refresh": refresh }).to_string()).unwrap()
}

/// The photo of the drive, with the place it says and what other software
/// wrote beside its picture.
fn one_photo(root: &Path) -> Vec<u8> {
    let said = jpeg_at(DATE, 48.868, 2.3478, b"");
    let shown = picture(300, 200, [90, 60, 60], 1);
    let xmp = b"\xFF\xE1\x00\x2Ahttp://ns.adobe.com/xap/1.0/\0<x>Lyon</x>";
    let photo = [
        &said[..said.len() - 2],
        xmp,
        &shown[2..],
        b"another picture",
    ]
    .concat();
    let from = card(&root.join("card"), &[("A.JPG", photo.clone())]);
    let mut library = Library::open_or_create(&root.join("drive")).unwrap();
    import_card(&mut library, &from, &target(2026, 8, "Shoot"));
    photo
}

fn page(position: Option<(f64, f64)>) -> Page {
    Page {
        folder: ALBUM.to_string(),
        stem: "A".to_string(),
        title: "Lake".to_string(),
        texts: vec![Told {
            language: "fr".to_string(),
            caption: "Un lac".to_string(),
            description: String::new(),
        }],
        subjects: vec![Found {
            id: "Q23397".to_string(),
            name: "lac".to_string(),
            what: String::new(),
        }],
        shown_for: Vec::new(),
        categories: Vec::new(),
        events: Vec::new(),
        taken: "2026-08-12".to_string(),
        author: String::new(),
        licence: Licence::BySa4,
        position,
        hidden_code: false,
    }
}

/// The text of a field in a form.
fn as_typed(field: &str) -> String {
    let mut parts = field.split('%');
    let mut bytes = parts.next().unwrap().replace('+', " ").into_bytes();
    for part in parts {
        bytes.push(u8::from_str_radix(&part[..2], 16).unwrap());
        bytes.extend(part[2..].replace('+', " ").bytes());
    }
    String::from_utf8(bytes).unwrap()
}

fn recorded(root: &Path) -> Vec<(String, String)> {
    FolderDb::open_read_only(&root.join("drive").join(ALBUM))
        .unwrap()
        .published()
        .unwrap()
        .into_iter()
        .map(|(_, at)| (at.service, at.link))
        .collect()
}

/// The file in a form, from the first bytes of its picture on.
fn sent_file(body: &[u8]) -> &[u8] {
    let find = |mark: &[u8]| body.windows(mark.len()).position(|part| part == mark);
    let start = find(&[0xFF, 0xD8, 0xFF]).unwrap();
    let rest = &body[start..];
    let end = rest.windows(4).position(|part| part == b"\r\n--").unwrap();
    &rest[..end]
}

#[test]
fn an_account_is_connected_once_the_browser_comes_back() {
    let (site, server) = stand_in();
    let connecting = Connecting::start(site.clone()).unwrap();
    let page = connecting.page();
    let of = |name: &str| {
        let (_, rest) = page.split_once(&format!("{name}=")).unwrap();
        rest.split('&').next().unwrap().to_string()
    };
    assert!(page.starts_with(&format!(
        "{}/w/rest.php/oauth2/authorize?client_id=rangee-here&",
        site.wiki
    )));
    assert_eq!(of("code_challenge_method"), "S256");
    let back = of("redirect_uri").replace("%3A", ":").replace("%2F", "/");
    // Wikimedia refuses an address that ends at the port.
    assert!(back.ends_with("/connected"), "{back}");
    let said = Said {
        connected: "Connected".to_string(),
        not_connected: "Not connected".to_string(),
    };
    let stop = AtomicBool::new(false);
    let given = std::thread::scope(|scope| {
        let given = scope.spawn(|| connecting.keys(&said, &stop));
        ureq::get(format!("{back}?code=abc&state={}", of("state")))
            .call()
            .unwrap();
        given.join().unwrap().unwrap().unwrap()
    });
    assert_eq!(given, keys("new", "next"));

    // The proof sent for the key is the one the page told the print of.
    let server = server.lock().unwrap();
    let asked = String::from_utf8(server.bodies("code=abc")[0].to_vec()).unwrap();
    let (_, proof) = asked.split_once("code_verifier=").unwrap();
    let proof = proof.split('&').next().unwrap();
    use base64::Engine;
    use sha2::Digest;
    let print =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(proof));
    assert_eq!(print, of("code_challenge"));
}

#[test]
fn a_key_too_old_is_changed_for_a_new_one() {
    let (site, _) = stand_in();
    let (account, new) = Commons::open(site.clone(), &keys("new", "unused")).unwrap();
    assert_eq!((account.name(), new), ("Ada", None));
    let (account, new) = Commons::open(site.clone(), &keys("old", "again")).unwrap();
    assert_eq!((account.name(), new), ("Ada", Some(keys("new", "next"))));
    let refused = Commons::open(site, &keys("old", "older")).err().unwrap();
    assert!(refused.to_string().contains("The token is invalid"));
}

#[test]
fn subjects_and_categories_are_searched_for() {
    let (site, _) = stand_in();
    let subjects = search_subjects(site.clone(), "phare", "fr").unwrap();
    assert_eq!(
        (subjects[0].name.as_str(), subjects[0].what.as_str()),
        ("phare", "tour")
    );
    assert_eq!(subjects[1].name, "Q1");
    let names: Vec<String> = search_categories(site, "lakes")
        .unwrap()
        .into_iter()
        .map(|found| found.name)
        .collect();
    assert_eq!(names, ["Lakes", "Lakes: big"]);
}

#[test]
fn commons_itself_is_told_the_subjects_too() {
    let dir = tempfile::tempdir().unwrap();
    one_photo(dir.path());
    let (mut site, server) = stand_in();
    site.service = NAME;
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let shared = share(
        &dir.path().join("drive"),
        &page(None),
        &account,
        &AtomicBool::new(false),
    );
    assert_eq!(shared.unwrap().unwrap().without_data, None);
    assert_eq!(recorded(dir.path())[0].0, NAME);
    let server = server.lock().unwrap();
    let asked = server.bodies("wbeditentity")[0];
    let form = String::from_utf8(asked.to_vec()).unwrap();
    let data = form
        .split('&')
        .find_map(|field| field.strip_prefix("data="))
        .unwrap();
    let data = as_typed(data);
    let data: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert_eq!(data["labels"]["fr"]["value"], "Un lac");
    let claims = data["claims"].as_array().unwrap();
    let value = |property: &str| {
        let found = claims
            .iter()
            .find(|claim| claim["mainsnak"]["property"] == property);
        found.map(|claim| claim["mainsnak"]["datavalue"]["value"].clone())
    };
    assert_eq!(value("P180").unwrap()["id"], "Q23397");
    assert_eq!(value("P275").unwrap()["id"], "Q18199165");
    assert_eq!(value("P571").unwrap()["time"], "+2026-08-12T00:00:00Z");
    // The place was not to be told.
    assert_eq!(value("P1259"), None);
}

/// What was sent as `name` in a form.
fn field(form: &[u8], name: &str) -> String {
    let form = String::from_utf8(form.to_vec()).unwrap();
    let start = format!("{name}=");
    let typed = form.split('&').find_map(|field| field.strip_prefix(&start));
    as_typed(typed.unwrap_or_else(|| panic!("no {name} in {form}")))
}

#[test]
fn the_banners_of_wikiportraits_are_found_by_words_of_their_event() {
    let (site, _) = stand_in();
    let found = search_events(site.clone(), " Cannes, 2026").unwrap();
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|found| (found.id.as_str(), found.name.as_str()))
        .collect();
    let banner = "WikiPortraits Cannes Film Festival 2026";
    assert_eq!(found, [(banner, "Cannes Film Festival 2026")]);
    assert_eq!(search_events(site, " - ").unwrap(), []);
}

#[test]
fn a_subject_wikidata_lacks_is_created_there_but_never_for_the_test_site() {
    let (mut site, server) = stand_in();
    let new = NewSubject {
        name: " Ada Lovelace ".to_string(),
        what: "mathématicienne".to_string(),
        language: "fr".to_string(),
        is_person: true,
    };
    let (account, _) = Commons::open(site.clone(), &keys("new", "")).unwrap();
    assert!(account.create_subject(&new).is_err());
    assert!(server.lock().unwrap().bodies("new=item").is_empty());

    site.service = NAME;
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let nameless = NewSubject {
        name: " ".to_string(),
        ..new.clone()
    };
    assert!(account.create_subject(&nameless).is_err());
    let created = account.create_subject(&new).unwrap();
    assert_eq!(
        (created.id.as_str(), created.name.as_str()),
        ("Q900", "Ada Lovelace")
    );
    let thing = NewSubject {
        is_person: false,
        ..new
    };
    account.create_subject(&thing).unwrap();
    let server = server.lock().unwrap();
    let sent = server.bodies("new=item");
    assert_eq!(sent.len(), 2);
    let data: Vec<Value> = sent
        .iter()
        .map(|form| serde_json::from_str(&field(form, "data")).unwrap())
        .collect();
    assert_eq!(data[0]["labels"]["fr"]["value"], "Ada Lovelace");
    assert_eq!(data[0]["descriptions"]["fr"]["value"], "mathématicienne");
    let is = &data[0]["claims"][0]["mainsnak"];
    assert_eq!(is["property"], "P31");
    assert_eq!(is["datavalue"]["value"]["id"], "Q5");
    assert_eq!(data[1]["claims"], json!([]));
}

#[test]
fn a_subject_without_a_picture_is_given_the_photo_only_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    one_photo(dir.path());
    let drive = dir.path().join("drive");
    let (mut site, server) = stand_in();
    assert!(!is_pictured(site.clone(), "Q23397").unwrap());
    let send = |site: &Site, shown_for: &[&str]| {
        let mut page = page(None);
        page.shown_for = shown_for.iter().map(|id| id.to_string()).collect();
        let (account, _) = Commons::open(site.clone(), &keys("new", "")).unwrap();
        let shared = share(&drive, &page, &account, &AtomicBool::new(false));
        shared.unwrap().unwrap().not_shown_for
    };
    let given = || server.lock().unwrap().bodies("wbcreateclaim").len();

    // A file of the test site is not on Commons, where Wikidata looks for it.
    assert!(send(&site, &["Q23397"]).is_empty());
    site.service = NAME;
    assert!(send(&site, &[]).is_empty());
    // One that was taken out of the subjects since.
    assert!(send(&site, &["Q1"]).is_empty());
    assert_eq!(given(), 0);

    assert!(send(&site, &["Q23397"]).is_empty());
    assert_eq!(given(), 1);
    {
        let server = server.lock().unwrap();
        let form = server.bodies("wbcreateclaim")[0];
        assert_eq!(field(form, "entity"), "Q23397");
        assert_eq!(field(form, "property"), "P18");
        assert_eq!(field(form, "value"), "\"Lake.jpg\"");
    }
    // The picture that is there now stays the one shown.
    assert!(is_pictured(site.clone(), "Q23397").unwrap());
    let told = send(&site, &["Q23397"]);
    assert!(told[0].starts_with("lac: "), "{told:?}");
    assert_eq!(given(), 1);
}

#[test]
fn a_title_is_free_until_someone_takes_it() {
    let (site, _) = stand_in();
    assert!(is_free(site.clone(), "Lake").unwrap());
    assert!(!is_free(site, "Taken.JPG").unwrap());
}

#[test]
fn a_photo_goes_as_it_is_with_its_page_and_the_album_keeps_where() {
    let dir = tempfile::tempdir().unwrap();
    let photo = one_photo(dir.path());
    let (site, server) = stand_in();
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let drive = dir.path().join("drive");
    let taken = Taken::of(&drive.join(ALBUM), "A").unwrap();
    assert_eq!(taken.at.unwrap().to_string(), "2026-08-12 20:22:40");
    let (latitude, longitude) = taken.position.unwrap();
    assert!((latitude - 48.868).abs() < 1e-4 && (longitude - 2.3478).abs() < 1e-4);

    let shared = share(
        &drive,
        &page(taken.position),
        &account,
        &AtomicBool::new(false),
    )
    .unwrap()
    .unwrap();
    let link = "https://there/wiki/File:Lake.jpg";
    assert_eq!((shared.link.as_str(), shared.without_data), (link, None));
    assert_eq!(
        recorded(dir.path()),
        [(TEST_NAME.to_string(), link.to_string())]
    );
    let server = server.lock().unwrap();
    let sent = server.bodies("upload")[0];
    assert_eq!(sent_file(sent), photo);
    assert!(holds(sent, "{{fr|1=Un lac}}"));
    assert!(holds(sent, "{{Location|48.868"));
    assert!(holds(sent, "[[User:Ada|Ada]]"));
    assert!(holds(sent, "leave+\\"));
    let caption = server.bodies("wbeditentity")[0];
    // The site to try on would refuse the subjects.
    assert!(!holds(caption, "claims"));
    assert!(holds(caption, "id=M42"));
    assert!(holds(caption, "Un+lac") || holds(caption, "Un%20lac"));
}

#[test]
fn the_place_leaves_the_file_too_and_the_picture_stays_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let photo = one_photo(dir.path());
    let (site, server) = stand_in();
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    share(
        &dir.path().join("drive"),
        &page(None),
        &account,
        &AtomicBool::new(false),
    )
    .unwrap()
    .unwrap();
    let server = server.lock().unwrap();
    let sent = server.bodies("upload")[0];
    assert!(!holds(sent, "Location"));
    let file = sent_file(sent);
    assert!(!holds(file, "Lyon"));
    assert!(!holds(file, "another picture"));
    let path = dir.path().join("sent.jpg");
    std::fs::write(&path, file).unwrap();
    let shot = read_shot(&path).unwrap();
    assert_eq!(shot.position, None);
    assert_eq!(shot.taken_at.unwrap().to_string(), "2026-08-12 20:22:40");
    let pixels = |jpeg: &[u8]| jpeg_decoder::Decoder::new(jpeg).decode().unwrap();
    assert_eq!(pixels(file), pixels(&photo));
}

#[test]
fn a_hidden_code_changes_the_picture_and_is_kept_with_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let photo = one_photo(dir.path());
    let (site, server) = stand_in();
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let drive = dir.path().join("drive");
    let mut coded = page(Some((48.868, 2.3478)));
    coded.hidden_code = true;
    share(&drive, &coded, &account, &AtomicBool::new(false))
        .unwrap()
        .unwrap();
    let links = FolderDb::open_read_only(&drive.join(ALBUM)).unwrap();
    let links = links.published().unwrap();
    assert_eq!(links[0].1.code.as_ref().map(String::len), Some(4));

    let server = server.lock().unwrap();
    let file = sent_file(server.bodies("upload")[0]);
    let pixels = |jpeg: &[u8]| jpeg_decoder::Decoder::new(jpeg).decode().unwrap();
    let (before, after) = (pixels(&photo), pixels(file));
    assert_ne!(before, after);
    let most = before.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most.unwrap() < 10, "{most:?}");
    // It still says when and where, as the page does.
    let path = dir.path().join("sent.jpg");
    std::fs::write(&path, file).unwrap();
    let shot = read_shot(&path).unwrap();
    assert_eq!(shot.taken_at.unwrap().to_string(), "2026-08-12 20:22:40");
    assert!(shot.position.is_some());
}

#[test]
fn a_photo_commons_does_not_take_is_not_recorded() {
    let dir = tempfile::tempdir().unwrap();
    one_photo(dir.path());
    let drive = dir.path().join("drive");
    let (site, server) = stand_in();
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let stop = AtomicBool::new(false);
    for (warnings, told) in [
        (json!({ "duplicate": ["Pond.jpg"] }), "as Pond.jpg"),
        (json!({ "exists": "Lake.jpg" }), "a file of this title"),
        (json!({ "was-deleted": "Lake.jpg" }), "was-deleted"),
    ] {
        server.lock().unwrap().warnings = Some(warnings);
        let error = share(&drive, &page(None), &account, &stop).unwrap_err();
        assert!(error.to_string().contains(told), "{error}");
    }
    let mut untitled = page(None);
    untitled.title = " ".to_string();
    assert!(share(&drive, &untitled, &account, &stop).is_err());
    let stopped = share(&drive, &page(None), &account, &AtomicBool::new(true)).unwrap();
    assert_eq!(stopped, None);
    assert_eq!(recorded(dir.path()), []);

    // Once the photo is there, a caption refused does not hide it.
    {
        let mut server = server.lock().unwrap();
        server.warnings = None;
        server.refuses_captions = true;
    }
    let shared = share(&drive, &page(None), &account, &stop)
        .unwrap()
        .unwrap();
    assert!(shared.without_data.unwrap().contains("Too long"));
    assert_eq!(recorded(dir.path()).len(), 1);
}

#[test]
fn a_photo_sent_too_fast_is_sent_again_after_a_while() {
    let dir = tempfile::tempdir().unwrap();
    one_photo(dir.path());
    let drive = dir.path().join("drive");
    let (mut site, server) = stand_in();
    let (mut account, _) = Commons::open(site.clone(), &keys("new", "")).unwrap();
    let waited = Rc::new(RefCell::new(Vec::new()));
    let waits = waited.clone();
    account.tell_waits(move |wait| waits.borrow_mut().push(wait.as_millis()));
    let stop = AtomicBool::new(false);
    server.lock().unwrap().too_fast = 2;
    let shared = share(&drive, &page(None), &account, &stop)
        .unwrap()
        .unwrap();
    assert_eq!(shared.without_data, None);
    assert_eq!(server.lock().unwrap().bodies("upload").len(), 3);
    assert_eq!(*waited.borrow(), [1, 2]);

    // It gives up in the end, and says why.
    server.lock().unwrap().too_fast = usize::MAX;
    let error = share(&drive, &page(None), &account, &stop).unwrap_err();
    assert!(error.to_string().contains("Too fast"), "{error}");

    // Stopping does not wait for the next time.
    site.wait = Duration::from_secs(60);
    let (account, _) = Commons::open(site, &keys("new", "")).unwrap();
    let begun = Instant::now();
    let stopped = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        share(&drive, &page(None), &account, &stop).unwrap()
    });
    assert_eq!(stopped, None);
    assert!(begun.elapsed() < Duration::from_secs(10));
}
