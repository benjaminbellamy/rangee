//! The music of the slideshows: the pieces kept on this computer, and what
//! plays them one after the other.

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gst::prelude::*;
use gtk::glib;
use serde_json::Value;

/// The file that tells of the pieces, beside them.
const LIST: &str = "music.json";

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    file: PathBuf,
    pub title: String,
    pub artist: String,
    pub licence: String,
    /// The page of the licence.
    pub terms: String,
}

/// Where the pieces are kept.
fn folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("music")
}

/// The pieces that can be played. The first call may take long: it readies
/// what plays them too.
pub fn ready() -> Result<Vec<Piece>, String> {
    let pieces = pieces_in(&folder())?;
    if !pieces.is_empty() {
        gst::init().map_err(|error| error.to_string())?;
    }
    Ok(pieces)
}

fn pieces_in(folder: &Path) -> Result<Vec<Piece>, String> {
    let list = folder.join(LIST);
    let text = match fs::read_to_string(&list) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", list.display())),
    };
    let damaged = || format!("{} is damaged", list.display());
    let told: Value = serde_json::from_str(&text).map_err(|_| damaged())?;
    let told = told["pieces"].as_array().ok_or_else(damaged)?;
    let pieces: Option<Vec<Piece>> = told.iter().map(|piece| piece_of(folder, piece)).collect();
    let pieces = pieces.ok_or_else(damaged)?;
    Ok(pieces
        .into_iter()
        .filter(|piece| piece.file.is_file())
        .collect())
}

fn piece_of(folder: &Path, told: &Value) -> Option<Piece> {
    let word = |name: &str| told[name].as_str().map(str::to_string);
    let file = word("file")?;
    // A name alone: nothing outside of the folder is ever played.
    if Path::new(&file).file_name()? != file.as_str() {
        return None;
    }
    Some(Piece {
        file: folder.join(file),
        title: word("title")?,
        artist: word("artist")?,
        licence: word("licence")?,
        terms: word("terms")?,
    })
}

/// Puts them in an order drawn at random.
pub fn shuffle(pieces: &mut [Piece]) {
    for last in (1..pieces.len()).rev() {
        pieces.swap(last, glib::random_int_range(0, last as i32 + 1) as usize);
    }
}

/// Plays pieces one after the other, round and round, until it is dropped.
pub struct Player {
    playing: Rc<Playing>,
    _watch: gst::bus::BusWatchGuard,
}

struct Playing {
    element: gst::Element,
    pieces: Vec<Piece>,
    place: Cell<usize>,
    /// Playing or paused, as was last asked for.
    asked: Cell<gst::State>,
    /// How many in a row could not be played.
    failed: Cell<usize>,
}

impl Playing {
    fn start(&self) -> Result<(), String> {
        let piece = &self.pieces[self.place.get()];
        let address =
            glib::filename_to_uri(&piece.file, None).map_err(|error| error.to_string())?;
        let started = self
            .element
            .set_state(gst::State::Null)
            .and_then(|_| {
                self.element.set_property("uri", address.as_str());
                self.element.set_state(self.asked.get())
            })
            .map(|_| ());
        started.map_err(|error| error.to_string())
    }

    fn next(&self) {
        self.place.set((self.place.get() + 1) % self.pieces.len());
        // What stops it comes as a message too, which goes on from there.
        let _ = self.start();
    }
}

impl Player {
    /// `started` is called with each piece once it is heard, `failed` with
    /// why one is not.
    pub fn new(
        pieces: Vec<Piece>,
        playing: bool,
        started: impl Fn(&Piece) + 'static,
        failed: impl Fn(String) + 'static,
    ) -> Result<Player, String> {
        let element = gst::ElementFactory::make("playbin")
            .build()
            .map_err(|error| error.to_string())?;
        Player::on(element, pieces, playing, started, failed)
    }

    fn on(
        element: gst::Element,
        pieces: Vec<Piece>,
        playing: bool,
        started: impl Fn(&Piece) + 'static,
        failed: impl Fn(String) + 'static,
    ) -> Result<Player, String> {
        // A picture inside the file must not open a window.
        element.set_property_from_str("flags", "audio+soft-volume");
        let playing = Rc::new(Playing {
            element,
            pieces,
            place: Cell::new(0),
            asked: Cell::new(state(playing)),
            failed: Cell::new(0),
        });
        let bus = playing.element.bus().expect("a player has a bus");
        let heard = Rc::downgrade(&playing);
        let watch = bus
            .add_watch_local(move |_, message| {
                let Some(playing) = heard.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                match message.view() {
                    gst::MessageView::StreamStart(_) => {
                        started(&playing.pieces[playing.place.get()]);
                    }
                    gst::MessageView::Eos(_) => {
                        playing.failed.set(0);
                        playing.next();
                    }
                    gst::MessageView::Error(error) => {
                        let file = &playing.pieces[playing.place.get()].file;
                        failed(format!("{}: {}", file.display(), error.error()));
                        playing.failed.set(playing.failed.get() + 1);
                        if playing.failed.get() < playing.pieces.len() {
                            playing.next();
                        } else {
                            // The same failure may be told more than once.
                            let _ = playing.element.set_state(gst::State::Null);
                        }
                    }
                    _ => {}
                }
                glib::ControlFlow::Continue
            })
            .map_err(|error| error.to_string())?;
        // As in `next`.
        let _ = playing.start();
        Ok(Player {
            playing,
            _watch: watch,
        })
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.asked.set(state(playing));
        // As in `next`.
        let _ = self.playing.element.set_state(state(playing));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // One not stopped is never freed.
        let _ = self.playing.element.set_state(gst::State::Null);
    }
}

