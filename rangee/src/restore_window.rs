//! The window that asks what to bring back from an online backup and where
//! to, and the one that tells what came back.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use rangee_core::backup::look::NAME_TAKEN;
use rangee_core::backup::{Begun, Day, NOT_AS_SENT, NOT_THERE, Restorable, StorageClass};

use crate::message::{Message, post};
use crate::online_backup::called;
use crate::settings::Storage;
use crate::window::{block_spinner, local_time};

/// What a storage holds, as asked for this window.
#[derive(Debug, Clone)]
pub struct Looked {
    /// Its lists, the last one at the end.
    pub lists: Vec<Day>,
    /// The library and the name of each drive they are of, the last one sent
    /// first; none when a given list was asked for.
    pub drives: Vec<(String, String)>,
    /// The one looked at, and the albums it tells of.
    pub list: Day,
    pub albums: Vec<Restorable>,
}

/// A folder where photos can come back.
#[derive(Debug, Clone)]
pub struct Room {
    pub folder: PathBuf,
    pub free: u64,
    /// The restore that was stopped there.
    pub begun: Option<Begun>,
}

/// What came back.
#[derive(Debug, Clone)]
pub struct Restored {
    pub to: PathBuf,
    /// How many photos the folder holds now.
    pub photos: usize,
    /// The place of each file that did not, with why.
    pub failed: Vec<(String, String)>,
}

/// The day and time of a list, from when it was made.
pub fn day_of(when: &str) -> String {
    let when = match when.split_once('T') {
        Some((day, time)) => format!("{day}T{}", time.replace('-', ":")),
        None => when.to_string(),
    };
    local_time(&when).unwrap_or(when)
}

fn photos(count: usize) -> String {
    ngettext("{} photo", "{} photos", count as u32).replace("{}", &count.to_string())
}

/// What an album would bring back, for the line under its name.
pub fn told(album: &Restorable) -> String {
    let mut told = format!(
        "{}, {}",
        photos(album.photos),
        glib::format_size(album.bytes)
    );
    if album.lacking > 0 {
        let lacking = ngettext(
            "{} photo is not in this storage",
            "{} photos are not in this storage",
            album.lacking as u32,
        );
        told = format!(
            "{told} — {}",
            lacking.replace("{}", &album.lacking.to_string())
        );
    }
    told
}

/// Which folders to ask for: `None` for the whole backup, when every album
/// that has something there is ticked.
fn folders_of(albums: &[Restorable], ticked: &[bool]) -> Option<BTreeSet<String>> {
    let wanted = || albums.iter().zip(ticked);
    if wanted().all(|(album, ticked)| *ticked || album.photos == 0) {
        return None;
    }
    Some(
        wanted()
            .filter(|(_, ticked)| **ticked)
            .flat_map(|(album, _)| album.folders.iter().cloned())
            .collect(),
    )
}

/// Why the restore cannot start yet; empty when it only waits for the user
/// to choose a folder.
fn hindered(
    list: &Day,
    folders: &Option<BTreeSet<String>>,
    bytes: u64,
    room: Option<&Room>,
) -> Option<String> {
    let Some(room) = room else {
        return Some(String::new());
    };
    if let Some(begun) = &room.begun {
        // How much of it is there already is not known: the restore looks.
        return (!begun.is_of(list) || begun.folders != *folders).then(|| {
            tr("The restore stopped in this folder was of other albums, or of another backup. Choose another folder.")
        });
    }
    (bytes > room.free).then(|| {
        tr("There is not enough room in this folder. Choose another disk, or fewer albums.")
    })
}

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label.set_margin_top(6);
    label
}

fn note() -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_visible(false);
    label
}

fn say(label: &gtk::Label, said: &str) {
    label.set_text(said);
    label.set_visible(!said.is_empty());
}

pub struct RestoreWindow {
    /// The dialog holds this window, not the reverse.
    dialog: glib::WeakRef<adw::AlertDialog>,
    pub storage: u32,
    /// Which drive, only asked when there are several.
    drives: gtk::DropDown,
    which_drive: gtk::Label,
    dates: gtk::DropDown,
    waiting: gtk::Box,
    all: gtk::CheckButton,
    list: gtk::Box,
    place: gtk::Label,
    /// What was found of the folder, and what is to be brought back.
    said: gtk::Label,
    sum: gtk::Label,
    looked: RefCell<Option<Looked>>,
    /// All the lists and all the drives, as they were first told.
    lists: RefCell<Vec<Day>>,
    libraries: RefCell<Vec<String>>,
    checks: RefCell<Vec<gtk::CheckButton>>,
    room: RefCell<Option<Room>>,
    /// Set while the window ticks and chooses by itself.
    filling: Cell<bool>,
}

