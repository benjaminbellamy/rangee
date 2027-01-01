//! Two copies of a library are compared without anything being written.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::{card, import_card, jpeg, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::backup::Albums;
use rangee_core::choose::{
    HoldsSome, albums_to_hold, have_on_both, have_there_only, hold_only, keep_all, say_by_default,
    say_of_album, sync_as_chosen,
};
use rangee_core::describe::Described;
use rangee_core::folder_db::FolderDb;
use rangee_core::folder_db::Said;
use rangee_core::identity::Identity;
use rangee_core::import::import_sorted;
use rangee_core::kept_albums::KeptAlbums;
use rangee_core::leave::{AlbumStays, Freed, PhotoStays, free_copy};
use rangee_core::library_db::{AlbumTarget, Library};
use rangee_core::scan::scan_card;
use rangee_core::sync::{
    Brought, Differences, FileAt, SaidOf, SyncEvent, bring_across, compare, merge_said, start_copy,
    sync, trash_left,
};
use rangee_core::synced;
use std::sync::atomic::AtomicBool;

const AUGUST: &str = "2026:08:14 10:00:00";
const TOUR: &str = "2026/2026-08 Tour";

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A drive with one album of two photos, and a second copy of it: the same
/// files, the same library, a copy name of its own.
fn two_copies(dir: &Path) -> (PathBuf, PathBuf) {
    let (here, there) = (dir.join("here"), dir.join("there"));
    let card_root = card(
        &dir.join("card"),
        &[
            ("A.JPG", jpeg(AUGUST, b"one")),
            ("B.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let mut library = Library::open_or_create(&here).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Tour"));
    let identity = Identity::of(&here).unwrap();
    drop(library);
    copy_tree(&here, &there);
    fs::write(
        there.join(".rangee/IDENTITY"),
        format!("library {}\ncopy {}\n", identity.library, "0".repeat(32)),
    )
    .unwrap();
    (here, there)
}

fn file(folder: &str, name: &str) -> (String, String) {
    (folder.to_string(), name.to_string())
}

fn places(files: &[FileAt]) -> Vec<(String, String)> {
    files
        .iter()
        .map(|file| (file.folder.clone(), file.name.clone()))
        .collect()
}

/// Everything a folder holds, with each file's size and time of change.
fn snapshot(root: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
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

#[test]
fn two_copies_that_hold_the_same_differ_in_nothing_and_are_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let before = (snapshot(&here), snapshot(&there));

    let differences = compare(&here, &there).unwrap();

    assert!(differences.is_empty(), "{differences:?}");
    assert_eq!((snapshot(&here), snapshot(&there)), before);
}

/// The albums of a drive as rangée left them before it measured grain and
/// lean.
fn written_by_an_earlier_version(root: &Path) {
    rusqlite::Connection::open(root.join(TOUR).join(".rangee/folder.db"))
        .unwrap()
        .execute_batch(
            "ALTER TABLE measures DROP COLUMN grain;
             ALTER TABLE measures DROP COLUMN leans;
             PRAGMA user_version = 19;",
        )
        .unwrap();
}

#[test]
fn a_copy_written_by_an_earlier_version_is_compared_untouched_then_synced() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let say = |root: &Path, stem: &str, given: u8| {
        let mut library = Library::open_or_create(root).unwrap();
        let tour = target(2026, 8, "Tour");
        library
            .annotate(&tour, &[stem.to_string()], &stars(given))
            .unwrap();
    };
    say(&here, "A", 4);
    say(&there, "B", 2);
    written_by_an_earlier_version(&here);
    written_by_an_earlier_version(&there);
    let before = (snapshot(&here), snapshot(&there));

    let differences = compare(&here, &there).unwrap();

    assert!(!differences.is_empty());
    assert_eq!((snapshot(&here), snapshot(&there)), before);
    sync_now(&here, &there);
    for root in [&here, &there] {
        assert_eq!(stars_and_mark(root, "A").0, 4);
        assert_eq!(stars_and_mark(root, "B").0, 2);
    }
    assert!(compare(&here, &there).unwrap().is_empty());
}

/// Takes from a drive the times rangée did not keep at first of what is said
/// of its photos.
fn said_before_times_were_kept(root: &Path) {
    rusqlite::Connection::open(root.join(TOUR).join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("DELETE FROM changed;")
        .unwrap();
}

#[test]
fn what_was_said_before_its_time_was_kept_goes_to_the_other_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let stem = |stem: &str| [stem.to_string()];
    let mut library = Library::open_or_create(&here).unwrap();
    library.annotate(&tour, &stem("A"), &stars(4)).unwrap();
    library.mark_photos(&tour, &stem("B"), true).unwrap();
    drop(library);
    let sql = |root: &Path, sql: &str| {
        rusqlite::Connection::open(root.join(TOUR).join(".rangee/folder.db"))
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    };
    for root in [&here, &there] {
        sql(
            root,
            "INSERT INTO faces (photo_id, rank, x, y, width, signature)
             SELECT id, 0, 0.5, 0.5, 0.1, zeroblob(512) FROM photos WHERE stem = 'A';
             INSERT INTO faces_looked SELECT id FROM photos WHERE stem = 'A';",
        );
    }
    sql(
        &here,
        "UPDATE faces SET person = 'Ada';
         UPDATE photos SET latitude = 48.5, longitude = 2.25, position_origin = 'by-hand'
         WHERE stem = 'A';",
    );
    said_before_times_were_kept(&here);

    let seen = compare(&here, &there).unwrap();
    assert_eq!((seen.said_here.len(), seen.said_there.len()), (4, 0));
    // The same, seen from the other one.
    let seen = compare(&there, &here).unwrap();
    assert_eq!((seen.said_here.len(), seen.said_there.len()), (0, 4));
    sync_now(&here, &there);

    assert_eq!(stars_and_mark(&there, "A"), (4, false));
    assert_eq!(stars_and_mark(&there, "B"), (0, true));
    let folder = rusqlite::Connection::open(there.join(TOUR).join(".rangee/folder.db")).unwrap();
    let person: String = folder
        .query_row("SELECT person FROM faces", [], |row| row.get(0))
        .unwrap();
    let origin: String = folder
        .query_row(
            "SELECT position_origin FROM photos WHERE stem = 'A'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!((person.as_str(), origin.as_str()), ("Ada", "by-hand"));
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn what_was_said_before_its_time_was_kept_gives_way_to_what_has_one() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let say = |root: &Path, given: u8| {
        Library::open_or_create(root)
            .unwrap()
            .annotate(&target(2026, 8, "Tour"), &["A".to_string()], &stars(given))
            .unwrap();
    };
    say(&here, 4);
    said_before_times_were_kept(&here);
    say(&there, 2);

    sync_now(&here, &there);

    assert_eq!(stars_and_mark(&here, "A").0, 2);
    assert_eq!(stars_and_mark(&there, "A").0, 2);
}

#[test]
fn what_one_copy_took_in_since_goes_to_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let more = card(
        &dir.path().join("card2"),
        &[("C.JPG", jpeg(AUGUST, b"three"))],
    );
    import_card(
        &mut Library::open_or_create(&here).unwrap(),
        &more,
        &target(2026, 8, "Tour"),
    );
    let other = card(
        &dir.path().join("card3"),
        &[("D.JPG", jpeg(AUGUST, b"four"))],
    );
    import_card(
        &mut Library::open_or_create(&there).unwrap(),
        &other,
        &target(2026, 8, "Elsewhere"),
    );

    let differences = compare(&here, &there).unwrap();

    assert_eq!(places(&differences.to_there), [file(TOUR, "C.JPG")]);
    assert_eq!(
        places(&differences.to_here),
        [file("2026/2026-08 Elsewhere", "D.JPG")]
    );
    assert_eq!(
        differences,
        Differences {
            to_there: differences.to_there.clone(),
            to_here: differences.to_here.clone(),
            ..Differences::default()
        }
    );
}

#[test]
fn a_photo_trashed_on_one_copy_is_not_one_the_other_never_had() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let mut library = Library::open_or_create(&here).unwrap();
    library
        .mark_photos(&tour, &["A".to_string()], true)
        .unwrap();
    library.trash_marked(&tour, "2099-01-01T00:00:00Z").unwrap();
    drop(library);

    let differences = compare(&here, &there).unwrap();

    assert_eq!(places(&differences.left_here), [file(TOUR, "A.JPG")]);
    assert!(differences.to_here.is_empty(), "{differences:?}");
    // Seen from the other copy, it is the same the other way round.
    let back = compare(&there, &here).unwrap();
    assert_eq!(places(&back.left_there), [file(TOUR, "A.JPG")]);
    assert!(back.to_there.is_empty(), "{back:?}");
}

