//! What another library holds that this one lacks is told without anything
//! being written, then brought with all that goes with it.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use common::{card, import_card, jpeg, raf, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::describe::Described;
use rangee_core::faces::ClearFace;
use rangee_core::folder_db::{FolderDb, PositionOrigin, Said, SaidOfFace};
use rangee_core::identity::Identity;
use rangee_core::import::ImportEvent;
use rangee_core::keyword_tree::{self, Branch};
use rangee_core::library_db::{AlbumTarget, Library};
use rangee_core::other_library::{
    Brought, Emptying, Fate, OtherAlbum, Stays, bring, count_brought, empty_brought, look_at,
    look_at_trashes, move_here, trash_brought,
};
use rangee_core::scan::scan_card;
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
    // One of its albums was last written by an earlier rangée.
    rusqlite::Connection::open(laptop.join("2026/2026-08 Trip/.rangee/folder.db"))
        .unwrap()
        .execute_batch(
            "ALTER TABLE measures DROP COLUMN grain;
             ALTER TABLE measures DROP COLUMN leans;
             PRAGMA user_version = 19;",
        )
        .unwrap();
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
        beside: Vec::new(),
        differing: Vec::new(),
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

fn named(name: &str) -> Vec<Option<String>> {
    vec![Some(name.to_string())]
}

fn bring_all(main: &Path, laptop: &Path) -> Brought {
    let names: Vec<_> = look_at(main, laptop)
        .unwrap()
        .into_iter()
        .map(|album| album.name)
        .collect();
    let mut library = Library::open_or_create(main).unwrap();
    bring(
        &mut library,
        laptop,
        &names,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap()
}

/// The names of the files the database of a folder lists.
fn listed(root: &Path, folder: &str) -> Vec<String> {
    FolderDb::open_read_only(&root.join(folder))
        .unwrap()
        .files()
        .unwrap()
        .into_iter()
        .map(|file| file.name)
        .collect()
}

fn stars_of(root: &Path, folder: &str, stem: &str) -> u8 {
    FolderDb::open_read_only(&root.join(folder))
        .unwrap()
        .annotations_of(stem)
        .unwrap()
        .stars
}

#[test]
fn photos_come_with_what_is_said_and_known_and_the_other_drive_is_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(&trip, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let folder = trip.relative_path();
    Library::open_or_create(&laptop)
        .unwrap()
        .annotate(&trip, &["A".to_string()], &stars(4))
        .unwrap();
    let wrote = Described {
        model: "seer".to_string(),
        title: None,
        caption: "A beach".to_string(),
        keywords: vec!["beach".to_string()],
    };
    let db = FolderDb::open_or_create(&laptop.join(&folder)).unwrap();
    db.set_described("A", &wrote).unwrap();
    db.write_manifest_and_state().unwrap();
    drop(db);
    let before = snapshot(&laptop);

    let brought = bring_all(&main, &laptop);

    assert_eq!(brought.photos, 1);
    assert!(brought.failed.is_empty(), "{brought:?}");
    assert_eq!(
        fs::read(main.join(&folder).join("A.JPG")).unwrap(),
        jpeg(AUGUST, b"one")
    );
    assert_eq!(stars_of(&main, &folder, "A"), 4);
    assert_eq!(
        FolderDb::open_read_only(&main.join(&folder))
            .unwrap()
            .described_of("A")
            .unwrap(),
        Some(wrote)
    );
    assert_eq!(snapshot(&laptop), before);
    assert!(!look_at(&main, &laptop).unwrap()[0].brings_something());
}

#[test]
fn an_album_of_the_same_name_is_one_album_and_grows() {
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
            &target(2026, 9, "tour"),
            &[("A.JPG", jpeg("2026:09:02 10:00:00", b"two"))],
        )],
    );

    let brought = bring_all(&main, &laptop);

    assert!(brought.failed.is_empty(), "{brought:?}");
    assert_eq!(listed(&main, "2026/Tour/2026-08/2026-08-14"), ["A.JPG"]);
    assert_eq!(listed(&main, "2026/Tour/2026-09/2026-09-02"), ["A.JPG"]);
}

