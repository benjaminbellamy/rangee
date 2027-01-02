// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use chrono::TimeDelta;
use common::{card, import_card, jpeg, jpeg_at, on_card, picture, raf, raf_holding, target};
use rangee_core::Error;
use rangee_core::album_memory::{DriveAlbums, files_to_show};
use rangee_core::albums::{Change, OtherSidecarRule, taken_from_other};
use rangee_core::alike::USUAL_DIFFERENCE;
use rangee_core::card_cleanup::{KeepReason, delete_verified_from_card};
use rangee_core::describe::Described;
use rangee_core::faces::{ClearFace, SIGNATURE_LENGTH};
use rangee_core::folder_db::{FileRecord, FolderDb, KeptFace, PositionOrigin, Said, SaidOfFace};
use rangee_core::glance::{card_glance, drive_glance};
use rangee_core::groups::borrow_positions;
use rangee_core::import::{
    Batch, ImportEvent, Outcome, earliest_month, import, import_batches, import_sorted,
};
use rangee_core::library_db::{
    DiscrepancyKind, FaceKey, FaceSet, Library, ListedFace, NamedPerson, PositionChoice,
    Whereabouts,
};
use rangee_core::memories::{Eye, Subject, memory_of, photos_of, photos_to_remember};
use rangee_core::mosaic;
use rangee_core::places::{PlaceKey, PlaceName};
use rangee_core::publish::Published;
use rangee_core::quality::{
    Looking, Measures, erase, fill, fill_among, fill_measures, missing, missing_measures,
};
use rangee_core::scan::{Kind, Takes, scan_card, scan_folder};
use rangee_core::tally::DriveSeen;
use rangee_core::thumbs::{ThumbStore, fill_thumbnails, missing_thumbnails};
use rangee_core::verify::{Problem, verify_album};
use rangee_core::xmp::{Annotations, Label, read_sidecar, to_xmp, write_sidecar};

const AUGUST: &str = "2026:08:12 20:22:40";

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// One of the portraits kept for these tests.
fn portrait(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/faces/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read(path).unwrap()
}

/// Keeps the file from being read, for as long as what is given back lasts.
#[cfg(unix)]
fn closed(file: &Path) -> fs::File {
    use std::os::unix::fs::PermissionsExt;
    let open = fs::File::open(file).unwrap();
    open.set_permissions(fs::Permissions::from_mode(0o000))
        .unwrap();
    open
}

/// Keeps the file from being read, for as long as what is given back lasts.
#[cfg(windows)]
fn closed(file: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut alone = fs::OpenOptions::new();
    alone.read(true).share_mode(0).open(file).unwrap()
}

#[test]
fn import_builds_the_tree_and_a_manifest_sha256sum_accepts() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.MOV", b"a video".to_vec()),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    let files = scan_card(&card_root).unwrap();
    assert_eq!(earliest_month(&files), Some((2026, 8)));
    let report = import(
        &mut library,
        files,
        &target(2026, 8, "Poudenas"),
        &never(),
        &mut |_| {},
    )
    .unwrap();

    assert!(report.completed());
    let album = root.join("2026").join("2026-08 Poudenas");
    assert_eq!(report.album_dir, album);
    // The raw file is out of the way, in its own subfolder.
    assert_eq!(names_in(&album), ["DSCF0001.JPG", "DSCF0002.MOV", "raw"]);
    assert_eq!(names_in(&album.join("raw")), ["DSCF0001.RAF"]);
    assert_eq!(
        fs::read(album.join("raw/DSCF0001.RAF")).unwrap(),
        raf(AUGUST, b"raw one")
    );
    assert_eq!(
        names_in(&album.join(".rangee")),
        ["SHA256SUMS", "STATE", "folder.db", "thumbs.db"]
    );
    // The card is untouched.
    assert_eq!(names_in(&card_root.join("DCIM").join("100_FUJI")).len(), 3);

    let check = Command::new("sha256sum")
        .args(["--check", "--strict", "SHA256SUMS"])
        .current_dir(album.join(".rangee"))
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    assert_eq!(String::from_utf8_lossy(&check.stdout).lines().count(), 3);
    assert_eq!(library.file_count().unwrap(), 3);
}

#[test]
fn a_jpeg_and_a_raw_with_the_same_base_name_are_one_photo() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let report = import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));

    let files = FolderDb::open_or_create(&report.album_dir)
        .unwrap()
        .files()
        .unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!((files[0].kind, files[1].kind), (Kind::Jpeg, Kind::Raw));
    for file in &files {
        assert_eq!(file.stem, "DSCF0001");
        assert_eq!(file.taken_at, "2026-08-12T20:22:40");
        assert!(file.dated);
    }
}

#[test]
fn a_file_without_a_date_is_flagged_and_uses_its_modification_time() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("IMG.JPG", b"no exif".to_vec())],
    );

    let files = scan_card(&card_root).unwrap();

    assert_eq!(files.len(), 1);
    assert!(!files[0].dated);
    let modified: chrono::DateTime<chrono::Local> = files[0].modified.into();
    assert_eq!(files[0].taken_at, modified.naive_local());
}

#[test]
fn verify_reports_exactly_the_file_that_changed() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
            ("DSCF0003.JPG", jpeg(AUGUST, b"three")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;

    let clean = verify_album(&album, None, &never(), &mut |_| {}).unwrap();
    assert_eq!((clean.intact, clean.problems.len()), (3, 0));

    let damaged = album.join("DSCF0002.JPG");
    let mut bytes = fs::read(&damaged).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    fs::write(&damaged, bytes).unwrap();
    fs::remove_file(album.join("DSCF0003.JPG")).unwrap();
    fs::write(album.join("stray.txt"), b"not imported").unwrap();

    let report = verify_album(&album, None, &never(), &mut |_| {}).unwrap();

    assert_eq!(report.intact, 1);
    assert_eq!(
        report.problems,
        [
            (damaged, Problem::ChecksumMismatch),
            (album.join("DSCF0003.JPG"), Problem::Missing),
        ]
    );
    assert_eq!(report.untracked, [album.join("stray.txt")]);
}

#[test]
fn a_verification_does_not_tell_the_xmp_files_of_the_photos_as_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    // The one of the photo, the one darktable writes for a file, and the
    // one of a photo that is not there.
    for name in ["DSCF0001.xmp", "DSCF0001.JPG.xmp", "DSCF0009.xmp"] {
        fs::write(album.join(name), b"<x/>").unwrap();
    }

    let report = verify_album(&album, None, &never(), &mut |_| {}).unwrap();

    assert_eq!(report.untracked, [album.join("DSCF0009.xmp")]);
}

#[test]
fn a_resumed_verification_skips_what_was_already_checked() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;

    let started = "2000-01-01T00:00:00Z";
    let first = verify_album(&album, Some(started), &never(), &mut |_| {}).unwrap();
    let resumed = verify_album(&album, Some(started), &never(), &mut |_| {}).unwrap();

    assert_eq!((first.intact, first.skipped), (1, 0));
    assert_eq!((resumed.intact, resumed.skipped), (0, 1));
}

#[test]
fn importing_the_same_card_twice_copies_nothing_the_second_time() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let first = import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));

    // Even into another album: the content is already in the library.
    let second = import_card(&mut library, &card_root, &target(2026, 8, "Again"));

    assert_eq!(second.files.len(), 2);
    for file in &second.files {
        let Outcome::AlreadyInLibrary { existing } = &file.outcome else {
            panic!("{:?} was not recognised", file.source.name);
        };
        assert_eq!(existing, &first.album_dir.join(&file.source.name));
    }
    assert!(!root.join("2026").join("2026-08 Again").exists());
    assert_eq!(library.file_count().unwrap(), 2);
}

#[test]
fn two_different_files_with_the_same_name_are_both_kept() {
    let dir = tempfile::tempdir().unwrap();
    let first_card = card(
        &dir.path().join("card1"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"first camera"))],
    );
    // Differs only by case, which Windows and macOS would not tell apart.
    let second_card = card(
        &dir.path().join("card2"),
        &[("dscf0001.jpg", jpeg(AUGUST, b"second camera"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album_target = target(2026, 8, "Shoot");
    import_card(&mut library, &first_card, &album_target);

    let report = import_card(&mut library, &second_card, &album_target);

    let Outcome::Copied {
        destination,
        renamed,
        ..
    } = &report.files[0].outcome
    else {
        panic!("not copied: {:?}", report.files[0].outcome);
    };
    assert!(renamed);
    assert_eq!(destination, &report.album_dir.join("dscf0001-2.jpg"));
    assert_eq!(
        fs::read(report.album_dir.join("DSCF0001.JPG")).unwrap(),
        jpeg(AUGUST, b"first camera")
    );
    assert_eq!(
        fs::read(destination).unwrap(),
        jpeg(AUGUST, b"second camera")
    );
    let verified = verify_album(&report.album_dir, None, &never(), &mut |_| {}).unwrap();
    assert_eq!((verified.intact, verified.problems.len()), (2, 0));
}

#[test]
fn album_names_must_be_portable_and_not_collide_by_case() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let other_card = card(
        &dir.path().join("card2"),
        &[("DSCF0009.JPG", jpeg(AUGUST, b"nine"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();

    let invalid = import(
        &mut library,
        scan_card(&card_root).unwrap(),
        &target(2026, 8, "a/b"),
        &never(),
        &mut |_| {},
    );
    assert!(matches!(invalid, Err(Error::InvalidAlbumName { .. })));

    import_card(&mut library, &card_root, &target(2026, 8, "Concert"));
    let collision = import(
        &mut library,
        scan_card(&other_card).unwrap(),
        &target(2026, 8, "concert"),
        &never(),
        &mut |_| {},
    );
    assert!(matches!(collision, Err(Error::AlbumNameCollision { .. })));
}

#[test]
fn card_cleanup_deletes_only_what_is_proven_safe() {
    let dir = tempfile::tempdir().unwrap();
    let first_card = card(
        &dir.path().join("card1"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"known"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album_target = target(2026, 8, "Shoot");
    import_card(&mut library, &first_card, &album_target);

    let card_root = card(
        &dir.path().join("card2"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"same name, other content")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"copied")),
            ("DSCF0003.JPG", jpeg(AUGUST, b"touched after the copy")),
            ("DSCF0004.JPG", jpeg(AUGUST, b"unreadable")),
            ("DSCF0005.JPG", jpeg(AUGUST, b"known")),
        ],
    );
    let files = scan_card(&card_root).unwrap();
    let unreadable = on_card(&card_root, "DSCF0004.JPG");
    let _closed = closed(&unreadable);
    let report = import(&mut library, files, &album_target, &never(), &mut |_| {}).unwrap();
    assert!(report.completed());
    let touched = on_card(&card_root, "DSCF0003.JPG");
    fs::write(&touched, b"rewritten on the card").unwrap();

    // Two copied and one already on the drive: what deleting is offered for.
    let cleanup = delete_verified_from_card(std::slice::from_ref(&report));

    assert_eq!(
        cleanup.deleted,
        [
            on_card(&card_root, "DSCF0002.JPG"),
            on_card(&card_root, "DSCF0005.JPG"),
        ]
    );
    assert_eq!(
        cleanup.kept,
        [
            (on_card(&card_root, "DSCF0001.JPG"), KeepReason::Renamed),
            (touched.clone(), KeepReason::ChangedOnCard),
            (unreadable.clone(), KeepReason::CopyFailed),
        ]
    );
    assert_eq!(
        names_in(&card_root.join("DCIM").join("100_FUJI")),
        ["DSCF0001.JPG", "DSCF0003.JPG", "DSCF0004.JPG"]
    );
    // What left the card is intact in the album.
    assert_eq!(
        fs::read(report.album_dir.join("DSCF0002.JPG")).unwrap(),
        jpeg(AUGUST, b"copied")
    );
}

#[test]
fn card_cleanup_keeps_a_file_whose_library_copy_went_bad() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album_target = target(2026, 8, "Shoot");
    let album = import_card(&mut library, &card_root, &album_target).album_dir;
    fs::write(album.join("DSCF0001.JPG"), jpeg(AUGUST, b"ONE")).unwrap();

    let report = import_card(&mut library, &card_root, &target(2026, 8, "Other"));
    let cleanup = delete_verified_from_card(std::slice::from_ref(&report));

    assert!(cleanup.deleted.is_empty());
    assert_eq!(
        cleanup.kept,
        [(
            on_card(&card_root, "DSCF0001.JPG"),
            KeepReason::LibraryCopyDiffers
        )]
    );
    assert!(on_card(&card_root, "DSCF0001.JPG").exists());
}

#[test]
fn nothing_is_deleted_after_a_cancelled_import() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let cancel = never();
    let report = import(
        &mut library,
        scan_card(&card_root).unwrap(),
        &target(2026, 8, "Shoot"),
        &cancel,
        &mut |event| {
            if let rangee_core::import::ImportEvent::FileFinished { .. } = event {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
    )
    .unwrap();
    assert!(report.cancelled);
    assert_eq!(report.files.len(), 1);

    let cleanup = delete_verified_from_card(std::slice::from_ref(&report));

    assert!(cleanup.deleted.is_empty());
    assert_eq!(cleanup.kept[0].1, KeepReason::ImportIncomplete);
    assert_eq!(names_in(&card_root.join("DCIM").join("100_FUJI")).len(), 2);
}

#[test]
fn sync_reads_again_only_the_album_that_changed() {
    let dir = tempfile::tempdir().unwrap();
    let first_card = card(
        &dir.path().join("card1"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let second_card = card(
        &dir.path().join("card2"),
        &[("DSCF0002.JPG", jpeg(AUGUST, b"two"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_card(&mut library, &first_card, &target(2026, 8, "First"));
    let second = import_card(&mut library, &second_card, &target(2026, 8, "Second")).album_dir;

    let quiet = library.sync().unwrap();
    assert!(quiet.refreshed.is_empty());
    assert_eq!(quiet.unchanged, 2);

    // Another copy of rangée adds a file to one album, behind this master's back.
    fs::write(second.join("DSCF0003.JPG"), b"three").unwrap();
    let modified = fs::metadata(second.join("DSCF0003.JPG"))
        .unwrap()
        .modified()
        .unwrap();
    let mut folder = FolderDb::open_or_create(&second).unwrap();
    folder
        .insert_file(&FileRecord {
            name: "DSCF0003.JPG".to_string(),
            stem: "DSCF0003".to_string(),
            size: 5,
            mtime: modified
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            sha256: "0".repeat(64),
            kind: Kind::Jpeg,
            taken_at: "2026-08-12T20:22:40".to_string(),
            dated: true,
            imported_at: "2026-08-13T00:00:00Z".to_string(),
            verified_at: None,
            position: None,
            position_origin: PositionOrigin::Photo,
            marked: false,
        })
        .unwrap();
    folder.write_manifest_and_state().unwrap();

    let report = library.sync().unwrap();

    assert_eq!(report.refreshed, ["2026/2026-08 Second"]);
    assert_eq!(report.unchanged, 1);
    assert!(report.discrepancies.is_empty());
    assert_eq!(library.file_count().unwrap(), 3);
}

#[test]
fn sync_reports_files_added_or_removed_outside_rangee() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fs::remove_file(album.join("DSCF0001.JPG")).unwrap();
    fs::write(album.join("edited.jpg"), b"exported by another program").unwrap();

    let report = library.sync().unwrap();

    let found: Vec<(&str, &DiscrepancyKind)> = report
        .discrepancies
        .iter()
        .map(|d| (d.name.as_str(), &d.kind))
        .collect();
    assert_eq!(
        found,
        [
            ("DSCF0001.JPG", &DiscrepancyKind::Missing),
            ("edited.jpg", &DiscrepancyKind::Untracked),
        ]
    );
}

#[test]
fn raw_files_in_their_subfolder_are_watched_like_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.RAF", raf(AUGUST, b"raw two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    manifest_is_accepted(&album);
    assert!(library.sync().unwrap().discrepancies.is_empty());
    let clean = verify_album(&album, None, &never(), &mut |_| {}).unwrap();
    assert_eq!((clean.intact, clean.untracked.len()), (3, 0));
    // The card's raw files are recognised as the ones in the subfolder, and
    // a second import copies nothing.
    for file in scan_card(&card_root).unwrap() {
        assert!(library.looks_imported(&file).unwrap(), "{}", file.name);
    }
    let again = import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));
    assert!(
        again
            .files
            .iter()
            .all(|file| matches!(file.outcome, Outcome::AlreadyInLibrary { .. }))
    );

    fs::remove_file(album.join("raw/DSCF0002.RAF")).unwrap();
    fs::write(album.join("raw/stray.RAF"), b"put there by hand").unwrap();

    let report = library.sync().unwrap();
    let found: Vec<(&str, &DiscrepancyKind)> = report
        .discrepancies
        .iter()
        .map(|d| (d.name.as_str(), &d.kind))
        .collect();
    assert_eq!(
        found,
        [
            ("raw/DSCF0002.RAF", &DiscrepancyKind::Missing),
            ("raw/stray.RAF", &DiscrepancyKind::Untracked),
        ]
    );
    let checked = verify_album(&album, None, &never(), &mut |_| {}).unwrap();
    assert_eq!(checked.untracked, [album.join("raw/stray.RAF")]);
    assert_eq!(
        checked.problems,
        [(album.join("raw/DSCF0002.RAF"), Problem::Missing)]
    );
}

#[test]
fn the_master_can_be_rebuilt_from_the_albums_alone() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));
    drop(library);
    fs::remove_file(root.join(".rangee").join("library.db")).unwrap();

    let mut library = Library::open_or_create(&root).unwrap();
    assert_eq!(library.file_count().unwrap(), 0);
    let report = library.rebuild().unwrap();

    assert_eq!(report.refreshed, ["2026/2026-08 Shoot"]);
    assert_eq!(library.album_paths().unwrap(), ["2026/2026-08 Shoot"]);
    assert_eq!(library.file_count().unwrap(), 2);
    // The card's content is recognised again.
    let again = import_card(&mut library, &card_root, &target(2026, 8, "Again"));
    assert!(
        again
            .files
            .iter()
            .all(|file| matches!(file.outcome, Outcome::AlreadyInLibrary { .. }))
    );
}

#[test]
fn a_photo_tells_when_all_its_files_were_last_verified() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"alone")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let shoot = target(2026, 8, "Shoot");
    let album = import_card(&mut library, &card_root, &shoot).album_dir;
    let verified = |library: &Library| -> Vec<bool> {
        library
            .photos_in_album(&shoot.relative_path())
            .unwrap()
            .iter()
            .map(|photo| photo.verified_at.is_some())
            .collect()
    };
    assert_eq!(verified(&library), [false, false]);

    // The raw file of the first photo goes missing: that photo is not
    // verified, though its JPEG is; the other photo is.
    fs::remove_file(album.join("raw/DSCF0001.RAF")).unwrap();
    verify_album(&album, None, &never(), &mut |_| {}).unwrap();
    library.refresh_album(&shoot).unwrap();
    assert_eq!(verified(&library), [false, true]);

    let when = library.photos_in_album(&shoot.relative_path()).unwrap()[1]
        .verified_at
        .clone()
        .unwrap();
    assert_eq!(when[..10], rangee_core::now_utc()[..10]);
}

#[test]
fn photos_are_counted_and_listed_by_year_and_by_day() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"next day")),
            ("DSCF0003.JPG", jpeg("2027:01:02 08:00:00", b"next year")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));

    let day = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
    assert_eq!(library.years().unwrap(), [(2026, 2), (2027, 1)]);
    assert_eq!(
        library.days().unwrap(),
        [
            (day(2026, 8, 12), 1),
            (day(2026, 8, 13), 1),
            (day(2027, 1, 2), 1)
        ]
    );
    let stems = |photos: Vec<rangee_core::library_db::PhotoRow>| -> Vec<String> {
        photos.into_iter().map(|photo| photo.stem).collect()
    };
    assert_eq!(
        stems(library.photos_in_year(2026).unwrap()),
        ["DSCF0001", "DSCF0002"]
    );
    assert_eq!(
        stems(library.photos_on_day(day(2026, 8, 13)).unwrap()),
        ["DSCF0002"]
    );
}

#[test]
fn the_size_of_each_file_of_a_photo_is_told_with_its_format() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg")),
            ("DSCF0001.RAF", raf(AUGUST, b"a longer raw")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));

    assert_eq!(
        library
            .file_sizes("2026/2026-08 Shoot", "dscf0001")
            .unwrap(),
        [
            ("jpg".to_string(), jpeg(AUGUST, b"jpeg").len() as u64),
            ("raw".to_string(), raf(AUGUST, b"a longer raw").len() as u64),
        ]
    );
}

#[test]
fn lists_show_one_row_per_photo_with_its_formats() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"jpeg")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw")),
            ("DSCF0002.JPG", jpeg("2026:09:01 08:00:00", b"alone")),
            ("DSCF0003.MOV", b"video".to_vec()),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Shoot"));

    let photos = library.photos_in_album("2026/2026-08 Shoot").unwrap();
    let dated: Vec<(&str, &str, &str)> = photos
        .iter()
        .filter(|photo| photo.dated)
        .map(|p| {
            (
                p.stem.as_str(),
                p.formats.as_str(),
                p.preferred_file.as_str(),
            )
        })
        .collect();
    assert_eq!(
        dated,
        [
            ("DSCF0001", "jpg+raw", "raw/DSCF0001.RAF"),
            ("DSCF0002", "jpg", "DSCF0002.JPG"),
        ]
    );
    // A viewer or an editor is given the JPEG, which every program reads.
    let viewable: Vec<&str> = photos.iter().map(|p| p.viewable_file.as_str()).collect();
    assert!(viewable.contains(&"DSCF0001.JPG"), "{viewable:?}");
    assert!(!viewable.contains(&"raw/DSCF0001.RAF"), "{viewable:?}");
    let video = photos.iter().find(|photo| !photo.dated).unwrap();
    assert_eq!(
        (video.stem.as_str(), video.formats.as_str()),
        ("DSCF0003", "mov")
    );
    assert_eq!(
        photos[0].size,
        (jpeg(AUGUST, b"jpeg").len() + raf(AUGUST, b"raw").len()) as u64
    );

    let albums = library.albums().unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].photos, 3);
    // The film has no date of its own: it counts as of today.
    let (first, last) = albums[0].taken.unwrap();
    assert_eq!(first.to_string(), "2026-08-12");
    assert!(last.to_string().as_str() >= "2026-09-01");
    let september = library.photos_in_month(2026, 9).unwrap();
    assert_eq!(september.len(), 1);
    assert_eq!(september[0].stem, "DSCF0002");
    assert!(library.months().unwrap().contains(&(2026, 8, 1)));
}

#[test]
fn a_folder_is_scanned_whole_except_for_rangee_bookkeeping() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("old photos");
    fs::create_dir_all(folder.join("trip/day 2")).unwrap();
    fs::create_dir_all(folder.join("trip/.rangee")).unwrap();
    fs::write(folder.join("a.jpg"), jpeg(AUGUST, b"a")).unwrap();
    fs::write(folder.join("trip/notes.txt"), b"notes").unwrap();
    fs::write(folder.join("trip/day 2/b.RAF"), raf(AUGUST, b"b")).unwrap();
    fs::write(folder.join("trip/.rangee/folder.db"), b"not a photo").unwrap();

    let files = scan_folder(&folder).unwrap();
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["a.jpg", "b.RAF", "notes.txt"]);

    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let report = import(
        &mut library,
        files,
        &target(2026, 8, "Old"),
        &never(),
        &mut |_| {},
    )
    .unwrap();
    assert!(report.completed());
    // A raw file without a JPEG goes to the raw subfolder all the same.
    let album = root.join("2026/2026-08 Old");
    assert_eq!(names_in(&album), ["a.jpg", "notes.txt", "raw"]);
    assert_eq!(names_in(&album.join("raw")), ["b.RAF"]);
}

