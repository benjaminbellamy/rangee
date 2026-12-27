//! The numbers at the top of the home page: whether the photos are safe,
//! how many the active drive holds, how many can be reached and how many
//! there are, the room of the disks, what the active working drive holds,
//! and which of its photos wait to be thrown away.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use rangee_core::tally::{Counts, Followed, Room, Tally};

use crate::button_face;
use crate::message::{Message, post};
use crate::place::{Place, Section};

/// How long the numbers take to roll to what they are, and how long they
/// wait the first time, for the page to be there.
const ROLL: Duration = Duration::from_millis(1100);
const FIRST_WAIT: Duration = Duration::from_millis(500);

const GAP: i32 = 10;
/// The least width of the tiles: all go on one row of a usual window.
const LARGE_WIDTH: i32 = 200;
const COUNT_WIDTH: i32 = 132;

pub const STYLE: &str = "
.dash-tile { padding: 12px 16px; }
.dash-number { font-size: 30px; font-weight: 300; font-feature-settings: \"tnum\"; }
.dash-count { font-size: 18px; font-weight: 700; font-feature-settings: \"tnum\"; }
button.dash-link.flat { padding: 0; min-height: 0; min-width: 0; font-weight: normal; color: var(--accent-color); }
.dash-icon { border-radius: 999px; min-width: 32px; min-height: 32px; }
.dash-blue { color: oklab(from var(--accent-blue) var(--standalone-color-oklab)); background-color: alpha(var(--accent-blue), 0.16); }
.dash-purple { color: oklab(from var(--accent-purple) var(--standalone-color-oklab)); background-color: alpha(var(--accent-purple), 0.16); }
.dash-teal { color: oklab(from var(--accent-teal) var(--standalone-color-oklab)); background-color: alpha(var(--accent-teal), 0.16); }
.dash-green { color: oklab(from var(--accent-green) var(--standalone-color-oklab)); background-color: alpha(var(--accent-green), 0.16); }
.dash-orange { color: oklab(from var(--accent-orange) var(--standalone-color-oklab)); background-color: alpha(var(--accent-orange), 0.16); }
.dash-yellow { color: oklab(from var(--accent-yellow) var(--standalone-color-oklab)); background-color: alpha(var(--accent-yellow), 0.22); }
.dash-pink { color: oklab(from var(--accent-pink) var(--standalone-color-oklab)); background-color: alpha(var(--accent-pink), 0.16); }
.dash-red { color: oklab(from var(--accent-red) var(--standalone-color-oklab)); background-color: alpha(var(--accent-red), 0.16); }
.dash-none { background-color: alpha(currentColor, 0.08); }
";

/// The numbers that roll, in this order.
const PHOTOS: usize = 0;
const ON_ACTIVE: usize = 1;
const WITHIN_REACH: usize = 2;
const ROOM_PHOTOS: usize = 3;
const ROOM_TOTAL: usize = 4;
const ROOM_FREE: usize = 5;
const COUNTS: usize = 6;
const NUMBERS: usize = COUNTS + 6;

type Numbers = [f64; NUMBERS];

fn numbers_of(tally: &Tally, counts: &Counts) -> Numbers {
    [
        tally.photos as f64,
        tally.on_active as f64,
        tally.within_reach as f64,
        tally.room.photos as f64,
        tally.room.total as f64,
        tally.room.free as f64,
        counts.albums as f64,
        counts.cameras as f64,
        counts.lenses as f64,
        counts.countries as f64,
        counts.faces as f64,
        counts.keywords as f64,
    ]
}

/// A number with its thousands set apart.
fn grouped(number: f64) -> String {
    let digits = (number.round() as u64).to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('\u{202f}');
        }
        text.push(digit);
    }
    text
}

/// How far the roll is after a share of its time: fast, then slower.
fn rolled(share: f64) -> f64 {
    1.0 - (1.0 - share.clamp(0.0, 1.0)).powi(3)
}

