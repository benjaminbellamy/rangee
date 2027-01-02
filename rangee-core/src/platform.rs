//! Everything that differs per operating system.

use std::io::{self, Read};
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "linux")]
#[path = "platform/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "platform/macos.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "platform/windows.rs"]
pub(crate) mod system;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
compile_error!("rangee-core has no platform layer for this system yet");

/// What a file system says of itself, in bytes.
pub(crate) struct Room {
    /// What an unprivileged user can still write.
    available: u64,
    total: u64,
    read_only: bool,
}

/// Opens a file to read what the drive holds of it, and not what memory
/// does. The file must have been synced first: what still waits to be
/// written is not read from the drive.
pub fn open_from_drive(path: &Path) -> io::Result<impl Read + use<>> {
    system::open_from_drive(path)
}

/// Waits until the drive holds the file at `path`.
pub(crate) fn sync_file(path: &Path) -> io::Result<()> {
    system::sync_file(path)
}

/// Waits until the drive holds the names of what is in the folder at `path`.
pub(crate) fn sync_folder(path: &Path) -> io::Result<()> {
    system::sync_folder(path)
}

/// Has the file system holding `path` write to the drive everything that
/// still waits in memory, in one go. A network share may do nothing of it:
/// `File::sync_all` remains to be asked of each file that matters, and costs
/// next to nothing after this.
pub fn sync_file_system(path: &Path) -> io::Result<()> {
    system::sync_file_system(path)
}

/// Whether a file goes from `a` to `b` by changing its name only. Where this
/// says yes the system may still refuse, as between two network folders.
pub fn on_same_file_system(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(system::file_system_number(a)? == system::file_system_number(b)?)
}

/// A program to run without showing anything: Windows would open a terminal
/// for each.
pub fn hidden(program: &str) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        &mut command,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
    command
}

/// Bytes an unprivileged user can still write on the file system holding `path`.
pub fn available_space(path: &Path) -> io::Result<u64> {
    Ok(system::room(path)?.available)
}

/// Size in bytes of the file system holding `path`.
pub fn total_space(path: &Path) -> io::Result<u64> {
    Ok(system::room(path)?.total)
}

/// Whether the file system holding `path` is mounted read-only, as a memory
/// card with its lock switch on is.
pub fn is_read_only(path: &Path) -> crate::Result<bool> {
    Ok(system::room(path)
        .map_err(crate::Error::io(path))?
        .read_only)
}

/// True when a read failed because the drive or the file system could not
/// return the data. Btrfs answers this way for a block whose checksum is wrong.
pub fn is_device_read_error(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .is_some_and(|code| system::DEVICE_READ_ERRORS.contains(&code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_read_from_the_drive_is_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        // Nothing, less than a block of the disk, whole megabytes, and a
        // little more.
        for length in [0, 5, 4096, 2 << 20, (3 << 20) + 7] {
            let bytes: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
            std::fs::write(&path, &bytes).unwrap();
            sync_file(&path).unwrap();
            let mut read = Vec::new();
            open_from_drive(&path)
                .unwrap()
                .read_to_end(&mut read)
                .unwrap();
            assert!(read == bytes, "{length}");
        }
        sync_folder(dir.path()).unwrap();
    }

    #[test]
    fn a_folder_that_can_be_written_to_is_not_read_only() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_read_only(dir.path()).unwrap());
        assert!(is_read_only(&dir.path().join("missing")).is_err());
    }
}
