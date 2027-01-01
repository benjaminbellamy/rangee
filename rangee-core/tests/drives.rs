//! Two drives open together that hold files of the same names: each photo
//! stays told apart, and is counted once.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::path::Path;

use chrono::NaiveDate;
use common::{card, import_card, jpeg_taken_with, show_someone, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::drives::{Folder, OpenDrives, can_start_in, was_a_drive};
use rangee_core::identity::Identity;
use rangee_core::library_db::{AlbumTarget, Library, PositionChoice};
use rangee_core::search::Search;

const NOW: &str = "2026-08-20T10:00:00Z";
const DAY: &str = "2026/2026-08/2026-08-14";

/// A drive with one photo filed by day and two in an album. The files have
/// the same names on every drive, and are other photos.
fn drive(dir: &Path, name: &str, album: &str) -> Library {
    let mut library = Library::open_or_create(&dir.join(name)).unwrap();
    let photo = |hour: u32, what: &str| {
        jpeg_taken_with(
            &format!("2026:08:14 {hour}:00:00"),
            ("FUJIFILM", "X-T4"),
            "XF23mm",
            if what.len() > 3 { 200 } else { 400 },
        )
        .into_iter()
        .chain(format!("{name} {what}").into_bytes())
        .collect::<Vec<u8>>()
    };
    let day = card(
        &dir.join(format!("{name} card")),
        &[("DSCF0001.JPG", photo(10, "day"))],
    );
    let filed = AlbumTarget::Day(NaiveDate::from_ymd_opt(2026, 8, 14).unwrap());
    import_card(&mut library, &day, &filed);
    let party = card(
        &dir.join(format!("{name} card 2")),
        &[
            ("DSCF0001.JPG", photo(11, "party")),
            ("DSCF0002.JPG", photo(12, "party too")),
        ],
    );
    import_card(&mut library, &party, &target(2026, 8, album));
    library
}

/// Two drives: one with the album Lake, one with the album Hill.
fn two(dir: &Path) -> (OpenDrives, Folder, Folder) {
    let (first, second) = (drive(dir, "first", "Lake"), drive(dir, "second", "Hill"));
    let folders = [&first, &second].map(|library| Folder::new(library.root(), DAY));
    let mut drives = OpenDrives::from(first);
    drives.add(second);
    let [here, there] = folders;
    (drives, here, there)
}

fn stars(stars: u8) -> Change {
    Change {
        stars: Some(stars),
        ..Change::default()
    }
}

#[test]
fn photos_of_one_name_are_told_apart_by_their_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (drives, here, there) = two(dir.path());
    let day = AlbumTarget::from_relative_path(DAY).unwrap();
    assert_ne!(here, there);
    assert_eq!(here.path(), there.path());
    assert_eq!(
        drives.folders(&[day]).unwrap(),
        [here.clone(), there.clone()]
    );

    let day = drives.photos_in_album(DAY).unwrap();
    let told: Vec<_> = day
        .iter()
        .map(|photo| (photo.album.clone(), photo.stem.as_str()))
        .collect();
    assert_eq!(
        told,
        [(here.clone(), "DSCF0001"), (there.clone(), "DSCF0001")]
    );
    // Each leads to its own file.
    let read = |folder: &Folder| std::fs::read(folder.dir().join("DSCF0001.JPG")).unwrap();
    assert!(read(&here).ends_with(b"first day"));
    assert!(read(&there).ends_with(b"second day"));

    // One folder of one drive holds its own photo only.
    let only = drives.photos_in(&there).unwrap();
    assert_eq!(only.len(), 1);
    assert_eq!(only[0].album, there);
}

#[test]
fn what_both_drives_hold_is_counted_together() {
    let dir = tempfile::tempdir().unwrap();
    let (drives, _, _) = two(dir.path());
    let day = NaiveDate::from_ymd_opt(2026, 8, 14).unwrap();

    let albums = drives.albums().unwrap();
    let told: Vec<_> = albums
        .iter()
        .map(|album| (album.target.relative_path(), album.photos))
        .collect();
    assert_eq!(
        told,
        [
            ("2026/2026-08 Hill".to_string(), 2),
            ("2026/2026-08 Lake".to_string(), 2),
            (DAY.to_string(), 2),
        ]
    );
    assert_eq!(drives.years().unwrap(), [(2026, 6)]);
    assert_eq!(drives.months().unwrap(), [(2026, 8, 6)]);
    assert_eq!(drives.days().unwrap(), [(day, 6)]);
    assert_eq!(drives.cameras().unwrap().0.len(), 1);
    assert_eq!(drives.cameras().unwrap().0[0].1, 6);
    assert_eq!(drives.lenses().unwrap().len(), 1);
    assert_eq!(drives.lenses().unwrap()[0].2, 6);

    let mut newest = drives.photos_newest_first().unwrap();
    assert_eq!(newest.len(), 6);
    newest.reverse();
    assert_eq!(newest, drives.photos_on_day(day).unwrap());
}

