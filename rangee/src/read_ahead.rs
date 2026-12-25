//! Reads the photos of the viewer, and those beside the one shown while it
//! is looked at: a large photo takes a second or more, which going from one
//! to the next would otherwise wait for.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use async_channel::Sender;
use gtk::gdk;

use crate::message::{Message, post};
use crate::tasks;

/// The photos worth keeping, and those of them read so far. Only these are
/// kept: a photo of 40 megapixels takes over 100 MB.
struct Kept<T> {
    wanted: Vec<PathBuf>,
    read: Vec<(PathBuf, T)>,
}

type Shared<T> = Arc<Mutex<Kept<T>>>;

/// What the reading thread is asked for.
struct Wish {
    /// The photo to show, unless it was read already.
    shown: Option<PathBuf>,
    /// The photos beside it, read once it is.
    beside: Vec<PathBuf>,
}

pub struct ReadAhead<T = gdk::Texture> {
    kept: Shared<T>,
    wishes: mpsc::Sender<Wish>,
}

/// A thread that crashed while holding the photos left them whole.
fn locked<T>(kept: &Shared<T>) -> MutexGuard<'_, Kept<T>> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ReadAhead {
    /// Starts the one thread that reads the photos. Those to show that were
    /// not read ahead come as [`Message::PhotoLoaded`].
    pub fn start(sender: Sender<Message>) -> ReadAhead {
        let (ahead, asked) = ReadAhead::new();
        let kept = ahead.kept.clone();
        thread::spawn(move || {
            work(
                &asked,
                &kept,
                |path| tasks::decoded(path, None),
                |path, result| post(&sender, Message::PhotoLoaded { path, result }),
            );
        });
        ahead
    }
}

impl<T: Clone> ReadAhead<T> {
    fn new() -> (ReadAhead<T>, mpsc::Receiver<Wish>) {
        let (wishes, asked) = mpsc::channel();
        let kept = Arc::new(Mutex::new(Kept {
            wanted: Vec::new(),
            read: Vec::new(),
        }));
        (ReadAhead { kept, wishes }, asked)
    }

    /// The photo to show, when it was read ahead; otherwise it is read now.
    /// Those `beside` it are read next. A file that `may_change`, as an
    /// exported copy does, is read each time.
    pub fn show(&self, path: &Path, may_change: bool, beside: Vec<PathBuf>) -> Option<T> {
        let mut kept = locked(&self.kept);
        kept.wanted.clone_from(&beside);
        if !may_change {
            kept.wanted.push(path.to_path_buf());
        }
        let Kept { wanted, read } = &mut *kept;
        read.retain(|(path, _)| wanted.contains(path));
        let ready = read
            .iter()
            .find(|(known, _)| known == path)
            .map(|(_, photo)| photo.clone());
        let wish = Wish {
            shown: ready.is_none().then(|| path.to_path_buf()),
            beside,
        };
        self.wishes
            .send(wish)
            .expect("the reading thread lives as long as the window");
        ready
    }

    /// Lets go of every photo read.
    pub fn forget(&self) {
        let mut kept = locked(&self.kept);
        kept.wanted.clear();
        kept.read.clear();
    }
}

