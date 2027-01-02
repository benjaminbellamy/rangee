//! Reads a phone or a camera plugged by USB, in the mode made for handing
//! pictures over (PTP). Such a device is not a folder of the computer: its
//! files are asked for one by one.

use std::io::Read;
use std::path::PathBuf;
use std::time::SystemTime;

use chrono::{DateTime, Local};

use crate::metadata::{Shot, Thumbnail, shot_in_exif_part, thumbnail_in_exif_part};
use crate::scan::{Kind, SourceFile};
use crate::{Error, Result};

#[cfg(unix)]
#[path = "device/usb.rs"]
mod system;
#[cfg(windows)]
#[path = "device/none.rs"]
mod system;

pub use system::{Usb, plugged};

/// The folders of a storage where phones and cameras keep pictures.
const PICTURE_ROOTS: &[&str] = &["DCIM", "Pictures"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFile {
    /// The folder holding it, as the device names it, from the top.
    pub folder: String,
    pub name: String,
    pub size: u64,
    /// `None` when the device does not say.
    pub modified: Option<SystemTime>,
}

impl DeviceFile {
    /// Where the file is on the device, which is nowhere on the computer.
    pub fn path(&self) -> PathBuf {
        PathBuf::from(format!("{}/{}", self.folder, self.name))
    }
}

/// Which device this is: what it calls itself, and the serial number that
/// tells it from another of the same model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// Maker and model.
    pub name: String,
    pub serial: String,
}

/// What rangée asks of a plugged device. Tests answer with a made-up one.
pub trait Device {
    fn who(&self) -> Result<Who>;
    /// The names of the folders inside `folder`; `/` is the top.
    fn folders(&self, folder: &str) -> Result<Vec<String>>;
    fn files(&self, folder: &str) -> Result<Vec<DeviceFile>>;
    /// The part of a photo saying when and where it was taken, without the
    /// picture itself.
    fn exif_part(&self, file: &DeviceFile) -> Result<Vec<u8>>;
    /// The whole file, handed over as it arrives.
    fn read<'a>(&'a self, file: &DeviceFile) -> Result<Box<dyn Read + 'a>>;
    /// Whether the device still holds the file with that size and time.
    fn still_holds(&self, file: &DeviceFile) -> Result<bool>;
    fn delete(&self, file: &DeviceFile) -> Result<()>;
}

/// One folder of the device that holds files, and those files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFolder {
    pub path: String,
    pub files: Vec<DeviceFile>,
}

/// Every folder holding files under the picture folders of each storage of
/// the device, sorted by path. Hidden folders and files are left out: phones
/// keep their own thumbnails and unfinished recordings there.
pub fn picture_folders(device: &dyn Device) -> Result<Vec<PictureFolder>> {
    let mut found = Vec::new();
    for storage in device.folders("/")? {
        let storage = format!("/{storage}");
        for root in device.folders(&storage)? {
            if PICTURE_ROOTS.contains(&root.as_str()) {
                collect(device, &format!("{storage}/{root}"), &mut found)?;
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

fn collect(device: &dyn Device, folder: &str, into: &mut Vec<PictureFolder>) -> Result<()> {
    let mut files = device.files(folder)?;
    files.retain(|file| !is_hidden(&file.name));
    files.sort_by(|a, b| a.name.cmp(&b.name));
    if !files.is_empty() {
        into.push(PictureFolder {
            path: folder.to_string(),
            files,
        });
    }
    for inner in device.folders(folder)? {
        if !is_hidden(&inner) {
            collect(device, &format!("{folder}/{inner}"), into)?;
        }
    }
    Ok(())
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// When and where a photo of the device was taken, as far as it says.
pub fn shot(device: &dyn Device, file: &DeviceFile) -> Result<Shot> {
    Ok(shot_in_exif_part(&device.exif_part(file)?))
}

/// The preview a photo of the device carries, when it has one.
pub fn preview(device: &dyn Device, file: &DeviceFile) -> Result<Option<Thumbnail>> {
    Ok(thumbnail_in_exif_part(&device.exif_part(file)?))
}

/// Whether a folder of a device is where its screenshots go.
pub fn is_screenshots(folder: &str) -> bool {
    folder
        .rsplit('/')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("Screenshots"))
}

/// The photos last changed among what the picture folders of a device
/// hold, the latest first, `wanted` at most: those a camera made, under
/// `DCIM` and not screenshots, when there are any.
pub fn latest_photos(folders: &[PictureFolder], wanted: usize) -> Vec<DeviceFile> {
    let photos_of = |made_by_camera: bool| -> Vec<DeviceFile> {
        folders
            .iter()
            .filter(|folder| {
                !made_by_camera || (folder.path.contains("/DCIM/") && !is_screenshots(&folder.path))
            })
            .flat_map(|folder| &folder.files)
            .filter(|file| Kind::of(&file.name) != Kind::Other)
            .cloned()
            .collect()
    };
    let mut photos = photos_of(true);
    if photos.is_empty() {
        photos = photos_of(false);
    }
    photos.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    photos.truncate(wanted);
    photos
}

/// Previews of the latest photos of a device, to stand for it: `wanted`
/// when that many of its latest photos have one.
pub fn covers(
    device: &dyn Device,
    folders: &[PictureFolder],
    wanted: usize,
) -> Result<Vec<Thumbnail>> {
    let mut covers = Vec::new();
    // Some photos have no preview: a few more than wanted are tried.
    for photo in latest_photos(folders, 2 * wanted) {
        if covers.len() == wanted {
            break;
        }
        covers.extend(preview(device, &photo)?);
    }
    Ok(covers)
}

/// What importing needs to know of one file of the device, as
/// [`crate::scan::describe`] tells it of a file of the computer. Its path
/// is where it is on the device, which is nowhere on the computer.
///
/// A film is dated by its file: what it says itself may be written at its
/// end, which only fetching it whole would reach.
pub fn describe(device: &dyn Device, file: &DeviceFile) -> Result<SourceFile> {
    let modified = file.modified.ok_or_else(|| {
        Error::Device(format!(
            "it does not say when {}/{} was last changed",
            file.folder, file.name
        ))
    })?;
    let kind = Kind::of(&file.name);
    let said = match kind {
        Kind::Jpeg | Kind::Heif | Kind::Raw => shot(device, file)?,
        Kind::Other => Shot::default(),
    };
    Ok(SourceFile {
        path: file.path(),
        name: file.name.clone(),
        size: file.size,
        modified,
        kind,
        taken_at: said
            .taken_at
            .unwrap_or_else(|| DateTime::<Local>::from(modified).naive_local()),
        dated: said.taken_at.is_some(),
        position: said.position,
        position_borrowed: false,
        sha256: None,
    })
}

/// The file of a device that [`describe`] told of.
pub fn described(source: &SourceFile) -> Option<DeviceFile> {
    Some(DeviceFile {
        folder: source.path.parent()?.to_str()?.to_string(),
        name: source.name.clone(),
        size: source.size,
        modified: Some(source.modified),
    })
}

/// A device seen on a USB port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugged {
    pub model: String,
    pub port: String,
}
