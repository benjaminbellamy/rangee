//! Reads what a drive says of its own health from the disk service of the
//! system (UDisks2), which needs no administrator rights.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use gtk::gio;
use gtk::glib;
use gtk::glib::prelude::*;
use rangee_core::health::Health;

const SERVICE: &str = "org.freedesktop.UDisks2";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// How long the disk service is given to answer, in milliseconds.
const PATIENCE: i32 = 10_000;

/// The name of the device that holds `root`, such as `sda1`, read from the
/// list of mounts of the system (`/proc/mounts`). `None` when `root` is not
/// on a device of this computer: a network folder, for one.
fn device_of(mounts: &str, root: &Path) -> Option<String> {
    mounts
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let device = fields.next()?;
            // That list writes a space in a name as `\040`.
            let point = fields.next()?.replace("\\040", " ");
            root.starts_with(&point)
                .then(|| (point.len(), device.to_string()))
        })
        // The mount that holds a folder is the deepest one above it, be it
        // on a device or not.
        .max_by_key(|(length, _)| *length)
        .and_then(|(_, device)| Some(device.strip_prefix("/dev/")?.to_string()))
        // The disk service names other devices (encrypted, grouped) in its
        // own way, and they are not drives with a health of their own.
        .filter(|device| device.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The device that holds `root`, as the system lists it now.
fn device_holding(root: &Path) -> Result<Option<String>, String> {
    let mounts = std::fs::read_to_string("/proc/mounts")
        .map_err(|error| format!("/proc/mounts: {error}"))?;
    Ok(device_of(&mounts, root))
}

/// Where the program that writes the full health report of a drive may be.
const SMARTCTL: [&str; 4] = [
    "/usr/sbin/smartctl",
    "/usr/bin/smartctl",
    "/sbin/smartctl",
    "/usr/local/sbin/smartctl",
];

/// Whether rangée runs closed in a Flatpak, from where no program can be
/// run as administrator.
pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// The whole disk a device is part of: `sda` for `sda1`, and the device
/// itself when it is not a partition. The system tells it under `/sys`.
fn disk_of(device: &str) -> Result<String, String> {
    let known = Path::new("/sys/class/block").join(device);
    if !known.join("partition").exists() {
        return Ok(device.to_string());
    }
    let whole =
        std::fs::canonicalize(&known).map_err(|error| format!("{}: {error}", known.display()))?;
    whole
        .parent()
        .and_then(|disk| disk.file_name())
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("{}: no disk above it", whole.display()))
}

/// Why a full report could not be had.
#[derive(Debug, PartialEq, Eq)]
pub enum NoReport {
    /// `root` is not on a disk of this computer.
    NoDisk,
    /// smartmontools is not installed.
    NoSmartctl,
    /// The password was not given, or was refused.
    NotAllowed,
    Failed(String),
}

/// What the password window of the system answered with, when it did not
/// run the program: it says so by these two exit codes.
fn refused(code: Option<i32>) -> bool {
    matches!(code, Some(126 | 127))
}

/// The full health report of the disk that holds `root`, as smartctl
/// writes it. The system asks for the administrator password; only the
/// reading of the report is run with it.
pub fn full_report(root: &Path) -> Result<String, NoReport> {
    let device = device_holding(root)
        .map_err(NoReport::Failed)?
        .ok_or(NoReport::NoDisk)?;
    let disk = disk_of(&device).map_err(NoReport::Failed)?;
    let smartctl = SMARTCTL
        .iter()
        .find(|path| Path::new(path).is_file())
        .ok_or(NoReport::NoSmartctl)?;
    let ran = Command::new("pkexec")
        .args([*smartctl, "--all", format!("/dev/{disk}").as_str()])
        .output()
        .map_err(|error| NoReport::Failed(format!("pkexec: {error}")))?;
    if refused(ran.status.code()) {
        return Err(NoReport::NotAllowed);
    }
    // smartctl's own exit code tells of the drive's state, not of whether
    // it could write its report: what it wrote is what counts.
    let report = String::from_utf8_lossy(&ran.stdout).trim().to_string();
    if report.is_empty() {
        return Err(NoReport::Failed(
            String::from_utf8_lossy(&ran.stderr).trim().to_string(),
        ));
    }
    Ok(report)
}