#[test]
fn a_folder_inside_the_drive_is_not_imported_into_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let inside = root.join("to sort");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("a.jpg"), jpeg(AUGUST, b"a")).unwrap();

    let files = scan_folder(&inside).unwrap();
    let result = import(
        &mut library,
        files,
        &target(2026, 8, "Sorted"),
        &never(),
        &mut |_| {},
    );
    assert!(matches!(result, Err(Error::SourceInsideDrive { .. })));
    assert!(inside.join("a.jpg").exists());
    assert!(!root.join("2026").exists());
}

#[test]
fn a_drive_is_summed_up_by_its_latest_albums_and_its_oldest_photo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let shoots = [
        ("Winter", 2024, 1, "2024:01:05 10:00:00"),
        ("Spring", 2024, 4, "2024:04:05 10:00:00"),
        ("Summer", 2024, 7, "2024:07:05 10:00:00"),
        ("Autumn", 2024, 10, "2024:10:05 10:00:00"),
    ];
    for (name, year, month, date) in shoots {
        let later = date.replace("10:00:00", "18:00:00");
        let card_root = card(
            &dir.path().join(name),
            &[
                ("A.JPG", jpeg(date, name.as_bytes())),
                ("B.JPG", jpeg(&later, name.as_bytes())),
                ("clip.MOV", name.as_bytes().to_vec()),
            ],
        );
        import_card(&mut library, &card_root, &target(year, month, name));
    }

    let covers: Vec<String> = library
        .cover_files()
        .unwrap()
        .iter()
        .map(|path| {
            let way = path.strip_prefix(&root).unwrap().display().to_string();
            way.replace('\\', "/")
        })
        .collect();
    assert_eq!(
        covers,
        [
            "2024/2024-10 Autumn/B.JPG",
            "2024/2024-07 Summer/B.JPG",
            "2024/2024-04 Spring/B.JPG",
            "2024/2024-01 Winter/A.JPG",
        ]
    );

    let glance = drive_glance(&root).unwrap();
    assert_eq!(glance.oldest_month.as_deref(), Some("2024-01"));
    assert_eq!(glance.latest_day.as_deref(), Some("2024-10-05"));
    // Albums count their entries, and a video is one.
    assert_eq!(glance.contents, Some((4, 12)));
    let counts = library.counts("en").unwrap();
    assert_eq!((counts.albums, counts.cameras, counts.faces), (4, 0, 0));
    let seen = DriveSeen::of(&library).unwrap();
    assert_eq!(seen.photos.len(), 12);
    assert_eq!(
        (seen.room.total, seen.room.photos > 0),
        (glance.total, true)
    );
    assert!(glance.total >= glance.free);
    // The test photos carry no preview.
    assert!(glance.covers.is_empty());
}

#[test]
fn the_albums_of_a_drive_are_remembered_with_what_can_show_them() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("A.JPG", jpeg("2026:08:01 10:00:00", b"a")),
            ("B.JPG", jpeg("2026:08:02 10:00:00", b"b")),
            ("B.RAF", raf("2026:08:02 10:00:00", b"raw")),
            ("C.JPG", jpeg("2026:08:03 10:00:00", b"c")),
        ],
    );
    import_card(&mut library, &card_root, &target(2026, 8, "Rome"));
    let folder = target(2026, 8, "Rome").relative_path();
    library
        .mark_photos(&target(2026, 8, "Rome"), &["A".to_string()], true)
        .unwrap();

    let drive = DriveAlbums::of(&library, None, 7).unwrap();

    assert_eq!(drive.copy, library.identity().copy);
    let [rome] = drive.albums.as_slice() else {
        panic!("{:?}", drive.albums);
    };
    assert_eq!((rome.name.as_str(), &rome.folder), ("Rome", &folder));
    assert_eq!((rome.photos.len(), rome.pictures.len()), (3, 0));
    // Not the photo marked for the trash, nor the raw file beside its photo.
    let files = files_to_show(&library).unwrap();
    let shown: Vec<&Path> = files["Rome"]
        .iter()
        .map(|(_, file)| file.as_path())
        .collect();
    let within = root.join(folder);
    assert_eq!(shown, [within.join("B.JPG"), within.join("C.JPG")]);
    // Those it had stay with it.
    let mut before = drive.clone();
    before.albums[0].pictures = vec![files["Rome"][0].0];
    let again = DriveAlbums::of(&library, Some(&before), 8).unwrap();
    assert_eq!(again.albums, before.albums);
}

#[test]
fn a_drive_with_one_album_is_still_summed_up_by_four_photos() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let shots: Vec<(String, Vec<u8>)> = (1..=6)
        .map(|n| {
            (
                format!("DSCF000{n}.JPG"),
                jpeg(&format!("2026:08:12 10:0{n}:00"), &[n]),
            )
        })
        .collect();
    let shots: Vec<(&str, Vec<u8>)> = shots
        .iter()
        .map(|(name, content)| (name.as_str(), content.clone()))
        .collect();
    let card_root = card(&dir.path().join("card"), &shots);
    import_sorted_card(&mut library, &card_root, None);

    let covers: Vec<String> = library
        .cover_files()
        .unwrap()
        .iter()
        .filter_map(|path| path.file_name()?.to_str().map(str::to_string))
        .collect();
    // The latest, the oldest, then the next most recent ones.
    assert_eq!(
        covers,
        [
            "DSCF0006.JPG",
            "DSCF0001.JPG",
            "DSCF0005.JPG",
            "DSCF0004.JPG"
        ]
    );
}

#[test]
fn an_empty_drive_and_a_card_can_be_summed_up() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    Library::open_or_create(&root).unwrap();
    let glance = drive_glance(&root).unwrap();
    assert_eq!(glance.oldest_month, None);
    assert_eq!(glance.latest_day, None);
    assert_eq!(glance.contents, Some((0, 0)));

    let card_root = dir.path().join("card");
    for (folder, name, date) in [
        ("100_FUJI", "DSCF0001.JPG", "2025:02:03 09:00:00"),
        ("100_FUJI", "DSCF0002.RAF", "2025:02:04 09:00:00"),
        ("101_FUJI", "DSCF0003.JPG", "2025:06:07 09:00:00"),
    ] {
        let folder = card_root.join("DCIM").join(folder);
        fs::create_dir_all(&folder).unwrap();
        let content = if name.ends_with("RAF") {
            raf(date, b"")
        } else {
            jpeg(date, b"")
        };
        fs::write(folder.join(name), content).unwrap();
    }
    fs::create_dir_all(card_root.join("DCIM/102_FUJI")).unwrap();
    let glance = card_glance(&card_root).unwrap();
    assert_eq!(glance.oldest_month.as_deref(), Some("2025-02"));
    assert_eq!(glance.latest_day.as_deref(), Some("2025-06-07"));
    assert_eq!(glance.contents, None);
}

const AUGUST_13: &str = "2026:08:13 09:00:00";
const SEPTEMBER: &str = "2026:09:01 10:00:00";

fn import_sorted_card(
    library: &mut Library,
    card_root: &Path,
    album: Option<&str>,
) -> Vec<rangee_core::import::ImportReport> {
    let files = scan_card(card_root).unwrap();
    import_sorted(library, files, album, &never(), &mut |_| {}).unwrap()
}

fn manifest_is_accepted(folder: &Path) {
    let check = Command::new("sha256sum")
        .args(["--check", "--strict", "SHA256SUMS"])
        .current_dir(folder.join(".rangee"))
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
}

#[test]
fn without_an_album_each_day_gets_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"two")),
            ("DSCF0003.JPG", jpeg(SEPTEMBER, b"three")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = import_sorted_card(&mut library, &card_root, None);

    assert_eq!(reports.len(), 3);
    assert!(reports.iter().all(|report| report.completed()));
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/2026-08/2026-08-12",
            "2026/2026-08/2026-08-13",
            "2026/2026-09/2026-09-01"
        ]
    );
    let first_day = root.join("2026/2026-08/2026-08-12");
    assert_eq!(names_in(&first_day), ["DSCF0001.JPG", "raw"]);
    assert_eq!(names_in(&first_day.join("raw")), ["DSCF0001.RAF"]);
    manifest_is_accepted(&first_day);
    assert_eq!(
        names_in(&root.join("2026/2026-09/2026-09-01")),
        ["DSCF0003.JPG"]
    );
    assert_eq!(library.file_count().unwrap(), 4);
}

#[test]
fn an_album_shot_in_one_day_holds_its_photos_directly() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = import_sorted_card(&mut library, &card_root, Some("Concert"));

    assert_eq!(reports.len(), 1);
    assert_eq!(library.album_paths().unwrap(), ["2026/2026-08 Concert"]);
    assert_eq!(
        names_in(&root.join("2026/2026-08 Concert")),
        ["DSCF0001.JPG", "DSCF0002.JPG"]
    );
}

#[test]
fn an_album_over_several_days_has_one_folder_per_day() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    import_sorted_card(&mut library, &card_root, Some("Tour"));

    // The album is filed under its month.
    let album = root.join("2026/2026-08 Tour");
    assert_eq!(names_in(&album), ["2026-08-12", "2026-08-13"]);
    assert!(!album.join(".rangee").exists());
    assert_eq!(names_in(&album.join("2026-08-13")), ["DSCF0002.JPG"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/2026-08 Tour/2026-08-12",
            "2026/2026-08 Tour/2026-08-13"
        ]
    );
}

#[test]
fn files_added_to_an_album_that_exists_go_in_it_whatever_their_date() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    assert_eq!(names_in(&root.join("2026")), ["2026-08 Tour"]);

    // A photo of another month, added to that very album.
    let later = card(
        &dir.path().join("elsewhere"),
        &[("DSCF0002.JPG", jpeg(SEPTEMBER, b"two"))],
    );
    let added = Batch {
        album: Some("Tour".to_string()),
        files: scan_card(&later).unwrap(),
        said: Change::default(),
    };
    let reports = import_batches(&mut library, vec![added], &never(), &mut |_| {}).unwrap();

    assert!(reports.iter().all(|report| report.completed()));
    // No second album named after the month of the new photo: the album
    // gained a month.
    assert_eq!(names_in(&root.join("2026")), ["Tour"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/Tour/2026-08/2026-08-12",
            "2026/Tour/2026-09/2026-09-01"
        ]
    );
}

/// The files of a card as batches: one per name given, with its album.
fn batches(card_root: &Path, albums: &[(&str, Option<&str>)]) -> Vec<Batch> {
    let files = scan_card(card_root).unwrap();
    albums
        .iter()
        .map(|(name, album)| Batch {
            album: album.map(str::to_string),
            files: files
                .iter()
                .filter(|file| file.name == *name)
                .cloned()
                .collect(),
            said: Change::default(),
        })
        .collect()
}

#[test]
fn what_is_said_at_import_is_written_on_the_photos_copied_and_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", jpeg(AUGUST, b"one raw")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
            ("DSCF0003.JPG", jpeg(AUGUST_13, b"three")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    // The second photo is on the drive already, and says nothing.
    let mut parts = batches(
        &card_root,
        &[
            ("DSCF0002.JPG", Some("Tour")),
            ("DSCF0001.JPG", Some("Tour")),
            ("DSCF0001.RAF", Some("Tour")),
            ("DSCF0003.JPG", None),
        ],
    );
    let first = parts.remove(0);
    import_batches(&mut library, vec![first], &never(), &mut |_| {}).unwrap();

    let said = Change {
        title: Some("On tour".to_string()),
        caption: Some("The band, in August".to_string()),
        add_keywords: vec!["tour".to_string(), "band".to_string()],
        ..Change::default()
    };
    // Both files of the first photo carry it; the photo filed by day does not.
    parts.extend(batches(&card_root, &[("DSCF0002.JPG", Some("Tour"))]));
    for part in parts.iter_mut().filter(|part| part.album.is_some()) {
        part.said = said.clone();
    }
    let reports = import_batches(&mut library, parts, &never(), &mut |_| {}).unwrap();
    assert!(reports.iter().all(|report| report.completed()));

    let written = said_on_the_drive(&library);
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0].1, "DSCF0001");
    assert_eq!(
        written[0].2,
        Annotations {
            title: "On tour".to_string(),
            caption: "The band, in August".to_string(),
            keywords: vec!["tour".to_string(), "band".to_string()],
            ..Annotations::default()
        }
    );
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn parts_of_an_import_that_name_the_same_album_share_it() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"two")),
            ("DSCF0003.JPG", jpeg(SEPTEMBER, b"three")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = import_batches(
        &mut library,
        batches(
            &card_root,
            &[
                ("DSCF0001.JPG", Some("Tour")),
                ("DSCF0002.JPG", None),
                ("DSCF0003.JPG", Some("Tour")),
            ],
        ),
        &never(),
        &mut |_| {},
    )
    .unwrap();

    assert!(reports.iter().all(|report| report.completed()));
    // Named twice, the album is one album over two months; the part
    // without a name is filed by day.
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/2026-08/2026-08-13",
            "2026/Tour/2026-08/2026-08-12",
            "2026/Tour/2026-09/2026-09-01",
        ]
    );
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-09/2026-09-01")),
        ["DSCF0003.JPG"]
    );
    assert_eq!(
        names_in(&root.join("2026/2026-08/2026-08-13")),
        ["DSCF0002.JPG"]
    );
}

#[test]
fn album_names_that_differ_only_by_case_are_refused_before_anything_is_copied() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();

    let refused = import_batches(
        &mut library,
        batches(
            &card_root,
            &[
                ("DSCF0001.JPG", Some("Tour")),
                ("DSCF0002.JPG", Some("tour")),
            ],
        ),
        &never(),
        &mut |_| {},
    );

    assert!(matches!(refused, Err(Error::AlbumNameCollision { .. })));
    assert!(!root.join("2026").exists());
}

#[test]
fn a_one_day_album_is_reorganised_when_it_gains_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let first_card = card(
        &dir.path().join("card1"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
        ],
    );
    let second_card = card(
        &dir.path().join("card2"),
        &[("DSCF0002.JPG", jpeg(AUGUST_13, b"two"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = root.join("2026/2026-08 Festival");

    import_sorted_card(&mut library, &first_card, Some("Festival"));
    assert_eq!(names_in(&album), ["DSCF0001.JPG", "raw"]);

    import_sorted_card(&mut library, &second_card, Some("Festival"));

    assert_eq!(names_in(&album), ["2026-08-12", "2026-08-13"]);
    assert!(!album.join(".rangee").exists());
    let first_day = album.join("2026-08-12");
    // The raw subfolder moved with the rest.
    assert_eq!(names_in(&first_day), ["DSCF0001.JPG", "raw"]);
    assert_eq!(
        fs::read(first_day.join("raw/DSCF0001.RAF")).unwrap(),
        raf(AUGUST, b"raw one")
    );
    manifest_is_accepted(&first_day);
    manifest_is_accepted(&album.join("2026-08-13"));
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/2026-08 Festival/2026-08-12",
            "2026/2026-08 Festival/2026-08-13"
        ]
    );
    assert_eq!(library.file_count().unwrap(), 3);

    // The master knows where the moved files are now.
    let again = import_sorted_card(&mut library, &first_card, Some("Festival"));
    for file in again.iter().flat_map(|report| &report.files) {
        match &file.outcome {
            Outcome::AlreadyInLibrary { existing } => assert!(existing.starts_with(&first_day)),
            other => panic!("{other:?}"),
        }
    }
    let sync = library.sync().unwrap();
    assert_eq!((sync.refreshed.len(), sync.unchanged), (0, 2));
    assert!(sync.discrepancies.is_empty());
}

#[test]
fn nothing_is_deleted_when_a_later_folder_of_the_import_is_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST_13, b"two")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let cancel = never();

    let files = scan_card(&card_root).unwrap();
    let reports = import_sorted(&mut library, files, None, &cancel, &mut |event| {
        // The first day is done; the second one is stopped as it starts.
        if matches!(event, ImportEvent::FileFinished { index: 0, .. }) {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();

    assert!(reports[0].completed());
    assert!(reports[1].cancelled);
    let cleanup = delete_verified_from_card(&reports);
    assert!(cleanup.deleted.is_empty());
    assert_eq!(
        cleanup.kept,
        [(
            on_card(&card_root, "DSCF0001.JPG"),
            KeepReason::ImportIncomplete
        )]
    );
    assert!(on_card(&card_root, "DSCF0001.JPG").exists());
}

#[test]
fn a_master_from_the_old_layout_forgets_its_albums() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    drop(Library::open_or_create(&root).unwrap());
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    master
        .execute_batch(
            // A master of that time had no table of place names.
            "INSERT INTO albums (path, year, month, name, checksum, updated)
             VALUES ('2026/2026-08/Shoot', 2026, 8, 'Shoot', 'x', 'y');
             DROP TABLE places;
             PRAGMA user_version = 1;",
        )
        .unwrap();
    drop(master);

    let library = Library::open_or_create(&root).unwrap();

    assert!(library.album_paths().unwrap().is_empty());
    assert!(library.albums().unwrap().is_empty());
}

#[test]
fn a_place_name_is_kept_on_the_drive_per_language_and_survives_a_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let place = PlaceKey::of((48.8840, 2.3264));
    {
        let library = Library::open_or_create(&root).unwrap();
        assert_eq!(library.place_name(place, "fr").unwrap(), None);
        library
            .remember_place(place, "fr", &named("France", "Paris", "Montmartre"))
            .unwrap();
    }

    let mut library = Library::open_or_create(&root).unwrap();
    library.rebuild().unwrap();

    assert_eq!(
        library.place_name(place, "fr").unwrap(),
        Some(named("France", "Paris", "Montmartre"))
    );
    // Another language is another answer, and a place nearby is another place.
    assert_eq!(library.place_name(place, "en").unwrap(), None);
    let elsewhere = PlaceKey::of((48.8708, 2.3491));
    assert_eq!(library.place_name(elsewhere, "fr").unwrap(), None);
}

#[test]
fn a_master_from_before_place_names_gains_them_and_keeps_its_albums() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    {
        let mut library = Library::open_or_create(&root).unwrap();
        import_sorted_card(&mut library, &card_root, None);
    }
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    master
        .execute_batch("DROP TABLE places; PRAGMA user_version = 2;")
        .unwrap();
    drop(master);

    let library = Library::open_or_create(&root).unwrap();

    assert_eq!(library.album_paths().unwrap(), ["2026/2026-08/2026-08-12"]);
    let place = PlaceKey::of((1.0, 2.0));
    let somewhere = named("", "Somewhere", "");
    library.remember_place(place, "en", &somewhere).unwrap();
    assert_eq!(library.place_name(place, "en").unwrap(), Some(somewhere));
}

fn named(country: &str, city: &str, district: &str) -> PlaceName {
    PlaceName {
        country: country.to_string(),
        city: city.to_string(),
        district: district.to_string(),
    }
}

#[test]
fn photos_are_counted_and_listed_by_the_place_they_were_taken_at() {
    let dir = tempfile::tempdir().unwrap();
    let pigalle = (48.8822, 2.3372);
    let sentier = (48.8686, 2.3472);
    let lyon = (45.7705, 4.8556);
    let somewhere = (10.0, 20.0);
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg_at(AUGUST, pigalle.0, pigalle.1, b"1")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw of 1")),
            ("DSCF0002.JPG", jpeg_at(AUGUST, pigalle.0, pigalle.1, b"2")),
            ("DSCF0003.JPG", jpeg_at(AUGUST, sentier.0, sentier.1, b"3")),
            ("DSCF0004.JPG", jpeg_at(AUGUST, lyon.0, lyon.1, b"4")),
            (
                "DSCF0005.JPG",
                jpeg_at(AUGUST, somewhere.0, somewhere.1, b"5"),
            ),
            ("DSCF0006.JPG", jpeg(AUGUST, b"nowhere")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, None);

    // Nothing is named yet: four places are to be asked about.
    assert_eq!(
        library.places_to_name("fr").unwrap(),
        [
            PlaceKey::of(somewhere),
            PlaceKey::of(lyon),
            PlaceKey::of(sentier),
            PlaceKey::of(pigalle)
        ]
    );
    assert_eq!(
        library.photos_by_place("fr").unwrap(),
        [(Whereabouts::Unnamed, 5), (Whereabouts::NoPosition, 1)]
    );

    for (position, name) in [
        (pigalle, named("France", "Paris", "Pigalle")),
        (sentier, named("France", "Paris", "Sentier")),
        (lyon, named("France", "Lyon", "")),
        // The service knows no name there.
        (somewhere, PlaceName::default()),
    ] {
        library
            .remember_place(PlaceKey::of(position), "fr", &name)
            .unwrap();
    }

    let album = library.album_paths().unwrap().remove(0);
    let place_of = |stem: &str, language: &str| library.place_of(&album, stem, language).unwrap();
    assert_eq!(
        place_of("dscf0003", "fr"),
        Some(named("France", "Paris", "Sentier"))
    );
    assert_eq!(place_of("DSCF0003", "en"), None);
    assert_eq!(place_of("DSCF0006", "fr"), None);
    assert!(library.places_to_name("fr").unwrap().is_empty());
    assert_eq!(library.places_to_name("en").unwrap().len(), 4);
    assert_eq!(
        library.photos_by_place("fr").unwrap(),
        [
            (Whereabouts::Unnamed, 1),
            (Whereabouts::Named(named("France", "Lyon", "")), 1),
            // A JPEG and its raw file are one photo.
            (Whereabouts::Named(named("France", "Paris", "Pigalle")), 2),
            (Whereabouts::Named(named("France", "Paris", "Sentier")), 1),
            (Whereabouts::NoPosition, 1),
        ]
    );
    let stems = |photos: Vec<rangee_core::library_db::PhotoRow>| -> Vec<String> {
        photos.into_iter().map(|photo| photo.stem).collect()
    };
    let taken_in = |city: Option<&str>, district: Option<&str>| {
        stems(
            library
                .photos_taken_in("fr", "France", city, district)
                .unwrap(),
        )
    };
    assert_eq!(
        taken_in(None, None),
        ["DSCF0001", "DSCF0002", "DSCF0003", "DSCF0004"]
    );
    assert_eq!(
        taken_in(Some("Paris"), None),
        ["DSCF0001", "DSCF0002", "DSCF0003"]
    );
    assert_eq!(taken_in(Some("Paris"), Some("Sentier")), ["DSCF0003"]);
    assert_eq!(
        stems(library.photos_at_unnamed_places("fr").unwrap()),
        ["DSCF0005"]
    );
    // The one that does not say where was taken at the same time as the
    // others: it can borrow a position, so it is listed as such and not as
    // simply without one.
    assert!(
        library
            .photos_without_position(TimeDelta::minutes(60))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        library
            .photos_that_can_borrow(TimeDelta::minutes(60), "fr")
            .unwrap()
            .into_iter()
            .map(|borrowable| borrowable.photo.stem)
            .collect::<Vec<_>>(),
        ["DSCF0006"]
    );

    // On a map: one entry per photo that says where, shown by its JPEG.
    let on_map = library.photos_on_map("fr").unwrap();
    let shown: Vec<(String, Option<PlaceName>)> = on_map
        .iter()
        .map(|photo| {
            (
                photo
                    .picture
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                photo.place.clone(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "DSCF0001.JPG".to_string(),
                Some(named("France", "Paris", "Pigalle"))
            ),
            (
                "DSCF0002.JPG".to_string(),
                Some(named("France", "Paris", "Pigalle"))
            ),
            (
                "DSCF0003.JPG".to_string(),
                Some(named("France", "Paris", "Sentier"))
            ),
            (
                "DSCF0004.JPG".to_string(),
                Some(named("France", "Lyon", ""))
            ),
            ("DSCF0005.JPG".to_string(), None),
        ]
    );
    assert!((on_map[3].latitude - lyon.0).abs() < 1e-3);
    assert!((on_map[3].longitude - lyon.1).abs() < 1e-3);
    assert!(root.join(&on_map[0].picture).is_file());

    // Positions are in the folders' own databases: a rebuilt master has them.
    library.rebuild().unwrap();
    assert_eq!(
        stems(
            library
                .photos_taken_in("fr", "France", Some("Lyon"), None)
                .unwrap()
        ),
        ["DSCF0004"]
    );
}

/// Each photo of an album with where its position comes from.
fn origins_in(library: &Library, album: &str) -> Vec<(String, PositionOrigin)> {
    library
        .photos_in_album(album)
        .unwrap()
        .into_iter()
        .map(|photo| (photo.stem, photo.position_origin))
        .collect()
}

#[test]
fn a_borrowed_position_is_kept_as_such_on_the_drive() {
    let dir = tempfile::tempdir().unwrap();
    let pigalle = (48.8822, 2.3372);
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg_at(AUGUST, pigalle.0, pigalle.1, b"1")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"no position")),
            ("DSCF0002.RAF", raf(AUGUST, b"raw of 2")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let mut files = scan_card(&card_root).unwrap();
    assert_eq!(borrow_positions(&mut files, TimeDelta::minutes(60)), 2);
    import_sorted(&mut library, files, None, &never(), &mut |_| {}).unwrap();

    let check = |library: &Library| {
        // The raw file and its JPEG are one photo with a borrowed position,
        // among the photos of the place it borrowed.
        assert_eq!(
            origins_in(library, "2026/2026-08/2026-08-12"),
            [
                ("DSCF0001".to_string(), PositionOrigin::Photo),
                ("DSCF0002".to_string(), PositionOrigin::Borrowed),
            ]
        );
        assert_eq!(
            library.photos_by_place("fr").unwrap(),
            [(Whereabouts::Unnamed, 2)]
        );
        assert!(
            library
                .photos_without_position(TimeDelta::minutes(60))
                .unwrap()
                .is_empty()
        );
    };
    check(&library);
    // The mark is in the folder's own database: a rebuilt master has it.
    library.rebuild().unwrap();
    check(&library);
}