#[test]
fn a_photo_whose_name_is_taken_is_numbered_with_all_that_is_about_it() {
    let dir = tempfile::tempdir().unwrap();
    let tour = target(2026, 8, "Tour");
    let folder = tour.relative_path();
    let main = drive(
        dir.path(),
        "main",
        &[(&tour, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &tour,
            &[
                ("A.JPG", jpeg(AUGUST, b"two")),
                ("A.RAF", raf(AUGUST, b"raw")),
            ],
        )],
    );
    let there = laptop.join(&folder);
    fs::write(there.join("raw/A.RAF.xmp"), b"edits").unwrap();
    fs::create_dir(there.join("darktable_exported")).unwrap();
    fs::write(there.join("darktable_exported/A_01.jpg"), b"copy").unwrap();
    Library::open_or_create(&laptop)
        .unwrap()
        .annotate(&tour, &["A".to_string()], &stars(5))
        .unwrap();

    let brought = bring_all(&main, &laptop);

    assert_eq!(brought.photos, 1);
    assert!(brought.failed.is_empty(), "{brought:?}");
    assert_eq!(listed(&main, &folder), ["A-2.JPG", "A.JPG", "raw/A-2.RAF"]);
    let here = main.join(&folder);
    assert_eq!(fs::read(here.join("raw/A-2.RAF.xmp")).unwrap(), b"edits");
    assert_eq!(
        fs::read(here.join("darktable_exported/A-2_01.jpg")).unwrap(),
        b"copy"
    );
    assert_eq!(stars_of(&main, &folder, "A-2"), 5);
    assert_eq!(stars_of(&main, &folder, "A"), 0);
}

#[test]
fn a_photo_held_elsewhere_takes_its_raw_file_and_the_latest_stars() {
    let dir = tempfile::tempdir().unwrap();
    let (tour, trip) = (target(2026, 8, "Tour"), target(2026, 8, "Trip"));
    let main = drive(
        dir.path(),
        "main",
        &[(
            &tour,
            &[
                ("X.JPG", jpeg(AUGUST, b"one")),
                ("Y.JPG", jpeg(AUGUST, b"two")),
                // Of the name the photo has there, and another photo.
                ("A.JPG", jpeg(AUGUST, b"other")),
            ],
        )],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"one")),
                ("A.RAF", raf(AUGUST, b"raw")),
                ("B.JPG", jpeg(AUGUST, b"two")),
            ],
        )],
    );
    let say = |root: &Path, album: &AlbumTarget, stem: &str, given: u8| {
        Library::open_or_create(root)
            .unwrap()
            .annotate(album, &[stem.to_string()], &stars(given))
            .unwrap();
    };
    say(&main, &tour, "X", 1);
    say(&laptop, &trip, "B", 2);
    // Times are kept to the second.
    std::thread::sleep(Duration::from_millis(1100));
    say(&laptop, &trip, "A", 4);
    say(&main, &tour, "Y", 5);

    let brought = bring_all(&main, &laptop);

    assert_eq!(brought.photos, 0);
    assert!(brought.failed.is_empty(), "{brought:?}");
    let folder = tour.relative_path();
    assert_eq!(
        listed(&main, &folder),
        ["A.JPG", "raw/X.RAF", "X.JPG", "Y.JPG"]
    );
    let given = ["X", "Y", "A"].map(|stem| stars_of(&main, &folder, stem));
    assert_eq!(given, [4, 5, 0]);
    assert!(!main.join(trip.relative_path()).exists());
}

#[test]
fn one_photo_in_two_albums_there_is_brought_once_with_the_latest_stars() {
    let dir = tempfile::tempdir().unwrap();
    let (tour, trip) = (target(2026, 8, "Tour"), target(2026, 8, "Trip"));
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[
            (&tour, &[("A.JPG", jpeg(AUGUST, b"one"))]),
            (&trip, &[("Z.JPG", jpeg(AUGUST, b"another"))]),
        ],
    );
    // An import would not take it twice: another drive may hold it so.
    let copy = laptop.join(trip.relative_path());
    fs::copy(
        laptop.join(tour.relative_path()).join("A.JPG"),
        copy.join("B.JPG"),
    )
    .unwrap();
    let record = FolderDb::open_read_only(&laptop.join(tour.relative_path()))
        .unwrap()
        .files()
        .unwrap()
        .remove(0);
    let mut db = FolderDb::open_or_create(&copy).unwrap();
    db.insert_file(&rangee_core::folder_db::FileRecord {
        name: "B.JPG".to_string(),
        stem: "B".to_string(),
        ..record
    })
    .unwrap();
    db.write_manifest_and_state().unwrap();
    drop(db);
    let mut library = Library::open_or_create(&laptop).unwrap();
    library
        .annotate(&tour, &["A".to_string()], &stars(2))
        .unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    library
        .annotate(&trip, &["B".to_string()], &stars(5))
        .unwrap();
    drop(library);

    let brought = bring_all(&main, &laptop);

    assert_eq!(brought.photos, 2, "{brought:?}");
    assert_eq!(listed(&main, &tour.relative_path()), ["A.JPG"]);
    assert_eq!(listed(&main, &trip.relative_path()), ["Z.JPG"]);
    assert_eq!(stars_of(&main, &tour.relative_path(), "A"), 5);
}

