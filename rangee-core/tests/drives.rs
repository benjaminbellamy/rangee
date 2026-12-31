//! Two drives open together that hold files of the same names: each photo
//! stays told apart, and is counted once.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::path::Path;

use chrono::NaiveDate;
use common::{card, import_card, jpeg_taken_with, target};
use rangee_core::albums::Change;
use rangee_core::drives::{Folder, OpenDrives};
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
