//! How fast a drive writes and reads. A temporary file is written on it, read
//! back from the drive itself, and deleted; nothing else is touched.

use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::folder_db::RANGEE_DIR;
use crate::lock;
use crate::platform::{available_space, open_from_drive};
use crate::reports::list_folder;
use crate::{Error, Result};

pub(crate) const FILE: &str = "speed-test.tmp";
/// The results of a drive, one to a line, beside its health reports.
const RESULTS: &str = "speeds.tsv";
/// What stands there for the writing speed of a test that only read.
const NOT_MEASURED: &str = "-";
/// How much is written or read at once.
const CHUNK: usize = 4 * 1024 * 1024;
/// How many of those are written before the drive is asked to have them for
/// good: until then they may wait in memory, that takes them far faster.
const CHUNKS_KEPT: u64 = 8;
/// A file older than that is no test that runs: the computer stopped in the
/// middle of one.
const LEFT_OVER: Duration = Duration::from_secs(600);
/// How many times slower than the first test is worth telling.
const MUCH_SLOWER: f64 = 2.0;

/// How far a test goes.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The most bytes written.
    pub bytes: u64,
    /// The longest the writing lasts, and the reading.
    pub time: Duration,
    /// The free space without which nothing is written.
    pub room: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            bytes: 1_000_000_000,
            time: Duration::from_secs(15),
            room: 5_000_000_000,
        }
    }
}

/// So many bytes in so many seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rate {
    pub bytes: u64,
    pub seconds: f64,
}

impl Rate {
    pub fn per_second(self) -> f64 {
        self.bytes as f64 / self.seconds.max(f64::MIN_POSITIVE)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Speed {
    /// `None` when nothing was written.
    pub written: Option<Rate>,
    pub read: Rate,
}

/// How far a test that writes on a memory card goes: many are nearly full.
pub const ON_A_CARD: Limits = Limits {
    bytes: 1_000_000_000,
    time: Duration::from_secs(15),
    room: 1_500_000_000,
};

fn test_file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE)
}

/// Deletes the file of a test the computer stopped in the middle of. Returns
/// whether there was one.
pub fn remove_leftover(root: &Path) -> Result<bool> {
    let path = test_file(root);
    let written = match fs::metadata(&path).and_then(|file| file.modified()) {
        Ok(written) => written,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let age = SystemTime::now().duration_since(written);
    if age.is_ok_and(|age| age < LEFT_OVER) {
        return Ok(false);
    }
    fs::remove_file(&path).map_err(Error::io(&path))?;
    Ok(true)
}

/// Where a card is written to: outside the folders the camera made.
fn card_test_file(card: &Path) -> PathBuf {
    card.join(format!("rangee-{FILE}"))
}

/// Measures the working drive at `root`. `progress` is told how much of the
/// test is done, from 0 to 1, and whether it reads by now. `None` once
/// stopped. Whatever happens, the file written is deleted.
pub fn measure(
    root: &Path,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, bool),
) -> Result<Option<Speed>> {
    lock::refuse(root)?;
    measure_with(&test_file(root), root, limits, cancel, progress)
}

/// As [`measure`], on the memory card at `card`: this writes on it.
pub fn measure_card(
    card: &Path,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, bool),
) -> Result<Option<Speed>> {
    measure_with(&card_test_file(card), card, limits, cancel, progress)
}

fn measure_with(
    path: &Path,
    root: &Path,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, bool),
) -> Result<Option<Speed>> {
    let free = available_space(root).map_err(Error::io(root))?;
    if free < limits.room {
        return Err(Error::DriveFull {
            needed: limits.room,
            available: free,
        });
    }
    let measured = write_then_read(path, limits, cancel, progress).map_err(Error::io(path));
    let deleted = match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::io(path)(error)),
        _ => Ok(()),
    };
    let measured = measured?;
    deleted?;
    Ok(measured)
}

fn write_then_read(
    path: &Path,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, bool),
) -> std::io::Result<Option<Speed>> {
    // What a drive or its file system could press together would go faster
    // than photos do.
    let mut chunk = vec![0; CHUNK];
    getrandom::fill(&mut chunk).map_err(|error| std::io::Error::other(error.to_string()))?;
    let done = |rate: Rate, of: u64| {
        let time = rate.seconds / limits.time.as_secs_f64();
        (rate.bytes as f64 / of as f64).max(time).min(1.0) / 2.0
    };

    let mut file = File::create(path)?;
    let mut written = Rate::default();
    let begun = Instant::now();
    // Once at least, however slow the drive is.
    loop {
        for _ in 0..CHUNKS_KEPT {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let left = (limits.bytes - written.bytes).min(CHUNK as u64);
            file.write_all(&chunk[..left as usize])?;
            written.bytes += left;
        }
        file.sync_data()?;
        written.seconds = begun.elapsed().as_secs_f64();
        progress(done(written, limits.bytes), false);
        if written.bytes >= limits.bytes || begun.elapsed() >= limits.time {
            break;
        }
    }
    file.sync_all()?;
    written.seconds = begun.elapsed().as_secs_f64();
    drop(file);

    let mut file = open_from_drive(path)?;
    let mut read = Rate::default();
    let begun = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let got = file.read(&mut chunk)?;
        if got == 0 {
            break;
        }
        read.bytes += got as u64;
        read.seconds = begun.elapsed().as_secs_f64();
        progress(0.5 + done(read, written.bytes), true);
        if begun.elapsed() >= limits.time {
            break;
        }
    }
    Ok(Some(Speed {
        written: Some(written),
        read,
    }))
}

