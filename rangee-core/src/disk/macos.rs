use std::io;
use std::path::Path;
use std::process::Command;

use super::{Disk, DiskKind};
use crate::platform::system::{file_system, text};

/// What `diskutil` says of a disk, a partition or a volume.
struct Said(String);

impl Said {
    /// To a question: `info` on one device, `list` on all that a disk holds.
    fn to(question: &str, device: &str) -> io::Result<Said> {
        let run = Command::new("/usr/sbin/diskutil")
            .args([question, "-plist", device])
            .output()?;
        if !run.status.success() {
            return Err(io::Error::other(format!(
                "diskutil knows nothing of {device}"
            )));
        }
        String::from_utf8(run.stdout)
            .map(Said)
            .map_err(io::Error::other)
    }

    /// The value that follows the first key of this name, wherever it is.
    fn value<T>(&self, name: &str, read: impl Fn(roxmltree::Node) -> Option<T>) -> Option<T> {
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let said = roxmltree::Document::parse_with_options(&self.0, options).ok()?;
        said.descendants()
            .find(|node| node.has_tag_name("key") && node.text() == Some(name))
            .and_then(|key| key.next_sibling_element())
            .and_then(read)
    }

    fn text(&self, name: &str) -> Option<String> {
        self.value(name, |value| value.text().map(str::to_string))
    }

    fn is(&self, name: &str) -> bool {
        self.value(name, |value| Some(value.has_tag_name("true")))
            .unwrap_or(false)
    }
}

pub(super) fn disk_of(path: &Path) -> io::Result<Disk> {
    let stats = file_system(path)?;
    let source = text(&stats.f_mntfromname);
    if stats.f_flags & libc::MNT_LOCAL as u32 == 0 {
        return Ok(Disk {
            id: source,
            kind: DiskKind::Network,
        });
    }
    let volume = Said::to("info", &source)?;
    // A volume of APFS is in a container, itself on a partition.
    let partition = match volume.text("APFSPhysicalStore") {
        Some(store) => Said::to("info", &store)?,
        None => volume,
    };
    // Partitions have names that last, and disks have none: a disk goes by
    // the name of its first partition, whichever of them was asked about.
    let first = match partition.text("ParentWholeDisk") {
        Some(whole) => Said::to("list", &whole)?.text("DiskUUID"),
        None => None,
    };
    Ok(Disk {
        id: first
            .or_else(|| partition.text("VolumeUUID"))
            .unwrap_or(source),
        // A card in the reader of a laptop is removable, yet internal.
        kind: if partition.is("RemovableMediaOrExternalDevice") || !partition.is("Internal") {
            DiskKind::External
        } else {
            DiskKind::Internal
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdiutil(arguments: &[&str]) {
        let run = Command::new("/usr/bin/hdiutil")
            .args(arguments)
            .output()
            .unwrap();
        assert!(run.status.success(), "{arguments:?}: {run:?}");
    }

    /// What is said of a card while it is plugged.
    fn plugged(image: &str, at: &Path) -> io::Result<Disk> {
        let at_text = at.to_str().unwrap();
        hdiutil(&["attach", "-nobrowse", "-mountpoint", at_text, image]);
        let disk = disk_of(at);
        hdiutil(&["detach", at_text]);
        disk
    }

    #[test]
    fn a_card_is_external_and_the_same_each_time_it_is_plugged() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("card.dmg");
        let image = image.to_str().unwrap();
        hdiutil(&["create", "-size", "40m", "-fs", "ExFAT", image]);
        let (here, there) = (dir.path().join("here"), dir.path().join("there"));
        std::fs::create_dir(&here).unwrap();
        std::fs::create_dir(&there).unwrap();

        let first = plugged(image, &here).unwrap();
        let again = plugged(image, &there).unwrap();

        assert_eq!(first.kind, DiskKind::External);
        assert_eq!(again, first);
        assert!(!first.id.starts_with("/dev/"), "{first:?}");
        assert_ne!(disk_of(dir.path()).unwrap().id, first.id);
    }
}
