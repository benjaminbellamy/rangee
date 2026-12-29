//! The albums waiting for rangée to work something out of their photos,
//! kept at the root of the drive: which jobs were asked for each, in which
//! order the albums are taken, and which are paused. It is on the drive so
//! that quitting, or unplugging it, loses nothing of what was asked.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

const FILE_NAME: &str = "QUEUE";
const WAITING: &str = "waiting";
const PAUSED: &str = "paused";

/// Something rangée works out of the photos of an album.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Job {
    /// Sharpness, exposure and contrast with the stars they give, and
    /// which photos look alike: one measurement gives both.
    Measure,
    /// Whose faces show.
    People,
    /// The text written on them.
    Text,
    /// A caption and keywords, written by a model.
    Describe,
    /// The fields of Wikimedia Commons, proposed by a model, for the albums
    /// that are for it.
    Commons,
}

impl Job {
    /// Every job, in the order they are done for an album: the quick ones
    /// first, and describing after the look-alikes it leans on.
    pub const ALL: [Job; 5] = [
        Job::Measure,
        Job::People,
        Job::Text,
        Job::Describe,
        Job::Commons,
    ];
    /// Those any album may be asked for, in the same order.
    pub const OF_ANY_ALBUM: [Job; 4] = [Job::Measure, Job::People, Job::Text, Job::Describe];

    pub fn as_str(self) -> &'static str {
        match self {
            Job::Measure => "measure",
            Job::People => "people",
            Job::Text => "text",
            Job::Describe => "describe",
            Job::Commons => "commons",
        }
    }

    pub fn parse(text: &str) -> Option<Job> {
        Job::ALL.into_iter().find(|job| job.as_str() == text)
    }
}

/// An album that waits, and what for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Where the album is on the drive, from its root, with `/`.
    pub album: String,
    /// The jobs still to do, in the order of [`Job::ALL`]; never empty.
    pub jobs: Vec<Job>,
    pub paused: bool,
}

/// The albums that wait, the first to be taken first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Queue {
    albums: Vec<Waiting>,
}

impl Queue {
    pub fn albums(&self) -> &[Waiting] {
        &self.albums
    }

    /// Asks for jobs on an album: added to those it already waits for, or
    /// the album takes its place at the end. Describing asks for measuring
    /// too: one description goes to all the photos that look alike.
    pub fn ask(&mut self, album: &str, jobs: &[Job]) {
        let wanted = |job: &Job| {
            jobs.contains(job) || (*job == Job::Measure && jobs.contains(&Job::Describe))
        };
        match self
            .albums
            .iter_mut()
            .find(|waiting| waiting.album == album)
        {
            Some(waiting) => {
                waiting.jobs = Job::ALL
                    .into_iter()
                    .filter(|job| waiting.jobs.contains(job) || wanted(job))
                    .collect();
            }
            None => {
                let jobs: Vec<Job> = Job::ALL.into_iter().filter(wanted).collect();
                if !jobs.is_empty() {
                    self.albums.push(Waiting {
                        album: album.to_string(),
                        jobs,
                        paused: false,
                    });
                }
            }
        }
    }

    /// The album to work on and its job to do, among those that `can` be
    /// done for now: the first that is not paused, and the first of its jobs.
    pub fn next(&self, can: impl Fn(Job) -> bool) -> Option<(&str, Job)> {
        self.albums
            .iter()
            .filter(|waiting| !waiting.paused)
            .find_map(|waiting| {
                let job = waiting.jobs.iter().find(|job| can(**job))?;
                Some((waiting.album.as_str(), *job))
            })
    }

    /// A job of an album is done: the album leaves once none is left.
    pub fn done(&mut self, album: &str, job: Job) {
        if let Some(waiting) = self
            .albums
            .iter_mut()
            .find(|waiting| waiting.album == album)
        {
            waiting.jobs.retain(|left| *left != job);
        }
        self.albums.retain(|waiting| !waiting.jobs.is_empty());
    }