/// Measures how fast the photos of the memory card at `card` are read, for
/// `time` at most. Nothing is written on it. `None` once stopped.
pub fn read_card(
    card: &Path,
    time: Duration,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64),
) -> Result<Option<Speed>> {
    let mut files = Vec::new();
    let mut folders = vec![card.join("DCIM")];
    while let Some(folder) = folders.pop() {
        list_folder(&folder, &mut folders, &mut files).map_err(Error::io(&folder))?;
    }
    // The biggest first: opening many small files would be measured instead.
    files.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    let total: u64 = files.iter().map(|(_, size)| size).sum();
    if total == 0 {
        return Err(Error::NothingToRead(card.to_path_buf()));
    }
    let mut chunk = vec![0; CHUNK];
    let mut read = Rate::default();
    let begun = Instant::now();
    for (path, _) in &files {
        let mut file = open_from_drive(path).map_err(Error::io(path))?;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let got = file.read(&mut chunk).map_err(Error::io(path))?;
            if got == 0 {
                break;
            }
            read.bytes += got as u64;
            read.seconds = begun.elapsed().as_secs_f64();
            let spent = read.seconds / time.as_secs_f64();
            progress((read.bytes as f64 / total as f64).max(spent).min(1.0));
            if begun.elapsed() >= time {
                return Ok(Some(Speed {
                    written: None,
                    read,
                }));
            }
        }
    }
    Ok(Some(Speed {
        written: None,
        read,
    }))
}

/// The first time a speed was measured, to compare the later ones with.
#[derive(Debug, Clone, PartialEq)]
pub struct First {
    /// When it was, as a UTC timestamp.
    pub when: String,
    /// In bytes per second.
    pub speed: f64,
}

/// The first writing speed and the first reading speed kept of a drive.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Firsts {
    pub written: Option<First>,
    pub read: Option<First>,
}

/// Keeps the result of a test in `dir`, where the reports of the drive are,
/// and returns the first ones that were there before it.
pub fn keep(dir: &Path, when: &str, speed: &Speed) -> Result<Firsts> {
    let path = dir.join(RESULTS);
    let before = match fs::read_to_string(&path) {
        Ok(before) => before,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let first = |column: usize| {
        before.lines().find_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            Some(First {
                when: fields[0].to_string(),
                speed: fields.get(column)?.parse().ok()?,
            })
        })
    };
    let firsts = Firsts {
        written: first(1),
        read: first(2),
    };
    let written = match speed.written {
        Some(written) => format!("{:.0}", written.per_second()),
        None => NOT_MEASURED.to_string(),
    };
    let read = speed.read.per_second();
    fs::create_dir_all(dir).map_err(Error::io(dir))?;
    fs::write(&path, format!("{before}{when}\t{written}\t{read:.0}\n"))
        .map_err(Error::io(&path))?;
    Ok(firsts)
}