/// The colour, the icon and the words for how far a part of the rule is
/// followed by `photos` photos.
fn standing(followed: Followed, photos: usize) -> (&'static str, &'static str, String) {
    const LATE: (&str, &str) = ("dash-yellow", "document-open-recent-symbolic");
    if photos == 0 {
        return (
            "dash-none",
            "content-loading-symbolic",
            tr("no photo known yet"),
        );
    }
    if followed.lacking == 0 {
        return (
            "dash-green",
            "object-select-symbolic",
            tr("all your photos"),
        );
    }
    let Some(days) = followed.behind else {
        return ("dash-red", "dialog-warning-symbolic", tr("never"));
    };
    let late = |number: i32, one: String| (LATE.0, LATE.1, one.replace("{}", &number.to_string()));
    match days {
        ..=0 => late(
            followed.lacking as i32,
            ngettext(
                "{} photo without",
                "{} photos without",
                followed.lacking as u32,
            ),
        ),
        1..14 => late(
            days,
            ngettext("not for {} day", "not for {} days", days as u32),
        ),
        14..61 => late(
            days / 7,
            ngettext("not for {} week", "not for {} weeks", days as u32 / 7),
        ),
        61..731 => late(
            days / 30,
            ngettext("not for {} month", "not for {} months", days as u32 / 30),
        ),
        _ => late(
            days / 365,
            ngettext("not for {} year", "not for {} years", days as u32 / 365),
        ),
    }
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    for class in classes {
        label.add_css_class(class);
    }
    label
}

fn round_icon(icon: &str, colour: &str) -> gtk::Image {
    let image = gtk::Image::from_icon_name(icon);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    image.add_css_class("dash-icon");
    image.add_css_class(colour);
    image
}

/// A tile that can be pressed.
fn tile(sender: &Sender<Message>, tooltip: &str, message: fn() -> Message) -> gtk::Button {
    let tile = gtk::Button::new();
    tile.add_css_class("card");
    tile.add_css_class("dash-tile");
    tile.set_tooltip_text(Some(tooltip));
    let sender = sender.clone();
    tile.connect_clicked(move |_| post(&sender, message()));
    tile
}

/// A large number and its name, over a bar and a line of details.
struct Large {
    number: gtk::Label,
    name: gtk::Label,
    bar: gtk::DrawingArea,
    details: gtk::Label,
}

impl Large {
    /// `shares` gives what each part of the bar takes of it, from the start,
    /// and how strong its colour is.
    fn new(
        tile: &gtk::Button,
        name: &str,
        shares: impl Fn() -> Vec<(f64, BarColour)> + 'static,
    ) -> Large {
        let number = label("0", &["dash-number"]);
        let what = label(name, &["heading", "dim-label"]);
        what.set_valign(gtk::Align::Baseline);
        number.set_valign(gtk::Align::Baseline);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.append(&number);
        line.append(&what);
        let bar = gtk::DrawingArea::new();
        bar.set_content_height(8);
        bar.set_hexpand(true);
        bar.set_draw_func(move |bar, context, width, height| {
            let drawn = draw_bar(bar, context, f64::from(width), f64::from(height), &shares());
            debug_assert!(drawn.is_ok(), "{drawn:?}");
        });
        let details = label("", &["caption", "dim-label"]);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_valign(gtk::Align::Center);
        content.append(&line);
        content.append(&bar);
        content.append(&details);
        tile.set_child(Some(&content));
        Large {
            number,
            name: what,
            bar,
            details,
        }
    }
}

#[derive(Clone, Copy)]
enum BarColour {
    /// The main colour of the theme.
    Accent,
    /// The same, lighter.
    LightAccent,
    /// The colour of the text, lighter.
    Grey,
}

