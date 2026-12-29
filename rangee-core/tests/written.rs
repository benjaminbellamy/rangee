//! The text written on photos is read and kept in their album.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use common::{card, import_card, jpeg, target};
use rangee_core::folder_db::FolderDb;
use rangee_core::library_db::Library;
use rangee_core::search::Search;
use rangee_core::written::{erase_text, fill_text};

const AUGUST: &str = "2026:08:14 10:00:00";
/// Two lines on one sign, one that leans, and one that goes down.
const SIGNS: &[u8] = include_bytes!("written/signs.jpg");
const SAID: [&str; 4] = [
    "Café de la Gare",
    "Ouvert le dimanche",
    "寿司酒場",
    "VÉLOS À LOUER",
];

/// An album of a photo of signs and of one whose picture cannot be read.
fn album(dir: &Path) -> PathBuf {
    let card_root = card(
        &dir.join("card"),
        &[
            ("SIGNS.JPG", SIGNS.to_vec()),
            ("EMPTY.JPG", jpeg(AUGUST, b"nothing")),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Tour")).album_dir
}

fn text(album: &Path) -> Vec<(String, Vec<String>)> {
    FolderDb::open_or_create(album).unwrap().text().unwrap()
}

fn unread(album: &Path) -> Vec<String> {
    let folder = FolderDb::open_or_create(album).unwrap();
    folder.text_unread().unwrap()
}

fn signs() -> Vec<(String, Vec<String>)> {
    vec![("SIGNS".to_string(), SAID.map(str::to_string).to_vec())]
}

#[test]
fn text_is_read_once_level_leaning_or_going_down_and_can_be_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let album = album(dir.path());
    let never = AtomicBool::new(false);
    let state = || std::fs::read_to_string(album.join(".rangee/STATE")).unwrap();
    let before = state();
    let mut told = Vec::new();

    let failed = fill_text(&album, None, &never, &mut |done, total| {
        told.push((done, total));
    })
    .unwrap();

    assert_eq!(text(&album), signs());
    assert_eq!(told, [(1, 2), (2, 2)]);
    let names: Vec<&str> = failed.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["EMPTY.JPG"]);
    // The master is told to read the album again.
    assert_ne!(state(), before);

    // Neither is looked at a second time, not even the one without a picture.
    assert!(unread(&album).is_empty());
    fill_text(&album, None, &never, &mut |_, _| panic!("read again")).unwrap();

    erase_text(&album, Some(&["signs".to_string()])).unwrap();
    assert!(text(&album).is_empty());
    assert_eq!(unread(&album), ["SIGNS"]);
}

#[test]
fn only_the_photos_named_are_read_and_none_once_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let album = album(dir.path());

    fill_text(&album, None, &AtomicBool::new(true), &mut |_, _| {}).unwrap();
    assert_eq!(unread(&album), ["EMPTY", "SIGNS"]);

    let named = ["EMPTY".to_string()];
    let never = AtomicBool::new(false);
    fill_text(&album, Some(&named), &never, &mut |_, _| {}).unwrap();
    assert_eq!(unread(&album), ["SIGNS"]);
}

#[test]
fn an_album_of_before_text_was_read_keeps_what_it_holds_and_waits_to_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let album = album(dir.path());
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("DROP TABLE written; PRAGMA user_version = 24;")
        .unwrap();

    assert_eq!(unread(&album), ["EMPTY", "SIGNS"]);
    assert!(text(&album).is_empty());
}

#[test]
fn a_photo_that_leaves_the_album_takes_its_text_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let album = album(dir.path());
    let mut folder = FolderDb::open_or_create(&album).unwrap();
    folder.set_text("SIGNS", &["Café".to_string()]).unwrap();

    folder.remove_photo("SIGNS").unwrap();

    assert!(folder.text().unwrap().is_empty());
}

#[test]
fn photos_are_found_by_what_is_written_on_them() {
    let dir = tempfile::tempdir().unwrap();
    let album = album(dir.path());
    let folder = FolderDb::open_or_create(&album).unwrap();
    folder.set_text("SIGNS", &SAID.map(str::to_string)).unwrap();
    folder.write_manifest_and_state().unwrap();
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    library.sync().unwrap();
    let found = |library: &Library, typed: &str| -> Vec<String> {
        let search = Search::parse(typed).unwrap();
        let photos = library.photos_matching(&search).unwrap();
        photos.into_iter().map(|photo| photo.stem).collect()
    };

    for typed in ["text:velos", "gare", "\"cafe de la gare\"", "text:寿司"] {
        assert_eq!(found(&library, typed), ["SIGNS"], "{typed}");
    }
    for typed in ["text:signs", "gare text:tram"] {
        assert!(found(&library, typed).is_empty(), "{typed}");
    }
    let path = &library.album_paths().unwrap()[0];
    assert_eq!(library.text_of(path, "signs").unwrap(), SAID);
    assert!(library.text_of(path, "EMPTY").unwrap().is_empty());

    // Once erased from the album, it is no longer found.
    erase_text(&album, None).unwrap();
    library.sync().unwrap();
    assert!(found(&library, "gare").is_empty());
}

#[test]
fn a_library_of_before_text_was_read_keeps_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    album(dir.path());
    let root = dir.path().join("drive");
    rusqlite::Connection::open(root.join(".rangee/library.db"))
        .unwrap()
        .execute_batch("DROP TABLE written; PRAGMA user_version = 24;")
        .unwrap();

    let library = Library::open_or_create(&root).unwrap();

    let nothing = Search::parse("text:gare").unwrap();
    assert!(library.photos_matching(&nothing).unwrap().is_empty());
    assert_eq!(library.photos_newest_first().unwrap().len(), 2);
}
