//! Two copies of a library are compared without anything being written.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{card, import_card, jpeg, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::folder_db::Said;
use rangee_core::identity::Identity;
use rangee_core::library_db::Library;
use rangee_core::sync::{Brought, Differences, FileAt, SaidOf, SyncEvent, bring_across, compare};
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
    // The other copy opens with them, as Rangée opens any drive.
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