#[test]
fn only_the_albums_asked_for_come_and_nothing_thrown_away_does() {
    let dir = tempfile::tempdir().unwrap();
    let (tour, trip) = (target(2026, 8, "Tour"), target(2026, 8, "Trip"));
    let thrown = [("A.JPG", jpeg(AUGUST, b"one"))];
    let main = drive(dir.path(), "main", &[(&tour, &thrown)]);
    Library::open_or_create(&main)
        .unwrap()
        .trash_photos(&tour, &["A".to_string()], "2026-08-20T10:00:00Z")
        .unwrap();
    let laptop = drive(
        dir.path(),
        "laptop",
        &[
            (&tour, &thrown),
            (&trip, &[("B.JPG", jpeg(AUGUST, b"two"))]),
        ],
    );
    let mut library = Library::open_or_create(&main).unwrap();

    let brought = bring(
        &mut library,
        &laptop,
        &named("Tour"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(brought.photos, 0);
    assert!(listed(&main, &tour.relative_path()).is_empty());
    assert!(!main.join(trip.relative_path()).exists());
    // In a trash is not held: it stays there too.
    assert_eq!(count_brought(&main, &laptop, &named("Tour")).unwrap(), 0);
}

#[test]
fn stopped_on_the_way_it_goes_on_the_next_time() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"one")),
                ("B.JPG", jpeg(AUGUST, b"two")),
            ],
        )],
    );
    Library::open_or_create(&laptop)
        .unwrap()
        .annotate(&trip, &["A".to_string(), "B".to_string()], &stars(3))
        .unwrap();
    let cancel = AtomicBool::new(false);
    let stopped = bring(
        &mut Library::open_or_create(&main).unwrap(),
        &laptop,
        &named("Trip"),
        &cancel,
        &mut |event| {
            if matches!(event, ImportEvent::FileStarted { index: 1, .. }) {
                cancel.store(true, Ordering::Relaxed);
            }
        },
    )
    .unwrap();
    assert!(stopped.stopped);
    assert_eq!(count_brought(&main, &laptop, &named("Trip")).unwrap(), 0);

    let brought = bring_all(&main, &laptop);

    assert!(!brought.stopped);
    let folder = trip.relative_path();
    assert_eq!(listed(&main, &folder), ["A.JPG", "B.JPG"]);
    let given = ["A", "B"].map(|stem| stars_of(&main, &folder, stem));
    assert_eq!(given, [3, 3]);
}

#[test]
fn only_what_is_wholly_here_goes_to_the_trash_there() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"one")),
                ("B.JPG", jpeg(AUGUST, b"two")),
                ("C.JPG", jpeg(AUGUST, b"three")),
                ("D.JPG", jpeg(AUGUST, b"four")),
            ],
        )],
    );
    let there = laptop.join(&folder);
    fs::write(there.join("B.JPG.xmp"), b"first edits").unwrap();
    // Damaged since it was taken in, the size kept.
    let mut damaged = fs::read(there.join("C.JPG")).unwrap();
    *damaged.last_mut().unwrap() ^= 0xff;
    fs::write(there.join("C.JPG"), damaged).unwrap();
    let brought = bring_all(&main, &laptop);
    let told: Vec<_> = brought
        .failed
        .iter()
        .map(|(place, _)| place.ends_with("C.JPG"))
        .collect();
    assert_eq!(told, [true], "{brought:?}");
    // A damaged photo does not pass for a good one here.
    assert_eq!(listed(&main, &folder), ["A.JPG", "B.JPG", "D.JPG"]);
    assert!(!main.join(&folder).join("C.JPG").exists());
    // Edited again there, and lost here by hand.
    fs::write(there.join("B.JPG.xmp"), b"later edits").unwrap();
    fs::remove_file(main.join(&folder).join("D.JPG")).unwrap();

    assert_eq!(count_brought(&main, &laptop, &named("Trip")).unwrap(), 1);
    let moved = trash_brought(&main, &laptop, &named("Trip"), "2026-08-20T10:00:00Z").unwrap();

    assert_eq!(moved, 1);
    assert_eq!(listed(&laptop, &folder), ["B.JPG", "C.JPG", "D.JPG"]);
    let trashed = FolderDb::open_read_only(&there).unwrap().trashed().unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].record.name, "A.JPG");
    // What was here first is not written over.
    assert_eq!(
        fs::read(main.join(&folder).join("B.JPG.xmp")).unwrap(),
        b"first edits"
    );
}

