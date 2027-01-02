//! Photos shown by themselves on the whole screen, one after the other, in
//! a window of their own: the page they come from is left as it is.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gdk, gio, glib};
use rangee_core::folder_db::FolderDb;
use rangee_core::music::Piece;

use crate::button_face::tooltip_with_key;
use crate::heading::{self, Heading, Title};
use crate::message::{Message, post};
use crate::mosaic::{self, Mosaic};
use crate::moving::{Face, Frame, Move};
use crate::music::{self, Player};
use crate::read_ahead::ReadAhead;
use crate::tasks;
use crate::window::digit;

pub const KEY: &str = "<Shift>F11";

/// How many seconds a photo stays; the usual time is the third.
pub const SECONDS: [u32; 6] = [1, 2, 3, 5, 8, 12];
pub const USUAL_SECONDS: u32 = SECONDS[2];

pub const STYLE: &str = "
window.slideshow { background-color: black; }
window.slideshow button label { font-weight: normal; }
splitbutton.slideshow label { font-weight: normal; }
window.slideshow .credit, window.slideshow .place {
  padding: 12px 18px; border-radius: 12px; font-size: 120%;
  color: white; background-color: rgba(0, 0, 0, 0.45);
}
window.slideshow .credit link { color: white; }
";

/// How long a photo takes at most to give way to the next by itself, in
/// milliseconds, and how long when asked for with a key.
const SLOWLY: u32 = 900;
const QUICKLY: u32 = 200;
/// How long the bar and the pointer stay once the mouse is still.
const BAR_STAYS: Duration = Duration::from_millis(2500);
/// How long the credit of a piece of music stays: long enough to read it.
const CREDIT_STAYS: Duration = Duration::from_secs(8);

/// How the photos are played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Whole and still.
    #[default]
    Photos,
    /// Each fills the screen and moves slowly.
    Moving,
    /// Several fill the screen together, and change one by one.
    Mosaic,
}

impl Mode {
    /// In the order of the keys 1, 2 and 3.
    pub const ALL: [Mode; 3] = [Mode::Photos, Mode::Moving, Mode::Mosaic];

    /// What the settings hold.
    pub fn key(self) -> &'static str {
        match self {
            Mode::Photos => "photos",
            Mode::Moving => "moving",
            Mode::Mosaic => "mosaic",
        }
    }

    pub fn of(key: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| mode.key() == key)
    }

    pub fn name(self) -> String {
        match self {
            Mode::Photos => tr("Photos"),
            Mode::Moving => tr("Moving photos"),
            Mode::Mosaic => tr("Sliding mosaic"),
        }
    }

    fn about(self) -> String {
        match self {
            Mode::Photos => tr("Each photo is shown whole and does not move"),
            Mode::Moving => tr(
                "Each photo fills the screen and moves slowly, towards the faces if there are any",
            ),
            Mode::Mosaic => tr(
                "Photos of different sizes fill the screen, and others slide into their place one by one",
            ),
        }
    }
}

/// A photo to play.
pub struct Photo {
    pub path: PathBuf,
    pub album: PathBuf,
    /// Its name in the album, when its faces are to be looked up there.
    pub stem: Option<String>,
    /// The name of the place it was taken at, when it is known.
    pub taken_at: Option<String>,
}

/// A photo that was read, and where its faces are.
#[derive(Clone)]
pub struct Read {
    pub picture: gdk::Texture,
    pub faces: Vec<Face>,
}

/// The faces of the photos of an album, by the name of the photo.
fn faces_in(album: &Path) -> rangee_core::Result<HashMap<String, Vec<Face>>> {
    let faces = FolderDb::open_read_only(album)?.faces()?;
    Ok(faces
        .into_iter()
        .map(|(stem, faces)| {
            let clear = faces.iter().filter(|face| !face.ignored);
            let places = clear.map(|face| Face {
                x: face.x,
                y: face.y,
                width: face.width,
            });
            (stem, places.collect())
        })
        .collect())
}

/// How many milliseconds the fade between two photos takes: a photo that
/// stays a short time is not to be half hidden for most of it.
fn fade(seconds: u32) -> u32 {
    (seconds * 1000 / 3).min(SLOWLY)
}

