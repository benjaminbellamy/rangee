//! The window that puts several photos in one picture, with a title, to copy
//! it, to keep it in a file or to save it in an album.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

use adw::prelude::*;
use async_channel::Sender;
use chrono::{NaiveDate, NaiveDateTime};
use gettextrs::gettext as tr;
use gtk::{cairo, gdk, gio, glib, graphene};
use rangee_core::describe::Describer;
use rangee_core::faces::FaceFinder;
use rangee_core::heif::Pixels;
use rangee_core::image_copy::CopyAs;
use rangee_core::mosaic::{self, Arrangement, Background, Heading, Photo, Place, arrange, jpeg_of};

use crate::account_window::field;
use crate::bell::day_said;
use crate::button_face::{dress_in_full, tooltip_with_key};
use crate::costs_window::in_letters;
use crate::heading::{self, Lines, Title};
use crate::memories::enough_said;
use crate::message::{Message, post};
use crate::move_window::{self, Purpose};
use crate::tasks;
use crate::window::{block_spinner, left_label, sparkle_spinner, texture_from};

pub const KEY: &str = "<Control><Shift>m";
/// How many photos a mosaic has at least, and at first.
pub const FEWEST: usize = 2;
const AT_FIRST: usize = 30;
/// And at most: thousands would take minutes and all the memory, to be seen
/// as dots.
const MOST: usize = 200;
/// The longer side of the picture made, in pixels, and how little of it is
/// lost: from 1 to 100.
const LONGEST: u32 = 6000;
const QUALITY: u8 = 95;
/// The longer side of the photos in the preview. The first are the largest.
const SEEN_LARGE: usize = 60;
const EDGES: [u32; 2] = [800, 360];
/// How many are read at once.
const READERS: usize = 4;
/// How wide the preview is laid out: it is then made to fit.
const PREVIEW: f64 = 1200.0;
/// How many other arrangements are looked at for one that differs.
const OTHERS: u64 = 12;
/// The room the title takes of its place, and how large its letters are,
/// next to the height of a bar and of a tile.
const ROOM: f64 = 0.86;
const IN_BAR: f64 = 0.42;
const IN_TILE: f64 = 0.24;

/// Where the title goes, in the order of the list.
const HEADINGS: [Heading; 3] = [Heading::Bar, Heading::Tile, Heading::None];

/// The backgrounds, in the order of the list.
const BACKGROUNDS: [Background; 2] = [Background::Black, Background::White];

/// The colour of a background, and the one of the letters on it.
fn colours(background: Background) -> [gdk::RGBA; 2] {
    match background {
        Background::Black => [gdk::RGBA::BLACK, gdk::RGBA::WHITE],
        Background::White => [gdk::RGBA::WHITE, gdk::RGBA::BLACK],
    }
}

/// A photo that can go in a mosaic.
pub struct Source {
    /// The file to look at.
    pub file: PathBuf,
    pub taken: Option<NaiveDateTime>,
    pub caption: String,
}

/// What the window is opened with.
pub struct Opening {
    /// The best first.
    pub photos: Vec<Source>,
    /// Whether the user selected them: all are then used, up to [`MOST`].
    pub chosen: bool,
    pub title: Title,
    pub copy_as: CopyAs,
    /// Whether rangée may look for faces.
    pub faces: bool,
    /// The albums the mosaic can go to, and those to offer first.
    pub albums: Vec<String>,
    pub first_albums: Vec<String>,
    /// The model that writes the caption, if one may.
    pub writer: Option<Describer>,
}

/// A mosaic to save in an album.
pub struct ToSave {
    pub album: String,
    pub title: String,
    pub caption: String,
    pub taken: NaiveDateTime,
    pub jpeg: Vec<u8>,
    /// Told how it went.
    pub told: Sender<String>,
}

/// What finds faces, or why it cannot: made with the first photo read, as it
/// takes a moment.
type Finder = Arc<OnceLock<Result<FaceFinder, String>>>;

/// A photo read: what its place depends on, and its picture.
type Seen = (Photo, gdk::Texture);

/// The photos arranged: their places in the list of the window.
struct Shown {
    photos: Vec<usize>,
    heading: Heading,
    arranged: Arrangement,
}

