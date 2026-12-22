//! What was already taken from each phone or camera plugged by USB, kept
//! at the root of the drive. Such a device is never emptied like a memory
//! card: most of what it holds was imported before, and telling so by
//! fetching every file again to compare it would take as long as importing
//! it. A photo deleted from the drive since stays listed: it was taken
//! once, and is not offered again.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::device::{DeviceFile, Who, described};
use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};
use crate::import::{ImportReport, Outcome};

const DIR_NAME: &str = "taken";
/// What stands for the time of a file whose device does not say it.
const NO_TIME: &str = "-";

/// The files taken from one device: where each was on it, its size and its
/// time, which together tell it from a file that replaced it.
#[derive(Debug, Default)]
pub struct Taken {
    files: HashSet<String>,
}

impl Taken {
    pub fn holds(&self, file: &DeviceFile) -> bool {
        self.files.contains(&line(file))
    }

    /// The files not taken yet, and how many of the others there are.
    pub fn left_of(&self, files: Vec<DeviceFile>) -> (Vec<DeviceFile>, usize) {
        let all = files.len();
        let left: Vec<DeviceFile> = files.into_iter().filter(|file| !self.holds(file)).collect();
        let taken = all - left.len();
        (left, taken)
    }
}

/// One file as its line says it. The place comes last: it is the one that
/// may hold spaces.
fn line(file: &DeviceFile) -> String {
    let time = file
        .modified
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(NO_TIME.to_string(), |since| since.as_secs().to_string());
    format!("{} {time} {}/{}", file.size, file.folder, file.name)
}

/// The file listing what was taken from a device. Its name is the serial
/// number of the device, which must be fit to name a file.
fn list(root: &Path, who: &Who) -> Result<PathBuf> {
    let fit = !who.serial.is_empty()
        && who
            .serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !fit {
        return Err(Error::Device(format!(
            "its serial number {:?} cannot tell it from another",
            who.serial
        )));
    }
    Ok(root.join(RANGEE_DIR).join(DIR_NAME).join(&who.serial))
}

/// What was taken from a device so far: nothing for one never seen.
pub fn read(root: &Path, who: &Who) -> Result<Taken> {
    let path = list(root, who)?;
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Taken {
            files: text.lines().map(str::to_string).collect(),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Taken::default()),
        Err(error) => Err(Error::io(&path)(error)),
    }
}

/// Adds files to those taken from a device.
pub fn add(root: &Path, who: &Who, files: &[DeviceFile]) -> Result<()> {
    let path = list(root, who)?;
    let mut taken = read(root, who)?.files;
    taken.extend(files.iter().map(line));
    let mut lines: Vec<String> = taken.into_iter().collect();
    lines.sort();
    let folder = path.parent().expect("inside the folder of the lists");
    fs::create_dir_all(folder).map_err(Error::io(folder))?;
    write_atomically(&path, &(lines.join("\n") + "\n"))
}

/// Adds what an import took from a device: the files it copied, and
/// those the drive already held, which need not be offered again either.
pub fn add_imported(root: &Path, who: &Who, reports: &[ImportReport]) -> Result<()> {
    let taken: Vec<DeviceFile> = reports
        .iter()
        .flat_map(|report| &report.files)
        .filter(|file| !matches!(file.outcome, Outcome::Failed { .. }))
        .filter_map(|file| described(&file.source))
        .collect();
    add(root, who, &taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn phone() -> Who {
        Who {
            name: "samsung SM-TEST".to_string(),
            serial: "ABC123".to_string(),
        }
    }

    fn file(name: &str, size: u64, seconds: Option<u64>) -> DeviceFile {
        DeviceFile {
            folder: "/store/DCIM/Camera".to_string(),
            name: name.to_string(),
            size,
            modified: seconds.map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s)),
        }
    }

    #[test]
    fn what_was_taken_from_a_device_is_not_left_to_take() {
        let drive = tempfile::tempdir().unwrap();
        let (a, b, untimed) = (
            file("a.jpg", 10, Some(1_700_000_000)),
            file("b with spaces.jpg", 20, Some(1_700_000_100)),
            file("c.jpg", 30, None),
        );
        assert_eq!(
            read(drive.path(), &phone())
                .unwrap()
                .left_of(vec![a.clone()]),
            (vec![a.clone()], 0)
        );

        add(drive.path(), &phone(), &[a.clone(), untimed.clone()]).unwrap();
        add(drive.path(), &phone(), &[b.clone(), a.clone()]).unwrap();

        let taken = read(drive.path(), &phone()).unwrap();
        // The same name with another size or another time is another file.
        let replaced = file("a.jpg", 11, Some(1_700_000_000));
        let touched = file("a.jpg", 10, Some(1_700_000_001));
        let new = file("d.jpg", 40, Some(1_700_000_200));
        assert_eq!(
            taken.left_of(vec![
                a,
                b,
                untimed,
                replaced.clone(),
                touched.clone(),
                new.clone()
            ]),
            (vec![replaced, touched, new.clone()], 3)
        );
        // Another device took nothing, whatever this one did.
        let other = Who {
            serial: "XYZ".to_string(),
            ..phone()
        };
        assert!(!read(drive.path(), &other).unwrap().holds(&new));
    }

    #[test]
    fn a_device_without_a_usable_serial_number_keeps_no_list() {
        let drive = tempfile::tempdir().unwrap();
        for serial in ["", "../elsewhere", "a b"] {
            let nameless = Who {
                serial: serial.to_string(),
                ..phone()
            };
            assert!(matches!(
                read(drive.path(), &nameless),
                Err(Error::Device(_))
            ));
            assert!(matches!(
                add(drive.path(), &nameless, &[]),
                Err(Error::Device(_))
            ));
        }
        assert!(!drive.path().join(RANGEE_DIR).exists());
    }
}