#[test]
fn a_folder_from_before_borrowed_positions_keeps_its_positions() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg_at(AUGUST, 48.88, 2.33, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let folder = rusqlite::Connection::open(album.join(".rangee/folder.db")).unwrap();
    folder
        .execute_batch(
            "ALTER TABLE photos DROP COLUMN position_origin;
             ALTER TABLE photos DROP COLUMN marked;
             DROP TABLE trashed;
             PRAGMA user_version = 2;",
        )
        .unwrap();
    drop(folder);

    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();

    assert_eq!(
        library.photos_by_place("fr").unwrap(),
        [(Whereabouts::Unnamed, 1)]
    );
    assert_eq!(
        origins_in(&library, "2026/2026-08 Shoot"),
        [("DSCF0001".to_string(), PositionOrigin::Photo)]
    );
}

#[test]
fn a_folder_that_only_marked_borrowed_positions_keeps_the_mark() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg_at(AUGUST, 48.88, 2.33, b"one")),
            ("DSCF0002.JPG", jpeg_at(AUGUST, 48.88, 2.33, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let folder = rusqlite::Connection::open(album.join(".rangee/folder.db")).unwrap();
    folder
        .execute_batch(
            "ALTER TABLE photos DROP COLUMN position_origin;
             ALTER TABLE photos DROP COLUMN marked;
             DROP TABLE trashed;
             ALTER TABLE photos ADD COLUMN position_borrowed INTEGER NOT NULL DEFAULT 0;
             UPDATE photos SET position_borrowed = 1 WHERE stem = 'DSCF0002';
             PRAGMA user_version = 3;",
        )
        .unwrap();
    drop(folder);

    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();

    assert_eq!(
        origins_in(&library, "2026/2026-08 Shoot"),
        [
            ("DSCF0001".to_string(), PositionOrigin::Photo),
            ("DSCF0002".to_string(), PositionOrigin::Borrowed),
        ]
    );
}

const AUGUST_SOON: &str = "2026:08:12 20:52:40";
const AUGUST_LATER: &str = "2026:08:12 23:30:00";

/// A drive holding one album: a photo taken in Pigalle, then three that do
/// not say where, taken at the same time (with its raw file), half an hour
/// later, and three hours later.
fn drive_with_photos_without_position(dir: &Path) -> (Library, String) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", jpeg_at(AUGUST, 48.8822, 2.3372, b"1")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"2")),
            ("DSCF0002.RAF", raf(AUGUST, b"raw of 2")),
            ("DSCF0003.JPG", jpeg(AUGUST_SOON, b"3")),
            ("DSCF0004.JPG", jpeg(AUGUST_LATER, b"4")),
        ],
    );
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    let album = target(2026, 8, "Shoot");
    import_card(&mut library, &card_root, &album);
    (library, album.relative_path())
}

fn stems_that_can_borrow(library: &Library) -> Vec<String> {
    library
        .photos_that_can_borrow(TimeDelta::minutes(60), "fr")
        .unwrap()
        .into_iter()
        .map(|borrowable| borrowable.photo.stem)
        .collect()
}

fn stems_of(photos: Vec<rangee_core::library_db::PhotoRow>) -> Vec<String> {
    photos.into_iter().map(|photo| photo.stem).collect()
}

#[test]
fn a_photo_without_a_position_is_offered_the_one_of_the_nearest_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = drive_with_photos_without_position(dir.path());

    assert_eq!(library.can_borrow_count(TimeDelta::minutes(60)).unwrap(), 2);
    let offered = library
        .photos_that_can_borrow(TimeDelta::minutes(60), "fr")
        .unwrap();
    // One entry per photo, its raw file included; the one taken three hours
    // later is too far.
    assert_eq!(
        offered
            .iter()
            .map(|borrowable| (
                borrowable.photo.stem.as_str(),
                borrowable.photo.formats.as_str()
            ))
            .collect::<Vec<_>>(),
        [("DSCF0002", "jpg+raw"), ("DSCF0003", "jpg")]
    );
    assert!((offered[0].position.0 - 48.8822).abs() < 1e-3);
    assert!((offered[0].position.1 - 2.3372).abs() < 1e-3);
    assert_eq!(offered[0].place, None);

    // A shorter delay offers less; the place is named once it is known.
    library
        .remember_place(
            PlaceKey::of(offered[0].position),
            "fr",
            &named("France", "Paris", "Pigalle"),
        )
        .unwrap();
    let offered = library
        .photos_that_can_borrow(TimeDelta::minutes(10), "fr")
        .unwrap();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].place, Some(named("France", "Paris", "Pigalle")));
}

#[test]
fn an_accepted_position_moves_the_photo_to_its_place() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = drive_with_photos_without_position(dir.path());
    let offered = library
        .photos_that_can_borrow(TimeDelta::minutes(60), "fr")
        .unwrap();
    let choices: Vec<_> = offered
        .iter()
        .map(|borrowable| {
            (
                album.clone(),
                borrowable.photo.stem.clone(),
                PositionChoice::Borrow(borrowable.position),
            )
        })
        .collect();

    library.decide_positions(&choices).unwrap();

    let check = |library: &Library| {
        assert_eq!(
            library.photos_by_place("fr").unwrap(),
            [(Whereabouts::Unnamed, 3), (Whereabouts::NoPosition, 1)]
        );
        assert_eq!(
            origins_in(library, "2026/2026-08 Shoot")[1..3],
            [
                ("DSCF0002".to_string(), PositionOrigin::Borrowed),
                ("DSCF0003".to_string(), PositionOrigin::Borrowed),
            ]
        );
        assert!(stems_that_can_borrow(library).is_empty());
        // The one too far in time to borrow is all that is left without.
        assert_eq!(
            stems_of(
                library
                    .photos_without_position(TimeDelta::minutes(60))
                    .unwrap()
            ),
            ["DSCF0004"]
        );
    };
    check(&library);
    // It is written in the folder's own database, whose files still check.
    manifest_is_accepted(&library.root().join(&album));
    library.rebuild().unwrap();
    check(&library);
}

#[test]
fn a_refused_position_is_not_offered_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = drive_with_photos_without_position(dir.path());

    library
        .decide_positions(&[(
            album.clone(),
            "DSCF0002".to_string(),
            PositionChoice::Refuse,
        )])
        .unwrap();

    let check = |library: &Library| {
        assert_eq!(stems_that_can_borrow(library), ["DSCF0003"]);
        assert_eq!(
            stems_of(library.photos_refused_a_position().unwrap()),
            ["DSCF0002"]
        );
        assert_eq!(library.refused_position_count().unwrap(), 1);
        // Neither the refused one nor the one that can still borrow is
        // listed as simply without a position.
        assert_eq!(
            stems_of(
                library
                    .photos_without_position(TimeDelta::minutes(60))
                    .unwrap()
            ),
            ["DSCF0004"]
        );
        assert_eq!(
            library.photos_by_place("fr").unwrap(),
            [(Whereabouts::Unnamed, 1), (Whereabouts::NoPosition, 3)]
        );
    };
    check(&library);
    library.rebuild().unwrap();
    check(&library);
}

#[test]
fn a_position_set_by_hand_can_be_borrowed_and_a_borrowed_one_cannot() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = drive_with_photos_without_position(dir.path());
    let pigalle = (48.8822, 2.3372);
    let lyon = (45.7578, 4.8320);
    let decide = |library: &mut Library, stem: &str, choice| {
        library
            .decide_positions(&[(album.clone(), stem.to_string(), choice)])
            .unwrap()
    };
    let offered = |library: &Library| -> Vec<(String, (f64, f64))> {
        library
            .photos_that_can_borrow(TimeDelta::minutes(180), "fr")
            .unwrap()
            .into_iter()
            .map(|borrowable| (borrowable.photo.stem, borrowable.position))
            .collect()
    };

    // The last photo was taken more than three hours after the one in
    // Pigalle, and less than three after the third: that one's borrowed
    // position is not lent to it.
    decide(&mut library, "DSCF0003", PositionChoice::Borrow(pigalle));
    let stems: Vec<String> = offered(&library)
        .into_iter()
        .map(|(stem, _)| stem)
        .collect();
    assert_eq!(stems, ["DSCF0002"]);

    // A photo that was refused a position can still be given one by hand.
    decide(&mut library, "DSCF0003", PositionChoice::Refuse);
    decide(&mut library, "DSCF0003", PositionChoice::ByHand(lyon));

    assert!(library.photos_refused_a_position().unwrap().is_empty());
    let on_map = library.photos_on_map("fr").unwrap();
    assert_eq!(on_map.len(), 2);
    assert_eq!((on_map[1].latitude, on_map[1].longitude), lyon);
    let by_hand: Vec<String> = FolderDb::open_or_create(&library.root().join(&album))
        .unwrap()
        .files()
        .unwrap()
        .into_iter()
        .filter(|file| file.position_origin == PositionOrigin::ByHand)
        .map(|file| file.name)
        .collect();
    assert_eq!(by_hand, ["DSCF0003.JPG"]);

    // What the user said is lent: the last photo is offered Lyon, and the
    // one taken at the same time as the first still Pigalle, the nearest.
    let offered = offered(&library);
    assert_eq!(offered.len(), 2);
    assert_eq!(offered[0].0, "DSCF0002");
    assert!((offered[0].1.0 - pigalle.0).abs() < 1e-3);
    assert_eq!(offered[1], ("DSCF0004".to_string(), lyon));
}

#[test]
fn deciding_for_a_photo_the_album_does_not_hold_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut library, album) = drive_with_photos_without_position(dir.path());

    let outcome =
        library.decide_positions(&[(album, "DSCF9999".to_string(), PositionChoice::Refuse)]);

    assert!(matches!(outcome, Err(Error::NoSuchPhoto { stem, .. }) if stem == "DSCF9999"));
}

#[test]
fn a_folder_from_before_positions_still_opens_and_its_photos_have_none() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg_at(AUGUST, 48.88, 2.33, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let folder = rusqlite::Connection::open(album.join(".rangee/folder.db")).unwrap();
    folder
        .execute_batch(
            "ALTER TABLE photos DROP COLUMN latitude;
             ALTER TABLE photos DROP COLUMN longitude;
             ALTER TABLE photos DROP COLUMN position_origin;
             ALTER TABLE photos DROP COLUMN marked;
             DROP TABLE trashed;
             PRAGMA user_version = 1;",
        )
        .unwrap();
    drop(folder);

    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();

    assert_eq!(
        library.photos_by_place("fr").unwrap(),
        [(Whereabouts::NoPosition, 1)]
    );
    manifest_is_accepted(&album);
}

#[test]
fn a_list_can_tell_what_seems_imported_already() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let other_card = card(
        &dir.path().join("card2"),
        &[
            // Same name and day, another photo: its size differs.
            ("DSCF0001.JPG", jpeg(AUGUST, b"another one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let on_first = scan_card(&card_root).unwrap();
    assert!(!library.looks_imported(&on_first[0]).unwrap());

    import_sorted_card(&mut library, &card_root, None);

    assert!(library.looks_imported(&on_first[0]).unwrap());
    for file in scan_card(&other_card).unwrap() {
        assert!(!library.looks_imported(&file).unwrap(), "{}", file.name);
        assert_eq!(library.imported_at(&file).unwrap(), None);
    }
    // When it was imported is told too: just now.
    let when = library.imported_at(&on_first[0]).unwrap().unwrap();
    let today = rangee_core::now_utc();
    assert!(when <= today && when[..10] == today[..10], "{when}");
}

#[test]
fn a_file_dated_otherwise_since_its_import_still_seems_imported() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_sorted_card(&mut library, &card_root, None);

    // A newer rangée reads another shooting time from the same file: its
    // name, size and modification time still tell it.
    let mut file = scan_card(&card_root).unwrap().remove(0);
    file.taken_at += chrono::TimeDelta::hours(2);
    assert!(library.looks_imported(&file).unwrap());

    // Another file of that name and size, written at another time, is new.
    file.modified += std::time::Duration::from_secs(60);
    assert!(!library.looks_imported(&file).unwrap());
}

#[test]
fn a_master_from_before_import_times_learns_them_at_the_next_sync() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    {
        let mut library = Library::open_or_create(&root).unwrap();
        import_sorted_card(&mut library, &card_root, None);
    }
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    master
        .execute_batch(
            "DROP TABLE files;
             CREATE TABLE files (
                 id INTEGER PRIMARY KEY, album_id INTEGER NOT NULL, name TEXT NOT NULL,
                 stem TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
                 sha256 TEXT NOT NULL, kind TEXT NOT NULL, taken_at TEXT NOT NULL,
                 dated INTEGER NOT NULL
             );
             PRAGMA user_version = 3;",
        )
        .unwrap();
    drop(master);

    let mut library = Library::open_or_create(&root).unwrap();
    assert_eq!(library.album_paths().unwrap(), ["2026/2026-08/2026-08-12"]);
    let report = library.sync().unwrap();

    assert_eq!(report.refreshed, ["2026/2026-08/2026-08-12"]);
    let file = &scan_card(&card_root).unwrap()[0];
    assert!(library.imported_at(file).unwrap().is_some());
}

#[test]
fn a_scan_says_where_each_photo_was_taken() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            (
                "DSCF0001.JPG",
                jpeg_at(AUGUST, 45.14943, 5.71871, b"north-east"),
            ),
            (
                "DSCF0002.JPG",
                jpeg_at(AUGUST, -33.86785, -70.5, b"south-west"),
            ),
            ("DSCF0003.JPG", jpeg(AUGUST, b"nowhere")),
            ("DSCF0004.JPG", jpeg_at(AUGUST, 0.0, 0.0, b"no fix")),
        ],
    );

    let files = scan_card(&card_root).unwrap();

    let close = |found: Option<(f64, f64)>, wanted: (f64, f64)| {
        let (latitude, longitude) = found.unwrap();
        assert!((latitude - wanted.0).abs() < 1e-5, "{latitude}");
        assert!((longitude - wanted.1).abs() < 1e-5, "{longitude}");
    };
    close(files[0].position, (45.14943, 5.71871));
    close(files[1].position, (-33.86785, -70.5));
    assert_eq!(files[2].position, None);
    assert_eq!(files[3].position, None);
    assert!(files.iter().all(|file| file.dated));
}

/// Width and height of a JPEG, read back with the decoder.
fn size_of(jpeg: &[u8]) -> (u16, u16) {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    decoder.read_info().unwrap();
    let info = decoder.info().unwrap();
    (info.width, info.height)
}

#[test]
fn an_import_keeps_one_small_upright_picture_per_photo() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            // Wide, and to be looked at turned a quarter: tall once upright.
            ("DSCF0001.JPG", picture(1200, 800, [200, 30, 30], 6)),
            (
                "DSCF0001.RAF",
                raf_holding(&picture(600, 400, [200, 30, 30], 6), b"raw"),
            ),
            // A raw file alone gives the picture it holds.
            (
                "DSCF0002.RAF",
                raf_holding(&picture(300, 200, [30, 200, 30], 1), b"raw"),
            ),
            // Not a picture at all, and a JPEG that cannot be decoded.
            ("DSCF0003.MP4", b"a film".to_vec()),
            ("DSCF0004.JPG", jpeg(AUGUST, b"no picture inside")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let mut without: Vec<String> = Vec::new();
    let files = scan_card(&card_root).unwrap();
    let report = import(
        &mut library,
        files,
        &target(2026, 8, "Shoot"),
        &never(),
        &mut |event| {
            if let ImportEvent::NoThumbnail { name, .. } = event {
                without.push(name.to_string());
            }
        },
    )
    .unwrap();

    // The file without a readable picture is imported all the same, and said.
    assert_eq!(report.files.len(), 5);
    assert_eq!(without, ["DSCF0004.JPG"]);
    let store = ThumbStore::open_or_create(&report.album_dir).unwrap();
    let small: Vec<(String, (u16, u16))> = store
        .all()
        .unwrap()
        .into_iter()
        .map(|(stem, jpeg)| (stem, size_of(&jpeg)))
        .collect();
    assert_eq!(
        small,
        [
            ("DSCF0001".to_string(), (341, 512)),
            ("DSCF0002".to_string(), (300, 200)),
        ]
    );
    // The small pictures are rangée's own: the album still checks.
    manifest_is_accepted(&report.album_dir);
}

