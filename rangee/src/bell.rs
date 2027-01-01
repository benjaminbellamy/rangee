//! The bell of the top bar: the messages about what happened while the user
//! was looking elsewhere. They are kept on this computer until removed.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_channel::Sender;
use chrono::{Datelike, NaiveDateTime, Timelike};
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::{Value, json};

use crate::button_face::tooltip_with_key;
use crate::message::{Message, post};
use crate::place::Place;
use crate::reminders::Reminders;

pub const STYLE: &str = "
.bell-dot { min-width: 7px; min-height: 7px; border-radius: 999px; background-color: @accent_bg_color; }
";

pub const KEY: &str = "<Control>m";

/// A task that took no longer was most likely watched to its end.
const LONG: Duration = Duration::from_secs(60);

/// The actions of the application that a notification of the desktop asks for,
/// each about a message told by its number.
const OPEN: &str = "open-message";
const READ: &str = "read-message";
const DELETE: &str = "delete-message";

/// The nature of a message. The list is grouped by it, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Something went wrong.
    Trouble,
    /// Something the website of rangée tells.
    News,
    /// The photo challenge of the month, on Wikimedia Commons.
    Challenge,
    /// Photos have long been waiting for a copy or a backup.
    Late,
    /// Little room is left on a drive.
    Full,
    /// An album has long been shared by a link.
    Shared,
    /// A long task is done.
    Done,
    /// Old photos are back.
    Memory,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Trouble,
        Kind::News,
        Kind::Challenge,
        Kind::Late,
        Kind::Full,
        Kind::Shared,
        Kind::Done,
        Kind::Memory,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Done => "done",
            Kind::Trouble => "trouble",
            Kind::News => "news",
            Kind::Challenge => "challenge",
            Kind::Late => "late",
            Kind::Full => "full",
            Kind::Shared => "shared",
            Kind::Memory => "memory",
        }
    }

    fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// What stands above the messages of this nature.
    fn heading(self) -> String {
        match self {
            Kind::Trouble => tr("Problems"),
            Kind::News => tr("From rangée"),
            Kind::Challenge => tr("Photo challenge"),
            Kind::Late => tr("Late copies and backups"),
            Kind::Full => tr("Disks nearly full"),
            Kind::Shared => tr("Albums still shared"),
            Kind::Done => tr("Finished tasks"),
            Kind::Memory => tr("Memories"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Kind::Done => "object-select-symbolic",
            Kind::Trouble => "dialog-warning-symbolic",
            Kind::News => "dialog-information-symbolic",
            Kind::Challenge => "rangee-wiki-symbolic",
            Kind::Late => "alarm-symbolic",
            Kind::Full => "drive-harddisk-symbolic",
            Kind::Shared => "insert-link-symbolic",
            Kind::Memory => "rangee-memories-symbolic",
        }
    }
}

/// Why a task runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// rangée started it by itself.
    ByItself,
    Asked,
    /// To share photos, which others are perhaps waiting for.
    ToShare,
}