impl RestoreWindow {
    pub fn open(
        parent: &impl IsA<gtk::Widget>,
        sender: &Sender<Message>,
        storage: &Storage,
    ) -> Rc<RestoreWindow> {
        let title = tr("Restore from “{}”").replace("{}", &called(storage));
        let dialog = adw::AlertDialog::new(
            Some(&title),
            Some(&tr(
                "The photos are downloaded, decrypted and checked one by one. Nothing changes in your other libraries, nor online.",
            )),
        );
        let drives = gtk::DropDown::from_strings(&[]);
        drives.set_tooltip_text(Some(&tr(
            "This storage holds the backup of several libraries. A restore brings back the albums of one of them: for another one, restore again into another folder",
        )));
        let which_drive = heading(&tr("Which library"));
        drives.set_visible(false);
        which_drive.set_visible(false);
        let dates = gtk::DropDown::from_strings(&[]);
        dates.set_tooltip_text(Some(&tr(
            "Choose an earlier day if something was deleted or changed by mistake since: each backup tells the albums as they were that day",
        )));
        // Nothing to choose from until the storage answers.
        dates.set_visible(false);
        let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        waiting.append(&block_spinner(16));
        waiting.append(&gtk::Label::new(Some(&tr("Asking the storage…"))));
        let all = gtk::CheckButton::with_label(&tr("All the albums"));
        all.set_active(true);
        all.set_tooltip_text(Some(&tr(
            "Quicker than one by one: untick it, then tick the few you want",
        )));
        all.set_sensitive(false);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // The bar of the list must not lie over it.
        list.set_margin_end(14);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(240)
            .child(&list)
            .build();
        let choose = gtk::Button::with_label(&tr("Choose an empty folder…"));
        choose.set_halign(gtk::Align::Start);
        choose.set_tooltip_text(Some(&tr(
            "Choose where the photos come back: an empty folder or an empty disk. To go on with a restore that was stopped, choose its folder again",
        )));
        let asked = sender.clone();
        choose.connect_clicked(move |_| post(&asked, Message::ChooseRestoreFolder));
        let (place, said, sum) = (note(), note(), note());
        place.set_wrap_mode(gtk::pango::WrapMode::WordChar);

        let fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
        fields.append(&which_drive);
        fields.append(&drives);
        fields.append(&heading(&tr("Which backup")));
        fields.append(&dates);
        fields.append(&waiting);
        fields.append(&heading(&tr("Which albums")));
        fields.append(&all);
        fields.append(&scroller);
        fields.append(&heading(&tr("Where to")));
        fields.append(&choose);
        fields.append(&place);
        fields.append(&said);
        fields.append(&sum);
        if storage.class != StorageClass::Standard {
            let cost = note();
            cost.add_css_class("dim-label");
            say(
                &cost,
                &tr(
                    "Your kind of storage is meant for what is seldom read: getting photos back from it may be charged.",
                ),
            );
            fields.append(&cost);
        }
        dialog.set_extra_child(Some(&fields));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("restore", &tr("Restore"));
        dialog.set_response_appearance("restore", adw::ResponseAppearance::Suggested);
        dialog.set_response_enabled("restore", false);
        dialog.set_close_response("cancel");

        let window = Rc::new(RestoreWindow {
            dialog: dialog.downgrade(),
            storage: storage.id,
            drives,
            which_drive,
            dates,
            waiting,
            all,
            list,
            place,
            said,
            sum,
            looked: RefCell::default(),
            lists: RefCell::default(),
            libraries: RefCell::default(),
            checks: RefCell::default(),
            room: RefCell::default(),
            filling: Cell::new(false),
        });
        let (chosen, asked) = (Rc::downgrade(&window), sender.clone());
        window.drives.connect_selected_notify(move |_| {
            if let Some(window) = chosen.upgrade().filter(|window| !window.filling.get()) {
                window.show_days(0);
                window.ask_for_date(&asked);
            }
        });
        let (dated, asked) = (Rc::downgrade(&window), sender.clone());
        window.dates.connect_selected_notify(move |_| {
            if let Some(window) = dated.upgrade().filter(|window| !window.filling.get()) {
                window.ask_for_date(&asked);
            }
        });
        let ticked = Rc::downgrade(&window);
        window.all.connect_toggled(move |all| {
            if let Some(window) = ticked.upgrade().filter(|window| !window.filling.get()) {
                let active = all.is_active();
                window.tick(|_| active);
            }
        });
        // The window lives as long as it is asked to: once answered, what
        // still arrives for it is dropped.
        let (answered, sender) = (window.clone(), sender.clone());
        dialog.connect_response(Some("restore"), move |_, _| {
            let looked = answered.looked.borrow();
            let room = answered.room.borrow();
            if let (Some(looked), Some(room)) = (&*looked, &*room) {
                post(
                    &sender,
                    Message::RestoreChosen {
                        storage: answered.storage,
                        list: looked.list.clone(),
                        folders: folders_of(&looked.albums, &answered.ticked()),
                        to: room.folder.clone(),
                    },
                );
            }
        });
        dialog.present(Some(parent));
        window
    }