    /// Takes an album out, whatever it waited for.
    pub fn remove(&mut self, album: &str) {
        self.albums.retain(|waiting| waiting.album != album);
    }

    pub fn set_paused(&mut self, album: &str, paused: bool) {
        if let Some(waiting) = self
            .albums
            .iter_mut()
            .find(|waiting| waiting.album == album)
        {
            waiting.paused = paused;
        }
    }

    /// Moves an album to the place `index` among the albums that wait, 0
    /// being the first; past the end is the end.
    pub fn move_to(&mut self, album: &str, index: usize) {
        if let Some(from) = self
            .albums
            .iter()
            .position(|waiting| waiting.album == album)
        {
            let moved = self.albums.remove(from);
            self.albums.insert(index.min(self.albums.len()), moved);
        }
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The queue of the drive; empty when it never had one.
pub fn read(root: &Path) -> Result<Queue> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Queue::default()),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let bad = |line: &str| Error::BadValue {
        path: path.clone(),
        value: line.to_string(),
    };
    let albums = text
        .lines()
        .map(|line| {
            // The album comes last: it is the one that may hold spaces.
            let mut parts = line.splitn(3, ' ');
            let (Some(state), Some(jobs), Some(album)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(bad(line));
            };
            let paused = match state {
                WAITING => false,
                PAUSED => true,
                _ => return Err(bad(line)),
            };
            let jobs = jobs
                .split(',')
                .map(Job::parse)
                .collect::<Option<Vec<Job>>>()
                .filter(|jobs| !jobs.is_empty())
                .ok_or_else(|| bad(line))?;
            Ok(Waiting {
                album: album.to_string(),
                jobs,
                paused,
            })
        })
        .collect::<Result<Vec<Waiting>>>()?;
    Ok(Queue { albums })
}

