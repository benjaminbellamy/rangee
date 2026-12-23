//! A phone or a camera plugged by USB, played here by a made-up device.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use rangee_core::Result;
use rangee_core::albums::Change;
use rangee_core::card_cleanup::{KeepReason, delete_verified_from_device};
use rangee_core::copy::copy_verified_from;
use rangee_core::device::{
    Device, DeviceFile, PictureFolder, describe, latest_photos, picture_folders, shot,
};
use rangee_core::import::{Batch, ImportReport, Outcome, import_batches_from};
use rangee_core::library_db::Library;
use rangee_core::taken;

/// Folders by path, each with the names of its folders and of its files.
#[derive(Default)]
struct Fake {
    folders: BTreeMap<String, (Vec<String>, Vec<String>)>,
    exif_parts: BTreeMap<String, Vec<u8>>,
    /// The names of the files it cannot hand over.
    unreadable: Vec<String>,
    /// Those that changed since they were listed.
    changed: Vec<String>,
    /// Those it was asked to delete, in order.
    deleted: std::cell::RefCell<Vec<String>>,
}

impl Fake {
    fn with(mut self, folder: &str, folders: &[&str], files: &[&str]) -> Fake {
        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        self.folders
            .insert(folder.to_string(), (names(folders), names(files)));
        self
    }
}

impl Device for Fake {
    fn who(&self) -> Result<rangee_core::device::Who> {
        Ok(rangee_core::device::Who {
            name: "A made-up phone".to_string(),
            serial: "FAKE1".to_string(),
        })
    }

    fn folders(&self, folder: &str) -> Result<Vec<String>> {
        Ok(self
            .folders
            .get(folder)
            .map(|f| f.0.clone())
            .unwrap_or_default())
    }

    fn files(&self, folder: &str) -> Result<Vec<DeviceFile>> {
        let names = self
            .folders
            .get(folder)
            .map(|f| f.1.clone())
            .unwrap_or_default();
        Ok(names.into_iter().map(|name| file(folder, &name)).collect())
    }

    fn exif_part(&self, file: &DeviceFile) -> Result<Vec<u8>> {
        Ok(self.exif_parts.get(&file.name).cloned().unwrap_or_default())
    }

    fn read<'a>(&'a self, file: &DeviceFile) -> Result<Box<dyn std::io::Read + 'a>> {
        if self.unreadable.contains(&file.name) {
            return Err(rangee_core::Error::Device("unplugged".to_string()));
        }
        Ok(Box::new(std::io::Cursor::new(
            file.name.clone().into_bytes(),
        )))
    }

    fn still_holds(&self, file: &DeviceFile) -> Result<bool> {
        Ok(!self.changed.contains(&file.name))
    }

    fn delete(&self, file: &DeviceFile) -> Result<()> {
        self.deleted.borrow_mut().push(file.name.clone());
        Ok(())
    }
}

fn file(folder: &str, name: &str) -> DeviceFile {
    DeviceFile {
        folder: folder.to_string(),
        name: name.to_string(),
        size: name.len() as u64,
        modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
    }
}

#[test]
fn the_picture_folders_of_a_device_are_those_holding_files_hidden_ones_apart() {
    let phone = Fake::default()
        .with("/", &["store"], &[])
        .with("/store", &["Music", "Pictures", "DCIM"], &["notes.txt"])
        .with("/store/Music", &[], &["song.mp3"])
        .with("/store/DCIM", &["Screenshots", "Camera", "Empty"], &[])
        .with(
            "/store/DCIM/Camera",
            &[],
            &["b.jpg", ".temp-film.mp4", "a.jpg"],
        )
        .with("/store/DCIM/Screenshots", &[], &["shot.png"])
        .with("/store/Pictures", &[".thumbnails", "Chat"], &["loose.jpg"])
        .with("/store/Pictures/.thumbnails", &[], &["1.jpg"])
        .with("/store/Pictures/Chat", &["Sent"], &[])
        .with("/store/Pictures/Chat/Sent", &[], &["sent.jpg"]);

    let found: Vec<(String, Vec<String>)> = picture_folders(&phone)
        .unwrap()
        .into_iter()
        .map(|folder| {
            (
                folder.path,
                folder.files.into_iter().map(|f| f.name).collect(),
            )
        })
        .collect();

    let expected = [
        ("/store/DCIM/Camera", vec!["a.jpg", "b.jpg"]),
        ("/store/DCIM/Screenshots", vec!["shot.png"]),
        ("/store/Pictures", vec!["loose.jpg"]),
        ("/store/Pictures/Chat/Sent", vec!["sent.jpg"]),
    ];
    assert_eq!(found.len(), expected.len());
    for ((path, names), (expected_path, expected_names)) in found.iter().zip(expected) {
        assert_eq!(path, expected_path);
        assert_eq!(names, &expected_names);
    }
}

