//! How fast a drive writes and reads. A temporary file is written on it, read
//! back from the drive itself, and deleted; nothing else is touched.

use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::folder_db::RANGEE_DIR;
use crate::platform::{available_space, drop_page_cache};
use crate::{Error, Result};

pub(crate) const FILE: &str = "speed-test.tmp";
/// The results of a drive, one to a line, beside its health reports.
const RESULTS: &str = "speeds.tsv";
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
    pub written: Rate,
    pub read: Rate,
}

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

/// Measures the working drive at `root`. `progress` is told how much of the
/// test is done, from 0 to 1, and whether it reads by now. `None` once
/// stopped. Whatever happens, the file written is deleted.
pub fn measure(
    root: &Path,
    limits: Limits,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, bool),
) -> Result<Option<Speed>> {
    let path = test_file(root);
    let free = available_space(root).map_err(Error::io(root))?;
    if free < limits.room {
        return Err(Error::DriveFull {
            needed: limits.room,
            available: free,
        });
    }
    let measured = write_then_read(&path, limits, cancel, progress).map_err(Error::io(&path));
    let deleted = match fs::remove_file(&path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::io(&path)(error)),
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

    let mut file = File::open(path)?;
    drop_page_cache(&file)?;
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
    Ok(Some(Speed { written, read }))
}

/// The first test of a drive, to compare the later ones with.
#[derive(Debug, Clone, PartialEq)]
pub struct First {
    /// When it was made, as a UTC timestamp.
    pub when: String,
    /// In bytes per second.
    pub written: f64,
    pub read: f64,
}

/// Keeps the result of a test in `dir`, where the reports of the drive are,
/// and returns the first one ever kept there, if it is not this one.
pub fn keep(dir: &Path, when: &str, speed: &Speed) -> Result<Option<First>> {
    let path = dir.join(RESULTS);
    let before = match fs::read_to_string(&path) {
        Ok(before) => before,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let first = before.lines().find_map(|line| {
        let mut fields = line.split('\t');
        Some(First {
            when: fields.next()?.to_string(),
            written: fields.next()?.parse().ok()?,
            read: fields.next()?.parse().ok()?,
        })
    });
    let (written, read) = (speed.written.per_second(), speed.read.per_second());
    fs::create_dir_all(dir).map_err(Error::io(dir))?;
    fs::write(&path, format!("{before}{when}\t{written:.0}\t{read:.0}\n"))
        .map_err(Error::io(&path))?;
    Ok(first)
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
            (speed.written.bytes, speed.read.bytes),
            (10_000_000, 10_000_000)
        );
        assert!(speed.written.seconds > 0.0 && speed.read.seconds > 0.0);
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
        assert_eq!(speed.written.bytes, CHUNKS_KEPT * CHUNK as u64);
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
        let at = |written: u64, read: u64| Speed {
            written: Rate {
                bytes: written,
                seconds: 1.0,
            },
            read: Rate {
                bytes: read,
                seconds: 1.0,
            },
        };
        assert_eq!(keep(&reports, "one", &at(100, 120)).unwrap(), None);
        let first = keep(&reports, "two", &at(90, 50)).unwrap().unwrap();
        assert_eq!((first.when.as_str(), first.read), ("one", 120.0));
        assert_eq!(
            keep(&reports, "three", &at(1, 1)).unwrap().unwrap().when,
            "one"
        );
        assert!(!is_much_slower(at(90, 50).written, first.written));
        assert!(is_much_slower(at(90, 50).read, first.read));
        // The window lists reports only.
        assert!(crate::reports::list(&reports).unwrap().is_empty());
    }
}