#[test]
fn a_photo_put_back_after_it_left_the_other_copy_goes_back_there() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let a = ["A".to_string()];
    let mut library = Library::open_or_create(&here).unwrap();
    library.mark_photos(&tour, &a, true).unwrap();
    library.trash_marked(&tour, "2026-09-01T00:00:00Z").unwrap();
    drop(library);
    // Times are kept to the second: the other copy puts it back later.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut library = Library::open_or_create(&there).unwrap();
    library.mark_photos(&tour, &a, true).unwrap();
    library.trash_marked(&tour, "2026-09-01T00:00:00Z").unwrap();
    library.restore_photos(&tour, &a).unwrap();
    drop(library);

    let differences = compare(&here, &there).unwrap();

    assert_eq!(places(&differences.to_here), [file(TOUR, "A.JPG")]);
    assert!(differences.left_here.is_empty(), "{differences:?}");
}

#[test]
fn an_album_deleted_on_one_copy_is_not_brought_back_from_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    Library::open_or_create(&here)
        .unwrap()
        .trash_album("Tour", "2099-01-01T00:00:00Z")
        .unwrap();

    let differences = compare(&here, &there).unwrap();

    assert_eq!(
        places(&differences.left_here),
        [file(TOUR, "A.JPG"), file(TOUR, "B.JPG")]
    );
    assert!(differences.to_here.is_empty(), "{differences:?}");
}

#[test]
fn what_is_said_of_a_photo_on_one_copy_is_newer_there_kind_by_kind() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    Library::open_or_create(&here)
        .unwrap()
        .annotate(
            &tour,
            &["A".to_string()],
            &Change {
                stars: Some(4),
                ..Change::default()
            },
        )
        .unwrap();
    Library::open_or_create(&there)
        .unwrap()
        .mark_photos(&tour, &["A".to_string()], true)
        .unwrap();

    let differences = compare(&here, &there).unwrap();

    let said = |kind: Said| SaidOf {
        folder: TOUR.to_string(),
        stem: "A".to_string(),
        kind,
    };
    assert_eq!(differences.said_here, [said(Said::Annotations)]);
    assert_eq!(differences.said_there, [said(Said::Mark)]);
}

#[test]
fn a_file_that_is_not_the_same_on_both_copies_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    // The same name taken in by each copy from a different picture.
    for (root, payload) in [(&here, b"mine".as_slice()), (&there, b"theirs".as_slice())] {
        let from = card(
            &dir.path().join(format!("card-{}", payload.len())),
            &[("C.JPG", jpeg(AUGUST, payload))],
        );
        import_card(
            &mut Library::open_or_create(root).unwrap(),
            &from,
            &target(2026, 8, "Tour"),
        );
    }

    let differences = compare(&here, &there).unwrap();

    assert_eq!(places(&differences.differ), [file(TOUR, "C.JPG")]);
    assert!(differences.to_here.is_empty() && differences.to_there.is_empty());
}

#[test]
fn drives_that_are_not_two_copies_of_one_library_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());

    assert!(matches!(compare(&here, &here), Err(Error::SameCopy { .. })));
    let stranger = dir.path().join("stranger");
    fs::create_dir_all(stranger.join(".rangee")).unwrap();
    assert!(matches!(
        compare(&here, &stranger),
        Err(Error::NoIdentity(_))
    ));
    Identity::of(&stranger).unwrap();
    assert!(matches!(
        compare(&here, &stranger),
        Err(Error::OtherLibrary { .. })
    ));
    assert!(compare(&here, &there).is_ok());
}

/// This copy took in a third photo, in the album both hold, and a fourth
/// one in an album the other copy does not have.
fn two_copies_and_two_more_photos(dir: &Path) -> (PathBuf, PathBuf) {
    let (here, there) = two_copies(dir);
    for (name, album) in [("C.JPG", "Tour"), ("D.JPG", "Elsewhere")] {
        let from = card(
            &dir.join(format!("card-{name}")),
            &[(name, jpeg(AUGUST, name.as_bytes()))],
        );
        import_card(
            &mut Library::open_or_create(&here).unwrap(),
            &from,
            &target(2026, 8, album),
        );
    }
    (here, there)
}

#[test]
fn files_brought_across_are_the_same_there_and_nothing_is_left_to_bring() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    let to_there = compare(&here, &there).unwrap().to_there;
    assert_eq!(to_there.len(), 2);
    let before = snapshot(&here);
    let mut told = Vec::new();

    let brought = bring_across(
        &here,
        &there,
        &to_there,
        &AtomicBool::new(false),
        &mut |event| match event {
            SyncEvent::Brought(file) => told.push(file.name.clone()),
            SyncEvent::Bytes(_) => {}
            SyncEvent::Failed(file, reason) => panic!("{file:?}: {reason}"),
            SyncEvent::Checking(folder, stem) => panic!("{folder}/{stem} does not leave"),
        },
    )
    .unwrap();

    assert_eq!(
        brought,
        Brought {
            files: 2,
            ..Brought::default()
        }
    );
    assert_eq!(told, ["D.JPG", "C.JPG"]);
    for place in ["2026/2026-08 Tour/C.JPG", "2026/2026-08 Elsewhere/D.JPG"] {
        assert_eq!(
            fs::read(there.join(place)).unwrap(),
            fs::read(here.join(place)).unwrap()
        );
    }
    // The copy they came from was only read.
    assert_eq!(snapshot(&here), before);
    assert!(compare(&here, &there).unwrap().is_empty());
    // The other copy opens with them, as rangée opens any drive.
    let mut library = Library::open_or_create(&there).unwrap();
    library.sync().unwrap();
    assert_eq!(library.photos_in_album(TOUR).unwrap().len(), 3);
}

#[test]
fn bringing_that_is_stopped_leaves_nothing_half_done_and_goes_on_later() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    let to_there = compare(&here, &there).unwrap().to_there;
    let stop = AtomicBool::new(false);

    // Stopped once the first file is there.
    let brought = bring_across(&here, &there, &to_there, &stop, &mut |event| {
        if let SyncEvent::Brought(_) = event {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();

    assert_eq!((brought.files, brought.stopped), (1, true));
    assert!(brought.failed.is_empty());
    let left = compare(&here, &there).unwrap().to_there;
    assert_eq!(places(&left), [file(TOUR, "C.JPG")]);
    assert!(!there.join(TOUR).join(".rangee/incoming").exists());
    let rest = bring_across(&here, &there, &left, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!((rest.files, rest.stopped), (1, false));
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn a_file_that_went_bad_on_its_copy_is_not_brought() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    let to_there = compare(&here, &there).unwrap().to_there;
    let bad = here.join(TOUR).join("C.JPG");
    let mut bytes = fs::read(&bad).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&bad, bytes).unwrap();

    let brought = bring_across(
        &here,
        &there,
        &to_there,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(brought.files, 1);
    assert_eq!(
        places(&[brought.failed[0].0.clone()]),
        [file(TOUR, "C.JPG")]
    );
    assert!(!there.join(TOUR).join("C.JPG").exists());
    assert_eq!(
        places(&compare(&here, &there).unwrap().to_there),
        [file(TOUR, "C.JPG")]
    );
}

fn stars(stars: u8) -> Change {
    Change {
        stars: Some(stars),
        ..Change::default()
    }
}

/// The stars of a photo of the album both copies hold, and whether it is
/// marked for the trash.
fn stars_and_mark(root: &Path, stem: &str) -> (u8, bool) {
    let folder = FolderDb::open_or_create(&root.join(TOUR)).unwrap();
    let marked = folder
        .files()
        .unwrap()
        .iter()
        .find(|file| file.stem == stem)
        .unwrap()
        .marked;
    (folder.annotations_of(stem).unwrap().stars, marked)
}

#[test]
fn each_copy_takes_what_the_other_says_since_later_and_they_end_up_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let a = ["A".to_string()];
    Library::open_or_create(&here)
        .unwrap()
        .annotate(&tour, &a, &stars(4))
        .unwrap();
    Library::open_or_create(&there)
        .unwrap()
        .mark_photos(&tour, &a, true)
        .unwrap();
    let differences = compare(&here, &there).unwrap();

    let changed = merge_said(&here, &there, &differences).unwrap();

    assert_eq!(changed, 2);
    assert_eq!(stars_and_mark(&here, "A"), (4, true));
    assert_eq!(stars_and_mark(&there, "A"), (4, true));
    assert_eq!(stars_and_mark(&there, "B"), (0, false));
    assert_eq!(
        fs::read(there.join(TOUR).join("A.xmp")).unwrap(),
        fs::read(here.join(TOUR).join("A.xmp")).unwrap()
    );
    assert!(compare(&here, &there).unwrap().is_empty());
    // Nothing more to take: nothing is written a second time.
    let before = (snapshot(&here), snapshot(&there));
    assert_eq!(
        merge_said(&here, &there, &Differences::default()).unwrap(),
        0
    );
    assert_eq!((snapshot(&here), snapshot(&there)), before);
}

#[test]
fn of_the_same_kind_of_thing_said_on_both_copies_the_later_one_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let a = ["A".to_string()];
    Library::open_or_create(&here)
        .unwrap()
        .annotate(&tour, &a, &stars(2))
        .unwrap();
    // Times are kept to the second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    Library::open_or_create(&there)
        .unwrap()
        .annotate(&tour, &a, &stars(5))
        .unwrap();

    let differences = compare(&here, &there).unwrap();
    merge_said(&here, &there, &differences).unwrap();

    assert!(differences.said_here.is_empty(), "{differences:?}");
    assert_eq!(stars_and_mark(&here, "A"), (5, false));
    assert_eq!(stars_and_mark(&there, "A"), (5, false));
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn what_one_copy_worked_out_of_a_photo_is_not_worked_out_again_on_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let wrote = Described {
        model: "a model".to_string(),
        title: Some("Night street".to_string()),
        caption: "A street at night".to_string(),
        keywords: vec!["street".to_string(), "night".to_string()],
    };
    let read = ["Café".to_string(), "de la Gare".to_string()];
    let folder = FolderDb::open_or_create(&here.join(TOUR)).unwrap();
    folder.set_described("A", &wrote).unwrap();
    folder.set_text("A", &read).unwrap();

    merge_said(&here, &there, &compare(&here, &there).unwrap()).unwrap();

    let folder = FolderDb::open_or_create(&there.join(TOUR)).unwrap();
    assert_eq!(folder.described().unwrap(), [("A".to_string(), wrote)]);
    assert_eq!(folder.text().unwrap(), [("A".to_string(), read.to_vec())]);
}

#[test]
fn what_an_album_is_for_follows_to_the_other_copy_and_the_later_word_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let is_for = |root: &Path| {
        let folder = FolderDb::open_or_create(&root.join(TOUR)).unwrap();
        folder.is_for_commons().unwrap()
    };
    let say = |root: &Path, said: bool| {
        let folder = FolderDb::open_or_create(&root.join(TOUR)).unwrap();
        folder.set_for_commons(said).unwrap();
        folder.write_manifest_and_state().unwrap();
    };
    say(&here, true);
    sync_now(&here, &there);
    assert_eq!((is_for(&here), is_for(&there)), (true, true));

    // Times are kept to the second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    say(&there, false);
    sync_now(&here, &there);
    assert_eq!((is_for(&here), is_for(&there)), (false, false));
}

