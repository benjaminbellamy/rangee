//! A phone or a camera plugged by USB, played here by a made-up device.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use rangee_core::Result;
use rangee_core::copy::copy_verified_from;
use rangee_core::device::{Device, DeviceFile, picture_folders, shot};

/// Folders by path, each with the names of its folders and of its files.
#[derive(Default)]
struct Fake {
    folders: BTreeMap<String, (Vec<String>, Vec<String>)>,
    exif_parts: BTreeMap<String, Vec<u8>>,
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
        Ok(Box::new(std::io::Cursor::new(
            file.name.clone().into_bytes(),
        )))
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
