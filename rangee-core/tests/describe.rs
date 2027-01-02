// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{card, import_card, picture, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::describe::{
    Describer, describe_photos, erase_described, installed, photos_never_described,
    photos_to_describe,
};
use rangee_core::folder_db::FolderDb;
use rangee_core::keyword_tree::{self, Branch, KeywordTree};
use rangee_core::library_db::Library;
use rangee_core::quality::{USUAL_ALIKE_LIMIT, fill_measures};
use rangee_core::xmp::{read_sidecar, sidecar_name};
use serde_json::{Value, json};

/// What was asked of the stand-in for Ollama: each address and what was
/// sent to it.
type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// What is asked, and what comes with it. All of it is read: Windows throws
/// an answer away with a question that was not.
fn question(reader: &mut impl BufRead) -> (String, Vec<u8>) {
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
    (path, body)
}

/// Something that answers like Ollama on this computer, until the test
/// ends: it holds a model that sees and one that does not, and says of
/// every picture what `says` holds. Returns its address.
fn stand_in(says: &str) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Asked::default();
    let (heard, says) = (asked.clone(), says.to_string());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let (path, body) = question(&mut reader);
            let sent: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let answer = match path.as_str() {
                "/api/tags" => json!({ "models": [{ "name": "seer:1" }, { "name": "talker:1" }] }),
                "/api/show" if sent["model"] == "seer:1" => {
                    json!({ "capabilities": ["completion", "vision"] })
                }
                "/api/show" => json!({ "capabilities": ["completion"] }),
                _ => json!({ "response": says }),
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

/// A drive with one album of three photos that hold a picture.
fn album_of_three(dir: &std::path::Path) -> (Library, PathBuf) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", picture(64, 48, [200, 30, 30], 1)),
            ("DSCF0002.JPG", picture(64, 48, [30, 200, 30], 1)),
            ("DSCF0003.JPG", picture(64, 48, [30, 30, 200], 1)),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    (library, album)
}