#[test]
fn an_album_without_small_pictures_is_given_those_it_lacks() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", picture(1200, 800, [200, 30, 30], 1)),
            ("DSCF0002.JPG", picture(800, 1200, [30, 30, 200], 1)),
            ("DSCF0003.JPG", jpeg(AUGUST, b"no picture inside")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    // As an album imported before rangée made small pictures.
    fs::remove_file(album.join(".rangee/thumbs.db")).unwrap();
    assert_eq!(missing_thumbnails(&album).unwrap(), 3);

    let mut seen = Vec::new();
    let failed = fill_thumbnails(&album, &never(), &mut |done, total| {
        seen.push((done, total))
    })
    .unwrap();

    assert_eq!(seen, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(
        failed
            .iter()
            .map(|failed| failed.name.as_str())
            .collect::<Vec<_>>(),
        ["DSCF0003.JPG"]
    );
    let store = ThumbStore::open_or_create(&album).unwrap();
    assert_eq!(
        size_of(&store.get("DSCF0001").unwrap().unwrap()),
        (512, 341)
    );
    assert_eq!(
        size_of(&store.get("dscf0002").unwrap().unwrap()),
        (341, 512)
    );
    // The one that cannot have a picture is known as such, and is not
    // looked at again.
    assert_eq!(store.get("DSCF0003").unwrap(), Some(Vec::new()));
    assert_eq!(missing_thumbnails(&album).unwrap(), 0);
}

#[test]
fn the_photos_of_an_album_are_measured_once() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", picture(1200, 800, [255, 255, 255], 1)),
            ("DSCF0002.JPG", picture(800, 1200, [0, 0, 0], 1)),
            ("DSCF0003.JPG", jpeg(AUGUST, b"no picture inside")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    assert_eq!(missing_measures(&album).unwrap(), 3);

    let mut seen = Vec::new();
    let failed = fill_measures(&album, &never(), &mut |done, total| {
        seen.push((done, total))
    })
    .unwrap();

    assert_eq!(seen, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(
        failed
            .iter()
            .map(|failed| failed.name.as_str())
            .collect::<Vec<_>>(),
        ["DSCF0003.JPG"]
    );
    let mut folder = FolderDb::open_or_create(&album).unwrap();
    let measured = folder.measures().unwrap();
    assert_eq!(
        measured
            .iter()
            .map(|(stem, measures)| (stem.as_str(), measures.blown, measures.crushed))
            .collect::<Vec<_>>(),
        [("DSCF0001", 100.0, 0.0), ("DSCF0002", 0.0, 100.0)]
    );
    assert!(
        measured
            .iter()
            .all(|(_, measures)| measures.sharpness == 0.0)
    );
    // The one that has nothing to measure is known as such.
    assert_eq!(missing_measures(&album).unwrap(), 0);

    // Photos measured are not read again: their files may even be away.
    fs::remove_file(album.join("DSCF0001.JPG")).unwrap();
    let failed = fill_measures(&album, &never(), &mut |_, _| {
        panic!("a photo was looked at again")
    })
    .unwrap();
    assert_eq!(failed, []);
    assert_eq!(folder.measures().unwrap(), measured);

    // A photo that leaves the album takes its measures with it.
    folder.remove_photo("DSCF0002").unwrap();
    assert_eq!(
        folder
            .measures()
            .unwrap()
            .iter()
            .map(|(stem, _)| stem.as_str())
            .collect::<Vec<_>>(),
        ["DSCF0001"]
    );
    assert!(matches!(
        folder.set_measures("DSCF0002", None),
        Err(Error::NoSuchPhoto { .. })
    ));
}

/// A JPEG of black and white squares of `size` pixels: the smaller they
/// are, the more detail it holds.
fn checkers(size: u32) -> Vec<u8> {
    let mut rgb = Vec::new();
    for y in 0..240u32 {
        for x in 0..320u32 {
            let white = (x / size + y / size).is_multiple_of(2);
            rgb.extend_from_slice(&[if white { 255 } else { 0 }; 3]);
        }
    }
    let mut encoded = Vec::new();
    jpeg_encoder::Encoder::new(&mut encoded, 95)
        .encode(&rgb, 320, 240, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    encoded
}

#[test]
fn measured_photos_get_stars_of_their_own_within_their_album() {
    let dir = tempfile::tempdir().unwrap();
    // The more squares, the sharper: 0003 is the best, 0001 the worst.
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", checkers(80)),
            ("DSCF0002.JPG", checkers(20)),
            ("DSCF0003.JPG", checkers(4)),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let shoot = target(2026, 8, "Shoot");
    let album = import_card(&mut library, &card_root, &shoot).album_dir;
    assert_eq!(library.automatic_stars().unwrap(), []);

    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    // The album changed: a sync reads it again.
    let report = library.sync().unwrap();
    assert_eq!(report.refreshed, ["2026/2026-08 Shoot"]);
    let stars = |library: &Library| -> Vec<(String, u8)> {
        library
            .automatic_stars()
            .unwrap()
            .into_iter()
            .map(|(_, stem, stars)| (stem, stars))
            .collect()
    };
    let named = |stars: &[(&str, u8)]| -> Vec<(String, u8)> {
        stars
            .iter()
            .map(|(stem, stars)| (stem.to_string(), *stars))
            .collect()
    };
    assert_eq!(
        stars(&library),
        named(&[("DSCF0001", 2), ("DSCF0002", 4), ("DSCF0003", 5)])
    );

    // A search by stars finds them, and the stars a photo was given take
    // over those of its own.
    let found = |library: &Library, text: &str| -> Vec<String> {
        library
            .photos_matching(&rangee_core::search::Search::parse(text).unwrap())
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(found(&library, "stars:4+"), ["DSCF0002", "DSCF0003"]);
    library
        .annotate(
            &shoot,
            &["DSCF0003".to_string()],
            &Change {
                stars: Some(1),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(found(&library, "stars:4+"), ["DSCF0002"]);
    assert_eq!(found(&library, "stars:1"), ["DSCF0003"]);

    // The stars compare the photos left: without its best, the others go up.
    library
        .mark_photos(&shoot, &["DSCF0003".to_string()], true)
        .unwrap();
    library
        .trash_marked(&shoot, "2026-08-20T10:00:00Z")
        .unwrap();
    assert_eq!(stars(&library), named(&[("DSCF0001", 3), ("DSCF0002", 5)]));

    // A master made again gives the same.
    library.rebuild().unwrap();
    assert_eq!(stars(&library), named(&[("DSCF0001", 3), ("DSCF0002", 5)]));
}

#[test]
fn the_photos_of_an_album_over_several_days_are_compared_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let day = |day: u32| rangee_core::library_db::AlbumTarget::AlbumDay {
        year: 2026,
        month: 8,
        name: "Tour".to_string(),
        day: chrono::NaiveDate::from_ymd_opt(2026, 8, day).unwrap(),
    };
    let first = card(&dir.path().join("first"), &[("DSCF0001.JPG", checkers(80))]);
    let second = card(&dir.path().join("second"), &[("DSCF0002.JPG", checkers(4))]);
    let first_dir = import_card(&mut library, &first, &day(12)).album_dir;
    let second_dir = import_card(&mut library, &second, &day(13)).album_dir;

    fill_measures(&first_dir, &never(), &mut |_, _| {}).unwrap();
    fill_measures(&second_dir, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();

    // Each alone in its folder would have five stars.
    assert_eq!(
        library.automatic_stars().unwrap(),
        [
            (
                "2026/2026-08 Tour/2026-08-12".to_string(),
                "DSCF0001".to_string(),
                3
            ),
            (
                "2026/2026-08 Tour/2026-08-13".to_string(),
                "DSCF0002".to_string(),
                5
            ),
        ]
    );
}

#[test]
fn photos_that_look_alike_are_grouped_within_their_album() {
    let dir = tempfile::tempdir().unwrap();
    // The same picture twice, in files that differ by what follows it.
    let mut twin = checkers(20);
    twin.push(0);
    let mut third = checkers(20);
    third.extend_from_slice(&[0, 0]);
    let shoot_card = card(
        &dir.path().join("shoot"),
        &[
            ("DSCF0001.JPG", checkers(20)),
            ("DSCF0002.JPG", twin),
            ("DSCF0003.JPG", checkers(4)),
        ],
    );
    let other_card = card(&dir.path().join("other"), &[("DSCF0004.JPG", third)]);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let shoot = import_card(&mut library, &shoot_card, &target(2026, 8, "Shoot")).album_dir;
    let other = import_card(&mut library, &other_card, &target(2026, 8, "Other")).album_dir;
    assert_eq!(
        library.alike_photos(USUAL_DIFFERENCE).unwrap(),
        [] as [Vec<(String, String)>; 0]
    );

    fill_measures(&shoot, &never(), &mut |_, _| {}).unwrap();
    fill_measures(&other, &never(), &mut |_, _| {}).unwrap();
    fill_thumbnails(&shoot, &never(), &mut |_, _| {}).unwrap();
    fill_thumbnails(&other, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();

    // The one of the other album looks the same, and is left out.
    let twins = [vec![
        ("2026/2026-08 Shoot".to_string(), "DSCF0001".to_string()),
        ("2026/2026-08 Shoot".to_string(), "DSCF0002".to_string()),
    ]];
    assert_eq!(library.alike_photos(USUAL_DIFFERENCE).unwrap(), twins);
    assert_eq!(library.alike_photos(0).unwrap(), twins);
    // In its album the photo of small checkers is the sharpest; its twins
    // of large checkers are the least sharp, and as sharp as each other.
    let levelled = library.levels_in_album("2026/2026-08 Shoot").unwrap();
    assert_eq!(levelled.len(), 3);
    assert_eq!(levelled["DSCF0003"].levels[0], Some(1.0));
    assert_eq!(levelled["DSCF0001"].levels[0], Some(0.0));
    assert_eq!(levelled["DSCF0001"].levels, levelled["DSCF0002"].levels);
    assert_eq!(levelled["DSCF0003"].levels[2], None);
    // Two photos as good as each other share the first place of their
    // group; a photo without a look-alike has no place.
    let ranked: Vec<(String, usize, usize, f64)> = library
        .alike_ranks(USUAL_DIFFERENCE)
        .unwrap()
        .into_iter()
        .map(|ranked| (ranked.stem, ranked.rank, ranked.of, ranked.score))
        .collect();
    assert_eq!(
        ranked,
        [
            ("DSCF0001".to_string(), 1, 2, 1.0),
            ("DSCF0002".to_string(), 1, 2, 1.0)
        ]
    );
}

#[test]
fn photos_that_look_alike_come_the_best_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut twin = checkers(20);
    twin.push(0);
    let shoot_card = card(
        &dir.path().join("shoot"),
        &[("DSCF0001.JPG", checkers(20)), ("DSCF0002.JPG", twin)],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let shoot = import_card(&mut library, &shoot_card, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&shoot, &never(), &mut |_, _| {}).unwrap();
    fill_thumbnails(&shoot, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();
    // The first has the sharpest areas; the second is better at all else.
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    for (stem, sharpest_areas, sharpness, lost, brightness, contrast) in [
        ("DSCF0001", 500.0, 100.0, 10.0, 10.0, 10.0),
        ("DSCF0002", 400.0, 200.0, 0.0, 127.0, 50.0),
    ] {
        master
            .execute(
                "UPDATE measures SET sharpest_areas = ?2, sharpness = ?3, blown = ?4,
                        crushed = ?4, brightness = ?5, contrast = ?6
                 WHERE stem = ?1",
                rusqlite::params![stem, sharpest_areas, sharpness, lost, brightness, contrast],
            )
            .unwrap();
    }

    let groups = library.alike_photos(USUAL_DIFFERENCE).unwrap();

    let stems: Vec<&str> = groups[0].iter().map(|(_, stem)| stem.as_str()).collect();
    assert_eq!(stems, ["DSCF0002", "DSCF0001"]);
    let ranked = library.alike_ranks(USUAL_DIFFERENCE).unwrap();
    assert_eq!((ranked[0].stem.as_str(), ranked[0].rank), ("DSCF0002", 1));
}

#[test]
fn a_series_ends_when_no_photo_was_taken_for_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let same = |others: usize| {
        let mut photo = checkers(20);
        photo.extend(vec![0; others]);
        photo
    };
    let shoot_card = card(
        &dir.path().join("shoot"),
        &[
            ("DSCF0001.JPG", same(0)),
            ("DSCF0002.JPG", same(1)),
            ("DSCF0003.JPG", same(2)),
            ("DSCF0004.JPG", same(3)),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let shoot = import_card(&mut library, &shoot_card, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&shoot, &never(), &mut |_, _| {}).unwrap();
    fill_thumbnails(&shoot, &never(), &mut |_, _| {}).unwrap();
    library.refresh_album(&target(2026, 8, "Shoot")).unwrap();
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    for (stem, at) in [
        ("DSCF0001", "10:00:00"),
        ("DSCF0002", "10:01:00"),
        ("DSCF0003", "10:02:01"),
        ("DSCF0004", "10:02:05"),
    ] {
        master
            .execute(
                "UPDATE files SET taken_at = ?2 WHERE stem = ?1",
                [stem, &format!("2026-08-01T{at}+00:00")],
            )
            .unwrap();
    }
    let alike = |library: &Library| -> Vec<Vec<String>> {
        library
            .alike_photos(USUAL_DIFFERENCE)
            .unwrap()
            .into_iter()
            .map(|group| {
                let mut stems: Vec<String> = group.into_iter().map(|(_, stem)| stem).collect();
                stems.sort();
                stems
            })
            .collect()
    };
    // Nothing is known of them until they are compared.
    assert_eq!(alike(&library), [] as [Vec<String>; 0]);

    library.compare_neighbours().unwrap();

    assert_eq!(
        alike(&library),
        [["DSCF0001", "DSCF0002"], ["DSCF0003", "DSCF0004"]]
    );
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn the_face_of_a_photo_is_measured_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", portrait("DSCF3822.jpg")),
            ("DSCF0002.JPG", checkers(20)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;

    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();

    let measured = FolderDb::open_or_create(&album)
        .unwrap()
        .measures()
        .unwrap();
    let face = measured[0].1.face.expect("the portrait has a face");
    assert!(
        face.eyes_open > 0.3 && face.eyes_sharpness > 100.0,
        "{face:?}"
    );
    assert_eq!(measured[1].1.face, None);
    assert_eq!(
        library.photos_with_a_face().unwrap(),
        [("2026/2026-08 Shoot".to_string(), "DSCF0001".to_string())]
    );

    // An album measured before faces were is measured again, and keeps
    // what else it holds.
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch(
            "ALTER TABLE measures DROP COLUMN eyes_sharpness;
             ALTER TABLE measures DROP COLUMN eyes_open;
             ALTER TABLE measures DROP COLUMN smile;
             ALTER TABLE measures DROP COLUMN grain;
             ALTER TABLE measures DROP COLUMN leans;
             UPDATE measures SET version = 1;
             PRAGMA user_version = 7;",
        )
        .unwrap();
    assert_eq!(missing_measures(&album).unwrap(), 2);
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    assert_eq!(
        FolderDb::open_or_create(&album)
            .unwrap()
            .measures()
            .unwrap(),
        measured
    );
}

#[test]
fn photos_keep_their_stars_until_their_grain_is_measured() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", checkers(20)),
            ("DSCF0002.JPG", checkers(4)),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();
    let stars = library.automatic_stars().unwrap();
    assert_eq!(stars.len(), 2);
    drop(library);

    // The album and the master as they were before grain and lean.
    let columns = "ALTER TABLE measures DROP COLUMN grain;
                   ALTER TABLE measures DROP COLUMN leans;
                   ALTER TABLE measures DROP COLUMN face_parts;";
    for (database, older) in [
        (
            album.join(".rangee/folder.db"),
            "UPDATE measures SET version = 4; PRAGMA user_version = 19;",
        ),
        (root.join(".rangee/library.db"), "PRAGMA user_version = 21;"),
    ] {
        rusqlite::Connection::open(database)
            .unwrap()
            .execute_batch(&format!("{columns} {older}"))
            .unwrap();
    }

    let mut library = Library::open_or_create(&root).unwrap();
    library.sync().unwrap();
    assert_eq!(library.automatic_stars().unwrap(), stars);
    assert_eq!(missing_measures(&album).unwrap(), 2);
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();
    assert_eq!(library.automatic_stars().unwrap(), stars);
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn measuring_and_looking_for_faces_can_each_be_asked_alone() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", portrait("DSCF3851.jpg")),
            ("DSCF0002.JPG", checkers(20)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let (measures, faces) = (
        Looking {
            measures: true,
            faces: false,
        },
        Looking {
            measures: false,
            faces: true,
        },
    );
    let main_face = |album: &Path| {
        let measured = FolderDb::open_or_create(album).unwrap().measures().unwrap();
        assert_eq!(measured.len(), 2);
        measured[0].1.face
    };

    fill(&album, measures, &never(), &mut |_, _| {}).unwrap();
    assert_eq!(missing(&album, measures).unwrap(), 0);
    assert_eq!(missing(&album, faces).unwrap(), 2);
    assert_eq!(missing(&album, Looking::BOTH).unwrap(), 2);
    assert!(
        FolderDb::open_or_create(&album)
            .unwrap()
            .faces()
            .unwrap()
            .is_empty()
    );
    assert_eq!(main_face(&album), None);

    // Looking for faces afterwards finds them, and the measures of the
    // photo then tell of its main face.
    let mut seen = Vec::new();
    fill(&album, faces, &never(), &mut |done, total| {
        seen.push((done, total))
    })
    .unwrap();
    assert_eq!(seen, [(1, 2), (2, 2)]);
    assert_eq!(missing(&album, Looking::BOTH).unwrap(), 0);
    let found = FolderDb::open_or_create(&album).unwrap().faces().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1.len(), 2);
    assert!(main_face(&album).is_some());

    // An album from before the two were told apart: what was measured had
    // its faces looked for.
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("DROP TABLE faces_looked; PRAGMA user_version = 16;")
        .unwrap();
    assert_eq!(missing(&album, faces).unwrap(), 0);
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn erasing_forgets_what_was_worked_out_and_keeps_the_faces_the_user_named() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", portrait("DSCF3851.jpg")),
            ("DSCF0002.JPG", checkers(20)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    let (measures, faces) = (
        Looking {
            measures: true,
            faces: false,
        },
        Looking {
            measures: false,
            faces: true,
        },
    );
    let folder = || FolderDb::open_or_create(&album).unwrap();
    let found = folder().faces().unwrap()[0].1.clone();
    assert_eq!(found.len(), 2);
    // The smaller of the two faces is named.
    folder()
        .say_of_face("DSCF0001", 1, &SaidOfFace::Is("Sarah".to_string()))
        .unwrap();
    let state_before = folder().checksum().unwrap();

    erase(&album, faces, None).unwrap();
    assert_eq!(missing(&album, faces).unwrap(), 2);
    assert_eq!(missing(&album, measures).unwrap(), 0);
    assert_ne!(folder().checksum().unwrap(), state_before);
    // The named face stays, alone and first; the measures tell of no face.
    let left = folder().faces().unwrap()[0].1.clone();
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].person.as_str(), left[0].x), ("Sarah", found[1].x));
    assert_eq!(folder().measures().unwrap()[0].1.face, None);

    // Looked for again, both faces are back, and hers is still hers.
    fill(&album, faces, &never(), &mut |_, _| {}).unwrap();
    let again = folder().faces().unwrap()[0].1.clone();
    assert_eq!(
        again
            .iter()
            .map(|face| face.person.as_str())
            .collect::<Vec<_>>(),
        ["", "Sarah"]
    );
    assert!(folder().measures().unwrap()[0].1.face.is_some());

    // Measures are erased for the photos named only, whatever the case.
    erase(&album, measures, Some(&["dscf0002".to_string()])).unwrap();
    assert_eq!(missing(&album, measures).unwrap(), 1);
    assert_eq!(missing(&album, faces).unwrap(), 0);
    assert_eq!(folder().measures().unwrap().len(), 1);
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn faces_measured_before_where_they_are_was_kept_are_looked_at_once_more() {
    let dir = tempfile::tempdir().unwrap();
    let portrait = portrait("DSCF3851.jpg");
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", portrait.clone()),
            ("DSCF0002.JPG", checkers(20)),
            // Not the same file again, which would not be imported.
            ("DSCF0003.JPG", [portrait, vec![0]].concat()),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    let folder = || FolderDb::open_or_create(&album).unwrap();
    for stem in ["DSCF0001", "DSCF0003"] {
        folder()
            .say_of_face(stem, 1, &SaidOfFace::Is("Sarah".to_string()))
            .unwrap();
    }
    let before = folder().measures().unwrap();
    let faces = folder().faces().unwrap();
    assert!(!before[0].1.face_parts.is_empty());

    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("ALTER TABLE measures DROP COLUMN face_parts; PRAGMA user_version = 22;")
        .unwrap();
    // One of the two can no longer be read.
    fs::write(album.join("DSCF0003.JPG"), "no picture").unwrap();
    // The photo without a face is not looked at again.
    assert_eq!(missing(&album, Looking::BOTH).unwrap(), 2);
    let old = folder().measures().unwrap();
    assert_eq!(old[0].1.face, before[0].1.face);

    fill(&album, Looking::BOTH, &never(), &mut |_, _| {}).unwrap();
    assert_eq!(missing(&album, Looking::BOTH).unwrap(), 0);
    let after = folder().measures().unwrap();
    assert_eq!(after[0], before[0]);
    // What was known of the other stays, but for where its eyes are.
    assert_eq!(after[2].1.face, before[2].1.face);
    assert!(after[2].1.face_parts.is_empty());
    assert_eq!(folder().faces().unwrap(), faces);
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn the_clear_faces_of_a_photo_are_kept_with_its_measures() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", portrait("DSCF3851.jpg")),
            ("DSCF0002.JPG", checkers(20)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();

    let faces = FolderDb::open_or_create(&album).unwrap().faces().unwrap();
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].0, "DSCF0001");
    assert_eq!(faces[0].1.len(), 2);
    // The largest first.
    assert!(faces[0].1[0].width >= faces[0].1[1].width);
    // The album differs once its faces are known: the master reads it again.
    let with_faces = FolderDb::open_or_create(&album)
        .unwrap()
        .checksum()
        .unwrap();

    // An album measured before all faces were is measured again.
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch(
            "DROP TABLE faces; UPDATE measures SET version = 2; PRAGMA user_version = 9;",
        )
        .unwrap();
    let folder = FolderDb::open_or_create(&album).unwrap();
    assert!(folder.faces().unwrap().is_empty());
    assert_ne!(folder.checksum().unwrap(), with_faces);
    drop(folder);
    assert_eq!(missing_measures(&album).unwrap(), 2);
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    assert_eq!(
        FolderDb::open_or_create(&album).unwrap().faces().unwrap(),
        faces
    );
}

#[test]
#[cfg_attr(not(portraits), ignore = "needs the portraits")]
fn faces_are_grouped_named_and_corrected_across_albums() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    // The same woman alone in one album, and with another one in a
    // second album.
    let mut albums = Vec::new();
    for (name, portrait) in [
        ("Alone", portrait("DSCF3822.jpg")),
        ("Together", portrait("DSCF3851.jpg")),
    ] {
        let card_root = card(&dir.path().join(name), &[("DSCF0001.JPG", portrait)]);
        let album = import_card(&mut library, &card_root, &target(2026, 8, name)).album_dir;
        fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
        albums.push(album);
    }
    library.sync().unwrap();

    let people = library.people().unwrap();
    assert!(people.named.is_empty());
    assert_eq!(people.groups, [(0, 2), (1, 1)]);
    let both = library.faces_in(&FaceSet::Group(0)).unwrap();
    let albums_of = |faces: &[ListedFace]| -> Vec<String> {
        faces.iter().map(|face| face.key.0.clone()).collect()
    };
    assert_eq!(
        albums_of(&both),
        ["2026/2026-08 Alone", "2026/2026-08 Together"]
    );
    assert_eq!(library.faces_in(&FaceSet::Alone).unwrap().len(), 1);
    // Each face has a small picture to show.
    let picture = FolderDb::open_or_create(&albums[0])
        .unwrap()
        .face_picture(&both[0].key.1, both[0].key.2)
        .unwrap()
        .unwrap();
    assert_eq!(picture[..2], [0xff, 0xd8]);

    // Naming one face of the group: the other is maybe hers, not named.
    let keys: Vec<FaceKey> = both.iter().map(|face| face.key.clone()).collect();
    library
        .say_of_faces(
            &keys[..1],
            &SaidOfFace::Is(" Sarah ".to_string()),
            &mut |_, _| {},
        )
        .unwrap();
    let sarah = FaceSet::Person("Sarah".to_string());
    let hers = library.faces_in(&sarah).unwrap();
    assert_eq!(hers.len(), 2);
    assert_eq!((hers[0].maybe, hers[1].maybe), (false, true));
    assert_eq!(hers[1].key, keys[1]);
    // The same, asked of the photos themselves.
    let on_photo = |library: &Library, face: &FaceKey| -> Vec<(String, bool)> {
        library
            .faces_of_photo(&face.0, &face.1)
            .unwrap()
            .into_iter()
            .map(|face| (face.person, face.maybe))
            .collect()
    };
    assert_eq!(on_photo(&library, &keys[0]), [("Sarah".to_string(), false)]);
    let mut together = on_photo(&library, &keys[1]);
    together.sort();
    assert_eq!(
        together,
        [(String::new(), false), ("Sarah".to_string(), true)]
    );
    let named = |library: &Library| library.people().unwrap().named;
    assert_eq!(
        named(&library),
        [NamedPerson {
            name: "Sarah".to_string(),
            faces: 1,
            maybe: 1
        }]
    );

    // The XMP file of the photo names her, and she is found by name.
    let people_in = |album: &Path| -> Vec<String> {
        read_sidecar(&album.join("DSCF0001.xmp"))
            .unwrap()
            .map(|said| said.people)
            .unwrap_or_default()
    };
    assert_eq!(people_in(&albums[0]), ["Sarah"]);
    assert!(!albums[1].join("DSCF0001.xmp").exists());
    let found = |library: &Library, text: &str| {
        library
            .photos_matching(&rangee_core::search::Search::parse(text).unwrap())
            .unwrap()
            .len()
    };
    assert_eq!(found(&library, "person:sarah"), 1);
    assert_eq!(found(&library, "sar"), 1);
    assert_eq!(found(&library, "person:sar"), 0);

    // Yes: it is hers too.
    library
        .say_of_faces(
            &keys[1..],
            &SaidOfFace::Is("Sarah".to_string()),
            &mut |_, _| {},
        )
        .unwrap();
    assert_eq!((named(&library)[0].faces, named(&library)[0].maybe), (2, 0));
    assert_eq!(people_in(&albums[1]), ["Sarah"]);
    assert_eq!(found(&library, "person:Sarah"), 2);
    // Stars given afterwards leave her name where it is.
    library
        .annotate(
            &target(2026, 8, "Together"),
            &["DSCF0001".to_string()],
            &Change {
                stars: Some(4),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(people_in(&albums[1]), ["Sarah"]);

    // Names are the albums' own: a master made again knows them, and a
    // photo looked at again keeps them.
    library.rebuild().unwrap();
    assert_eq!(named(&library)[0].faces, 2);
    rusqlite::Connection::open(albums[1].join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("UPDATE measures SET version = 0;")
        .unwrap();
    fill_measures(&albums[1], &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();
    assert_eq!(named(&library)[0].faces, 2);

    // No: not hers after all, and not proposed again.
    library
        .say_of_faces(
            &keys[1..],
            &SaidOfFace::IsNot("Sarah".to_string()),
            &mut |_, _| {},
        )
        .unwrap();
    assert_eq!((named(&library)[0].faces, named(&library)[0].maybe), (1, 0));
    assert_eq!(library.people().unwrap().groups.len(), 2);
    assert!(people_in(&albums[1]).is_empty());
    assert_eq!(found(&library, "person:Sarah"), 1);

    // Another name for a person; a face set aside is nobody's.
    library
        .rename_person("Sarah", "Sarah B.", &mut |_, _| {})
        .unwrap();
    assert_eq!(named(&library)[0].name, "Sarah B.");
    // The face that was not hers is not proposed under her new name.
    assert_eq!(named(&library)[0].maybe, 0);
    assert_eq!(people_in(&albums[0]), ["Sarah B."]);
    library
        .say_of_faces(&keys[..1], &SaidOfFace::SetAside(true), &mut |_, _| {})
        .unwrap();
    // Nothing else was said of that photo: its XMP file is gone.
    assert!(!albums[0].join("DSCF0001.xmp").exists());
    let people = library.people().unwrap();
    assert!(people.named.is_empty());
    assert_eq!(people.set_aside, 1);
    assert_eq!(
        library.faces_in(&FaceSet::SetAside).unwrap()[0].key,
        keys[0]
    );
    library
        .say_of_faces(&keys[..1], &SaidOfFace::SetAside(false), &mut |_, _| {})
        .unwrap();
    assert_eq!(named(&library)[0].name, "Sarah B.");
    // What was said of the faces of each photo is known to have changed;
    // naming them is no change to the stars and words of the photo, which
    // only the one given stars has.
    let kinds_changed = |album: &Path| -> Vec<Said> {
        let changed = FolderDb::open_or_create(album).unwrap().changed().unwrap();
        changed.into_iter().map(|(_, kind, _)| kind).collect()
    };
    assert_eq!(kinds_changed(&albums[0]), [Said::Faces]);
    assert_eq!(kinds_changed(&albums[1]), [Said::Annotations, Said::Faces]);
}

#[test]
fn only_the_photos_named_are_measured() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", picture(120, 80, [9, 9, 9], 1)),
            ("DSCF0002.JPG", picture(120, 80, [90, 9, 9], 2)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;

    let mut seen = Vec::new();
    fill_among(
        &album,
        Looking::BOTH,
        Some(&["dscf0002".to_string()]),
        &never(),
        &mut |done, total| seen.push((done, total)),
    )
    .unwrap();

    assert_eq!(seen, [(1, 1)]);
    let folder = FolderDb::open_or_create(&album).unwrap();
    assert_eq!(folder.unmeasured().unwrap(), ["DSCF0001"]);
    assert_eq!(folder.faces_unlooked().unwrap(), ["DSCF0001"]);
}

#[test]
fn measuring_stops_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", picture(120, 80, [9, 9, 9], 1))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;

    let failed = fill_measures(&album, &AtomicBool::new(true), &mut |_, _| {
        panic!("a photo was looked at")
    })
    .unwrap();

    assert_eq!(failed, []);
    assert_eq!(missing_measures(&album).unwrap(), 1);
}

#[test]
fn an_album_of_before_measures_has_all_its_photos_to_measure() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", picture(120, 80, [9, 9, 9], 1))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("DROP TABLE measures; PRAGMA user_version = 6;")
        .unwrap();

    assert_eq!(missing_measures(&album).unwrap(), 1);
    fill_measures(&album, &never(), &mut |_, _| {}).unwrap();
    assert_eq!(
        FolderDb::open_or_create(&album)
            .unwrap()
            .measures()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_new_album_is_empty_and_listed() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(dir.path()).unwrap();

    let album = library.create_album(2026, 12, "Winter").unwrap();

    assert_eq!(album.relative_path(), "2026/2026-12 Winter");
    assert!(dir.path().join("2026/2026-12 Winter/.rangee").is_dir());
    let albums = library.albums().unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].photos, 0);
    // It is still there after the drive is read again.
    library.sync().unwrap();
    assert_eq!(library.album_paths().unwrap(), ["2026/2026-12 Winter"]);

    assert!(matches!(
        library.create_album(2026, 12, "Winter"),
        Err(Error::AlbumExists(_))
    ));
    assert!(matches!(
        library.create_album(2026, 12, "winter"),
        Err(Error::AlbumNameCollision { .. })
    ));
    assert!(library.create_album(2026, 12, "a/b").is_err());
}

#[test]
fn renaming_an_album_renames_its_folder_and_keeps_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(SEPTEMBER, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    library.create_album(2026, 8, "Other").unwrap();

    library.rename_album("Tour", "Summer tour").unwrap();

    assert_eq!(
        names_in(&root.join("2026")),
        ["2026-08 Other", "Summer tour"]
    );
    // The album spans two days: both follow.
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/2026-08 Other",
            "2026/Summer tour/2026-08/2026-08-12",
            "2026/Summer tour/2026-09/2026-09-01"
        ]
    );
    let photos = library
        .photos_in_album("2026/Summer tour/2026-08/2026-08-12")
        .unwrap();
    assert_eq!(photos.len(), 1);
    manifest_is_accepted(&root.join("2026/Summer tour/2026-08/2026-08-12"));

    // Not onto another album, and not a name that cannot be a folder.
    assert!(matches!(
        library.rename_album("Summer tour", "Other"),
        Err(Error::AlbumExists(_))
    ));
    assert!(library.rename_album("Summer tour", "").is_err());
    assert!(matches!(
        library.rename_album("Gone", "Anything"),
        Err(Error::NoSuchAlbum(_))
    ));
    assert_eq!(
        names_in(&root.join("2026")),
        ["2026-08 Other", "Summer tour"]
    );
}

#[test]
fn an_album_moved_to_the_trash_keeps_its_files_there() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));

    let trashed = library.trash_album("Tour", "2026-12-19T15:00:00Z").unwrap();

    assert_eq!(
        trashed,
        root.join(".rangee/trash/2026-12-19T15-00-00Z 2026-08 Tour")
    );
    assert!(trashed.join("DSCF0001.JPG").is_file());
    assert!(names_in(&root.join("2026")).is_empty());
    assert!(library.album_paths().unwrap().is_empty());
    assert_eq!(library.file_count().unwrap(), 0);
    // What is in the trash is not an album of the drive.
    library.sync().unwrap();
    assert!(library.album_paths().unwrap().is_empty());
    // The drive keeps which file the album held, and when it was deleted.
    let gone = rangee_core::gone::read(&root).unwrap();
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].place, "2026/2026-08 Tour/DSCF0001.JPG");
    assert_eq!(gone[0].at, "2026-12-19T15:00:00Z");
    assert_eq!(gone[0].sha256.len(), 64);
}

