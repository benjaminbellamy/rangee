//! What an AI assistant is answered, and what is kept from it.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::path::{Path, PathBuf};

use common::{card, import_card, jpeg, jpeg_at, picture, target};
use rangee_core::albums::Change;
use rangee_core::assistant::{Allowed, Conversation, Shown, Window, proposed};
use rangee_core::folder_db::FolderDb;
use rangee_core::library_db::Library;
use rangee_core::places::{PlaceKey, PlaceName};
use rangee_core::script::carry_out;
use serde_json::{Value, json};

const PARIS: (f64, f64) = (48.884, 2.3264);
const ALL: Allowed = Allowed {
    people: true,
    places: true,
    text: true,
    pictures: true,
};

/// A drive with a photo of someone, somewhere, of a sign, and a picture.
fn drive(dir: &Path) -> PathBuf {
    let root = dir.join("drive");
    let tour = target(2026, 8, "Tour");
    let files = [
        (
            "WHO.JPG",
            jpeg_at("2026:08:14 10:00:00", PARIS.0, PARIS.1, b"who"),
        ),
        ("SIGN.JPG", jpeg("2026:08:15 10:00:00", b"sign")),
        ("RED.JPG", picture(400, 300, [200, 0, 0], 1)),
    ];
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card(&dir.join("card"), &files), &tour).album_dir;
    let change = Change {
        stars: Some(5),
        title: Some("Last concert".to_string()),
        ..Change::default()
    };
    library
        .annotate(&tour, &["WHO".to_string()], &change)
        .unwrap();
    let folder = FolderDb::open_or_create(&album).unwrap();
    folder.set_text("SIGN", &["Bakery".to_string()]).unwrap();
    drop(folder);
    library.rebuild().unwrap();
    let name = PlaceName {
        country: "France".to_string(),
        city: "Paris".to_string(),
        district: String::new(),
    };
    library
        .remember_place(PlaceKey::of(PARIS), "en", &name)
        .unwrap();
    // A face with a name, that no model is asked to find.
    rusqlite::Connection::open(root.join(".rangee/library.db"))
        .unwrap()
        .execute(NAMED_FACE, [])
        .unwrap();
    root
}

/// What a tool answers: its text, and whether it is an error.
fn ask(root: &Path, allowed: Allowed, tool: &str, given: Value) -> (Value, bool) {
    let shown = Shown {
        root,
        allowed,
        language: "en",
        window: None,
    };
    let result = result(
        Ok(shown),
        "tools/call",
        json!({"name": tool, "arguments": given}),
    );
    let wrong = result["isError"].as_bool().unwrap();
    let content = result["content"][0].clone();
    match content["text"].as_str() {
        Some(text) if !wrong => (serde_json::from_str(text).unwrap(), wrong),
        _ => (content, wrong),
    }
}

/// The whole answer to a request of the version without a handshake.
fn answer(shown: Result<Shown<'_>, String>, method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                             "io.modelcontextprotocol/clientCapabilities": {}});
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let line = Conversation::new("1.0").answer(&request.to_string(), shown);
    let line = line.unwrap();
    assert!(!line.contains('\n'));
    let answer: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        (&answer["jsonrpc"], &answer["id"]),
        (&json!("2.0"), &json!(7))
    );
    answer
}

fn result(shown: Result<Shown<'_>, String>, method: &str, params: Value) -> Value {
    let answer = answer(shown, method, params);
    assert_eq!(answer["error"], Value::Null);
    assert_eq!(answer["result"]["resultType"], "complete");
    answer["result"].clone()
}

