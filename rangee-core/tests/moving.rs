//! Moving photos into a drive rather than copying them.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use common::{jpeg, raf};
use rangee_core::Error;
use rangee_core::albums::Change;
use rangee_core::card_cleanup::{KeepReason, delete_verified_from_card};
use rangee_core::folder_db::FolderDb;
use rangee_core::import::{
    Batch, ImportEvent, ImportReport, Outcome, import_batches, move_batches,
};
use rangee_core::library_db::Library;
use rangee_core::platform::on_same_file_system;
use rangee_core::scan::scan_folder;
use rangee_core::verify::verify_album;
use rangee_core::xmp::{Annotations, read_sidecar, to_xmp};

const DAY: &str = "2026:06:22 10:00:00";

fn folder(at: &Path, files: &[(&str, Vec<u8>)]) -> PathBuf {
    fs::create_dir_all(at).unwrap();
    for (name, content) in files {
        fs::write(at.join(name), content).unwrap();
    }
    at.to_path_buf()
}

fn to_rome(from: &Path) -> Vec<Batch> {
    vec![Batch {
        album: Some("Rome".to_string()),
        files: scan_folder(from).unwrap(),
        said: Change::default(),
    }]
}

fn move_all(library: &mut Library, from: &Path) -> Vec<ImportReport> {
    move_batches(library, to_rome(from), &AtomicBool::new(false), &mut |_| {}).unwrap()
}

fn moved(report: &ImportReport) -> Vec<bool> {
    let moved = |outcome: &Outcome| matches!(outcome, Outcome::Copied { moved: true, .. });
    report
        .files
        .iter()
        .map(|file| moved(&file.outcome))
        .collect()
}

/// What tells a file from a copy of it.
#[cfg(unix)]
fn identity(file: &Path) -> u64 {
    std::os::unix::fs::MetadataExt::ino(&fs::metadata(file).unwrap())
}

/// What tells a file from a copy of it: a copy is made later.
#[cfg(windows)]
fn identity(file: &Path) -> u64 {
    std::os::windows::fs::MetadataExt::creation_time(&fs::metadata(file).unwrap())
}

/// A file that can be read and cannot leave its folder.
#[cfg(unix)]
struct Held(PathBuf);

#[cfg(unix)]
impl Held {
    fn there(file: &Path) -> Held {
        use std::os::unix::fs::PermissionsExt;
        let folder = file.parent().unwrap().to_path_buf();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        Held(folder)
    }
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A file that can be read and cannot leave its folder.
#[cfg(windows)]
struct Held {
    _open: fs::File,
}

#[cfg(windows)]
impl Held {
    fn there(file: &Path) -> Held {
        use std::os::windows::fs::OpenOptionsExt;
        const OTHERS_MAY_READ: u32 = 1;
        let mut open = fs::OpenOptions::new();
        let open = open.read(true).share_mode(OTHERS_MAY_READ).open(file);
        Held {
            _open: open.unwrap(),
        }
    }
}

#[test]
fn photos_of_the_same_disk_are_moved_and_not_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let old = folder(
        &dir.path().join("old"),
        &[
            ("1.JPG", jpeg(DAY, b"one")),
            ("1.xmp", b"said of one".to_vec()),
            ("2.JPG", jpeg(DAY, b"two")),
        ],
    );
    let file = identity(&old.join("1.JPG"));
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    let mut bytes = 0;
    let reports = move_batches(
        &mut library,
        to_rome(&old),
        &AtomicBool::new(false),
        &mut |event| {
            if let ImportEvent::Bytes(passed) = event {
                bytes += passed;
            }
        },
    )
    .unwrap();

    assert_eq!(moved(&reports[0]), [true, true, true]);
    assert_eq!(fs::read_dir(&old).unwrap().count(), 0);
    let album = &reports[0].album_dir;
    // The very same file, not a copy of it.
    assert_eq!(identity(&album.join("1.JPG")), file);
    assert_eq!(fs::read(album.join("1.xmp")).unwrap(), b"said of one");
    let size: u64 = reports[0].files.iter().map(|file| file.source.size).sum();
    assert_eq!(bytes, 2 * size);
    assert!(!root.join(".rangee/moving").exists());
    let sums = fs::read_to_string(album.join(".rangee/SHA256SUMS")).unwrap();
    for file in &reports[0].files {
        // An XMP file changes with what is said: it has no checksum.
        let is_photo = file.source.name.ends_with(".JPG");
        assert_eq!(sums.contains(file.sha256.as_deref().unwrap()), is_photo);
    }
    // Nothing is left to delete, and that is no failure.
    let cleanup = delete_verified_from_card(&reports);
    assert_eq!((cleanup.deleted.len(), cleanup.kept.len()), (3, 0));
}