fn state(playing: bool) -> gst::State {
    match playing {
        true => gst::State::Playing,
        false => gst::State::Paused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    /// A tenth of a second of silence.
    fn silence() -> Vec<u8> {
        let samples = 800u32;
        let mut wave = Vec::new();
        wave.extend(b"RIFF");
        wave.extend((36 + samples * 2).to_le_bytes());
        wave.extend(b"WAVEfmt ");
        wave.extend(16u32.to_le_bytes());
        wave.extend([1, 0, 1, 0]);
        wave.extend(8000u32.to_le_bytes());
        wave.extend(16000u32.to_le_bytes());
        wave.extend([2, 0, 16, 0]);
        wave.extend(b"data");
        wave.extend((samples * 2).to_le_bytes());
        wave.resize(wave.len() + samples as usize * 2, 0);
        wave
    }

    fn told(file: &str) -> Value {
        serde_json::json!({
            "file": file, "title": format!("About {file}"), "artist": "Somebody",
            "licence": "CC BY 4.0", "terms": "https://creativecommons.org/licenses/by/4.0/",
        })
    }

    fn folder_with(files: &[(&str, &[u8])], list: &[Value]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, bytes) in files {
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        let list = serde_json::json!({ "pieces": list }).to_string();
        fs::write(folder.path().join(LIST), list).unwrap();
        folder
    }

    /// Plays what is in that folder for as long as `goes_on` says, and gives
    /// the titles heard and how many pieces failed.
    fn played(folder: &Path, goes_on: impl Fn(usize, usize) -> bool) -> (Vec<String>, usize) {
        gst::init().unwrap();
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let silent = gst::ElementFactory::make("fakesink").build().unwrap();
                let element = gst::ElementFactory::make("playbin")
                    .property("audio-sink", &silent)
                    .build()
                    .unwrap();
                let (titles, failed) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(0)));
                let (heard, missed) = (titles.clone(), failed.clone());
                let player = Player::on(
                    element,
                    pieces_in(folder).unwrap(),
                    true,
                    move |piece| heard.borrow_mut().push(piece.title.clone()),
                    move |_| missed.set(missed.get() + 1),
                )
                .unwrap();
                let begun = Instant::now();
                while goes_on(titles.borrow().len(), failed.get()) {
                    assert!(begun.elapsed() < Duration::from_secs(20), "nothing comes");
                    if !context.iteration(false) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                drop(player);
                (titles.take(), failed.get())
            })
            .unwrap()
    }

    #[test]
    fn the_pieces_follow_each_other_round_and_round() {
        let sound = silence();
        let files: [(&str, &[u8]); 3] =
            [("a.wav", &sound), ("b.wav", b"no sound"), ("c.wav", &sound)];
        let folder = folder_with(&files, &[told("a.wav"), told("b.wav"), told("c.wav")]);
        let (titles, failed) = played(folder.path(), |heard, _| heard < 3);
        assert_eq!(titles, ["About a.wav", "About c.wav", "About a.wav"]);
        assert_eq!(failed, 1);
    }

    #[test]
    fn it_gives_up_when_no_piece_can_be_played() {
        let files: [(&str, &[u8]); 2] = [("a.wav", b"no sound"), ("b.wav", b"none")];
        let folder = folder_with(&files, &[told("a.wav"), told("b.wav")]);
        let since = Cell::new(None);
        let (titles, failed) = played(folder.path(), |_, failed| {
            if failed >= 2 && since.get().is_none() {
                since.set(Some(Instant::now()));
            }
            since
                .get()
                .is_none_or(|since: Instant| since.elapsed() < Duration::from_millis(300))
        });
        assert!(titles.is_empty());
        assert_eq!(failed, 2);
    }

    #[test]
    fn only_the_pieces_that_are_there_are_told() {
        let folder = folder_with(&[("a.wav", b"")], &[told("a.wav"), told("gone.wav")]);
        let pieces = pieces_in(folder.path()).unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].title, "About a.wav");
    }

    #[test]
    fn without_a_list_there_is_no_music() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(pieces_in(folder.path()), Ok(Vec::new()));
    }

    #[test]
    fn a_list_that_leads_elsewhere_is_refused() {
        for file in ["../a.wav", "/etc/passwd", "b/a.wav", ".."] {
            let folder = folder_with(&[], &[told(file)]);
            assert!(pieces_in(folder.path()).is_err(), "{file}");
        }
    }

    #[test]
    fn shuffling_loses_no_piece() {
        let names: Vec<String> = (0..9).map(|name| format!("{name}.wav")).collect();
        let files: Vec<(&str, &[u8])> = names.iter().map(|name| (&**name, &b""[..])).collect();
        let list: Vec<Value> = names.iter().map(|name| told(name)).collect();
        let pieces = pieces_in(folder_with(&files, &list).path()).unwrap();
        let mut mixed = pieces.clone();
        shuffle(&mut mixed);
        mixed.sort_by(|one, other| one.file.cmp(&other.file));
        assert_eq!(mixed, pieces);
    }
}