#[test]
fn a_numbered_photo_takes_the_names_the_place_and_the_mark_it_was_given() {
    let dir = tempfile::tempdir().unwrap();
    let tour = target(2026, 8, "Tour");
    let folder = tour.relative_path();
    let main = drive(
        dir.path(),
        "main",
        &[(&tour, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(&tour, &[("A.JPG", jpeg(AUGUST, b"two"))])],
    );
    let mut db = FolderDb::open_or_create(&laptop.join(&folder)).unwrap();
    let face = ClearFace {
        x: 0.5,
        y: 0.5,
        width: 0.2,
        signature: [0.25; 128],
        picture: b"face".to_vec(),
    };
    db.set_faces("A", &[face]).unwrap();
    db.say_of_face("A", 0, &SaidOfFace::Is("Ann".to_string()))
        .unwrap();
    db.set_position("A", Some((48.5, 2.5)), PositionOrigin::ByHand)
        .unwrap();
    db.set_marked(&["A".to_string()], true).unwrap();
    db.write_manifest_and_state().unwrap();
    drop(db);
    keyword_tree::change(&laptop, |tree| tree.put("beach", Branch::Setting, "", true)).unwrap();
    let before = snapshot(&laptop);

    let brought = bring_all(&main, &laptop);

    assert!(brought.failed.is_empty(), "{brought:?}");
    let db = FolderDb::open_read_only(&main.join(&folder)).unwrap();
    let faces = db.faces().unwrap();
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].0, "A-2");
    assert_eq!(faces[0].1[0].person, "Ann");
    let files = db.files().unwrap();
    let told: Vec<_> = files
        .iter()
        .map(|file| (file.stem.as_str(), file.position, file.marked))
        .collect();
    assert_eq!(told, [("A-2", Some((48.5, 2.5)), true), ("A", None, false)]);
    assert_eq!(
        keyword_tree::read(&main).unwrap().place("beach").0,
        Branch::Setting
    );
    assert_eq!(snapshot(&laptop), before);
}

#[test]
fn a_photo_brought_home_still_looks_imported_once_the_laptop_is_emptied() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"one")),
                ("A.RAF", raf(AUGUST, b"one raw")),
                ("B.JPG", jpeg(AUGUST, b"two")),
            ],
        )],
    );
    bring_all(&main, &laptop);
    // Lost on the main drive since: this one is not safe there.
    fs::remove_file(main.join(&folder).join("B.JPG")).unwrap();
    trash_brought(&main, &laptop, &named("Trip"), "2026-08-20T10:00:00Z").unwrap();
    let mut library = Library::open_or_create(&laptop).unwrap();
    library
        .trash_photos(&trip, &["B".to_string()], "2026-08-20T11:00:00Z")
        .unwrap();
    library.empty_trash(&trip).unwrap();
    library.rebuild().unwrap();
    drop(library);

    let library = Library::open_or_create(&laptop).unwrap();
    let on_card = scan_card(&dir.path().join("laptop-card0")).unwrap();
    let known: Vec<_> = on_card
        .iter()
        .map(|file| {
            let imported = library.imported(file).unwrap();
            (file.name.as_str(), imported.map(|(_, folder)| folder))
        })
        .collect();
    assert_eq!(
        known,
        [
            ("A.JPG", Some(trip.clone())),
            ("A.RAF", Some(trip)),
            ("B.JPG", None),
        ]
    );
    // Another photo that took the same name is a new one.
    let next = card(
        &dir.path().join("next"),
        &[("A.JPG", jpeg("2026:09:01 10:00:00", b"six"))],
    );
    // Written weeks later, as the two cards of this test are not.
    fs::File::options()
        .write(true)
        .open(common::on_card(&next, "A.JPG"))
        .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(1_500_000)))
        .unwrap();
    let next = scan_card(&next).unwrap();
    assert!(!library.looks_imported(&next[0]).unwrap());
}

