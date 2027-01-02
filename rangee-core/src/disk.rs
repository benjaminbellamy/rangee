//! Which disk a folder is on: two folders of one disk are lost together,
//! and are one copy of what they both hold.

use std::io;
use std::path::Path;

#[cfg(target_os = "linux")]
#[path = "disk/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "disk/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "disk/windows.rs"]
mod system;

/// What kind of disk it is, for what may happen to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiskKind {
    /// In the computer.
    Internal,
    /// Plugged into it.
    External,
    /// Of another machine, such as a NAS.
    Network,
    /// Rented from a provider: an encrypted backup.
    Online,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// What tells it from the others, the same each time it is plugged.
    pub id: String,
    pub kind: DiskKind,
}

/// The disk `path` is on.
pub fn disk_of(path: &Path) -> io::Result<Disk> {
    system::disk_of(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_folders_of_one_disk_are_on_the_same_and_it_has_a_name() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let disk = disk_of(dir.path()).unwrap();
        assert_eq!(disk_of(&other).unwrap(), disk);
        assert!(!disk.id.is_empty());
        assert!(disk_of(&dir.path().join("missing")).is_err());
    }
}
