//! Nothing on a locked drive is changed: it is looked at only.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use common::{card, import_card, jpeg, picture, raf, target};
use rangee_core::albums::Change;
use rangee_core::folder_db::FolderDb;
use rangee_core::import::{Batch, import_batches};
use rangee_core::library_db::{Library, PositionChoice};
use rangee_core::quality::fill_measures;
use rangee_core::scan::scan_card;
use rangee_core::sync::{start_copy, sync};
use rangee_core::verify::verify_album;
use rangee_core::{Error, keyword_tree, lens_ratio, lock};

const AUGUST: &str = "2026:08:14 10:00:00";
const NOW: &str = "2026-08-20T10:00:00Z";

/// A drive with an album: a photo to look at, one marked, and one in the
/// trash.
fn drive(dir: &Path) -> Library {
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let shoot = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", picture(64, 48, [90, 120, 40], 1)),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
            ("DSCF0002.RAF", raf(AUGUST, b"raw two")),
            ("DSCF0003.JPG", jpeg(AUGUST, b"three")),
        ],
    );
    let album = target(2026, 8, "Shoot");
    import_card(&mut library, &shoot, &album);
    library
        .trash_photos(&album, &names(&["DSCF0003"]), NOW)
        .unwrap();
    library
        .mark_photos(&album, &names(&["DSCF0002"]), true)
        .unwrap();
    library
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// Every file under a folder with what it holds, but the index of the drive
/// and what tells it is locked.
fn all_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(dir) = left.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            let name = name.replace('\\', "/");
            if path.is_dir() {
                left.push(path);
            } else if !name.starts_with(".rangee/library.db") && name != ".rangee/LOCKED" {
                found.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    found
}

fn is_refused<T>(done: Result<T, Error>, root: &Path) {
    match done {
        Err(Error::DriveLocked(drive)) => assert_eq!(drive, root),
        Err(other) => panic!("another reason: {other}"),
        Ok(_) => panic!("it was done"),
    }
}

#[test]
fn nothing_the_user_does_changes_a_locked_drive() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = drive(dir.path());
    let root = library.root().to_path_buf();
    let album = target(2026, 8, "Shoot");
    let album_dir = library.album_dir(&album);
    let one = names(&["DSCF0001"]);
    let go = AtomicBool::new(false);
    lock::set(&root, true).unwrap();
    let before = all_files(&root);

    let stars = Change {
        stars: Some(4),
        ..Change::default()
    };
    is_refused(library.annotate(&album, &one, &stars), &root);
    is_refused(library.mark_photos(&album, &one, true), &root);
    is_refused(library.trash_marked(&album, NOW), &root);
    is_refused(library.trash_photos(&album, &one, NOW), &root);
    is_refused(library.restore_photos(&album, &names(&["DSCF0003"])), &root);
    is_refused(library.empty_trash(&album), &root);
    is_refused(library.move_photos(&album, &one, Some("Other")), &root);
    is_refused(library.create_album(2026, 9, "Other"), &root);
    is_refused(library.rename_album("Shoot", "Other"), &root);
    is_refused(library.trash_album("Shoot", NOW), &root);
    let choice = (
        album.relative_path(),
        "DSCF0001".to_string(),
        PositionChoice::ByHand((48.0, 2.0)),
    );
    is_refused(library.decide_positions(&[choice]), &root);
    is_refused(lens_ratio::give(&root, "A lens", 1.6), &root);
    is_refused(keyword_tree::change(&root, |_| ()), &root);
    is_refused(fill_measures(&album_dir, &go, &mut |_, _| {}), &root);

    let more = card(
        &dir.path().join("card 2"),
        &[("DSCF0009.JPG", jpeg(AUGUST, b"nine"))],
    );
    for name in [Some("Shoot"), Some("Other"), None] {
        let batch = Batch {
            album: name.map(str::to_string),
            files: scan_card(&more).unwrap(),
            said: Change::default(),
        };
        is_refused(
            import_batches(&mut library, vec![batch], &go, &mut |_| {}),
            &root,
        );
    }

    // Reading all of it again, as when it is plugged in, changes no more.
    library.rebuild().unwrap();
    assert!(before == all_files(&root), "the drive changed");
}

#[test]
fn a_locked_drive_can_be_looked_at_checked_and_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = drive(dir.path());
    let root = library.root().to_path_buf();
    let album = target(2026, 8, "Shoot");
    let album_dir = library.album_dir(&album);
    lock::set(&root, true).unwrap();
    assert!(lock::is_locked(&root));

    let photos = library.photos_in_album(&album.relative_path()).unwrap();
    assert_eq!(photos.len(), 2);
    assert_eq!(library.trashed_photos(&album).unwrap().len(), 1);
    let checked = verify_album(&album_dir, None, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!((checked.intact, checked.problems.len()), (3, 0));

    lock::set(&root, false).unwrap();
    assert!(!lock::is_locked(&root));
    // Unlocking twice is no error.
    lock::set(&root, false).unwrap();
    library
        .mark_photos(&album, &names(&["DSCF0001"]), true)
        .unwrap();
}

#[test]
fn a_sync_is_refused_when_either_drive_is_locked() {
    let dir = tempfile::tempdir().unwrap();
    let library = drive(dir.path());
    let here = library.root().to_path_buf();
    let there = dir.path().join("copy");
    fs::create_dir(&there).unwrap();
    start_copy(&here, &there).unwrap();
    let go = AtomicBool::new(false);
    for locked in [&here, &there] {
        lock::set(locked, true).unwrap();
        let before = all_files(&there);
        is_refused(sync(&here, &there, NOW, &go, &mut |_| {}), locked);
        assert!(before == all_files(&there), "the copy changed");
        lock::set(locked, false).unwrap();
    }
    let synced = sync(&here, &there, NOW, &go, &mut |_| {}).unwrap();
    assert!(synced != Default::default());
}

#[test]
fn an_xmp_file_changed_meanwhile_is_read_once_the_drive_is_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = drive(dir.path());
    let root = library.root().to_path_buf();
    let album = target(2026, 8, "Shoot");
    let album_dir = library.album_dir(&album);
    let one = names(&["DSCF0001"]);
    let titled = |title: &str| Change {
        title: Some(title.to_string()),
        ..Change::default()
    };
    library.annotate(&album, &one, &titled("Before")).unwrap();
    lock::set(&root, true).unwrap();
    let xmp = album_dir.join("DSCF0001.xmp");
    let text = fs::read_to_string(&xmp).unwrap();
    fs::write(&xmp, text.replace("Before", "Written by another program")).unwrap();

    let title = || {
        let folder = FolderDb::open_or_create(&album_dir).unwrap();
        folder.annotations_of("DSCF0001").unwrap().title
    };
    library.sync().unwrap();
    assert_eq!(title(), "Before");
    lock::set(&root, false).unwrap();
    library.sync().unwrap();
    assert_eq!(title(), "Written by another program");
}