    /// Whether it is still on screen.
    pub fn is_open(&self) -> bool {
        self.dialog
            .upgrade()
            .is_some_and(|dialog| dialog.is_mapped())
    }

    fn let_restore(&self, enabled: bool) {
        if let Some(dialog) = self.dialog.upgrade() {
            dialog.set_response_enabled("restore", enabled);
        }
    }

    fn ticked(&self) -> Vec<bool> {
        let checks = self.checks.borrow();
        checks.iter().map(|check| check.is_active()).collect()
    }

    /// Ticks the albums `wanted`, of those that have something to bring back.
    fn tick(&self, wanted: impl Fn(&Restorable) -> bool) {
        self.filling.set(true);
        if let Some(looked) = &*self.looked.borrow() {
            for (album, check) in looked.albums.iter().zip(self.checks.borrow().iter()) {
                check.set_active(album.photos > 0 && wanted(album));
            }
        }
        self.filling.set(false);
        self.tell();
    }

    /// The lists of the drive chosen, the last one first as they are shown.
    fn days(&self) -> Vec<Day> {
        let libraries = self.libraries.borrow();
        let library = libraries.get(self.drives.selected() as usize);
        let lists = self.lists.borrow();
        let own = lists.iter().rev();
        own.filter(|day| Some(&day.library) == library)
            .cloned()
            .collect()
    }

    /// Shows the days of the drive chosen, and chooses one.
    fn show_days(&self, at: u32) {
        let days = self.days();
        let days: Vec<String> = days.iter().map(|day| day_of(&day.when)).collect();
        let days: Vec<&str> = days.iter().map(String::as_str).collect();
        let before = self.filling.replace(true);
        self.dates.set_model(Some(&gtk::StringList::new(&days)));
        self.dates.set_selected(at);
        self.filling.set(before);
    }

    fn list_chosen(&self) -> Option<Day> {
        self.days().into_iter().nth(self.dates.selected() as usize)
    }

    /// Asks for the albums of the backup of the date chosen.
    fn ask_for_date(&self, sender: &Sender<Message>) {
        if let Some(list) = self.list_chosen() {
            self.wait();
            post(sender, Message::LookAtList(self.storage, Some(list)));
        }
    }

    fn wait(&self) {
        self.waiting.set_visible(true);
        self.all.set_sensitive(false);
        self.list.set_sensitive(false);
        self.let_restore(false);
    }

    /// Shows what the storage holds, or why that is not known.
    pub fn show(self: &Rc<Self>, sender: &Sender<Message>, looked: Result<Looked, String>) {
        let looked = match looked {
            Ok(looked) => looked,
            Err(why) => {
                self.waiting.set_visible(false);
                self.say_wrong(&why);
                return;
            }
        };
        // Another date was chosen while this one was looked at.
        if self.looked.borrow().is_some()
            && self
                .list_chosen()
                .is_some_and(|chosen| chosen != looked.list)
        {
            return;
        }
        self.waiting.set_visible(false);
        self.filling.set(true);
        if self.looked.borrow().is_none() {
            let names: Vec<&str> = looked.drives.iter().map(|(_, name)| &**name).collect();
            self.drives.set_model(Some(&gtk::StringList::new(&names)));
            self.drives.set_visible(names.len() > 1);
            self.which_drive.set_visible(names.len() > 1);
            let libraries = looked.drives.iter().map(|(library, _)| library.clone());
            self.libraries.replace(libraries.collect());
            self.lists.replace(looked.lists.clone());
            self.show_days(0);
        }
        self.dates.set_visible(true);
        while let Some(line) = self.list.first_child() {
            self.list.remove(&line);
        }
        let checks = looked.albums.iter().map(|album| {
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let name = album.name.clone().unwrap_or_else(|| tr("Filed by day"));
            let name = gtk::Label::new(Some(&name));
            let under = gtk::Label::new(Some(&told(album)));
            under.add_css_class("dim-label");
            under.add_css_class("caption");
            for label in [&name, &under] {
                label.set_xalign(0.0);
                label.set_wrap(true);
                texts.append(label);
            }
            let check = gtk::CheckButton::new();
            check.set_child(Some(&texts));
            check.set_active(album.photos > 0);
            check.set_sensitive(album.photos > 0);
            check.set_tooltip_text(Some(&tr("Restore the photos of this album")));
            let ticked = Rc::downgrade(self);
            check.connect_toggled(move |_| {
                if let Some(window) = ticked.upgrade().filter(|window| !window.filling.get()) {
                    window.tell();
                }
            });
            self.list.append(&check);
            check
        });
        let checks = checks.collect();
        self.checks.replace(checks);
        self.all.set_sensitive(!looked.albums.is_empty());
        self.list.set_sensitive(true);
        self.looked.replace(Some(looked));
        self.filling.set(false);
        self.go_on(sender);
    }