#[test]
fn a_photo_of_a_device_is_dated_by_its_exif_part_alone() {
    let whole = common::jpeg_at("2026:07:14 09:30:00", 48.5, 2.25, b"");
    // What follows the start mark of a JPEG, up to its end mark: the segment
    // carrying the EXIF, as the phone tried hands it over.
    let segment = whole[2..whole.len() - 2].to_vec();
    // The same without the segment's marker, length and name.
    let bare = segment[10..].to_vec();
    let mut phone = Fake::default();
    phone.exif_parts.insert("segment.jpg".into(), segment);
    phone.exif_parts.insert("bare.jpg".into(), bare);

    let expected = chrono::NaiveDate::from_ymd_opt(2026, 7, 14)
        .unwrap()
        .and_hms_opt(9, 30, 0);
    for name in ["segment.jpg", "bare.jpg"] {
        let said = shot(&phone, &file("/store/DCIM/Camera", name)).unwrap();
        assert_eq!(said.taken_at, expected, "{name}");
        let (latitude, longitude) = said.position.expect(name);
        assert!((latitude - 48.5).abs() < 1e-6 && (longitude - 2.25).abs() < 1e-6);
    }
    let silent = shot(&phone, &file("/store/DCIM/Camera", "film.mp4")).unwrap();
    assert_eq!(silent, Default::default());
}