pub struct MosaicWindow {
    dialog: adw::Dialog,
    sender: Sender<Message>,
    /// The best first.
    photos: Vec<Source>,
    /// Those read so far; `None` for one that cannot be.
    read: RefCell<HashMap<usize, Option<Seen>>>,
    /// `None` when rangée may not look for faces.
    finder: Option<Finder>,
    shown: RefCell<Option<Shown>>,
    seed: Cell<u64>,
    /// Goes up when what is worked out is no longer wanted.
    round: Arc<AtomicU64>,
    /// How many pictures are being made.
    making: Cell<u32>,
    copy_as: CopyAs,
    albums: Vec<String>,
    first_albums: Vec<String>,
    preview: gtk::Picture,
    waiting: gtk::Box,
    said: gtk::Label,
    count: gtk::SpinButton,
    places: [gtk::CheckButton; 3],
    backgrounds: [gtk::CheckButton; 2],
    name: gtk::Entry,
    caption: gtk::Entry,
    writing: Writing,
    again: gtk::Button,
    save: gtk::Button,
    copy: gtk::Button,
    export: gtk::Button,
}

/// The button of the bottom bar.
pub fn button(sender: &Sender<Message>) -> gtk::Button {
    let button = gtk::Button::new();
    dress_in_full(&button, "rangee-mosaic-symbolic", &tr("Mosaic"));
    button.add_css_class("flat");
    button.set_margin_end(12);
    button.set_tooltip_text(Some(&tooltip_with_key(
        &tr(
            "Put the best photos of this page together in one picture, to print it or send it; if several are selected, only those",
        ),
        KEY,
    )));
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, Message::OpenMosaic));
    button
}

/// Days and months written with their names, in place of numbers. Anything
/// else is left as it is.
fn in_words(when: &str) -> String {
    let words = when.split(" – ").map(|part| {
        let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
        match (day(part), day(&format!("{part}-01"))) {
            (Some(day), _) => day_said(day),
            (None, Some(month)) => in_letters(month),
            _ => part.to_string(),
        }
    });
    words.collect::<Vec<_>>().join(" – ")
}

/// The two lines of the title, as large as a place of `size` allows, drawn
/// in its middle.
fn draw_title(
    widget: &impl IsA<gtk::Widget>,
    snapshot: &gtk::Snapshot,
    title: &Title,
    heading: Heading,
    letters: &gdk::RGBA,
    [width, height]: [f64; 2],
) {
    // A single line takes the heavy letters.
    let title = match title.name.is_empty() {
        true => Title {
            name: title.when.clone(),
            when: String::new(),
        },
        false => title.clone(),
    };
    let mut large = height
        * if heading == Heading::Bar {
            IN_BAR
        } else {
            IN_TILE
        };
    let lines = loop {
        let lines = Lines::centred(widget, &title, large, width * ROOM);
        if lines.size[1] <= height * ROOM || large < 1.0 {
            break lines;
        }
        large *= 0.9;
    };
    let at = [
        (width - lines.size[0]) / 2.0,
        (height - lines.size[1]) / 2.0,
    ];
    lines.draw(snapshot, at, letters);
}

/// The same as pixels, on the background.
fn title_pixels(
    widget: &impl IsA<gtk::Widget>,
    title: &Title,
    heading: Heading,
    background: Background,
    [width, height]: [u32; 2],
) -> Result<Pixels, String> {
    let snapshot = gtk::Snapshot::new();
    let size = [f64::from(width), f64::from(height)];
    let [ground, letters] = colours(background);
    let whole = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    snapshot.append_color(&ground, &whole);
    draw_title(widget, &snapshot, title, heading, &letters, size);
    let failed = |error: cairo::Error| error.to_string();
    let format = cairo::Format::Rgb24;
    let mut surface =
        cairo::ImageSurface::create(format, width as i32, height as i32).map_err(failed)?;
    if let Some(node) = snapshot.to_node() {
        node.draw(&cairo::Context::new(&surface).map_err(failed)?);
    }
    let line = surface.stride() as usize;
    let drawn = surface.data().map_err(|error| error.to_string())?;
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for row in drawn.chunks_exact(line) {
        for pixel in row[..width as usize * 4].as_chunks::<4>().0 {
            let [_, red, green, blue] = u32::from_ne_bytes(*pixel).to_be_bytes();
            rgb.extend([red, green, blue]);
        }
    }
    Ok(Pixels { width, height, rgb })
}