/// A name for the memory card that holds `root`, the same each time that
/// card is plugged in: its reports are filed under it. It is the serial
/// number the card gives or, behind a reader that hides it, the number of
/// its file system, which changes when the card is formatted. Some cameras
/// format cards without that number: such a card goes by its exact size, as
/// [`shares_its_name`] tells. A plain folder used as a card goes by its own
/// name.
pub fn card_name(root: &Path) -> Result<String, String> {
    let plain = |text: &str| -> String {
        text.trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect()
    };
    let Some(device) = device_holding(root)? else {
        let folder = root.file_name().map(|name| name.to_string_lossy());
        return Ok(format!("folder-{}", plain(&folder.unwrap_or_default())));
    };
    let disk = disk_of(&device)?;
    let serial = Path::new("/sys/class/block")
        .join(&disk)
        .join("device/serial");
    match std::fs::read_to_string(&serial) {
        Ok(serial) => return Ok(format!("serial-{}", plain(&serial))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", serial.display())),
    }
    if let Some(number) = numbered_as(Path::new("/dev/disk/by-uuid"), &device)? {
        return Ok(format!("uuid-{}", plain(&number)));
    }
    let size = Path::new("/sys/class/block").join(&device).join("size");
    let sectors =
        std::fs::read_to_string(&size).map_err(|error| format!("{}: {error}", size.display()))?;
    Ok(format!("{BY_SIZE}{}", plain(&sectors)))
}

const BY_SIZE: &str = "size-";

/// Whether the reports in this folder may be of several cards of one size,
/// none of which gives a number.
pub fn shares_its_name(reports: &Path) -> bool {
    reports
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(BY_SIZE))
}

/// The number of the file system of `device`, as the system lists them in
/// `numbered`, a folder that is not there when no drive has any.
fn numbered_as(numbered: &Path, device: &str) -> Result<Option<String>, String> {
    let entries = match std::fs::read_dir(numbered) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", numbered.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", numbered.display()))?;
        let leads_to = std::fs::read_link(entry.path())
            .map_err(|error| format!("{}: {error}", entry.path().display()))?;
        if leads_to.file_name().and_then(|name| name.to_str()) == Some(device) {
            return Ok(Some(entry.file_name().to_string_lossy().into_owned()));
        }
    }
    Ok(None)
}

/// What a memory card says of itself: its model, and the month it was
/// made. `None` behind a reader that does not pass it on.
pub fn card_identity(root: &Path) -> Option<(String, String)> {
    let device = device_holding(root).ok()??;
    let said = Path::new("/sys/class/block")
        .join(disk_of(&device).ok()?)
        .join("device");
    let line = |name: &str| {
        std::fs::read_to_string(said.join(name))
            .ok()
            .map(|text| text.trim().to_string())
    };
    Some((line("name")?, line("date")?))
}

