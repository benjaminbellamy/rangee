//! Proposing the fields of Commons, on a stand-in for Ollama and Wikimedia.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{card, import_card, picture, target};
use rangee_core::commons::{Site, TEST_NAME};
use rangee_core::commons_fields::{Filler, lacks_fields};
use rangee_core::describe::{Describer, Language};
use rangee_core::faces::{ClearFace, SIGNATURE_LENGTH};
use rangee_core::folder_db::{FolderDb, SaidOfFace};
use rangee_core::library_db::Library;
use serde_json::{Value, json};

const ENGLISH: Language = Language {
    code: "en",
    name: "English",
};
const FRENCH: Language = Language {
    code: "fr",
    name: "French",
};

/// What the model says of every photo.
fn page() -> Value {
    json!({
        "title": "Singer at a microphone",
        "caption": "A singer holds a microphone.",
        "description": "A singer holds a microphone on a stage.",
        "categories": ["Women with microphones", "microphone", "Ada Lovelace", "Not one there", "a|b"],
        "subjects": ["microphone", "Microphone", "stage", "Ada Lovelace"]
    })
}

/// The addresses and the questions the stand-in got.
type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers as Ollama does with what `says` gives for the question, and as
/// Wikimedia does.
fn stand_in(says: impl Fn(&Value) -> String + Send + 'static) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Asked::default();
    let heard = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let path = first.split(' ').nth(1).unwrap_or_default().to_string();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let sent: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let category = |name: &str, size: u32, hidden: bool| {
                json!({ "title": format!("Category:{name}"),
                        "categoryinfo": { "size": size, "hidden": hidden } })
            };
            let answer = if path.contains("titles=") {
                json!({ "query": { "pages": [
                    { "title": "Category:Not one there", "missing": true },
                    category("Microphones", 125, false),
                    category("Women with microphones", 9, false),
                ] } })
            } else if path.contains("search=microphone") {
                json!({ "search": [{ "id": "Q46384", "label": "micro", "description": "appareil",
                        "match": { "type": "label", "text": "Microphone" } }] })
            } else if path.contains("search=stage") {
                // Something else that has this for another name.
                json!({ "search": [{ "id": "Q1", "label": "The Stage",
                        "match": { "type": "alias", "text": "stage" } }] })
            } else {
                json!({ "response": says(&sent) })
            }
            .to_string();
            heard.lock().unwrap().push((path, sent));
            write!(
                reader.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
        }
    });
    (address, asked)
}

fn says_page(question: &Value) -> String {
    match question["images"].is_array() {
        true => page().to_string(),
        false => json!({
            "caption_in_French": "Une chanteuse tient un micro.",
            "description_in_French": "Une chanteuse tient un micro sur scène."
        })
        .to_string(),
    }
}

fn filler(address: &str, languages: &[Language]) -> Filler {
    Filler {
        describer: Describer::new(address, "seer:1", "French"),
        languages: languages.to_vec(),
        told_in: "fr",
        site: Site {
            service: TEST_NAME,
            wiki: address.to_string(),
            wikidata: address.to_string(),
            categories: address.to_string(),
            accounts: address.to_string(),
            client: String::new(),
            port: 0,
            wait: Duration::from_millis(1),
            identity: "tests of rangee".to_string(),
        },
    }
}

/// An album of two photos, the first with someone named on it.
fn album_of_two(dir: &Path) -> (Library, PathBuf) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", picture(64, 48, [200, 30, 30], 1)),
            ("DSCF0002.JPG", picture(64, 48, [30, 200, 30], 1)),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Concert")).album_dir;
    (library, album)
}

/// Finds a face on a photo, and names it.
fn name_someone(album: &Path, stem: &str, name: &str) {
    let mut folder = FolderDb::open_or_create(album).unwrap();
    let face = ClearFace {
        x: 0.5,
        y: 0.5,
        width: 0.2,
        signature: [0.0; SIGNATURE_LENGTH],
        picture: Vec::new(),
    };
    folder.set_faces(stem, &[face]).unwrap();
    folder
        .say_of_face(stem, 0, &SaidOfFace::Is(name.to_string()))
        .unwrap();
}

fn fill(filler: &Filler, album: &Path) -> rangee_core::Result<Vec<String>> {
    let failed = filler.fill(
        album,
        Some("Concert"),
        &|_| Ok("Paris, France".to_string()),
        &AtomicBool::new(false),
        &mut |_, _| {},
    )?;
    Ok(failed.into_iter().map(|photo| photo.name).collect())
}

fn names(found: &[rangee_core::commons::Found]) -> Vec<&str> {
    found.iter().map(|one| one.name.as_str()).collect()
}