/// Reads photos for the preview and sends each, until `round` is over. With
/// a `finder`, looks for the eyes that are not to be cut.
fn read_photos(
    wanted: Vec<(usize, PathBuf)>,
    finder: Option<Finder>,
    round: (Arc<AtomicU64>, u64),
) -> async_channel::Receiver<(usize, Result<Seen, String>)> {
    let (sender, receiver) = async_channel::unbounded();
    thread::spawn(move || {
        let finder = finder.as_ref().map(|finder| {
            let made = finder.get_or_init(FaceFinder::new);
            made.as_ref()
        });
        let finder = match finder.transpose() {
            Ok(finder) => finder,
            Err(error) => {
                for (photo, _) in &wanted {
                    // Nobody listens any more once the window is closed.
                    let _ = sender.send_blocking((*photo, Err(error.clone())));
                }
                return;
            }
        };
        let next = AtomicUsize::new(0);
        let (current, round) = round;
        let read = || {
            while current.load(Ordering::Relaxed) == round
                && let Some((photo, path)) = wanted.get(next.fetch_add(1, Ordering::Relaxed))
            {
                let edge = EDGES[usize::from(*photo >= SEEN_LARGE)];
                let read = mosaic::read(path, edge, finder)
                    .map(|read| (read.photo, texture_from(read.picture)))
                    .map_err(|error| error.to_string());
                if sender.send_blocking((*photo, read)).is_err() {
                    return;
                }
            }
        };
        thread::scope(|scope| {
            for _ in 0..READERS {
                scope.spawn(read);
            }
        });
    });
    receiver
}

/// Another arrangement of these photos than `before`, with the seed it
/// comes from; the first one tried when they all are the same.
fn other(
    photos: &[Photo],
    heading: Heading,
    seed: u64,
    before: Option<&Arrangement>,
) -> Option<(u64, Arrangement)> {
    let tries = if before.is_some() { OTHERS } else { 1 };
    (seed..seed + tries)
        .filter_map(|seed| Some((seed, arrange(photos, heading, seed)?)))
        .find(|(_, arranged)| Some(arranged) != before)
}

fn margins(of: &impl IsA<gtk::Widget>, room: i32) {
    of.set_margin_top(room);
    of.set_margin_bottom(room);
    of.set_margin_start(room);
    of.set_margin_end(room);
}

/// A name above a control. Both say why it is there.
fn named(of: &gtk::Box, name: &str, control: &impl IsA<gtk::Widget>, why: &str) {
    let label = left_label(name, Some("heading"));
    label.set_tooltip_text(Some(why));
    control.set_tooltip_text(Some(why));
    let both = gtk::Box::new(gtk::Orientation::Vertical, 6);
    both.append(&label);
    both.append(control);
    of.append(&both);
}

/// Buttons of which one is on, the first at first.
fn radios<const COUNT: usize>(names: [String; COUNT]) -> [gtk::CheckButton; COUNT] {
    let buttons = names.map(|name| gtk::CheckButton::with_label(&name));
    for button in &buttons[1..] {
        button.set_group(Some(&buttons[0]));
    }
    buttons[0].set_active(true);
    buttons
}

fn boxed(way: gtk::Orientation, buttons: &[gtk::CheckButton]) -> gtk::Box {
    let all = gtk::Box::new(
        way,
        if way == gtk::Orientation::Vertical {
            2
        } else {
            18
        },
    );
    for button in buttons {
        all.append(button);
    }
    all
}

/// Which of them is on.
fn chosen(buttons: &[gtk::CheckButton]) -> usize {
    let on = buttons.iter().position(|button| button.is_active());
    on.expect("one of a group is on")
}

/// Calls this once each time another of them is chosen.
fn on_change(buttons: &[gtk::CheckButton], changed: impl Fn() + Clone + 'static) {
    for button in buttons {
        let changed = changed.clone();
        button.connect_toggled(move |button| {
            // The one that goes off tells it too.
            if button.is_active() {
                changed();
            }
        });
    }
}

/// The line below the caption, while a model writes it.
struct Writing {
    line: gtk::Box,
    spinner: gtk::DrawingArea,
    note: gtk::Label,
    stop: gtk::Button,
}

impl Writing {
    fn new() -> Self {
        let note = left_label("", Some("dim-label"));
        note.set_hexpand(true);
        note.set_wrap(true);
        note.set_width_chars(1);
        let stop = gtk::Button::new();
        dress_in_full(&stop, "media-playback-stop-symbolic", &tr("Stop"));
        stop.set_tooltip_text(Some(&tr(
            "You would rather write the caption yourself, or keep this one",
        )));
        let spinner = sparkle_spinner(20);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.append(&spinner);
        line.append(&note);
        line.append(&stop);
        line.set_visible(false);
        Writing {
            line,
            spinner,
            note,
            stop,
        }
    }