#[test]
fn a_photo_brought_across_arrives_with_what_is_said_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    Library::open_or_create(&here)
        .unwrap()
        .annotate(&target(2026, 8, "Tour"), &["C".to_string()], &stars(3))
        .unwrap();
    let none = AtomicBool::new(false);
    let to_there = compare(&here, &there).unwrap().to_there;
    bring_across(&here, &there, &to_there, &none, &mut |_| {}).unwrap();

    merge_said(&here, &there, &compare(&here, &there).unwrap()).unwrap();

    assert_eq!(stars_and_mark(&there, "C"), (3, false));
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn a_photo_that_left_one_copy_goes_to_the_trash_of_the_other_and_can_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let tour = target(2026, 8, "Tour");
    let a = ["A".to_string()];
    let mut library = Library::open_or_create(&here).unwrap();
    library.mark_photos(&tour, &a, true).unwrap();
    library.trash_marked(&tour, "2026-09-01T00:00:00Z").unwrap();
    drop(library);
    let left = compare(&here, &there).unwrap().left_here;

    let moved = trash_left(&there, &left, "2026-09-02T00:00:00Z").unwrap();

    assert_eq!(moved, 1);
    assert!(!there.join(TOUR).join("A.JPG").exists());
    assert!(there.join(TOUR).join("B.JPG").exists());
    assert!(compare(&here, &there).unwrap().is_empty());
    // Restorable there, as any photo of its trash.
    let mut library = Library::open_or_create(&there).unwrap();
    let trashed = library.trashed_photos(&tour).unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].stem, "A");
    assert_eq!(library.restore_photos(&tour, &a).unwrap().moved, 1);
    assert!(there.join(TOUR).join("A.JPG").exists());
}

#[test]
fn the_photos_of_an_album_deleted_on_one_copy_go_to_the_trash_of_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    Library::open_or_create(&here)
        .unwrap()
        .trash_album("Tour", &rangee_core::now_utc())
        .unwrap();
    let left = compare(&here, &there).unwrap().left_here;

    let moved = trash_left(&there, &left, &rangee_core::now_utc()).unwrap();

    assert_eq!(moved, 2);
    assert!(!there.join(TOUR).join("A.JPG").exists());
    let after = compare(&here, &there).unwrap();
    assert!(
        after.to_here.is_empty() && after.left_here.is_empty(),
        "{after:?}"
    );
}