    /// Shows the folder chosen, or why it cannot be used.
    pub fn show_room(&self, sender: &Sender<Message>, folder: &Path, room: Result<Room, String>) {
        say(&self.place, &folder.display().to_string());
        match room {
            Ok(room) => {
                self.room.replace(Some(room));
                self.go_on(sender);
            }
            Err(why) => {
                self.room.replace(None);
                self.tell();
                self.say_wrong(&why);
            }
        }
    }

    /// With a folder where a restore was stopped: chooses the same backup and
    /// ticks the same albums.
    fn go_on(&self, sender: &Sender<Message>) {
        let begun = self
            .room
            .borrow()
            .as_ref()
            .and_then(|room| room.begun.clone());
        let of = begun.as_ref().and_then(|begun| {
            let lists = self.lists.borrow();
            lists.iter().rfind(|day| begun.is_of(day)).cloned()
        });
        let looked = self.looked.borrow().as_ref().map(|it| it.list.clone());
        match (of, begun) {
            (Some(day), Some(begun)) if looked.as_ref() == Some(&day) => {
                self.tick(|album| match &begun.folders {
                    None => true,
                    Some(folders) => album.folders.iter().all(|folder| folders.contains(folder)),
                });
            }
            (Some(day), _) => {
                let libraries = self.libraries.borrow().clone();
                let drive = libraries.iter().position(|of| *of == day.library);
                self.filling.set(true);
                self.drives.set_selected(drive.unwrap_or(0) as u32);
                self.filling.set(false);
                let at = self.days().iter().position(|one| *one == day);
                self.show_days(at.unwrap_or(0) as u32);
                self.ask_for_date(sender);
            }
            _ => self.tell(),
        }
    }

    fn say_wrong(&self, why: &str) {
        self.said.remove_css_class("dim-label");
        self.said.add_css_class("warning");
        say(&self.said, why);
    }

    /// Tells what is chosen, and lets it start when it can.
    fn tell(&self) {
        let looked = self.looked.borrow();
        let Some(looked) = &*looked else {
            return;
        };
        let ticked = self.ticked();
        let wanted = || {
            let albums = looked.albums.iter().zip(&ticked);
            albums
                .filter(|(_, ticked)| **ticked)
                .map(|(album, _)| album)
        };
        let count = wanted().count();
        let bytes = wanted().map(|album| album.bytes).sum();
        let offered = looked
            .albums
            .iter()
            .filter(|album| album.photos > 0)
            .count();
        self.filling.set(true);
        // Some ticked and some not is neither yes nor no.
        self.all.set_inconsistent(count > 0 && count < offered);
        if count == 0 || count == offered {
            self.all.set_active(count > 0);
        }
        self.filling.set(false);

        let room = self.room.borrow();
        let folders = folders_of(&looked.albums, &ticked);
        let hindered = hindered(&looked.list, &folders, bytes, room.as_ref());
        match &hindered {
            Some(why) => self.say_wrong(why),
            None => {
                self.said.remove_css_class("warning");
                self.said.add_css_class("dim-label");
                let goes_on = room.as_ref().is_some_and(|room| room.begun.is_some());
                let said = if goes_on {
                    tr("A restore was stopped in this folder: it goes on from there.")
                } else {
                    String::new()
                };
                say(&self.said, &said);
            }
        }
        let mut sum = format!(
            "{} {}, {}",
            tr("To restore:"),
            photos(wanted().map(|album| album.photos).sum()),
            glib::format_size(bytes)
        );
        if let Some(room) = &*room {
            sum = format!(
                "{sum}\n{} {}",
                tr("Free in this folder:"),
                glib::format_size(room.free)
            );
        }
        say(&self.sum, &sum);
        let looking = self.waiting.get_visible();
        self.let_restore(count > 0 && hindered.is_none() && !looking);
    }
}