#[test]
fn a_file_of_a_device_is_copied_as_it_is_handed_over() {
    let phone = Fake::default();
    let photo = file("/store/DCIM/Camera", "a.jpg");
    let album = tempfile::tempdir().unwrap();

    copy_verified_from(
        &mut phone.read(&photo).unwrap(),
        photo.size,
        album.path(),
        &photo.name,
        photo.modified.unwrap(),
        &std::sync::atomic::AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    // The made-up device hands over the name of a file as its content.
    assert_eq!(std::fs::read(album.path().join("a.jpg")).unwrap(), b"a.jpg");
}

/// A phone holding the given files in its camera folder.
fn phone_with(files: &[&str]) -> Fake {
    Fake::default()
        .with("/", &["store"], &[])
        .with("/store", &["DCIM"], &[])
        .with("/store/DCIM", &["Camera"], &[])
        .with("/store/DCIM/Camera", &[], files)
}

/// Imports into the album "Phone" all the pictures a device holds.
fn import_all(library: &mut Library, phone: &Fake) -> Vec<ImportReport> {
    let files = picture_folders(phone)
        .unwrap()
        .into_iter()
        .flat_map(|folder| folder.files)
        .map(|file| describe(phone, &file).unwrap())
        .collect();
    let batch = Batch {
        album: Some("Phone".to_string()),
        files,
        said: Change::default(),
    };
    let never = std::sync::atomic::AtomicBool::new(false);
    import_batches_from(library, phone, vec![batch], &never, &mut |_| {}).unwrap()
}

#[test]
fn the_latest_photos_a_camera_made_stand_for_a_device() {
    let at = |seconds: u64| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
    let folder = |path: &str, files: &[(&str, u64)]| PictureFolder {
        path: path.to_string(),
        files: files
            .iter()
            .map(|(name, seconds)| DeviceFile {
                folder: path.to_string(),
                name: name.to_string(),
                size: 1,
                modified: at(*seconds),
            })
            .collect(),
    };
    let names = |files: Vec<DeviceFile>| -> Vec<String> {
        files.into_iter().map(|file| file.name).collect()
    };
    let phone = [
        folder(
            "/store/DCIM/Camera",
            &[
                ("a.jpg", 10),
                ("film.mp4", 50),
                ("b.jpg", 30),
                ("c.heic", 20),
            ],
        ),
        folder("/store/DCIM/Screenshots", &[("shot.jpg", 90)]),
        folder("/store/Pictures/Signal", &[("received.jpg", 80)]),
    ];
    assert_eq!(names(latest_photos(&phone, 2)), ["b.jpg", "c.heic"]);
    assert_eq!(
        names(latest_photos(&phone, 9)),
        ["b.jpg", "c.heic", "a.jpg"]
    );
    // Without anything a camera made, any picture will do.
    assert_eq!(names(latest_photos(&phone[2..], 4)), ["received.jpg"]);
}

#[test]
fn what_a_device_holds_is_imported_once_and_then_known_as_taken() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(dir.path()).unwrap();
    // Two of the same size: only their content tells them apart.
    let phone = phone_with(&["a.jpg", "b.jpg", "film.mp4"]);
    let held = phone.files("/store/DCIM/Camera").unwrap();
    let who = phone.who().unwrap();
    assert_eq!(
        taken::read(dir.path(), &who)
            .unwrap()
            .left_of(held.clone())
            .1,
        0
    );

    let reports = import_all(&mut library, &phone);

    let copied: Vec<(String, Vec<u8>)> = reports
        .iter()
        .flat_map(|report| &report.files)
        .map(|file| match &file.outcome {
            Outcome::Copied { destination, .. } => (
                file.source.name.clone(),
                std::fs::read(destination).unwrap(),
            ),
            other => panic!("{}: {other:?}", file.source.name),
        })
        .collect();
    assert_eq!(
        copied,
        [
            ("a.jpg".to_string(), b"a.jpg".to_vec()),
            ("b.jpg".to_string(), b"b.jpg".to_vec()),
            ("film.mp4".to_string(), b"film.mp4".to_vec()),
        ]
    );
    taken::add_imported(dir.path(), &who, &reports).unwrap();
    assert_eq!(
        taken::read(dir.path(), &who).unwrap().left_of(held),
        (Vec::new(), 3)
    );

    // Offered again all the same, they are found on the drive by content.
    let again = import_all(&mut library, &phone);
    assert!(
        again
            .iter()
            .flat_map(|report| &report.files)
            .all(|file| matches!(file.outcome, Outcome::AlreadyInLibrary { .. }))
    );
}

#[test]
fn only_what_is_proven_copied_and_unchanged_is_deleted_from_a_device() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = Library::open_or_create(dir.path()).unwrap();
    let mut phone = phone_with(&["kept.jpg", "gone.jpg", "broken.jpg"]);
    phone.unreadable.push("broken.jpg".to_string());
    phone.changed.push("kept.jpg".to_string());
    let reports = import_all(&mut library, &phone);

    let cleanup = delete_verified_from_device(&phone, &reports);

    assert_eq!(*phone.deleted.borrow(), ["gone.jpg"]);
    let name = |path: &std::path::Path| path.file_name().unwrap().to_str().unwrap().to_string();
    assert_eq!(
        cleanup
            .deleted
            .iter()
            .map(|path| name(path))
            .collect::<Vec<_>>(),
        ["gone.jpg"]
    );
    let mut kept: Vec<(String, KeepReason)> = cleanup
        .kept
        .into_iter()
        .map(|(path, reason)| (name(&path), reason))
        .collect();
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        kept,
        [
            ("broken.jpg".to_string(), KeepReason::CopyFailed),
            ("kept.jpg".to_string(), KeepReason::ChangedOnCard),
        ]
    );
    // What could not be copied is not known as taken: it is offered again.
    let who = phone.who().unwrap();
    taken::add_imported(dir.path(), &who, &reports).unwrap();
    let held = phone.files("/store/DCIM/Camera").unwrap();
    let (left, taken) = taken::read(dir.path(), &who).unwrap().left_of(held);
    assert_eq!(
        left.iter().map(|file| &file.name).collect::<Vec<_>>(),
        ["broken.jpg"]
    );
    assert_eq!(taken, 2);
}