#[test]
fn a_first_copy_is_started_in_an_empty_folder_only_and_shares_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let (here, _) = two_copies(dir.path());
    let empty = dir.path().join("new");
    fs::create_dir(&empty).unwrap();
    // What Linux puts on a disk just formatted.
    fs::create_dir(empty.join("lost+found")).unwrap();

    let given = start_copy(&here, &empty).unwrap();

    let ours = Identity::read(&here).unwrap().unwrap();
    assert_eq!(given.library, ours.library);
    assert_ne!(given.copy, ours.copy);
    assert_eq!(Identity::read(&empty).unwrap(), Some(given));
    assert!(Library::exists(&empty));
    // It is no longer empty: a second start is refused and changes nothing.
    let before = snapshot(&empty);
    assert!(matches!(start_copy(&here, &empty), Err(Error::NotEmpty(_))));
    assert_eq!(snapshot(&empty), before);
    // Nor is a folder that holds anything, or one that is not there.
    let full = dir.path().join("full");
    fs::create_dir(&full).unwrap();
    fs::write(full.join("note.txt"), "mine").unwrap();
    assert!(matches!(start_copy(&here, &full), Err(Error::NotEmpty(_))));
    assert_eq!(fs::read_to_string(full.join("note.txt")).unwrap(), "mine");
    assert!(matches!(
        start_copy(&here, &dir.path().join("missing")),
        Err(Error::Io { .. })
    ));
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn syncing_fills_a_first_copy_with_the_files_and_all_that_is_said_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let (here, _) = two_copies_and_two_more_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let a = ["A".to_string()];
    let mut library = Library::open_or_create(&here).unwrap();
    library.annotate(&tour, &a, &stars(4)).unwrap();
    library
        .mark_photos(&tour, &["B".to_string()], true)
        .unwrap();
    drop(library);
    let new = dir.path().join("new");
    fs::create_dir(&new).unwrap();
    start_copy(&here, &new).unwrap();
    let before = snapshot(&here);

    let synced = sync(
        &here,
        &new,
        &rangee_core::now_utc(),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(synced.to_there.files, 4);
    assert_eq!(synced.to_there.failed, []);
    assert_eq!(synced.to_here, Brought::default());
    assert_eq!((synced.trashed_here, synced.trashed_there), (0, 0));
    for name in ["A.JPG", "B.JPG", "C.JPG"] {
        assert_eq!(
            fs::read(new.join(TOUR).join(name)).unwrap(),
            fs::read(here.join(TOUR).join(name)).unwrap()
        );
    }
    assert_eq!(stars_and_mark(&new, "A"), (4, false));
    assert_eq!(stars_and_mark(&new, "B"), (0, true));
    assert_eq!(
        fs::read(new.join(TOUR).join("A.xmp")).unwrap(),
        fs::read(here.join(TOUR).join("A.xmp")).unwrap()
    );
    assert!(compare(&here, &new).unwrap().is_empty());
    // The copy it was made from was only read, but for when it was synced.
    let but_for_when = |root: &Path| {
        let mut found = snapshot(root);
        found.retain(|(path, ..)| !path.ends_with(".rangee/SYNCED"));
        found
    };
    assert_eq!(but_for_when(&here), before);
    // The new copy opens as a library that lists its albums.
    let opened = Library::open_or_create(&new).unwrap();
    let mut albums: Vec<(String, u64)> = opened
        .albums()
        .unwrap()
        .into_iter()
        .map(|album| (album.target.relative_path(), album.photos))
        .collect();
    albums.sort();
    assert_eq!(
        albums,
        [
            ("2026/2026-08 Elsewhere".to_string(), 1),
            (TOUR.to_string(), 3)
        ]
    );
    drop(opened);
    // A second sync has nothing left to do and writes nothing.
    let before = (but_for_when(&here), but_for_when(&new));
    let again = sync(
        &here,
        &new,
        &rangee_core::now_utc(),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(again, rangee_core::sync::Synced::default());
    assert_eq!((but_for_when(&here), but_for_when(&new)), before);
}

#[test]
fn one_sync_brings_files_both_ways_trashes_what_left_and_carries_what_is_said() {
    let dir = tempfile::tempdir().unwrap();
    // Here holds C and D more than there.
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    // There gains a photo of its own, and says something of B.
    let from = card(
        &dir.path().join("card-E"),
        &[("E.JPG", jpeg(AUGUST, b"five"))],
    );
    let mut library = Library::open_or_create(&there).unwrap();
    import_card(&mut library, &from, &tour);
    library
        .annotate(&tour, &["B".to_string()], &stars(5))
        .unwrap();
    drop(library);
    // Here throws A away.
    let mut library = Library::open_or_create(&here).unwrap();
    library
        .mark_photos(&tour, &["A".to_string()], true)
        .unwrap();
    library
        .trash_marked(&tour, &rangee_core::now_utc())
        .unwrap();
    drop(library);

    let synced = sync(
        &here,
        &there,
        &rangee_core::now_utc(),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!((synced.to_there.files, synced.to_here.files), (2, 1));
    assert_eq!((synced.trashed_here, synced.trashed_there), (0, 1));
    for root in [&here, &there] {
        assert!(!root.join(TOUR).join("A.JPG").exists());
        assert!(root.join(TOUR).join("E.JPG").is_file());
        assert!(root.join("2026/2026-08 Elsewhere/D.JPG").is_file());
        assert_eq!(stars_and_mark(root, "B"), (5, false));
        let albums = Library::open_or_create(root).unwrap().albums().unwrap();
        let tour_photos = albums
            .iter()
            .find(|album| album.target.relative_path() == TOUR)
            .unwrap()
            .photos;
        assert_eq!(tour_photos, 3);
    }
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn a_sync_stopped_on_the_way_leaves_copies_whose_index_lists_what_they_hold() {
    let dir = tempfile::tempdir().unwrap();
    let (here, _) = two_copies_and_two_more_photos(dir.path());
    let new = dir.path().join("new");
    fs::create_dir(&new).unwrap();
    start_copy(&here, &new).unwrap();
    let cancel = AtomicBool::new(false);
    let mut brought = 0;

    let synced = sync(
        &here,
        &new,
        &rangee_core::now_utc(),
        &cancel,
        &mut |event| {
            if let SyncEvent::Brought(_) = event {
                brought += 1;
                // Stopped once two files are there.
                cancel.store(brought == 2, std::sync::atomic::Ordering::Relaxed);
            }
        },
    )
    .unwrap();

    assert!(synced.to_there.stopped);
    assert_eq!(synced.to_there.files, 2);
    let photos: u64 = Library::open_or_create(&new)
        .unwrap()
        .albums()
        .unwrap()
        .iter()
        .map(|album| album.photos)
        .sum();
    assert_eq!(photos, 2);
    assert_eq!(compare(&here, &new).unwrap().to_there.len(), 2);
}

/// The folders of the albums a copy holds, each with how many photos.
fn albums_of(root: &Path) -> Vec<(String, usize)> {
    let library = Library::open_or_create(root).unwrap();
    let mut albums: Vec<(String, usize)> = library
        .album_paths()
        .unwrap()
        .into_iter()
        .map(|path| (path.clone(), library.photos_in_album(&path).unwrap().len()))
        .collect();
    albums.sort();
    albums
}

fn sync_now(here: &Path, there: &Path) -> rangee_core::sync::Synced {
    let when = rangee_core::now_utc();
    sync(here, there, &when, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

#[test]
fn an_album_renamed_on_one_copy_is_renamed_on_the_other_and_nothing_is_copied() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let mut library = Library::open_or_create(&here).unwrap();
    library.rename_album("Tour", "Concert").unwrap();
    drop(library);

    let synced = sync_now(&here, &there);

    let concert = [("2026/2026-08 Concert".to_string(), 2)];
    assert_eq!(albums_of(&here), concert);
    assert_eq!(albums_of(&there), concert);
    assert_eq!((synced.to_here.files, synced.to_there.files), (0, 0));
    assert!(!there.join(TOUR).exists());
    assert!(compare(&here, &there).unwrap().is_empty());
}

fn choose(root: &Path, kept: &[&str], leaving: &[&str], days: bool) {
    chosen(kept, leaving, days).write(root).unwrap();
}

/// Adds one photo to a library, in an album or in the folder of its day.
fn take_in(root: &Path, name: &str, taken: &str, to: &AlbumTarget) {
    let cards = tempfile::tempdir().unwrap();
    let card_root = card(cards.path(), &[(name, jpeg(taken, name.as_bytes()))]);
    import_card(&mut Library::open_or_create(root).unwrap(), &card_root, to);
}

const HOME: &str = "2026/2026-09 Home";
const SEPTEMBER: &str = "2026:09:02 10:00:00";

fn photos_in_trash(root: &Path) -> usize {
    let mut library = Library::open_or_create(root).unwrap();
    library.sync().unwrap();
    library
        .album_paths()
        .unwrap()
        .iter()
        .map(|path| {
            FolderDb::open_read_only(&root.join(path))
                .unwrap()
                .trashed()
                .unwrap()
                .len()
        })
        .sum()
}

#[test]
fn an_album_not_chosen_for_a_copy_is_not_brought_there_and_stays_on_the_main_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    take_in(&here, "C.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    choose(&there, &["Tour"], &[], true);

    assert!(compare(&here, &there).unwrap().is_empty());
    sync_now(&here, &there);
    // Whichever of the two asks.
    sync_now(&there, &here);

    let both = [(TOUR.to_string(), 2), (HOME.to_string(), 1)];
    assert_eq!(albums_of(&here), both);
    assert_eq!(albums_of(&there), both[..1]);
    assert_eq!(photos_in_trash(&here), 0);

    // Once chosen, it comes.
    choose(&there, &["Home", "Tour"], &[], true);
    assert_eq!(sync_now(&here, &there).to_there.files, 1);
    assert_eq!(albums_of(&there), both);
}

#[test]
fn an_album_a_copy_deleted_long_ago_and_no_longer_holds_stays_on_the_main_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    // The copy remembers having deleted it, later than all.
    Library::open_or_create(&there)
        .unwrap()
        .trash_album("Tour", "2099-01-01T00:00:00Z")
        .unwrap();
    choose(&there, &[], &[], true);

    let synced = sync_now(&here, &there);

    assert_eq!((synced.trashed_here, synced.trashed_there), (0, 0));
    assert_eq!(albums_of(&here), [(TOUR.to_string(), 2)]);
    assert!(albums_of(&there).is_empty());
}

#[test]
fn an_album_leaving_a_copy_gives_what_it_has_and_takes_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    take_in(&here, "C.JPG", AUGUST, &target(2026, 8, "Tour"));
    take_in(&there, "D.JPG", AUGUST, &target(2026, 8, "Tour"));
    Library::open_or_create(&there)
        .unwrap()
        .annotate(&target(2026, 8, "Tour"), &["A".to_string()], &stars(4))
        .unwrap();
    choose(&there, &[], &["Tour"], true);

    let synced = sync_now(&here, &there);

    assert_eq!((synced.to_here.files, synced.to_there.files), (1, 0));
    assert_eq!(stars_and_mark(&here, "A").0, 4);
    assert_eq!(albums_of(&here), [(TOUR.to_string(), 4)]);
    assert_eq!(albums_of(&there), [(TOUR.to_string(), 3)]);
    // It still leaves: holding it does not choose it again.
    let choice = KeptAlbums::read(&there).unwrap();
    assert!(!choice.albums.wants(Some("Tour")) && choice.leaving.contains(&album("Tour")));
}

#[test]
fn an_album_made_on_a_copy_goes_to_the_main_drive_and_is_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    choose(&there, &["Tour"], &[], true);
    take_in(&there, "C.JPG", SEPTEMBER, &target(2026, 9, "Home"));

    assert_eq!(sync_now(&here, &there).to_here.files, 1);

    let choice = KeptAlbums::read(&there).unwrap();
    assert_eq!(choice, chosen(&["Home", "Tour"], &[], true));
    take_in(&here, "D.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    assert_eq!(sync_now(&here, &there).to_there.files, 1);
}

#[test]
fn a_chosen_album_stays_chosen_once_renamed_on_either_copy() {
    for on_the_copy in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (here, there) = two_copies(dir.path());
        choose(&there, &["Tour"], &[], true);
        // Times are kept to the second.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        Library::open_or_create(if on_the_copy { &there } else { &here })
            .unwrap()
            .rename_album("Tour", "Concert")
            .unwrap();

        let synced = sync_now(&here, &there);

        assert_eq!((synced.to_here.files, synced.to_there.files), (0, 0));
        let concert = [("2026/2026-08 Concert".to_string(), 2)];
        assert_eq!(albums_of(&here), concert);
        assert_eq!(albums_of(&there), concert);
        let choice = KeptAlbums::read(&there).unwrap();
        assert_eq!(choice, chosen(&["Concert"], &[], true));
    }
}

#[test]
fn an_album_that_grew_by_a_day_on_one_copy_is_filed_the_same_on_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let next_day = jpeg("2026:08:15 10:00:00", b"three");
    let card_root = card(&dir.path().join("next"), &[("C.JPG", next_day)]);
    import_sorted(
        &mut Library::open_or_create(&here).unwrap(),
        scan_card(&card_root).unwrap(),
        Some("Tour"),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    let grown = albums_of(&here);
    assert_eq!(grown.len(), 2, "{grown:?}");

    let synced = sync_now(&here, &there);

    // Only the new photo is copied.
    assert_eq!((synced.to_here.files, synced.to_there.files), (0, 1));
    assert_eq!(albums_of(&here), grown);
    assert_eq!(albums_of(&there), grown);
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn photos_filed_by_day_come_to_a_copy_only_when_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let day = AlbumTarget::Day(chrono::NaiveDate::from_ymd_opt(2026, 9, 2).unwrap());
    take_in(&here, "C.JPG", SEPTEMBER, &day);
    choose(&there, &["Tour"], &[], false);
    assert!(compare(&here, &there).unwrap().is_empty());
    choose(&there, &["Tour"], &[], true);
    assert_eq!(compare(&here, &there).unwrap().to_there.len(), 1);
}

#[test]
fn two_albums_that_share_one_photo_are_not_taken_for_one_renamed() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    let home = target(2026, 9, "Home");
    let away = target(2026, 9, "Away");
    for (root, album, others) in [
        (&here, &home, ["C.JPG", "D.JPG"]),
        (&there, &away, ["E.JPG", "F.JPG"]),
    ] {
        for name in ["SAME.JPG", others[0], others[1]] {
            take_in(root, name, SEPTEMBER, album);
        }
    }
    let differences = compare(&here, &there).unwrap();
    assert_eq!(differences.moves_here.albums(), 0);
    assert_eq!(differences.moves_there.albums(), 0);
    assert_eq!(
        (differences.to_here.len(), differences.to_there.len()),
        (3, 3)
    );
}

