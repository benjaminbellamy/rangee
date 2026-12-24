//! The small pictures of films: GStreamer gives the first frame of each, one
//! film after the other, without showing or playing it.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gst::prelude::*;
use gtk::{gio, glib};
use rangee_core::heif::Pixels;
use rangee_core::thumbs::{ThumbStore, thumbnail_of_pixels};

use crate::message::{Message, post};

/// How many seconds a film may take to give its first frame before it is
/// given up.
const PATIENCE: u64 = 10;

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
    /// Whether a film is being read.
    reading: bool,
    /// The films asked for since rangée was opened: one that gives no frame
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
        let Waiting { file, then } = {
            let mut state = self.state.borrow_mut();
            if state.reading {
                return;
            }
            let Some(film) = state.waiting.pop_front() else {
                return;
            };
            state.reading = true;
            film
        };
        let frames = self.clone();
        glib::spawn_future_local(async move {
            let read = file.clone();
            match gio::spawn_blocking(move || first_frame(&read)).await {
                Ok(Ok(pixels)) => then(pixels),
                Ok(Err(reason)) => frames.give_up(&file, &reason),
                Err(_) => frames.give_up(&file, &tr("no picture came out of this film")),
            }
            frames.state.borrow_mut().reading = false;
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

/// The first frame of a film, upright. Read without the player of GTK: that
/// one never gives back the memory it takes on the graphics card, which a
/// card full of films ends up filling.
fn first_frame(file: &Path) -> Result<Pixels, String> {
    let failed = |error: &dyn std::fmt::Display| error.to_string();
    gst::init().map_err(|error| failed(&error))?;
    let pipeline = gst::parse::launch(
        "filesrc name=film ! decodebin ! videoconvert ! videoflip video-direction=auto \
         ! videoconvert ! appsink name=frame sync=false max-buffers=1 caps=video/x-raw,format=RGB",
    )
    .map_err(|error| failed(&error))?
    .downcast::<gst::Pipeline>()
    .expect("a chain of several elements is a pipeline");
    pipeline
        .by_name("film")
        .expect("named above")
        .set_property("location", file);
    let sink = pipeline
        .by_name("frame")
        .and_downcast::<gst_app::AppSink>()
        .expect("named above");
    let bus = pipeline.bus().expect("a pipeline has a bus");
    let read = || {
        pipeline
            .set_state(gst::State::Paused)
            .map_err(|error| failed(&error))?;
        let told = bus.timed_pop_filtered(
            gst::ClockTime::from_seconds(PATIENCE),
            &[gst::MessageType::Error, gst::MessageType::AsyncDone],
        );
        match told.as_ref().map(|message| message.view()) {
            Some(gst::MessageView::Error(error)) => Err(error.error().to_string()),
            // The first frame has reached the sink.
            Some(_) => sink.pull_preroll().map_err(|error| failed(&error)),
            None => Err(tr("no picture came out of this film")),
        }
    };
    let sample = read();
    // Whatever came out of it: a pipeline not stopped is never freed.
    let stopped = pipeline.set_state(gst::State::Null);
    let sample = sample?;
    stopped.map_err(|error| failed(&error))?;
    pixels_of(&sample).ok_or_else(|| tr("no picture came out of this film"))
}

/// The pixels of a frame, in the form the small pictures are made from.
fn pixels_of(sample: &gst::Sample) -> Option<Pixels> {
    let form = sample.caps()?.structure(0)?;
    let width = usize::try_from(form.get::<i32>("width").ok()?).ok()?;
    let height = usize::try_from(form.get::<i32>("height").ok()?).ok()?;
    let bytes = sample.buffer()?.map_readable().ok()?;
    // Each row takes a multiple of four bytes.
    let stride = (3 * width).next_multiple_of(4);
    if width == 0 || bytes.len() < stride * height {
        return None;
    }
    let rgb = bytes
        .chunks(stride)
        .take(height)
        .flat_map(|row| &row[..3 * width])
        .copied()
        .collect();
    Some(Pixels {
        width: width as u32,
        height: height as u32,
        rgb,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_of_a_film_is_read_row_by_row() {
        gst::init().unwrap();
        // Three pixels take nine bytes, and a row twelve.
        let row = |grey: u8| [vec![grey; 9], vec![0; 3]].concat();
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "RGB")
            .field("width", 3)
            .field("height", 2)
            .build();
        let sample = |bytes: Vec<u8>| {
            let buffer = gst::Buffer::from_slice(bytes);
            gst::Sample::builder().buffer(&buffer).caps(&caps).build()
        };
        let pixels = pixels_of(&sample([row(7), row(9)].concat())).unwrap();
        assert_eq!((pixels.width, pixels.height), (3, 2));
        assert_eq!(pixels.rgb, [[7; 9], [9; 9]].concat());
        assert!(pixels_of(&sample(row(7))).is_none());
    }

    #[test]
    fn what_is_not_a_film_is_told_and_does_not_wait() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("DSCF0001.MOV");
        std::fs::write(&file, "not a film").unwrap();
        let begun = std::time::Instant::now();
        assert!(first_frame(&file).is_err());
        assert!(first_frame(&dir.path().join("missing.MOV")).is_err());
        assert!(begun.elapsed().as_secs() < PATIENCE);
    }
}