/// Reads what is asked for until the window is gone. Only the last wish
/// counts: the photos passed over by quick keys are not read.
fn work<T: Clone>(
    asked: &mpsc::Receiver<Wish>,
    kept: &Shared<T>,
    read: impl Fn(&Path) -> Result<T, String>,
    told: impl Fn(PathBuf, Result<T, String>),
) {
    let known = |path: &Path| {
        let kept = locked(kept);
        let photo = kept.read.iter().find(|(known, _)| known == path);
        photo.map(|(_, photo)| photo.clone())
    };
    let keep = |path: &Path, photo: &T| {
        let mut kept = locked(kept);
        if kept.wanted.iter().any(|wanted| wanted == path) {
            kept.read.push((path.to_path_buf(), photo.clone()));
        }
    };
    let mut next = asked.recv().ok();
    while let Some(first) = next.take() {
        let wish = asked.try_iter().last().unwrap_or(first);
        if let Some(path) = wish.shown {
            // It may have been read ahead since it was asked for.
            let result = known(&path).map_or_else(
                || {
                    let result = read(&path);
                    if let Ok(photo) = &result {
                        keep(&path, photo);
                    }
                    result
                },
                Ok,
            );
            told(path, result);
        }
        for path in wish.beside {
            next = asked.try_recv().ok();
            if next.is_some() {
                break;
            }
            let wanted = locked(kept).wanted.contains(&path);
            // One that cannot be read is told of when it is to be shown.
            if wanted
                && known(&path).is_none()
                && let Ok(photo) = read(&path)
            {
                keep(&path, &photo);
            }
        }
        if next.is_none() {
            next = asked.recv().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// Does all that was asked for: the files read, then the photos told.
    fn done(
        ahead: ReadAhead<String>,
        asked: &mpsc::Receiver<Wish>,
    ) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let kept = ahead.kept.clone();
        // The thread ends with the window.
        drop(ahead);
        let (read, told) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
        work(
            asked,
            &kept,
            |path| {
                read.borrow_mut().push(path.to_path_buf());
                Ok(path.display().to_string())
            },
            |path, _| told.borrow_mut().push(path),
        );
        (read.into_inner(), told.into_inner())
    }

    fn having_read(ahead: &ReadAhead<String>, names: &[&str]) {
        locked(&ahead.kept).read = names
            .iter()
            .map(|name| (PathBuf::from(name), name.to_string()))
            .collect();
    }

    #[test]
    fn the_photo_shown_is_read_first_then_those_beside_it() {
        let (ahead, asked) = ReadAhead::<String>::new();
        assert_eq!(ahead.show(Path::new("b"), false, paths(&["c", "a"])), None);
        let (read, told) = done(ahead, &asked);
        assert_eq!(read, paths(&["b", "c", "a"]));
        assert_eq!(told, paths(&["b"]));
    }

    #[test]
    fn photos_passed_over_are_not_read() {
        let (ahead, asked) = ReadAhead::<String>::new();
        ahead.show(Path::new("a"), false, paths(&["b"]));
        ahead.show(Path::new("b"), false, paths(&["c", "a"]));
        ahead.show(Path::new("c"), false, paths(&["d", "b"]));
        let (read, told) = done(ahead, &asked);
        assert_eq!(read, paths(&["c", "d", "b"]));
        assert_eq!(told, paths(&["c"]));
    }

    #[test]
    fn a_photo_read_ahead_is_there_at_once_and_only_the_new_one_is_read() {
        let (ahead, asked) = ReadAhead::<String>::new();
        having_read(&ahead, &["a", "b", "c"]);
        let shown = ahead.show(Path::new("c"), false, paths(&["d", "b"]));
        assert_eq!(shown, Some("c".to_string()));
        let left: Vec<PathBuf> = locked(&ahead.kept)
            .read
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        assert_eq!(left, paths(&["b", "c"]));
        let (read, told) = done(ahead, &asked);
        assert_eq!(read, paths(&["d"]));
        assert!(told.is_empty());
    }

    #[test]
    fn a_file_that_may_change_is_read_each_time() {
        let (ahead, asked) = ReadAhead::<String>::new();
        having_read(&ahead, &["a"]);
        assert_eq!(ahead.show(Path::new("a"), true, Vec::new()), None);
        let kept = ahead.kept.clone();
        let (read, _) = done(ahead, &asked);
        assert_eq!(read, paths(&["a"]));
        assert!(locked(&kept).read.is_empty());
    }

    #[test]
    fn nothing_is_read_ahead_once_the_viewer_is_closed() {
        let (ahead, asked) = ReadAhead::<String>::new();
        having_read(&ahead, &["a"]);
        ahead.show(Path::new("a"), false, paths(&["b"]));
        ahead.forget();
        let kept = ahead.kept.clone();
        let (read, _) = done(ahead, &asked);
        assert!(read.is_empty());
        assert!(locked(&kept).read.is_empty());
    }
}