fn draw_bar(
    bar: &gtk::DrawingArea,
    context: &gtk::cairo::Context,
    width: f64,
    height: f64,
    shares: &[(f64, BarColour)],
) -> Result<(), gtk::cairo::Error> {
    let radius = height / 2.0;
    context.arc(radius, radius, radius, PI / 2.0, 1.5 * PI);
    context.arc(width - radius, radius, radius, 1.5 * PI, 2.5 * PI);
    context.close_path();
    context.clip();
    let text = bar.color();
    context.set_source_color(&text.with_alpha(0.12));
    context.paint()?;
    let mut from = 0.0;
    for &(share, colour) in shares {
        let accent = adw::StyleManager::default().accent_color_rgba();
        let colour = match colour {
            BarColour::Accent => accent,
            BarColour::LightAccent => accent.with_alpha(0.45),
            BarColour::Grey => text.with_alpha(0.4),
        };
        context.set_source_color(&colour);
        context.rectangle(from * width, 0.0, share * width, height);
        context.fill()?;
        from += share;
    }
    Ok(())
}

/// One part of the rule: its icon, and how far it is followed.
struct Rule {
    icon: gtk::Image,
    said: gtk::Label,
    line: gtk::Box,
    meaning: String,
}

impl Rule {
    fn show(&self, followed: Followed, photos: usize) {
        let (colour, icon, words) = standing(followed, photos);
        self.icon.set_icon_name(Some(icon));
        self.icon.set_css_classes(&["dash-icon", colour]);
        self.said.set_label(&words);
        // Whole when the tile is too narrow for it.
        self.line
            .set_tooltip_text(Some(&format!("{}\n{words}", self.meaning)));
    }
}

/// The numbers on their way from what was shown to what is.
struct Roll {
    from: Numbers,
    to: Numbers,
    started: Instant,
    rolling: bool,
}

struct Tiles {
    rules: [Rule; 3],
    photos: Large,
    room: Large,
    counts: Vec<(gtk::Button, gtk::Label, gtk::Label)>,
    shown: Rc<Cell<Numbers>>,
    roll: RefCell<Roll>,
    first: Cell<bool>,
}

/// The photos that wait for a step of their throwing away: how many, and
/// what can be done with them. Shown while there are some.
struct Waiting {
    tile: gtk::Box,
    number: gtk::Label,
    name: gtk::Label,
}