/// Has every file of a folder be where it is since long ago, as if it had
/// been put there then.
fn placed_long_ago(folder: &Path) {
    let db = rusqlite::Connection::open(folder.join(".rangee/folder.db")).unwrap();
    db.execute("UPDATE files SET placed_at = '2000-01-01T00:00:00Z'", [])
        .unwrap();
}

/// Whether every file of a folder is where it is since long ago.
fn placed_since_long_ago(folder: &Path) -> Vec<bool> {
    let placed = FolderDb::open_or_create(folder).unwrap().placed().unwrap();
    placed
        .into_iter()
        .map(|(_, at)| at == "2000-01-01T00:00:00Z")
        .collect()
}

#[test]
fn a_file_is_where_it_is_since_its_album_was_last_renamed_or_reshaped() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    let album = root.join("2026/2026-08 Tour");
    // Imported: there since now.
    assert_eq!(placed_since_long_ago(&album), [false]);
    placed_long_ago(&album);
    assert_eq!(placed_since_long_ago(&album), [true]);
    // Looked at and read again, it has not moved.
    library.sync().unwrap();
    assert_eq!(placed_since_long_ago(&album), [true]);

    library.rename_album("Tour", "Summer").unwrap();
    let album = root.join("2026/2026-08 Summer");
    assert_eq!(placed_since_long_ago(&album), [false]);

    // A photo of another month gives the album another shape: the file
    // it held is in another folder.
    placed_long_ago(&album);
    let later = card(
        &dir.path().join("later"),
        &[("DSCF0002.JPG", jpeg(SEPTEMBER, b"two"))],
    );
    import_sorted_card(&mut library, &later, Some("Summer"));
    let moved = root.join("2026/Summer/2026-08/2026-08-12");
    assert_eq!(names_in(&moved), ["DSCF0001.JPG"]);
    assert_eq!(placed_since_long_ago(&moved), [false]);
}

#[test]
fn photos_moved_to_another_album_take_all_their_files_and_records() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"one raw")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    library.create_album(2026, 8, "Best").unwrap();
    let from = target(2026, 8, "Tour");
    // These test files are not pictures: one is given a small picture here.
    ThumbStore::open_or_create(&root.join("2026/2026-08 Tour"))
        .unwrap()
        .put("DSCF0001", b"small picture")
        .unwrap();
    let imported = library.photos_in_album("2026/2026-08 Tour").unwrap()[0]
        .imported_at
        .clone();

    let report = library
        .move_photos(&from, &["dscf0001".to_string()], Some("Best"))
        .unwrap();

    assert_eq!((report.moved, report.kept.len()), (1, 0));
    let (tour, best) = (
        root.join("2026/2026-08 Tour"),
        root.join("2026/2026-08 Best"),
    );
    assert_eq!(names_in(&tour), ["DSCF0002.JPG", "raw"]);
    assert!(names_in(&tour.join("raw")).is_empty());
    assert_eq!(names_in(&best), ["DSCF0001.JPG", "raw"]);
    assert_eq!(names_in(&best.join("raw")), ["DSCF0001.RAF"]);
    // Both albums still check out, with the plain tool and with rangée.
    manifest_is_accepted(&tour);
    manifest_is_accepted(&best);
    for album in [&tour, &best] {
        let report = verify_album(album, None, &never(), &mut |_| {}).unwrap();
        assert!(report.problems.is_empty() && report.untracked.is_empty());
    }
    let moved = library.photos_in_album("2026/2026-08 Best").unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].formats, "jpg+raw");
    // It was imported when it was imported, not when it was moved.
    assert_eq!(moved[0].imported_at, imported);
    assert_eq!(
        library.photos_in_album("2026/2026-08 Tour").unwrap().len(),
        1
    );
    assert_eq!(
        ThumbStore::open_or_create(&best)
            .unwrap()
            .get("DSCF0001")
            .unwrap()
            .as_deref(),
        Some(&b"small picture"[..])
    );
    assert!(
        !ThumbStore::open_or_create(&tour)
            .unwrap()
            .has("DSCF0001")
            .unwrap()
    );
    // Nothing is out of step for the next launch.
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn a_photo_is_not_moved_onto_one_of_the_same_name() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let first = card(
        &dir.path().join("first"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    import_sorted_card(&mut library, &first, Some("Tour"));
    let second = card(
        &dir.path().join("second"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"another photo"))],
    );
    import_sorted_card(&mut library, &second, Some("Best"));

    let report = library
        .move_photos(
            &target(2026, 8, "Tour"),
            &["DSCF0001".to_string()],
            Some("Best"),
        )
        .unwrap();

    assert_eq!(report.moved, 0);
    assert_eq!(report.kept, ["DSCF0001"]);
    assert_eq!(names_in(&root.join("2026/2026-08 Tour")), ["DSCF0001.JPG"]);
    assert_eq!(
        fs::read(root.join("2026/2026-08 Best/DSCF0001.JPG")).unwrap(),
        jpeg(AUGUST, b"another photo")
    );
}

#[test]
fn a_moved_photo_goes_to_the_folder_of_its_day() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let august = card(
        &dir.path().join("august"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    import_sorted_card(&mut library, &august, Some("Tour"));
    let september = card(
        &dir.path().join("september"),
        &[("DSCF0002.JPG", jpeg(SEPTEMBER, b"two"))],
    );
    import_sorted_card(&mut library, &september, None);
    let by_day = rangee_core::library_db::AlbumTarget::Day(
        chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
    );

    // Into an album that held one day: it now has a folder per day, in a
    // folder per month.
    let report = library
        .move_photos(&by_day, &["DSCF0002".to_string()], Some("Tour"))
        .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(names_in(&root.join("2026/Tour")), ["2026-08", "2026-09"]);
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-09/2026-09-01")),
        ["DSCF0002.JPG"]
    );

    // Dropped on its own album, a photo stays put.
    let in_album = rangee_core::library_db::AlbumTarget::AlbumMonthDay {
        name: "Tour".to_string(),
        day: chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
    };
    let report = library
        .move_photos(&in_album, &["DSCF0002".to_string()], Some("Tour"))
        .unwrap();
    assert_eq!(report, rangee_core::albums::MoveReport::default());

    // And back out of the album, to the photos filed by day.
    let report = library
        .move_photos(&in_album, &["DSCF0002".to_string()], None)
        .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(
        names_in(&root.join("2026/2026-09/2026-09-01")),
        ["DSCF0002.JPG"]
    );
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn photos_moved_to_a_new_album_can_be_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let august = card(
        &dir.path().join("august"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    import_sorted_card(&mut library, &august, Some("Tour"));
    let september = card(
        &dir.path().join("september"),
        // The same name as in August, as when a camera starts over.
        &[("DSCF0001.JPG", jpeg(SEPTEMBER, b"another"))],
    );
    import_sorted_card(&mut library, &september, None);
    let tour = target(2026, 8, "Tour");
    let by_day = rangee_core::library_db::AlbumTarget::Day(
        chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
    );
    let first = ["DSCF0001".to_string()];

    let from_tour = library.move_photos(&tour, &first, Some("Best")).unwrap();
    // The second photo gives the new album a folder for each day.
    let from_day = library.move_photos(&by_day, &first, Some("Best")).unwrap();
    assert_eq!((from_tour.moved, from_day.moved), (1, 1));
    assert_eq!(names_in(&root.join("2026/Best")), ["2026-08", "2026-09"]);

    let when = "2026-09-02T10:00:00Z";
    for (from, moved) in [(&tour, &from_tour), (&by_day, &from_day)] {
        // Not while it still holds a photo.
        library.trash_empty_album("Best", when).unwrap();
        let back = library
            .move_back(Some("Best"), from, &moved.photos)
            .unwrap();
        assert_eq!((back.moved, back.kept.len()), (1, 0));
    }
    library.trash_empty_album("Best", when).unwrap();
    assert!(!root.join("2026/Best").exists());
    assert_eq!(
        fs::read(root.join("2026/2026-08 Tour/DSCF0001.JPG")).unwrap(),
        jpeg(AUGUST, b"one")
    );
    assert_eq!(
        fs::read(root.join("2026/2026-09/2026-09-01/DSCF0001.JPG")).unwrap(),
        jpeg(SEPTEMBER, b"another")
    );
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn photos_are_not_put_back_in_an_album_that_was_renamed() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let moved = library
        .move_photos(&tour, &["DSCF0001".to_string()], Some("Best"))
        .unwrap();
    library.rename_album("Tour", "Summer").unwrap();

    let back = library.move_back(Some("Best"), &tour, &moved.photos);

    assert!(matches!(back, Err(Error::NoSuchAlbum(name)) if name == "Tour"));
    assert!(root.join("2026/2026-08 Best/DSCF0001.JPG").exists());
    assert!(!root.join("2026/2026-08 Tour").exists());
}

#[test]
fn many_photos_move_in_several_writes_and_all_arrive() {
    let dir = tempfile::tempdir().unwrap();
    // More than are written to the databases in one go.
    let names: Vec<String> = (1..=230).map(|n| format!("DSCF{n:04}.JPG")).collect();
    let files: Vec<(&str, Vec<u8>)> = names
        .iter()
        .map(|name| (name.as_str(), jpeg(AUGUST, name.as_bytes())))
        .collect();
    let card_root = card(&dir.path().join("card"), &files);
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    library.create_album(2026, 8, "Best").unwrap();
    let stems: Vec<String> = names.iter().map(|name| name[..8].to_string()).collect();

    let report = library
        .move_photos(&target(2026, 8, "Tour"), &stems, Some("Best"))
        .unwrap();

    assert_eq!((report.moved, report.kept.len()), (230, 0));
    assert!(names_in(&root.join("2026/2026-08 Tour")).is_empty());
    assert_eq!(names_in(&root.join("2026/2026-08 Best")), names);
    assert_eq!(
        library.photos_in_album("2026/2026-08 Best").unwrap().len(),
        230
    );
    manifest_is_accepted(&root.join("2026/2026-08 Best"));
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn the_speed_of_an_import_is_kept_on_the_drive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("drive");
    Library::open_or_create(&root).unwrap();
    // Nothing measured yet.
    assert_eq!(rangee_core::import::remembered_speed(&root).unwrap(), None);

    rangee_core::import::remember_speed(&root, 52_000_000).unwrap();

    assert_eq!(
        rangee_core::import::remembered_speed(&root).unwrap(),
        Some(52_000_000)
    );
    // It is a file of the drive, read whatever computer the drive is on.
    assert_eq!(
        fs::read_to_string(root.join(".rangee/import-speed")).unwrap(),
        "52000000\n"
    );
}

#[test]
fn a_listed_photo_tells_where_it_was_taken() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg_at(AUGUST, 48.8822, 2.3372, b"one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));

    let photos = library.photos_in_album("2026/2026-08 Tour").unwrap();

    let position = photos[0].position.expect("the first photo says where");
    assert!((position.0 - 48.8822).abs() < 1e-4 && (position.1 - 2.3372).abs() < 1e-4);
    assert_eq!(photos[1].position, None);
}

#[test]
fn a_file_already_imported_tells_the_folder_it_is_in() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    // The first photo only, into an album.
    let files: Vec<_> = scan_card(&card_root)
        .unwrap()
        .into_iter()
        .filter(|file| file.name.starts_with("DSCF0001"))
        .collect();
    import_sorted(&mut library, files, Some("Tour"), &never(), &mut |_| {}).unwrap();

    for file in scan_card(&card_root).unwrap() {
        let folder = library.imported(&file).unwrap().map(|(_, folder)| folder);
        if file.name.starts_with("DSCF0001") {
            // The raw file too, though it is in a subfolder of the album.
            assert_eq!(folder, Some(target(2026, 8, "Tour")), "{}", file.name);
        } else {
            assert_eq!(folder, None, "{}", file.name);
        }
    }
}

/// A drive with the album "Tour" holding one photo in two files and one in
/// a single file, each with its small picture.
fn tour_of_two_photos(dir: &Path) -> (std::path::PathBuf, Library) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
            ("DSCF0002.JPG", jpeg(AUGUST, b"two")),
        ],
    );
    let root = dir.join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    let thumbs = ThumbStore::open_or_create(&root.join("2026/2026-08 Tour")).unwrap();
    thumbs.put("DSCF0001", b"small one").unwrap();
    thumbs.put("DSCF0002", b"small two").unwrap();
    (root, library)
}

#[test]
fn an_album_tells_the_average_of_the_stars_of_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut library) = annotated_tour(dir.path());
    let tour = target(2026, 8, "Tour");
    let average = |library: &Library| library.albums().unwrap()[0].given.average();
    // One photo has four stars; the other none, which does not count.
    assert_eq!(average(&library), Some(4.0));
    let two = Change {
        stars: Some(2),
        ..Change::default()
    };
    library
        .annotate(&tour, &["DSCF0002".to_string()], &two)
        .unwrap();
    assert_eq!(average(&library), Some(3.0));
    // A photo in the trash counts no more.
    library
        .trash_photos(&tour, &["DSCF0001".to_string()], "2026-12-29 12:00:00")
        .unwrap();
    assert_eq!(average(&library), Some(2.0));
}

#[test]
fn the_trash_tells_how_many_albums_its_photos_are_from() {
    let from = |folders: &[&str]| rangee_core::library_db::InTrash {
        photos: folders
            .iter()
            .map(|folder| (folder.to_string(), "DSCF0001".to_string()))
            .collect(),
        bytes: 0,
    };
    // An album may be several folders; a day without a name is no album.
    let days = [
        "2026/2026-08 Tour/2026-08-01",
        "2026/2026-08 Tour/2026-08-02",
        "2026/2026-09 Sea",
        "2026/2026-10-04",
    ];
    assert_eq!(from(&days).albums(), 2);
    assert_eq!(from(&days[3..]).albums(), 0);
    assert_eq!(from(&[]).albums(), 0);
}

#[test]
fn an_album_keeps_which_files_left_it_until_they_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let album = root.join("2026/2026-08 Tour");
    let gone = |album: &Path| -> Vec<String> {
        let gone = FolderDb::open_or_create(album).unwrap().gone().unwrap();
        gone.into_iter().map(|file| file.name).collect()
    };
    let first = ["DSCF0001".to_string()];
    let waiting = |library: &Library| {
        let counts = library.counts("en").unwrap();
        (counts.marked, counts.trashed, counts.trashed_bytes > 0)
    };
    let one = [("2026/2026-08 Tour".to_string(), "DSCF0001".to_string())];
    assert!(gone(&album).is_empty());
    assert_eq!(waiting(&library), (0, 0, false));

    // In the trash, both files of the photo left the album.
    library.mark_photos(&tour, &first, true).unwrap();
    assert_eq!(library.photos_marked().unwrap(), one);
    assert_eq!(waiting(&library), (1, 0, false));
    library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();
    assert_eq!(gone(&album), ["DSCF0001.JPG", "raw/DSCF0001.RAF"]);
    // With its raw file, it is one photo.
    assert_eq!(library.photos_in_trash().unwrap().photos, one);
    assert_eq!(waiting(&library), (0, 1, true));
    // Put back, they did not.
    library.restore_photos(&tour, &first).unwrap();
    assert_eq!(waiting(&library), (0, 0, false));
    assert!(gone(&album).is_empty());

    // The trash emptied, they are still known to have left.
    library.mark_photos(&tour, &first, true).unwrap();
    library.trash_marked(&tour, "2026-08-21T10:00:00Z").unwrap();
    library.empty_trash(&tour).unwrap();
    assert_eq!(gone(&album), ["DSCF0001.JPG", "raw/DSCF0001.RAF"]);

    // A photo moved to another album left the one it was in, and did not
    // leave the one it went to.
    library
        .move_photos(&tour, &["DSCF0002".to_string()], Some("Best"))
        .unwrap();
    assert_eq!(
        gone(&album),
        ["DSCF0001.JPG", "DSCF0002.JPG", "raw/DSCF0001.RAF"]
    );
    let best = root.join("2026/2026-08 Best");
    assert!(gone(&best).is_empty());
    // Moved back, it is no longer gone from the first, and is from the other.
    library
        .move_photos(
            &target(2026, 8, "Best"),
            &["DSCF0002".to_string()],
            Some("Tour"),
        )
        .unwrap();
    assert_eq!(gone(&album), ["DSCF0001.JPG", "raw/DSCF0001.RAF"]);
    assert_eq!(gone(&best), ["DSCF0002.JPG"]);
}

