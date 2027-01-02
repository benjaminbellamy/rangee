use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_CRC, ERROR_DISK_CORRUPT, ERROR_FILE_CORRUPT, ERROR_INVALID_FUNCTION,
    ERROR_IO_DEVICE, ERROR_READ_FAULT, ERROR_SECTOR_NOT_FOUND,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_NO_BUFFERING, GetDiskFreeSpaceExW, GetVolumeInformationW,
    GetVolumePathNameW,
};
use windows_sys::Win32::System::SystemServices::FILE_READ_ONLY_VOLUME;

use super::Room;

/// What a read answers when the drive or the file system could not return
/// the data.
pub const DEVICE_READ_ERRORS: [i32; 6] = [
    ERROR_CRC as i32,
    ERROR_DISK_CORRUPT as i32,
    ERROR_FILE_CORRUPT as i32,
    ERROR_IO_DEVICE as i32,
    ERROR_READ_FAULT as i32,
    ERROR_SECTOR_NOT_FOUND as i32,
];

/// How much is asked of the drive at once.
const BLOCK: usize = 1024 * 1024;

/// The largest sector a disk has. Without the memory of the system, the
/// place a file is read at, the length asked for and the address it is
/// written to all have to be multiples of it.
const SECTOR: usize = 4096;

/// A file read from the drive, past what memory holds of it.
pub struct FromDrive {
    file: File,
    buffer: Vec<u8>,
    /// What was read and not given yet.
    left: std::ops::Range<usize>,
    at_end: bool,
}

pub fn open_from_drive(path: &Path) -> io::Result<FromDrive> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)?;
    Ok(FromDrive {
        file,
        buffer: vec![0; BLOCK + SECTOR],
        left: 0..0,
        at_end: false,
    })
}

impl Read for FromDrive {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.left.is_empty() && !self.at_end {
            let start = self.buffer.as_ptr().align_offset(SECTOR);
            let read = self.file.read(&mut self.buffer[start..start + BLOCK])?;
            // Only the end of the file gives less than what was asked for;
            // from there, the next place is no multiple of a sector.
            self.at_end = read < BLOCK;
            self.left = start..start + read;
        }
        let given = self.left.len().min(into.len());
        into[..given].copy_from_slice(&self.buffer[self.left.start..][..given]);
        self.left.start += given;
        Ok(given)
    }
}

/// Only a file opened to be written can be waited for.
pub fn sync_file(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

/// Not every file system here can wait for a folder. Those that cannot
/// refuse it, and there is nothing else to ask them.
pub fn sync_folder(path: &Path) -> io::Result<()> {
    let waited = OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .and_then(|folder| folder.sync_all());
    let refused = [ERROR_ACCESS_DENIED as i32, ERROR_INVALID_FUNCTION as i32];
    match waited {
        Err(error)
            if error
                .raw_os_error()
                .is_some_and(|code| refused.contains(&code)) =>
        {
            Ok(())
        }
        other => other,
    }
}

/// Only an administrator can have a whole file system written at once: each
/// file is waited for on its own.
pub fn sync_file_system(_path: &Path) -> io::Result<()> {
    Ok(())
}

pub fn file_system_number(path: &Path) -> io::Result<u32> {
    Ok(volume(path)?.number)
}

pub fn room(path: &Path) -> io::Result<Room> {
    // Asked first: the root of a folder that is not there has an answer.
    std::fs::metadata(path)?;
    let (mut available, mut total) = (0, 0);
    let folder = wide(&volume_root(path)?);
    // SAFETY: `folder` ends with a NUL, and both numbers can be written to.
    let told = unsafe {
        GetDiskFreeSpaceExW(
            folder.as_ptr(),
            &mut available,
            &mut total,
            std::ptr::null_mut(),
        )
    };
    done(told)?;
    Ok(Room {
        available,
        total,
        read_only: volume(path)?.flags & FILE_READ_ONLY_VOLUME != 0,
    })
}

struct Volume {
    number: u32,
    flags: u32,
}

fn volume(path: &Path) -> io::Result<Volume> {
    let root = wide(&volume_root(path)?);
    let (mut number, mut flags) = (0, 0);
    // SAFETY: `root` ends with a NUL; what is not wanted is not asked for.
    let told = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut number,
            std::ptr::null_mut(),
            &mut flags,
            std::ptr::null_mut(),
            0,
        )
    };
    done(told)?;
    Ok(Volume { number, flags })
}

/// Where the file system holding `path` begins, such as `C:\`.
pub(crate) fn volume_root(path: &Path) -> io::Result<PathBuf> {
    // Links are followed: what they lead to may be on another disk.
    let path = wide(&path.canonicalize()?);
    let mut root = vec![0; path.len() + 2];
    // SAFETY: `path` ends with a NUL, and `root` has the length it is said
    // to have.
    done(unsafe { GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), root.len() as u32) })?;
    Ok(PathBuf::from(text(&root)))
}

/// A path as the system takes it.
pub(crate) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// A text of the system, up to the NUL that ends it.
pub(crate) fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&unit| unit == 0);
    String::from_utf16_lossy(&wide[..end.unwrap_or(wide.len())])
}

/// What the system says of a call: why it failed, when it did.
pub(crate) fn done(answer: windows_sys::core::BOOL) -> io::Result<()> {
    match answer {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}
