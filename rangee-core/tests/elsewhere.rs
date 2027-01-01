//! What a drive that is not there holds is known from the databases kept on
//! the computer and on the other drives.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use common::{card, import_card, jpeg, raf, show_someone, target};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::elsewhere::{
    Content, FilesElsewhere, FoundElsewhere, Kept, Told, backup_folder, backups, exchange, forget,
    forget_album, remember, search, tell,
};
use rangee_core::import::{Batch, import_batches};
use rangee_core::library_db::Library;
use rangee_core::scan::{SourceFile, scan_card};
use rangee_core::search::Search;

const AUGUST: &str = "2026:08:14 10:00:00";

/// The old drive, with two albums, its card, and a new empty drive.
struct Desk {
    dir: tempfile::TempDir,
    old: Library,
    new: Library,
    card: Vec<SourceFile>,
}

fn desk() -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let mut old = Library::open_or_create(&dir.path().join("old drive")).unwrap();
    let shoot = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("My photo.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    import_card(&mut old, &shoot, &target(2026, 8, "Shoot"));
    let lunch = card(
        &dir.path().join("card 2"),
        &[("DSCF0009.JPG", jpeg(AUGUST, b"nine"))],
    );
    import_card(&mut old, &lunch, &target(2026, 8, "Lunch"));
    let mut card = scan_card(&shoot).unwrap();
    card.extend(scan_card(&lunch).unwrap());
    let new = Library::open_or_create(&dir.path().join("new")).unwrap();
    Desk {
        dir,
        old,
        new,
        card,
    }
}