/// What reads photos, their longer side being `edge` at most, and finds
/// their faces in the album that `kept_by` tells for each.
fn reader(
    edge: Option<i32>,
    kept_by: HashMap<PathBuf, (PathBuf, String)>,
    log: Sender<Message>,
) -> impl FnMut(&Path) -> Result<Read, String> + Send + 'static {
    let mut albums = HashMap::new();
    move |path| {
        let picture = tasks::decoded(path, edge)?;
        let faces = kept_by.get(path).and_then(|(album, stem)| {
            let faces = albums.entry(album.clone()).or_insert_with(|| {
                // Without them the photo is shown all the same.
                faces_in(album).unwrap_or_else(|error| {
                    post(&log, Message::Log(error.to_string()));
                    HashMap::new()
                })
            });
            faces.get(stem).cloned()
        });
        Ok(Read {
            picture,
            faces: faces.unwrap_or_default(),
        })
    }
}

/// The place `step` photos away, going round at both ends.
fn beside(place: usize, step: isize, count: usize) -> usize {
    (place as isize + step).rem_euclid(count as isize) as usize
}

pub struct Slideshow {
    window: gtk::Window,
    /// Two frames: one is seen while the other waits.
    stack: gtk::Stack,
    frames: [Frame; 2],
    mosaic: Mosaic,
    /// The longer side of the photos of the mosaic.
    mosaic_edge: Option<i32>,
    /// The album and the name of each photo whose faces are known there.
    kept_by: HashMap<PathBuf, (PathBuf, String)>,
    title: Title,
    /// Shows that title over a photo; the mosaic draws its own.
    told: gtk::Revealer,
    /// The photo it shows over: the first one played in this mode.
    titled: Cell<usize>,
    sender: Sender<Message>,
    mode: Cell<Mode>,
    /// The buttons of the bar, one for each of [`Mode::ALL`].
    modes: [gtk::ToggleButton; 3],
    /// The photo seen.
    seen: RefCell<Option<Read>>,
    bar: gtk::Revealer,
    pause: gtk::Button,
    paths: Vec<PathBuf>,
    /// The photo to show, and which way it was gone to.
    place: Cell<usize>,
    step: Cell<isize>,
    /// How many in a row could not be read.
    unread: Cell<usize>,
    /// Until the photo to show is read, the one before stays.
    waiting: Cell<bool>,
    paused: Cell<bool>,
    stays: Duration,
    /// How long the fade to the next photo takes, in milliseconds.
    fade: u32,
    /// How long the photo seen still stays, from when it was last let go on.
    left: Cell<Duration>,
    since: Cell<Instant>,
    next: RefCell<Option<glib::SourceId>>,
    hiding: RefCell<Option<glib::SourceId>>,
    /// Turns the music off and on; seen once there is some.
    sound: gtk::Button,
    muted: Cell<bool>,
    player: RefCell<Option<Player>>,
    /// Tells what is heard: for a while, then as long as the bar is seen.
    credit: gtk::Revealer,
    crediting: RefCell<Option<glib::SourceId>>,
    /// Tells where the photo was taken. Not in the mosaic: of several
    /// photos, nobody could say which one is meant.
    place_name: gtk::Label,
    /// The names of the places, in the order of the photos.
    taken_at: Vec<Option<String>>,
    /// `None` once the window is closed: this ends the reading.
    ahead: RefCell<Option<ReadAhead<Read>>>,
}

