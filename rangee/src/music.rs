//! The music of the slideshows: the pieces kept on this computer, and what
//! plays them one after the other.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gst::prelude::*;
use gtk::glib;
use rangee_core::music::Piece;

/// The list of the pieces on the website.
pub const ADDRESS: &str = "https://rangee.benjaminbellamy.fr/music/music.json";

/// Where the pieces are kept.
pub fn folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("music")
}

/// The pieces that can be played. The first call may take long: it readies
/// what plays them too.
pub fn ready() -> Result<Vec<Piece>, String> {
    let pieces = rangee_core::music::kept(&folder()).map_err(|error| error.to_string())?;
    if !pieces.is_empty() {
        gst::init().map_err(|error| error.to_string())?;
    }
    Ok(pieces)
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
    /// Where each of them is.
    addresses: Vec<String>,
    place: Cell<usize>,
    /// Playing or paused, as was last asked for.
    asked: Cell<gst::State>,
    /// How many in a row could not be played.
    failed: Cell<usize>,
}

impl Playing {
    /// What stops it comes as a message, as any other trouble does.
    fn start(&self) {
        let _ = self.element.set_state(gst::State::Null);
        let address = &self.addresses[self.place.get()];
        self.element.set_property("uri", address);
        let volume = self.pieces[self.place.get()].volume;
        self.element.set_property("volume", volume);
        let _ = self.element.set_state(self.asked.get());
    }

    fn next(&self) {
        self.place.set((self.place.get() + 1) % self.pieces.len());
        self.start();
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
        Player::on(element, &folder(), pieces, playing, started, failed)
    }

    fn on(
        element: gst::Element,
        folder: &Path,
        pieces: Vec<Piece>,
        playing: bool,
        started: impl Fn(&Piece) + 'static,
        failed: impl Fn(String) + 'static,
    ) -> Result<Player, String> {
        let address = |piece: &Piece| {
            let address = glib::filename_to_uri(folder.join(&piece.file), None);
            address.map(String::from).map_err(|error| error.to_string())
        };
        let addresses = pieces.iter().map(address).collect::<Result<_, _>>()?;
        // A picture inside the file must not open a window.
        element.set_property_from_str("flags", "audio+soft-volume");
        let playing = Rc::new(Playing {
            element,
            pieces,
            addresses,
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
                        let title = &playing.pieces[playing.place.get()].title;
                        failed(format!("“{title}”: {}", error.error()));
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
        playing.start();
        Ok(Player {
            playing,
            _watch: watch,
        })
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.asked.set(state(playing));
        // As in `start`.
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
    use rangee_core::music::kept;
    use serde_json::{Value, json};
    use std::cell::RefCell;
    use std::fs;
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

    fn folder_with(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let told = files.iter().map(|(name, bytes)| {
            fs::write(folder.path().join(name), bytes).unwrap();
            json!({
                "file": name, "title": format!("About {name}"), "artist": "Somebody",
                "licence": "CC BY 4.0", "terms": "https://creativecommons.org/licenses/by/4.0/",
                "page": "https://example.org/", "size": bytes.len(), "sha256": "",
            })
        });
        let list = json!({ "pieces": told.collect::<Vec<Value>>() }).to_string();
        fs::write(folder.path().join("music.json"), list).unwrap();
        folder
    }

    /// Plays what is in that folder for as long as `goes_on` says, and gives
    /// the titles heard and how many pieces failed.
    fn played(folder: &Path, goes_on: impl Fn(usize, usize) -> bool) -> (Vec<String>, usize) {
        let (heard, failed) = heard(folder, goes_on);
        (heard.into_iter().map(|(title, _)| title).collect(), failed)
    }

    /// As `played`, with how loud each piece was.
    fn heard(folder: &Path, goes_on: impl Fn(usize, usize) -> bool) -> (Vec<(String, f64)>, usize) {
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
                let (heard, missed, loud) = (titles.clone(), failed.clone(), element.clone());
                let player = Player::on(
                    element,
                    folder,
                    kept(folder).unwrap(),
                    true,
                    move |piece| {
                        let volume = loud.property("volume");
                        heard.borrow_mut().push((piece.title.clone(), volume));
                    },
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
        let folder = folder_with(&files);
        let (titles, failed) = played(folder.path(), |heard, _| heard < 3);
        assert_eq!(titles, ["About a.wav", "About c.wav", "About a.wav"]);
        assert_eq!(failed, 1);
    }

    #[test]
    fn each_piece_is_as_loud_as_the_list_says() {
        let sound = silence();
        let folder = folder_with(&[("a.wav", &sound), ("b.wav", &sound)]);
        let list = folder.path().join("music.json");
        let mut told: Value = serde_json::from_str(&fs::read_to_string(&list).unwrap()).unwrap();
        told["pieces"][0]["volume"] = json!(0.25);
        fs::write(&list, told.to_string()).unwrap();
        let (heard, _) = heard(folder.path(), |heard, _| heard < 3);
        let volumes: Vec<f64> = heard.into_iter().map(|(_, volume)| volume).collect();
        assert_eq!(volumes, [0.25, 1.0, 0.25]);
    }

    #[test]
    fn it_gives_up_when_no_piece_can_be_played() {
        let files: [(&str, &[u8]); 2] = [("a.wav", b"no sound"), ("b.wav", b"none")];
        let folder = folder_with(&files);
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
    fn shuffling_loses_no_piece() {
        let names: Vec<String> = (0..9).map(|name| format!("{name}.wav")).collect();
        let files: Vec<(&str, &[u8])> = names.iter().map(|name| (&**name, &b""[..])).collect();
        let pieces = kept(folder_with(&files).path()).unwrap();
        let mut mixed = pieces.clone();
        shuffle(&mut mixed);
        mixed.sort_by(|one, other| one.file.cmp(&other.file));
        assert_eq!(mixed, pieces);
    }
}