impl Desk {
    fn computer(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The drive is plugged in a computer that keeps what it knows there.
    fn plug(&self, drive: &Library, computer: &Path, now: i64) -> Vec<String> {
        remember(drive, computer, now).unwrap();
        exchange(computer, drive.root(), &drive.identity().copy).unwrap()
    }

    /// The names of the files of the cards known to be on another drive.
    fn known(&self, computer: &Path) -> Vec<&str> {
        let (files, errors) = FilesElsewhere::read(computer, &self.new.identity().copy);
        assert!(errors.is_empty(), "{errors:?}");
        let there = |file: &&SourceFile| {
            let holder = files.holder(file);
            assert!(holder.is_none_or(|root| root == self.old.root()));
            holder.is_some()
        };
        let mut names: Vec<&str> = (self.card.iter().filter(there))
            .map(|file| file.name.as_str())
            .collect();
        names.sort();
        names
    }
}

const ALL: [&str; 4] = [
    "DSCF0001.JPG",
    "DSCF0001.RAF",
    "DSCF0009.JPG",
    "My photo.JPG",
];

#[test]
fn the_files_of_a_drive_that_is_away_are_known() {
    let mut desk = desk();
    let computer = desk.computer("computer");
    assert!(desk.known(&computer).is_empty());
    remember(&desk.old, &computer, 100).unwrap();
    assert_eq!(desk.known(&computer), ALL);
    // Those of the active drive itself are not elsewhere.
    let (files, _) = FilesElsewhere::read(&computer, &desk.old.identity().copy);
    assert!(desk.card.iter().all(|file| files.holder(file).is_none()));

    // Another photo of the same name is not one of them.
    let known = |file: &SourceFile| {
        let (files, _) = FilesElsewhere::read(&computer, "");
        files.holder(file).is_some()
    };
    let mut other = desk.card[0].clone();
    other.size += 1;
    assert!(!known(&other));
    let mut later = desk.card[0].clone();
    later.taken_at += chrono::TimeDelta::hours(2);
    assert!(known(&later));
    later.modified += Duration::from_secs(60);
    assert!(!known(&later));

    // One in the trash is not to be imported again; once the trash is
    // emptied it may be.
    let album = target(2026, 8, "Lunch");
    let gone = ["DSCF0009".to_string()];
    desk.old
        .trash_photos(&album, &gone, "2026-12-31T10:00:00Z")
        .unwrap();
    remember(&desk.old, &computer, 200).unwrap();
    assert_eq!(desk.known(&computer), ALL);
    desk.old.empty_trash(&album).unwrap();
    remember(&desk.old, &computer, 300).unwrap();
    assert_eq!(
        desk.known(&computer),
        ["DSCF0001.JPG", "DSCF0001.RAF", "My photo.JPG"]
    );
}

#[test]
fn another_computer_learns_it_from_the_new_drive() {
    let desk = desk();
    let (laptop, next) = (desk.computer("laptop"), desk.computer("next laptop"));
    let old = &desk.old.identity().copy;
    assert!(desk.plug(&desk.old, &laptop, 100).is_empty());
    assert!(desk.plug(&desk.new, &laptop, 110).is_empty());
    // The old drive is never seen by the next computer.
    assert_eq!(desk.plug(&desk.new, &next, 120), std::slice::from_ref(old));
    assert_eq!(desk.known(&next), ALL);
    assert!(desk.plug(&desk.new, &next, 130).is_empty());
    // A drive keeps nothing about itself.
    let on_new = desk.new.root().join(".rangee/known-drives");
    assert!(on_new.join(old).exists());
    assert!(!on_new.join(&desk.new.identity().copy).exists());
}

#[test]
fn the_most_recent_wins_and_nothing_is_written_when_nothing_changed() {
    let mut desk = desk();
    let (laptop, next) = (desk.computer("laptop"), desk.computer("next laptop"));
    desk.plug(&desk.old, &laptop, 100);
    desk.plug(&desk.new, &laptop, 110);
    let about = laptop.join(&desk.old.identity().copy).join("ABOUT");
    let before = fs::read_to_string(&about).unwrap();
    desk.plug(&desk.old, &laptop, 150);
    assert_eq!(fs::read_to_string(&about).unwrap(), before);

    let more = card(
        &desk.dir.path().join("card 3"),
        &[("DSCF0010.JPG", jpeg(AUGUST, b"ten"))],
    );
    import_card(&mut desk.old, &more, &target(2026, 8, "Lunch"));
    desk.card.extend(scan_card(&more).unwrap());
    desk.plug(&desk.old, &next, 200);
    // The new drive brings an older one, and takes this one home.
    desk.plug(&desk.new, &next, 210);
    assert_eq!(desk.known(&next).len(), 5);
    desk.plug(&desk.new, &laptop, 220);
    assert_eq!(desk.known(&laptop).len(), 5);

    // Nor does a clock set back hide what changed since.
    let last = card(
        &desk.dir.path().join("card 4"),
        &[("DSCF0011.JPG", jpeg(AUGUST, b"eleven"))],
    );
    import_card(&mut desk.old, &last, &target(2026, 8, "Lunch"));
    desk.card.extend(scan_card(&last).unwrap());
    desk.plug(&desk.old, &laptop, 50);
    desk.plug(&desk.new, &laptop, 60);
    desk.plug(&desk.new, &next, 70);
    assert_eq!(desk.known(&next).len(), 6);
}

#[test]
fn what_is_forgotten_does_not_come_back_from_another_drive() {
    let desk = desk();
    let computer = desk.computer("computer");
    let copy = &desk.old.identity().copy;
    desk.plug(&desk.old, &computer, 100);
    desk.plug(&desk.new, &computer, 110);
    forget_album(&computer, copy, "Lunch", 120).unwrap();
    let shoot = ["DSCF0001.JPG", "DSCF0001.RAF", "My photo.JPG"];
    assert_eq!(desk.known(&computer), shoot);
    desk.plug(&desk.new, &computer, 130);
    assert_eq!(desk.known(&computer), shoot);
    forget(&computer, copy, 140).unwrap();
    desk.plug(&desk.new, &computer, 150);
    assert!(desk.known(&computer).is_empty());
    let kept = Kept::read(&computer, copy).unwrap().unwrap();
    assert!(kept.is_forgotten());
    assert!(!computer.join(copy).join(".rangee/library.db").exists());
    // The drive itself says what it holds.
    desk.plug(&desk.old, &computer, 160);
    assert_eq!(desk.known(&computer), ALL);
    // One never seen has nothing to forget.
    forget(&computer, "unknown", 170).unwrap();
    assert!(!computer.join("unknown").exists());
}

#[test]
fn what_is_not_understood_is_replaced() {
    let desk = desk();
    let computer = desk.computer("computer");
    desk.plug(&desk.old, &computer, 100);
    desk.plug(&desk.new, &computer, 110);
    let folder = computer.join(&desk.old.identity().copy);
    fs::write(folder.join(".rangee/library.db"), "something\n").unwrap();
    let (_, errors) = FilesElsewhere::read(&computer, "");
    assert_eq!(errors.len(), 1);
    // Nor is a drive believed that would write out of the folder.
    fs::write(
        folder.join("ABOUT"),
        "read 999\nname x\nfile 1 ../../stolen\n",
    )
    .unwrap();
    desk.plug(&desk.new, &computer, 120);
    assert_eq!(desk.known(&computer), ALL);
}

#[test]
fn what_else_is_told_goes_along_and_leaves_when_it_is_no_more() {
    let desk = desk();
    let (laptop, next) = (desk.computer("laptop"), desk.computer("next laptop"));
    let copy = &desk.old.identity().copy;
    let place = desk.old.root().display().to_string();
    let picture = desk.dir.path().join("picture");
    fs::write(&picture, b"a picture").unwrap();
    let told = |stamp: &str, pictures: &[&str]| -> Vec<Told> {
        let albums = Told {
            place: "albums".to_string(),
            stamp: stamp.to_string(),
            content: Content::Text(format!("albums {stamp}")),
        };
        let pictures = pictures.iter().map(|name| Told {
            place: format!("pictures/{name}"),
            stamp: "1".to_string(),
            content: Content::File(picture.clone()),
        });
        pictures.chain([albums]).collect()
    };
    remember(&desk.old, &laptop, 100).unwrap();
    tell(&laptop, copy, &place, told("1", &["a", "b"]), 100).unwrap();
    let backup = backup_folder("photos (example.org)");
    tell(
        &laptop,
        &backup,
        "photos (example.org)",
        told("1", &[]),
        100,
    )
    .unwrap();
    desk.plug(&desk.new, &laptop, 110);
    desk.plug(&desk.new, &next, 120);
    let read = |place: &str| fs::read_to_string(next.join(copy).join(place)).ok();
    assert_eq!(read("albums").unwrap(), "albums 1");
    assert_eq!(read("pictures/b").unwrap(), "a picture");
    assert_eq!(backups(&next).unwrap(), ["photos (example.org)"]);

    tell(&laptop, copy, &place, told("2", &["a"]), 200).unwrap();
    forget(&laptop, &backup, 200).unwrap();
    desk.plug(&desk.new, &laptop, 210);
    desk.plug(&desk.new, &next, 220);
    assert_eq!(read("albums").unwrap(), "albums 2");
    assert_eq!(read("pictures/a").unwrap(), "a picture");
    assert_eq!(read("pictures/b"), None);
    assert!(backups(&next).unwrap().is_empty());
    let kept = Kept::read(&next, copy).unwrap().unwrap();
    let places: Vec<&str> = kept.files("pictures/").map(|(place, _)| place).collect();
    assert_eq!(places, ["pictures/a"]);
    // What is told besides does not touch the database.
    assert_eq!(desk.known(&next), ALL);
}

#[test]
fn a_search_finds_the_photos_of_the_drives_that_are_away() {
    let mut desk = desk();
    let computer = desk.computer("computer");
    let album = target(2026, 8, "Shoot");
    let title = Change {
        title: Some("Christmas 1979".to_string()),
        ..Change::default()
    };
    let stems = ["DSCF0001".to_string(), "My photo".to_string()];
    desk.old.annotate(&album, &stems, &title).unwrap();
    remember(&desk.old, &computer, 100).unwrap();
    // Another drive holds the same photos: they count once.
    let mut copy = Library::open_or_create(&desk.dir.path().join("copy")).unwrap();
    import_card(&mut copy, &desk.dir.path().join("card"), &album);
    copy.annotate(&album, &stems, &title).unwrap();
    remember(&copy, &computer, 110).unwrap();
    let look = |words: &str| {
        let words = Search::parse(words).unwrap();
        let (found, errors) = search(&computer, &[&desk.new], &words).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        found
    };
    let drive = |library: &Library| {
        let copy = library.identity().copy.clone();
        (copy, library.root().to_path_buf())
    };
    let shoot = FoundElsewhere {
        album: Some("Shoot".to_string()),
        photos: 2,
        drives: vec![drive(&copy), drive(&desk.old)],
    };
    let mut found = look("christmas");
    found[0].drives.sort_by_key(|(_, root)| root.clone());
    assert_eq!(found, [shoot]);
    assert!(look("easter").is_empty());

    // What the active drive holds too is not elsewhere.
    let (found, _) = search(
        &computer,
        &[&desk.old],
        &Search::parse("christmas").unwrap(),
    )
    .unwrap();
    assert!(found.is_empty());
}

#[test]
fn who_is_named_on_an_open_drive_is_nobody_else_on_those_away() {
    let mut desk = desk();
    let computer = desk.computer("computer");
    let album = target(2026, 8, "Shoot");
    show_someone(&mut desk.old, &album.relative_path(), "DSCF0001", "Zoe");
    remember(&desk.old, &computer, 100).unwrap();
    let look = |open: &Library, typed: &str| {
        let typed = Search::parse(typed).unwrap();
        let (found, errors) = search(&computer, &[open], &typed).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        found.len()
    };
    assert_eq!(look(&desk.new, "person:Zoé"), 1);
    let card = card(
        &desk.dir.path().join("card 3"),
        &[("DSCF0009.JPG", jpeg(AUGUST, b"ten"))],
    );
    let party = target(2026, 8, "Party");
    import_card(&mut desk.new, &card, &party);
    show_someone(&mut desk.new, &party.relative_path(), "DSCF0009", "Zoé");
    assert_eq!(look(&desk.new, "person:Zoé"), 0);
    assert_eq!(look(&desk.new, "person:Zoe"), 1);
}

/// What each drive holds is passed on to the other through the computer.
fn meet(desk: &Desk, computer: &Path) {
    desk.plug(&desk.old, computer, 100);
    desk.plug(&desk.new, computer, 200);
    desk.plug(&desk.old, computer, 300);
}

/// The photos of a card made for the test, all of one day.
fn shot(desk: &Desk, card_name: &str, photos: &[&str]) -> Vec<SourceFile> {
    let files: Vec<(&str, Vec<u8>)> = photos
        .iter()
        .map(|name| (*name, jpeg(AUGUST, name.as_bytes())))
        .collect();
    scan_card(&card(&desk.dir.path().join(card_name), &files)).unwrap()
}

fn batch(album: &str, files: &[SourceFile]) -> Batch {
    Batch {
        album: Some(album.to_string()),
        files: files.to_vec(),
        said: Change::default(),
    }
}

fn import_to(library: &mut Library, batches: Vec<Batch>) -> rangee_core::Result<usize> {
    import_batches(library, batches, &AtomicBool::new(false), &mut |_| {})
        .map(|reports| reports.iter().map(|report| report.files.len()).sum())
}

/// The drive that has another album of that name.
fn refused<T>(result: rangee_core::Result<T>) -> PathBuf {
    match result.err() {
        Some(Error::AlbumNamedElsewhere { drive, .. }) => drive,
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_album_is_made_with_the_name_of_one_on_a_drive_that_is_away() {
    let mut desk = desk();
    let computer = desk.computer("computer");
    let others = shot(&desk, "card 3", &["DSCF0100.JPG", "DSCF0101.JPG"]);
    let old = desk.old.root().to_path_buf();
    // Nothing is known of the old drive yet.
    assert!(desk.new.can_import_to("Shoot", &others).is_ok());
    meet(&desk, &computer);

    let batches = vec![batch("Garden", &others[..1]), batch("Shoot", &others[1..])];
    assert_eq!(refused(import_to(&mut desk.new, batches)), old);
    assert!(desk.new.album_paths().unwrap().is_empty());
    assert_eq!(refused(desk.new.can_import_to("SHOOT", &others)), old);
    assert_eq!(refused(desk.new.create_album(2026, 8, "Lunch")), old);

    // To the album it has, the old drive takes any photo.
    assert_eq!(
        import_to(&mut desk.old, vec![batch("Shoot", &others)]).unwrap(),
        2
    );
    // With one of its photos, it is the same album.
    let mut same = others.clone();
    same.push(desk.card[0].clone());
    assert_eq!(
        import_to(&mut desk.new, vec![batch("Shoot", &same)]).unwrap(),
        3
    );
}

#[test]
fn no_album_takes_the_name_of_one_on_a_drive_that_is_away() {
    let mut desk = desk();
    let computer = desk.computer("computer");
    let others = shot(&desk, "card 3", &["DSCF0100.JPG", "DSCF0101.JPG"]);
    import_to(&mut desk.new, vec![batch("Garden", &others)]).unwrap();
    meet(&desk, &computer);
    let old = desk.old.root().to_path_buf();
    let new = desk.new.root().to_path_buf();

    assert_eq!(refused(desk.new.rename_album("Garden", "Lunch")), old);
    assert_eq!(refused(desk.old.rename_album("Lunch", "garden")), new);
    let garden = desk.new.folders_of_album("Garden").unwrap().remove(0);
    let one = ["DSCF0100".to_string()];
    assert_eq!(
        refused(desk.new.move_photos(&garden, &one, Some("Shoot"))),
        old
    );
    assert_eq!(
        desk.new
            .photos_in_album(&garden.relative_path())
            .unwrap()
            .len(),
        2
    );

    // Named otherwise, then as before while the other drive is away.
    desk.new.rename_album("Garden", "Park").unwrap();
    desk.new.rename_album("Park", "Garden").unwrap();

    // Once the other drive is forgotten, its names are free.
    forget(&computer, &desk.old.identity().copy, 400).unwrap();
    desk.plug(&desk.new, &computer, 500);
    desk.new.rename_album("Garden", "Lunch").unwrap();
}
