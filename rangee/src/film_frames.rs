//! The small pictures of films: GTK's player gives the first frame of each,
//! one film after the other, without showing or playing it.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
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

#[derive(Default)]
struct State {
    waiting: VecDeque<Film>,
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
        {
            let mut state = self.state.borrow_mut();
            if !state.asked.insert(film.root.join(&film.file)) {
                return;
            }
            state.waiting.push_back(film);
        }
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
        let path = film.root.join(&film.file);
        let media = gtk::MediaFile::for_filename(&path);
        let film = Rc::new(film);

        let (frames, wanted) = (self.clone(), film.clone());
        media.connect_invalidate_contents(move |media| {
            let frame = media.current_image();
            // Before its first frame, a film is an empty picture.
            if let Ok(texture) = frame.downcast::<gdk::Texture>() {
                frames.keep(&wanted, &texture);
                frames.done(reading);
            }
        });
        let (frames, wanted) = (self.clone(), film.clone());
        media.connect_error_notify(move |media| {
            if let Some(error) = media.error() {
                frames.give_up(&wanted, error.message());
                frames.done(reading);
            }
        });
        let (frames, wanted) = (self.clone(), film);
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

    fn give_up(&self, film: &Film, reason: &str) {
        post(
            &self.sender,
            Message::Log(format!("{}: {reason}", film.file.display())),
        );
    }

    /// Shrinks a frame, keeps it on the drive as the small picture of its
    /// film, and tells the window.
    fn keep(&self, film: &Film, frame: &gdk::Texture) {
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
        let pixels = Pixels {
            width: width as u32,
            height: height as u32,
            rgb,
        };
        let sender = self.sender.clone();
        let (album_dir, album, stem, file) = (
            film.root.join(&film.album),
            film.album.clone(),
            film.stem.clone(),
            film.file.clone(),
        );
        thread::spawn(move || {
            let kept = thumbnail_of_pixels(pixels).and_then(|jpeg| {
                ThumbStore::open_or_create(&album_dir)
                    .and_then(|store| store.put(&stem, &jpeg))
                    .map_err(|error| error.to_string())?;
                Ok(jpeg)
            });
            match kept {
                Ok(jpeg) => post(&sender, Message::FilmPicture { album, stem, jpeg }),
                Err(reason) => post(
                    &sender,
                    Message::Log(format!("{}: {reason}", file.display())),
                ),
            }
        });
    }
}