/// A main drive, and a laptop whose album "Trip" was brought to it, then
/// moved to the trash there.
fn brought_and_trashed(dir: &Path, files: &[File]) -> (PathBuf, PathBuf, AlbumTarget) {
    let trip = target(2026, 8, "Trip");
    let main = drive(dir, "main", &[]);
    let laptop = drive(dir, "laptop", &[(&trip, files)]);
    bring_all(&main, &laptop);
    trash_brought(&main, &laptop, &named("Trip"), "2026-08-20T10:00:00Z").unwrap();
    (main, laptop, trip)
}

fn empty_with(main: &Path, laptop: &Path, thrown_away: bool) -> Emptying {
    let cancel = AtomicBool::new(false);
    let when = "2026-08-21T10:00:00Z";
    empty_brought(main, laptop, thrown_away, when, &cancel, &mut |_| {}).unwrap()
}

fn empty(main: &Path, laptop: &Path) -> Emptying {
    empty_with(main, laptop, false)
}

/// The visible files in the trash of a folder.
fn in_trash(root: &Path, folder: &str) -> Vec<String> {
    let db = FolderDb::open_read_only(&root.join(folder)).unwrap();
    db.trashed()
        .unwrap()
        .into_iter()
        .map(|file| file.record.name)
        .collect()
}

fn why(emptying: &Emptying) -> Vec<(&str, Stays)> {
    emptying
        .staying
        .iter()
        .map(|photo| (photo.stem.as_str(), photo.why))
        .collect()
}