#[test]
fn what_is_said_of_a_photo_is_not_said_of_the_other_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut drives, here, there) = two(dir.path());
    let filed = AlbumTarget::from_relative_path(DAY).unwrap();
    let one = ["DSCF0001".to_string()];
    for (folder, given) in [(&here, 2), (&there, 5)] {
        let library = drives.holding_mut(folder).unwrap();
        library.annotate(&filed, &one, &stars(given)).unwrap();
    }
    let said: Vec<_> = drives
        .annotated()
        .unwrap()
        .into_iter()
        .map(|(folder, _, said)| (folder, said.stars))
        .collect();
    assert_eq!(said, [(here.clone(), 2), (there.clone(), 5)]);

    let found = drives
        .photos_matching(&Search::parse("stars:5").unwrap())
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].album, there);

    let choice = PositionChoice::ByHand((48.85, 2.35));
    drives
        .decide_positions(&[(there.clone(), one[0].clone(), choice)])
        .unwrap();
    let position = |folder| drives.photos_in(folder).unwrap()[0].position;
    assert_eq!(position(&here), None);
    assert_eq!(position(&there), Some((48.85, 2.35)));
}

#[test]
fn a_photo_in_the_trash_of_a_drive_stays_on_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let (mut drives, here, there) = two(dir.path());
    let filed = AlbumTarget::from_relative_path(DAY).unwrap();
    let one = ["DSCF0001".to_string()];
    let library = drives.holding_mut(&there).unwrap();
    library.trash_photos(&filed, &one, NOW).unwrap();

    assert_eq!(
        drives.photos_in_trash().unwrap().photos,
        [(there.clone(), one[0].clone())]
    );
    assert_eq!(drives.trashed_photos(&there).unwrap().len(), 1);
    assert!(drives.trashed_photos(&here).unwrap().is_empty());
    let left = drives.photos_in_album(DAY).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].album, here);
}

#[test]
fn one_drive_alone_answers_as_its_library_does() {
    let dir = tempfile::tempdir().unwrap();
    let library = drive(dir.path(), "only", "Lake");
    let rows = library.photos_newest_first().unwrap();
    let albums = library.albums().unwrap();
    let drives = OpenDrives::from(library);
    let told = drives.photos_newest_first().unwrap();
    assert_eq!(told.len(), rows.len());
    for (told, row) in told.iter().zip(&rows) {
        assert_eq!(told.album.path(), row.album);
        assert_eq!((&told.stem, &told.taken_at), (&row.stem, &row.taken_at));
    }
    assert_eq!(drives.albums().unwrap().len(), albums.len());
    // A folder of a drive that is not open is told, not taken for another.
    let away = Folder::new(dir.path().join("away"), DAY);
    assert!(drives.photos_in(&away).is_err());
}

#[test]
fn a_drive_is_opened_chosen_and_closed_beside_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let (mut drives, here, there) = two(dir.path());
    let roots = |drives: &OpenDrives| -> Vec<_> {
        let libraries = drives.libraries();
        libraries.map(|one| one.root().to_path_buf()).collect()
    };
    let (first, second) = (here.drive().to_path_buf(), there.drive().to_path_buf());
    assert_eq!(roots(&drives), [first.clone(), second.clone()]);
    assert!(drives.is_open(&second));

    drives.put_first(&second);
    assert_eq!(drives.importing().root(), second);
    assert_eq!(roots(&drives), [second.clone(), first.clone()]);

    let drives = drives.without(&second).unwrap();
    assert_eq!(roots(&drives), std::slice::from_ref(&first));
    assert!(!drives.is_open(&second));
    // Its photos left with it.
    assert_eq!(drives.photos_in_album(DAY).unwrap().len(), 1);
    assert!(drives.without(&first).is_none());
}

#[test]
fn a_copy_takes_the_place_of_the_drive_it_is_a_copy_of() {
    let dir = tempfile::tempdir().unwrap();
    let (mut drives, here, there) = two(dir.path());
    let copy = dir.path().join("copy");
    // The same library under a copy name of its own.
    std::fs::create_dir_all(copy.join(".rangee")).unwrap();
    let library = Identity::read(here.drive()).unwrap().unwrap().library;
    let identity = format!("library {library}\ncopy {}\n", "0".repeat(32));
    std::fs::write(copy.join(".rangee/IDENTITY"), identity).unwrap();
    drives.add(Library::open_or_create(&copy).unwrap());
    assert!(drives.is_open(&copy));
    assert!(!drives.is_open(here.drive()));
    assert!(drives.is_open(there.drive()));
    // Only the photo of the other drive is left: this copy is empty.
    assert_eq!(drives.photos_in_album(DAY).unwrap().len(), 1);
}