#[test]
fn photos_moved_to_another_album_do_not_come_back_once_theirs_is_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    take_in(&here, "C.JPG", AUGUST, &target(2026, 8, "Home"));
    sync_now(&here, &there);
    let mut library = Library::open_or_create(&here).unwrap();
    let both = ["A".to_string(), "B".to_string()];
    library
        .move_photos(&target(2026, 8, "Tour"), &both, Some("Home"))
        .unwrap();
    library
        .trash_empty_album("Tour", &rangee_core::now_utc())
        .unwrap();
    drop(library);

    assert_eq!(sync_now(&here, &there).to_here.files, 0);
    assert_eq!(albums_of(&here), [("2026/2026-08 Home".to_string(), 3)]);
}

/// Two copies, the second of which is to hold "Tour" no longer.
fn a_copy_tour_leaves(dir: &Path) -> (PathBuf, PathBuf) {
    let (main, copy) = two_copies(dir);
    choose(&copy, &[], &["Tour"], true);
    (main, copy)
}

fn free_now(main: &Path, copy: &Path) -> Freed {
    let when = rangee_core::now_utc();
    free_copy(main, copy, &when, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

fn still_leaving(copy: &Path) -> bool {
    KeptAlbums::read(copy)
        .unwrap()
        .leaving
        .contains(&album("Tour"))
}

#[test]
fn an_album_that_leaves_a_copy_is_deleted_there_and_stays_whole_on_the_main_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_tour_leaves(dir.path());
    // Said and taken in on the copy only: it is to reach the main drive.
    take_in(&copy, "C.JPG", AUGUST, &target(2026, 8, "Tour"));
    Library::open_or_create(&copy)
        .unwrap()
        .annotate(&target(2026, 8, "Tour"), &["A".to_string()], &stars(4))
        .unwrap();

    let freed = free_now(&main, &copy);

    assert_eq!(freed.left.len(), 1);
    assert_eq!(freed.left[0].photos, 3);
    assert!(freed.left[0].bytes > 0);
    assert!(freed.left[0].kept.is_empty(), "{:?}", freed.left);
    assert_eq!(freed.left[0].stays, None);
    assert!(!copy.join("2026").exists());
    assert!(!copy.join(".rangee/leaving").exists());
    assert!(albums_of(&copy).is_empty());
    assert!(!still_leaving(&copy));
    let whole = [(TOUR.to_string(), 3)];
    assert_eq!(albums_of(&main), whole);
    assert_eq!(stars_and_mark(&main, "A").0, 4);

    // The next syncs take nothing for thrown away, and bring nothing.
    for _ in 0..2 {
        assert_eq!(sync_now(&main, &copy), Default::default());
    }
    assert_eq!(albums_of(&main), whole);
    assert_eq!(photos_in_trash(&main), 0);

    // Chosen again, it comes back.
    choose(&copy, &["Tour"], &[], true);
    assert_eq!(sync_now(&main, &copy).to_there.files, 3);
    assert_eq!(albums_of(&copy), whole);
}

#[test]
fn an_album_leaves_a_copy_that_is_the_active_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_tour_leaves(dir.path());
    // Seen from the copy, which is worked on.
    let seen = compare(&copy, &main).unwrap();
    assert!(!seen.is_empty());

    sync_chosen(&copy, &main);

    assert_eq!(albums_of(&copy), []);
    assert_eq!(albums_of(&main), [(TOUR.to_string(), 2)]);
}

#[test]
fn both_copies_tell_when_they_were_last_synced_to_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies_and_two_more_photos(dir.path());
    let copy = |root: &Path| Identity::of(root).unwrap().copy;
    assert_eq!(synced::with(&here, &copy(&there)).unwrap(), None);
    let run = |when: &str, stopped: bool| {
        sync(&here, &there, when, &AtomicBool::new(stopped), &mut |_| {}).unwrap();
        let told = synced::with(&here, &copy(&there)).unwrap();
        assert_eq!(synced::with(&there, &copy(&here)).unwrap(), told);
        told
    };
    assert_eq!(run("2026-12-20T10:00:00Z", true), None);
    let second = "2026-12-21T10:00:00Z";
    assert_eq!(run(second, false).as_deref(), Some(second));
    // One that could not bring a file did not make them the same.
    let more = card(&dir.path().join("more"), &[("Z.JPG", jpeg(AUGUST, b"z"))]);
    import_card(
        &mut Library::open_or_create(&here).unwrap(),
        &more,
        &target(2026, 8, "Tour"),
    );
    fs::write(here.join(TOUR).join("Z.JPG"), b"damaged").unwrap();
    assert_eq!(run("2026-12-22T10:00:00Z", false).as_deref(), Some(second));
}

#[test]
fn a_photo_damaged_or_missing_on_the_main_drive_stays_on_the_copy() {
    for damaged in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (main, copy) = a_copy_tour_leaves(dir.path());
        let on_main = main.join(TOUR).join("A.JPG");
        if damaged {
            // As a bad sector does: the size stays.
            let mut bytes = fs::read(&on_main).unwrap();
            *bytes.last_mut().unwrap() ^= 1;
            fs::write(&on_main, bytes).unwrap();
        } else {
            fs::remove_file(&on_main).unwrap();
        }

        let freed = free_now(&main, &copy);

        let why = if damaged {
            PhotoStays::Differs
        } else {
            PhotoStays::Missing
        };
        assert_eq!(
            freed.left[0].kept,
            [(TOUR.to_string(), "A".to_string(), why)]
        );
        assert_eq!(freed.left[0].photos, 1);
        assert!(copy.join(TOUR).join("A.JPG").exists());
        assert!(!copy.join(TOUR).join("B.JPG").exists());
        assert!(still_leaving(&copy));
        assert_eq!(albums_of(&copy), [(TOUR.to_string(), 1)]);
        // B left the copy, and is not taken for thrown away.
        sync_now(&main, &copy);
        assert!(main.join(TOUR).join("B.JPG").exists());
        assert_eq!(photos_in_trash(&main), 0);
    }
}

#[test]
fn an_album_with_photos_in_its_trash_stays_on_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_tour_leaves(dir.path());
    Library::open_or_create(&copy)
        .unwrap()
        .trash_photos(
            &target(2026, 8, "Tour"),
            &["A".to_string()],
            &rangee_core::now_utc(),
        )
        .unwrap();

    let freed = free_now(&main, &copy);

    assert_eq!(freed.left[0].stays, Some(AlbumStays::InTrash(1)));
    assert_eq!(freed.left[0].photos, 0);
    assert!(copy.join(TOUR).join("B.JPG").exists());
    assert!(still_leaving(&copy));
}