    fn told(&self, note: &str, waiting: bool) {
        self.note.set_text(note);
        self.spinner.set_visible(waiting);
        self.stop.set_visible(waiting);
        self.line.set_visible(!note.is_empty());
    }
}

/// What the captions of these photos say; nothing when they are too few.
fn said_of(photos: &[Source]) -> Vec<String> {
    enough_said(photos.iter().map(|photo| photo.caption.as_str())).unwrap_or_default()
}

impl MosaicWindow {
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &Sender<Message>, opening: Opening) {
        let Opening {
            photos,
            chosen,
            title,
            copy_as,
            faces,
            albums,
            first_albums,
            writer,
        } = opening;
        if let Err(error) = heading::add_fonts(parent) {
            post(sender, Message::Log(error));
        }
        let preview = gtk::Picture::new();
        preview.set_content_fit(gtk::ContentFit::Contain);
        preview.set_can_shrink(true);
        preview.set_hexpand(true);
        preview.set_vexpand(true);
        margins(&preview, 12);

        let all = photos.len().min(MOST);
        let first = if chosen { all } else { all.min(AT_FIRST) };
        let count = gtk::SpinButton::with_range(FEWEST as f64, all as f64, 1.0);
        count.set_value(first as f64);
        let places = radios([
            tr("In a bar below the photos"),
            tr("In a tile among the photos"),
            tr("No title"),
        ]);
        let backgrounds = radios([tr("Black"), tr("White")]);
        let name = field("", "");
        name.set_text(&title.name);
        let caption = field("", "");
        caption.set_text(&in_words(&title.when));
        let again = gtk::Button::new();
        dress_in_full(&again, "view-refresh-symbolic", &tr("Another arrangement"));
        again.set_tooltip_text(Some(&tr(
            "You do not like where the photos are: place the same ones differently",
        )));

        let side = gtk::Box::new(gtk::Orientation::Vertical, 18);
        margins(&side, 12);
        side.set_size_request(280, -1);
        // What is said below the caption does not push the picture away.
        side.set_hexpand(false);
        if !chosen {
            named(
                &side,
                &tr("Number of photos"),
                &count,
                &tr(
                    "Fewer photos are seen larger. The best ones are taken first: by your hearts, then by the automatic rating",
                ),
            );
        } else if photos.len() > MOST {
            let most = tr(
                "A mosaic holds {} photos at most: the best of those you selected are taken, by your hearts, then by the automatic rating",
            );
            let most = left_label(&most.replace("{}", &MOST.to_string()), None);
            most.set_wrap(true);
            // As wide as the fields: the room is for the preview.
            most.set_max_width_chars(1);
            side.append(&most);
        }
        named(
            &side,
            &tr("Title"),
            &name,
            &tr("So that those who see the mosaic know what it is about"),
        );
        named(
            &side,
            &tr("Caption"),
            &caption,
            &tr("Below the title: when and where it was, or a word for those who receive it"),
        );
        let writing = Writing::new();
        side.append(&writing.line);
        named(
            &side,
            &tr("Where the title goes"),
            &boxed(gtk::Orientation::Vertical, &places),
            &tr("A bar suits a picture to print, a tile leaves more room to the photos"),
        );
        named(
            &side,
            &tr("Background"),
            &boxed(gtk::Orientation::Horizontal, &backgrounds),
            &tr(
                "White suits a picture to print, and takes less ink. Black makes the colours stand out on a screen",
            ),
        );
        side.append(&again);

        let said = left_label("", None);
        said.set_hexpand(true);
        said.set_wrap(true);
        let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        waiting.append(&block_spinner(20));
        let save = gtk::Button::new();
        dress_in_full(&save, "folder-symbolic", &tr("Save to an album…"));
        save.set_tooltip_text(Some(&tr(
            "To keep the mosaic with your photos: it is then seen, shared, copied and backed up like them",
        )));
        let copy = gtk::Button::new();
        dress_in_full(&copy, "edit-copy-symbolic", &tr("Copy"));
        copy.set_tooltip_text(Some(&tr(
            "To paste the mosaic in a message or a document. Its size is the one of Settings, for copied images",
        )));
        let export = gtk::Button::new();
        dress_in_full(&export, "document-save-as-symbolic", &tr("Export…"));
        export.set_tooltip_text(Some(&tr(
            "To print the mosaic or send it: a JPEG file of 6,000 pixels, in the folder you choose",
        )));
        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        margins(&bottom, 12);
        for widget in [
            waiting.upcast_ref::<gtk::Widget>(),
            said.upcast_ref(),
            save.upcast_ref(),
            copy.upcast_ref(),
            export.upcast_ref(),
        ] {
            bottom.append(widget);
        }

        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&preview);
        body.append(&side);
        let bar = adw::ToolbarView::new();
        bar.add_top_bar(&adw::HeaderBar::new());
        bar.set_content(Some(&body));
        bar.add_bottom_bar(&bottom);
        let dialog = adw::Dialog::builder()
            .title(tr("Mosaic"))
            .content_width(1100)
            .content_height(760)
            .child(&bar)
            .build();

        let window = Rc::new(MosaicWindow {
            dialog,
            sender: sender.clone(),
            photos,
            read: RefCell::default(),
            finder: faces.then(Finder::default),
            shown: RefCell::default(),
            seed: Cell::new(1),
            round: Arc::default(),
            making: Cell::new(0),
            copy_as,
            albums,
            first_albums,
            preview,
            waiting,
            said,
            count,
            places,
            backgrounds,
            name,
            caption,
            writing,
            again,
            save,
            copy,
            export,
        });
        window.connect();
        window.arrange(false);
        if let Some(writer) = writer {
            window.have_caption_written(writer, &title, first);
        }
        window.dialog.present(Some(parent));
    }

    fn connect(self: &Rc<Self>) {
        let when = |act: fn(&Rc<Self>)| {
            let window: Weak<Self> = Rc::downgrade(self);
            move || {
                if let Some(window) = window.upgrade() {
                    act(&window);
                }
            }
        };
        let counted = when(|window| window.arrange(false));
        self.count.connect_value_changed(move |_| counted());
        for entry in [&self.name, &self.caption] {
            let typed = when(|window| window.titled());
            entry.connect_changed(move |_| typed());
        }
        let placed = when(|window| window.titled());
        on_change(&self.places, placed);
        let coloured = when(|window| window.show());
        on_change(&self.backgrounds, coloured);
        let asked = when(|window| window.arrange(true));
        self.again.connect_clicked(move |_| asked());
        let copied = when(|window| {
            glib::spawn_future_local(window.clone().copy());
        });
        self.copy.connect_clicked(move |_| copied());
        let exported = when(|window| {
            glib::spawn_future_local(window.clone().export());
        });
        self.export.connect_clicked(move |_| exported());
        let saved = when(|window| window.ask_album());
        self.save.connect_clicked(move |_| saved());
        // The window lasts until it is closed.
        let held = RefCell::new(Some(self.clone()));
        self.dialog.connect_closed(move |_| {
            if let Some(window) = held.take() {
                window.round.fetch_add(1, Ordering::Relaxed);
            }
        });
    }

    /// Has a model write the caption out of those of the first photos. What
    /// the user types meanwhile stays.
    fn have_caption_written(self: &Rc<Self>, writer: Describer, title: &Title, first: usize) {
        let said = said_of(&self.photos[..first]);
        if said.is_empty() {
            return;
        }
        let model = writer.model().to_string();
        let writes = tr("{model} writes a caption…").replace("{model}", &model);
        self.writing.told(&writes, true);
        let answer =
            tasks::spawn_write_caption(writer, title.name.clone(), title.when.clone(), said);
        // Closed, it takes no answer any more.
        let stopped = answer.clone();
        self.writing.stop.connect_clicked(move |_| {
            stopped.close();
        });
        let before = self.caption.text();
        let window = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let answer = answer.recv().await;
            let Some(window) = window.upgrade() else {
                return;
            };
            let note = match answer {
                _ if window.caption.text() != before => String::new(),
                Ok(Ok(Some(line))) => {
                    window.caption.set_text(&line);
                    tr("Written by {model}: change it if you like").replace("{model}", &model)
                }
                Ok(Ok(None)) => tr("{model} found no caption").replace("{model}", &model),
                Ok(Err(error)) => {
                    post(&window.sender, Message::Log(format!("{model}: {error}")));
                    tr("{model} does not answer").replace("{model}", &model)
                }
                // Stopped by the user.
                Err(_) => String::new(),
            };
            window.writing.told(&note, false);
        });
    }

    fn title(&self) -> Title {
        Title {
            name: self.name.text().trim().to_string(),
            when: self.caption.text().trim().to_string(),
        }
    }

    /// Where the title goes; nowhere when nothing is typed.
    fn heading(&self) -> Heading {
        let title = self.title();
        match title.name.is_empty() && title.when.is_empty() {
            true => Heading::None,
            false => HEADINGS[chosen(&self.places)],
        }
    }

    fn background(&self) -> Background {
        BACKGROUNDS[chosen(&self.backgrounds)]
    }

    /// The title or its place changed.
    fn titled(self: &Rc<Self>) {
        let arranged = self.shown.borrow().as_ref().map(|shown| shown.heading);
        match arranged {
            // The photos are still being read: what is typed by then counts.
            None => {}
            Some(heading) if heading == self.heading() => self.show(),
            Some(_) => self.arrange(false),
        }
    }

    /// Arranges as many photos as asked, `differently` from now or not.
    fn arrange(self: &Rc<Self>, differently: bool) {
        let round = self.round.fetch_add(1, Ordering::Relaxed) + 1;
        let window = self.clone();
        glib::spawn_future_local(async move {
            window.wait(true);
            if let Some(told) = window.arranged(round, differently).await {
                window.said.set_text(&told);
                window.wait(false);
            }
        });
    }

    /// What is told once it is done; `None` when something else was asked
    /// meanwhile.
    async fn arranged(self: &Rc<Self>, round: u64, differently: bool) -> Option<String> {
        let over = || self.round.load(Ordering::Relaxed) != round;
        let count = self.count.value_as_int() as usize;
        let photos = loop {
            // Another photo takes the place of one that cannot be read.
            let (photos, missing) = self.first(count);
            if missing.is_empty() {
                break photos;
            }
            let ready = photos.len() - missing.len();
            let wanted: Vec<_> = (missing.into_iter())
                .map(|photo| (photo, self.photos[photo].file.clone()))
                .collect();
            let coming = read_photos(wanted, self.finder.clone(), (self.round.clone(), round));
            let mut done = ready;
            while let Ok((photo, read)) = coming.recv().await {
                let read = read
                    .map_err(|error| post(&self.sender, Message::Log(error)))
                    .ok();
                self.read.borrow_mut().insert(photo, read);
                if over() {
                    return None;
                }
                done += 1;
                self.said.set_text(
                    &tr("Reading the photos: {done} of {all}")
                        .replace("{done}", &done.to_string())
                        .replace("{all}", &photos.len().to_string()),
                );
            }
        };
        if over() {
            return None;
        }
        if photos.len() < FEWEST {
            self.shown.replace(None);
            self.show();
            return Some(tr("These photos cannot be read"));
        }

        let placed: Vec<Photo> = {
            let read = self.read.borrow();
            let read = photos.iter().filter_map(|photo| read.get(photo)?.as_ref());
            read.map(|(photo, _)| *photo).collect()
        };
        let heading = self.heading();
        let before = self
            .shown
            .borrow()
            .as_ref()
            .map(|shown| shown.arranged.clone());
        let before = before.filter(|_| differently);
        let seed = self.seed.get() + u64::from(differently);
        let found = gio::spawn_blocking(move || other(&placed, heading, seed, before.as_ref()))
            .await
            .expect("arranging does not panic");
        if over() {
            return None;
        }
        let Some((seed, arranged)) = found else {
            return Some(tr("There is no other good arrangement of these photos"));
        };
        self.seed.set(seed);
        let unread = self
            .read
            .borrow()
            .values()
            .filter(|read| read.is_none())
            .count();
        self.shown.replace(Some(Shown {
            photos,
            heading,
            arranged,
        }));
        if heading != self.heading() {
            // Changed while the photos were being placed.
            self.arrange(false);
            return None;
        }
        self.show();
        Some(match unread {
            0 => String::new(),
            _ => tr("Photos left out, for they cannot be read: {}")
                .replace("{}", &unread.to_string()),
        })
    }

    /// The first photos that can be read, as many as that if there are, and
    /// those among them not read yet.
    fn first(&self, count: usize) -> (Vec<usize>, Vec<usize>) {
        let read = self.read.borrow();
        let photos: Vec<usize> = (0..self.photos.len())
            .filter(|photo| !matches!(read.get(photo), Some(None)))
            .take(count)
            .collect();
        let missing = photos.iter().copied();
        let missing = missing.filter(|photo| !read.contains_key(photo)).collect();
        (photos, missing)
    }

    /// Shows that something is being worked out. What is seen is then not
    /// what would be copied.
    fn wait(&self, waiting: bool) {
        self.waiting.set_visible(waiting || self.making.get() > 0);
        let ready = !waiting && self.shown.borrow().is_some();
        for button in [&self.again, &self.save, &self.copy, &self.export] {
            button.set_sensitive(ready);
        }
    }

    /// Draws the preview.
    fn show(&self) {
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return self.preview.set_paintable(gdk::Paintable::NONE);
        };
        let rect = |place: Place| {
            graphene::Rect::new(
                (place.left * PREVIEW) as f32,
                (place.top * PREVIEW) as f32,
                (place.width * PREVIEW) as f32,
                (place.height * PREVIEW) as f32,
            )
        };
        let snapshot = gtk::Snapshot::new();
        let whole = rect(Place {
            left: 0.0,
            top: 0.0,
            width: 1.0,
            height: shown.arranged.height,
        });
        let [ground, letters] = colours(self.background());
        snapshot.append_color(&ground, &whole);
        let read = self.read.borrow();
        for (photo, placed) in shown.photos.iter().zip(&shown.arranged.photos) {
            if let Some(Some((_, picture))) = read.get(photo) {
                let (place, part) = (placed.place, placed.part);
                let (width, height) = (place.width / part.width, place.height / part.height);
                // The whole photo, of which its place shows a part.
                let photo = Place {
                    left: place.left - part.left * width,
                    top: place.top - part.top * height,
                    width,
                    height,
                };
                snapshot.push_clip(&rect(place));
                let smooth = gtk::gsk::ScalingFilter::Trilinear;
                snapshot.append_scaled_texture(picture, smooth, &rect(photo));
                snapshot.pop();
            }
        }
        if let Some(place) = shown.arranged.title {
            let place = rect(place);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(place.x(), place.y()));
            let size = [f64::from(place.width()), f64::from(place.height())];
            draw_title(
                &self.preview,
                &snapshot,
                &self.title(),
                shown.heading,
                &letters,
                size,
            );
            snapshot.restore();
        }
        // A white picture on a light window, or a black one on a dark window,
        // would have no edge. It is not in the mosaic that is made.
        let edge = gtk::gsk::RoundedRect::from_rect(whole, 0.0);
        let grey = gdk::RGBA::new(0.5, 0.5, 0.5, 1.0);
        snapshot.append_border(&edge, &[2.0; 4], &[grey; 4]);
        self.preview.set_paintable(
            snapshot
                .to_paintable(Some(&graphene::Size::new(whole.width(), whole.height())))
                .as_ref(),
        );
    }

    /// Makes the whole picture, as a JPEG.
    async fn make(&self, longest: u32, quality: u8) -> Result<Vec<u8>, String> {
        let background = self.background();
        let (arranged, photos, title) = {
            let shown = self.shown.borrow();
            let shown = shown.as_ref().ok_or_else(|| tr("Nothing to copy yet"))?;
            let title = shown
                .arranged
                .title
                .map(|place| {
                    let [across, down] = place.pixels(shown.arranged.scale(longest));
                    let size = [across[1] - across[0], down[1] - down[0]];
                    title_pixels(
                        &self.preview,
                        &self.title(),
                        shown.heading,
                        background,
                        size,
                    )
                })
                .transpose()?;
            let photos: Vec<PathBuf> = (shown.photos.iter())
                .map(|photo| self.photos[*photo].file.clone())
                .collect();
            (shown.arranged.clone(), photos, title)
        };
        self.making.set(self.making.get() + 1);
        self.waiting.set_visible(true);
        self.said.set_text(&tr("Making the picture…"));
        let made = gio::spawn_blocking(move || {
            jpeg_of(
                &arranged,
                &photos,
                title.as_ref(),
                background,
                longest,
                quality,
            )
            .map_err(|error| error.to_string())
        })
        .await
        .expect("making the picture does not panic");
        self.making.set(self.making.get() - 1);
        self.waiting.set_visible(self.making.get() > 0);
        made
    }

    async fn copy(self: Rc<Self>) {
        self.copy.set_sensitive(false);
        let longest = self.copy_as.longest.unwrap_or(LONGEST).min(LONGEST);
        let made = self.make(longest, self.copy_as.quality).await;
        self.said.set_text(&match &made {
            Ok(_) => tr("The mosaic is copied: paste it where you want"),
            Err(error) => error.clone(),
        });
        self.copy.set_sensitive(true);
        if let Ok(jpeg) = made {
            let path = PathBuf::from("mosaic.jpg");
            let result = Ok(Some(jpeg));
            post(&self.sender, Message::ImageToCopy { path, result });
        }
    }

    fn ask_album(self: &Rc<Self>) {
        let window = self.clone();
        move_window::ask(
            &self.dialog,
            Purpose::Mosaic,
            self.albums.clone(),
            self.first_albums.clone(),
            false,
            move |album| {
                if let Some(album) = album {
                    glib::spawn_future_local(window.clone().save(album));
                }
            },
        );
    }

    async fn save(self: Rc<Self>, album: String) {
        self.save.set_sensitive(false);
        // Of the photos seen when asked: others may be arranged meanwhile.
        let taken = self.shown.borrow().as_ref().and_then(|shown| {
            let photos = shown.photos.iter().map(|photo| &self.photos[*photo]);
            photos.filter_map(|photo| photo.taken).max()
        });
        let title = self.title();
        let told = match self.make(LONGEST, QUALITY).await {
            Ok(jpeg) => {
                let (sender, receiver) = async_channel::bounded(1);
                let to_save = ToSave {
                    album,
                    title: title.name,
                    caption: title.when,
                    taken: taken.unwrap_or_else(|| chrono::Local::now().naive_local()),
                    jpeg,
                    told: sender,
                };
                post(&self.sender, Message::SaveMosaic(Box::new(to_save)));
                receiver.recv().await.unwrap_or_default()
            }
            Err(error) => error,
        };
        self.save.set_sensitive(true);
        self.said.set_text(&told);
    }

    async fn export(self: Rc<Self>) {
        let name = self.name.text().trim().replace('/', "-");
        let name = if name.is_empty() { tr("Mosaic") } else { name };
        let dialog = gtk::FileDialog::builder()
            .title(tr("Export the mosaic"))
            .initial_name(format!("{name}.jpg"))
            .modal(true)
            .build();
        let parent = self.dialog.root().and_downcast::<gtk::Window>();
        // An error here is the user closing the dialog.
        let Ok(file) = dialog.save_future(parent.as_ref()).await else {
            return;
        };
        self.export.set_sensitive(false);
        let to = file.parse_name();
        let done = match self.make(LONGEST, QUALITY).await {
            Ok(jpeg) => {
                let size = glib::format_size(jpeg.len() as u64);
                let flags = gio::FileCreateFlags::NONE;
                match file.replace_contents_future(jpeg, None, false, flags).await {
                    Ok(_) => tr("Saved in {}").replace("{}", &format!("{to} ({size})")),
                    Err((_, error)) => format!("{to}: {error}"),
                }
            }
            Err(error) => error,
        };
        self.export.set_sensitive(true);
        self.said.set_text(&done);
        // Said below as well: the window may be closed by now.
        post(&self.sender, Message::Notice(done));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_days_of_the_caption_are_written_with_their_names() {
        let of = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap();
        assert_eq!(in_words("2026-03-28"), day_said(of(2026, 3, 28)));
        assert_eq!(
            in_words("2026-03 – 2027-01"),
            format!(
                "{} – {}",
                in_letters(of(2026, 3, 1)),
                in_letters(of(2027, 1, 1))
            )
        );
        for kept in ["2024", "12 photos", "Two days – by the sea", ""] {
            assert_eq!(in_words(kept), kept);
        }
    }

    #[test]
    fn a_caption_is_asked_only_of_photos_that_say_enough() {
        let photos = |captions: &[&str]| -> Vec<Source> {
            let of = |caption: &&str| Source {
                file: PathBuf::new(),
                taken: None,
                caption: caption.to_string(),
            };
            captions.iter().map(of).collect()
        };
        let said = said_of(&photos(&["A pier", "", "A tent", "A pier", "A lake"]));
        assert_eq!(said, ["A pier", "A tent", "A lake"]);
        assert!(said_of(&photos(&["A pier", "", "A pier", "A tent"])).is_empty());
    }

    #[test]
    fn another_arrangement_differs_from_the_one_shown_or_there_is_none() {
        let photo = |shape| Photo { shape, kept: None };
        let shapes = [1.5, 0.67, 1.5, 1.33, 1.0, 1.5, 0.75, 1.5].map(photo);
        let (seed, first) = other(&shapes, Heading::Bar, 1, None).unwrap();
        assert_eq!(seed, 1);
        let (seed, second) = other(&shapes, Heading::Bar, 2, Some(&first)).unwrap();
        assert!(seed > 1 && second != first);

        // Alone, a photo has one place only.
        let (_, alone) = other(&[photo(1.5)], Heading::None, 1, None).unwrap();
        assert_eq!(other(&[photo(1.5)], Heading::None, 2, Some(&alone)), None);
    }
}