#[test]
fn a_mark_is_kept_in_the_album_and_known_to_the_master() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let marked = |library: &Library| -> Vec<(String, bool)> {
        library
            .photos_in_album("2026/2026-08 Tour")
            .unwrap()
            .into_iter()
            .map(|photo| (photo.stem, photo.marked))
            .collect()
    };

    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();

    let expected = [
        ("DSCF0001".to_string(), true),
        ("DSCF0002".to_string(), false),
    ];
    assert_eq!(marked(&library), expected);
    // The album says so itself: a master built again from it knows.
    drop(library);
    fs::remove_file(root.join(".rangee/library.db")).unwrap();
    let mut library = Library::open_or_create(&root).unwrap();
    library.sync().unwrap();
    assert_eq!(marked(&library), expected);

    library
        .mark_photos(&tour, &["DSCF0001".to_string()], false)
        .unwrap();
    assert!(marked(&library).iter().all(|(_, marked)| !marked));
}

#[test]
fn marked_photos_go_to_the_trash_of_their_album_and_come_back_as_they_were() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let album = root.join("2026/2026-08 Tour");
    let before = library.photos_in_album("2026/2026-08 Tour").unwrap();
    let thumbs_before = ThumbStore::open_or_create(&album).unwrap().all().unwrap();
    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();

    let report = library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();

    assert_eq!((report.moved, report.kept.len()), (1, 0));
    // Both files left the album for its own trash, the raw one included.
    assert_eq!(names_in(&album), ["DSCF0002.JPG", "raw"]);
    assert!(names_in(&album.join("raw")).is_empty());
    assert!(album.join(".rangee/trash/DSCF0001.JPG").is_file());
    assert!(album.join(".rangee/trash/raw/DSCF0001.RAF").is_file());
    let left = library.photos_in_album("2026/2026-08 Tour").unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].stem, "DSCF0002");
    // The album's list of checksums no longer names them, and still holds.
    manifest_is_accepted(&album);
    assert!(library.sync().unwrap().discrepancies.is_empty());
    let trashed = library.trashed_photos(&tour).unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].stem, "DSCF0001");
    assert_eq!(trashed[0].files, ["DSCF0001.JPG", "raw/DSCF0001.RAF"]);
    assert_eq!(trashed[0].trashed_at, "2026-08-20T10:00:00Z");
    assert_eq!(
        library.trashed_thumbnail(&tour, "DSCF0001").unwrap(),
        Some(b"small one".to_vec())
    );
    // The grid is not given the small pictures of the trash.
    let shown = ThumbStore::open_or_create(&album).unwrap().all().unwrap();
    assert_eq!(shown.len(), 1);

    let report = library
        .restore_photos(&tour, &["DSCF0001".to_string()])
        .unwrap();

    assert_eq!((report.moved, report.kept.len()), (1, 0));
    // As before it was marked: same dates, same files, no mark.
    assert_eq!(
        library.photos_in_album("2026/2026-08 Tour").unwrap(),
        before
    );
    assert_eq!(
        ThumbStore::open_or_create(&album).unwrap().all().unwrap(),
        thumbs_before
    );
    assert!(library.trashed_photos(&tour).unwrap().is_empty());
    assert!(names_in(&album.join(".rangee/trash/raw")).is_empty());
    manifest_is_accepted(&album);
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn a_photo_stays_in_the_trash_when_the_album_holds_its_name_again() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    library
        .mark_photos(&tour, &["DSCF0002".to_string()], true)
        .unwrap();
    library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();
    // The card is imported again: the photo is back in the album.
    import_sorted_card(&mut library, &dir.path().join("card"), Some("Tour"));
    assert_eq!(
        library.photos_in_album("2026/2026-08 Tour").unwrap().len(),
        2
    );

    let report = library
        .restore_photos(&tour, &["DSCF0002".to_string()])
        .unwrap();

    assert_eq!(report.moved, 0);
    assert_eq!(report.kept, ["DSCF0002"]);
    assert_eq!(library.trashed_photos(&tour).unwrap().len(), 1);
    // And it cannot go to the trash a second time, which holds its name.
    library
        .mark_photos(&tour, &["DSCF0002".to_string()], true)
        .unwrap();
    let report = library.trash_marked(&tour, "2026-08-21T10:00:00Z").unwrap();
    assert_eq!(report.kept, ["DSCF0002"]);
    assert!(root.join("2026/2026-08 Tour/DSCF0002.JPG").is_file());
    assert!(library.photos_in_album("2026/2026-08 Tour").unwrap()[1].marked);
}

#[test]
fn emptying_the_trash_deletes_what_it_holds_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let album = root.join("2026/2026-08 Tour");
    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();
    library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();
    let size: u64 = library.trashed_photos(&tour).unwrap()[0].size;

    let emptied = library.empty_trash(&tour).unwrap();

    assert_eq!((emptied.photos, emptied.bytes), (1, size));
    assert!(!album.join(".rangee/trash/DSCF0001.JPG").exists());
    assert!(!album.join(".rangee/trash/raw/DSCF0001.RAF").exists());
    assert!(library.trashed_photos(&tour).unwrap().is_empty());
    assert!(
        library
            .trashed_thumbnail(&tour, "DSCF0001")
            .unwrap()
            .is_none()
    );
    // The photo that was not in the trash is untouched.
    assert!(album.join("DSCF0002.JPG").is_file());
    assert_eq!(
        library.photos_in_album("2026/2026-08 Tour").unwrap().len(),
        1
    );
    manifest_is_accepted(&album);
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn a_photo_in_the_trash_still_looks_imported_until_the_trash_is_emptied() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let tour = target(2026, 8, "Tour");
    let on_card = scan_card(&dir.path().join("card")).unwrap();
    let of_first = |file: &&rangee_core::scan::SourceFile| file.name.starts_with("DSCF0001");
    assert!(on_card.iter().filter(of_first).count() == 2);
    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();

    library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();
    for file in &on_card {
        assert!(library.looks_imported(file).unwrap(), "{}", file.name);
    }
    // A master read again from the drive says the same.
    library.rebuild().unwrap();
    for file in &on_card {
        assert!(library.looks_imported(file).unwrap(), "{}", file.name);
    }
    let reopened = Library::open_or_create(&root).unwrap();
    for file in &on_card {
        assert!(reopened.looks_imported(file).unwrap(), "{}", file.name);
    }
    drop(reopened);

    library.empty_trash(&tour).unwrap();
    for file in on_card.iter().filter(of_first) {
        assert!(!library.looks_imported(file).unwrap(), "{}", file.name);
    }
    for file in on_card.iter().filter(|file| !of_first(file)) {
        assert!(library.looks_imported(file).unwrap(), "{}", file.name);
    }
}

#[test]
fn the_photos_of_the_whole_drive_are_listed_the_latest_first() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(SEPTEMBER, b"two")),
            ("DSCF0003.JPG", jpeg(AUGUST_13, b"three")),
            ("DSCF0003.RAF", raf(AUGUST_13, b"raw three")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, None);

    let stems: Vec<String> = library
        .photos_newest_first()
        .unwrap()
        .into_iter()
        .map(|photo| photo.stem)
        .collect();

    // Whatever folder holds them, and a photo in two files once.
    assert_eq!(stems, ["DSCF0002", "DSCF0003", "DSCF0001"]);
}

fn said_of_the_first() -> Annotations {
    Annotations {
        stars: 4,
        label: Some(Label::Green),
        keywords: vec!["concert".to_string(), "Paris".to_string()],
        title: "On stage".to_string(),
        caption: "The first song".to_string(),
        people: Vec::new(),
        lens: None,
    }
}

/// The tour, with all there is to say of its first photo said.
fn annotated_tour(dir: &Path) -> (std::path::PathBuf, Library) {
    let (root, mut library) = tour_of_two_photos(dir);
    let change = Change {
        stars: Some(4),
        label: Some(Some(Label::Green)),
        title: Some("On stage".to_string()),
        caption: Some("The first song".to_string()),
        add_keywords: vec!["concert".to_string(), "Paris".to_string()],
        remove_keywords: Vec::new(),
        lens: None,
    };
    library
        .annotate(&target(2026, 8, "Tour"), &["DSCF0001".to_string()], &change)
        .unwrap();
    (root, library)
}

fn said_on_the_drive(library: &Library) -> Vec<(String, String, Annotations)> {
    library.annotated().unwrap()
}

#[test]
fn what_is_said_of_a_photo_is_written_beside_it_and_known_to_the_master() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let album = root.join("2026/2026-08 Tour");
    let expected = vec![(
        "2026/2026-08 Tour".to_string(),
        "DSCF0001".to_string(),
        said_of_the_first(),
    )];

    // In a file any software reads, and nowhere else beside the photos.
    assert_eq!(
        read_sidecar(&album.join("DSCF0001.xmp")).unwrap(),
        Some(said_of_the_first())
    );
    assert!(!album.join("DSCF0002.xmp").exists());
    assert_eq!(said_on_the_drive(&library), expected);
    // The file is no trouble to the checks of the album.
    manifest_is_accepted(&album);
    assert!(library.sync().unwrap().discrepancies.is_empty());
    // A master read again from the drive says the same.
    library.rebuild().unwrap();
    assert_eq!(said_on_the_drive(&library), expected);
    drop(library);
    let reopened = Library::open_or_create(&root).unwrap();
    assert_eq!(said_on_the_drive(&reopened), expected);
}

#[test]
fn a_change_touches_only_what_it_names_and_an_empty_result_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let tour = target(2026, 8, "Tour");
    let album = root.join("2026/2026-08 Tour");
    let both = ["DSCF0001".to_string(), "DSCF0002".to_string()];

    let change = Change {
        stars: Some(2),
        add_keywords: vec!["PARIS".to_string(), "night".to_string()],
        remove_keywords: vec!["Concert".to_string()],
        ..Change::default()
    };
    library.annotate(&tour, &both, &change).unwrap();

    let said = said_on_the_drive(&library);
    assert_eq!(
        said[0].2,
        Annotations {
            stars: 2,
            keywords: vec!["Paris".to_string(), "night".to_string()],
            ..said_of_the_first()
        }
    );
    assert_eq!(
        said[1].2,
        Annotations {
            stars: 2,
            keywords: vec!["PARIS".to_string(), "night".to_string()],
            ..Annotations::default()
        }
    );

    // Taking everything away from the second photo takes its file away.
    let nothing = Change {
        stars: Some(0),
        remove_keywords: vec!["paris".to_string(), "night".to_string()],
        ..Change::default()
    };
    library
        .annotate(&tour, &["DSCF0002".to_string()], &nothing)
        .unwrap();
    assert!(!album.join("DSCF0002.xmp").exists());
    assert_eq!(said_on_the_drive(&library).len(), 1);
    assert!(library.sync().unwrap().discrepancies.is_empty());

    let unknown = library.annotate(&tour, &["DSCF0009".to_string()], &change);
    assert!(matches!(unknown, Err(Error::NoSuchPhoto { .. })));

    // A wrong name among several changes none of them.
    let before = said_on_the_drive(&library);
    let partly = library.annotate(
        &tour,
        &["DSCF0002".to_string(), "DSCF0009".to_string()],
        &change,
    );
    assert!(matches!(partly, Err(Error::NoSuchPhoto { .. })));
    assert!(!album.join("DSCF0002.xmp").exists());
    assert_eq!(said_on_the_drive(&library), before);
}

#[test]
fn the_files_other_software_keeps_for_a_photo_are_noted_at_each_sync() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    assert!(library.other_sidecars().unwrap().is_empty());

    let album = root.join("2026/2026-08 Tour");
    fs::write(album.join("DSCF0001.JPG.xmp"), "anything").unwrap();
    library.sync().unwrap();
    assert_eq!(
        library.other_sidecars().unwrap(),
        [(
            "2026/2026-08 Tour".to_string(),
            "DSCF0001".to_string(),
            "DSCF0001.JPG.xmp".to_string()
        )]
    );

    fs::remove_file(album.join("DSCF0001.JPG.xmp")).unwrap();
    library.sync().unwrap();
    assert!(library.other_sidecars().unwrap().is_empty());
}

#[test]
fn an_exported_copy_is_known_with_its_photo_and_goes_where_it_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let album = root.join("2026/2026-08 Tour");
    fs::create_dir(album.join("darktable_exported")).unwrap();
    fs::write(album.join("darktable_exported/DSCF0001.jpg"), "edited").unwrap();
    fs::write(album.join("darktable_exported/DSCF0001_01.jpg"), "again").unwrap();
    // A file that is the copy of no photo of the album is left alone.
    fs::write(album.join("darktable_exported/poster.jpg"), "other").unwrap();

    let report = library.sync().unwrap();
    assert!(report.discrepancies.is_empty(), "{report:?}");
    let exports = |library: &Library| -> Vec<(String, String)> {
        library
            .exports()
            .unwrap()
            .into_iter()
            .map(|(album, _, name)| (album, name))
            .collect()
    };
    let tour = "2026/2026-08 Tour".to_string();
    assert_eq!(
        exports(&library),
        [
            (tour.clone(), "darktable_exported/DSCF0001.jpg".to_string()),
            (
                tour.clone(),
                "darktable_exported/DSCF0001_01.jpg".to_string()
            ),
        ]
    );
    assert!(library.other_sidecars().unwrap().is_empty());
    // Their sizes are told with that of the photo's own file.
    let sizes = library.file_sizes(&tour, "DSCF0001").unwrap();
    // The photo's JPEG and raw file, and the two copies.
    assert_eq!(sizes.len(), 4, "{sizes:?}");
    assert!(sizes.contains(&("jpg".to_string(), "edited".len() as u64)));
    assert!(sizes.contains(&("jpg".to_string(), "again".len() as u64)));

    // In the trash with its photo, and back with it.
    library
        .mark_photos(&target(2026, 8, "Tour"), &["DSCF0001".to_string()], true)
        .unwrap();
    library
        .trash_marked(&target(2026, 8, "Tour"), "2026-08-20T10:00:00Z")
        .unwrap();
    assert!(!album.join("darktable_exported/DSCF0001.jpg").exists());
    assert!(album.join("darktable_exported/poster.jpg").exists());
    assert!(
        album
            .join(".rangee/trash/darktable_exported/DSCF0001_01.jpg")
            .exists()
    );
    library
        .restore_photos(&target(2026, 8, "Tour"), &["DSCF0001".to_string()])
        .unwrap();
    assert_eq!(
        fs::read_to_string(album.join("darktable_exported/DSCF0001.jpg")).unwrap(),
        "edited"
    );
}

/// An XMP text as other software writes it for one file, with stars and
/// keywords kept with their parents.
fn other_xmp(stars: u8, keywords: &[&str]) -> String {
    let items: String = keywords
        .iter()
        .map(|word| format!("<rdf:li>{word}</rdf:li>"))
        .collect();
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/" xmp:Rating="{stars}">
   <lr:hierarchicalSubject><rdf:Bag>{items}</rdf:Bag></lr:hierarchicalSubject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"#
    )
}

fn said_of(library: &Library, stem: &str) -> Annotations {
    library
        .annotated()
        .unwrap()
        .into_iter()
        .find(|(_, known, _)| known == stem)
        .map(|(.., said)| said)
        .unwrap_or_default()
}

#[test]
fn what_other_software_says_fills_only_what_a_photo_does_not_have() {
    let dir = tempfile::tempdir().unwrap();
    // DSCF0001 has 4 stars and keywords of its own; DSCF0002 has nothing.
    let (root, mut library) = annotated_tour(dir.path());
    let album = root.join("2026/2026-08 Tour");
    let theirs = other_xmp(2, &["places|Lyon", "darktable|changed"]);
    fs::write(album.join("DSCF0001.JPG.xmp"), &theirs).unwrap();
    fs::write(album.join("DSCF0002.JPG.xmp"), &theirs).unwrap();
    library.sync().unwrap();

    // Shown only: nothing is taken, and nothing is forgotten for later.
    assert_eq!(
        library
            .take_from_other_sidecars(OtherSidecarRule::ShowOnly)
            .unwrap(),
        (0, Vec::new())
    );
    assert!(said_of(&library, "DSCF0002").is_empty());

    let (changed, unreadable) = library
        .take_from_other_sidecars(OtherSidecarRule::FillEmpty)
        .unwrap();
    assert_eq!((changed, unreadable.len()), (1, 0));
    let first = said_of(&library, "DSCF0001");
    assert_eq!(
        (first.stars, &first.keywords[..]),
        (4, &["concert".to_string(), "Paris".to_string()][..])
    );
    let second = said_of(&library, "DSCF0002");
    assert_eq!(
        (second.stars, &second.keywords[..]),
        (2, &["Lyon".to_string()][..])
    );

    // Taken once: what is changed in rangée afterwards is not undone.
    library
        .annotate(
            &target(2026, 8, "Tour"),
            &["DSCF0002".to_string()],
            &Change {
                stars: Some(5),
                ..Change::default()
            },
        )
        .unwrap();
    library.sync().unwrap();
    assert_eq!(
        library
            .take_from_other_sidecars(OtherSidecarRule::LatestWins)
            .unwrap()
            .0,
        0
    );
    assert_eq!(said_of(&library, "DSCF0002").stars, 5);
}

#[test]
fn the_latest_of_two_files_wins_without_taking_anything_away() {
    let said = Annotations {
        stars: 4,
        title: "Mine".to_string(),
        keywords: vec!["concert".to_string()],
        ..Annotations::default()
    };
    let other = Annotations {
        stars: 2,
        keywords: vec!["Lyon".to_string()],
        ..Annotations::default()
    };
    // The other file is older: nothing of what the photo has is replaced.
    let older = taken_from_other(OtherSidecarRule::LatestWins, &said, Some(200), &other, 100);
    assert_eq!(older.applied_to(&said), said);
    // It is newer: its stars and keywords replace; the title, of which it
    // says nothing, stays.
    let newer = taken_from_other(OtherSidecarRule::LatestWins, &said, Some(200), &other, 300);
    assert_eq!(
        newer.applied_to(&said),
        Annotations {
            stars: 2,
            title: "Mine".to_string(),
            keywords: vec!["Lyon".to_string()],
            ..Annotations::default()
        }
    );
    // A photo rangée has no file for takes what the other says.
    let first = taken_from_other(
        OtherSidecarRule::LatestWins,
        &Annotations::default(),
        None,
        &other,
        100,
    );
    assert_eq!(first.applied_to(&Annotations::default()), other);
}

#[test]
fn a_file_of_other_software_that_cannot_be_read_is_told_once() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    fs::write(root.join("2026/2026-08 Tour/DSCF0001.JPG.xmp"), "not xmp").unwrap();
    library.sync().unwrap();
    let told = |library: &mut Library| {
        library
            .take_from_other_sidecars(OtherSidecarRule::FillEmpty)
            .unwrap()
            .1
    };
    assert_eq!(told(&mut library), ["2026/2026-08 Tour/DSCF0001.JPG.xmp"]);
    assert!(told(&mut library).is_empty());
}