#[test]
fn another_photo_of_the_same_name_is_moved_under_a_number() {
    let dir = tempfile::tempdir().unwrap();
    let first = folder(&dir.path().join("a"), &[("1.JPG", jpeg(DAY, b"one"))]);
    let second = folder(&dir.path().join("b"), &[("1.JPG", jpeg(DAY, b"another"))]);
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    move_all(&mut library, &first);

    let reports = move_all(&mut library, &second);

    let Outcome::Copied {
        destination,
        renamed: true,
        moved: true,
    } = &reports[0].files[0].outcome
    else {
        panic!("{:?}", reports[0].files[0].outcome);
    };
    assert_eq!(fs::read(destination).unwrap(), jpeg(DAY, b"another"));
    let kept = fs::read(reports[0].album_dir.join("1.JPG")).unwrap();
    assert_eq!(kept, jpeg(DAY, b"one"));
}

#[test]
fn of_twice_the_same_photo_one_is_moved_and_the_other_told() {
    let dir = tempfile::tempdir().unwrap();
    let twice = jpeg(DAY, b"one");
    let old = folder(
        &dir.path().join("a"),
        &[("1.JPG", twice.clone()), ("2.JPG", twice)],
    );
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = move_all(&mut library, &old);

    assert_eq!(moved(&reports[0]), [true, false]);
    assert!(matches!(
        reports[0].files[1].outcome,
        Outcome::AlreadyInLibrary { .. }
    ));
    assert!(old.join("2.JPG").exists());
    // It goes only once the one of the drive was read again.
    assert_eq!(delete_verified_from_card(&reports).deleted.len(), 2);
    assert!(!old.join("2.JPG").exists());
}

#[test]
fn what_cannot_be_moved_is_copied_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let old = folder(&dir.path().join("a"), &[("1.JPG", jpeg(DAY, b"one"))]);
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    let held = Held::there(&old.join("1.JPG"));

    let reports = move_all(&mut library, &old);
    let cleanup = delete_verified_from_card(&reports);
    drop(held);

    assert_eq!(moved(&reports[0]), [false]);
    assert!(reports[0].album_dir.join("1.JPG").exists());
    assert!(old.join("1.JPG").exists());
    assert!(matches!(cleanup.kept[0].1, KeepReason::Error(_)));
}

#[test]
fn from_another_disk_photos_are_copied_then_deleted() {
    // The memory of the computer is a file system of its own.
    let Ok(other) = tempfile::tempdir_in("/dev/shm") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    if on_same_file_system(other.path(), dir.path()).unwrap() {
        return;
    }
    let old = folder(&other.path().join("a"), &[("1.JPG", jpeg(DAY, b"one"))]);
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = move_all(&mut library, &old);

    assert_eq!(moved(&reports[0]), [false]);
    assert!(old.join("1.JPG").exists());
    assert_eq!(delete_verified_from_card(&reports).deleted.len(), 1);
    assert!(!old.join("1.JPG").exists());
}