#[test]
fn an_album_with_files_the_main_drive_lacks_stays_on_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_tour_leaves(dir.path());
    let edit = format!("{TOUR}/A.JPG.xmp");
    fs::write(copy.join(&edit), "an edit").unwrap();

    let freed = free_now(&main, &copy);
    assert_eq!(
        freed.left[0].stays,
        Some(AlbumStays::OtherFiles(vec![edit.clone()]))
    );
    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);

    // Another edit there is not the same file.
    fs::write(main.join(&edit), "another").unwrap();
    assert!(free_now(&main, &copy).left[0].stays.is_some());
    fs::write(main.join(&edit), "an edit").unwrap();
    assert_eq!(free_now(&main, &copy).left[0].photos, 2);
    assert!(!copy.join(TOUR).exists());
    assert!(main.join(&edit).exists());
}

#[test]
fn freeing_a_copy_that_is_stopped_deletes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_tour_leaves(dir.path());
    let stop = AtomicBool::new(true);
    let when = rangee_core::now_utc();
    let freed = free_copy(&main, &copy, &when, &stop, &mut |_| {}).unwrap();
    assert!(freed.stopped);
    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);
    assert!(still_leaving(&copy));
}

#[test]
fn only_what_is_to_leave_is_deleted_from_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    let day = AlbumTarget::Day(chrono::NaiveDate::from_ymd_opt(2026, 9, 2).unwrap());
    take_in(&main, "C.JPG", SEPTEMBER, &day);
    sync_now(&main, &copy);
    assert_eq!(albums_of(&copy).len(), 2);

    // The photos without an album leave, the album stays.
    choose(&copy, &["Tour"], &[], false);
    let freed = free_now(&main, &copy);

    assert_eq!(
        (freed.left[0].album.clone(), freed.left[0].photos),
        (None, 1)
    );
    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);
    assert_eq!(albums_of(&main).len(), 2);
    assert!(KeptAlbums::read(&copy).unwrap().leaving.is_empty());
    // A copy that holds everything loses nothing.
    let before = snapshot(&main);
    fs::remove_file(copy.join(".rangee/ALBUMS")).unwrap();
    assert!(free_now(&main, &copy).left.is_empty());
    assert_eq!(albums_of(&copy).len(), 2);
    assert_eq!(snapshot(&main).len(), before.len());
}

/// Two copies of a library of two albums and a day, the copy lacking the
/// second album and the day.
fn a_copy_of_one_album(dir: &Path) -> (PathBuf, PathBuf) {
    let (main, copy) = two_copies(dir);
    choose(&copy, &["Tour"], &[], false);
    take_in(&main, "C.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    let day = AlbumTarget::Day(chrono::NaiveDate::from_ymd_opt(2026, 9, 2).unwrap());
    take_in(&main, "D.JPG", SEPTEMBER, &day);
    (main, copy)
}

/// These albums and no other, those `leaving` to be deleted.
fn chosen(kept: &[&str], leaving: &[&str], days: bool) -> KeptAlbums {
    let mut choice = KeptAlbums::default();
    for name in kept {
        choice.albums.say(Some(name), Some(true));
    }
    choice.leaving = leaving.iter().map(|name| Some(name.to_string())).collect();
    if days {
        choice.albums.say(None, Some(true));
    } else {
        choice.leaving.insert(None);
    }
    choice
}

fn album(name: &str) -> Option<String> {
    Some(name.to_string())
}

fn holds(held: usize, all: usize, leaving: usize) -> Option<HoldsSome> {
    Some(HoldsSome { held, all, leaving })
}

fn hold_now(main: &Path, copy: &Path, chosen: &KeptAlbums) -> Freed {
    let when = rangee_core::now_utc();
    let go_on = AtomicBool::new(false);
    hold_only(main, copy, chosen, &when, &go_on, &mut |_| {}).unwrap()
}

#[test]
fn the_albums_to_choose_tell_what_each_copies_and_frees() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    let before = (snapshot(&main), snapshot(&copy));

    let to_hold = albums_to_hold(&main, &copy).unwrap();

    let told: Vec<_> = to_hold
        .albums
        .iter()
        .map(|album| {
            assert!(album.bytes > 0);
            assert_eq!(album.bytes, album.to_copy + album.there);
            let name = album.name.as_deref();
            (name, album.photos, album.photos_there, album.held)
        })
        .collect();
    assert_eq!(
        told,
        [
            (None, 1, 0, false),
            (Some("Home"), 1, 0, false),
            (Some("Tour"), 2, 2, true),
        ]
    );
    assert!(to_hold.free > 0);
    assert_eq!(compare(&main, &copy).unwrap().albums_there, holds(1, 2, 0));
    // Seen from the copy, as when it is the active drive.
    let from_copy = compare(&copy, &main).unwrap();
    assert_eq!(from_copy.albums_here, holds(1, 2, 0));
    assert_eq!(from_copy.albums_there, None);
    assert_eq!((snapshot(&main), snapshot(&copy)), before);
    // The folder of a copy to be made: everything is to come.
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let to_hold = albums_to_hold(&main, &empty).unwrap();
    assert!(
        to_hold
            .albums
            .iter()
            .all(|album| album.held && album.there == 0)
    );
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
}

#[test]
fn a_copy_is_made_to_hold_other_albums() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    let whole = albums_of(&main);

    let freed = hold_now(&main, &copy, &chosen(&["Home"], &["Tour"], false));

    assert_eq!(freed.left[0].photos, 2);
    assert_eq!(freed.synced.to_there.files, 1);
    assert_eq!(albums_of(&copy).len(), 1);
    assert!(!copy.join(TOUR).exists());
    assert_eq!(albums_of(&main), whole);
    assert_eq!(photos_in_trash(&main), 0);
    assert_eq!(compare(&main, &copy).unwrap().albums_there, holds(1, 2, 0));

    // All ticked: it holds everything, and what comes later.
    let everything = KeptAlbums::new(Albums::all(), BTreeSet::new());
    hold_now(&main, &copy, &everything);
    assert_eq!(albums_of(&copy), whole);
    assert!(KeptAlbums::read(&copy).unwrap().is_whole());
    take_in(&main, "E.JPG", SEPTEMBER, &target(2026, 9, "Later"));
    sync_now(&main, &copy);
    assert_eq!(albums_of(&copy), albums_of(&main));
}

#[test]
fn an_album_renamed_on_the_main_drive_is_chosen_by_its_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    Library::open_or_create(&main)
        .unwrap()
        .rename_album("Tour", "On tour")
        .unwrap();
    let to_hold = albums_to_hold(&main, &copy).unwrap();
    let names: Vec<_> = to_hold
        .albums
        .iter()
        .map(|album| album.name.as_deref())
        .collect();
    assert_eq!(names, [None, Some("Home"), Some("On tour")]);
    assert!(to_hold.albums[2].held);

    let freed = hold_now(&main, &copy, &chosen(&["Home"], &["On tour"], false));

    assert_eq!(freed.left[0].photos, 2);
    assert_eq!(albums_of(&copy).len(), 1);
    assert_eq!(albums_of(&main).len(), 3);
}

#[test]
fn a_choice_that_is_stopped_is_what_the_next_sync_goes_by() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    // Something to bring first, for the sync to be stopped at.
    take_in(&main, "F.JPG", AUGUST, &target(2026, 8, "Tour"));
    let when = rangee_core::now_utc();
    let stop = AtomicBool::new(true);
    let wanted = chosen(&["Home"], &["Tour"], false);
    let freed = hold_only(&main, &copy, &wanted, &when, &stop, &mut |_| {}).unwrap();
    assert!(freed.stopped);
    assert!(copy.join(TOUR).join("A.JPG").exists());
    let differences = compare(&main, &copy).unwrap();
    assert_eq!(differences.albums_there, holds(1, 2, 1));
    assert!(!differences.is_empty());

    free_now(&main, &copy);

    assert_eq!(albums_of(&copy).len(), 1);
    assert!(!copy.join(TOUR).exists());
    assert_eq!(albums_of(&main).len(), 3);
}

/// Everything but "Tour", which leaves; the albums to come too.
fn all_but_tour() -> KeptAlbums {
    let mut choice = KeptAlbums::new(Albums::all(), [album("Tour")].into());
    choice.albums.say(Some("Tour"), Some(false));
    choice
}