#[test]
fn keywords_are_listed_with_their_photos_whatever_their_case() {
    let dir = tempfile::tempdir().unwrap();
    let (_root, mut library) = annotated_tour(dir.path());
    library
        .annotate(
            &target(2026, 8, "Tour"),
            &["DSCF0002".to_string()],
            &Change {
                add_keywords: vec!["PARIS".to_string(), "night out".to_string()],
                ..Change::default()
            },
        )
        .unwrap();

    assert_eq!(
        library.keywords().unwrap(),
        [
            ("concert".to_string(), 1),
            ("night out".to_string(), 1),
            ("PARIS".to_string(), 2),
        ]
    );
    let with = |word: &str| -> Vec<String> {
        library
            .photos_with_keyword(word)
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(with("paris"), ["DSCF0001", "DSCF0002"]);
    assert_eq!(with("night out"), ["DSCF0002"]);
    assert!(with("night").is_empty());
}

#[test]
fn keywords_are_found_in_english_and_in_the_language_of_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let (_root, mut library) = annotated_tour(dir.path());
    let change = Change {
        add_keywords: vec!["belt".to_string()],
        ..Change::default()
    };
    library
        .annotate(&target(2026, 8, "Tour"), &["DSCF0002".to_string()], &change)
        .unwrap();
    let found = |text: &str, language: &str| -> Vec<String> {
        let search = rangee_core::search::Search::parse(text).unwrap();
        library
            .photos_matching(&search.in_language(language))
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(found("Ceinture", "fr"), ["DSCF0002"]);
    assert_eq!(found("belt", "fr"), ["DSCF0002"]);
    assert_eq!(found("kind:photo ceinture", "fr"), ["DSCF0002"]);
    // One word after the other: each keeps its own values.
    assert!(found("ceinture concert", "fr").is_empty());
    assert_eq!(found("concert Paris stars:4", "fr"), ["DSCF0001"]);
    assert!(found("ceinture", "en").is_empty());
}

#[test]
fn photos_are_found_by_when_and_where_they_were_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (paris, lyon) = ((48.8822, 2.3372), (45.7705, 4.8556));
    let card_root = card(
        &dir.path().join("card"),
        &[
            (
                "DSCF0001.JPG",
                jpeg_at("2024:07:14 10:00:00", paris.0, paris.1, b"1"),
            ),
            (
                "DSCF0002.JPG",
                jpeg_at("2024:12:31 23:59:59", lyon.0, lyon.1, b"2"),
            ),
            ("DSCF0003.JPG", jpeg("2025:01:01 00:00:00", b"3")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_sorted_card(&mut library, &card_root, None);
    for (position, language, city) in [(paris, "fr", "Paris"), (paris, "it", "Parigi")] {
        library
            .remember_place(
                PlaceKey::of(position),
                language,
                &named("France", city, "Pigalle"),
            )
            .unwrap();
    }
    let found = |text: &str| -> Vec<String> {
        library
            .photos_matching(&rangee_core::search::Search::parse(text).unwrap())
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(found("date:2024"), ["DSCF0001", "DSCF0002"]);
    assert_eq!(found("date:2024-07"), ["DSCF0001"]);
    assert_eq!(found("date:2024-12-31"), ["DSCF0002"]);
    assert_eq!(found("date:2024-12-31..2025-01"), ["DSCF0002", "DSCF0003"]);
    assert_eq!(found("date:2024-2025").len(), 3);
    assert!(found("date:2023").is_empty());
    // In any language, by the city, the country or the district.
    for place in ["paris", "Parigi", "frânce", "pigalle"] {
        assert_eq!(found(&format!("place:{place}")), ["DSCF0001"], "{place}");
    }
    // Lyon was never named: nothing is said of it.
    assert!(found("place:Lyon").is_empty());
    assert!(found("place:Paris date:2025").is_empty());
}

#[test]
fn accents_and_capitals_do_not_count_in_a_search() {
    use rangee_core::asked::{Wanted, search_for};
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let tour = target(2026, 8, "Tour");
    let change = Change {
        title: Some("Une soirée".to_string()),
        caption: Some("Le cœur de la FÊTE".to_string()),
        add_keywords: vec!["forest".to_string(), "Pêche à pied".to_string()],
        ..Change::default()
    };
    library
        .annotate(&tour, &["DSCF0002".to_string()], &change)
        .unwrap();
    let name = |library: &mut Library, stem: &str, names: &[&str]| {
        let mut folder = FolderDb::open_or_create(&root.join("2026/2026-08 Tour")).unwrap();
        let face = || ClearFace {
            x: 0.5,
            y: 0.4,
            width: 0.1,
            signature: [0.5; SIGNATURE_LENGTH],
            picture: b"a face".to_vec(),
        };
        let faces: Vec<ClearFace> = names.iter().map(|_| face()).collect();
        folder.set_faces(stem, &faces).unwrap();
        for (number, name) in names.iter().enumerate() {
            let is = SaidOfFace::Is(name.to_string());
            folder.say_of_face(stem, number, &is).unwrap();
        }
        drop(folder);
        library.rebuild().unwrap();
    };
    name(&mut library, "DSCF0001", &["Zoe"]);
    name(&mut library, "DSCF0002", &["Héloïse", "Zoé"]);
    let found = |text: &str, language: &str| -> Vec<String> {
        let search = rangee_core::search::Search::parse(text).unwrap();
        library
            .photos_matching(&search.in_language(language))
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    for typed in [
        "heloise",
        "HÉLOÏSE",
        "helo",
        "person:heloise",
        "person:\"HÉLOÏSE\"",
        "soiree",
        "fête",
        "coeur",
        "\"peche a pied\"",
        // The keyword "forest", as French shows it: "forêt".
        "foret",
        "FORÊT",
    ] {
        assert_eq!(found(typed, "fr"), ["DSCF0002"], "{typed}");
    }
    assert!(found("heloisa", "fr").is_empty());
    // Two people told apart by an accent only each keep their page.
    assert_eq!(found("person:Zoe", "fr"), ["DSCF0001"]);
    assert_eq!(found("person:Zoé", "fr"), ["DSCF0002"]);
    assert_eq!(found("zoe", "fr"), ["DSCF0001", "DSCF0002"]);

    for (said, asked) in [
        ("heloise", "person:Héloïse"),
        ("zoe", "person:Zoe"),
        ("zoé", "person:Zoé"),
    ] {
        let wanted = Wanted {
            people: vec![said.to_string()],
            ..Wanted::default()
        };
        assert_eq!(search_for(&library, &wanted, "fr").unwrap().0, asked);
    }
}

#[test]
fn a_sentence_becomes_a_search_of_what_the_drive_has() {
    use rangee_core::asked::{Wanted, search_for};
    let dir = tempfile::tempdir().unwrap();
    // The first photo has the keywords "concert" and "Paris".
    let (_root, mut library) = annotated_tour(dir.path());
    let change = Change {
        add_keywords: vec!["belt".to_string()],
        ..Change::default()
    };
    library
        .annotate(&target(2026, 8, "Tour"), &["DSCF0002".to_string()], &change)
        .unwrap();
    let words = |words: &[&str]| words.iter().map(|word| word.to_string()).collect();
    let wanted = Wanted {
        people: words(&["Nobody"]),
        // Not a named place here, but a word of the photos.
        places: words(&["Paris", "Atlantis"]),
        dates: Some(("2026".to_string(), "2026".to_string())),
        things: vec![("une ceinture".to_string(), "belt".to_string())],
        videos: true,
        best: true,
    };
    assert_eq!(
        search_for(&library, &wanted, "fr").unwrap(),
        (
            "date:2026 Paris ceinture kind:video hearts:4+".to_string(),
            words(&["Nobody", "Atlantis"])
        )
    );
    // A year without a photo, and nothing else, leaves nothing to look for.
    let never = Wanted {
        dates: Some(("1990".to_string(), "1991".to_string())),
        ..Wanted::default()
    };
    assert_eq!(
        search_for(&library, &never, "en").unwrap(),
        (String::new(), words(&["1990..1991"]))
    );
}

#[test]
fn photos_are_found_by_their_stars_label_and_words() {
    let dir = tempfile::tempdir().unwrap();
    // The first photo has 4 stars, a green label, a title, a caption and
    // two keywords; nothing is said of the second.
    let (_root, library) = annotated_tour(dir.path());
    let found = |text: &str| -> Vec<String> {
        library
            .photos_matching(&rangee_core::search::Search::parse(text).unwrap())
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    let (first, second, both) = (["DSCF0001"], ["DSCF0002"], ["DSCF0001", "DSCF0002"]);

    assert_eq!(found("stars:4"), first);
    assert_eq!(found("stars:3+"), first);
    assert!(found("stars:5").is_empty());
    // A photo nothing is said of has no star and no label.
    assert_eq!(found("stars:0"), second);
    assert_eq!(found("stars:0+"), both);
    assert_eq!(found("label:green"), first);
    assert!(found("label:red").is_empty());
    assert_eq!(found("label:none"), second);
    // A keyword whole, or part of the title or of the caption.
    assert_eq!(found("paris"), first);
    assert!(found("par").is_empty());
    assert_eq!(found("stage"), first);
    assert_eq!(found("\"first song\""), first);
    // Every term must match.
    assert_eq!(found("stars:4+ label:green concert"), first);
    assert!(found("stars:4+ label:green nowhere").is_empty());
    assert!(found("stars:0 concert").is_empty());
}

#[test]
fn what_other_software_writes_or_deletes_is_read_at_the_next_sync() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let album = root.join("2026/2026-08 Tour");

    // Another program rates the second photo and rewrites the first one's file.
    let theirs = Annotations {
        stars: 5,
        keywords: vec!["from elsewhere".to_string()],
        ..Annotations::default()
    };
    write_sidecar(&album.join("DSCF0002.xmp"), &theirs).unwrap();
    fs::write(album.join("DSCF0001.xmp"), to_xmp(&Annotations::default())).unwrap();

    let report = library.sync().unwrap();

    assert!(
        report.discrepancies.is_empty(),
        "{:?}",
        report.discrepancies
    );
    assert_eq!(report.refreshed, ["2026/2026-08 Tour"]);
    let said = said_on_the_drive(&library);
    assert_eq!(said[0].2, Annotations::default());
    assert_eq!(said[1].2, theirs);
    // Nothing more to read the next time.
    assert_eq!(library.sync().unwrap().unchanged, 1);

    fs::remove_file(album.join("DSCF0002.xmp")).unwrap();
    library.sync().unwrap();
    assert_eq!(said_on_the_drive(&library).len(), 1);
    manifest_is_accepted(&album);
}

#[test]
fn the_files_darktable_writes_are_no_trouble_but_a_stray_or_broken_one_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let album = root.join("2026/2026-08 Tour");
    fs::write(album.join("DSCF0001.JPG.xmp"), "darktable's").unwrap();
    fs::write(album.join("raw/DSCF0001.RAF.xmp"), "darktable's").unwrap();
    assert!(library.sync().unwrap().discrepancies.is_empty());

    fs::write(album.join("DSCF0777.xmp"), "about no photo").unwrap();
    fs::write(album.join("DSCF0002.xmp"), "<not xmp").unwrap();
    let found: Vec<(String, DiscrepancyKind)> = library
        .sync()
        .unwrap()
        .discrepancies
        .into_iter()
        .map(|found| (found.name, found.kind))
        .collect();
    assert_eq!(
        found,
        [
            ("DSCF0777.xmp".to_string(), DiscrepancyKind::Untracked),
            ("DSCF0002.xmp".to_string(), DiscrepancyKind::Unreadable),
        ]
    );
    // The rest of the drive is read all the same.
    assert_eq!(
        library.photos_in_album("2026/2026-08 Tour").unwrap().len(),
        2
    );
}

#[test]
fn what_is_said_of_a_photo_follows_it_to_another_album() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let tour = root.join("2026/2026-08 Tour");
    fs::write(tour.join("raw/DSCF0001.RAF.xmp"), "darktable's").unwrap();

    let report = library
        .move_photos(
            &target(2026, 8, "Tour"),
            &["DSCF0001".to_string()],
            Some("Best"),
        )
        .unwrap();

    assert_eq!(report.moved, 1);
    let best = root.join("2026/2026-08 Best");
    assert_eq!(
        read_sidecar(&best.join("DSCF0001.xmp")).unwrap(),
        Some(said_of_the_first())
    );
    assert_eq!(
        fs::read_to_string(best.join("raw/DSCF0001.RAF.xmp")).unwrap(),
        "darktable's"
    );
    assert!(!tour.join("DSCF0001.xmp").exists());
    assert!(!tour.join("raw/DSCF0001.RAF.xmp").exists());
    assert_eq!(
        said_on_the_drive(&library),
        [(
            "2026/2026-08 Best".to_string(),
            "DSCF0001".to_string(),
            said_of_the_first()
        )]
    );
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

/// The tour of [`annotated_tour`], its first photo measured, described, with
/// a face the user named, and shared.
fn tour_with_all_known(dir: &Path) -> (std::path::PathBuf, Library) {
    let (root, library) = annotated_tour(dir);
    let mut folder = FolderDb::open_or_create(&root.join("2026/2026-08 Tour")).unwrap();
    folder
        .set_measures(
            "DSCF0001",
            Some(&Measures {
                sharpness: 12.0,
                sharpest_areas: 34.0,
                blown: 1.0,
                crushed: 2.0,
                brightness: 120.0,
                contrast: 50.0,
                fingerprint: [7; 32],
                face: None,
                face_parts: Vec::new(),
                grain: None,
                leans: None,
            }),
        )
        .unwrap();
    folder
        .set_described(
            "DSCF0001",
            &Described {
                model: "a model".to_string(),
                title: Some("A concert".to_string()),
                caption: "The first song".to_string(),
                keywords: vec!["concert".to_string()],
            },
        )
        .unwrap();
    folder
        .set_faces(
            "DSCF0001",
            &[ClearFace {
                x: 0.5,
                y: 0.4,
                width: 0.1,
                signature: [0.5; SIGNATURE_LENGTH],
                picture: b"a face".to_vec(),
            }],
        )
        .unwrap();
    folder
        .say_of_face("DSCF0001", 0, &SaidOfFace::Is("Lou".to_string()))
        .unwrap();
    folder
        .set_published(
            "DSCF0001",
            &Published {
                service: "immich".to_string(),
                at: "2026-08-20T10:00:00Z".to_string(),
                link: "https://photos.example/1".to_string(),
                code: Some("R7K2".to_string()),
            },
        )
        .unwrap();
    (root, library)
}

/// What rangée worked out of the photos of a folder and where it shared
/// them, and when what is said of them changed.
#[derive(Debug, PartialEq)]
struct AllKnown {
    measures: Vec<(String, Measures)>,
    described: Vec<(String, Described)>,
    faces: Vec<(String, Vec<KeptFace>)>,
    published: Vec<(String, Published)>,
    changed: Vec<(String, Said, String)>,
}

fn all_known(folder: &Path) -> AllKnown {
    let folder = FolderDb::open_or_create(folder).unwrap();
    AllKnown {
        measures: folder.measures().unwrap(),
        described: folder.described().unwrap(),
        faces: folder.faces().unwrap(),
        published: folder.published().unwrap(),
        changed: folder.changed().unwrap(),
    }
}

/// Nothing known of any photo.
fn nothing_known() -> AllKnown {
    AllKnown {
        measures: Vec::new(),
        described: Vec::new(),
        faces: Vec::new(),
        published: Vec::new(),
        changed: Vec::new(),
    }
}

#[test]
fn all_that_is_known_of_a_photo_follows_it_to_another_album_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_with_all_known(dir.path());
    let (tour, best) = (target(2026, 8, "Tour"), target(2026, 8, "Best"));
    let (tour_dir, best_dir) = (
        root.join("2026/2026-08 Tour"),
        root.join("2026/2026-08 Best"),
    );
    let first = ["DSCF0001".to_string()];
    library.mark_photos(&tour, &first, true).unwrap();
    let before = all_known(&tour_dir);
    assert_eq!((before.measures.len(), before.described.len()), (1, 1));
    assert_eq!((before.faces.len(), before.published.len()), (1, 1));
    assert!(!before.changed.is_empty());

    library.move_photos(&tour, &first, Some("Best")).unwrap();

    assert_eq!(all_known(&best_dir), before);
    assert_eq!(all_known(&tour_dir), nothing_known());
    let there = FolderDb::open_or_create(&best_dir).unwrap();
    assert!(there.faces_unlooked().unwrap().is_empty());
    assert!(library.photos_in_album("2026/2026-08 Best").unwrap()[0].marked);
    assert_eq!(library.published().unwrap().len(), 1);

    library.move_photos(&best, &first, Some("Tour")).unwrap();
    assert_eq!(all_known(&tour_dir), before);
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn a_photo_shared_twice_on_a_service_keeps_both_links() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_with_all_known(dir.path());
    let tour_dir = root.join("2026/2026-08 Tour");
    let link = |service: &str, at: &str, number: u32| Published {
        service: service.to_string(),
        at: format!("2026-08-{at}T10:00:00Z"),
        link: format!("https://{service}.example/{number}"),
        code: None,
    };
    let folder = FolderDb::open_or_create(&tour_dir).unwrap();
    for shared in [link("pixelfed", "22", 2), link("pixelfed", "21", 1)] {
        folder.set_published("DSCF0001", &shared).unwrap();
    }
    folder.write_manifest_and_state().unwrap();
    // The latest first on each service.
    let links = |all: Vec<Published>| all.into_iter().map(|one| one.link).collect::<Vec<_>>();
    let expected = [
        "https://photos.example/1",
        "https://pixelfed.example/2",
        "https://pixelfed.example/1",
    ];
    let of_folder = |folder: &FolderDb| {
        links(
            folder
                .published()
                .unwrap()
                .into_iter()
                .map(|one| one.1)
                .collect(),
        )
    };
    let of_library = |library: &Library| {
        links(
            library
                .published()
                .unwrap()
                .into_iter()
                .map(|one| one.2)
                .collect(),
        )
    };
    assert_eq!(of_folder(&folder), expected);
    library.sync().unwrap();
    assert_eq!(of_library(&library), expected);

    let (tour, first) = (target(2026, 8, "Tour"), ["DSCF0001".to_string()]);
    library.mark_photos(&tour, &first, true).unwrap();
    library.trash_marked(&tour, "2026-08-23T10:00:00Z").unwrap();
    library.restore_photos(&tour, &first).unwrap();
    assert_eq!(of_folder(&folder), expected);
    assert_eq!(of_library(&library), expected);
}

/// Puts the table of links of a database back as it was when a photo kept
/// one link only on each service.
fn with_one_link_for_each_service(db: &Path, photo: &str, version: u32) {
    let columns = photo
        .replace(" INTEGER NOT NULL", "")
        .replace(" TEXT NOT NULL", "");
    rusqlite::Connection::open(db)
        .unwrap()
        .execute_batch(&format!(
            "ALTER TABLE published RENAME TO now;
             CREATE TABLE published ({photo}, service TEXT NOT NULL, at TEXT NOT NULL,
                 link TEXT NOT NULL, PRIMARY KEY ({}, service));
             INSERT INTO published SELECT {}, service, at, link FROM now; DROP TABLE now;
             ALTER TABLE measures DROP COLUMN face_parts;
             PRAGMA user_version = {version};",
            columns, columns
        ))
        .unwrap();
}

#[test]
fn the_links_known_before_photos_kept_several_are_still_there() {
    let dir = tempfile::tempdir().unwrap();
    let (root, library) = tour_with_all_known(dir.path());
    let tour_dir = root.join("2026/2026-08 Tour");
    FolderDb::open_or_create(&tour_dir)
        .unwrap()
        .write_manifest_and_state()
        .unwrap();
    drop(library);
    let mut library = Library::open_or_create(&root).unwrap();
    library.sync().unwrap();
    let mut before = library.published().unwrap();
    assert_eq!(before.len(), 1);
    // The code came later than all that.
    before[0].2.code = None;
    drop(library);
    with_one_link_for_each_service(
        &tour_dir.join(".rangee/folder.db"),
        "photo_id INTEGER NOT NULL",
        21,
    );
    with_one_link_for_each_service(
        &root.join(".rangee/library.db"),
        "album_id INTEGER NOT NULL, stem TEXT NOT NULL",
        22,
    );

    let library = Library::open_or_create(&root).unwrap();
    assert_eq!(library.published().unwrap(), before);
    let folder = FolderDb::open_or_create(&tour_dir).unwrap();
    let again = Published {
        service: "immich".to_string(),
        at: "2026-08-25T10:00:00Z".to_string(),
        link: "https://photos.example/2".to_string(),
        code: None,
    };
    folder.set_published("DSCF0001", &again).unwrap();
    let kept = folder.published().unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!((&kept[0].1, &kept[1].1), (&again, &before[0].2));
}

#[test]
fn the_links_known_before_copies_bore_a_code_are_still_there() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_with_all_known(dir.path());
    let tour_dir = root.join("2026/2026-08 Tour");
    let tour = target(2026, 8, "Tour");
    library.refresh_album(&tour).unwrap();
    let mut before = library.published().unwrap();
    assert_eq!(before.len(), 1);
    before[0].2.code = None;
    drop(library);
    for db in [
        tour_dir.join(".rangee/folder.db"),
        root.join(".rangee/library.db"),
    ] {
        rusqlite::Connection::open(db)
            .unwrap()
            .execute_batch("ALTER TABLE published DROP COLUMN code; PRAGMA user_version = 25;")
            .unwrap();
    }

    let mut library = Library::open_or_create(&root).unwrap();
    assert_eq!(library.published().unwrap(), before);
    library.refresh_album(&tour).unwrap();
    assert_eq!(library.published().unwrap(), before);
}

#[test]
fn all_that_is_known_of_a_photo_comes_back_with_it_from_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_with_all_known(dir.path());
    let tour = target(2026, 8, "Tour");
    let tour_dir = root.join("2026/2026-08 Tour");
    let trash_dir = tour_dir.join(".rangee/trash");
    let first = ["DSCF0001".to_string()];
    let before = all_known(&tour_dir);

    // Twice: what was kept the first time is not in the way.
    for _ in 0..2 {
        library.mark_photos(&tour, &first, true).unwrap();
        library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();
        assert_eq!(all_known(&tour_dir), nothing_known());
        assert!(library.published().unwrap().is_empty());

        library.restore_photos(&tour, &first).unwrap();
        let mut after = all_known(&tour_dir);
        // Coming back takes the mark away, which is said now.
        let marks = after.changed.iter().filter(|said| said.1 == Said::Mark);
        assert_eq!(marks.count(), 1);
        after.changed.retain(|said| said.1 != Said::Mark);
        assert_eq!(after, before);
        assert_eq!(all_known(&trash_dir), nothing_known());
        assert!(!library.photos_in_album("2026/2026-08 Tour").unwrap()[0].marked);
    }

    // Deleted for good, nothing is kept of it.
    library.mark_photos(&tour, &first, true).unwrap();
    library.trash_marked(&tour, "2026-08-21T10:00:00Z").unwrap();
    assert_eq!(all_known(&trash_dir).faces, before.faces);
    library.empty_trash(&tour).unwrap();
    assert_eq!(all_known(&trash_dir), nothing_known());
    assert!(library.sync().unwrap().discrepancies.is_empty());
}

#[test]
fn what_is_said_of_a_photo_goes_to_the_trash_with_it_and_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = annotated_tour(dir.path());
    let tour = target(2026, 8, "Tour");
    let album = root.join("2026/2026-08 Tour");
    fs::write(album.join("DSCF0001.JPG.xmp"), "darktable's").unwrap();
    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();

    library.trash_marked(&tour, "2026-08-20T10:00:00Z").unwrap();

    assert!(!album.join("DSCF0001.xmp").exists());
    assert!(!album.join("DSCF0001.JPG.xmp").exists());
    assert!(album.join(".rangee/trash/DSCF0001.xmp").is_file());
    assert!(album.join(".rangee/trash/DSCF0001.JPG.xmp").is_file());
    assert!(said_on_the_drive(&library).is_empty());
    assert!(library.sync().unwrap().discrepancies.is_empty());

    library
        .restore_photos(&tour, &["DSCF0001".to_string()])
        .unwrap();

    assert_eq!(said_on_the_drive(&library)[0].2, said_of_the_first());
    assert!(album.join("DSCF0001.JPG.xmp").is_file());
    assert!(library.sync().unwrap().discrepancies.is_empty());
    manifest_is_accepted(&album);

    // Deleted for good, it leaves nothing behind.
    library
        .mark_photos(&tour, &["DSCF0001".to_string()], true)
        .unwrap();
    library.trash_marked(&tour, "2026-08-21T10:00:00Z").unwrap();
    library.empty_trash(&tour).unwrap();
    let left: Vec<String> = fs::read_dir(album.join(".rangee/trash"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != "raw")
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn an_album_from_before_xmp_files_keeps_its_checksum_and_can_be_annotated() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_of_two_photos(dir.path());
    let album = root.join("2026/2026-08 Tour");
    let before = FolderDb::open_or_create(&album)
        .unwrap()
        .checksum()
        .unwrap();

    library
        .annotate(
            &target(2026, 8, "Tour"),
            &["DSCF0002".to_string()],
            &Change {
                stars: Some(1),
                ..Change::default()
            },
        )
        .unwrap();
    let rated = FolderDb::open_or_create(&album)
        .unwrap()
        .checksum()
        .unwrap();
    assert_ne!(rated, before);

    library
        .annotate(
            &target(2026, 8, "Tour"),
            &["DSCF0002".to_string()],
            &Change {
                stars: Some(0),
                ..Change::default()
            },
        )
        .unwrap();
    let cleared = FolderDb::open_or_create(&album)
        .unwrap()
        .checksum()
        .unwrap();
    assert_eq!(cleared, before);
}

/// An album named Tour with one photo in August 2026 and one in September.
fn tour_over_two_months(dir: &Path) -> (std::path::PathBuf, Library) {
    let card_root = card(
        &dir.join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0002.JPG", jpeg(SEPTEMBER, b"two")),
        ],
    );
    let root = dir.join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    (root, library)
}

#[test]
fn an_album_over_several_months_has_one_folder_per_month() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_over_two_months(dir.path());

    // Its folder is named without a month, beside the months of the year.
    assert_eq!(names_in(&root.join("2026")), ["Tour"]);
    assert_eq!(names_in(&root.join("2026/Tour")), ["2026-08", "2026-09"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/Tour/2026-08/2026-08-12",
            "2026/Tour/2026-09/2026-09-01"
        ]
    );
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-09/2026-09-01")),
        ["DSCF0002.JPG"]
    );
    // All of it, or one of its months, can be listed at once.
    let stems = |folder: &str| -> Vec<String> {
        library
            .photos_under(folder)
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(stems("2026/Tour"), ["DSCF0001", "DSCF0002"]);
    assert_eq!(stems("2026/Tour/2026-09"), ["DSCF0002"]);
    // A folder whose name only starts the same is another one.
    assert!(stems("2026/Tou").is_empty());
    // The drive reads the same when opened again.
    let report = library.sync().unwrap();
    assert!(report.discrepancies.is_empty(), "{report:?}");
    assert!(report.removed.is_empty(), "{report:?}");
    assert_eq!(library.album_paths().unwrap().len(), 2);
}

#[test]
fn an_album_named_again_in_another_month_grows_and_never_shrinks_back() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", jpeg(AUGUST, b"one"))],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_sorted_card(&mut library, &card_root, Some("Tour"));
    assert_eq!(names_in(&root.join("2026")), ["2026-08 Tour"]);

    // The same name a month later is the same album: it changes shape.
    let later = card(
        &dir.path().join("later"),
        &[("DSCF0002.JPG", jpeg(SEPTEMBER, b"two"))],
    );
    import_sorted_card(&mut library, &later, Some("Tour"));
    assert_eq!(names_in(&root.join("2026")), ["Tour"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/Tour/2026-08/2026-08-12",
            "2026/Tour/2026-09/2026-09-01"
        ]
    );
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-08/2026-08-12")),
        ["DSCF0001.JPG"]
    );

    // One more photo of a day it has keeps the shape it grew to.
    let again = card(
        &dir.path().join("again"),
        &[("DSCF0003.JPG", jpeg(AUGUST, b"three"))],
    );
    import_sorted_card(&mut library, &again, Some("Tour"));
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-08/2026-08-12")),
        ["DSCF0001.JPG", "DSCF0003.JPG"]
    );
    let report = library.sync().unwrap();
    assert!(report.discrepancies.is_empty(), "{report:?}");
}