impl Slideshow {
    /// Shows these photos from the one at `place` on, under this title.
    pub fn play(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        photos: Vec<Photo>,
        place: usize,
        title: Title,
        mode: Mode,
        seconds: u32,
    ) {
        if photos.is_empty() {
            return;
        }
        let parent = parent.upcast_ref::<gtk::Window>();
        if let Err(error) = heading::add_fonts(parent) {
            // The title shows in the usual letters.
            post(sender, Message::Log(error));
        }
        let window = gtk::Window::new();
        window.set_application(parent.application().as_ref());
        window.set_transient_for(Some(parent));
        window.set_modal(true);
        window.set_title(Some(&tr("Slideshow")));
        window.add_css_class("slideshow");

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        let frames = [(); 2].map(|()| {
            let frame = Frame::new();
            stack.add_child(&frame);
            frame
        });
        let mosaic = Mosaic::new();
        stack.add_child(&mosaic);
        let button = |icon: &str, tooltip: &str, key: &str| {
            let button = gtk::Button::from_icon_name(icon);
            button.set_tooltip_text(Some(&tooltip_with_key(tooltip, key)));
            button.set_focus_on_click(false);
            button
        };
        let before = button(
            "media-skip-backward-symbolic",
            &tr("The photo before"),
            "Left",
        );
        let pause = button("media-playback-pause-symbolic", &tr("Pause"), "space");
        let after = button(
            "media-skip-forward-symbolic",
            &tr("The photo after"),
            "Right",
        );
        let close = button(
            "window-close-symbolic",
            &tr("Close the slideshow"),
            "Escape",
        );
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.add_css_class("osd");
        line.add_css_class("toolbar");
        for button in [&before, &pause, &after] {
            line.append(button);
        }
        let group = gtk::ToggleButton::new();
        let modes = Mode::ALL.map(|choice| {
            let button = gtk::ToggleButton::with_label(&choice.name());
            let key = (choice as usize + 1).to_string();
            button.set_tooltip_text(Some(&tooltip_with_key(&choice.about(), &key)));
            button.set_focus_on_click(false);
            button.set_group(Some(&group));
            button.set_active(choice == mode);
            line.append(&button);
            button
        });
        let sound = button("audio-volume-high-symbolic", &tr("Turn the music off"), "M");
        sound.set_visible(false);
        line.append(&sound);
        line.append(&close);
        let bar = gtk::Revealer::new();
        bar.set_transition_type(gtk::RevealerTransitionType::Crossfade);
        bar.set_child(Some(&line));
        bar.set_halign(gtk::Align::Center);
        bar.set_valign(gtk::Align::End);
        bar.set_margin_bottom(24);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&stack));
        let told = gtk::Revealer::new();
        told.set_transition_type(gtk::RevealerTransitionType::Crossfade);
        told.set_child(Some(&Heading::new(title.clone())));
        told.set_can_target(false);
        overlay.add_overlay(&told);
        let credit = gtk::Revealer::new();
        credit.set_transition_type(gtk::RevealerTransitionType::Crossfade);
        credit.set_halign(gtk::Align::Start);
        credit.set_valign(gtk::Align::End);
        credit.set_margin_start(24);
        // Above the bar, which may be as wide as a small screen.
        credit.set_margin_bottom(96);
        overlay.add_overlay(&credit);
        let place_name = gtk::Label::new(None);
        place_name.add_css_class("place");
        place_name.set_can_target(false);
        place_name.set_visible(false);
        place_name.set_halign(gtk::Align::End);
        place_name.set_valign(gtk::Align::End);
        place_name.set_margin_end(24);
        place_name.set_margin_bottom(96);
        overlay.add_overlay(&place_name);
        overlay.add_overlay(&bar);
        window.set_child(Some(&overlay));

        // Little larger than the screen: the photos follow each other
        // without a wait and take little room in the memory, and one that
        // stands and fills the screen from side to side is still sharp.
        let surface = parent.surface();
        let monitor = surface.as_ref().and_then(|surface| {
            gtk::prelude::WidgetExt::display(parent).monitor_at_surface(surface)
        });
        let edge = monitor.as_ref().map(|monitor| {
            let shown = monitor.geometry();
            let longest = f64::from(shown.width().max(shown.height()));
            (longest * monitor.scale() * 1.5).ceil() as i32
        });
        let mosaic_edge = monitor.as_ref().map(|monitor| {
            let height = f64::from(monitor.geometry().height()) * monitor.scale();
            (height * 1.5).ceil() as i32
        });
        let (sent, read) = async_channel::unbounded();
        let paths = photos.iter().map(|photo| photo.path.clone()).collect();
        let taken_at = photos.iter().map(|photo| photo.taken_at.clone()).collect();
        let kept_by: HashMap<PathBuf, (PathBuf, String)> = photos
            .into_iter()
            .filter_map(|photo| Some((photo.path, (photo.album, photo.stem?))))
            .collect();
        let read_photo = reader(edge, kept_by.clone(), sender.clone());
        let ahead = ReadAhead::start(read_photo, move |path, photo| {
            // Closed meanwhile, nobody waits for it.
            let _ = sent.send_blocking((path, photo));
        });
        let show = Rc::new(Slideshow {
            window,
            stack,
            frames,
            mosaic,
            mosaic_edge,
            kept_by,
            title,
            told,
            titled: Cell::new(place),
            sender: sender.clone(),
            mode: Cell::new(mode),
            modes,
            seen: RefCell::new(None),
            bar,
            pause,
            place: Cell::new(place),
            paths,
            step: Cell::new(1),
            unread: Cell::new(0),
            waiting: Cell::new(false),
            paused: Cell::new(false),
            stays: Duration::from_secs(seconds.into()),
            fade: fade(seconds),
            left: Cell::new(Duration::ZERO),
            since: Cell::new(Instant::now()),
            next: RefCell::new(None),
            hiding: RefCell::new(None),
            sound,
            muted: Cell::new(false),
            player: RefCell::new(None),
            credit,
            crediting: RefCell::new(None),
            place_name,
            taken_at,
            ahead: RefCell::new(Some(ahead)),
        });
        show.connect(&before, &after, &close);
        match monitor {
            Some(monitor) => show.window.fullscreen_on_monitor(&monitor),
            None => show.window.fullscreen(),
        }
        show.window.present();
        match mode {
            Mode::Mosaic => show.play_mosaic(),
            _ => show.go(0, show.fade),
        }
        show.play_music();
        // Ends when the reading does, once the window is closed.
        glib::spawn_future_local(async move {
            while let Ok((path, photo)) = read.recv().await {
                if !show.waiting.get() || path != show.paths[show.place.get()] {
                    continue;
                }
                match photo {
                    Ok(photo) => show.show(photo, show.fade),
                    Err(error) => {
                        show.unread.set(show.unread.get() + 1);
                        if show.unread.get() == show.paths.len() {
                            post(&show.sender, Message::Notice(error));
                            show.window.close();
                        } else {
                            show.go(show.step.get(), show.fade);
                        }
                    }
                }
            }
        });
    }

    fn connect(self: &Rc<Self>, before: &gtk::Button, after: &gtk::Button, close: &gtk::Button) {
        for (button, step) in [(before, -1), (after, 1)] {
            let show = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(show) = show.upgrade() {
                    show.go(step, QUICKLY);
                }
            });
        }
        let show = Rc::downgrade(self);
        self.pause.connect_clicked(move |_| {
            if let Some(show) = show.upgrade() {
                show.pause();
            }
        });
        let show = Rc::downgrade(self);
        self.sound.connect_clicked(move |_| {
            if let Some(show) = show.upgrade() {
                show.mute();
            }
        });
        for (button, mode) in self.modes.iter().zip(Mode::ALL) {
            let show = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(show) = show.upgrade() {
                    show.change(mode);
                }
            });
        }
        let window = self.window.downgrade();
        close.connect_clicked(move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });

        let keys = gtk::EventControllerKey::new();
        // Before the buttons of the bar: Space would press them.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let show = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(show) = show.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match key {
                gdk::Key::Left | gdk::Key::KP_Left => show.go(-1, QUICKLY),
                gdk::Key::Right | gdk::Key::KP_Right => show.go(1, QUICKLY),
                gdk::Key::space => show.pause(),
                gdk::Key::m | gdk::Key::M => show.mute(),
                gdk::Key::Escape | gdk::Key::F11 => show.window.close(),
                _ => match digit(key)
                    .and_then(|digit| Mode::ALL.get(usize::from(digit).checked_sub(1)?))
                {
                    Some(mode) => show.change(*mode),
                    None => return glib::Propagation::Proceed,
                },
            }
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);

        let mouse = gtk::EventControllerMotion::new();
        // The first place it is told at is where it already was.
        let last = Cell::new(None);
        let show = Rc::downgrade(self);
        mouse.connect_motion(move |_, x, y| {
            let moved = last.replace(Some((x, y))).is_some_and(|at| at != (x, y));
            if let Some(show) = show.upgrade().filter(|_| moved) {
                show.show_bar();
            }
        });
        self.window.add_controller(mouse);
        self.window.set_cursor_from_name(Some("none"));

        // Nobody touches the computer meanwhile: its screen is not to sleep.
        let awake = self.window.application().map(|app| {
            let why = tr("A slideshow is playing");
            let cookie = app.inhibit(
                Some(&self.window),
                gtk::ApplicationInhibitFlags::IDLE,
                Some(&why),
            );
            (app, cookie)
        });
        let show = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            // Zero is what was refused.
            if let Some((app, cookie)) = awake.as_ref().filter(|(_, cookie)| *cookie != 0) {
                app.uninhibit(*cookie);
            }
            if let Some(show) = show.upgrade() {
                show.ahead.replace(None);
                show.mosaic.stop();
                show.player.replace(None);
                for timer in [&show.next, &show.hiding, &show.crediting] {
                    if let Some(timer) = timer.take() {
                        timer.remove();
                    }
                }
            }
            glib::Propagation::Proceed
        });
    }

    /// Goes to the photo `step` further, as soon as it is read.
    fn go(self: &Rc<Self>, step: isize, taking: u32) {
        if self.mode.get() == Mode::Mosaic {
            self.mosaic.step(step > 0);
            return;
        }
        if let Some(next) = self.next.take() {
            next.remove();
        }
        let count = self.paths.len();
        let place = beside(self.place.get(), step, count);
        self.place.set(place);
        let step = if step < 0 { -1 } else { 1 };
        self.step.set(step);
        let around = [step, -step].map(|step| self.paths[beside(place, step, count)].clone());
        let ready = self
            .ahead
            .borrow()
            .as_ref()
            .and_then(|ahead| ahead.show(&self.paths[place], false, around.to_vec()));
        self.waiting.set(ready.is_none());
        if let Some(photo) = ready {
            self.show(photo, taking);
        }
    }

    fn show(self: &Rc<Self>, photo: Read, taking: u32) {
        self.waiting.set(false);
        self.unread.set(0);
        let [one, other] = &self.frames;
        let frame = match self.stack.visible_child().as_ref() == Some(one.upcast_ref()) {
            true => other,
            false => one,
        };
        let moves = (self.mode.get() == Mode::Moving).then(|| Move {
            faces: photo.faces.clone(),
            turn: self.place.get(),
            // It still moves while the next one takes its place.
            lasts: (self.stays + Duration::from_millis(self.fade.into())).as_secs_f64(),
        });
        frame.show(&photo.picture, moves);
        self.seen.replace(Some(photo));
        self.told
            .set_reveal_child(self.place.get() == self.titled.get());
        let taken_at = self.taken_at[self.place.get()].as_deref();
        self.place_name.set_text(taken_at.unwrap_or_default());
        self.place_name.set_visible(taken_at.is_some());
        self.stack.set_transition_duration(taking);
        self.stack.set_visible_child(frame);
        self.left.set(self.stays);
        self.wait();
    }

    /// Plays the photos in another mode, from the one seen on.
    fn change(self: &Rc<Self>, mode: Mode) {
        self.show_bar();
        let before = self.mode.replace(mode);
        if before == mode {
            return;
        }
        self.modes[mode as usize].set_active(true);
        post(&self.sender, Message::SlideshowMode(mode));
        if mode == Mode::Mosaic {
            self.play_mosaic();
            return;
        }
        if before == Mode::Mosaic {
            if let Some(place) = self.mosaic.place() {
                self.place.set(place);
            }
            self.titled.set(self.place.get());
            self.mosaic.stop();
            self.go(0, QUICKLY);
            return;
        }
        self.titled.set(self.place.get());
        // The one awaited comes in the new mode by itself.
        if !self.waiting.get() {
            let seen = self.seen.borrow().clone();
            if let Some(photo) = seen {
                self.show(photo, QUICKLY);
            }
        }
    }

    /// Shows the photos together, from the one that was seen on.
    fn play_mosaic(self: &Rc<Self>) {
        if let Some(next) = self.next.take() {
            next.remove();
        }
        self.waiting.set(false);
        self.seen.replace(None);
        self.told.set_reveal_child(false);
        self.place_name.set_visible(false);
        if let Some(ahead) = self.ahead.borrow().as_ref() {
            ahead.forget();
        }
        let play = mosaic::Play {
            paths: self.paths.clone(),
            first: self.place.get(),
            seconds: self.stays.as_secs_f64(),
            title: self.title.clone(),
        };
        let show = Rc::downgrade(self);
        let read_photo = reader(self.mosaic_edge, self.kept_by.clone(), self.sender.clone());
        self.mosaic.play(play, read_photo, move |error| {
            if let Some(show) = show.upgrade() {
                post(&show.sender, Message::Notice(error));
                show.window.close();
            }
        });
        self.stack.set_transition_duration(QUICKLY);
        self.stack.set_visible_child(&self.mosaic);
    }

    /// Has the next photo come once this one was seen long enough.
    fn wait(self: &Rc<Self>) {
        if self.paused.get() || self.paths.len() == 1 {
            return;
        }
        self.since.set(Instant::now());
        let show = Rc::downgrade(self);
        let next = glib::timeout_add_local_once(self.left.get(), move || {
            if let Some(show) = show.upgrade() {
                show.next.replace(None);
                show.go(1, show.fade);
            }
        });
        if let Some(before) = self.next.replace(Some(next)) {
            before.remove();
        }
    }

    fn pause(self: &Rc<Self>) {
        let paused = !self.paused.get();
        self.paused.set(paused);
        let (icon, tooltip) = match paused {
            true => ("media-playback-start-symbolic", tr("Go on")),
            false => ("media-playback-pause-symbolic", tr("Pause")),
        };
        self.pause.set_icon_name(icon);
        self.pause
            .set_tooltip_text(Some(&tooltip_with_key(&tooltip, "space")));
        for frame in &self.frames {
            frame.set_paused(paused);
        }
        self.mosaic.set_paused(paused);
        self.hear();
        if paused {
            if let Some(next) = self.next.take() {
                next.remove();
                let left = self.left.get().saturating_sub(self.since.get().elapsed());
                self.left.set(left);
            }
        } else if !self.waiting.get() && self.mode.get() != Mode::Mosaic {
            self.wait();
        }
        // Otherwise nothing tells that the key was heard.
        self.show_bar();
    }

    /// Has the music start once it is ready, if there is any.
    fn play_music(self: &Rc<Self>) {
        let show = self.clone();
        glib::spawn_future_local(async move {
            let ready = gio::spawn_blocking(music::ready).await;
            // Closed meanwhile, it stays silent.
            if show.ahead.borrow().is_none() {
                return;
            }
            let player = match ready.expect("reading the list does not panic") {
                Ok(pieces) if pieces.is_empty() => return,
                Ok(pieces) => show.player_of(pieces),
                Err(error) => Err(error),
            };
            match player {
                Ok(player) => {
                    show.player.replace(Some(player));
                    show.sound.set_visible(true);
                }
                // The photos play all the same.
                Err(error) => post(&show.sender, Message::Log(error)),
            }
        });
    }

    fn player_of(self: &Rc<Self>, mut pieces: Vec<Piece>) -> Result<Player, String> {
        music::shuffle(&mut pieces);
        let (show, log) = (Rc::downgrade(self), self.sender.clone());
        Player::new(
            pieces,
            self.is_heard(),
            move |piece| {
                if let Some(show) = show.upgrade() {
                    show.give_credit(piece);
                }
            },
            move |error| post(&log, Message::Log(error)),
        )
    }

    fn is_heard(&self) -> bool {
        !self.muted.get() && !self.paused.get()
    }

    /// Plays or stops the music, as it is to be now.
    fn hear(&self) {
        if let Some(player) = self.player.borrow().as_ref() {
            player.set_playing(self.is_heard());
        }
    }

    /// Turns the music off, or on again.
    fn mute(self: &Rc<Self>) {
        if self.player.borrow().is_none() {
            return;
        }
        let muted = !self.muted.get();
        self.muted.set(muted);
        let (icon, tooltip) = match muted {
            true => ("audio-volume-muted-symbolic", tr("Turn the music on")),
            false => ("audio-volume-high-symbolic", tr("Turn the music off")),
        };
        self.sound.set_icon_name(icon);
        self.sound
            .set_tooltip_text(Some(&tooltip_with_key(&tooltip, "M")));
        self.hear();
        self.show_bar();
    }

    /// Tells for a while whose music it is, as its licence asks.
    fn give_credit(self: &Rc<Self>, piece: &Piece) {
        let title = linked(&piece.title, Some(&piece.page));
        let words = [
            glib::markup_escape_text(&tr("Music: {title}")).replace("{title}", &title),
            linked(&piece.artist, piece.artist_page.as_deref()),
            linked(&piece.licence, Some(&piece.terms)),
        ];
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
        lines.add_css_class("credit");
        for words in words {
            let line = gtk::Label::new(None);
            line.set_markup(&words);
            let show = Rc::downgrade(self);
            line.connect_activate_link(move |_, _| {
                // The browser comes over the photos: they wait.
                if let Some(show) = show.upgrade().filter(|show| !show.paused.get()) {
                    show.pause();
                }
                glib::Propagation::Proceed
            });
            line.set_xalign(0.0);
            line.set_wrap(true);
            line.set_max_width_chars(60);
            lines.append(&line);
        }
        self.credit.set_child(Some(&lines));
        self.credit.set_reveal_child(true);
        let show = Rc::downgrade(self);
        let crediting = glib::timeout_add_local_once(CREDIT_STAYS, move || {
            if let Some(show) = show.upgrade() {
                show.crediting.replace(None);
                let bar_seen = show.bar.reveals_child();
                show.credit.set_reveal_child(bar_seen);
            }
        });
        if let Some(before) = self.crediting.replace(Some(crediting)) {
            before.remove();
        }
    }

    /// Shows the bar and the pointer, for a while.
    fn show_bar(self: &Rc<Self>) {
        self.bar.set_reveal_child(true);
        self.credit.set_reveal_child(true);
        self.window.set_cursor(None);
        let show = Rc::downgrade(self);
        let hiding = glib::timeout_add_local_once(BAR_STAYS, move || {
            if let Some(show) = show.upgrade() {
                show.hiding.replace(None);
                show.bar.set_reveal_child(false);
                let begins = show.crediting.borrow().is_some();
                show.credit.set_reveal_child(begins);
                show.window.set_cursor_from_name(Some("none"));
            }
        });
        if let Some(before) = self.hiding.replace(Some(hiding)) {
            before.remove();
        }
    }
}