#[test]
fn a_copy_that_leaves_one_album_out_takes_the_others_and_those_made_later() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());

    let freed = hold_now(&main, &copy, &all_but_tour());

    assert_eq!(freed.left[0].photos, 2);
    assert_eq!(albums_of(&main).len(), 3);
    assert_eq!(albums_of(&copy).len(), 2);
    assert!(!copy.join(TOUR).exists());
    take_in(&main, "E.JPG", SEPTEMBER, &target(2026, 9, "Later"));
    take_in(&main, "F.JPG", AUGUST, &target(2026, 8, "Tour"));
    sync_now(&main, &copy);
    assert!(copy.join("2026/2026-09 Later").exists());
    assert!(!copy.join(TOUR).exists());
    assert_eq!(albums_of(&main).len(), 4);
    let choice = KeptAlbums::read(&copy).unwrap();
    assert_eq!(choice.albums, all_but_tour().albums);
    assert!(choice.leaving.is_empty());
    assert_eq!(compare(&main, &copy).unwrap().albums_there, holds(2, 3, 0));
}

#[test]
fn an_album_goes_as_the_others_until_something_is_said_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    take_in(&main, "C.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    let mut choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
    choice.albums.say(Some("Tour"), Some(true));
    hold_now(&main, &copy, &choice);
    assert_eq!(albums_of(&copy).len(), 2);

    // No longer by default: "Home", of which nothing was said, leaves.
    choice.albums.by_default = false;
    choice.leaving = [album("Home")].into();
    hold_now(&main, &copy, &choice);

    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);
    assert_eq!(albums_of(&main).len(), 2);
}

#[test]
fn an_album_there_that_was_not_told_as_leaving_is_not_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    // Left out, but made on the copy after the question was asked.
    let mut choice = all_but_tour();
    choice.leaving.clear();

    hold_now(&main, &copy, &choice);

    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);
    let choice = KeptAlbums::read(&copy).unwrap();
    assert_eq!(choice.albums.said_of(Some("Tour")), Some(true));
}

#[test]
fn an_album_left_out_stays_so_once_renamed() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    Library::open_or_create(&main)
        .unwrap()
        .rename_album("Tour", "On tour")
        .unwrap();
    all_but_tour().write(&copy).unwrap();

    free_now(&main, &copy);

    assert_eq!(albums_of(&main).len(), 3);
    assert_eq!(albums_of(&copy).len(), 2);
    let choice = KeptAlbums::read(&copy).unwrap();
    assert_eq!(choice.albums.said_of(Some("On tour")), Some(false));
    assert_eq!(choice.albums.said_of(Some("Tour")), None);
}

#[test]
fn a_computer_that_went_off_while_albums_left_does_not_hold_back_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    all_but_tour().write(&copy).unwrap();
    let file = copy.join(".rangee/ALBUMS");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}wait\n")).unwrap();

    free_now(&main, &copy);

    assert_eq!(albums_of(&copy).len(), 2);
    assert!(!copy.join(TOUR).exists());
    assert!(!fs::read_to_string(&file).unwrap().contains("wait"));
}

#[test]
fn what_is_said_of_an_album_waits_for_the_next_sync() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    let say = |said| say_of_album(&main, &copy, Some("Tour"), said).unwrap();
    let before = albums_of(&copy);

    say(Some(false));
    assert_eq!(albums_of(&copy), before);
    assert_eq!(compare(&main, &copy).unwrap().albums_there, holds(0, 1, 1));
    // Taken back in time.
    say(Some(true));
    assert!(free_now(&main, &copy).left.is_empty());
    assert_eq!(albums_of(&copy), before);

    say(Some(false));
    let freed = free_now(&main, &copy);
    assert_eq!(freed.left[0].photos, 2);
    assert!(albums_of(&copy).is_empty());
    assert_eq!(albums_of(&main), before);

    say(None);
    sync_now(&main, &copy);
    assert_eq!(albums_of(&copy), before);
    assert!(KeptAlbums::read(&copy).unwrap().is_whole());
}

#[test]
fn an_album_renamed_since_the_last_sync_leaves_by_its_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut library = Library::open_or_create(&main).unwrap();
    library.rename_album("Tour", "On tour").unwrap();

    say_of_album(&main, &copy, Some("On tour"), Some(false)).unwrap();
    let freed = free_now(&main, &copy);

    let left = freed
        .left
        .iter()
        .find(|left| left.album == album("On tour"));
    assert_eq!(left.unwrap().photos, 2);
    assert!(albums_of(&copy).is_empty());
    assert_eq!(albums_of(&main).len(), 3);
}

#[test]
fn the_albums_of_a_drive_are_chosen_from_one_that_lacks_some() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());

    say_of_album(&here, &there, Some("Tour"), Some(false)).unwrap();
    say_of_album(&here, &there, Some("Home"), Some(true)).unwrap();
    sync_chosen(&here, &there);

    assert_eq!(albums_of(&here), [one(TOUR, 2), one(HOME, 1)]);
    assert_eq!(albums_of(&there), [one(HOME, 1), one(LATER, 1)]);
}

#[test]
fn a_photo_that_lacks_a_file_on_the_copy_is_not_there_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    take_in(&main, "A.RAF", AUGUST, &target(2026, 8, "Tour"));

    let to_hold = albums_to_hold(&main, &copy).unwrap();

    let tour = &to_hold.albums[0];
    assert_eq!(
        (tour.photos, tour.photos_there, tour.photos_whole),
        (2, 2, 1)
    );
    assert!(to_hold.choice.is_whole());
}

#[test]
fn a_copy_no_longer_filled_by_default_keeps_or_loses_what_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = two_copies(dir.path());
    say_by_default(&main, &copy, false, true).unwrap();
    take_in(&main, "C.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    sync_now(&main, &copy);
    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);

    say_by_default(&main, &copy, true, true).unwrap();
    sync_now(&main, &copy);
    assert_eq!(albums_of(&copy).len(), 2);

    // "Tour" was said to be copied: only "Home" leaves.
    say_by_default(&main, &copy, false, false).unwrap();
    free_now(&main, &copy);
    assert_eq!(albums_of(&copy), [(TOUR.to_string(), 2)]);
    assert_eq!(albums_of(&main).len(), 2);
}

#[test]
fn what_leaves_a_copy_goes_before_what_comes() {
    let dir = tempfile::tempdir().unwrap();
    let (main, copy) = a_copy_of_one_album(dir.path());
    say_of_album(&main, &copy, Some("Tour"), Some(false)).unwrap();
    say_of_album(&main, &copy, Some("Home"), Some(true)).unwrap();
    let (gone, new) = (copy.join(TOUR), copy.join("2026/2026-09 Home/C.JPG"));
    let mut brought = false;
    let mut on_event = |event: SyncEvent| {
        if let SyncEvent::Brought(file) = &event
            && file.name == "C.JPG"
        {
            brought = true;
            assert!(!gone.exists());
        }
    };
    let when = rangee_core::now_utc();
    let go_on = AtomicBool::new(false);

    let freed = sync_as_chosen(&main, &copy, &when, &go_on, &mut on_event).unwrap();

    assert!(brought && !freed.stopped);
    assert!(new.exists() && !copy.join(TOUR).exists());
    assert_eq!(albums_of(&main).len(), 3);
}

const LATER: &str = "2026/2026-10 Later";
const OCTOBER: &str = "2026:10:05 10:00:00";

/// Two drives of one library, neither of which holds everything: both hold
/// "Tour", only the first holds "Home", only the second holds "Later".
fn two_drives_of_some_albums(dir: &Path) -> (PathBuf, PathBuf) {
    let (here, there) = two_copies(dir);
    choose(&here, &["Tour", "Home"], &[], false);
    choose(&there, &["Tour", "Later"], &[], false);
    take_in(&here, "H.JPG", SEPTEMBER, &target(2026, 9, "Home"));
    take_in(&there, "L.JPG", OCTOBER, &target(2026, 10, "Later"));
    (here, there)
}

fn sync_chosen(here: &Path, there: &Path) -> Freed {
    let when = rangee_core::now_utc();
    sync_as_chosen(here, there, &when, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

fn one(place: &str, photos: usize) -> (String, usize) {
    (place.to_string(), photos)
}

#[test]
fn two_drives_of_some_albums_each_keep_their_own_and_share_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    take_in(&here, "C.JPG", AUGUST, &target(2026, 8, "Tour"));

    for _ in 0..2 {
        assert!(sync_chosen(&here, &there).left.is_empty());
        assert_eq!(albums_of(&here), [one(TOUR, 3), one(HOME, 1)]);
        assert_eq!(albums_of(&there), [one(TOUR, 3), one(LATER, 1)]);
    }
    assert_eq!(photos_in_trash(&here) + photos_in_trash(&there), 0);
}

#[test]
fn an_album_leaves_either_of_two_drives_of_some_albums() {
    for leaves_here in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (here, there) = two_drives_of_some_albums(dir.path());
        let (leaver, keeper) = match leaves_here {
            true => (&here, &there),
            false => (&there, &here),
        };
        let own = if leaves_here { "Home" } else { "Later" };
        choose(leaver, &[own], &["Tour"], false);

        let freed = sync_chosen(&here, &there);

        assert_eq!(freed.left.len(), 1);
        assert_eq!((&freed.left[0].drive, freed.left[0].photos), (leaver, 2));
        assert!(!leaver.join(TOUR).exists() && !still_leaving(leaver));
        assert!(albums_of(keeper).contains(&one(TOUR, 2)));
        // Not taken for thrown away.
        assert!(sync_chosen(&here, &there).left.is_empty());
        assert!(albums_of(keeper).contains(&one(TOUR, 2)));
        assert_eq!(photos_in_trash(&here) + photos_in_trash(&there), 0);
    }
}