#[test]
fn a_laptop_whose_photos_are_all_home_is_emptied() {
    let dir = tempfile::tempdir().unwrap();
    let (main, laptop, trip) = brought_and_trashed(
        dir.path(),
        &[
            ("A.JPG", jpeg(AUGUST, b"one")),
            ("A.RAF", raf(AUGUST, b"one raw")),
            ("B.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let folder = trip.relative_path();
    let before = snapshot(&main);
    let laptop_before = snapshot(&laptop);

    let found = look_at_trashes(&main, &laptop).unwrap();
    assert_eq!(snapshot(&laptop), laptop_before);
    assert_eq!((found.photos, found.staying.len()), (2, 0));

    let done = empty(&main, &laptop);
    assert_eq!((done.photos, done.bytes), (2, found.bytes));
    assert!(done.staying.is_empty() && !done.stopped);
    // Nothing left of the album but its small databases, in the trash.
    assert!(!laptop.join(&folder).exists());
    let left: Vec<_> = snapshot(&laptop)
        .into_iter()
        .filter(|(path, ..)| {
            path.extension()
                .is_some_and(|extension| extension == "JPG" || extension == "RAF")
        })
        .collect();
    assert_eq!(left, []);
    // The main drive was only read.
    assert_eq!(snapshot(&main), before);
    // The card of the trip still holds nothing new.
    let library = Library::open_or_create(&laptop).unwrap();
    for file in scan_card(&dir.path().join("laptop-card0")).unwrap() {
        assert!(library.looks_imported(&file).unwrap(), "{}", file.name);
    }
}

#[test]
fn a_photo_that_is_not_safe_on_the_main_drive_stays_in_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let (main, laptop, _) = brought_and_trashed(
        dir.path(),
        &[
            ("A.JPG", jpeg(AUGUST, b"one")),
            ("B.JPG", jpeg(AUGUST, b"two")),
            ("C.JPG", jpeg(AUGUST, b"three")),
            ("D.JPG", jpeg(AUGUST, b"four")),
            ("E.JPG", jpeg(AUGUST, b"five")),
        ],
    );
    // Thrown away on the trip, never brought.
    let mut library = Library::open_or_create(&laptop).unwrap();
    let card_root = card(&dir.path().join("more"), &[("F.JPG", jpeg(AUGUST, b"six"))]);
    import_card(&mut library, &card_root, &trip);
    let when = "2026-08-20T11:00:00Z";
    library
        .trash_photos(&trip, &["F".to_string()], when)
        .unwrap();
    drop(library);
    let home = main.join(&folder);
    // Damaged at home, the size kept.
    let mut damaged = fs::read(home.join("B.JPG")).unwrap();
    *damaged.last_mut().unwrap() ^= 0xff;
    fs::write(home.join("B.JPG"), damaged).unwrap();
    // Lost at home without rangée knowing.
    fs::remove_file(home.join("C.JPG")).unwrap();
    // Thrown away at home.
    Library::open_or_create(&main)
        .unwrap()
        .trash_photos(&trip, &["D".to_string()], when)
        .unwrap();
    // Edited on the laptop, which the main drive knows nothing of.
    let trash = laptop.join(&folder).join(".rangee/trash");
    fs::write(trash.join("E.JPG.xmp"), b"edits").unwrap();

    let done = empty(&main, &laptop);

    assert_eq!(done.photos, 1);
    let mut stays = why(&done);
    stays.sort_by_key(|(stem, _)| *stem);
    assert_eq!(
        stays,
        [
            ("B", Stays::DamagedHere),
            ("C", Stays::DamagedHere),
            ("D", Stays::ThrownAway),
            ("E", Stays::MoreThere),
            ("F", Stays::ThrownAway),
        ]
    );
    let left = ["B.JPG", "C.JPG", "D.JPG", "E.JPG", "F.JPG"];
    assert_eq!(in_trash(&laptop, &folder), left);
    assert!(left.iter().all(|name| trash.join(name).is_file()));
    assert!(!trash.join("A.JPG").exists());
    // What stays can still be put back, with the album it is in.
    let mut library = Library::open_or_create(&laptop).unwrap();
    let back = library
        .restore_photos(&trip, &["B".to_string(), "F".to_string()])
        .unwrap();
    assert_eq!(back.moved, 2);
}

#[test]
fn a_raw_file_lost_at_home_keeps_its_whole_photo_on_the_laptop() {
    let dir = tempfile::tempdir().unwrap();
    let (main, laptop, trip) = brought_and_trashed(
        dir.path(),
        &[
            ("A.JPG", jpeg(AUGUST, b"one")),
            ("A.RAF", raf(AUGUST, b"one raw")),
        ],
    );
    let folder = trip.relative_path();
    fs::remove_file(main.join(&folder).join("raw/A.RAF")).unwrap();

    let done = empty(&main, &laptop);

    assert_eq!((done.photos, done.bytes), (0, 0));
    assert_eq!(why(&done), [("A", Stays::DamagedHere)]);
    assert_eq!(in_trash(&laptop, &folder), ["A.JPG", "raw/A.RAF"]);
}

#[test]
fn edits_made_at_home_since_do_not_keep_a_photo_on_the_laptop() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(&trip, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    fs::write(laptop.join(&folder).join("A.JPG.xmp"), b"of the trip").unwrap();
    bring_all(&main, &laptop);
    trash_brought(&main, &laptop, &named("Trip"), "2026-08-20T10:00:00Z").unwrap();
    let ours = main.join(&folder).join("A.JPG.xmp");
    fs::write(&ours, b"of home").unwrap();
    let edited = |after: i64| {
        let now = SystemTime::now();
        let hour = Duration::from_secs(3600);
        fs::File::options()
            .write(true)
            .open(&ours)
            .and_then(|file| file.set_modified(if after > 0 { now + hour } else { now - hour }))
            .unwrap();
    };

    // The laptop has the later edits: they are not lost.
    edited(-1);
    assert_eq!(why(&empty(&main, &laptop)), [("A", Stays::MoreThere)]);
    edited(1);
    assert_eq!(empty(&main, &laptop).photos, 1);
    assert_eq!(fs::read(&ours).unwrap(), b"of home");
}

#[test]
fn photos_out_of_the_trash_are_never_deleted_and_stopping_deletes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let main = drive(dir.path(), "main", &[]);
    let files = [
        ("A.JPG", jpeg(AUGUST, b"one")),
        ("B.JPG", jpeg(AUGUST, b"two")),
    ];
    let laptop = drive(dir.path(), "laptop", &[(&trip, &files)]);
    bring_all(&main, &laptop);
    assert_eq!(empty(&main, &laptop), Emptying::default());
    assert_eq!(listed(&laptop, &folder), ["A.JPG", "B.JPG"]);

    Library::open_or_create(&laptop)
        .unwrap()
        .trash_photos(&trip, &["A".to_string()], "2026-08-20T10:00:00Z")
        .unwrap();
    let cancel = AtomicBool::new(true);
    let when = "2026-08-21T10:00:00Z";
    let stopped = empty_brought(&main, &laptop, true, when, &cancel, &mut |_| {}).unwrap();
    assert!(stopped.stopped);
    assert_eq!(in_trash(&laptop, &folder), ["A.JPG"]);

    // The album still has a photo: it stays, with it.
    assert_eq!(empty(&main, &laptop).photos, 1);
    assert_eq!(listed(&laptop, &folder), ["B.JPG"]);
    // Moved to the trash by hand, it is remembered all the same.
    let library = Library::open_or_create(&laptop).unwrap();
    for file in scan_card(&dir.path().join("laptop-card0")).unwrap() {
        assert!(library.looks_imported(&file).unwrap(), "{}", file.name);
    }
}

#[test]
fn photos_thrown_away_are_deleted_when_asked_and_not_offered_again() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let folder = trip.relative_path();
    let main = drive(dir.path(), "main", &[]);
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"one")),
                ("B.JPG", jpeg(AUGUST, b"two")),
                ("C.JPG", jpeg(AUGUST, b"three")),
            ],
        )],
    );
    // Thrown away on the trip, before the others are brought.
    let when = "2026-08-20T10:00:00Z";
    Library::open_or_create(&laptop)
        .unwrap()
        .trash_photos(&trip, &["A".to_string()], when)
        .unwrap();
    bring_all(&main, &laptop);
    trash_brought(&main, &laptop, &named("Trip"), when).unwrap();
    // The main drive lost all it knew of one that was brought.
    fs::remove_file(main.join(&folder).join("B.JPG")).unwrap();
    let mut db = FolderDb::open_or_create(&main.join(&folder)).unwrap();
    db.remove_photo("B").unwrap();
    drop(db);

    let found = look_at_trashes(&main, &laptop).unwrap();
    let told = [("A", Stays::ThrownAway), ("B", Stays::MissingHere)];
    assert_eq!((found.photos, why(&found)), (1, told.to_vec()));

    let done = empty_with(&main, &laptop, true);

    // The one that was brought is not one that was thrown away.
    assert_eq!((done.photos, why(&done)), (2, vec![told[1]]));
    assert_eq!(in_trash(&laptop, &folder), ["B.JPG"]);
    let library = Library::open_or_create(&laptop).unwrap();
    for file in scan_card(&dir.path().join("laptop-card0")).unwrap() {
        assert!(library.looks_imported(&file).unwrap(), "{}", file.name);
    }
}