/// Whether a speed fell so much since the first test that it is worth
/// telling: tests of one drive differ a little each time.
pub fn is_much_slower(now: Rate, first: f64) -> bool {
    now.per_second() * MUCH_SLOWER < first
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(RANGEE_DIR)).unwrap();
        dir
    }

    fn small() -> Limits {
        Limits {
            bytes: 10_000_000,
            time: Duration::from_secs(15),
            room: 0,
        }
    }

    fn holds(root: &Path) -> usize {
        fs::read_dir(root.join(RANGEE_DIR)).unwrap().count()
    }

    #[test]
    fn a_drive_is_written_to_then_read_and_nothing_stays_on_it() {
        let dir = drive();
        let mut told = Vec::new();
        let speed = measure(
            dir.path(),
            small(),
            &AtomicBool::new(false),
            &mut |done, reads| told.push((done, reads)),
        );
        let speed = speed.unwrap().unwrap();
        assert_eq!(
            (speed.written.unwrap().bytes, speed.read.bytes),
            (10_000_000, 10_000_000)
        );
        assert!(speed.written.unwrap().seconds > 0.0 && speed.read.seconds > 0.0);
        assert!(told.is_sorted_by(|one, next| one.0 <= next.0));
        assert_eq!(told.first().unwrap(), &(0.5, false));
        assert_eq!(told.last().unwrap(), &(1.0, true));
        assert_eq!(holds(dir.path()), 0);
    }

    #[test]
    fn a_slow_drive_is_measured_on_what_it_wrote_in_time() {
        let dir = drive();
        let limits = Limits {
            bytes: 100_000_000,
            time: Duration::from_nanos(1),
            room: 0,
        };
        let speed = measure(dir.path(), limits, &AtomicBool::new(false), &mut |_, _| {});
        let speed = speed.unwrap().unwrap();
        assert_eq!(speed.written.unwrap().bytes, CHUNKS_KEPT * CHUNK as u64);
        assert!(speed.read.bytes > 0 && speed.read.bytes <= CHUNK as u64);
        assert_eq!(holds(dir.path()), 0);
    }

    #[test]
    fn a_stopped_test_and_a_full_drive_leave_nothing() {
        let dir = drive();
        let cancel = AtomicBool::new(false);
        // Stopped while it reads, once the file is whole.
        let stopped = measure(dir.path(), small(), &cancel, &mut |_, reads| {
            assert!(!reads);
            cancel.store(true, Ordering::Relaxed);
        });
        assert_eq!(stopped.unwrap(), None);
        assert_eq!(holds(dir.path()), 0);

        let limits = Limits {
            room: u64::MAX,
            ..small()
        };
        let full = measure(dir.path(), limits, &AtomicBool::new(false), &mut |_, _| {
            panic!("nothing is to be written")
        });
        assert!(matches!(full, Err(Error::DriveFull { .. })));
        assert_eq!(holds(dir.path()), 0);
    }

    #[test]
    fn what_a_test_cut_short_left_is_deleted_but_not_what_one_that_runs_writes() {
        let dir = drive();
        assert!(!remove_leftover(dir.path()).unwrap());
        let path = test_file(dir.path());
        let file = File::create(&path).unwrap();
        assert!(!remove_leftover(dir.path()).unwrap());
        assert!(path.exists());
        file.set_modified(SystemTime::now() - Duration::from_secs(3600))
            .unwrap();
        assert!(remove_leftover(dir.path()).unwrap());
        assert!(!path.exists());
    }

    #[test]
    fn a_result_is_compared_with_the_first_one() {
        let dir = tempfile::tempdir().unwrap();
        let reports = dir.path().join("health-reports");
        let rate = |bytes| Rate {
            bytes,
            seconds: 1.0,
        };
        let at = |written: Option<u64>, read| Speed {
            written: written.map(rate),
            read: rate(read),
        };
        // The first test of a card only reads.
        let firsts = keep(&reports, "one", &at(None, 120)).unwrap();
        assert_eq!(firsts, Firsts::default());
        let firsts = keep(&reports, "two", &at(Some(90), 50)).unwrap();
        assert_eq!(firsts.written, None);
        let read = firsts.read.unwrap();
        assert_eq!((read.when.as_str(), read.speed), ("one", 120.0));
        let firsts = keep(&reports, "three", &at(Some(1), 1)).unwrap();
        assert_eq!(firsts.read.unwrap().when, "one");
        assert_eq!(firsts.written.unwrap().when, "two");
        assert!(!is_much_slower(rate(90), 100.0));
        assert!(is_much_slower(rate(50), 120.0));
        // The window lists reports only.
        assert!(crate::reports::list(&reports).unwrap().is_empty());
    }

    #[test]
    fn a_card_is_only_read_unless_writing_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let never = AtomicBool::new(false);
        let time = Duration::from_secs(15);
        fs::create_dir_all(dir.path().join("DCIM/100_FUJI")).unwrap();
        assert!(matches!(
            read_card(dir.path(), time, &never, &mut |_| {}),
            Err(Error::NothingToRead(_))
        ));
        let photo = dir.path().join("DCIM/100_FUJI/DSCF0001.RAF");
        fs::write(&photo, vec![1; 5_000_000]).unwrap();
        fs::write(dir.path().join("DCIM/DSCF0002.JPG"), vec![2; 1_000]).unwrap();
        fs::write(dir.path().join("notes.txt"), vec![3; 1_000]).unwrap();
        // A card with its lock switch on is no trouble.
        #[cfg(unix)]
        let writable = |writable| {
            use std::os::unix::fs::PermissionsExt;
            let mode = if writable { 0o755 } else { 0o555 };
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
        };
        #[cfg(unix)]
        writable(false);
        let mut told = Vec::new();
        let speed = read_card(dir.path(), time, &never, &mut |done| told.push(done));
        #[cfg(unix)]
        writable(true);
        let speed = speed.unwrap().unwrap();
        assert_eq!((speed.written, speed.read.bytes), (None, 5_001_000));
        assert_eq!(told.last(), Some(&1.0));
        let stopped = read_card(dir.path(), time, &AtomicBool::new(true), &mut |_| {});
        assert_eq!(stopped.unwrap(), None);

        let there = |root: &Path| fs::read_dir(root).unwrap().count();
        assert_eq!(there(dir.path()), 2);
        let speed = measure_card(dir.path(), small(), &never, &mut |_, _| {
            assert_eq!(there(dir.path()), 3);
        });
        assert_eq!(speed.unwrap().unwrap().written.unwrap().bytes, 10_000_000);
        assert_eq!(there(dir.path()), 2);
        assert_eq!(fs::read(&photo).unwrap(), vec![1; 5_000_000]);
    }
}