/// Writes the queue on the drive, in place of the one it had.
pub fn write(root: &Path, queue: &Queue) -> Result<()> {
    let text: String = queue
        .albums
        .iter()
        .map(|waiting| {
            let jobs: Vec<&str> = waiting.jobs.iter().map(|job| job.as_str()).collect();
            format!(
                "{} {} {}\n",
                if waiting.paused { PAUSED } else { WAITING },
                jobs.join(","),
                waiting.album
            )
        })
        .collect();
    write_atomically(&file(root), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOUR: &str = "2026/2026-08 On tour";
    const HOME: &str = "2026/2026-09 Home";
    const DAY: &str = "2026/2026-10/2026-10-03";

    fn order(queue: &Queue) -> Vec<&str> {
        queue
            .albums()
            .iter()
            .map(|waiting| waiting.album.as_str())
            .collect()
    }

    #[test]
    fn a_job_that_cannot_be_done_now_waits_and_lets_the_others_pass() {
        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Describe]);
        queue.ask(HOME, &[Job::Commons]);
        let no_model = |job| !matches!(job, Job::Describe | Job::Commons);
        assert_eq!(queue.next(no_model), Some((TOUR, Job::Measure)));
        queue.done(TOUR, Job::Measure);
        assert_eq!(queue.next(no_model), None);
        // Both are still there for when it can.
        assert_eq!(queue.next(|_| true), Some((TOUR, Job::Describe)));
        assert_eq!(queue.albums().len(), 2);
    }

    #[test]
    fn albums_are_taken_in_the_order_they_were_asked_and_job_by_job() {
        let mut queue = Queue::default();
        assert_eq!(queue.next(|_| true), None);
        queue.ask(TOUR, &[Job::People, Job::Measure]);
        queue.ask(HOME, &[Job::Measure]);
        // Whatever the order they were asked in, the quick job comes first.
        assert_eq!(queue.next(|_| true), Some((TOUR, Job::Measure)));
        queue.done(TOUR, Job::Measure);
        assert_eq!(queue.next(|_| true), Some((TOUR, Job::People)));
        queue.done(TOUR, Job::People);
        assert_eq!(queue.next(|_| true), Some((HOME, Job::Measure)));
        queue.done(HOME, Job::Measure);
        assert_eq!(queue.next(|_| true), None);
        assert!(queue.albums().is_empty());
    }

    #[test]
    fn text_is_read_after_the_people_and_before_describing() {
        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Describe, Job::Text, Job::People]);
        assert_eq!(queue.albums()[0].jobs, Job::OF_ANY_ALBUM);
        assert_eq!(Job::parse("text"), Some(Job::Text));
    }

    #[test]
    fn describing_asks_for_measuring_too() {
        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Describe]);
        assert_eq!(queue.albums()[0].jobs, [Job::Measure, Job::Describe]);
    }

    #[test]
    fn the_fields_of_commons_come_last_and_ask_for_nothing_else() {
        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Commons]);
        assert_eq!(queue.albums()[0].jobs, [Job::Commons]);
        queue.ask(TOUR, &[Job::Describe]);
        assert_eq!(
            queue.albums()[0].jobs,
            [Job::Measure, Job::Describe, Job::Commons]
        );
    }

    #[test]
    fn asking_again_adds_to_what_an_album_waits_for_and_keeps_its_place() {
        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Measure]);
        queue.ask(HOME, &[Job::Measure]);
        queue.ask(TOUR, &[Job::People, Job::Measure]);
        assert_eq!(order(&queue), [TOUR, HOME]);
        assert_eq!(queue.albums()[0].jobs, [Job::Measure, Job::People]);
        // Asking for nothing adds no album.
        queue.ask(DAY, &[]);
        assert_eq!(order(&queue), [TOUR, HOME]);
    }

    #[test]
    fn a_paused_album_is_passed_over_and_an_album_can_be_moved_or_taken_out() {
        let mut queue = Queue::default();
        for album in [TOUR, HOME, DAY] {
            queue.ask(album, &[Job::Measure]);
        }
        queue.set_paused(TOUR, true);
        assert_eq!(queue.next(|_| true), Some((HOME, Job::Measure)));
        queue.move_to(DAY, 0);
        assert_eq!(order(&queue), [DAY, TOUR, HOME]);
        assert_eq!(queue.next(|_| true), Some((DAY, Job::Measure)));
        queue.move_to(DAY, 9);
        assert_eq!(order(&queue), [TOUR, HOME, DAY]);
        queue.remove(HOME);
        assert_eq!(order(&queue), [TOUR, DAY]);
        queue.set_paused(TOUR, false);
        assert_eq!(queue.next(|_| true), Some((TOUR, Job::Measure)));
    }

    #[test]
    fn the_queue_is_found_again_on_the_drive_as_it_was_left() {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        assert_eq!(read(drive.path()).unwrap(), Queue::default());

        let mut queue = Queue::default();
        queue.ask(TOUR, &[Job::Describe, Job::Measure]);
        queue.ask(DAY, &[Job::People]);
        queue.set_paused(TOUR, true);
        write(drive.path(), &queue).unwrap();
        assert_eq!(
            fs::read_to_string(file(drive.path())).unwrap(),
            "paused measure,describe 2026/2026-08 On tour\n\
             waiting people 2026/2026-10/2026-10-03\n"
        );
        assert_eq!(read(drive.path()).unwrap(), queue);
    }

    #[test]
    fn a_queue_that_cannot_be_understood_is_refused() {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        for text in [
            "something\n",
            "sleeping measure 2026/Tour\n",
            "waiting measure,dancing 2026/Tour\n",
            "waiting  2026/Tour\n",
        ] {
            fs::write(file(drive.path()), text).unwrap();
            assert!(
                matches!(read(drive.path()), Err(Error::BadValue { .. })),
                "{text}"
            );
        }
    }
}