#[test]
fn two_albums_of_one_name_are_told_apart_until_they_are_merged() {
    let dir = tempfile::tempdir().unwrap();
    let family = target(2026, 8, "Family");
    let main = drive(
        dir.path(),
        "main",
        &[(&family, &[("A.JPG", jpeg(AUGUST, b"one"))])],
    );
    let laptop = drive(
        dir.path(),
        "laptop",
        &[
            (
                &target(2026, 8, "family"),
                &[("B.JPG", jpeg(AUGUST, b"two"))],
            ),
            (
                &target(2026, 8, "Lake"),
                &[("C.JPG", jpeg(AUGUST, b"three"))],
            ),
        ],
    );
    let others = |here: &Path, there: &Path| -> Vec<Option<String>> {
        let albums = look_at(here, there).unwrap().into_iter();
        albums
            .filter(|album| album.is_another)
            .map(|album| album.name)
            .collect()
    };
    assert_eq!(others(&main, &laptop), named("family"));

    bring_all(&main, &laptop);

    assert!(others(&main, &laptop).is_empty());
    let folder = family.relative_path();
    assert_eq!(listed(&main, &folder), ["A.JPG", "B.JPG"]);
    // The photos the other one lacks go there the same way.
    let mut there = Library::open_or_create(&laptop).unwrap();
    let never = AtomicBool::new(false);
    bring(&mut there, &main, &named("Family"), &never, &mut |_| {}).unwrap();
    assert_eq!(listed(&laptop, "2026/2026-08 family"), ["A.JPG", "B.JPG"]);
    drop(there);

    // Its photos gone to the trash, then new ones taken: the album goes on.
    let names = named("family");
    assert_eq!(
        trash_brought(&main, &laptop, &names, "2026-08-20T10:00:00Z").unwrap(),
        2
    );
    let mut there = Library::open_or_create(&laptop).unwrap();
    let more = card(
        &dir.path().join("more"),
        &[("D.JPG", jpeg(AUGUST, b"four"))],
    );
    import_card(&mut there, &more, &target(2026, 8, "family"));
    drop(there);
    assert!(others(&main, &laptop).is_empty());
}