#[test]
fn an_album_over_several_years_is_at_the_root_of_the_drive() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_over_two_months(dir.path());
    let next_year = card(
        &dir.path().join("next"),
        &[("DSCF0003.JPG", jpeg("2027:01:05 10:00:00", b"three"))],
    );

    import_sorted_card(&mut library, &next_year, Some("Tour"));

    assert_eq!(names_in(&root.join("Tour")), ["2026", "2027"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "Tour/2026/2026-08/2026-08-12",
            "Tour/2026/2026-09/2026-09-01",
            "Tour/2027/2027-01/2027-01-05",
        ]
    );
    // Nothing of it is left under the year it started in.
    assert!(!root.join("2026").exists());
    // Each day folder kept its own checksums: all its photos still verify.
    let report = library.sync().unwrap();
    assert!(report.discrepancies.is_empty(), "{report:?}");
    assert_eq!(library.album_paths().unwrap().len(), 3);
    // A master made again from the folders finds the album there.
    drop(library);
    fs::remove_file(root.join(".rangee/library.db")).unwrap();
    let mut library = Library::open_or_create(&root).unwrap();
    library.sync().unwrap();
    assert_eq!(library.album_paths().unwrap().len(), 3);
}

#[test]
fn an_album_left_in_two_shapes_is_brought_together_when_the_drive_is_opened() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_over_two_months(dir.path());
    // As an unplugged drive leaves it: one day folder still where it was
    // before the album grew.
    fs::create_dir(root.join("2026/2026-08 Tour")).unwrap();
    fs::rename(
        root.join("2026/Tour/2026-08/2026-08-12"),
        root.join("2026/2026-08 Tour/2026-08-12"),
    )
    .unwrap();
    fs::remove_dir(root.join("2026/Tour/2026-08")).unwrap();

    let report = library.sync().unwrap();

    assert!(report.discrepancies.is_empty(), "{report:?}");
    assert_eq!(names_in(&root.join("2026")), ["Tour"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/Tour/2026-08/2026-08-12",
            "2026/Tour/2026-09/2026-09-01"
        ]
    );
    assert_eq!(
        names_in(&root.join("2026/Tour/2026-08/2026-08-12")),
        ["DSCF0001.JPG"]
    );
}

#[test]
fn an_album_cannot_be_named_like_a_year_or_a_month() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    for name in ["2026", "2026-06"] {
        assert!(
            matches!(
                library.create_album(2026, 6, name),
                Err(Error::InvalidAlbumName { .. })
            ),
            "{name}"
        );
    }
    // A name that only starts like one is fine.
    library.create_album(2026, 6, "2026 in review").unwrap();
}

#[test]
fn an_album_over_several_months_is_renamed_and_trashed_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_over_two_months(dir.path());

    library.rename_album("Tour", "Summer").unwrap();
    assert_eq!(names_in(&root.join("2026")), ["Summer"]);
    assert_eq!(
        library.album_paths().unwrap(),
        [
            "2026/Summer/2026-08/2026-08-12",
            "2026/Summer/2026-09/2026-09-01"
        ]
    );

    let trashed = library
        .trash_album("Summer", "2026-12-19T15:00:00Z")
        .unwrap();
    assert!(library.album_paths().unwrap().is_empty());
    assert!(!root.join("2026/Summer").exists());
    assert_eq!(
        names_in(&trashed.join("2026-09/2026-09-01")),
        ["DSCF0002.JPG"]
    );
}

#[test]
fn a_folder_at_the_root_that_is_not_an_album_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (root, mut library) = tour_over_two_months(dir.path());
    fs::create_dir_all(root.join("Documents/2026/2026-08/2026-08-12")).unwrap();
    fs::write(root.join("Documents/2026/notes.txt"), "mine").unwrap();

    let report = library.sync().unwrap();

    assert!(report.discrepancies.is_empty(), "{report:?}");
    assert_eq!(library.album_paths().unwrap().len(), 2);
    assert_eq!(
        fs::read_to_string(root.join("Documents/2026/notes.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn an_album_of_before_reads_once_what_took_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            (
                "DSCF0001.JPG",
                common::jpeg_taken_with(
                    "2026:08:14 10:00:00",
                    ("FUJIFILM", "X-T4"),
                    "XF23mmF2 R WR",
                    400,
                ),
            ),
            // Says when it was taken and nothing of what took it.
            ("DSCF0002.JPG", jpeg("2026:08:14 10:05:00", b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let tour = target(2026, 8, "Tour");
    let album = import_card(&mut library, &card_root, &tour).album_dir;
    let folder = || FolderDb::open_or_create(&album).unwrap();
    // An album made now has nothing to catch up with.
    assert_eq!(folder().catch_up_how_taken(&never()).unwrap(), 0);

    // As it was before albums kept what took their photos.
    rusqlite::Connection::open(album.join(".rangee/folder.db"))
        .unwrap()
        .execute_batch("DELETE FROM how_taken; DROP TABLE done_once; PRAGMA user_version = 15;")
        .unwrap();
    assert!(folder().how_taken().unwrap().is_empty());

    // Stopped before it began, it is still to do.
    assert_eq!(
        folder().catch_up_how_taken(&AtomicBool::new(true)).unwrap(),
        0
    );
    assert_eq!(folder().catch_up_how_taken(&never()).unwrap(), 1);
    let taken = folder().how_taken().unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].0, "DSCF0001");
    assert_eq!(taken[0].1.camera.as_deref(), Some("FUJIFILM X-T4"));

    // Done once: the photo that says nothing is not read again, were its
    // file even away.
    fs::remove_file(album.join("DSCF0002.JPG")).unwrap();
    assert_eq!(folder().catch_up_how_taken(&never()).unwrap(), 0);
}

#[test]
fn an_album_keeps_what_took_each_photo_through_moves_and_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            (
                "DSCF0001.JPG",
                common::jpeg_taken_with(
                    "2026:08:14 10:00:00",
                    ("FUJIFILM", "X-T4"),
                    "XF23mmF2 R WR",
                    400,
                ),
            ),
            // Says when it was taken and nothing of what took it.
            ("DSCF0002.JPG", jpeg("2026:08:14 10:05:00", b"two")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let tour = target(2026, 8, "Tour");
    import_card(&mut library, &card_root, &tour);
    let taken = |album: &str| -> Vec<(String, rangee_core::metadata::HowTaken)> {
        FolderDb::open_or_create(&root.join(album))
            .unwrap()
            .how_taken()
            .unwrap()
    };
    let with_the_camera = rangee_core::metadata::HowTaken {
        camera: Some("FUJIFILM X-T4".to_string()),
        lens: Some("XF23mmF2 R WR".to_string()),
        iso: Some(400),
        ..Default::default()
    };
    let first = ["DSCF0001".to_string()];

    assert_eq!(
        taken("2026/2026-08 Tour"),
        [("DSCF0001".to_string(), with_the_camera.clone())]
    );

    library.move_photos(&tour, &first, Some("Best")).unwrap();
    assert!(taken("2026/2026-08 Tour").is_empty());
    assert_eq!(
        taken("2026/2026-08 Best"),
        [("DSCF0001".to_string(), with_the_camera.clone())]
    );

    let best = target(2026, 8, "Best");
    library.mark_photos(&best, &first, true).unwrap();
    library.trash_marked(&best, "2026-08-20T10:00:00Z").unwrap();
    assert!(taken("2026/2026-08 Best").is_empty());
    library.restore_photos(&best, &first).unwrap();
    assert_eq!(
        taken("2026/2026-08 Best"),
        [("DSCF0001".to_string(), with_the_camera)]
    );
}

#[test]
fn photos_are_found_by_what_took_them_and_cameras_are_counted() {
    let dir = tempfile::tempdir().unwrap();
    let taken_with = |minute: u8, camera: (&str, &str), lens: &str, iso: u16| {
        let date = format!("2026:08:14 10:{minute:02}:00");
        common::jpeg_taken_with(&date, camera, lens, iso)
    };
    let card_root = card(
        &dir.path().join("card"),
        &[
            (
                "A.JPG",
                taken_with(1, ("FUJIFILM", "X-T3"), "XF23mmF2 R WR", 200),
            ),
            (
                "B.JPG",
                taken_with(2, ("FUJIFILM", "X-T30"), "XF35mmF1.4 R", 3200),
            ),
            ("C.JPG", taken_with(3, ("samsung", "SM-S926U1"), "", 50)),
            ("D.JPG", jpeg("2026:08:14 10:04:00", b"four")),
        ],
    );
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Tour"));
    let found = |library: &Library, typed: &str| -> Vec<String> {
        let search = rangee_core::search::Search::parse(typed).unwrap();
        let photos = library.photos_matching(&search).unwrap();
        photos.into_iter().map(|photo| photo.stem).collect()
    };
    let check = |library: &Library| {
        assert_eq!(found(library, "camera:x-t3"), ["A", "B"]);
        assert_eq!(found(library, "camera:=\"fujifilm x-t3\""), ["A"]);
        assert_eq!(found(library, "camera:SAMSUNG"), ["C"]);
        assert_eq!(found(library, "camera:none"), ["D"]);
        assert_eq!(found(library, "lens:35mm"), ["B"]);
        assert_eq!(found(library, "lens:=\"xf35mmf1.4 r\""), ["B"]);
        assert!(found(library, "lens:=xf35mm").is_empty());
        assert_eq!(found(library, "lens:none"), ["C", "D"]);
        assert_eq!(found(library, "camera:samsung lens:none"), ["C"]);
        let lens =
            |camera: &str, lens: Option<&str>| (camera.to_string(), lens.map(str::to_string), 1);
        assert_eq!(
            library.lenses().unwrap(),
            [
                lens("FUJIFILM X-T3", Some("XF23mmF2 R WR")),
                lens("FUJIFILM X-T30", Some("XF35mmF1.4 R")),
                lens("samsung SM-S926U1", None),
            ]
        );
        let taken_with: Vec<(String, String)> = library
            .camera_of_photos()
            .unwrap()
            .into_iter()
            .map(|(_, stem, camera)| (stem, camera))
            .collect();
        assert_eq!(
            taken_with,
            [
                ("A", "FUJIFILM X-T3"),
                ("B", "FUJIFILM X-T30"),
                ("C", "samsung SM-S926U1"),
            ]
            .map(|(stem, camera)| (stem.to_string(), camera.to_string()))
        );
        let with_lens: Vec<(String, String)> = library
            .lens_of_photos()
            .unwrap()
            .into_iter()
            .map(|(_, stem, lens)| (stem, lens))
            .collect();
        assert_eq!(
            with_lens,
            [("A", "XF23mmF2 R WR"), ("B", "XF35mmF1.4 R")]
                .map(|(stem, lens)| (stem.to_string(), lens.to_string()))
        );
        assert_eq!(found(library, "iso:200"), ["A"]);
        assert_eq!(found(library, "iso:200+"), ["A", "B"]);
        assert_eq!(found(library, "iso:0-200"), ["A", "C"]);
        assert_eq!(found(library, "camera:fujifilm iso:1600+"), ["B"]);
        assert!(found(library, "flash:yes").is_empty());
        assert_eq!(
            library.cameras().unwrap(),
            (
                vec![
                    ("FUJIFILM X-T3".to_string(), 1),
                    ("FUJIFILM X-T30".to_string(), 1),
                    ("samsung SM-S926U1".to_string(), 1),
                ],
                1
            )
        );
    };

    // As the import left the master, then as it reads the albums again.
    check(&library);
    library.rebuild().unwrap();
    check(&library);
}

#[test]
fn videos_are_found_apart_from_photos() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("A.JPG", jpeg("2026:08:14 10:01:00", b"one")),
            ("B.MP4", b"a film".to_vec()),
            ("C.JPG", jpeg("2026:08:14 10:03:00", b"three")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Tour"));
    let found = |typed: &str| -> Vec<String> {
        let search = rangee_core::search::Search::parse(typed).unwrap();
        let photos = library.photos_matching(&search).unwrap();
        photos.into_iter().map(|photo| photo.stem).collect()
    };
    assert_eq!(found("kind:video"), ["B"]);
    assert_eq!(found("kind:photo"), ["A", "C"]);
    assert!(rangee_core::search::Search::parse("kind:other").is_err());
}

#[test]
fn a_photo_is_known_as_the_same_on_a_drive_without_its_raw_file() {
    let dir = tempfile::tempdir().unwrap();
    let photo = jpeg("2026:08:14 10:00:00", b"one");
    let seen = |name: &str, files: &[(&str, Vec<u8>)]| {
        let card_root = card(&dir.path().join(format!("{name} card")), files);
        let mut library = Library::open_or_create(&dir.path().join(name)).unwrap();
        import_card(&mut library, &card_root, &target(2026, 8, "Tour"));
        library.photos_seen().unwrap()
    };

    let both = seen(
        "both",
        &[("A.JPG", photo.clone()), ("A.RAF", b"raw".to_vec())],
    );
    let alone = seen("alone", &[("A.JPG", photo)]);

    assert_eq!(both.len(), 1);
    assert_eq!(both, alone);
}

const INDEXED: [&str; 5] = ["files", "annotations", "keywords", "how_taken", "trashed"];

/// What the index holds of its albums, sorted.
fn indexed(master: &rusqlite::Connection) -> Vec<String> {
    let mut rows = Vec::new();
    for table in INDEXED {
        let mut statement = master.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns: Vec<String> = statement.column_names().map(str::to_string).collect();
        let mut found = statement.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let said: Vec<_> = (0..columns.len())
                .filter(|at| columns[*at] != "id")
                .map(|at| row.get::<_, rusqlite::types::Value>(at).unwrap())
                .collect();
            rows.push(format!("{table} {said:?}"));
        }
    }
    rows.sort();
    rows
}

#[test]
fn a_photo_that_changes_has_only_its_own_rows_written_again_in_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["A.JPG", "B.JPG", "C.JPG"].map(|name| {
        let camera = ("FUJIFILM", "X-T5");
        let photo = common::jpeg_taken_with(AUGUST, camera, "XF35mmF2", name.as_bytes()[0].into());
        (name, photo)
    });
    let card_root = card(&dir.path().join("card"), &files);
    let root = dir.path().join("drive");
    let mut library = Library::open_or_create(&root).unwrap();
    let album = target(2026, 8, "Home");
    import_card(&mut library, &card_root, &album);
    let all = ["A", "B", "C"].map(str::to_string);
    let say = |stars, word: &str| Change {
        stars: Some(stars),
        add_keywords: vec![word.to_string()],
        ..Change::default()
    };
    library.annotate(&album, &all, &say(2, "Tree")).unwrap();
    // The database notes by itself each row taken out of it.
    let master = rusqlite::Connection::open(root.join(".rangee/library.db")).unwrap();
    master
        .execute_batch("CREATE TABLE taken_out (what TEXT NOT NULL)")
        .unwrap();
    for table in INDEXED {
        let name = if table == "trashed" { "name" } else { "stem" };
        master
            .execute_batch(&format!(
                "CREATE TRIGGER {table}_out AFTER DELETE ON {table}
                 BEGIN INSERT INTO taken_out VALUES ('{table} ' || old.{name}); END;"
            ))
            .unwrap();
    }

    library
        .annotate(&album, &all[1..2], &say(5, "Dog"))
        .unwrap();
    library.mark_photos(&album, &all[2..], true).unwrap();

    let taken_out: Vec<String> = master
        .prepare("SELECT what FROM taken_out ORDER BY what")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(taken_out, ["annotations B", "files C"]);
    // And the index says what one made anew from the albums says.
    let held = indexed(&master);
    library.rebuild().unwrap();
    assert_eq!(held, indexed(&master));
}

#[test]
fn memories_leave_out_films_and_what_is_marked() {
    let dir = tempfile::tempdir().unwrap();
    let names: Vec<String> = (0..10).map(|index| format!("DSCF{index:04}.JPG")).collect();
    let files: Vec<(&str, Vec<u8>)> = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let date = format!("2024:08:12 20:{index:02}:00");
            let content = jpeg_at(&date, -33.87, 151.21, name.as_bytes());
            (name.as_str(), content)
        })
        .chain([("DSCF0010.MOV", b"a film".to_vec())])
        .collect();
    let card_root = card(&dir.path().join("card"), &files);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let tour = target(2024, 8, "Tour");
    import_card(&mut library, &card_root, &tour);
    library
        .mark_photos(&tour, &["DSCF0003".to_string()], true)
        .unwrap();

    let photos = photos_to_remember(&library, "en", USUAL_DIFFERENCE).unwrap();
    let stems: Vec<&str> = photos.iter().map(|photo| photo.stem.as_str()).collect();
    assert_eq!(stems.len(), 9, "{stems:?}");
    assert!(!stems.contains(&"DSCF0003"));
    assert!(photos.iter().all(|photo| photo.south));

    // A page opened later shows what is left of them.
    let mut eye = Eye::new(&library);
    let memory = memory_of(&photos, &Subject::Album("Tour".to_string()), &mut eye)
        .unwrap()
        .unwrap();
    library
        .trash_photos(&tour, &["DSCF0004".to_string()], "2026-12-28T12:00:00")
        .unwrap();
    assert_eq!(photos_of(&library, &memory).unwrap().len(), 8);
}

/// A picture that says when it was taken.
fn dated(picture: Vec<u8>, date: &str) -> Vec<u8> {
    let with_date = jpeg(date, b"");
    // After the two bytes that begin a JPEG, a segment tells its length
    // after the two that name it.
    let length = usize::from(u16::from_be_bytes([with_date[4], with_date[5]]));
    [&picture[..2], &with_date[2..4 + length], &picture[2..]].concat()
}

#[test]
fn a_memory_holds_no_two_photos_that_show_the_same() {
    let dir = tempfile::tempdir().unwrap();
    // Squares of one size, then of another: hours apart, and never measured.
    let names: Vec<String> = (0..10).map(|index| format!("DSCF{index:04}.JPG")).collect();
    let files: Vec<(&str, Vec<u8>)> = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let date = format!("2026:08:12 {:02}:00:00", 8 + index);
            let mut picture = dated(checkers([20, 4, 50][index % 3]), &date);
            picture.push(index as u8);
            (name.as_str(), picture)
        })
        .collect();
    let card_root = card(&dir.path().join("card"), &files);
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let shoot = target(2026, 8, "Shoot");
    let folder = import_card(&mut library, &card_root, &shoot).album_dir;
    fill_thumbnails(&folder, &never(), &mut |_, _| {}).unwrap();
    let photos = photos_to_remember(&library, "en", USUAL_DIFFERENCE).unwrap();
    assert_eq!(photos.len(), 10);
    let subject = Subject::Album("Shoot".to_string());
    let memory = memory_of(&photos, &subject, &mut Eye::new(&library))
        .unwrap()
        .unwrap();
    assert_eq!(memory.photos.len(), 3);
}

#[test]
fn a_mosaic_goes_in_an_album_which_covers_the_same_days_but_in_no_memory() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[("DSCF0001.JPG", dated(checkers(20), AUGUST))],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let folder = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let latest = photos_to_remember(&library, "en", USUAL_DIFFERENCE).unwrap()[0].day;
    let taken = latest.and_hms_opt(20, 22, 40).unwrap();
    let scratch = dir.path().join("scratch");
    let said = Change {
        title: Some("Shoot".to_string()),
        caption: Some("In the sun".to_string()),
        ..Change::default()
    };
    // Two of the same photos: the second gets a name of its own.
    for size in [4, 50] {
        let jpeg = checkers(size);
        let reports = mosaic::save(
            &mut library,
            "Shoot",
            &jpeg,
            taken,
            said.clone(),
            &scratch,
            &never(),
        )
        .unwrap();
        let [report] = reports.as_slice() else {
            panic!("it goes to one folder");
        };
        assert_eq!(report.album_dir, folder);
        assert!(matches!(report.files[0].outcome, Outcome::Copied { .. }));
        assert!(report.files[0].source.dated);
        assert_eq!(report.files[0].source.taken_at, taken);
    }
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);

    let mosaics: Vec<_> = (library.annotated().unwrap().into_iter())
        .filter(|(_, stem, _)| mosaic::is_mosaic(stem))
        .collect();
    assert_eq!(mosaics.len(), 2);
    assert!(
        mosaics
            .iter()
            .all(|(_, _, said)| said.caption == "In the sun")
    );
    let remembered = photos_to_remember(&library, "en", USUAL_DIFFERENCE).unwrap();
    let stems: Vec<_> = remembered.iter().map(|photo| photo.stem.as_str()).collect();
    assert_eq!(stems, ["DSCF0001"]);
}

#[test]
fn of_photos_that_look_alike_memories_keep_the_one_the_user_likes() {
    let dir = tempfile::tempdir().unwrap();
    let mut twin = checkers(20);
    twin.push(0);
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", dated(checkers(20), AUGUST)),
            ("DSCF0002.JPG", dated(twin, AUGUST)),
            ("DSCF0003.JPG", dated(checkers(4), AUGUST)),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let shoot = target(2026, 8, "Shoot");
    let folder = import_card(&mut library, &card_root, &shoot).album_dir;
    fill_measures(&folder, &never(), &mut |_, _| {}).unwrap();
    fill_thumbnails(&folder, &never(), &mut |_, _| {}).unwrap();
    library.sync().unwrap();
    let kept = |library: &Library| -> Vec<String> {
        photos_to_remember(library, "en", USUAL_DIFFERENCE)
            .unwrap()
            .into_iter()
            .map(|photo| photo.stem)
            .collect()
    };
    assert_eq!(kept(&library), ["DSCF0001", "DSCF0003"]);

    library
        .annotate(
            &shoot,
            &["DSCF0002".to_string()],
            &Change {
                stars: Some(4),
                ..Change::default()
            },
        )
        .unwrap();
    assert_eq!(kept(&library), ["DSCF0002", "DSCF0003"]);
}

#[test]
fn the_raw_files_imported_later_join_their_photos() {
    let dir = tempfile::tempdir().unwrap();
    let source = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", jpeg(AUGUST, b"one")),
            ("DSCF0001.RAF", raf(AUGUST, b"raw one")),
        ],
    );
    let shoot = target(2026, 8, "Shoot");
    let files = scan_card(&source).unwrap();
    for pictures in [true, false] {
        let mut library = Library::open_or_create(&dir.path().join(pictures.to_string())).unwrap();
        for takes in [pictures, !pictures].map(|pictures| Takes {
            pictures,
            raws: !pictures,
            films: false,
        }) {
            let taken = takes.among(&files).into_iter().cloned().collect();
            let never = AtomicBool::new(false);
            let report = import(&mut library, taken, &shoot, &never, &mut |_| {}).unwrap();
            assert_eq!(report.files.len(), 1);
        }
        let folder = library.root().join("2026/2026-08 Shoot");
        assert!(folder.join("DSCF0001.JPG").is_file());
        assert!(folder.join("raw/DSCF0001.RAF").is_file());
        assert_eq!(library.photos_seen().unwrap().len(), 1);
    }
}
