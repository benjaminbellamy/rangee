use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    BusTypeMmc, BusTypeSd, BusTypeUsb, GetDriveTypeW, GetVolumeNameForVolumeMountPointW,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY,
    StorageDeviceProperty,
};
use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;

use super::{Disk, DiskKind};
use crate::platform::system::{done, text, volume_root, wide};

pub(super) fn disk_of(path: &Path) -> io::Result<Disk> {
    let root = volume_root(path)?;
    let root_text = root.to_string_lossy().into_owned();
    let root = wide(&root);
    // SAFETY: `root` ends with a NUL.
    if unsafe { GetDriveTypeW(root.as_ptr()) } == DRIVE_REMOTE {
        return Ok(Disk {
            id: root_text,
            kind: DiskKind::Network,
        });
    }
    // `\\?\Volume{…}\`, the same each time it is plugged.
    let mut name = [0; 64];
    // SAFETY: `root` ends with a NUL, and `name` has the length told.
    done(unsafe {
        GetVolumeNameForVolumeMountPointW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32)
    })?;
    let volume = text(&name);
    let Ok(said) = Said::of(volume.trim_end_matches('\\')) else {
        // A volume across several disks, or in memory, is on none.
        return Ok(Disk {
            id: volume,
            kind: DiskKind::Internal,
        });
    };
    Ok(Disk {
        id: said.serial.unwrap_or(volume),
        kind: if said.external {
            DiskKind::External
        } else {
            DiskKind::Internal
        },
    })
}

/// What the disk a volume is on says of itself.
struct Said {
    serial: Option<String>,
    external: bool,
}

impl Said {
    fn of(volume: &str) -> io::Result<Said> {
        let mut number = STORAGE_DEVICE_NUMBER::default();
        // SAFETY: the structure is what this question is answered with.
        unsafe {
            asked(
                &device(volume)?,
                IOCTL_STORAGE_GET_DEVICE_NUMBER,
                &(),
                (&raw mut number).cast(),
                size_of_val(&number),
            )?
        };
        let disk = device(&format!(r"\\.\PhysicalDrive{}", number.DeviceNumber))?;
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        // The structure, then the texts it gives the places of.
        let mut answer = [0u64; 512];
        let length = size_of_val(&answer);
        // SAFETY: the answer is as long as told, and aligned for the
        // structure it begins with.
        let said = unsafe {
            asked(
                &disk,
                IOCTL_STORAGE_QUERY_PROPERTY,
                &query,
                answer.as_mut_ptr().cast(),
                length,
            )?;
            answer.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>().read()
        };
        let bytes: Vec<u8> = answer.iter().flat_map(|part| part.to_ne_bytes()).collect();
        let serial = match said.SerialNumberOffset as usize {
            0 => None,
            at => bytes.get(at..).map(|from| {
                let end = from.iter().position(|&byte| byte == 0);
                String::from_utf8_lossy(&from[..end.unwrap_or(from.len())])
                    .trim()
                    .to_string()
            }),
        };
        Ok(Said {
            serial: serial.filter(|serial| !serial.is_empty()),
            external: said.RemovableMedia
                || [BusTypeUsb, BusTypeSd, BusTypeMmc].contains(&said.BusType),
        })
    }
}

/// Opened to be asked about itself only, which needs no rights.
fn device(name: &str) -> io::Result<File> {
    OpenOptions::new().access_mode(0).open(name)
}

/// Asks a device one question.
///
/// # Safety
/// `answer` must be writable for `length` bytes, and `question` be what
/// `code` is asked with.
unsafe fn asked<Q>(
    device: &File,
    code: u32,
    question: &Q,
    answer: *mut c_void,
    length: usize,
) -> io::Result<()> {
    let mut written = 0;
    done(unsafe {
        DeviceIoControl(
            device.as_raw_handle(),
            code,
            std::ptr::from_ref(question).cast(),
            size_of::<Q>() as u32,
            answer,
            length as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    })
}