/// Why a file did not come back, in the language of the application.
pub fn why_told(why: &str) -> String {
    match why {
        NOT_THERE => tr("it is not in this storage"),
        NOT_AS_SENT => tr("it is damaged online"),
        NAME_TAKEN => tr("another photo of its album has this name"),
        _ => why.to_string(),
    }
}

/// Tells what came back, and offers to work on it.
pub fn tell_end(parent: &impl IsA<gtk::Widget>, sender: &Sender<Message>, restored: &Restored) {
    let title = if restored.failed.is_empty() {
        tr("Your photos are back")
    } else {
        tr("Some files did not come back")
    };
    let there = ngettext(
        "{} photo is now in this folder, checked:",
        "{} photos are now in this folder, checked:",
        restored.photos as u32,
    );
    let body = format!(
        "{}\n{}",
        there.replace("{}", &restored.photos.to_string()),
        restored.to.display()
    );
    let dialog = adw::AlertDialog::new(Some(&title), Some(&body));
    if !restored.failed.is_empty() {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_margin_end(14);
        for (place, why) in &restored.failed {
            let line = gtk::Label::new(Some(&format!("{place}: {}", why_told(why))));
            line.set_xalign(0.0);
            line.set_wrap(true);
            line.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            line.set_selectable(true);
            list.append(&line);
        }
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(240)
            .child(&list)
            .build();
        dialog.set_extra_child(Some(&scroller));
    }
    dialog.add_response("close", &tr("Close"));
    dialog.add_response("work", &tr("Open this library"));
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    let (sender, to) = (sender.clone(), restored.to.clone());
    dialog.connect_response(Some("work"), move |_, _| {
        // Without a word on syncing: it was just asked for, as it is.
        post(&sender, Message::SwitchNow(to.clone()));
    });
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(name: &str, photos: usize, lacking: usize) -> Restorable {
        Restorable {
            name: Some(name.to_string()),
            folders: vec![format!("2026/2026-08 {name}")],
            photos,
            lacking,
            bytes: 2_000_000,
        }
    }

    #[test]
    fn an_album_tells_what_would_come_back() {
        let size = glib::format_size(2_000_000);
        assert_eq!(told(&album("Lunch", 1, 0)), format!("1 photo, {size}"));
        assert_eq!(
            told(&album("Lunch", 3, 2)),
            format!("3 photos, {size} — 2 photos are not in this storage")
        );
    }

    #[test]
    fn all_the_albums_ticked_is_the_whole_backup() {
        let albums = [
            album("Lunch", 1, 0),
            album("Shoot", 2, 0),
            album("Gone", 0, 4),
        ];
        assert_eq!(folders_of(&albums, &[true, true, false]), None);
        assert_eq!(
            folders_of(&albums, &[true, false, false]),
            Some(BTreeSet::from(["2026/2026-08 Lunch".to_string()]))
        );
    }

    #[test]
    fn a_restore_starts_only_where_it_can_end() {
        let list = &Day::new("one", "2026-12-27T20:00:00Z");
        let lunch = Some(BTreeSet::from(["2026/2026-08 Lunch".to_string()]));
        let room = |free, begun| Room {
            folder: PathBuf::from("/new"),
            free,
            begun,
        };
        assert_eq!(hindered(list, &None, 10, None), Some(String::new()));
        assert_eq!(hindered(list, &None, 10, Some(&room(10, None))), None);
        let small = hindered(list, &None, 11, Some(&room(10, None)));
        assert!(small.unwrap().contains("not enough room"));

        let begun = Begun {
            when: "2026-12-27T20:00:00Z".to_string(),
            library: Some("one".to_string()),
            folders: lunch.clone(),
        };
        // Most of it may be there already.
        let stopped = room(1, Some(begun));
        assert_eq!(hindered(list, &lunch, 10, Some(&stopped)), None);
        assert!(hindered(list, &None, 10, Some(&stopped)).is_some());
        let later = Day::new("one", "2026-12-28T20:00:00Z");
        assert!(hindered(&later, &lunch, 10, Some(&stopped)).is_some());
        let other_drive = Day::new("other", "2026-12-27T20:00:00Z");
        assert!(hindered(&other_drive, &lunch, 10, Some(&stopped)).is_some());
    }
}