#[test]
fn an_album_that_is_to_leave_both_drives_stays_on_one() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    choose(&here, &["Home"], &["Tour"], false);
    choose(&there, &["Later"], &["Tour"], false);

    for _ in 0..3 {
        sync_chosen(&here, &there);
        assert_eq!(albums_of(&here), [one(TOUR, 2), one(HOME, 1)]);
        assert_eq!(albums_of(&there), [one(LATER, 1)]);
        assert!(here.join(TOUR).join("A.JPG").exists());
    }
    let freed = sync_chosen(&here, &there);
    assert_eq!(freed.left.len(), 1);
    assert_eq!((&freed.left[0].drive, freed.left[0].photos), (&here, 0));
    assert_eq!(freed.left[0].stays, Some(AlbumStays::OnlyHere));
}

#[test]
fn two_drives_exchange_the_albums_they_hold() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    choose(&here, &["Tour", "Later"], &["Home"], false);
    choose(&there, &["Tour", "Home"], &["Later"], false);

    let freed = sync_chosen(&here, &there);

    assert_eq!(albums_of(&here), [one(TOUR, 2), one(LATER, 1)]);
    assert_eq!(albums_of(&there), [one(TOUR, 2), one(HOME, 1)]);
    let told: Vec<(&PathBuf, usize)> = freed
        .left
        .iter()
        .map(|left| (&left.drive, left.photos))
        .collect();
    assert_eq!(told, [(&there, 1), (&here, 1)]);
    assert!(freed.left.iter().all(|left| left.kept.is_empty()));
    assert!(compare(&here, &there).unwrap().is_empty());
}

#[test]
fn a_photo_damaged_on_the_other_drive_stays_on_the_one_worked_on() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    choose(&here, &["Home"], &["Tour"], false);
    let other = there.join(TOUR).join("A.JPG");
    let mut bytes = fs::read(&other).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&other, bytes).unwrap();

    let freed = sync_chosen(&here, &there);

    let kept = [(TOUR.to_string(), "A".to_string(), PhotoStays::Differs)];
    assert_eq!(freed.left[0].kept, kept);
    assert!(here.join(TOUR).join("A.JPG").exists());
    assert!(!here.join(TOUR).join("B.JPG").exists());
}

#[test]
fn an_album_goes_from_drive_to_drive_through_one_that_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = two_drives_of_some_albums(dir.path());
    let third = dir.path().join("third");
    fs::create_dir(&third).unwrap();
    start_copy(&first, &third).unwrap();
    choose(&third, &["Home", "Later"], &[], false);
    choose(&second, &["Later"], &["Tour"], false);

    sync_chosen(&first, &third);
    sync_chosen(&second, &third);
    assert_eq!(albums_of(&third), [one(HOME, 1), one(LATER, 1)]);
    // The third does not hold it: nothing proves it is safe elsewhere.
    assert_eq!(albums_of(&second), [one(TOUR, 2), one(LATER, 1)]);
    sync_chosen(&second, &first);
    assert_eq!(albums_of(&second), [one(LATER, 1)]);
    assert_eq!(albums_of(&first), [one(TOUR, 2), one(HOME, 1)]);
}

#[test]
fn an_album_deleted_from_one_drive_of_some_albums_goes_to_the_trash_of_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    Library::open_or_create(&here)
        .unwrap()
        .trash_album("Tour", &rangee_core::now_utc())
        .unwrap();

    sync_chosen(&here, &there);

    assert_eq!(albums_of(&here), [one(HOME, 1)]);
    assert_eq!(photos_in_trash(&there), 2);
    // An album this drive never held is not one it deleted.
    assert!(albums_of(&there).contains(&one(LATER, 1)));
}

#[test]
fn a_computer_that_went_off_while_albums_left_either_drive_does_not_hold_back_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    for (root, own) in [(&here, "Home"), (&there, "Later")] {
        let text = format!("wait\nkeep Tour\nkeep {own}\n");
        fs::write(root.join(".rangee/ALBUMS"), text).unwrap();
        // What was on its way out is only the rest of files checked before.
        let leaving = root.join(".rangee/leaving/0");
        fs::create_dir_all(&leaving).unwrap();
        fs::write(leaving.join("X.JPG"), b"checked before").unwrap();
    }
    take_in(&here, "C.JPG", AUGUST, &target(2026, 8, "Tour"));

    sync_chosen(&here, &there);

    for root in [&here, &there] {
        assert!(albums_of(root).contains(&one(TOUR, 3)));
        assert!(!root.join(".rangee/leaving").exists());
        let text = fs::read_to_string(root.join(".rangee/ALBUMS")).unwrap();
        assert!(!text.contains("wait"));
    }
}

#[test]
fn an_exchange_that_is_stopped_loses_nothing_and_is_finished_by_the_next_sync() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    choose(&here, &["Tour", "Later"], &["Home"], false);
    choose(&there, &["Tour", "Home"], &["Later"], false);
    let when = rangee_core::now_utc();
    let stop = AtomicBool::new(true);

    let freed = sync_as_chosen(&here, &there, &when, &stop, &mut |_| {}).unwrap();

    assert!(freed.stopped);
    assert_eq!(albums_of(&here), [one(TOUR, 2), one(HOME, 1)]);
    assert_eq!(albums_of(&there), [one(TOUR, 2), one(LATER, 1)]);
    sync_chosen(&here, &there);
    assert_eq!(albums_of(&here), [one(TOUR, 2), one(LATER, 1)]);
    assert_eq!(albums_of(&there), [one(TOUR, 2), one(HOME, 1)]);
}

#[test]
fn an_album_of_either_drive_is_had_on_both() {
    for album in ["Home", "Later"] {
        let dir = tempfile::tempdir().unwrap();
        let (here, there) = two_drives_of_some_albums(dir.path());
        let place = if album == "Home" { HOME } else { LATER };

        have_on_both(&here, &there, album).unwrap();
        sync_chosen(&here, &there);

        for root in [&here, &there] {
            assert!(albums_of(root).contains(&one(place, 1)), "{album}");
        }
        // The other one stays where it was.
        assert_eq!(albums_of(&here).len() + albums_of(&there).len(), 5);
    }
}

#[test]
fn a_drive_that_keeps_all_is_told_nothing_when_an_album_is_to_be_on_both() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());
    have_on_both(&here, &there, "Tour").unwrap();
    for root in [&here, &there] {
        assert!(!root.join(".rangee/ALBUMS").exists());
    }
}

#[test]
fn an_album_deleted_here_only_stays_there_even_when_it_was_to_leave_both() {
    for was_leaving in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (here, there) = two_drives_of_some_albums(dir.path());
        if was_leaving {
            choose(&there, &["Later"], &["Tour"], false);
        }

        have_there_only(&here, &there, "Tour").unwrap();
        sync_chosen(&here, &there);

        assert_eq!(albums_of(&here), [one(HOME, 1)]);
        assert_eq!(albums_of(&there), [one(TOUR, 2), one(LATER, 1)]);
    }
}

#[test]
fn a_drive_that_no_longer_keeps_all_the_albums_keeps_those_it_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_copies(dir.path());

    keep_all(&here, false).unwrap();
    take_in(&there, "L.JPG", OCTOBER, &target(2026, 10, "Later"));
    sync_chosen(&here, &there);
    assert_eq!(albums_of(&here), [one(TOUR, 2)]);
    assert!(!KeptAlbums::read(&here).unwrap().is_whole());

    say_of_album(&there, &here, Some("Tour"), Some(false)).unwrap();
    keep_all(&here, true).unwrap();
    sync_chosen(&here, &there);
    assert!(KeptAlbums::read(&here).unwrap().is_whole());
    assert_eq!(albums_of(&here), [one(TOUR, 2), one(LATER, 1)]);
}

#[test]
fn an_album_about_to_leave_a_drive_and_then_deleted_goes_to_the_trash_of_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (here, there) = two_drives_of_some_albums(dir.path());
    choose(&here, &["Home"], &["Tour"], false);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    Library::open_or_create(&here)
        .unwrap()
        .trash_album("Tour", &rangee_core::now_utc())
        .unwrap();

    sync_chosen(&here, &there);

    assert_eq!(albums_of(&there), [one(TOUR, 0), one(LATER, 1)]);
    assert_eq!(photos_in_trash(&there), 2);
}
