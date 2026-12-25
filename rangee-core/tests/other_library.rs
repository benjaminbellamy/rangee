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
    Brought, Fate, OtherAlbum, bring, count_brought, look_at, trash_brought,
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
