use std::io;
use std::path::Path;
use std::process::Command;

use super::{Disk, DiskKind};
use crate::platform::system::{file_system, text};

/// What `diskutil` says of a disk, a partition or a volume.
struct Said(String);

impl Said {
    fn of(device: &str) -> io::Result<Said> {
        let run = Command::new("/usr/sbin/diskutil")
            .args(["info", "-plist", device])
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

    /// The value that follows a name, wherever it is.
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
    let volume = Said::of(&source)?;
    // A volume of APFS is in a container, itself on a partition.
    let partition = match volume.text("APFSPhysicalStore") {
        Some(store) => Said::of(&store)?,
        None => volume,
    };
    Ok(Disk {
        id: partition
            .text("DiskUUID")
            .or_else(|| partition.text("VolumeUUID"))
            .unwrap_or(source),
        kind: if partition.is("Internal") {
            DiskKind::Internal
        } else {
            DiskKind::External
        },
    })
}