#[test]
fn what_two_drives_have_in_common_counts_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut drives, here, there) = two(dir.path());
    for (folder, word) in [(&here, "boat"), (&there, "Boat")] {
        let filed = AlbumTarget::from_relative_path(folder).unwrap();
        let library = drives.holding_mut(folder).unwrap();
        let change = Change {
            add_keywords: vec![word.to_string()],
            ..Change::default()
        };
        let stems = ["DSCF0001".to_string()];
        library.annotate(&filed, &stems, &change).unwrap();
    }
    let counts = drives.counts("en").unwrap();
    assert_eq!((counts.albums, counts.cameras, counts.lenses), (2, 1, 1));
    assert_eq!(counts.keywords, 1);
}

#[test]
fn a_new_drive_starts_only_where_nothing_is() {
    let dir = tempfile::tempdir().unwrap();
    // A disk just formatted, that something was once deleted from.
    let disk = dir.path().join("disk");
    for name in ["lost+found", ".Trash-1000"] {
        std::fs::create_dir_all(disk.join(name)).unwrap();
    }
    can_start_in(&disk).unwrap();
    // One that Windows and macOS have seen.
    for name in ["$RECYCLE.BIN", "System Volume Information", ".Trashes"] {
        std::fs::create_dir(disk.join(name)).unwrap();
    }
    for name in [".DS_Store", "._.Trashes", "Desktop.ini"] {
        std::fs::write(disk.join(name), b"").unwrap();
    }
    can_start_in(&disk).unwrap();

    std::fs::write(disk.join("a letter"), b"mine").unwrap();
    assert!(matches!(can_start_in(&disk), Err(Error::NotEmpty(_))));

    let full = drive(dir.path(), "Full", "Rome");
    assert!(matches!(can_start_in(full.root()), Err(Error::NotEmpty(_))));
    let inside = full.root().join("new");
    std::fs::create_dir(&inside).unwrap();
    assert!(matches!(can_start_in(&inside), Err(Error::InALibrary(_))));
}

#[test]
fn a_drive_that_lost_its_list_is_told_from_a_folder_of_photos() {
    let dir = tempfile::tempdir().unwrap();
    let rome = drive(dir.path(), "Ours", "Rome");
    let root = rome.root().to_path_buf();
    drop(rome);
    std::fs::remove_dir_all(root.join(".rangee")).unwrap();
    assert!(was_a_drive(&root).unwrap());
    // Its hidden folder alone tells too.
    let bare = dir.path().join("bare");
    std::fs::create_dir_all(bare.join(".rangee")).unwrap();
    assert!(was_a_drive(&bare).unwrap());

    let old = dir.path().join("old");
    std::fs::create_dir_all(old.join("2015/Italy")).unwrap();
    std::fs::write(old.join("2015/Italy/1.JPG"), b"one").unwrap();
    assert!(!was_a_drive(&old).unwrap());
    // Nor is the folder a drive is in, nor an album of it.
    assert!(!was_a_drive(dir.path()).unwrap());
    let mut again = Library::open_or_create(&root).unwrap();
    again.sync().unwrap();
    let album = root.join(again.albums().unwrap()[0].target.relative_path());
    assert!(!was_a_drive(&album).unwrap());
}

#[test]
fn someone_named_on_one_drive_is_not_who_is_nearly_called_so_on_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = drive(dir.path(), "first", "Lake");
    let mut second = drive(dir.path(), "second", "Hill");
    show_someone(&mut first, DAY, "DSCF0001", "Zoé");
    show_someone(&mut second, DAY, "DSCF0001", "Zoe");
    let [here, there] = [&first, &second].map(|library| Folder::new(library.root(), DAY));
    let mut drives = OpenDrives::from(first);
    drives.add(second);
    let found = |typed: &str| -> Vec<Folder> {
        let found = drives.photos_matching(&Search::parse(typed).unwrap());
        found.unwrap().into_iter().map(|one| one.album).collect()
    };
    assert_eq!(found("person:Zoé"), std::slice::from_ref(&here));
    assert_eq!(found("person:zoe"), std::slice::from_ref(&there));
    // Nobody is called that: both nearly are.
    assert_eq!(found("person:zoè"), [here, there]);
}