/// What reading a whole card gave.
#[derive(Debug)]
pub struct WholeRead {
    pub bytes: u64,
    /// The size of the card.
    pub total: u64,
    pub seconds: f64,
    /// What the reading program complained of: the parts it could not read.
    pub errors: String,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

/// Where the program that reads a device from end to end may be.
const DD: [&str; 2] = ["/usr/bin/dd", "/bin/dd"];

/// Reads the whole card that holds `root`, its empty room included, which
/// only the administrator may: the system asks for the password. Nothing is
/// written on the card. `progress` is told the bytes read and the size.
pub fn read_whole_card(
    root: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<WholeRead, NoReport> {
    let device = device_holding(root)
        .map_err(NoReport::Failed)?
        .ok_or(NoReport::NoDisk)?;
    let disk = disk_of(&device).map_err(NoReport::Failed)?;
    let size = Path::new("/sys/class/block").join(&disk).join("size");
    // The system counts in sectors of 512 bytes, whatever the card.
    let total = std::fs::read_to_string(&size)
        .map_err(|error| error.to_string())
        .and_then(|sectors| {
            sectors
                .trim()
                .parse::<u64>()
                .map_err(|error| error.to_string())
        })
        .map_err(|error| NoReport::Failed(format!("{}: {error}", size.display())))?
        * 512;
    let dd = DD
        .iter()
        .find(|path| Path::new(path).is_file())
        .ok_or_else(|| NoReport::Failed("dd: not found".to_string()))?;
    let mut command = Command::new("pkexec");
    // Read from the card itself, not from what the computer remembers of
    // it, and go on after a part that cannot be read.
    command.args([
        *dd,
        format!("if=/dev/{disk}").as_str(),
        "bs=4M",
        "iflag=direct",
        "conv=noerror",
        "status=none",
    ]);
    let (read, code) = read_output(command, total, cancel, progress)
        .map_err(|error| NoReport::Failed(format!("pkexec: {error}")))?;
    if refused(code) {
        return Err(NoReport::NotAllowed);
    }
    Ok(read)
}

/// Runs a program that writes what it reads, counts what it writes and
/// throws it away. Stopping closes its way out, which ends it: a program
/// run as administrator cannot be stopped otherwise.
fn read_output(
    mut command: Command,
    total: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<(WholeRead, Option<i32>)> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut written = child.stdout.take().expect("the output was asked for");
    let mut complaints = child.stderr.take().expect("the errors were asked for");
    // Read apart: a program that waits to complain would never finish.
    let complaining = std::thread::spawn(move || {
        let mut said = Vec::new();
        complaints.read_to_end(&mut said).map(|_| said)
    });
    let begun = Instant::now();
    let mut chunk = vec![0; 4 * 1024 * 1024];
    let (mut bytes, mut stopped) = (0, false);
    loop {
        if cancel.load(Ordering::Relaxed) {
            stopped = true;
            break;
        }
        let got = written.read(&mut chunk)?;
        if got == 0 {
            break;
        }
        bytes += got as u64;
        progress(bytes, total);
    }
    let seconds = begun.elapsed().as_secs_f64();
    drop(written);
    let status = child.wait()?;
    let said = complaining
        .join()
        .expect("the reading of errors does not panic")?;
    Ok((
        WholeRead {
            bytes,
            total,
            seconds,
            errors: String::from_utf8_lossy(&said).trim().to_string(),
            stopped,
        },
        status.code(),
    ))
}

/// Whether the disk service answered that what was asked about is not
/// there: no such device, or a drive that gives no health data.
fn not_there(error: &glib::Error) -> bool {
    matches!(
        error.kind::<gio::DBusError>(),
        Some(gio::DBusError::InvalidArgs | gio::DBusError::UnknownMethod)
    )
}

/// The health of the drive that holds `root`, or `None` when that drive
/// gives none: a network folder, a memory card, a disk behind a box that
/// does not pass the question on.
pub fn read(root: &Path) -> Result<Option<Health>, String> {
    let Some(device) = device_holding(root)? else {
        return Ok(None);
    };
    let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
        .map_err(|error| error.to_string())?;
    // Nothing is answered about a device the service does not know, or a
    // drive that gives no health data.
    let ask = |object: &str, method: &str, about: glib::Variant| {
        let answer = bus.call_sync(
            Some(SERVICE),
            object,
            PROPERTIES,
            method,
            Some(&about),
            None,
            gio::DBusCallFlags::NONE,
            PATIENCE,
            gio::Cancellable::NONE,
        );
        match answer {
            Ok(answer) => Ok(Some(answer)),
            Err(error) if not_there(&error) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    };
    let unexpected = |answer: &glib::Variant| format!("{SERVICE}: {answer}");

    let block = format!("/org/freedesktop/UDisks2/block_devices/{device}");
    let Some(drive) = ask(
        &block,
        "Get",
        ("org.freedesktop.UDisks2.Block", "Drive").to_variant(),
    )?
    else {
        return Ok(None);
    };
    let drive = drive
        .child_value(0)
        .as_variant()
        .and_then(|path| path.str().map(str::to_string))
        .ok_or_else(|| unexpected(&drive))?;

    let Some(said) = ask(
        &drive,
        "GetAll",
        ("org.freedesktop.UDisks2.Drive.Ata",).to_variant(),
    )?
    else {
        return Ok(None);
    };
    let said = glib::VariantDict::new(Some(&said.child_value(0)));
    fn value<T: glib::variant::FromVariant>(
        said: &glib::VariantDict,
        key: &str,
    ) -> Result<T, String> {
        said.lookup::<T>(key)
            .map_err(|error| format!("{key}: {error}"))?
            .ok_or_else(|| format!("{SERVICE}: {key} is missing"))
    }
    if !value::<bool>(&said, "SmartSupported")? || !value::<bool>(&said, "SmartEnabled")? {
        return Ok(None);
    }
    // Never read yet: the service has nothing to say so far.
    if value::<u64>(&said, "SmartUpdated")? == 0 {
        return Ok(None);
    }
    let kelvin = value::<f64>(&said, "SmartTemperature")?;
    Ok(Some(Health {
        failing: value(&said, "SmartFailing")?,
        bad_sectors: value(&said, "SmartNumBadSectors")?,
        failing_attributes: value(&said, "SmartNumAttributesFailing")?,
        failed_in_the_past: value(&said, "SmartNumAttributesFailedInThePast")?,
        // The service gives kelvins, and zero when the drive does not tell.
        temperature: (kelvin > 0.0).then_some(kelvin - 273.15),
        powered_on_hours: value::<u64>(&said, "SmartPowerOnSeconds")? / 3600,
        self_test: value(&said, "SmartSelftestStatus")?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "\
/dev/mapper/vg-root / ext4 rw,relatime 0 0
/dev/sda1 /run/media/me/Photos2026 btrfs rw 0 0
/dev/sdc1 /run/media/me/My\\040Disk exfat rw 0 0
/dev/mmcblk0p1 /run/media/me/B exfat ro 0 0
//nas/public /mnt/nas cifs rw 0 0
";

    #[test]
    fn the_device_of_a_folder_is_that_of_the_deepest_mount_above_it() {
        let device = |path: &str| device_of(MOUNTS, Path::new(path));
        assert_eq!(device("/run/media/me/Photos2026"), Some("sda1".to_string()));
        assert_eq!(
            device("/run/media/me/Photos2026/2026/2026-06"),
            Some("sda1".to_string())
        );
        assert_eq!(
            device("/run/media/me/My Disk/photos"),
            Some("sdc1".to_string())
        );
        assert_eq!(device("/run/media/me/B"), Some("mmcblk0p1".to_string()));
    }

    #[test]
    fn a_password_not_given_is_told_from_a_report_that_went_wrong() {
        assert!(refused(Some(126)));
        assert!(refused(Some(127)));
        // smartctl ran, whatever it has to say of the drive.
        assert!(!refused(Some(0)));
        assert!(!refused(Some(4)));
        assert!(!refused(None));
    }

    #[test]
    fn a_folder_that_is_not_on_a_plain_device_has_none() {
        let device = |path: &str| device_of(MOUNTS, Path::new(path));
        // A network folder, and the encrypted disk of the computer.
        assert_eq!(device("/mnt/nas/photos"), None);
        assert_eq!(device("/home/me/Pictures"), None);
        // Nor when the disk above it is a plain one.
        let mounts = "/dev/sda2 / ext4 rw 0 0\nnas:/photos /mnt/nas nfs rw 0 0\n";
        assert_eq!(device_of(mounts, Path::new("/mnt/nas/photos")), None);
    }

    #[test]
    fn what_a_program_writes_is_counted_to_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("card.img");
        std::fs::write(&file, vec![7; 300_000]).unwrap();
        let mut command = Command::new("dd");
        command.args([
            format!("if={}", file.display()).as_str(),
            "bs=4096",
            "status=none",
        ]);
        let mut told = Vec::new();

        let (read, code) = read_output(
            command,
            300_000,
            &AtomicBool::new(false),
            &mut |done, total| told.push((done, total)),
        )
        .unwrap();

        assert_eq!((read.bytes, read.stopped, code), (300_000, false, Some(0)));
        assert_eq!(read.errors, "");
        assert_eq!(told.last(), Some(&(300_000, 300_000)));
    }

    #[test]
    fn a_stopped_program_ends_and_is_told_stopped() {
        let mut command = Command::new("dd");
        // Without end, if nothing stopped it.
        command.args(["if=/dev/zero", "bs=4096", "status=none"]);

        let (read, _) = read_output(command, 0, &AtomicBool::new(true), &mut |_, _| {}).unwrap();

        assert!(read.stopped);
        assert_eq!(read.bytes, 0);
    }

    #[test]
    fn a_folder_used_as_a_card_goes_by_its_name() {
        // Under /proc nothing is on a device.
        assert_eq!(
            card_name(Path::new("/proc/My card!")).unwrap(),
            "folder-Mycard"
        );
    }

    #[test]
    fn a_card_without_a_number_shares_its_reports_with_those_of_its_size() {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("../../sda1", dir.path().join("AB12-CD34")).unwrap();
        assert_eq!(
            numbered_as(dir.path(), "sda1").unwrap().as_deref(),
            Some("AB12-CD34")
        );
        // As the card a camera formatted without any number.
        assert_eq!(numbered_as(dir.path(), "sdb1").unwrap(), None);
        assert_eq!(
            numbered_as(&dir.path().join("missing"), "sdb1").unwrap(),
            None
        );
        assert!(shares_its_name(Path::new("cards/size-493113344")));
        assert!(!shares_its_name(Path::new("cards/uuid-AB12-CD34")));
    }
}
