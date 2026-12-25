//! What another library holds that this one lacks is told without anything
//! being written.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{card, import_card, jpeg, raf, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::folder_db::Said;
use rangee_core::identity::Identity;
use rangee_core::library_db::{AlbumTarget, Library};
use rangee_core::other_library::{Fate, OtherAlbum, look_at};
use rangee_core::sync::start_copy;

const AUGUST: &str = "2026:08:14 10:00:00";

/// A file of a card: its name and what it holds.
type File<'a> = (&'a str, Vec<u8>);

/// A drive of its own at `name`, with these files in these albums.
fn drive(dir: &Path, name: &str, albums: &[(&AlbumTarget, &[File])]) -> PathBuf {
    let root = dir.join(name);
    let mut library = Library::open_or_create(&root).unwrap();
    Identity::of(&root).unwrap();
    for (index, (album, files)) in albums.iter().enumerate() {
        let card_root = card(&dir.join(format!("{name}-card{index}")), files);
        import_card(&mut library, &card_root, album);
    }
    root
}

/// Everything a folder holds, with each file's size and time of change.
fn snapshot(root: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut found = Vec::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(dir) = left.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let metadata = entry.metadata().unwrap();
            if metadata.is_dir() {
                left.push(entry.path());
            } else {
                found.push((entry.path(), metadata.len(), metadata.modified().unwrap()));
            }
        }
    }
    found.sort();
    found
}

fn fates(album: &OtherAlbum) -> Vec<(&str, &Fate)> {
    album
        .photos
        .iter()
        .map(|photo| (photo.stem.as_str(), &photo.fate))
        .collect()
}

fn stars(stars: u8) -> Change {
    Change {
        stars: Some(stars),
        ..Change::default()
    }
}

#[test]
fn each_album_tells_its_new_photos_and_both_drives_are_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let (tour, trip) = (target(2026, 8, "Tour"), target(2026, 8, "Trip"));
    let day = AlbumTarget::Day(chrono::NaiveDate::from_ymd_opt(2026, 8, 14).unwrap());
    let main = drive(
        dir.path(),
        "main",
        &[(&tour, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let new = jpeg(AUGUST, b"two");
    let laptop = drive(
        dir.path(),
        "laptop",
        &[
            (
                &trip,
                &[("B.JPG", new.clone()), ("C.JPG", jpeg(AUGUST, b"three"))],
            ),
            (&day, &[("D.JPG", jpeg(AUGUST, b"four"))]),
        ],
    );
    let before = (snapshot(&main), snapshot(&laptop));

    let albums = look_at(&main, &laptop).unwrap();

    let told: Vec<_> = albums
        .iter()
        .map(|album| (album.name.as_deref(), album.new_photos()))
        .collect();
    assert_eq!(told, [(None, 1), (Some("Trip"), 2)]);
    assert_eq!(albums[1].photos[0].bytes, new.len() as u64);
    assert!(albums[1].brings_something());
    assert_eq!((snapshot(&main), snapshot(&laptop)), before);
}

#[test]
fn a_photo_is_known_by_its_content_whatever_its_name_and_its_album() {
    let dir = tempfile::tempdir().unwrap();
    let main = drive(
        dir.path(),
        "main",
        &[(&target(2026, 8, "Tour"), &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &target(2026, 8, "Trip"),
            &[
                ("RENAMED.JPG", jpeg(AUGUST, b"one")),
                // The name of a photo of the main drive, another content.
                ("A.JPG", jpeg(AUGUST, b"another")),
            ],
        )],
    );

    let albums = look_at(&main, &laptop).unwrap();

    let held = Fate::Held {
        folder: "2026/2026-08 Tour".to_string(),
        stem: "A".to_string(),
        lacking: Vec::new(),
        said: Vec::new(),
    };
    assert_eq!(fates(&albums[0]), [("A", &Fate::New), ("RENAMED", &held)]);
    assert_eq!(albums[0].photos[1].bytes, 0);
}

#[test]
fn the_raw_file_a_photo_lacks_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (picture, raw) = (jpeg(AUGUST, b"one"), raf(AUGUST, b"raw"));
    let main = drive(
        dir.path(),
        "main",
        &[(&target(2026, 8, "Tour"), &[("A.JPG", picture.clone())])],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &target(2026, 8, "Tour"),
            &[("A.JPG", picture), ("A.RAF", raw.clone())],
        )],
    );

    let albums = look_at(&main, &laptop).unwrap();

    let photo = &albums[0].photos[0];
    assert!(
        matches!(&photo.fate, Fate::Held { lacking, .. } if lacking == &["raw/A.RAF"]),
        "{photo:?}"
    );
    assert_eq!(photo.bytes, raw.len() as u64);
    assert_eq!(albums[0].new_photos(), 0);
    assert!(albums[0].brings_something());
}

#[test]
fn a_photo_thrown_away_here_is_not_brought_back() {
    let dir = tempfile::tempdir().unwrap();
    let tour = target(2026, 8, "Tour");
    let files = [("A.JPG", jpeg(AUGUST, b"one"))];
    let main = drive(dir.path(), "main", &[(&tour, &files)]);
    let laptop = drive(dir.path(), "laptop", &[(&tour, &files)]);
    Library::open_or_create(&main)
        .unwrap()
        .trash_photos(&tour, &["A".to_string()], "2026-08-20T10:00:00Z")
        .unwrap();

    let albums = look_at(&main, &laptop).unwrap();

    assert_eq!(fates(&albums[0]), [("A", &Fate::ThrownAway)]);
    assert!(!albums[0].brings_something());
}

#[test]
fn only_what_was_said_later_there_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let tour = target(2026, 8, "Tour");
    let files = [
        ("A.JPG", jpeg(AUGUST, b"one")),
        ("B.JPG", jpeg(AUGUST, b"two")),
    ];
    let main = drive(dir.path(), "main", &[(&tour, &files)]);
    let laptop = drive(dir.path(), "laptop", &[(&tour, &files)]);
    let say = |root: &Path, stem: &str, given: u8| {
        Library::open_or_create(root)
            .unwrap()
            .annotate(&tour, &[stem.to_string()], &stars(given))
            .unwrap();
    };
    say(&main, "A", 2);
    say(&laptop, "B", 3);
    // Times are kept to the second.
    std::thread::sleep(Duration::from_millis(1100));
    say(&laptop, "A", 5);
    say(&main, "B", 1);

    let albums = look_at(&main, &laptop).unwrap();

    let said: Vec<_> = albums[0]
        .photos
        .iter()
        .map(|photo| match &photo.fate {
            Fate::Held { said, .. } => said.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(said, [vec![Said::Annotations], vec![]]);
}

#[test]
fn two_copies_of_one_library_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let main = drive(dir.path(), "main", &[]);
    let copy = dir.path().join("copy");
    fs::create_dir(&copy).unwrap();
    start_copy(&main, &copy).unwrap();

    assert!(matches!(
        look_at(&main, &copy),
        Err(Error::SameLibrary { .. })
    ));
}