#[test]
fn fields_are_proposed_in_each_language_with_what_wikimedia_knows() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_two(dir.path());
    name_someone(&album, "DSCF0001", "Ada Lovelace");
    let (address, asked) = stand_in(says_page);
    FolderDb::open_or_create(&album)
        .unwrap()
        .set_for_commons(true)
        .unwrap();
    assert!(lacks_fields(&album).unwrap());

    let failed = fill(&filler(&address, &[ENGLISH, FRENCH]), &album).unwrap();

    assert!(failed.is_empty());
    assert!(!lacks_fields(&album).unwrap());
    let kept = FolderDb::open_or_create(&album)
        .unwrap()
        .commons_fields()
        .unwrap();
    assert_eq!(kept.len(), 2);
    let (stem, first) = &kept[0];
    assert_eq!(stem, "DSCF0001");
    assert_eq!(first.model, "seer:1");
    assert_eq!(first.title, "Singer at a microphone");
    let texts: Vec<(&str, &str)> = first
        .texts
        .iter()
        .map(|told| (told.language.as_str(), told.caption.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            ("en", "A singer holds a microphone."),
            ("fr", "Une chanteuse tient un micro.")
        ]
    );
    // In the order of the model, by the names they have there.
    assert_eq!(
        names(&first.categories),
        ["Women with microphones", "Microphones"]
    );
    // Told in French, once, and only what bears this very name.
    assert_eq!(names(&first.subjects), ["micro"]);
    assert_eq!(first.subjects[0].id, "Q46384");

    let asked = asked.lock().unwrap();
    let questions: Vec<&(String, Value)> = asked
        .iter()
        .filter(|(path, _)| path.contains("/w/api.php"))
        .collect();
    // The model is told who is named; Wikimedia never is, for this photo.
    let told = |at: usize| asked[at].1["prompt"].as_str().unwrap();
    assert!(told(0).contains("People on the photo: Ada Lovelace"));
    assert!(told(0).contains("Album: Concert") && told(0).contains("Place: Paris, France"));
    let of_the_first = asked
        .iter()
        .skip(2)
        .take_while(|(path, _)| path.contains("/w/api.php"));
    assert!(of_the_first.clone().count() > 0);
    for (path, _) in of_the_first {
        assert!(!path.contains("Lovelace"), "{path}");
    }
    // The second photo shows the same: only what is new was asked.
    let times = |text: &str| {
        questions
            .iter()
            .filter(|(path, _)| path.contains(text))
            .count()
    };
    assert_eq!(times("search=microphone"), 1);
    assert_eq!(times("Women"), 1);
}

#[test]
fn one_answer_not_as_asked_does_not_hold_the_other_photos_back() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_two(dir.path());
    let first = Mutex::new(true);
    let (address, asked) =
        stand_in(
            move |question| match std::mem::replace(&mut *first.lock().unwrap(), false) {
                true => "cut sho".to_string(),
                false => says_page(question),
            },
        );
    let filler = filler(&address, &[ENGLISH]);

    assert_eq!(fill(&filler, &album).unwrap(), ["DSCF0001"]);
    let kept = |album: &Path| {
        let folder = FolderDb::open_or_create(album).unwrap();
        let fields = folder.commons_fields().unwrap();
        fields.into_iter().map(|(stem, _)| stem).collect::<Vec<_>>()
    };
    assert_eq!(kept(&album), ["DSCF0002"]);

    // Asked again, only the photo that has nothing is looked at, and an
    // answer in English alone asks for no translation.
    asked.lock().unwrap().clear();
    assert!(fill(&filler, &album).unwrap().is_empty());
    let asked = asked.lock().unwrap();
    let to_model = asked
        .iter()
        .filter(|(path, _)| path.contains("/api/generate"));
    assert_eq!(to_model.count(), 1);
    assert_eq!(kept(&album), ["DSCF0001", "DSCF0002"]);
}

#[test]
fn proposing_fails_when_nothing_answers_and_keeps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_two(dir.path());
    assert!(fill(&filler("http://127.0.0.1:9", &[ENGLISH]), &album).is_err());
    let folder = FolderDb::open_or_create(&album).unwrap();
    assert!(folder.commons_fields().unwrap().is_empty());
}

#[test]
fn a_photo_takes_its_fields_to_another_album_and_not_what_the_album_is_for() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_two(dir.path());
    let (address, _) = stand_in(says_page);
    let folder = FolderDb::open_or_create(&album).unwrap();
    folder.set_for_commons(true).unwrap();
    fill(&filler(&address, &[ENGLISH]), &album).unwrap();

    library
        .move_photos(
            &target(2026, 8, "Concert"),
            &["DSCF0001".to_string()],
            Some("At home"),
        )
        .unwrap();

    // The new album goes by the month of its photo.
    let at_home = library
        .albums()
        .unwrap()
        .into_iter()
        .map(|album| album.target)
        .find(|album| album.name() == Some("At home"))
        .unwrap();
    let there = library.album_dir(&at_home);
    let there = FolderDb::open_or_create(&there).unwrap();
    assert_eq!(there.commons_fields().unwrap()[0].0, "DSCF0001");
    assert!(!there.is_for_commons().unwrap());
    let left = FolderDb::open_or_create(&album).unwrap();
    assert_eq!(left.commons_fields().unwrap().len(), 1);
    assert!(left.is_for_commons().unwrap());
}