/// These words as a link to a page, when there is one, for a label.
fn linked(words: &str, page: Option<&str>) -> String {
    let words = glib::markup_escape_text(words);
    page.map_or(words.to_string(), |page| {
        let page = glib::markup_escape_text(page);
        format!("<a href=\"{page}\" title=\"{page}\">{words}</a>")
    })
}

/// The button of the bottom bar: a click plays as the last time, the arrow
/// beside it lists the modes. The one ticked is the state of the action.
pub fn button(sender: &Sender<Message>, mode: Mode) -> (adw::SplitButton, gio::SimpleAction) {
    let content = adw::ButtonContent::new();
    content.set_icon_name("media-playback-start-symbolic");
    content.set_label(&tr("Slideshow"));
    let button = adw::SplitButton::new();
    button.set_child(Some(&content));
    button.add_css_class("flat");
    button.add_css_class("slideshow");
    button.set_direction(gtk::ArrowType::Up);
    button.set_tooltip_text(Some(&tooltip_with_key(
        &tr(
            "Play the photos of this page on the whole screen; if several are selected, only those",
        ),
        KEY,
    )));
    button.set_dropdown_tooltip(&tr("Other ways to play the photos"));
    let modes = gio::SimpleAction::new_stateful(
        "mode",
        Some(glib::VariantTy::STRING),
        &mode.key().to_variant(),
    );
    let chosen = sender.clone();
    modes.connect_activate(move |_, key| {
        let mode = key.and_then(|key| Mode::of(key.str()?));
        post(&chosen, Message::PlaySlideshow(mode));
    });
    let actions = gio::SimpleActionGroup::new();
    actions.add_action(&modes);
    button.insert_action_group("slideshow", Some(&actions));
    let menu = gio::Menu::new();
    for mode in Mode::ALL {
        let action = format!("slideshow.mode::{}", mode.key());
        menu.append(Some(&mode.name()), Some(&action));
    }
    button.set_menu_model(Some(&menu));
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, Message::PlaySlideshow(None)));
    (button, modes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_list_tells_is_shown_as_it_is_written_and_leads_to_its_page() {
        assert_eq!(linked("Salt & <b>", None), "Salt &amp; &lt;b&gt;");
        assert_eq!(
            linked("Rain", Some("https://a.example/?a=1&b=\"")),
            "<a href=\"https://a.example/?a=1&amp;b=&quot;\" title=\"https://a.example/?a=1&amp;b=&quot;\">Rain</a>"
        );
    }

    #[test]
    fn the_photos_go_round() {
        assert_eq!(beside(0, 1, 3), 1);
        assert_eq!(beside(2, 1, 3), 0);
        assert_eq!(beside(0, -1, 3), 2);
        assert_eq!(beside(0, 1, 1), 0);
        assert_eq!(beside(0, 0, 3), 0);
    }

    #[test]
    fn the_fade_leaves_time_to_see_the_photo() {
        assert_eq!(fade(1), 333);
        assert_eq!(fade(USUAL_SECONDS), 900);
    }

    #[test]
    fn a_mode_is_found_again_by_its_key() {
        for mode in Mode::ALL {
            assert_eq!(Mode::of(mode.key()), Some(mode));
        }
        assert_eq!(Mode::of("other"), None);
    }
}