/// A button of such a tile: its icon, its words, its tooltip, and what it
/// asks.
type Action = (&'static str, String, String, fn() -> Message);

impl Waiting {
    fn new(sender: &Sender<Message>, icon: (&str, &str), actions: [Action; 2]) -> Waiting {
        let number = label("", &["dash-count"]);
        let name = label("", &["caption", "dim-label"]);
        let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
        words.set_valign(gtk::Align::Center);
        words.set_hexpand(true);
        words.append(&number);
        words.append(&name);
        let tile = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        tile.add_css_class("card");
        tile.add_css_class("dash-tile");
        tile.set_hexpand(true);
        tile.append(&round_icon(icon.0, icon.1));
        tile.append(&words);
        for (icon, said, tooltip, message) in actions {
            let button = gtk::Button::new();
            button_face::dress(&button, icon, &said);
            button.set_tooltip_text(Some(&tooltip));
            button.set_valign(gtk::Align::Center);
            let sender = sender.clone();
            button.connect_clicked(move |_| post(&sender, message()));
            tile.append(&button);
        }
        Waiting { tile, number, name }
    }

    /// Makes of what the photos are a link to them.
    fn leading_to(
        self,
        sender: &Sender<Message>,
        tooltip: &str,
        message: fn() -> Message,
    ) -> Waiting {
        let Some(words) = self.name.parent().and_downcast::<gtk::Box>() else {
            return self;
        };
        words.remove(&self.name);
        self.name.remove_css_class("dim-label");
        let link = gtk::Button::builder()
            .child(&self.name)
            .halign(gtk::Align::Start)
            .tooltip_text(tooltip)
            .build();
        link.add_css_class("flat");
        link.add_css_class("dash-link");
        let sender = sender.clone();
        link.connect_clicked(move |_| post(&sender, message()));
        words.append(&link);
        self
    }

    fn show(&self, count: usize, name: &str) {
        self.number.set_label(&grouped(count as f64));
        self.name.set_label(name);
        self.tile.set_visible(count > 0);
    }
}

pub struct Dashboard {
    pub root: gtk::Box,
    marked: Waiting,
    trashed: Waiting,
    tiles: Rc<Tiles>,
}

/// The share of `part` in `whole`.
fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl Dashboard {
    pub fn new(sender: &Sender<Message>) -> Dashboard {
        let shown = Rc::new(Cell::new([0.0; NUMBERS]));

        let safe = tile(
            sender,
            &tr("The 3-2-1 rule: three copies, on two kinds of disk, one kept somewhere else"),
            || Message::ShowRule,
        );
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 7);
        lines.set_valign(gtk::Align::Center);
        let rules = [
            (
                tr("3 copies"),
                tr("Each photo is on three disks. Two folders of the same disk count as one."),
            ),
            (
                tr("2 kinds of disk"),
                tr("Each photo is on two kinds of disk: inside the computer, plugged in, or on the network"),
            ),
            (
                tr("1 somewhere else"),
                tr("Each photo is on a drive kept somewhere else. Say which one under More, on its card."),
            ),
        ]
        .map(|(name, meaning)| {
            let icon = round_icon("content-loading-symbolic", "dash-none");
            let said = label("", &["caption", "dim-label"]);
            let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
            words.set_valign(gtk::Align::Center);
            words.append(&label(&name, &["heading"]));
            words.append(&said);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            line.append(&icon);
            line.append(&words);
            lines.append(&line);
            Rule {
                icon,
                said,
                line,
                meaning,
            }
        });
        safe.set_child(Some(&lines));
        safe.set_size_request(LARGE_WIDTH, -1);

        let photos_tile = tile(
            sender,
            &format!(
                "{}\n{}",
                tr("See all the photos of the active working drive"),
                tr(
                    "Under them, the photos of the drives connected now, then those of all the drives known, also those that are away. Each photo counts once."
                )
            ),
            || Message::Go(Place::Timeline),
        );
        photos_tile.set_size_request(LARGE_WIDTH, -1);
        let numbers = shown.clone();
        let photos = Large::new(&photos_tile, &tr("photos on the active drive"), move || {
            let shown = numbers.get();
            let all = shown[PHOTOS];
            let others = shown[WITHIN_REACH] - shown[ON_ACTIVE];
            vec![
                (share(shown[ON_ACTIVE], all), BarColour::Accent),
                (share(others, all), BarColour::LightAccent),
            ]
        });
        // On two lines beside the number: on one, the tile would be so wide
        // that the small ones would no longer fit on its row.
        photos.name.set_wrap(true);
        photos.name.set_lines(2);
        photos.name.set_max_width_chars(14);
        photos.name.set_valign(gtk::Align::Center);

        let room_tile = tile(
            sender,
            &tr("The room of all your drives, as it was when each was last connected"),
            || Message::ShowRoom,
        );
        room_tile.set_size_request(LARGE_WIDTH, -1);
        let numbers = shown.clone();
        let room = Large::new(&room_tile, &tr("free"), move || {
            let shown = numbers.get();
            let total = shown[ROOM_TOTAL];
            let others = total - shown[ROOM_FREE] - shown[ROOM_PHOTOS];
            vec![
                (share(shown[ROOM_PHOTOS], total), BarColour::Accent),
                (share(others, total), BarColour::Grey),
            ]
        });

        let grid = gtk::Grid::new();
        grid.set_row_spacing(GAP as u32);
        grid.set_column_spacing(GAP as u32);
        grid.set_row_homogeneous(true);
        grid.set_column_homogeneous(true);
        let mut counts = Vec::new();
        for (index, (icon, colour, tooltip, message)) in [
            (
                "folder-pictures-symbolic",
                "dash-blue",
                tr("See the albums in the left panel"),
                (|| Message::ShowSection(Section::Albums)) as fn() -> Message,
            ),
            (
                "camera-photo-symbolic",
                "dash-purple",
                tr("See the cameras in the left panel"),
                || Message::ShowSection(Section::Cameras),
            ),
            (
                "rangee-lens-symbolic",
                "dash-teal",
                tr("See the lenses in the left panel, under their cameras"),
                || Message::ShowSection(Section::Cameras),
            ),
            (
                "mark-location-symbolic",
                "dash-green",
                tr("See the countries in the left panel"),
                || Message::ShowSection(Section::Places),
            ),
            (
                "avatar-default-symbolic",
                "dash-orange",
                tr("See the people of your photos"),
                || Message::Go(Place::People),
            ),
            (
                "rangee-keyword-symbolic",
                "dash-pink",
                tr("See the keywords in the left panel"),
                || Message::ShowSection(Section::Keywords),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let button = tile(sender, &tooltip, message);
            button.set_size_request(COUNT_WIDTH, -1);
            let number = label("0", &["dash-count"]);
            let name = label("", &["caption", "dim-label"]);
            let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
            words.set_valign(gtk::Align::Center);
            words.append(&number);
            words.append(&name);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            line.append(&round_icon(icon, colour));
            line.append(&words);
            button.set_child(Some(&line));
            grid.attach(&button, index as i32 % 3, index as i32 / 3, 1, 1);
            counts.push((button, number, name));
        }

        // Three of the same width, so that in a narrow window, where the six
        // small ones go under them in rows of three, all are in line.
        let large = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        large.set_homogeneous(true);
        for tile in [&safe, &photos_tile, &room_tile] {
            tile.set_hexpand(true);
            large.append(tile);
        }
        let in_rows = || {
            let rows = adw::WrapBox::new();
            rows.set_child_spacing(GAP);
            rows.set_line_spacing(GAP);
            rows.set_justify(adw::JustifyMode::Fill);
            rows.set_justify_last_line(true);
            rows
        };
        let numbers = in_rows();
        numbers.append(&large);
        numbers.append(&grid);
        let marked = Waiting::new(
            sender,
            ("user-trash-symbolic", "dash-yellow"),
            [
                (
                    "user-trash-symbolic",
                    tr("Move all to trash"),
                    tr(
                        "Move the marked photos of all the albums to the trash of their album, from where they can be restored",
                    ),
                    || Message::TrashAllMarked,
                ),
                (
                    "edit-undo-symbolic",
                    tr("Unmark all"),
                    tr(
                        "Take the mark away from every marked photo of the active working drive: none is moved to the trash",
                    ),
                    || Message::UnmarkAllMarked,
                ),
            ],
        );
        let trashed = Waiting::new(
            sender,
            ("user-trash-full-symbolic", "dash-red"),
            [
                (
                    "edit-undo-symbolic",
                    tr("Restore all"),
                    tr("Put every photo in the trash back where it was in its album"),
                    || Message::RestoreAllTrashed,
                ),
                (
                    "user-trash-full-symbolic",
                    tr("Empty the trash…"),
                    tr(
                        "Delete for good every photo in the trash of the albums, after a question: they cannot be taken back afterwards",
                    ),
                    || Message::EmptyAllTrashes,
                ),
            ],
        )
        .leading_to(
            sender,
            &tr("See the photos in the trash of all the albums, put them back or delete them for good"),
            || Message::ShowAllTrashes,
        );
        let throwing = in_rows();
        throwing.append(&marked.tile);
        throwing.append(&trashed.tile);
        let root = gtk::Box::new(gtk::Orientation::Vertical, GAP);
        root.append(&numbers);
        root.append(&throwing);

        let tiles = Rc::new(Tiles {
            rules,
            photos,
            room,
            counts,
            shown,
            roll: RefCell::new(Roll {
                from: [0.0; NUMBERS],
                to: [0.0; NUMBERS],
                started: Instant::now(),
                rolling: false,
            }),
            first: Cell::new(true),
        });
        let dashboard = Dashboard {
            root,
            marked,
            trashed,
            tiles,
        };
        dashboard.show_waiting(&Counts::default());
        dashboard
    }

    fn show_waiting(&self, counts: &Counts) {
        self.marked.show(
            counts.marked,
            &ngettext(
                "photo marked for the trash",
                "photos marked for the trash",
                counts.marked as u32,
            ),
        );
        self.trashed.show(
            counts.trashed,
            &format!(
                "{} — {}",
                ngettext(
                    "photo in the trash",
                    "photos in the trash",
                    counts.trashed as u32
                ),
                glib::format_size(counts.trashed_bytes)
            ),
        );
        // Without either, no empty line is left under the numbers.
        if let Some(line) = self.marked.tile.parent() {
            line.set_visible(counts.marked + counts.trashed > 0);
        }
    }

    /// Shows what the drives hold, and what the active one does: `None`
    /// when no drive is active.
    pub fn show(&self, tally: &Tally, counts: Option<&Counts>) {
        let tiles = &self.tiles;
        for (rule, followed) in
            tiles
                .rules
                .iter()
                .zip([tally.three_copies, tally.two_kinds, tally.one_elsewhere])
        {
            rule.show(followed, tally.photos);
        }
        let held = counts.copied().unwrap_or_default();
        self.show_waiting(&held);
        let to = numbers_of(tally, &held);
        for ((button, ..), number) in tiles.counts.iter().zip(&to[COUNTS..]) {
            button.set_sensitive(*number > 0.0);
        }
        tiles.photos.tile_sensitive(counts.is_some());
        let animated = self.root.settings().is_gtk_enable_animations();
        let first = tiles.first.replace(false);
        {
            let mut roll = tiles.roll.borrow_mut();
            if roll.to == to && !first {
                return;
            }
            roll.from = tiles.shown.get();
            roll.to = to;
            roll.started = Instant::now() + if first { FIRST_WAIT } else { Duration::ZERO };
            if !animated {
                drop(roll);
                tiles.draw(to);
                return;
            }
            if std::mem::replace(&mut roll.rolling, true) {
                return;
            }
        }
        let rolling = tiles.clone();
        self.root.add_tick_callback(move |_, _| rolling.roll());
    }
}

impl Large {
    fn tile_sensitive(&self, sensitive: bool) {
        if let Some(tile) = self.number.ancestor(gtk::Button::static_type()) {
            tile.set_sensitive(sensitive);
        }
    }
}

impl Tiles {
    /// Shows the numbers where they are by now.
    fn roll(&self) -> glib::ControlFlow {
        let mut roll = self.roll.borrow_mut();
        let time = roll.started.elapsed().as_secs_f64() / ROLL.as_secs_f64();
        let share = rolled(time);
        self.draw(std::array::from_fn(|index| {
            roll.from[index] + (roll.to[index] - roll.from[index]) * share
        }));
        if time < 1.0 {
            return glib::ControlFlow::Continue;
        }
        roll.rolling = false;
        glib::ControlFlow::Break
    }

    fn draw(&self, numbers: Numbers) {
        self.shown.set(numbers);
        self.photos.number.set_label(&grouped(numbers[ON_ACTIVE]));
        self.photos.details.set_label(&format!(
            "{} {}\n{} {}",
            grouped(numbers[WITHIN_REACH]),
            tr("within reach now"),
            grouped(numbers[PHOTOS]),
            tr("known in all")
        ));
        let bytes = |index: usize| glib::format_size(numbers[index] as u64);
        self.room.number.set_label(&bytes(ROOM_FREE));
        self.room.details.set_label(&format!(
            "{} {}, {} {}",
            tr("of"),
            bytes(ROOM_TOTAL),
            bytes(ROOM_PHOTOS),
            tr("of photos")
        ));
        self.photos.bar.queue_draw();
        self.room.bar.queue_draw();
        for (index, (_, number, name)) in self.counts.iter().enumerate() {
            let count = numbers[COUNTS + index];
            number.set_label(&grouped(count));
            name.set_label(&count_name(index, count.round() as u32));
        }
    }
}

/// What the counts are of, in the order of the tiles.
fn count_name(index: usize, count: u32) -> String {
    match index {
        0 => ngettext("album", "albums", count),
        1 => ngettext("camera", "cameras", count),
        2 => ngettext("lens", "lenses", count),
        3 => ngettext("country", "countries", count),
        4 => ngettext("face", "faces", count),
        _ => ngettext("keyword", "keywords", count),
    }
}

/// What is told of the 3-2-1 rule when its tile is pressed.
pub fn rule_details(tally: &Tally) -> String {
    let photos = |count: usize| {
        format!(
            "{} {}",
            grouped(count as f64),
            ngettext("photo", "photos", count as u32)
        )
    };
    let lines = [
        (tr("With one copy only:"), tally.by_copies[0]),
        (tr("With two copies:"), tally.by_copies[1]),
        (tr("With three copies or more:"), tally.by_copies[2]),
        (tr("On one kind of disk only:"), tally.two_kinds.lacking),
        (
            tr("Without a copy somewhere else:"),
            tally.one_elsewhere.lacking,
        ),
    ];
    let lines: Vec<String> = lines
        .iter()
        .map(|(what, count)| format!("{what} {}", photos(*count)))
        .collect();
    format!(
        "{}\n\n{}\n\n{}",
        tr("Three copies of each photo, on two kinds of disk, one of them kept somewhere else."),
        lines.join("\n"),
        tr(
            "Two folders of the same disk count as one copy. To say that a drive is kept somewhere else, press More on its card."
        )
    )
}

/// What is told of the room of the drives when its tile is pressed.
pub fn room_details(room: &Room) -> String {
    [
        (tr("In all:"), room.total),
        (tr("Photos:"), room.photos),
        (tr("Other files:"), room.others()),
        (tr("Free:"), room.free),
    ]
    .iter()
    .map(|(what, bytes)| format!("{what} {}", glib::format_size(*bytes)))
    .collect::<Vec<_>>()
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!(grouped(0.0), "0");
        assert_eq!(grouped(999.6), "1\u{202f}000");
        assert_eq!(grouped(126_048.0), "126\u{202f}048");
    }

    #[test]
    fn numbers_end_where_they_must() {
        assert_eq!(rolled(0.0), 0.0);
        assert_eq!(rolled(-1.0), 0.0);
        assert_eq!(rolled(1.0), 1.0);
        assert_eq!(rolled(3.0), 1.0);
        assert!(rolled(0.5) > 0.5);
    }

    #[test]
    fn the_rule_says_never_or_for_how_long_it_was_not_followed() {
        let said = |lacking, behind| standing(Followed { lacking, behind }, 100).2;
        assert_eq!(said(100, None), "never");
        assert_eq!(said(0, Some(0)), "all your photos");
        assert_eq!(said(3, Some(0)), "3 photos without");
        assert_eq!(said(3, Some(1)), "not for 1 day");
        assert_eq!(said(3, Some(13)), "not for 13 days");
        assert_eq!(said(3, Some(21)), "not for 3 weeks");
        assert_eq!(said(3, Some(61)), "not for 2 months");
        assert_eq!(said(3, Some(731)), "not for 2 years");
        let nothing = Followed {
            lacking: 0,
            behind: None,
        };
        assert_eq!(standing(nothing, 0).0, "dash-none");
    }

    #[test]
    fn a_bar_with_nothing_in_it_is_empty() {
        assert_eq!(share(0.0, 0.0), 0.0);
        assert_eq!(share(1.0, 4.0), 0.25);
    }
}
