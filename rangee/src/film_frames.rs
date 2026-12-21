//! The small pictures of films: GTK's player gives the first frame of each,
//! one film after the other, without showing or playing it.

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, glib};
use rangee_core::heif::Pixels;
use rangee_core::thumbs::{ThumbStore, thumbnail_of_pixels};

use crate::message::{Message, post};

/// How long a film may take to give its first frame before it is given up.
const PATIENCE: Duration = Duration::from_secs(10);

/// A film whose small picture is to be made.
pub struct Film {
    pub root: PathBuf,
    pub album: String,
    pub stem: String,
    /// Where the film is, from the root of the drive.
    pub file: PathBuf,
}

/// A film waiting for its first frame to be read.
struct Waiting {
    file: PathBuf,
    /// What is done with the frame, on the main thread.
    then: Box<dyn FnOnce(Pixels)>,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Waiting>,
    /// The film being read; kept so that the player lives until its frame
    /// comes. The number tells this reading from the earlier ones.
    reading: Option<(u64, gtk::MediaFile)>,
    readings: u64,
    /// The films asked for since Rangée was opened: one that gives no frame
    /// is not tried again at each visit of its album.
    asked: HashSet<PathBuf>,
}

pub struct FilmFrames {
    sender: Sender<Message>,
    state: RefCell<State>,
}

impl FilmFrames {
    pub fn new(sender: Sender<Message>) -> Rc<FilmFrames> {
        Rc::new(FilmFrames {
            sender,
            state: RefCell::default(),
        })
    }

    /// Asks for the small picture of a film; it comes later, as a
    /// `Message::FilmPicture`.
    pub fn want(self: &Rc<Self>, film: Film) {
        let file = film.root.join(&film.file);
        if !self.state.borrow_mut().asked.insert(file.clone()) {
            return;
        }
        let sender = self.sender.clone();
        self.frame_of(file, move |pixels| keep(sender, film, pixels));
    }

    /// Reads the first frame of the film in `file` and hands it to `then`,
    /// later and on the main thread. Nothing is written anywhere; a film
    /// that gives no frame is told in the log.
    pub fn frame_of(self: &Rc<Self>, file: PathBuf, then: impl FnOnce(Pixels) + 'static) {
        self.state.borrow_mut().waiting.push_back(Waiting {
            file,
            then: Box::new(then),
        });
        self.read_next();
    }

    /// Starts reading the next film waiting, when none is being read.
    fn read_next(self: &Rc<Self>) {
        let (film, reading) = {
            let mut state = self.state.borrow_mut();
            if state.reading.is_some() {
                return;
            }
            let Some(film) = state.waiting.pop_front() else {
                return;
            };
            state.readings += 1;
            (film, state.readings)
        };
        let Waiting { file, then } = film;
        let media = gtk::MediaFile::for_filename(&file);
        let file = Rc::new(file);
        // The player may tell of more than one frame: only the first is used.
        let then = Cell::new(Some(then));

        let frames = self.clone();
        media.connect_invalidate_contents(move |media| {
            let frame = media.current_image();
            // Before its first frame, a film is an empty picture.
            if let Ok(texture) = frame.downcast::<gdk::Texture>() {
                if let Some(then) = then.take() {
                    then(pixels_of(&texture));
                }
                frames.done(reading);
            }
        });
        let (frames, wanted) = (self.clone(), file.clone());
        media.connect_error_notify(move |media| {
            if let Some(error) = media.error() {
                frames.give_up(&wanted, error.message());
                frames.done(reading);
            }
        });
        let (frames, wanted) = (self.clone(), file);
        glib::timeout_add_local_once(PATIENCE, move || {
            if frames.is_reading(reading) {
                frames.give_up(&wanted, &tr("no picture came out of this film"));
                frames.done(reading);
            }
        });
        self.state.borrow_mut().reading = Some((reading, media));
    }

    fn is_reading(&self, reading: u64) -> bool {
        matches!(self.state.borrow().reading, Some((current, _)) if current == reading)
    }

    /// Ends a reading and goes on to the next film. The player is let go
    /// once out of the signal it is telling this from.
    fn done(self: &Rc<Self>, reading: u64) {
        if !self.is_reading(reading) {
            return;
        }
        let ended = self.state.borrow_mut().reading.take();
        let frames = self.clone();
        glib::idle_add_local_once(move || {
            drop(ended);
            frames.read_next();
        });
    }

    fn give_up(&self, file: &Path, reason: &str) {
        post(
            &self.sender,
            Message::Log(format!("{}: {reason}", file.display())),
        );
    }
}

/// The pixels of a frame, in the form the small pictures are made from.
fn pixels_of(frame: &gdk::Texture) -> Pixels {
    let (width, height) = (frame.width() as usize, frame.height() as usize);
    let mut reader = gdk::TextureDownloader::new(frame);
    reader.set_format(gdk::MemoryFormat::R8g8b8);
    let (bytes, stride) = reader.download_bytes();
    // A row may be longer than its pixels.
    let rgb: Vec<u8> = bytes
        .chunks(stride)
        .take(height)
        .flat_map(|row| &row[..3 * width])
        .copied()
        .collect();
    Pixels {
        width: width as u32,
        height: height as u32,
        rgb,
    }
}

/// Shrinks a frame, keeps it on the drive as the small picture of its film,
/// and tells the window.
fn keep(sender: Sender<Message>, film: Film, pixels: Pixels) {
    thread::spawn(move || {
        let kept = thumbnail_of_pixels(pixels).and_then(|jpeg| {
            ThumbStore::open_or_create(&film.root.join(&film.album))
                .and_then(|store| store.put(&film.stem, &jpeg))
                .map_err(|error| error.to_string())?;
            Ok(jpeg)
        });
        match kept {
            Ok(jpeg) => post(
                &sender,
                Message::FilmPicture {
                    album: film.album,
                    stem: film.stem,
                    jpeg,
                },
            ),
            Err(reason) => post(
                &sender,
                Message::Log(format!("{}: {reason}", film.file.display())),
            ),
        }
    });
}