fn stems(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

const SAYS: &str = r#"{"title_in_French": "Lunch in Rome", "sentence_in_French": "Two women at a table.", "keywords_in_English": ["Women", "table", "women"]}"#;

#[test]
fn a_model_fills_what_is_empty_and_leaves_what_was_typed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_three(dir.path());
    let shoot = target(2026, 8, "Shoot");
    library
        .annotate(
            &shoot,
            &stems(&["DSCF0002"]),
            &Change {
                caption: Some("Lunch with Sarah".to_string()),
                ..Change::default()
            },
        )
        .unwrap();
    let (address, asked) = stand_in(SAYS);

    let mut seen = Vec::new();
    let not_described = describe_photos(
        &album,
        &stems(&["DSCF0001", "DSCF0002"]),
        &Describer::new(&address, "seer:1", "French"),
        &AtomicBool::new(false),
        &mut |looked_at| seen.push(looked_at),
    )
    .unwrap();
    library.refresh_album(&shoot).unwrap();

    assert!(not_described.is_empty());
    assert_eq!(seen, [1, 2]);
    let said = |stem: &str| read_sidecar(&album.join(sidecar_name(stem))).unwrap();
    let first = said("DSCF0001").unwrap();
    assert_eq!(first.title, "Lunch in Rome");
    assert_eq!(first.caption, "Two women at a table.");
    assert_eq!(first.keywords, ["woman", "table"]);
    let second = said("DSCF0002").unwrap();
    assert_eq!(second.caption, "Lunch with Sarah");
    assert_eq!(second.keywords, ["woman", "table"]);
    assert_eq!(said("DSCF0003"), None);
    let album_path = "2026/2026-08 Shoot".to_string();
    assert_eq!(
        library.described_by().unwrap(),
        [
            (
                album_path.clone(),
                "DSCF0001".to_string(),
                "seer:1".to_string()
            ),
            (
                album_path.clone(),
                "DSCF0002".to_string(),
                "seer:1".to_string()
            ),
        ]
    );

    // The model was sent a picture, its name and the language to write in.
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    let (path, sent) = &asked[0];
    assert_eq!(path, "/api/generate");
    assert_eq!(sent["model"], "seer:1");
    assert!(
        sent["prompt"]
            .as_str()
            .unwrap()
            .contains("a caption in French:")
    );
    // The names of the fields tell the languages too, the keywords first.
    let fields = sent["format"]["properties"].as_object().unwrap();
    assert_eq!(
        fields.keys().collect::<Vec<_>>(),
        [
            "keywords_in_English",
            "sentence_in_French",
            "title_in_French"
        ]
    );
    assert!(sent["images"][0].as_str().unwrap().starts_with("/9j/"));
    drop(asked);

    // Once the user rewrites all of it, it is no longer the model's.
    library
        .annotate(
            &shoot,
            &stems(&["DSCF0001"]),
            &Change {
                title: Some("Us".to_string()),
                caption: Some("Sarah and Lou".to_string()),
                remove_keywords: stems(&["woman", "table"]),
                add_keywords: stems(&["Paris"]),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(
        library.described_by().unwrap(),
        [(album_path, "DSCF0002".to_string(), "seer:1".to_string())]
    );
}

#[test]
fn another_model_writes_again_what_a_model_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_three(dir.path());
    let (address, _) = stand_in(SAYS);
    let describe = |address: &str, model: &str| {
        describe_photos(
            &album,
            &stems(&["DSCF0001"]),
            &Describer::new(address, model, "English"),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap()
    };
    describe(&address, "seer:1");
    let (address, _) = stand_in(
        r#"{"sentence_in_French": "A red wall.", "keywords_in_English": ["wall", "red"]}"#,
    );
    describe(&address, "seer:2");

    let folder = FolderDb::open_or_create(&album).unwrap();
    let said = folder.annotations_of("DSCF0001").unwrap();
    assert_eq!(said.caption, "A red wall.");
    assert_eq!(said.keywords, ["wall", "red"]);
    assert_eq!(
        folder.described_by().unwrap(),
        [("DSCF0001".to_string(), "seer:2".to_string())]
    );
}

#[test]
fn photos_wait_for_a_model_until_one_was_asked_or_nothing_is_left_to_fill() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_three(dir.path());
    library
        .annotate(
            &target(2026, 8, "Shoot"),
            &stems(&["DSCF0003"]),
            &Change {
                title: Some("Typed".to_string()),
                caption: Some("Typed".to_string()),
                add_keywords: stems(&["typed"]),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(
        photos_to_describe(&album, None, true).unwrap(),
        ["DSCF0001", "DSCF0002"]
    );

    // A model that says nothing of a photo was asked all the same.
    let (address, _) = stand_in(r#"{"sentence_in_French": "", "keywords_in_English": []}"#);
    describe_photos(
        &album,
        &stems(&["DSCF0001"]),
        &Describer::new(&address, "seer:1", "English"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(
        photos_to_describe(&album, None, true).unwrap(),
        ["DSCF0002"]
    );
    // Asked for by name, it is described again; the one all typed is not.
    assert_eq!(
        photos_to_describe(&album, Some(&stems(&["dscf0001", "DSCF0003"])), true).unwrap(),
        ["DSCF0001"]
    );
    // Asked for what is missing only, it is left alone.
    assert_eq!(
        photos_never_described(&album, &stems(&["dscf0001", "dscf0002", "DSCF0003"]), true)
            .unwrap(),
        ["DSCF0002"]
    );
}

#[test]
fn a_model_asked_for_keywords_only_writes_no_caption_until_it_may() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_three(dir.path());
    let run = |describer: &Describer| {
        let waiting = photos_to_describe(&album, None, describer.writes_texts()).unwrap();
        describe_photos(
            &album,
            &waiting,
            describer,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        waiting.len()
    };
    let said = || {
        read_sidecar(&album.join(sidecar_name("DSCF0001")))
            .unwrap()
            .unwrap_or_default()
    };

    let (address, asked) = stand_in(r#"{"keywords_in_English": ["Table"]}"#);
    let sparing = Describer::new(&address, "seer:1", "French").keywords_only();
    assert_eq!(run(&sparing), 3);
    assert_eq!(said().keywords, ["table"]);
    assert_eq!(said().caption, "");
    let question = asked.lock().unwrap()[0].1.clone();
    assert!(!question["prompt"].as_str().unwrap().contains("caption"));
    assert_eq!(
        question["format"]["required"],
        json!(["keywords_in_English"])
    );
    // Nothing more to ask, as long as captions are not wanted.
    assert_eq!(run(&sparing), 0);

    // Captions wanted after all: the same photos wait again, once.
    let (address, _) = stand_in(SAYS);
    let writing = Describer::new(&address, "seer:1", "French");
    assert_eq!(run(&writing), 3);
    assert_eq!(said().caption, "Two women at a table.");
    assert_eq!(run(&writing), 0);

    // Keywords asked for again leave the caption, still the model's.
    describe_photos(
        &album,
        &stems(&["DSCF0001"]),
        &sparing,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(said().caption, "Two women at a table.");
    erase_described(&album, None).unwrap();
    assert_eq!(said().caption, "");
}

#[test]
fn photos_described_before_titles_were_asked_for_wait_for_one_once() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_three(dir.path());
    let describe = |says: &str| {
        let (address, _) = stand_in(says);
        let waiting = photos_to_describe(&album, None, true).unwrap();
        describe_photos(
            &album,
            &waiting,
            &Describer::new(&address, "seer:1", "French"),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        waiting.len()
    };
    let title = || {
        let folder = FolderDb::open_or_create(&album).unwrap();
        folder.annotations_of("DSCF0001").unwrap().title
    };
    // This model gives no title: it is not asked again and again.
    let says = r#"{"sentence_in_French": "A wall.", "keywords_in_English": ["wall"]}"#;
    assert_eq!(describe(says), 3);
    assert_eq!(describe(says), 0);

    // As an earlier rangée left the album.
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("ALTER TABLE described DROP COLUMN title; PRAGMA user_version = 23;")
        .unwrap();
    assert_eq!(title(), "");
    assert_eq!(describe(SAYS), 3);
    assert_eq!(title(), "Lunch in Rome");
    assert_eq!(describe(SAYS), 0);

    erase_described(&album, None).unwrap();
    assert_eq!(title(), "");
}

#[test]
fn an_answer_that_is_not_as_asked_is_told_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_three(dir.path());
    let (address, _) = stand_in("Here is a photo.");
    let not_described = describe_photos(
        &album,
        &stems(&["DSCF0001"]),
        &Describer::new(&address, "seer:1", "English"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(not_described.len(), 1);
    assert_eq!(not_described[0].name, "DSCF0001");
    assert!(!album.join(sidecar_name("DSCF0001")).exists());
    assert_eq!(photos_to_describe(&album, None, true).unwrap().len(), 3);
}

#[test]
fn describing_fails_when_nothing_answers_and_stops_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let (_library, album) = album_of_three(dir.path());
    // An address nothing listens at: one that was just let go.
    let free = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let all = stems(&["DSCF0001", "DSCF0002", "DSCF0003"]);
    let nobody = describe_photos(
        &album,
        &all,
        &Describer::new(&format!("http://{free}"), "seer:1", "English"),
        &AtomicBool::new(false),
        &mut |_| {},
    );
    assert!(matches!(nobody, Err(Error::Describing(_))), "{nobody:?}");
    assert!(matches!(
        installed(&format!("http://{free}")),
        Err(Error::Describing(_))
    ));

    let (address, asked) = stand_in(SAYS);
    let cancel = AtomicBool::new(false);
    describe_photos(
        &album,
        &all,
        &Describer::new(&address, "seer:1", "English"),
        &cancel,
        &mut |_| cancel.store(true, Ordering::Relaxed),
    )
    .unwrap();
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(photos_to_describe(&album, None, true).unwrap().len(), 2);
}

#[test]
fn the_models_that_see_are_told_from_those_that_only_write() {
    let (address, _) = stand_in(SAYS);
    for address in [address.clone(), format!("{address}/")] {
        let held = installed(&address).unwrap();
        assert_eq!(held.seeing, ["seer:1"]);
        assert_eq!(held.writing, ["seer:1", "talker:1"]);
    }
}

/// A picture of stripes, upright or lying, whose white is as bright as
/// told: the less bright, the less sharp it measures.
fn stripes(upright: bool, white: u8) -> Vec<u8> {
    let mut rgb = Vec::new();
    for y in 0..240u32 {
        for x in 0..320u32 {
            let along = if upright { x } else { y };
            rgb.extend_from_slice(
                &[if (along / 40).is_multiple_of(2) {
                    white
                } else {
                    0
                }; 3],
            );
        }
    }
    let mut encoded = Vec::new();
    jpeg_encoder::Encoder::new(&mut encoded, 95)
        .encode(&rgb, 320, 240, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    encoded
}

#[test]
fn photos_that_look_alike_share_what_the_model_says_of_one() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", stripes(true, 120)),
            ("DSCF0002.JPG", stripes(false, 255)),
            ("DSCF0003.JPG", stripes(true, 255)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&album, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
    let (address, asked) = stand_in(SAYS);
    let all = stems(&["DSCF0001", "DSCF0002", "DSCF0003"]);

    let mut seen = Vec::new();
    let not_described = describe_photos(
        &album,
        &all,
        &Describer::new(&address, "seer:1", "French").sharing_between_alike(USUAL_ALIKE_LIMIT),
        &AtomicBool::new(false),
        &mut |looked_at| seen.push(looked_at),
    )
    .unwrap();

    assert!(not_described.is_empty());
    assert_eq!(seen, [1, 2, 3]);
    // The two with upright stripes were asked about once.
    assert_eq!(asked.lock().unwrap().len(), 2);
    let folder = FolderDb::open_or_create(&album).unwrap();
    for stem in &all {
        let said = read_sidecar(&album.join(sidecar_name(stem)))
            .unwrap()
            .unwrap();
        assert_eq!(said.caption, "Two women at a table.");
        assert_eq!(said.keywords, ["woman", "table"]);
        // Each is known as written by the model, to be written again.
        assert_eq!(folder.described_of(stem).unwrap().unwrap().model, "seer:1");
    }
    // The model is kept ready between photos, with little room.
    let asked = asked.lock().unwrap();
    assert_eq!(asked[0].1["keep_alive"], "30m");
    assert_eq!(asked[0].1["options"]["num_ctx"], 2048);
    assert_eq!(asked[0].1["options"]["num_predict"], 256);
    drop(asked);

    // Without sharing, each photo is asked about.
    let (address, asked) = stand_in(SAYS);
    describe_photos(
        &album,
        &all,
        &Describer::new(&address, "seer:1", "French"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(asked.lock().unwrap().len(), 3);
}

#[test]
fn erasing_takes_away_what_the_model_wrote_and_keeps_what_was_typed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_three(dir.path());
    let shoot = target(2026, 8, "Shoot");
    let (address, _) = stand_in(SAYS);
    let all = stems(&["DSCF0001", "DSCF0002", "DSCF0003"]);
    describe_photos(
        &album,
        &all,
        &Describer::new(&address, "seer:1", "French"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    library.refresh_album(&shoot).unwrap();
    // The caption of the second is typed over, a keyword added to the third.
    library
        .annotate(
            &shoot,
            &stems(&["DSCF0002"]),
            &Change {
                caption: Some("Lunch with Sarah".to_string()),
                ..Change::default()
            },
        )
        .unwrap();
    library
        .annotate(
            &shoot,
            &stems(&["DSCF0003"]),
            &Change {
                add_keywords: stems(&["typed"]),
                ..Change::default()
            },
        )
        .unwrap();

    // Only those named are erased.
    erase_described(&album, Some(&stems(&["dscf0001"]))).unwrap();
    // A photo nothing is said of any more has no XMP file left.
    let said = |stem: &str| {
        read_sidecar(&album.join(sidecar_name(stem)))
            .unwrap()
            .unwrap_or_default()
    };
    assert!(!album.join(sidecar_name("DSCF0001")).exists());
    assert_eq!(said("DSCF0001").caption, "");
    assert!(said("DSCF0001").keywords.is_empty());
    assert_eq!(said("DSCF0002").keywords, ["woman", "table"]);

    erase_described(&album, None).unwrap();
    assert_eq!(said("DSCF0002").caption, "Lunch with Sarah");
    assert!(said("DSCF0002").keywords.is_empty());
    assert_eq!(said("DSCF0003").caption, "");
    assert_eq!(said("DSCF0003").keywords, ["woman", "table", "typed"]);
    // None is known as described any more: each has a field left empty,
    // which a model may fill again.
    assert!(
        FolderDb::open_or_create(&album)
            .unwrap()
            .described()
            .unwrap()
            .is_empty()
    );
    assert_eq!(photos_to_describe(&album, None, true).unwrap(), all);
}

#[test]
fn a_model_sorts_keywords_and_the_files_of_the_photos_follow() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = album_of_three(dir.path());
    let tour = target(2026, 8, "Shoot");
    let give = |library: &mut Library, stem: &str, words: &[&str]| {
        let change = Change {
            add_keywords: stems(words),
            ..Change::default()
        };
        library.annotate(&tour, &stems(&[stem]), &change).unwrap();
    };
    give(&mut library, "DSCF0001", &["Chair", "red"]);
    give(&mut library, "DSCF0002", &["table", "chair"]);
    let (address, asked) = stand_in(
        r#"{"Chair": "Object/Furniture", "table": "Object/Other", "never asked": "Mood"}"#,
    );
    let words: Vec<String> = library
        .keywords()
        .unwrap()
        .into_iter()
        .map(|(word, _)| word)
        .collect();
    let never = AtomicBool::new(false);
    let root = library.root().to_path_buf();

    let mut told = Vec::new();
    let all = Describer::new(&address, "seer:1", "English")
        .sort_keywords(
            &words,
            &KeywordTree::default(),
            &never,
            &mut |done, placed| {
                told.push(done);
                keyword_tree::change(&root, |tree| {
                    for (word, branch, group) in placed {
                        tree.put(word, *branch, group, false);
                    }
                })
            },
        )
        .unwrap();
    library
        .write_branches(&words, &never, &mut |_, _| {})
        .unwrap();

    assert!(all);
    assert_eq!(told, [3]);
    assert!(asked.lock().unwrap()[0].1["images"].is_null());
    let tree = keyword_tree::read(&root).unwrap();
    assert_eq!(tree.place("chair"), (Branch::Object, "Furniture"));
    assert_eq!(tree.place("table"), (Branch::Object, "Other"));
    // Left out of the answer: unsorted, and known to have been asked about.
    assert!(tree.position("red").is_some());
    assert_eq!(tree.place("red"), (Branch::Unsorted, ""));
    assert!(tree.position("never asked").is_none());
    let text = std::fs::read_to_string(album.join("DSCF0002.xmp")).unwrap();
    assert!(
        text.contains("<rdf:li>Object|Furniture|chair</rdf:li>"),
        "{text}"
    );
    // A photo counts once under a branch, whatever its keywords.
    let under = library
        .count_keywords_under(|word| vec![tree.place(word).0])
        .unwrap();
    assert_eq!(under[&Branch::Object], 2);
    assert_eq!(under[&Branch::Unsorted], 1);
    assert_eq!(
        library
            .photos_with_keywords(&stems(&["TABLE", "red"]))
            .unwrap()
            .len(),
        2
    );
    // The databases know the files as they now are.
    assert!(library.sync().unwrap().refreshed.is_empty());
}

#[test]
fn a_text_is_translated_or_the_model_that_did_not_is_told() {
    let (address, asked) = stand_in(r#"{"text_in_French": " Deux assiettes. "}"#);
    let model = Describer::new(&address, "seer:1", "French");
    assert_eq!(model.translate("Two plates.").unwrap(), "Deux assiettes.");
    let question = asked.lock().unwrap()[0].1["prompt"].to_string();
    assert!(question.contains("into French") && question.contains("Two plates."));

    // Cut short, empty, or not what was asked for.
    for says in [
        r#"{"text_in_French": "Deux ass"#,
        r#"{"text_in_French": ""}"#,
        "{}",
    ] {
        let (address, _) = stand_in(says);
        let model = Describer::new(&address, "seer:1", "French");
        assert!(model.translate("Two plates.").is_err(), "{says}");
    }
}

#[test]
fn the_text_of_a_post_is_written_from_what_is_said_of_its_photos() {
    let (address, asked) = stand_in(r#"{"text_in_French": "Le salon de la radio"}"#);
    let model = Describer::new(&address, "seer:1", "French");
    let said = ["Two trophies".to_string(), "A microphone".to_string()];
    let text = model.text_of_post(Some("Radio Show"), &said, 0.0).unwrap();
    assert_eq!(text, "Le salon de la radio");
    // Some models quote what they write; a quotation inside stays.
    for (says, kept) in [
        (r#"{"text_in_French": "\"Bravo !\""}"#, "Bravo !"),
        (
            r#"{"text_in_French": "\"Bravo\" et \"merci\""}"#,
            r#""Bravo" et "merci""#,
        ),
    ] {
        let (address, _) = stand_in(says);
        let model = Describer::new(&address, "seer:1", "French");
        assert_eq!(model.text_of_post(None, &said, 0.0).unwrap(), kept);
    }
    // The question stays short enough for the model to read it whole.
    let long = vec!["x".repeat(1000); 20];
    model.text_of_post(None, &long, 1.5).unwrap();

    let asked = asked.lock().unwrap();
    let question = |at: usize| asked[at].1["prompt"].as_str().unwrap().to_string();
    for told in ["French", "Album: Radio Show", "Two trophies A microphone"] {
        assert!(question(0).contains(told), "{told}");
    }
    assert!(!question(1).contains("Album: Radio Show"));
    // The examples are kept apart from the photos: small models copied them.
    let question_of_these = question(0);
    let (examples, these) = question_of_these
        .split_once("with nothing taken from the posts above")
        .unwrap();
    assert!(examples.contains("Album: Village fair"));
    assert!(these.contains("Album: Radio Show") && !these.contains("Village fair"));
    assert_eq!(asked[0].1["options"]["temperature"], 0.0);
    assert_eq!(asked[1].1["options"]["temperature"], 1.5);
    assert_eq!(asked[0].1["think"], false);
    assert!(question(1).len() < 5000, "{}", question(1).len());
}

#[test]
fn the_line_of_a_memory_is_left_out_when_it_is_cut_short() {
    let said = ["A pier on a lake".to_string(), "A tent".to_string()];
    let (address, asked) = stand_in(r#"{"text_in_French": "Un ponton et une tente"}"#);
    let model = Describer::new(&address, "seer:1", "French");
    let line = model.line_of_memory("Lake", "2025-07", &said).unwrap();
    assert_eq!(line.as_deref(), Some("Un ponton et une tente"));
    let question = asked.lock().unwrap()[0].1["prompt"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, of_this) = question
        .split_once("with nothing taken from the cards above")
        .unwrap();
    assert!(of_this.contains("Title: Lake\nDates: 2025-07\nPhotos: A pier on a lake A tent"));

    for says in [
        json!({ "text_in_French": "x".repeat(100) }),
        json!({ "text_in_French": "Un ponton\nUne tente" }),
    ] {
        let (address, _) = stand_in(&says.to_string());
        let model = Describer::new(&address, "seer:1", "French");
        let line = model.line_of_memory("Lake", "2025-07", &said).unwrap();
        assert_eq!(line, None, "{says}");
    }
}

#[test]
fn a_model_that_is_not_there_is_told_by_its_name() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let mut asked = BufReader::new(stream.try_clone().unwrap());
        question(&mut asked);
        let head = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        stream.write_all(head.as_bytes()).unwrap();
    });
    let told = Describer::new(&address, "away:1", "French").translate("Lunch");
    match told {
        Err(Error::Describing(why)) => assert_eq!(why, "the model “away:1” is not installed"),
        other => panic!("{other:?}"),
    }
}