#[test]
fn a_cancelled_move_leaves_the_rest_where_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<(String, Vec<u8>)> = (0..45u8)
        .map(|n| (format!("{n:02}.JPG"), jpeg(DAY, &vec![n; 10 + n as usize])))
        .collect();
    let files: Vec<(&str, Vec<u8>)> = files.iter().map(|(n, c)| (&**n, c.clone())).collect();
    let old = folder(&dir.path().join("a"), &files);
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    let cancel = AtomicBool::new(false);

    let reports = move_batches(&mut library, to_rome(&old), &cancel, &mut |event| {
        if matches!(event, ImportEvent::FileStarted { index: 30, .. }) {
            cancel.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();

    assert!(reports[0].cancelled);
    let moved = reports[0].files.len();
    assert!(moved > 0 && moved < 45, "{moved}");
    assert_eq!(fs::read_dir(&old).unwrap().count(), 45 - moved);
    assert!(!root.join(".rangee/moving").exists());
    let sums = fs::read_to_string(reports[0].album_dir.join(".rangee/SHA256SUMS")).unwrap();
    assert_eq!(sums.lines().count(), moved);
}

#[test]
fn photos_of_another_drive_of_rangee_are_not_moved() {
    let dir = tempfile::tempdir().unwrap();
    let old = folder(&dir.path().join("old"), &[("1.JPG", jpeg(DAY, b"one"))]);
    let mut theirs = Library::open_or_create(&folder(&dir.path().join("theirs"), &[])).unwrap();
    let album = move_all(&mut theirs, &old)[0].album_dir.clone();
    let mut library = Library::open_or_create(&folder(&dir.path().join("new"), &[])).unwrap();

    let never = AtomicBool::new(false);
    let refused = move_batches(&mut library, to_rome(&album), &never, &mut |_| {});

    assert!(matches!(refused, Err(Error::InALibrary(_))));
    assert!(album.join("1.JPG").exists());
    // Copying them is another matter.
    import_batches(&mut library, to_rome(&album), &never, &mut |_| {}).unwrap();
}

#[test]
fn what_darktable_says_of_a_photo_goes_where_the_photo_goes() {
    let dir = tempfile::tempdir().unwrap();
    // Written today, for photos of another day.
    let old = folder(
        &dir.path().join("old"),
        &[
            ("1.JPG", jpeg(DAY, b"one")),
            ("1.JPG.xmp", b"<x/>".to_vec()),
            ("2.RAF", raf(DAY, b"two")),
            ("2.RAF.xmp", b"<y/>".to_vec()),
        ],
    );
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();

    let reports = move_all(&mut library, &old);

    assert_eq!(reports.len(), 1);
    let album = &reports[0].album_dir;
    for name in ["1.JPG", "1.JPG.xmp", "raw/2.RAF", "raw/2.RAF.xmp"] {
        assert!(album.join(name).is_file(), "{name}");
    }
    let target = library.albums().unwrap().remove(0).target;
    let photos = library.photos_in_album(&target.relative_path()).unwrap();
    let stems: Vec<&str> = photos.iter().map(|photo| &*photo.stem).collect();
    assert_eq!(stems, ["1", "2"]);
    assert_eq!(moved(&reports[0]), [true; 4]);
    // darktable goes on writing there: that is no damage.
    fs::write(album.join("raw/2.RAF.xmp"), b"<more/>").unwrap();
    let verified = verify_album(album, None, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert!(verified.problems.is_empty(), "{:?}", verified.problems);
}

fn stars(of: u8) -> Vec<u8> {
    let said = Annotations {
        stars: of,
        ..Annotations::default()
    };
    to_xmp(&said).into_bytes()
}

#[test]
fn what_is_said_of_a_photo_follows_it_under_its_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let first = folder(&dir.path().join("a"), &[("1.JPG", jpeg(DAY, b"one"))]);
    let second = folder(
        &dir.path().join("b"),
        &[
            ("1.JPG", jpeg(DAY, b"another")),
            ("1.JPG.xmp", b"<x/>".to_vec()),
            ("1.xmp", stars(4)),
        ],
    );
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    move_all(&mut library, &first);

    let mut batches = to_rome(&second);
    batches[0].said.title = Some("Trevi".to_string());
    let never = AtomicBool::new(false);
    let reports = move_batches(&mut library, batches, &never, &mut |_| {}).unwrap();

    let album = &reports[0].album_dir;
    assert!(album.join("1-2.JPG.xmp").is_file());
    assert!(!album.join("1.xmp").exists());
    // What the import says of it is added, not put in its place.
    let said = read_sidecar(&album.join("1-2.xmp")).unwrap().unwrap();
    assert_eq!((said.stars, said.title.as_str()), (4, "Trevi"));
    let folder = FolderDb::open_read_only(album).unwrap();
    let rated = ["1", "1-2"].map(|stem| folder.annotations_of(stem).unwrap().stars);
    assert_eq!(rated, [0, 4]);
}

#[test]
fn what_is_said_of_a_photo_of_the_drive_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let photo = ("1.JPG", jpeg(DAY, b"one"));
    let first = folder(&dir.path().join("a"), &[photo.clone(), ("1.xmp", stars(4))]);
    let second = folder(&dir.path().join("b"), &[photo, ("1.xmp", stars(1))]);
    let root = folder(&dir.path().join("new"), &[]);
    let mut library = Library::open_or_create(&root).unwrap();
    let album = move_all(&mut library, &first)[0].album_dir.clone();

    let cleanup = delete_verified_from_card(&move_all(&mut library, &second));

    assert_eq!(cleanup.deleted, [second.join("1.JPG")]);
    assert_eq!(
        cleanup.kept,
        [(second.join("1.xmp"), KeepReason::LibraryCopyDiffers)]
    );
    assert_eq!(fs::read(album.join("1.xmp")).unwrap(), stars(4));
}
