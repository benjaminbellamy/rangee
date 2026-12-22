//! Reads a phone or a camera plugged by USB, in the mode made for handing
//! pictures over (PTP). Such a device is not a folder of the computer: its
//! files are asked for one by one.

use std::time::{Duration, SystemTime};

use crate::metadata::{Shot, shot_in_exif_part};
use crate::{Error, Result};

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

/// What Rangée asks of a plugged device. Tests answer with a made-up one.
pub trait Device {
    /// The names of the folders inside `folder`; `/` is the top.
    fn folders(&self, folder: &str) -> Result<Vec<String>>;
    fn files(&self, folder: &str) -> Result<Vec<DeviceFile>>;
    /// The part of a photo saying when and where it was taken, without the
    /// picture itself.
    fn exif_part(&self, file: &DeviceFile) -> Result<Vec<u8>>;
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

/// A device seen on a USB port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugged {
    pub model: String,
    pub port: String,
}

/// The devices plugged now that speak PTP.
pub fn plugged() -> Result<Vec<Plugged>> {
    let context = gphoto2::Context::new().map_err(device_error)?;
    Ok(context
        .list_cameras()
        .wait()
        .map_err(device_error)?
        .map(|seen| Plugged {
            model: seen.model,
            port: seen.port,
        })
        .collect())
}

/// A device opened over USB.
pub struct Usb {
    context: gphoto2::Context,
    camera: gphoto2::Camera,
}

impl Usb {
    pub fn open(plugged: &Plugged) -> Result<Usb> {
        let context = gphoto2::Context::new().map_err(device_error)?;
        let camera = context
            .get_camera(&gphoto2::list::CameraDescriptor {
                model: plugged.model.clone(),
                port: plugged.port.clone(),
            })
            .wait()
            .map_err(device_error)?;
        Ok(Usb { context, camera })
    }
}

impl Device for Usb {
    fn folders(&self, folder: &str) -> Result<Vec<String>> {
        Ok(self
            .camera
            .fs()
            .list_folders(folder)
            .wait()
            .map_err(device_error)?
            .collect())
    }

    fn files(&self, folder: &str) -> Result<Vec<DeviceFile>> {
        let fs = self.camera.fs();
        let names: Vec<String> = fs
            .list_files(folder)
            .wait()
            .map_err(device_error)?
            .collect();
        names
            .into_iter()
            .map(|name| {
                let info = fs.file_info(folder, &name).wait().map_err(device_error)?;
                let size = info.file().size().ok_or_else(|| {
                    Error::Device(format!("it does not say the size of {folder}/{name}"))
                })?;
                let modified = info
                    .file()
                    .mtime()
                    .and_then(|seconds| u64::try_from(seconds).ok())
                    .map(|seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
                Ok(DeviceFile {
                    folder: folder.to_string(),
                    name,
                    size,
                    modified,
                })
            })
            .collect()
    }

    fn exif_part(&self, file: &DeviceFile) -> Result<Vec<u8>> {
        let part = self
            .camera
            .fs()
            .download_exif(&file.folder, &file.name)
            .wait()
            .map_err(device_error)?;
        Ok(part
            .get_data(&self.context)
            .wait()
            .map_err(device_error)?
            .into_vec())
    }
}

fn device_error(error: gphoto2::Error) -> Error {
    Error::Device(error.to_string())
}
