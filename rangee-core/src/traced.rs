//! Where a copy of a photo found somewhere comes from: which photo of the
//! drive it is, and where that copy was shared, by the code it bears.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::heif::Pixels;
use crate::hidden::{FoundCopy, Likeness};
use crate::library_db::Library;
use crate::marks::Marks;
use crate::publish::Published;
use crate::thumbs::picture_within;
use crate::{Error, Result};

/// How large photos are read to see which one a copy looks like, then to
/// look closely at one.
const SMALL: u32 = 256;
const CLOSE: u32 = 1024;
/// How many of the photos the copy looks most like are looked at closely.
const CLOSEST: usize = 12;
/// How large the found copy is read.
const COPY: u32 = 2048;
/// Photos read at once, for a hard disk and the memory to follow.
const MOST_THREADS: usize = 8;

/// The photo a copy was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traced {
    /// The folder of the album, by its place on the drive.
    pub folder: String,
    pub stem: String,
    /// Where this very copy was shared, when its code tells.
    pub copy: Option<Published>,
    /// Everywhere the photo was shared.
    pub shared: Vec<Published>,
}

/// What came of looking for the photo of a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    pub found: Option<Traced>,
    /// How many shared photos the copy was compared with, and how many more
    /// could not be read.
    pub compared: usize,
    pub unread: usize,
}

/// The shared photos of a library, each with all the places it is in.
fn shared_photos(root: &Path) -> Result<Vec<Traced>> {
    let mut photos: Vec<Traced> = Vec::new();
    for (folder, stem, published) in Library::open_to_look(root)?.published()? {
        match photos.last_mut() {
            Some(last) if last.folder == folder && last.stem == stem => last.shared.push(published),
            _ => photos.push(Traced {
                folder,
                stem,
                copy: None,
                shared: vec![published],
            }),
        }
    }
    Ok(photos)
}

impl Traced {
    fn bearing(mut self, code: &str) -> Option<Traced> {
        let has = |place: &&Published| place.code.as_deref() == Some(code);
        self.copy = Some(self.shared.iter().find(has)?.clone());
        Some(self)
    }
}

/// The photo shared with a code, as someone reads it on a copy.
pub fn by_code(root: &Path, typed: &str) -> Result<Option<Traced>> {
    let code: String = typed
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect();
    let mut photos = shared_photos(root)?.into_iter();
    Ok(photos.find_map(|photo| photo.bearing(&code)))
}

/// Does the same work on each, several at once, until it is stopped.
fn at_once<T: Sync, R: Send>(
    all: &[T],
    stop: &AtomicBool,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<(usize, R)> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(MOST_THREADS).min(all.len()) {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(one) = all.get(at) else {
                        break;
                    };
                    let result = work(one);
                    done.lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .push((at, result));
                }
            });
        }
    });
    done.into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Looks among the shared photos for the one a picture file is a copy of.
/// `None` when it was stopped.
pub fn by_picture(root: &Path, file: &Path, stop: &AtomicBool) -> Result<Option<Search>> {
    let picture = picture_within(file, COPY)?.ok_or_else(|| Error::Picture {
        path: file.to_path_buf(),
        reason: "it holds no picture".to_string(),
    })?;
    let copy = FoundCopy::new(&picture);
    let mut photos = shared_photos(root)?;
    let read = |photo: &Traced, edge: u32| -> Result<Option<Pixels>> {
        Marks::picture_to_try(&root.join(&photo.folder), &photo.stem, edge)
    };
    let seen: Vec<(usize, Option<Likeness>)> = at_once(&photos, stop, |photo| {
        // What cannot be read is counted, and told with the answer.
        let small = read(photo, SMALL).ok().flatten()?;
        copy.likeness(&small)
    });
    let mut alike: Vec<(usize, Likeness)> = seen
        .iter()
        .filter_map(|(at, likeness)| Some((*at, (*likeness)?)))
        .collect();
    let compared = alike.len();
    let unread = seen.len() - compared;
    alike.sort_by(|a, b| b.1.score().total_cmp(&a.1.score()));
    alike.truncate(CLOSEST);
    let told = at_once(&alike, stop, |(at, likeness)| {
        let photo = &photos[*at];
        let close = read(photo, CLOSE).ok().flatten()?;
        let codes: Vec<String> = photo
            .shared
            .iter()
            .filter_map(|place| place.code.clone())
            .collect();
        Some(copy.compare(&close, *likeness, &codes))
    });
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    // Photos taken one after the other are the same to look at: the code
    // tells which one it is, and failing that the likeness.
    let best = told
        .into_iter()
        .filter_map(|(rank, told)| Some((rank, told.filter(|told| told.same)?.code)))
        .min_by_key(|(rank, code)| (code.is_none(), *rank));
    let found = best.map(|(rank, code)| {
        let photo = photos.swap_remove(alike[rank].0);
        match code {
            Some(code) => photo.clone().bearing(&code).unwrap_or(photo),
            None => photo,
        }
    });
    Ok(Some(Search {
        found,
        compared,
        unread,
    }))
}
