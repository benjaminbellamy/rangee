//! Which disk a folder is on: two folders of one disk are lost together,
//! and are one copy of what they both hold.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

/// File systems of other machines, as the kernel names them.
const NETWORK_FILE_SYSTEMS: [&str; 7] = [
    "cifs",
    "smb3",
    "nfs",
    "nfs4",
    "fuse.sshfs",
    "fuse.gvfsd-fuse",
    "davfs",
];

/// A mounted file system, from a line of `/proc/self/mountinfo`.
#[derive(Debug, PartialEq, Eq)]
struct Mount {
    at: PathBuf,
    device: String,
    file_system: String,
    source: String,
}

/// The kernel writes spaces and a few others as `\040`.
fn unescaped(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after
            .get(..3)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        match code {
            Some(byte) if first == b'\\' => {
                bytes.push(byte);
                rest = &after[3..];
            }
            _ => {
                bytes.push(first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn mount_of_line(line: &str) -> Option<Mount> {
    let (place, what) = line.split_once(" - ")?;
    let mut place = place.split(' ').skip(2);
    let device = place.next()?.to_string();
    let at = unescaped(place.nth(1)?);
    let mut what = what.split(' ');
    Some(Mount {
        at: PathBuf::from(at),
        device,
        file_system: what.next()?.to_string(),
        source: unescaped(what.next()?),
    })
}

/// The file system that holds `path`: the deepest, and of those at the same
/// place the last, which hides the others.
fn mount_holding(mounts: &str, path: &Path) -> Option<Mount> {
    mounts
        .lines()
        .filter_map(mount_of_line)
        .filter(|mount| path.starts_with(&mount.at))
        .max_by_key(|mount| mount.at.components().count())
}

/// The folder of `/sys` about the disk a file system is on, under its
/// encryption, its volumes and its partitions.
fn physical(mount: &Mount) -> Option<PathBuf> {
    let blocks = Path::new("/sys/class/block");
    let of_device = Path::new("/sys/dev/block").join(&mount.device);
    // Btrfs gives a device number of its own, that is no disk's.
    let mut found = fs::canonicalize(of_device)
        .or_else(|_| {
            let device = fs::canonicalize(&mount.source)?;
            let name = device.file_name().ok_or(io::ErrorKind::NotFound)?;
            fs::canonicalize(blocks.join(name))
        })
        .ok()?;
    while let Some(under) = fs::read_dir(found.join("slaves"))
        .ok()
        .and_then(|mut under| under.next()?.ok())
    {
        found = fs::canonicalize(under.path()).ok()?;
    }
    if found.join("partition").exists() {
        found.pop();
    }
    Some(found)
}

/// The disk `path` is on.
pub fn disk_of(path: &Path) -> io::Result<Disk> {
    let path = fs::canonicalize(path)?;
    let mounts = fs::read_to_string("/proc/self/mountinfo")?;
    let mount = mount_holding(&mounts, &path)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no file system holds it"))?;
    if NETWORK_FILE_SYSTEMS.contains(&mount.file_system.as_str()) {
        // The file manager mounts every share under one place: the name of
        // the share, first under it, tells them apart.
        let share = path
            .strip_prefix(&mount.at)
            .ok()
            .filter(|_| mount.file_system == "fuse.gvfsd-fuse")
            .and_then(|inside| inside.components().next())
            .map(|share| share.as_os_str().to_string_lossy().into_owned());
        return Ok(Disk {
            id: share.unwrap_or(mount.source),
            kind: DiskKind::Network,
        });
    }
    let Some(disk) = physical(&mount) else {
        // In memory, or on what the kernel does not list as a disk.
        return Ok(Disk {
            id: mount.source,
            kind: DiskKind::Internal,
        });
    };
    let said = |name: &str| {
        fs::read_to_string(disk.join(name))
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    };
    let external = said("removable").is_some_and(|removable| removable == "1")
        || disk
            .components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with("usb"));
    Ok(Disk {
        id: ["wwid", "device/wwid", "device/serial"]
            .into_iter()
            .find_map(said)
            .unwrap_or(mount.source),
        kind: if external {
            DiskKind::External
        } else {
            DiskKind::Internal
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "\
46 1 252:1 / / rw,relatime shared:1 - ext4 /dev/mapper/vg-lv rw
346 46 252:2 / /home/me/Documents rw shared:551 - ext4 /dev/mapper/data rw
400 46 0:60 / /run/media/me/My\\040Photos rw - btrfs /dev/sdb1 rw,subvol=/
5643 39 0:128 / /run/user/1000/gvfs rw - fuse.gvfsd-fuse gvfsd-fuse rw
";

    fn source(path: &str) -> String {
        mount_holding(MOUNTS, Path::new(path)).unwrap().source
    }

    #[test]
    fn a_folder_is_on_the_deepest_file_system_that_holds_it() {
        assert_eq!(source("/home/me/Pictures"), "/dev/mapper/vg-lv");
        assert_eq!(source("/home/me/Documents/photos"), "/dev/mapper/data");
        assert_eq!(source("/home/me/Documents2"), "/dev/mapper/vg-lv");
        assert_eq!(source("/run/media/me/My Photos/2026"), "/dev/sdb1");
        assert_eq!(mount_holding("", Path::new("/home")), None);
    }

    #[test]
    fn two_folders_of_one_disk_are_on_the_same_and_it_has_a_name() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other");
        fs::create_dir(&other).unwrap();
        let disk = disk_of(dir.path()).unwrap();
        assert_eq!(disk_of(&other).unwrap(), disk);
        assert!(!disk.id.is_empty());
        assert!(disk_of(&dir.path().join("missing")).is_err());
    }
}
