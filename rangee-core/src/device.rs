//! Reads a phone or a camera plugged by USB, in the mode made for handing
//! pictures over (PTP). Such a device is not a folder of the computer: its
//! files are asked for one by one.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};

use crate::metadata::{Shot, Thumbnail, shot_in_exif_part, thumbnail_in_exif_part};
use crate::scan::{Kind, SourceFile};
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

/// Whether a device is spoken to over USB. libgphoto2 also takes for cameras
/// the memory cards and the disks it finds mounted, or plugged as disks:
/// those have ports of other kinds, and are read as folders.
fn is_over_usb(port: &str) -> bool {
    port.starts_with("usb:")
}

/// The devices plugged now that speak PTP.
pub fn plugged() -> Result<Vec<Plugged>> {
    let context = gphoto2::Context::new().map_err(device_error)?;
    Ok(context
        .list_cameras()
        .wait()
        .map_err(device_error)?
        .filter(|seen| is_over_usb(&seen.port))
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

impl Usb {
    /// What the device answers when asked for one of the texts it holds
    /// about itself.
    fn says(&self, key: &str) -> Result<String> {
        Ok(self
            .camera
            .config_key::<gphoto2::widget::TextWidget>(key)
            .wait()
            .map_err(device_error)?
            .value())
    }
}

impl Device for Usb {
    fn who(&self) -> Result<Who> {
        let (maker, model) = (self.says("manufacturer")?, self.says("cameramodel")?);
        Ok(Who {
            // Some makers repeat their name in the model.
            name: if model.starts_with(&maker) {
                model
            } else {
                format!("{maker} {model}")
            },
            serial: self.says("serialnumber")?,
        })
    }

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

    fn read<'a>(&'a self, file: &DeviceFile) -> Result<Box<dyn Read + 'a>> {
        Ok(Box::new(Arriving::of(self, file)?))
    }

    /// As far as the device says when asked: the library asking it keeps
    /// what it learnt of a file, and may answer from that.
    fn still_holds(&self, file: &DeviceFile) -> Result<bool> {
        let now = self
            .files(&file.folder)?
            .into_iter()
            .find(|held| held.name == file.name);
        Ok(now.as_ref() == Some(file))
    }

    fn delete(&self, file: &DeviceFile) -> Result<()> {
        self.camera
            .fs()
            .delete_file(&file.folder, &file.name)
            .wait()
            .map_err(device_error)
    }
}

/// A file on its way from the device. The library fetching it only writes
/// to a file it opens by name, so it is given a pipe: the bytes are read
/// here as they arrive, and a film is never held whole in memory.
struct Arriving {
    /// `None` once given up, which is what tells the fetching to stop.
    pipe: Option<File>,
    fetching: Option<JoinHandle<std::result::Result<(), String>>>,
    path: PathBuf,
}

impl Arriving {
    fn of(usb: &Usb, file: &DeviceFile) -> Result<Arriving> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "rangee-{}-{}.pipe",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
            .map_err(|error| Error::io(&path)(io::Error::other(error)))?;
        if unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) } != 0 {
            return Err(Error::io(&path)(io::Error::last_os_error()));
        }
        // Opening one end of a pipe waits for the other; not waiting for
        // this one lets both be held before the device is asked anything.
        let pipe = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
            .map_err(Error::io(&path))?;
        let held_open = OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(Error::io(&path))?;
        if unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, 0) } != 0 {
            return Err(Error::io(&path)(io::Error::last_os_error()));
        }
        let task = usb.camera.fs().download_to(&file.folder, &file.name, &path);
        let fetching = std::thread::spawn(move || {
            let fetched = task.wait().map(drop).map_err(|error| error.to_string());
            // The pipe only ends here, once the fetching is over, whether it
            // failed before writing anything or wrote everything.
            drop(held_open);
            fetched
        });
        Ok(Arriving {
            pipe: Some(pipe),
            fetching: Some(fetching),
            path,
        })
    }

    fn fetched(&mut self) -> io::Result<()> {
        match self.fetching.take().map(JoinHandle::join) {
            Some(Ok(Err(reason))) => Err(io::Error::other(reason)),
            Some(Err(_)) => Err(io::Error::other("fetching from the device crashed")),
            Some(Ok(Ok(()))) | None => Ok(()),
        }
    }
}

impl Read for Arriving {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let Some(pipe) = self.pipe.as_mut() else {
            return Ok(0);
        };
        let read = pipe.read(buffer)?;
        if read == 0 {
            // The end of the pipe is the end of the file only if the device
            // said so: a transfer that failed ends the pipe just the same.
            self.fetched()?;
        }
        Ok(read)
    }
}

impl Drop for Arriving {
    fn drop(&mut self) {
        // Closing this end first keeps a fetching still under way from
        // waiting for a reader forever. It does not stop the device: with
        // the phone tried, the rest of the file still crossed the cable.
        self.pipe = None;
        // Whoever gave up on the file already knows why; what the fetching
        // has to say of being cut short is of no use to anyone.
        let _ = self.fetched();
        // The library removes the pipe itself when the fetching fails.
        let _ = fs::remove_file(&self.path);
    }
}

fn device_error(error: gphoto2::Error) -> Error {
    Error::Device(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memory_card_is_no_camera() {
        assert!(is_over_usb("usb:003,007"));
        for port in [
            "disk:/run/media/card",
            "usbdiskdirect:/dev/sdc",
            "usbscsi:/dev/sg1",
        ] {
            assert!(!is_over_usb(port), "{port}");
        }
    }
}
