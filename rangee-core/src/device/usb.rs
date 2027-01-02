use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use super::{Device, DeviceFile, Plugged, Who};
use crate::{Error, Result};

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
