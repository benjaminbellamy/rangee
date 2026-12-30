//! The numbers at the top of the home page: whether the photos are safe,
//! how many the active drive holds, how many can be reached and how many
//! there are, the room of the disks, what the online storages cost, and what
//! the active working drive holds.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use rangee_core::tally::{Counts, Followed, Room, Tally};

use crate::costs_window::Month;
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
.dash-icon { border-radius: 999px; min-width: 32px; min-height: 32px; }
.dash-icon.small { min-width: 22px; min-height: 22px; -gtk-icon-size: 14px; }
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

/// The parts of the 3-2-1 rule, each with what it asks for.
pub fn rule() -> [(String, String); 3] {
    [
        (
            tr("3 copies"),
            tr("Each photo is on three disks. Two folders of the same disk count as one."),
        ),
        (
            tr("2 kinds of disk"),
            tr(
                "Each photo is on two kinds of disk: inside the computer, plugged in, or on the network",
            ),
        ),
        (
            tr("1 somewhere else"),
            tr(
                "Each photo is on a drive kept somewhere else. Say which one under More, on its card.",
            ),
        ),
    ]
}

/// The colour, the icon and the words for how far a part of the rule is
/// followed: by how many albums, as each is copied or backed up whole.
fn standing(followed: Followed, tally: &Tally) -> (&'static str, &'static str, String) {
    if tally.photos == 0 {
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
    let words = if followed.albums < tally.albums {
        ngettext(
            "{done} of {all} album",
            "{done} of {all} albums",
            tally.albums as u32,
        )
        .replace("{done}", &followed.albums.to_string())
        .replace("{all}", &tally.albums.to_string())
    } else {
        // What lacks is in no album, or not on the active drive.
        ngettext(
            "{} photo without",
            "{} photos without",
            followed.lacking as u32,
        )
        .replace("{}", &followed.lacking.to_string())
    };
    if followed.lacking == tally.photos {
        ("dash-red", "dialog-warning-symbolic", words)
    } else {
        ("dash-yellow", "document-open-recent-symbolic", words)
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

pub fn round_icon(icon: &str, colour: &str) -> gtk::Image {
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
    fn show(&self, followed: Followed, tally: &Tally) {
        let (colour, icon, words) = standing(followed, tally);
        self.icon.set_icon_name(Some(icon));
        self.icon.set_css_classes(&["dash-icon", colour]);
        self.said.set_label(&words);
        // Whole when the tile is too narrow for it.
        self.line
            .set_tooltip_text(Some(&format!("{}\n{words}", self.meaning)));
    }
}

/// The three parts of the rule, a line for each.
fn rule_lines() -> (gtk::Box, [Rule; 3]) {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 7);
    lines.set_valign(gtk::Align::Center);
    let rules = rule().map(|(name, meaning)| {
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
    (lines, rules)
}

/// What to do for each part of the rule that is not followed.
fn missing(tally: &Tally) -> Vec<String> {
    if tally.photos == 0 {
        return Vec::new();
    }
    let parts = [
        (
            tally.three_copies,
            tr("For three copies: tick two backups in the settings, under Backup, then run them."),
        ),
        (
            tally.two_kinds,
            tr("For two kinds of disk: sync a copy on another disk or a NAS, or back up online."),
        ),
        (
            tally.one_elsewhere,
            tr(
                "For one somewhere else: back up online, or keep a copy away from home and say so under More, on its card of the home page.",
            ),
        ),
    ];
    let mut told: Vec<String> = parts
        .into_iter()
        .filter(|(followed, _)| followed.lacking > 0)
        .map(|(_, what)| what)
        .collect();
    if told.is_empty() {
        told.push(tr("Nothing is missing: all your photos follow the rule."));
    }
    told
}

/// How far the rule is followed, on one line, in the settings.
pub struct Safe {
    pub root: gtk::Box,
    rules: [Rule; 3],
}

impl Safe {
    pub fn new(sender: &Sender<Message>) -> Safe {
        let (lines, rules) = rule_lines();
        lines.set_orientation(gtk::Orientation::Horizontal);
        lines.set_spacing(18);
        lines.set_hexpand(true);
        let details = gtk::Button::with_label(&tr("Details…"));
        details.set_tooltip_text(Some(&tr(
            "How many photos have one copy, two or three, what counts as a copy, and what is missing",
        )));
        details.set_valign(gtk::Align::Center);
        let asked = sender.clone();
        details.connect_clicked(move |_| post(&asked, Message::ShowRule));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        line.set_margin_top(12);
        line.set_margin_bottom(12);
        line.set_margin_start(14);
        line.set_margin_end(14);
        line.append(&label(&tr("The 3-2-1 rule"), &["heading"]));
        line.append(&lines);
        line.append(&details);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("card");
        root.append(&line);
        Safe { root, rules }
    }

    pub fn show(&self, tally: &Tally) {
        let parts = [tally.three_copies, tally.two_kinds, tally.one_elsewhere];
        for (rule, followed) in self.rules.iter().zip(parts) {
            rule.show(followed, tally);
        }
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

/// What the online storages really cost, all together.
struct Cost {
    tile: gtk::Button,
    now: gtk::Label,
    this_month: gtk::Label,
    before: gtk::Label,
    last_month: gtk::Label,
}

impl Cost {
    fn new(sender: &Sender<Message>) -> Cost {
        let tile = tile(
            sender,
            &tr(
                "What your storages really cost, all together, as OVH counts it. See each of them, month by month",
            ),
            || Message::ShowCosts,
        );
        tile.set_size_request(LARGE_WIDTH, -1);
        let now = label("", &["dash-number"]);
        let what = label(&tr("online storage"), &["heading", "dim-label"]);
        what.set_wrap(true);
        what.set_lines(2);
        what.set_max_width_chars(10);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.append(&now);
        line.append(&what);
        let this_month = label("", &["caption", "dim-label"]);
        let before = label("", &["dash-count"]);
        before.set_margin_top(6);
        let last_month = label("", &["caption", "dim-label"]);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_valign(gtk::Align::Center);
        content.append(&line);
        content.append(&this_month);
        content.append(&before);
        content.append(&last_month);
        tile.set_child(Some(&content));
        Cost {
            tile,
            now,
            this_month,
            before,
            last_month,
        }
    }
}

pub struct Dashboard {
    pub root: adw::WrapBox,
    cost: Cost,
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
        let (lines, rules) = rule_lines();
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

        let cost = Cost::new(sender);

        // All of the same width, so that in a narrow window, where the six
        // small ones go under them in rows of three, all are in line.
        let large = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        large.set_homogeneous(true);
        for tile in [&safe, &photos_tile, &room_tile, &cost.tile] {
            tile.set_hexpand(true);
            large.append(tile);
        }
        let root = adw::WrapBox::new();
        root.set_child_spacing(GAP);
        root.set_line_spacing(GAP);
        root.set_justify(adw::JustifyMode::Fill);
        root.set_justify_last_line(true);
        root.append(&large);
        root.append(&grid);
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
        let dashboard = Dashboard { root, cost, tiles };
        dashboard.show_costs(None);
        dashboard
    }

    /// Shows what the storages cost this month and the one before; the tile
    /// is not there when nobody tells it.
    pub fn show_costs(&self, months: Option<[Month; 2]>) {
        let cost = &self.cost;
        cost.tile.set_visible(months.is_some());
        let Some([now, before]) = months else {
            return;
        };
        let told = |month: &Month| month.total.clone().unwrap_or_else(|| "—".to_string());
        cost.now.set_label(&told(&now));
        cost.this_month
            .set_label(&tr("{}, so far").replace("{}", &now.name));
        cost.before.set_label(&told(&before));
        cost.last_month.set_label(&before.name);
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
            rule.show(followed, tally);
        }
        let held = counts.copied().unwrap_or_default();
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
            "{} {}\n{} {}",
            tr("All your drives together:"),
            bytes(ROOM_TOTAL),
            tr("Your photos take:"),
            bytes(ROOM_PHOTOS)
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
        "{}\n\n{}\n\n{}\n\n{}",
        tr("Three copies of each photo, on two kinds of disk, one of them kept somewhere else."),
        lines.join("\n"),
        missing(tally).join("\n"),
        tr(
            "Two folders of the same disk count as one copy. The encrypted backup online counts as a copy kept somewhere else, on a kind of disk of its own. To say that a drive is kept somewhere else, press More on its card."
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
    use rangee_core::tally::tally;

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
    fn the_rule_says_how_many_albums_follow_it() {
        let said = |lacking, albums| {
            let mut tally = tally(&[], &[]);
            (tally.photos, tally.albums) = (100, 3);
            let (colour, _, words) = standing(Followed { lacking, albums }, &tally);
            (colour, words)
        };
        let told = |colour, words: &str| (colour, words.to_string());
        assert_eq!(said(0, 3), told("dash-green", "all your photos"));
        assert_eq!(said(80, 1), told("dash-yellow", "1 of 3 albums"));
        assert_eq!(said(100, 0), told("dash-red", "0 of 3 albums"));
        // All the albums do, but not photos that are in none.
        assert_eq!(said(5, 3), told("dash-yellow", "5 photos without"));
        let nothing = tally(&[], &[]);
        assert_eq!(standing(nothing.two_kinds, &nothing).0, "dash-none");
    }

    #[test]
    fn what_is_missing_is_told_for_each_part_of_the_rule() {
        let mut tally = tally(&[], &[]);
        assert!(missing(&tally).is_empty());
        (tally.photos, tally.albums) = (100, 3);
        let whole = Followed {
            lacking: 0,
            albums: 3,
        };
        (tally.three_copies, tally.two_kinds) = (whole, whole);
        tally.one_elsewhere = whole;
        assert!(missing(&tally)[0].starts_with("Nothing is missing"));
        tally.one_elsewhere = Followed {
            lacking: 1,
            albums: 2,
        };
        let told = missing(&tally);
        assert_eq!(told.len(), 1);
        assert!(told[0].starts_with("For one somewhere else"));
    }

    #[test]
    fn a_bar_with_nothing_in_it_is_empty() {
        assert_eq!(share(0.0, 0.0), 0.0);
        assert_eq!(share(1.0, 4.0), 0.25);
    }
}