fn found(root: &Path, allowed: Allowed, given: Value) -> Vec<String> {
    let (answer, wrong) = ask(root, allowed, "search_photos", given);
    assert!(!wrong, "{answer}");
    let photos = answer["photos"].as_array().unwrap().iter();
    let mut names: Vec<String> = photos
        .map(|photo| photo["photo"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

fn tools(allowed: Allowed) -> Vec<String> {
    let shown = Shown {
        root: Path::new("/nowhere"),
        allowed,
        language: "en",
        window: None,
    };
    let result = result(Ok(shown), "tools/list", json!({}));
    let tools = result["tools"].as_array().unwrap().iter();
    tools
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_box_left_empty_keeps_what_it_names_from_answers_and_from_searches() {
    let dir = tempfile::tempdir().unwrap();
    let root = drive(dir.path());
    let who = json!({"photo": "2026/2026-08 Tour/WHO"});
    let sign = json!({"photo": "2026/2026-08 Tour/SIGN"});

    // All of it, once allowed.
    let (told, _) = ask(&root, ALL, "photo_details", who.clone());
    assert_eq!(told["title"], "Last concert");
    assert_eq!(told["hearts"], 5);
    assert_eq!(told["people"], json!(["Lou"]));
    assert_eq!(told["place"]["city"], "Paris");
    assert!(told["position"]["latitude"].as_f64().unwrap() > 48.0);
    let (told, _) = ask(&root, ALL, "photo_details", sign.clone());
    assert_eq!(told["text_on_photo"], json!(["Bakery"]));
    for query in ["lou", "person:Lou", "place:paris"] {
        assert_eq!(
            found(&root, ALL, json!({"query": query})),
            ["2026/2026-08 Tour/WHO"],
            "{query}"
        );
    }
    assert_eq!(
        found(&root, ALL, json!({"query": "bakery"})),
        ["2026/2026-08 Tour/SIGN"]
    );

    // None of it at first.
    let none = Allowed::default();
    for photo in [&who, &sign] {
        let (told, _) = ask(&root, none, "photo_details", photo.clone());
        let told = told.to_string();
        for kept in [
            "Lou", "Paris", "48.8", "Bakery", "people", "place", "text_on",
        ] {
            assert!(!told.contains(kept), "{kept} in {told}");
        }
    }
    for query in ["lou", "bakery"] {
        assert!(found(&root, none, json!({"query": query})).is_empty());
    }
    for query in ["person:Lou", "place:Paris", "text:bakery"] {
        let (_, wrong) = ask(&root, none, "search_photos", json!({"query": query}));
        assert!(wrong, "{query}");
    }
    // Not even by a tool that is not on the list.
    let red = json!({"photo": "2026/2026-08 Tour/RED"});
    for (tool, given) in [
        ("list_people", json!({})),
        ("list_places", json!({})),
        ("see_photo", red),
    ] {
        let (why, wrong) = ask(&root, none, tool, given.clone());
        let why = why["text"].as_str().unwrap_or_default();
        assert!(
            wrong && why.contains("does not let you see"),
            "{tool}: {why}"
        );
        assert!(!ask(&root, ALL, tool, given).1, "{tool}");
    }
    let first = [
        "library_overview",
        "list_albums",
        "search_photos",
        "photo_details",
    ];
    assert_eq!(tools(none)[..4], first);
    assert_eq!((tools(none).len(), tools(ALL).len()), (5, 8));
}

#[test]
fn photos_are_found_by_folder_a_page_at_a_time_and_seen_small() {
    let dir = tempfile::tempdir().unwrap();
    let root = drive(dir.path());
    let none = Allowed::default();
    let folder = json!("2026/2026-08 Tour");
    assert_eq!(found(&root, none, json!({"folder": folder})).len(), 3);
    assert_eq!(found(&root, none, json!({"folder": "2026"})).len(), 3);
    assert!(found(&root, none, json!({"folder": "2025", "query": "stars:5"})).is_empty());
    assert_eq!(
        found(&root, none, json!({"folder": "2026", "query": "concert"})).len(),
        1
    );
    let (page, _) = ask(&root, none, "search_photos", json!({"limit": 2}));
    assert_eq!(
        (&page["total"], &page["next_offset"]),
        (&json!(3), &json!(2))
    );
    let (page, _) = ask(
        &root,
        none,
        "search_photos",
        json!({"limit": 2, "offset": 2}),
    );
    assert_eq!(page["next_offset"], Value::Null);
    let (albums, _) = ask(&root, none, "list_albums", json!({}));
    assert_eq!(albums["albums"][0]["folder"], folder);
    let (told, _) = ask(&root, none, "library_overview", json!({}));
    assert_eq!(told["photos_and_videos"], 3);

    let red = json!({"photo": "2026/2026-08 Tour/RED", "longest_side": 1});
    let (seen, wrong) = ask(&root, ALL, "see_photo", red);
    assert!(!wrong);
    assert_eq!(
        (&seen["type"], &seen["mimeType"]),
        (&json!("image"), &json!("image/jpeg"))
    );
    // Only a photo of the library is a photo.
    for name in [
        "2026/2026-08 Tour/NONE",
        "../card/DCIM/RED",
        "/etc/passwd",
        "RED",
    ] {
        assert!(
            ask(&root, ALL, "see_photo", json!({"photo": name})).1,
            "{name}"
        );
    }
}

#[test]
fn what_a_tool_does_not_know_is_refused_and_not_left_aside() {
    let dir = tempfile::tempdir().unwrap();
    let root = drive(dir.path());
    // Left aside, it would give all the photos for those of one lens.
    let given = json!({"lens": "50-140", "limit": 5});
    let (why, wrong) = ask(&root, ALL, "search_photos", given);
    assert!(wrong, "{why}");
    let why = why["text"].as_str().unwrap();
    assert!(why.contains("\"lens\""), "{why}");
    for known in ["query", "folder", "limit", "offset"] {
        assert!(why.contains(known), "{why}");
    }
    let (why, wrong) = ask(&root, ALL, "library_overview", json!({"year": 2026}));
    assert!(wrong, "{why}");
}

#[test]
fn looking_writes_nothing_and_makes_no_library_where_there_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let root = drive(dir.path());
    let database = root.join(".rangee/library.db");
    let before = std::fs::read(&database).unwrap();
    ask(&root, ALL, "search_photos", json!({}));
    assert_eq!(std::fs::read(&database).unwrap(), before);
    let library = Library::open_to_look(&root).unwrap();
    let place = PlaceKey::of((1.0, 1.0));
    assert!(
        library
            .remember_place(place, "en", &PlaceName::default())
            .is_err()
    );

    let nowhere = dir.path().join("nowhere");
    std::fs::create_dir(&nowhere).unwrap();
    assert!(ask(&nowhere, ALL, "library_overview", json!({})).1);
    assert_eq!(std::fs::read_dir(&nowhere).unwrap().count(), 0);
}

#[test]
fn both_ways_to_begin_are_understood_and_errors_are_those_of_the_protocol() {
    let off = || Err("switched off".to_string());
    // Without a handshake.
    let told = result(off(), "server/discover", json!({}));
    assert_eq!(told["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(
        (&told["ttlMs"], &told["cacheScope"]),
        (&json!(0), &json!("private"))
    );
    let call = json!({"name": "library_overview"});
    let told = result(off(), "tools/call", call);
    assert_eq!(told["content"][0]["text"], "switched off");
    let code = |method: &str, params: Value| answer(off(), method, params)["error"]["code"].clone();
    assert_eq!(code("tools/call", json!({"name": "delete_photo"})), -32602);
    assert_eq!(code("resources/list", json!({})), -32601);

    // With one.
    let mut talk = Conversation::new("1.0");
    let mut say = |line: &str| -> Option<Value> {
        let answer = talk.answer(line, off())?;
        Some(serde_json::from_str(&answer).unwrap())
    };
    let early = say(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
    assert_eq!(early["error"]["code"], -32602);
    let begun = r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    let begun = say(begun).unwrap();
    assert_eq!(begun["result"]["protocolVersion"], "2025-06-18");
    assert!(say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    let list = say(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#).unwrap();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 5);
    assert_eq!(list["result"]["resultType"], Value::Null);
    let pong = say(r#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#).unwrap();
    assert_eq!(pong["result"], json!({}));

    let wrong = say("hello").unwrap();
    assert_eq!(
        (&wrong["id"], &wrong["error"]["code"]),
        (&Value::Null, &json!(-32700))
    );
    let other = r#"{"jsonrpc":"2.0","id":5,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"1900-01-01"}}}"#;
    let other = say(other).unwrap();
    assert_eq!(other["error"]["code"], -32022);
    assert_eq!(other["error"]["data"]["supported"][0], "2026-07-28");
}

const NAMED_FACE: &str =
    "INSERT INTO faces (album_id, stem, rank, signature, person, refused, ignored)
     SELECT album_id, stem, 0, x'00', 'Lou', '', 0 FROM files WHERE stem = 'WHO'";

/// A window whose user agrees to all.
struct Agrees(PathBuf);

impl Window for Agrees {
    fn propose(&self, changes: &Value) -> Result<String, String> {
        let mut library = Library::open_or_create(&self.0).unwrap();
        let agreed = proposed(&library, changes)?;
        let never = std::sync::atomic::AtomicBool::new(false);
        let (done, result) = carry_out(&mut library, &agreed, &never, &mut |_, _| {});
        result.unwrap();
        Ok(format!("{} changed", done.photos))
    }

    fn outcome(&self, proposal: &str) -> Result<String, String> {
        Err(format!("no {proposal}"))
    }
}

#[test]
fn changes_are_only_handed_over_to_the_window_and_wrong_ones_told_before() {
    let dir = tempfile::tempdir().unwrap();
    let root = drive(dir.path());
    let window = Agrees(root.clone());
    let propose = |window: Option<&dyn Window>, changes: Value| {
        let shown = Shown {
            root: &root,
            allowed: Allowed::default(),
            language: "en",
            window,
        };
        let call = json!({"name": "propose_changes", "arguments": {"changes": changes}});
        let result = result(Ok(shown), "tools/call", call);
        let told = result["content"][0]["text"].as_str().unwrap().to_string();
        (told, result["isError"].as_bool().unwrap())
    };
    let who = "2026/2026-08 Tour/WHO";
    let all = json!([
        {"photo": who, "hearts": 3, "label": "green", "caption": "On stage",
         "add_keywords": ["music"], "album": "Best"},
        {"photo": "2026/2026-08 Tour/RED", "marked_for_the_trash": true},
    ]);
    // Not allowed: nothing is handed over, nor is the tool on the list.
    assert!(propose(None, all.clone()).1);
    assert!(!tools(ALL).contains(&"propose_changes".to_string()));

    for wrong in [
        json!([]),
        json!([{"photo": who, "hearts": 6}]),
        json!([{"photo": who, "hearts": 5}]),
        json!([{"photo": who, "label": "pink"}]),
        json!([{"photo": who, "album": "a/b"}]),
        json!([{"photo": who, "delete": true}]),
        json!([{"photo": who, "title": "a"}, {"photo": who, "title": "b"}]),
        json!([{"photo": "2026/2026-08 Tour/NONE", "title": "a"}]),
    ] {
        assert!(propose(Some(&window), wrong.clone()).1, "{wrong}");
    }

    assert_eq!(
        propose(Some(&window), all),
        ("2 changed".to_string(), false)
    );
    let best = found(&root, ALL, json!({"query": "music label:green stars:3"}));
    assert_eq!(best.len(), 1);
    assert!(best[0].contains("Best"));
    let (red, _) = ask(
        &root,
        ALL,
        "photo_details",
        json!({"photo": "2026/2026-08 Tour/RED"}),
    );
    assert_eq!(red["marked_for_the_trash"], true);
}