/// What the end of a task is worth telling, if anything: what went wrong
/// always is, but not what the user stopped, nor a short task unless it
/// shared photos, nor one that rangée started by itself.
pub fn worth_telling(stopped: bool, failed: bool, why: Why, took: Duration) -> Option<Kind> {
    let is_told = match why {
        Why::ByItself => false,
        Why::Asked => took > LONG,
        Why::ToShare => true,
    };
    match (stopped, failed) {
        (true, _) => None,
        (false, true) => Some(Kind::Trouble),
        (false, false) => is_told.then_some(Kind::Done),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub kind: Kind,
    /// In local time.
    pub when: NaiveDateTime,
    /// What it is about, then what happened.
    pub title: String,
    pub text: String,
    /// What a click opens: a page, on the drive it was about. What went
    /// wrong opens the Log instead.
    pub place: Place,
    pub drive: Option<PathBuf>,
    /// The page of the web it opens instead.
    pub link: Option<String>,
    pub seen: bool,
    /// What a reminder is about: it goes by itself once that is done.
    pub reminds_of: Option<String>,
}

/// What is known now of something to be reminded of.
pub enum Now {
    /// Not enough: the reminder there may be stays.
    Unknown,
    Fine,
    Due(Box<Told>),
}

/// Puts a message first of its nature, with its number. The same trouble
/// told again takes the place of the one before: a service that does not
/// answer would else fill the list.
fn add(list: &mut Vec<(u64, Told)>, id: u64, told: Told) {
    if told.kind == Kind::Trouble {
        list.retain(|(_, old)| {
            (old.kind, &old.title, &old.text) != (told.kind, &told.title, &told.text)
        });
    }
    let place = list.partition_point(|(_, old)| {
        // Those of the website may be read long after they were written.
        old.kind < told.kind
            || (old.kind == Kind::News && told.kind == Kind::News && old.when > told.when)
    });
    list.insert(place, (id, told));
}

/// Brings the reminders in step with what is known now of all that can be
/// reminded of; `next` numbers the new ones. Tells whether that changed any.
fn update(list: &mut Vec<(u64, Told)>, now: Vec<(String, Now)>, next: &Cell<u64>) -> bool {
    let before = list.clone();
    list.retain(|(_, told)| match &told.reminds_of {
        None => true,
        Some(what) => now
            .iter()
            .any(|(of, now)| of == what && !matches!(now, Now::Fine)),
    });
    for (what, now) in now {
        let Now::Due(due) = now else { continue };
        let known = list
            .iter_mut()
            .find(|(_, told)| told.reminds_of.as_ref() == Some(&what));
        match known {
            // Told already: how many photos wait may have changed.
            Some((_, told)) => {
                told.title = due.title;
                told.text = due.text;
            }
            None => {
                let id = next.get();
                next.set(id + 1);
                add(list, id, *due);
            }
        }
    }
    *list != before
}

/// Brings the message about the memories of the day of `drive` in step with
/// `told`, what it would say now, if anything: `new` ones take the place of
/// those of the day before; removed since by the user, it does not come
/// back. Tells whether that changed any.
fn remember(
    list: &mut Vec<(u64, Told)>,
    drive: &Path,
    told: Option<Told>,
    new: bool,
    next: &Cell<u64>,
) -> bool {
    let of_drive = |told: &Told| told.drive.as_deref() == Some(drive);
    match told {
        Some(told) if new => {
            list.retain(|(_, old)| old.kind != Kind::Memory);
            let id = next.get();
            next.set(id + 1);
            add(list, id, told);
            true
        }
        Some(told) => {
            let known = list.iter_mut().find(|(_, old)| {
                old.kind == Kind::Memory && of_drive(old) && old.text != told.text
            });
            match known {
                Some((_, old)) => {
                    old.text = told.text;
                    true
                }
                None => false,
            }
        }
        None => {
            let before = list.len();
            list.retain(|(_, old)| old.kind != Kind::Memory || !of_drive(old));
            list.len() != before
        }
    }
}

/// Marks the message of this number as read or not, or all of them without
/// one.
fn mark(list: &mut [(u64, Told)], id: Option<u64>, seen: bool) {
    for (known, told) in list {
        if id.is_none_or(|id| id == *known) {
            told.seen = seen;
        }
    }
}

fn to_text(list: &[Told]) -> String {
    let list = list
        .iter()
        .map(|told| {
            json!({
                "kind": told.kind.name(),
                "when": told.when.and_utc().timestamp(),
                "title": told.title,
                "text": told.text,
                "place": told.place.to_line(),
                "drive": told.drive.as_ref().map(|drive| drive.to_string_lossy()),
                "link": told.link,
                "seen": told.seen,
                "reminds_of": told.reminds_of,
            })
        })
        .collect();
    Value::Array(list).to_string()
}

/// The messages a text holds; `None` when it is not one `to_text` wrote.
fn from_text(text: &str) -> Option<Vec<Told>> {
    let list: Value = serde_json::from_str(text).ok()?;
    list.as_array()?
        .iter()
        .map(|told| {
            let words = |key: &str| told.get(key)?.as_str().map(str::to_string);
            Some(Told {
                kind: Kind::named(&words("kind")?)?,
                when: chrono::DateTime::from_timestamp(told.get("when")?.as_i64()?, 0)?.naive_utc(),
                title: words("title")?,
                text: words("text")?,
                place: Place::from_line(&words("place")?)?,
                drive: words("drive").map(PathBuf::from),
                link: words("link"),
                seen: told.get("seen")?.as_bool()?,
                reminds_of: words("reminds_of"),
            })
        })
        .collect()
}

fn read(path: &Path) -> io::Result<Vec<Told>> {
    match fs::read_to_string(path) {
        Ok(text) => from_text(&text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is damaged", path.display()),
            )
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn keep(path: &Path, list: &[Told]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    glib::file_set_contents(path, to_text(list).as_bytes()).map_err(io::Error::other)
}

/// How this system writes a date with its month in letters, and the time:
/// learned from how it writes the 3rd of February 2001 in figures, and four
/// in the afternoon.
fn pattern(date: &str, time: &str) -> String {
    let place = |of: &[&str]| {
        let mut figures = date.split(|letter: char| !letter.is_ascii_digit());
        figures.position(|figure| of.contains(&figure))
    };
    let (year, month, day) = (
        place(&["2001", "01"]),
        place(&["02", "2"]),
        place(&["03", "3"]),
    );
    let date = if month < day && year < month {
        "%Y %B %-d"
    } else if month < day {
        "%B %-d, %Y"
    } else if date.contains("3.") {
        "%-d. %B %Y"
    } else {
        "%-d %B %Y"
    };
    let time = if time.contains("16") {
        "%H:%M"
    } else {
        "%-I:%M %p"
    };
    format!("{date}, {time}")
}

/// The date alone, in the language and the way of the system.
pub fn day_said(day: chrono::NaiveDate) -> String {
    let said = when_said(day.and_time(chrono::NaiveTime::MIN));
    match said.rsplit_once(", ") {
        Some((date, _)) => date.to_string(),
        None => said,
    }
}

/// The date and the time, in the language and the way of the system.
pub fn when_said(when: NaiveDateTime) -> String {
    let written = || {
        let sample = glib::DateTime::from_local(2001, 2, 3, 16, 5, 6.0)?;
        let pattern = pattern(&sample.format("%x")?, &sample.format("%X")?);
        let (year, month, day) = (when.year(), when.month() as i32, when.day() as i32);
        let (hour, minute) = (when.hour() as i32, when.minute() as i32);
        glib::DateTime::from_local(year, month, day, hour, minute, 0.0)?.format(&pattern)
    };
    written().map_or_else(|_: glib::BoolError| when.to_string(), Into::into)
}

fn count_said(count: usize) -> String {
    match count {
        0 => tr("No message"),
        _ => ngettext("{} message", "{} messages", count as u32).replace("{}", &count.to_string()),
    }
}

/// What a message is known by on the desktop.
fn notified_as(id: u64) -> String {
    format!("message-{id}")
}

pub struct Bell {
    pub button: gtk::MenuButton,
    dot: gtk::Box,
    popover: gtk::Popover,
    list: gtk::ListBox,
    read_all: gtk::Button,
    remove_all: gtk::Button,
    path: PathBuf,
    reminders_path: PathBuf,
    pub reminders: RefCell<Reminders>,
    /// In the order of the list, each with its number: the list may
    /// have changed when what was clicked is dealt with.
    told: RefCell<Vec<(u64, Told)>>,
    next: Cell<u64>,
    /// The messages under this number were told before rangée was opened.
    earlier: Cell<u64>,
    app: gio::Application,
    /// The messages that are on the desktop too, by their number.
    on_desktop: RefCell<Vec<u64>>,
    sender: Sender<Message>,
}

impl Bell {
    pub fn new(app: &gio::Application, sender: &Sender<Message>) -> Bell {
        // What a notification of the desktop and its buttons do.
        for name in [OPEN, READ, DELETE] {
            let action = gio::SimpleAction::new(name, Some(glib::VariantTy::UINT64));
            let to = sender.clone();
            action.connect_activate(move |_, id| {
                if let Some(id) = id.and_then(|id| id.get()) {
                    post(
                        &to,
                        match name {
                            READ => Message::MarkTold { id, seen: true },
                            DELETE => Message::RemoveTold(id),
                            _ => Message::OpenNotified(id),
                        },
                    );
                }
            });
            app.add_action(&action);
        }

        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("bell-dot");
        dot.set_halign(gtk::Align::End);
        dot.set_valign(gtk::Align::Start);
        dot.set_can_target(false);
        let icon = gtk::Overlay::new();
        icon.set_child(Some(&gtk::Image::from_icon_name(
            "preferences-system-notifications-symbolic",
        )));
        icon.add_overlay(&dot);
        icon.set_valign(gtk::Align::Center);

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("navigation-sidebar");
        let to = sender.clone();
        list.connect_row_activated(move |_, row| {
            post(&to, Message::OpenTold(row.index() as usize));
        });
        list.set_header_func(|row, before| {
            let nature = row.widget_name();
            let first = before.is_none_or(|before| before.widget_name() != nature);
            let heading = Kind::named(&nature).filter(|_| first).map(|kind| {
                let heading = gtk::Label::new(Some(&kind.heading()));
                heading.set_xalign(0.0);
                heading.add_css_class("title-4");
                heading.set_margin_top(10);
                heading.set_margin_bottom(4);
                heading.set_margin_start(8);
                heading
            });
            row.set_header(heading.as_ref());
        });
        let nothing = gtk::Label::new(Some(&tr("No message")));
        nothing.add_css_class("dim-label");
        nothing.set_margin_top(12);
        nothing.set_margin_bottom(12);
        list.set_placeholder(Some(&nothing));
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_child(Some(&list));
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_propagate_natural_height(true);
        scroller.set_max_content_height(560);
        // Not `min_content_width`, which counts for nothing without a bar.
        scroller.set_width_request(440);
        // It would cover the crosses.
        scroller.set_overlay_scrolling(false);

        let read_all = gtk::Button::with_label(&tr("Mark all as read"));
        read_all.set_tooltip_text(Some(&tr("Mark all the messages of this list as read")));
        let to = sender.clone();
        read_all.connect_clicked(move |_| post(&to, Message::ReadAllTold));
        let remove_all = gtk::Button::with_label(&tr("Delete all"));
        remove_all.set_tooltip_text(Some(&tr("Delete all the messages of this list")));
        let to = sender.clone();
        remove_all.connect_clicked(move |_| post(&to, Message::RemoveAllTold));

        let inside = gtk::Box::new(gtk::Orientation::Vertical, 6);
        inside.append(&scroller);
        let of_all = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        of_all.set_halign(gtk::Align::End);
        of_all.append(&read_all);
        of_all.append(&remove_all);
        inside.append(&of_all);
        let popover = gtk::Popover::new();
        popover.set_child(Some(&inside));
        let to = sender.clone();
        popover.connect_show(move |_| post(&to, Message::BellOpened));
        // The keys of the window are not heard while the list is open.
        let shortcuts = gtk::ShortcutController::new();
        let to = sender.clone();
        shortcuts.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string(KEY),
            Some(gtk::CallbackAction::new(move |_, _| {
                post(&to, Message::ToggleBell);
                glib::Propagation::Stop
            })),
        ));
        popover.add_controller(shortcuts);

        let button = gtk::MenuButton::new();
        button.set_child(Some(&icon));
        button.add_css_class("flat");
        button.set_popover(Some(&popover));

        let folder = glib::user_data_dir().join("rangee");
        let bell = Bell {
            button,
            dot,
            popover,
            list,
            read_all,
            remove_all,
            path: folder.join("messages"),
            reminders_path: folder.join("reminders"),
            reminders: RefCell::default(),
            told: RefCell::default(),
            next: Cell::new(0),
            earlier: Cell::new(0),
            app: app.clone(),
            on_desktop: RefCell::default(),
            sender: sender.clone(),
        };
        bell.show_count();
        bell
    }

    /// Takes the messages kept from the times before.
    pub fn load(&self) -> io::Result<()> {
        let kept = read(&self.path)?;
        // The oldest has the lowest number, as if they were told now.
        let count = kept.len() as u64;
        *self.told.borrow_mut() = (0..count).rev().zip(kept).collect();
        self.next.set(count);
        self.earlier.set(count);
        self.show_count();
        self.reminders
            .replace(Reminders::read(&self.reminders_path)?);
        Ok(())
    }

    /// What the reminders there are now are about, of those that begin so.
    pub fn reminded(&self, begins: &str) -> Vec<String> {
        let told = self.told.borrow();
        let whats = told.iter().filter_map(|(_, told)| told.reminds_of.clone());
        whats.filter(|what| what.starts_with(begins)).collect()
    }

    /// Tells what is due, and removes the reminders of what was done.
    pub fn remind(&self, now: Vec<(String, Now)>) -> io::Result<()> {
        self.reminders.borrow_mut().keep(&self.reminders_path)?;
        if !update(&mut self.told.borrow_mut(), now, &self.next) {
            return Ok(());
        }
        self.changed()
    }

    /// Tells of the memories of the day of a drive, or no longer: see the
    /// function of that name.
    pub fn remember(&self, drive: &Path, told: Option<Told>, new: bool) -> io::Result<()> {
        if !remember(&mut self.told.borrow_mut(), drive, told, new, &self.next) {
            return Ok(());
        }
        self.changed()
    }

    fn changed(&self) -> io::Result<()> {
        if self.popover.is_visible() {
            self.fill();
        }
        self.show_count();
        self.save()
    }

    /// Removed by the user, a reminder waits as long again.
    fn put_off(&self, removed: &[Told]) -> io::Result<()> {
        let today = chrono::Local::now().date_naive();
        let mut reminders = self.reminders.borrow_mut();
        for what in removed.iter().filter_map(|told| told.reminds_of.as_ref()) {
            reminders.begin(what, today);
        }
        reminders.keep(&self.reminders_path)
    }

    fn save(&self) -> io::Result<()> {
        let list: Vec<Told> = self
            .told
            .borrow()
            .iter()
            .map(|(_, told)| told.clone())
            .collect();
        keep(&self.path, &list)
    }

    /// Tells it, `on_desktop` too when the user may not see the bell.
    pub fn tell(&self, told: Told, on_desktop: bool) -> io::Result<()> {
        let id = self.next.get();
        self.next.set(id + 1);
        if on_desktop {
            let notification = gio::Notification::new(&told.title);
            notification.set_body(Some(&told.text));
            notification.set_default_action_and_target_value(
                &format!("app.{OPEN}"),
                Some(&id.to_variant()),
            );
            for (words, action) in [(tr("Mark as read"), READ), (tr("Delete"), DELETE)] {
                notification.add_button_with_target_value(
                    &words,
                    &format!("app.{action}"),
                    Some(&id.to_variant()),
                );
            }
            self.app
                .send_notification(Some(&notified_as(id)), &notification);
            self.on_desktop.borrow_mut().push(id);
        }
        add(&mut self.told.borrow_mut(), id, told);
        self.changed()
    }

    /// Takes off the desktop what was seen or removed here.
    fn tidy_desktop(&self) {
        let told = self.told.borrow();
        self.on_desktop.borrow_mut().retain(|id| {
            let new = told.iter().any(|(known, told)| known == id && !told.seen);
            if !new {
                self.app.withdraw_notification(&notified_as(*id));
            }
            new
        });
    }

    /// Closed, rangée can no longer open what a notification is about.
    pub fn leave_desktop(&self) {
        for id in self.on_desktop.take() {
            self.app.withdraw_notification(&notified_as(id));
        }
    }

    /// Where the message of this number is in the list.
    pub fn place_of(&self, id: u64) -> Option<usize> {
        let told = self.told.borrow();
        told.iter().position(|(known, _)| *known == id)
    }

    /// Marks the message of this number as read or not, or all of them
    /// without one.
    pub fn mark(&self, id: Option<u64>, seen: bool) -> io::Result<()> {
        mark(&mut self.told.borrow_mut(), id, seen);
        match id {
            // The others stay where they are under the pointer.
            Some(id) if self.popover.is_visible() => self.fill_again(id),
            _ => self.fill(),
        }
        self.show_count();
        self.save()
    }

    pub fn toggle(&self) {
        if self.popover.is_visible() {
            self.button.popdown();
        } else {
            self.button.popup();
        }
    }

    /// The message at this place of the list, and whether it is from before rangée was
    /// opened. The list has done its job: it closes.
    pub fn chosen(&self, place: usize) -> Option<(u64, Told, bool)> {
        self.button.popdown();
        let told = self.told.borrow();
        let (id, told) = told.get(place)?;
        Some((*id, told.clone(), *id < self.earlier.get()))
    }

    pub fn remove(&self, id: u64) -> io::Result<()> {
        if let Some(place) = self.place_of(id) {
            let (_, removed) = self.told.borrow_mut().remove(place);
            self.put_off(&[removed])?;
            // The others stay where they are under the pointer.
            if let Some(row) = self.list.row_at_index(place as i32) {
                self.list.remove(&row);
            }
        }
        self.show_count();
        self.save()
    }

    pub fn remove_all(&self) -> io::Result<()> {
        let removed: Vec<Told> = self.told.take().into_iter().map(|(_, told)| told).collect();
        self.put_off(&removed)?;
        self.empty();
        self.show_count();
        self.save()
    }

    // Not `remove_all` of GTK, which takes "No message" away too.
    fn empty(&self) {
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
    }

    fn show_count(&self) {
        self.tidy_desktop();
        let told = self.told.borrow();
        let new = told.iter().any(|(_, told)| !told.seen);
        self.dot.set_visible(new);
        self.read_all.set_sensitive(new);
        self.read_all.set_visible(!told.is_empty());
        self.remove_all.set_visible(!told.is_empty());
        let said = format!("{} — {}", tr("Messages"), count_said(told.len()));
        self.button
            .set_tooltip_text(Some(&tooltip_with_key(&said, KEY)));
        self.button
            .update_property(&[gtk::accessible::Property::Label(&said)]);
    }

    /// Shows the message of this number as it is now.
    fn fill_again(&self, id: u64) {
        let Some(place) = self.place_of(id) else {
            return;
        };
        if let Some(row) = self.list.row_at_index(place as i32) {
            self.list.remove(&row);
        }
        let line = self.line(id, &self.told.borrow()[place].1);
        self.list.insert(&line, place as i32);
    }

    /// Writes the whole list, as it opens or when much of it changed.
    pub fn fill(&self) {
        self.empty();
        for (id, told) in self.told.borrow().iter() {
            self.list.append(&self.line(*id, told));
        }
    }

    fn line(&self, id: u64, told: &Told) -> gtk::ListBoxRow {
        let label = |text: &str, class: &str| {
            let label = gtk::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.add_css_class(class);
            label
        };
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.set_hexpand(true);
        let title = label(&told.title, if told.seen { "body" } else { "heading" });
        words.append(&title);
        let text = (!told.text.is_empty()).then(|| label(&told.text, "body"));
        if let Some(text) = &text {
            words.append(text);
        }
        if let Some(link) = &told.link {
            let open = gtk::Button::with_label(&tr("Open this page in your browser"));
            open.set_tooltip_text(Some(link));
            open.set_halign(gtk::Align::Start);
            open.set_margin_top(4);
            open.set_margin_bottom(4);
            let to = self.sender.clone();
            open.connect_clicked(move |_| post(&to, Message::OpenNotified(id)));
            words.append(&open);
        }
        let when = label(&when_said(told.when), "caption");
        when.add_css_class("dim-label");
        words.append(&when);

        let icon = gtk::Image::from_icon_name(told.kind.icon());
        icon.set_valign(gtk::Align::Start);
        icon.set_margin_top(2);
        if !matches!(
            told.kind,
            Kind::Challenge | Kind::Done | Kind::Memory | Kind::News | Kind::Shared
        ) {
            icon.add_css_class("warning");
        }
        if told.seen {
            title.add_css_class("dim-label");
            icon.add_css_class("dim-label");
            if let Some(text) = &text {
                text.add_css_class("dim-label");
            }
        }
        let cross = gtk::Button::from_icon_name("window-close-symbolic");
        cross.set_tooltip_text(Some(&tr("Delete this message")));
        cross.add_css_class("flat");
        cross.add_css_class("circular");
        cross.set_valign(gtk::Align::Start);
        let to = self.sender.clone();
        cross.connect_clicked(move |_| post(&to, Message::RemoveTold(id)));

        let inside = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        inside.set_margin_top(8);
        inside.set_margin_bottom(8);
        inside.append(&icon);
        inside.append(&words);
        let (mark_icon, mark_said) = match told.seen {
            true => ("mail-unread-symbolic", tr("Mark this message as unread")),
            false => ("mail-read-symbolic", tr("Mark this message as read")),
        };
        let mark = gtk::Button::from_icon_name(mark_icon);
        mark.set_tooltip_text(Some(&mark_said));
        mark.add_css_class("flat");
        mark.add_css_class("circular");
        mark.set_valign(gtk::Align::Start);
        let (to, seen) = (self.sender.clone(), !told.seen);
        mark.connect_clicked(move |_| post(&to, Message::MarkTold { id, seen }));
        inside.append(&mark);
        inside.append(&cross);
        let row = gtk::ListBoxRow::new();
        // Read again to know where a nature begins.
        row.set_widget_name(told.kind.name());
        row.set_child(Some(&inside));
        let opens = match (told.kind, &told.link) {
            (Kind::Trouble, _) => Some(tr("Open the Log, where the details are")),
            (Kind::News, None) => None,
            (Kind::Challenge | Kind::News, Some(link)) => {
                Some(format!("{}\n{link}", tr("Open this page in your browser")))
            }
            _ => Some(tr("Open the page this message is about")),
        };
        row.set_activatable(opens.is_some());
        row.set_tooltip_text(opens.as_deref());
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32, hour: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_hms_opt(hour, 5, 0)
            .unwrap()
    }

    fn told(kind: Kind, title: &str, when: NaiveDateTime) -> Told {
        Told {
            kind,
            when,
            title: title.to_string(),
            text: "the library\t\"went\"\naway".to_string(),
            place: Place::from_line("album 2026/2026-08 A long walk").unwrap(),
            drive: Some(PathBuf::from("/run/media/me/Photos")),
            link: None,
            seen: false,
            reminds_of: None,
        }
    }

    #[test]
    fn a_reminder_is_told_once_and_goes_when_it_is_done() {
        let late = |text: &str| {
            Now::Due(Box::new(Told {
                text: text.to_string(),
                reminds_of: Some("s3".to_string()),
                ..told(Kind::Late, "Online backup", at(28, 9))
            }))
        };
        let of = |now| vec![("s3".to_string(), now)];
        let next = Cell::new(7);
        let mut list = vec![(1, told(Kind::Trouble, "Import", at(27, 9)))];
        assert!(update(&mut list, of(late("3 photos")), &next));
        assert_eq!((list.len(), list[1].0), (2, 7));

        list[1].1.seen = true;
        assert!(!update(&mut list, of(late("3 photos")), &next));
        assert!(update(&mut list, of(late("4 photos")), &next));
        assert_eq!((list.len(), list[1].0), (2, 7));
        assert_eq!(list[1].1.text, "4 photos");
        assert!(list[1].1.seen);

        assert!(!update(&mut list, of(Now::Unknown), &next));
        assert!(update(&mut list, of(Now::Fine), &next));
        assert_eq!(list.len(), 1);

        // The storage it was about is no longer one.
        assert!(update(&mut list, of(late("3 photos")), &next));
        assert!(update(&mut list, Vec::new(), &next));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn a_message_is_new_until_it_is_marked_as_read() {
        let mut list: Vec<(u64, Told)> = (0..3)
            .map(|id| (id, told(Kind::Done, "Import", at(27, 9))))
            .collect();
        let new = |list: &[(u64, Told)]| -> Vec<u64> {
            let new = list.iter().filter(|(_, told)| !told.seen);
            new.map(|(id, _)| *id).collect()
        };
        mark(&mut list, Some(1), true);
        assert_eq!(new(&list), [0, 2]);
        mark(&mut list, Some(7), true);
        assert_eq!(new(&list), [0, 2]);
        mark(&mut list, None, true);
        assert!(new(&list).is_empty());
        mark(&mut list, Some(2), false);
        assert_eq!(new(&list), [2]);
    }

    #[test]
    fn the_memories_of_today_replace_those_of_yesterday() {
        let drive = Path::new("/run/media/me/Photos");
        let of = |text: &str| {
            Some(Told {
                text: text.to_string(),
                ..told(Kind::Memory, "Memories", at(28, 9))
            })
        };
        let next = Cell::new(7);
        let mut list = vec![(1, told(Kind::Done, "Import", at(27, 9)))];
        let texts = |list: &[(u64, Told)]| -> Vec<String> {
            let memories = list.iter().filter(|(_, told)| told.kind == Kind::Memory);
            memories.map(|(_, told)| told.text.clone()).collect()
        };
        assert!(remember(&mut list, drive, of("Lake, Ann"), true, &next));
        assert!(remember(&mut list, drive, of("Sea, Ann"), true, &next));
        assert_eq!(texts(&list), ["Sea, Ann"]);
        assert_eq!(list[1].0, 8);

        // One was hidden: said, but no news.
        list[1].1.seen = true;
        assert!(remember(&mut list, drive, of("Sea"), false, &next));
        assert_eq!(texts(&list), ["Sea"]);
        assert!(list[1].1.seen);
        assert!(!remember(&mut list, drive, of("Sea"), false, &next));

        // Another drive without memories takes nothing away.
        assert!(!remember(
            &mut list,
            Path::new("/other"),
            None,
            false,
            &next
        ));
        assert!(remember(&mut list, drive, None, false, &next));
        assert_eq!(list.len(), 1);
        // Removed by the user, it stays so for that day.
        assert!(!remember(&mut list, drive, of("Sea"), false, &next));
    }

    #[test]
    fn long_tasks_shares_and_troubles_are_told_never_what_the_user_stopped() {
        let (short, long) = (Duration::from_secs(60), Duration::from_secs(61));
        let told = |why, took| worth_telling(false, false, why, took);
        assert_eq!(told(Why::Asked, long), Some(Kind::Done));
        assert_eq!(told(Why::Asked, short), None);
        assert_eq!(told(Why::ToShare, short), Some(Kind::Done));
        assert_eq!(told(Why::ByItself, long), None);
        for why in [Why::ByItself, Why::Asked, Why::ToShare] {
            assert_eq!(worth_telling(false, true, why, short), Some(Kind::Trouble));
            assert_eq!(worth_telling(true, true, why, long), None);
            assert_eq!(worth_telling(true, false, why, long), None);
        }
    }

    #[test]
    fn messages_are_read_as_they_were_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rangee").join("messages");
        assert_eq!(read(&path).unwrap(), []);
        let list = [
            Told {
                seen: true,
                drive: None,
                place: Place::Home,
                ..told(Kind::Done, "Sync", at(28, 9))
            },
            told(Kind::Trouble, "Import", at(27, 9)),
            Told {
                link: Some("https://example.org/new".to_string()),
                ..told(Kind::News, "Version 2", at(26, 9))
            },
        ];
        keep(&path, &list).unwrap();
        assert_eq!(read(&path).unwrap(), list);

        fs::write(&path, "[{}]").unwrap();
        assert_eq!(read(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn messages_are_grouped_by_nature_the_newest_first_the_same_trouble_once() {
        let mut list = Vec::new();
        for (id, (kind, title, when)) in [
            (Kind::Trouble, "Place names", at(26, 9)),
            (Kind::Done, "Sync", at(26, 10)),
            (Kind::Done, "Sync", at(27, 10)),
            (Kind::Trouble, "Import", at(27, 11)),
            (Kind::Trouble, "Place names", at(28, 9)),
            (Kind::Done, "Check", at(28, 10)),
        ]
        .into_iter()
        .enumerate()
        {
            add(&mut list, id as u64, told(kind, title, when));
        }
        let said: Vec<_> = list
            .iter()
            .map(|(id, told)| (*id, told.title.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (4, "Place names"),
                (3, "Import"),
                (5, "Check"),
                (2, "Sync"),
                (1, "Sync"),
            ]
        );
    }

    #[test]
    fn dates_are_written_as_the_system_does_with_the_month_in_letters() {
        for (date, time, written) in [
            ("03/02/2001", "16:05:06", "%-d %B %Y, %H:%M"),
            ("03.02.2001", "16:05:06", "%-d. %B %Y, %H:%M"),
            ("02/03/2001", "04:05:06 PM", "%B %-d, %Y, %-I:%M %p"),
            ("2001-02-03", "16:05:06", "%Y %B %-d, %H:%M"),
            ("02/03/01", "16:05:06", "%B %-d, %Y, %H:%M"),
        ] {
            assert_eq!(pattern(date, time), written, "{date}");
        }
    }

    #[test]
    fn messages_of_the_website_are_sorted_by_when_they_were_written() {
        let mut list = vec![(0, told(Kind::Done, "Import", at(28, 9)))];
        for (id, day) in [(1, 27), (2, 29), (3, 26), (4, 28)] {
            add(&mut list, id, told(Kind::News, "News", at(day, 9)));
        }
        let ids: Vec<u64> = list.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [2, 4, 1, 3, 0]);
    }
}