/// Moves photos of the drive at `there` to the album `to` of the one at
/// `here`. Returns how many moved, and the names of those that stay.
fn moved_here(
    here: &Path,
    there: &Path,
    by_folder: &[(&str, &[&str])],
    to: &str,
) -> (usize, Vec<String>) {
    let mut library = Library::open_or_create(here).unwrap();
    let by_folder: Vec<(String, Vec<String>)> = by_folder
        .iter()
        .map(|(folder, stems)| {
            let stems = stems.iter().map(|stem| stem.to_string());
            (folder.to_string(), stems.collect())
        })
        .collect();
    let never = AtomicBool::new(false);
    let done = move_here(&mut library, there, &by_folder, to, &never, &mut |_| {}).unwrap();
    assert_eq!(done.brought.failed, []);
    (done.moved, done.kept)
}

#[test]
fn photos_moved_to_an_album_of_another_drive_leave_theirs() {
    let dir = tempfile::tempdir().unwrap();
    let (trip, best) = (target(2026, 8, "Trip"), target(2026, 8, "Best"));
    let laptop = drive(
        dir.path(),
        "laptop",
        &[(
            &trip,
            &[
                ("A.JPG", jpeg(AUGUST, b"a")),
                ("A.RAF", raf(AUGUST, b"raw a")),
                ("B.JPG", jpeg(AUGUST, b"b")),
            ],
        )],
    );
    // The name is taken there by another photo.
    let main = drive(
        dir.path(),
        "main",
        &[(&best, &[("A.JPG", jpeg(AUGUST, b"another"))])],
    );
    let from = trip.relative_path();
    Library::open_or_create(&laptop)
        .unwrap()
        .annotate(&trip, &["A".to_string()], &stars(4))
        .unwrap();

    let moved = moved_here(&main, &laptop, &[(&from, &["A"])], "Best");
    assert_eq!(moved, (1, Vec::new()));
    let to = best.relative_path();
    let held = listed(&main, &to);
    assert!(held.contains(&"A-2.JPG".to_string()), "{held:?}");
    assert_eq!(stars_of(&main, &to, "A-2"), 4);
    // Nothing else of the album came, and all can be put back.
    assert_eq!(held.iter().filter(|name| name.ends_with(".JPG")).count(), 2);
    assert_eq!(in_trash(&laptop, &from), ["A.JPG", "raw/A.RAF"]);
    assert!(listed(&laptop, &from).contains(&"B.JPG".to_string()));
}

#[test]
fn a_photo_another_album_there_holds_stays_where_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let (trip, best) = (target(2026, 8, "Trip"), target(2026, 8, "Best"));
    let files = [("A.JPG", jpeg(AUGUST, b"a"))];
    let laptop = drive(dir.path(), "laptop", &[(&trip, &files)]);
    let main = drive(dir.path(), "main", &[(&best, &files)]);
    let from = trip.relative_path();
    let moved = moved_here(&main, &laptop, &[(&from, &["A"])], "Family");
    assert_eq!(moved, (0, vec!["A".to_string()]));
    assert_eq!(in_trash(&laptop, &from), [] as [&str; 0]);
}

#[test]
fn nothing_moves_from_a_locked_drive() {
    let dir = tempfile::tempdir().unwrap();
    let trip = target(2026, 8, "Trip");
    let files = [("A.JPG", jpeg(AUGUST, b"a"))];
    let laptop = drive(dir.path(), "laptop", &[(&trip, &files)]);
    let main = drive(dir.path(), "main", &[]);
    rangee_core::lock::set(&laptop, true).unwrap();
    let mut library = Library::open_or_create(&main).unwrap();
    let by_folder = [(trip.relative_path(), vec!["A".to_string()])];
    let never = AtomicBool::new(false);
    let refused = move_here(
        &mut library,
        &laptop,
        &by_folder,
        "Best",
        &never,
        &mut |_| {},
    );
    assert!(refused.is_err());
    assert_eq!(library.months().unwrap(), []);
}
