//! The window that shows the photos of an online backup without bringing it
//! back. What tells its albums is kept on this computer; a photo at its full
//! size is only there while the window is open. The photos chosen come back
//! to their albums. Nothing is ever sent.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, gio, glib};
use rangee_core::backup::look::{Look, days_kept, forget};
use rangee_core::backup::{Backup, BackupEvent, Day, Restorable, StorageClass, as_of};
use rangee_core::film::is_film;

use crate::button_face::dress_in_full;
use crate::kept;
use crate::message::{Message, post};
use crate::online_backup::called;
use crate::restore_window::{day_of, told, why_told};
use crate::settings::Storage;
use crate::shared_places::trouble;
use crate::tasks::{decoded, open_backup};
use crate::window::block_spinner;
use crate::zoom::Zoom;

pub const STYLE: &str = "
.backup-photo { background-color: alpha(currentColor, 0.08); min-width: 220px; min-height: 147px; }
.backup-photo.lacking picture { opacity: 0.35; }
gridview.backup > child { padding: 3px; border-radius: 6px; }
.backup-words { background-color: alpha(black, 0.6); color: white; padding: 10px 18px; }
.backup-words .reading { color: black; padding: 5px 12px; }
.backup-bar { padding: 8px 12px; }
";

const ALBUMS_WIDTH: i32 = 300;
/// The pages of the right side, and those of the window.
const PHOTOS: &str = "photos";
const WAITING: &str = "waiting";
const SAID: &str = "said";
const LISTS: &str = "lists";
const PHOTO: &str = "photo";

/// An album of the list, and the backup of the drive that holds it.
struct Listed {
    look: Arc<Look>,
    /// What the drive is called, told when there are several.
    drive: Option<String>,
    album: Restorable,
}

impl Listed {
    /// By what it is found again another day.
    fn key(&self) -> AlbumKey {
        (self.look.library().to_string(), self.album.name.clone())
    }

    fn is_same(&self, other: &Listed) -> bool {
        self.key() == other.key() && self.drive == other.drive && self.album == other.album
    }

    /// What is said under its name.
    fn told(&self) -> String {
        match &self.drive {
            Some(drive) => format!("{drive}\n{}", told(&self.album)),
            None => told(&self.album),
        }
    }
}

/// The library of an album and its name.
type AlbumKey = (String, Option<String>);

/// A photo of the album shown.
struct Shown {
    /// The folder of the backup it is in.
    folder: String,
    photo: rangee_core::backup::look::Photo,
    small: Option<glib::Bytes>,
}

impl Shown {
    /// The file to look at: the first that the storage holds.
    fn file(&self) -> Option<&str> {
        let mut names = self.photo.files.iter().map(|file| file.name.as_str());
        names.find(|name| !self.photo.lacking.iter().any(|lacking| lacking == name))
    }

    /// What it says of itself, its name when it says nothing.
    fn words(&self) -> String {
        let said = &self.photo.said;
        let words: Vec<&str> = [&said.title, &said.caption]
            .into_iter()
            .map(|text| text.trim())
            .filter(|text| !text.is_empty())
            .collect();
        match words.is_empty() {
            true => self.photo.files[0].name.clone(),
            false => words.join("\n"),
        }
    }
}

/// What is asked of the two threads. Each keeps its own connection: a
/// distant server may take a minute to tell its lists, and an album kept
/// here is not to wait for it.
enum Wish {
    /// The backups as they were one day, or the last ones.
    Day(Option<String>),
    /// The photos of these folders.
    Album(Arc<Look>, Vec<String>),
    /// One photo at its full size: its folder and the name of its file.
    Photo(Arc<Look>, String, String),
    /// Deletes what is kept on this computer.
    Forget,
}

struct Asked {
    wish: Wish,
    round: u64,
    cancel: Arc<AtomicBool>,
}

enum Answer {
    /// The days that can be shown, the last one at the end.
    Days(Vec<String>),
    /// The backup of each drive, the day, and whether the storage told it:
    /// otherwise it is as it was kept.
    Looks(Vec<Arc<Look>>, String, bool),
    /// The storage did not tell its days, or that one.
    NoLook(String),
    Progress(u64, u64),
    Album(Vec<Shown>),
    Photo(PathBuf, Option<gdk::Texture>),
    /// An album or a photo did not come.
    Failed(String),
}

/// What the threads need to know of the backup.
#[derive(Clone)]
struct Source {
    storage: Storage,
    kept: PathBuf,
    log: Sender<Message>,
}

impl Source {
    /// Photos at their full size, as long as the window is open.
    fn seen(&self) -> PathBuf {
        self.kept.join("seen")
    }

    /// The backup, opened the first time only: that takes a second.
    fn open<'a>(&self, opened: &'a mut Option<Backup>) -> Result<&'a Backup, String> {
        if opened.is_none() {
            *opened = Some(open_backup(&self.storage)?);
        }
        opened.as_ref().ok_or_else(String::new)
    }

    fn trouble(&self, error: rangee_core::Error) -> String {
        // What the storage lacks, or holds damaged, is told in English.
        if let rangee_core::Error::Backup(told) = &error
            && let Some((what, why)) = told.rsplit_once(": ")
        {
            return format!("{what}: {}", why_told(why));
        }
        trouble(&error, &self.storage.account)
    }

    /// Tells the days, then the one asked for: at once as it is kept, then
    /// as the storage has it now.
    fn day(
        &self,
        opened: &mut Option<Backup>,
        day: Option<String>,
        tell: &dyn Fn(Answer),
    ) -> Result<(), String> {
        let known = days_kept(&self.kept).map_err(|error| error.to_string())?;
        let last_of = |days: &[Day]| days.last().map(|last| last.when.clone());
        let at_once = day.clone().or_else(|| last_of(&known));
        if let Some(when) = at_once.filter(|when| known.iter().any(|day| day.when == *when)) {
            let looks = as_of(&known, &when);
            let looks: Result<Vec<Look>, _> = (looks.iter())
                .map(|day| Look::at_kept(day, &self.kept))
                .collect();
            // One that cannot be read is asked for again.
            if let Ok(looks) = looks {
                if day.is_none() {
                    tell(Answer::Days(whens(&known)));
                }
                let looks = looks.into_iter().map(Arc::new).collect();
                tell(Answer::Looks(looks, when, false));
            }
        }
        let backup = self.open(opened)?;
        let days = backup.lists().map_err(|error| self.trouble(error))?;
        let when = match day {
            Some(when) => when,
            None => {
                let last = last_of(&days);
                let last = last.ok_or_else(|| tr("This storage holds no backup yet."))?;
                tell(Answer::Days(whens(&days)));
                last
            }
        };
        let looks = Look::at(backup, &as_of(&days, &when), &self.kept)
            .map_err(|error| self.trouble(error))?;
        let looks = looks.into_iter().map(Arc::new).collect();
        tell(Answer::Looks(looks, when, true));
        Ok(())
    }

    /// The photos of an album; `None` when it was stopped.
    fn album(
        &self,
        opened: &mut Option<Backup>,
        look: &Look,
        folders: &[String],
        cancel: &AtomicBool,
        tell: &dyn Fn(Answer),
    ) -> Result<Option<Vec<Shown>>, String> {
        let mut shown = Vec::new();
        for folder in folders {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            if !look.is_kept(folder) {
                let backup = self.open(opened)?;
                let brought = look
                    .bring(backup, folder, cancel, &mut progress(tell))
                    .map_err(|error| self.trouble(error))?;
                if !brought {
                    return Ok(None);
                }
            }
            let mut read = || -> rangee_core::Result<()> {
                let mut small: HashMap<_, _> = look.pictures(folder)?.into_iter().collect();
                shown.extend(look.photos(folder)?.into_iter().map(|photo| {
                    Shown {
                        folder: folder.clone(),
                        small: small
                            .remove(&photo.files[0].stem)
                            .filter(|jpeg| !jpeg.is_empty())
                            .map(glib::Bytes::from_owned),
                        photo,
                    }
                }));
                Ok(())
            };
            read().map_err(|error| self.trouble(error))?;
        }
        // Each folder is in order already, but an album may have several.
        shown.sort_by(|a, b| a.photo.files[0].taken_at.cmp(&b.photo.files[0].taken_at));
        Ok(Some(shown))
    }

    fn photo(
        &self,
        opened: &mut Option<Backup>,
        look: &Look,
        (folder, name): (&str, &str),
        cancel: &AtomicBool,
        tell: &dyn Fn(Answer),
    ) -> Result<Option<Answer>, String> {
        let backup = self.open(opened)?;
        let file = look
            .file(
                backup,
                folder,
                name,
                &self.seen(),
                cancel,
                &mut progress(tell),
            )
            .map_err(|error| self.trouble(error))?;
        let Some(file) = file else {
            return Ok(None);
        };
        let picture = match is_film(name) {
            true => None,
            false => Some(decoded(&file, None)?),
        };
        Ok(Some(Answer::Photo(file, picture)))
    }

    /// Does what is asked until the window is gone. Only the last wish
    /// counts: the photos passed over by quick keys do not come.
    fn work(&self, asked: &mpsc::Receiver<Asked>, answers: &Sender<(u64, Answer)>) {
        let mut opened = None;
        while let Ok(first) = asked.recv() {
            let Asked {
                wish,
                round,
                cancel,
            } = asked.try_iter().last().unwrap_or(first);
            // The window may be closed meanwhile: nobody is left to tell.
            let tell = |answer| drop(answers.send_blocking((round, answer)));
            match wish {
                Wish::Day(day) => {
                    if let Err(why) = self.day(&mut opened, day, &tell) {
                        // Made anew the next time, as after a network cut.
                        opened = None;
                        tell(Answer::NoLook(why));
                    }
                }
                Wish::Album(look, folders) => {
                    match self.album(&mut opened, &look, &folders, &cancel, &tell) {
                        Ok(Some(shown)) => tell(Answer::Album(shown)),
                        Ok(None) => {}
                        Err(why) => {
                            opened = None;
                            tell(Answer::Failed(why));
                        }
                    }
                }
                Wish::Photo(look, folder, name) => {
                    match self.photo(&mut opened, &look, (&folder, &name), &cancel, &tell) {
                        Ok(Some(photo)) => tell(photo),
                        Ok(None) => {}
                        Err(why) => {
                            opened = None;
                            tell(Answer::Failed(why));
                        }
                    }
                }
                Wish::Forget => {
                    if let Err(error) = forget(&self.kept) {
                        post(&self.log, Message::Log(error.to_string()));
                    }
                }
            }
        }
    }
}

/// Tells how much of what is brought came.
fn progress(tell: &dyn Fn(Answer)) -> impl FnMut(BackupEvent) {
    let (mut all, mut came) = (0, 0);
    move |event| {
        match event {
            BackupEvent::ToDo { bytes, .. } => all = bytes,
            BackupEvent::Bytes(bytes) => came += bytes,
            _ => return,
        }
        tell(Answer::Progress(came, all));
    }
}

/// When the backups were made, each time once.
fn whens(days: &[Day]) -> Vec<String> {
    let mut whens: Vec<String> = days.iter().map(|day| day.when.clone()).collect();
    whens.dedup();
    whens
}

/// The year an album is filed under, from its last folder.
fn year_of(album: &Restorable) -> &str {
    let last = album.folders.iter().max().map_or("", String::as_str);
    last.split('/').next().unwrap_or_default()
}

/// The albums as the left panel has them: the latest first, and the photos
/// that are in none at the end.
fn in_order<T>(mut albums: Vec<T>, album: impl Fn(&T) -> &Restorable) -> Vec<T> {
    albums.sort_by(|a, b| {
        let (a, b) = (album(a), album(b));
        let last = |album: &Restorable| album.folders.iter().max().cloned();
        (b.name.is_some(), last(b)).cmp(&(a.name.is_some(), last(a)))
    });
    albums
}

fn name_of(album: &Restorable) -> String {
    album.name.clone().unwrap_or_else(|| tr("Filed by day"))
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .child(child)
        .vexpand(true)
        .hexpand(true)
        .build()
}

fn over_photo(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("osd");
    button.add_css_class("circular");
    button
}

/// What waits for the storage: a spinner, and what came so far.
fn waiter(side: i32) -> (gtk::Box, gtk::Label) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.set_halign(gtk::Align::Center);
    line.set_valign(gtk::Align::Center);
    let label = gtk::Label::new(None);
    line.append(&block_spinner(side));
    line.append(&label);
    (line, label)
}

fn came(so_far: u64, all: u64) -> String {
    format!(
        "{} {} / {}",
        tr("Downloading…"),
        glib::format_size(so_far.min(all)),
        glib::format_size(all)
    )
}

/// What a button over a photo does.
type Act = fn(&Browser);

pub struct Browser {
    window: adw::Window,
    /// The storage looked at.
    pub storage: u32,
    source: Source,
    dates: gtk::DropDown,
    /// The days of the list, the last one first.
    days: RefCell<Vec<String>>,
    /// The one shown, and the one the user chose meanwhile.
    day: RefCell<Option<String>>,
    wanted: RefCell<Option<String>>,
    /// Whether the storage is being asked.
    asking: gtk::Box,
    /// Why the storage did not answer.
    note: gtk::Label,
    albums: gtk::ListBox,
    listed: RefCell<Vec<Listed>>,
    /// The backup that holds the album chosen.
    look: RefCell<Option<Arc<Look>>>,
    chosen: RefCell<Option<AlbumKey>>,
    sides: gtk::Stack,
    waited: gtk::Label,
    said: adw::StatusPage,
    photos: gio::ListStore,
    selection: gtk::MultiSelection,
    /// The photo looked at, which is not selected for that.
    at: Cell<u32>,
    /// What is selected, or how bringing photos back went.
    chosen_told: gtk::Label,
    bring_back: gtk::Button,
    /// Whether photos are being brought back, from any storage.
    bringing: Rc<Cell<bool>>,
    grid: gtk::GridView,
    pages: gtk::Stack,
    picture: gtk::Picture,
    zoom: Rc<Zoom>,
    film: gtk::Video,
    kinds: gtk::Stack,
    words: gtk::Label,
    coming: gtk::Box,
    came: gtk::Label,
    viewer: gtk::Overlay,
    /// Asks for the days, and for the photos.
    ask_days: mpsc::Sender<Asked>,
    ask_photos: mpsc::Sender<Asked>,
    /// The last thing asked of each, by which a late answer is known.
    day_round: Cell<u64>,
    round: Cell<u64>,
    cancel: RefCell<Arc<AtomicBool>>,
    /// Set while the window chooses by itself.
    filling: Cell<bool>,
}

impl Browser {
    pub fn open(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        storage: &Storage,
        bringing: &Rc<Cell<bool>>,
    ) -> Rc<Browser> {
        let source = Source {
            storage: storage.clone(),
            kept: kept::backup_folder(&storage.name()),
            log: sender.clone(),
        };
        // rangée may have been cut short while photos were looked at.
        if let Err(error) = forget(&source.seen()) {
            post(sender, Message::Log(error.to_string()));
        }
        let (answers, told_here) = async_channel::unbounded();
        let start = || {
            let (ask, asked) = mpsc::channel();
            let (source, answers) = (source.clone(), answers.clone());
            thread::spawn(move || source.work(&asked, &answers));
            ask
        };
        let (ask_days, ask_photos) = (start(), start());

        let dates = gtk::DropDown::from_strings(&[]);
        dates.set_tooltip_text(Some(&tr(
            "Choose an earlier day to find a photo or an album deleted since: each backup shows the albums as they were that day",
        )));
        dates.set_sensitive(false);
        let (asking, asking_label) = waiter(16);
        asking_label.set_text(&tr("Asking the storage…"));
        asking.set_visible(false);
        let note = gtk::Label::new(None);
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        note.set_visible(false);
        let albums = gtk::ListBox::new();
        albums.add_css_class("navigation-sidebar");
        let left = gtk::Box::new(gtk::Orientation::Vertical, 8);
        left.add_css_class("sidebar-pane");
        left.set_size_request(ALBUMS_WIDTH, -1);
        let top = gtk::Box::new(gtk::Orientation::Vertical, 8);
        top.set_margin_top(10);
        top.set_margin_start(12);
        top.set_margin_end(12);
        let heading = gtk::Label::new(Some(&tr("Which backup")));
        heading.set_xalign(0.0);
        heading.add_css_class("heading");
        top.append(&heading);
        top.append(&dates);
        left.append(&top);
        let list = scrolled(&albums);
        list.set_hscrollbar_policy(gtk::PolicyType::Never);
        left.append(&list);
        // Under the albums: they are not to move away from the pointer.
        let bottom = gtk::Box::new(gtk::Orientation::Vertical, 8);
        bottom.set_margin_bottom(10);
        bottom.set_margin_start(12);
        bottom.set_margin_end(12);
        bottom.append(&asking);
        bottom.append(&note);
        left.append(&bottom);

        let photos = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::MultiSelection::new(Some(photos.clone()));
        let grid = gtk::GridView::new(Some(selection.clone()), Some(cells(&selection)));
        grid.add_css_class("backup");
        grid.set_min_columns(1);
        grid.set_max_columns(24);
        // The bar is never over the photos.
        let scroller = scrolled(&grid);
        scroller.set_overlay_scrolling(false);
        let right = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if storage.class != StorageClass::Standard {
            let cost = gtk::Label::new(Some(&tr(
                "Your kind of storage is meant for what is seldom read: opening a photo or bringing it back may be charged. Looking at the albums and at the small pictures is not.",
            )));
            cost.set_xalign(0.0);
            cost.set_wrap(true);
            cost.set_margin_top(8);
            cost.set_margin_bottom(8);
            cost.set_margin_start(12);
            cost.set_margin_end(12);
            right.append(&cost);
        }
        let sides = gtk::Stack::new();
        let (waiting, waited) = waiter(32);
        let said = adw::StatusPage::new();
        said.set_icon_name(Some("rangee-online-backup-symbolic"));
        sides.add_named(&said, Some(SAID));
        sides.add_named(&waiting, Some(WAITING));
        sides.add_named(&scroller, Some(PHOTOS));
        right.append(&sides);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.add_css_class("backup-bar");
        let chosen_told = gtk::Label::new(None);
        chosen_told.set_xalign(0.0);
        chosen_told.set_hexpand(true);
        chosen_told.set_wrap(true);
        bar.append(&chosen_told);
        let choices = [
            (
                "edit-select-all-symbolic",
                tr("Select all"),
                tr("Select every photo of this album, to bring them all back"),
                true,
            ),
            (
                "edit-clear-symbolic",
                tr("Unselect all"),
                tr(
                    "Start choosing again: nothing is brought back until you press the button for it",
                ),
                false,
            ),
        ];
        for (icon, name, tooltip, all) in choices {
            let button = gtk::Button::new();
            dress_in_full(&button, icon, &name);
            button.set_tooltip_text(Some(&tooltip));
            let selection = selection.clone();
            button.connect_clicked(move |_| {
                match all {
                    true => selection.select_all(),
                    false => selection.unselect_all(),
                };
            });
            bar.append(&button);
        }
        let bring_back = gtk::Button::new();
        dress_in_full(&bring_back, "document-save-symbolic", &tr("Bring back"));
        bring_back.set_tooltip_text(Some(&tr(
            "Use it for photos deleted by mistake: those selected are copied to their album, in the library they come from when it is open, otherwise in the one that receives your imports. Their raw files come too, and each file is checked. An album that is gone is made again. The backup does not change",
        )));
        bring_back.set_sensitive(false);
        bar.append(&bring_back);
        right.append(&bar);

        let halves = gtk::Paned::new(gtk::Orientation::Horizontal);
        halves.set_start_child(Some(&left));
        halves.set_end_child(Some(&right));
        halves.set_position(ALBUMS_WIDTH);
        halves.set_resize_start_child(false);
        halves.set_shrink_start_child(false);
        halves.set_shrink_end_child(false);
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(
            &tr("Browse the backup"),
            &called(storage),
        )));
        let delete = gtk::Button::new();
        dress_in_full(
            &delete,
            "edit-clear-all-symbolic",
            &tr("Delete the small pictures"),
        );
        delete.set_tooltip_text(Some(&tr(
            "Use it when you are done looking: the small pictures and texts kept on your computer are deleted, and this window closes. The backup does not change",
        )));
        header.pack_end(&delete);
        let whole = adw::ToolbarView::new();
        whole.add_top_bar(&header);
        whole.set_content(Some(&halves));

        let picture = gtk::Picture::new();
        picture.set_hexpand(true);
        picture.set_vexpand(true);
        let zoom = Zoom::new(&picture);
        zoom.enlarge_with_the_wheel_alone();
        zoom.move_by_dragging();
        let film = gtk::Video::new();
        film.set_autoplay(true);
        let kinds = gtk::Stack::new();
        kinds.add_child(&zoom.scroller);
        kinds.add_child(&film);
        let viewer = gtk::Overlay::new();
        viewer.add_css_class("viewer");
        viewer.set_focusable(true);
        viewer.set_child(Some(&kinds));
        let words = gtk::Label::new(None);
        words.set_wrap(true);
        words.set_justify(gtk::Justification::Center);
        let (coming, came) = waiter(16);
        coming.add_css_class("reading");
        let under = gtk::Box::new(gtk::Orientation::Vertical, 6);
        under.add_css_class("backup-words");
        under.set_valign(gtk::Align::End);
        under.append(&coming);
        under.append(&words);
        viewer.add_overlay(&under);

        let window = adw::Window::builder()
            // Beside rangée, which stays in use: neither is over the other.
            .default_width(1180)
            .default_height(780)
            .title(tr("Browse the backup"))
            .build();
        let pages = gtk::Stack::new();
        pages.add_named(&whole, Some(LISTS));
        pages.add_named(&viewer, Some(PHOTO));
        window.set_content(Some(&pages));
        window.set_application(parent.application().as_ref());

        let browser = Rc::new(Browser {
            window,
            storage: storage.id,
            source,
            dates,
            days: RefCell::default(),
            day: RefCell::default(),
            wanted: RefCell::default(),
            asking,
            note,
            albums,
            listed: RefCell::default(),
            look: RefCell::default(),
            chosen: RefCell::default(),
            sides,
            waited,
            said,
            photos,
            selection,
            at: Cell::default(),
            chosen_told,
            bring_back,
            bringing: bringing.clone(),
            grid,
            pages,
            picture,
            zoom,
            film,
            kinds,
            words,
            coming,
            came,
            viewer,
            ask_days,
            ask_photos,
            day_round: Cell::default(),
            round: Cell::default(),
            cancel: RefCell::default(),
            filling: Cell::default(),
        });
        browser.say(
            &tr("Choose an album"),
            &tr("Its small pictures and texts are downloaded once, then kept on your computer."),
        );
        browser.listen(sender, &delete);
        let of = Rc::downgrade(&browser);
        glib::spawn_future_local(async move {
            while let Ok((round, answer)) = told_here.recv().await {
                let Some(browser) = of.upgrade() else {
                    break;
                };
                browser.take(round, answer);
            }
        });
        browser.ask_for_day(None);
        browser.window.present();
        browser
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn close(&self) {
        self.window.close();
    }

    fn listen(self: &Rc<Self>, sender: &Sender<Message>, delete: &gtk::Button) {
        let of = Rc::downgrade(self);
        let on = move |act: fn(&Browser)| {
            let of: Weak<Browser> = of.clone();
            move || {
                if let Some(browser) = of.upgrade() {
                    act(&browser);
                }
            }
        };
        let act = on(|browser| {
            let at = browser.dates.selected() as usize;
            let day = browser.days.borrow().get(at).cloned();
            if !browser.filling.get() && day.is_some() {
                browser.wanted.replace(day.clone());
                browser.ask_for_day(day);
            }
        });
        self.dates.connect_selected_notify(move |_| act());
        let of = Rc::downgrade(self);
        self.albums.connect_row_selected(move |_, row| {
            if let (Some(browser), Some(row)) = (of.upgrade(), row)
                && !browser.filling.get()
            {
                browser.choose(row.index() as usize);
            }
        });
        let of = Rc::downgrade(self);
        self.grid.connect_activate(move |_, at| {
            if let Some(browser) = of.upgrade() {
                browser.look_at_photo(at);
            }
        });
        let act = on(Browser::tell_chosen);
        self.selection
            .connect_selection_changed(move |_, _, _| act());
        let act = on(Browser::ask_to_bring_back);
        self.bring_back.connect_clicked(move |_| act());
        let act = on(|browser| {
            // What tells the photos that come back is kept there too.
            if browser.bringing.get() {
                return browser.tell(&tr(
                    "Photos are being brought back. Wait until that is done, then delete the small pictures.",
                ));
            }
            browser.stop();
            browser.ask(&browser.ask_photos, Wish::Forget);
            browser.window.close();
        });
        delete.connect_clicked(move |_| act());

        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.set_halign(gtk::Align::End);
        line.set_valign(gtk::Align::Start);
        line.set_margin_top(12);
        line.set_margin_end(12);
        let buttons: [(&str, String, Act); 2] = [
            (
                "window-close-symbolic",
                tr("Back to the list (Escape)"),
                Browser::leave_photo,
            ),
            (
                "view-fullscreen-symbolic",
                tr("Full screen (F11)"),
                Browser::toggle_full_screen,
            ),
        ];
        for (icon, tooltip, act) in buttons {
            let button = over_photo(icon, &tooltip);
            let act = on(act);
            button.connect_clicked(move |_| act());
            line.append(&button);
        }
        self.viewer.add_overlay(&line);
        let sides: [(&str, String, gtk::Align, Act); 2] = [
            (
                "go-previous-symbolic",
                tr("Previous photo (Left)"),
                gtk::Align::Start,
                |browser| browser.step(-1),
            ),
            (
                "go-next-symbolic",
                tr("Next photo (Right)"),
                gtk::Align::End,
                |browser| browser.step(1),
            ),
        ];
        for (icon, tooltip, side, act) in sides {
            let button = over_photo(icon, &tooltip);
            button.set_halign(side);
            button.set_valign(gtk::Align::Center);
            button.set_margin_start(12);
            button.set_margin_end(12);
            let act = on(act);
            button.connect_clicked(move |_| act());
            self.viewer.add_overlay(&button);
        }

        let keys = gtk::EventControllerKey::new();
        // Before the photo, which would scroll.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let of = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(browser) = of.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let on_photo = browser.is_on_photo();
            match key {
                gdk::Key::Escape if on_photo => browser.leave_photo(),
                gdk::Key::Escape => browser.window.close(),
                gdk::Key::Left if on_photo => browser.step(-1),
                gdk::Key::Right if on_photo => browser.step(1),
                gdk::Key::F11 if on_photo => browser.toggle_full_screen(),
                gdk::Key::F11 => {
                    let selected = browser.selection.selection();
                    let at = match selected.is_empty() {
                        true => 0,
                        false => selected.minimum(),
                    };
                    browser.look_at_photo(at);
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);
        let (of, sender) = (Rc::downgrade(self), sender.clone());
        self.window.connect_close_request(move |_| {
            if let Some(browser) = of.upgrade() {
                browser.end();
                post(&sender, Message::BrowserClosed(browser.storage));
            }
            glib::Propagation::Proceed
        });
    }

    /// Stops what is being downloaded, and deletes the photos at their full
    /// size.
    fn end(&self) {
        self.stop();
        self.film.set_media_stream(gtk::MediaStream::NONE);
        if let Err(error) = forget(&self.source.seen()) {
            post(&self.source.log, Message::Log(error.to_string()));
        }
    }

    fn stop(&self) {
        self.cancel
            .replace(Arc::default())
            .store(true, Ordering::Relaxed);
        self.round.set(self.round.get() + 1);
    }

    fn ask(&self, of: &mpsc::Sender<Asked>, wish: Wish) {
        let round = match wish {
            Wish::Day(_) => self.day_round.get(),
            _ => self.round.get(),
        };
        let asked = Asked {
            wish,
            round,
            cancel: self.cancel.borrow().clone(),
        };
        of.send(asked)
            .expect("the thread lives as long as the window");
    }

    fn ask_for_day(&self, day: Option<String>) {
        self.day_round.set(self.day_round.get() + 1);
        self.asking.set_visible(true);
        self.note.set_visible(false);
        self.ask(&self.ask_days, Wish::Day(day));
    }

    fn say(&self, title: &str, more: &str) {
        self.said.set_title(&glib::markup_escape_text(title));
        self.said
            .set_description(Some(&glib::markup_escape_text(more)));
        self.sides.set_visible_child_name(SAID);
    }

    fn take(&self, round: u64, answer: Answer) {
        let current = match answer {
            // They hold whatever was chosen meanwhile.
            Answer::Days(_) => round,
            Answer::Looks(..) | Answer::NoLook(_) => self.day_round.get(),
            _ => self.round.get(),
        };
        if round != current {
            return;
        }
        match answer {
            Answer::Days(days) => self.show_days(days),
            Answer::Looks(looks, day, asked) => {
                self.show_albums(&looks, day);
                if asked {
                    self.asking.set_visible(false);
                }
            }
            Answer::NoLook(why) => {
                self.asking.set_visible(false);
                let shown = self.day.borrow().is_some();
                let note = match shown {
                    true => format!("{} {why}", tr("You see what is kept on your computer.")),
                    false => why,
                };
                self.note.set_text(&note);
                self.note.set_visible(true);
                // Another day may have been asked for in vain.
                self.wanted.replace(None);
                self.select_day();
            }
            Answer::Progress(so_far, all) => {
                self.waited.set_text(&came(so_far, all));
                self.came.set_text(&came(so_far, all));
            }
            Answer::Album(shown) => self.show_photos(shown),
            Answer::Photo(file, picture) => self.show_photo(&file, picture),
            Answer::Failed(why) if self.is_on_photo() => {
                self.coming.set_visible(false);
                self.words.set_text(&why);
            }
            Answer::Failed(why) => self.say(&tr("This album did not come"), &why),
        }
    }

    fn show_days(&self, mut days: Vec<String>) {
        days.reverse();
        let told: Vec<String> = days.iter().map(|day| day_of(day)).collect();
        let told: Vec<&str> = told.iter().map(String::as_str).collect();
        self.filling.set(true);
        self.dates.set_model(Some(&gtk::StringList::new(&told)));
        self.dates.set_sensitive(true);
        self.filling.set(false);
        self.days.replace(days);
        self.select_day();
    }

    /// Chooses in the list the day asked for, else the one shown.
    fn select_day(&self) {
        let (wanted, day) = (self.wanted.borrow(), self.day.borrow());
        let days = self.days.borrow();
        let at = wanted
            .as_ref()
            .or(day.as_ref())
            .and_then(|day| days.iter().position(|known| known == day));
        self.filling.set(true);
        self.dates.set_selected(at.unwrap_or(0) as u32);
        self.filling.set(false);
    }

    /// Shows the albums of the backups of a day, and keeps the one that was
    /// chosen.
    fn show_albums(&self, looks: &[Arc<Look>], day: String) {
        let mut listed = Vec::new();
        for look in looks {
            let drive = (looks.len() > 1).then(|| kept::drive_called(look.library(), look.drive()));
            listed.extend(look.albums().into_iter().map(|album| Listed {
                look: look.clone(),
                drive: drive.clone(),
                album,
            }));
        }
        let listed = in_order(listed, |one| &one.album);
        let chosen = self.chosen.borrow().clone();
        let at = chosen
            .as_ref()
            .and_then(|key| listed.iter().position(|one| one.key() == *key));
        if let Some(at) = at {
            self.look.replace(Some(listed[at].look.clone()));
        }
        let before = self.day.replace(Some(day));
        self.select_day();
        // The storage confirmed what is kept.
        let is_same = {
            let shown = self.listed.borrow();
            shown.len() == listed.len() && shown.iter().zip(&listed).all(|(a, b)| a.is_same(b))
        };
        if before == *self.day.borrow() && is_same {
            self.listed.replace(listed);
            return;
        }
        self.filling.set(true);
        self.albums.remove_all();
        for one in &listed {
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
            texts.set_margin_top(4);
            texts.set_margin_bottom(4);
            let name = gtk::Label::new(Some(&name_of(&one.album)));
            let under = gtk::Label::new(Some(&one.told()));
            under.add_css_class("dim-label");
            under.add_css_class("caption");
            for label in [&name, &under] {
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                texts.append(label);
            }
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&texts));
            row.set_tooltip_text(Some(&tr(
                "See the photos of this album as they were that day",
            )));
            self.albums.append(&row);
        }
        let years: Vec<String> = listed
            .iter()
            .map(|one| match one.album.name {
                Some(_) => year_of(&one.album).to_string(),
                None => String::new(),
            })
            .collect();
        self.albums.set_header_func(move |row, before| {
            let year = |row: &gtk::ListBoxRow| years.get(row.index() as usize);
            let here = year(row);
            if here == before.and_then(year) || here.is_some_and(String::is_empty) {
                return row.set_header(gtk::Widget::NONE);
            }
            let heading = gtk::Label::new(here.map(String::as_str));
            heading.set_xalign(0.0);
            heading.add_css_class("heading");
            heading.set_margin_start(12);
            heading.set_margin_top(8);
            row.set_header(Some(&heading));
        });
        self.filling.set(false);
        self.listed.replace(listed);
        match at {
            // Not while a photo is looked at: it would be taken away.
            Some(at) if !self.is_on_photo() => {
                let row = self.albums.row_at_index(at as i32);
                self.albums.select_row(row.as_ref());
            }
            Some(_) => {}
            None if chosen.is_some() && !self.is_on_photo() => {
                self.stop();
                self.photos.remove_all();
                self.tell_chosen();
                self.say(
                    &tr("This album was not in the backup that day"),
                    &tr("Choose another album, or another day."),
                );
            }
            None => {}
        }
    }

    /// Shows an album, which is downloaded unless it is kept.
    fn choose(&self, index: usize) {
        let (look, folders) = match self.listed.borrow().get(index) {
            Some(one) => {
                self.chosen.replace(Some(one.key()));
                (one.look.clone(), one.album.folders.clone())
            }
            None => return,
        };
        self.look.replace(Some(look.clone()));
        self.stop();
        // They are of another album.
        self.photos.remove_all();
        self.tell_chosen();
        self.waited.set_text(&tr("Asking the storage…"));
        self.sides.set_visible_child_name(WAITING);
        self.ask(&self.ask_photos, Wish::Album(look, folders));
    }

    fn show_photos(&self, shown: Vec<Shown>) {
        let shown: Vec<glib::BoxedAnyObject> =
            shown.into_iter().map(glib::BoxedAnyObject::new).collect();
        self.photos.splice(0, self.photos.n_items(), &shown);
        self.tell_chosen();
        if shown.is_empty() {
            self.say(&tr("No photo in this album"), "");
            return;
        }
        self.sides.set_visible_child_name(PHOTOS);
        self.grid.scroll_to(0, gtk::ListScrollFlags::NONE, None);
    }

    fn is_on_photo(&self) -> bool {
        self.pages.visible_child_name().as_deref() == Some(PHOTO)
    }

    /// Says how many photos are selected.
    fn tell_chosen(&self) {
        let count = self.selection.selection().size() as u32;
        self.bring_back.set_sensitive(count > 0);
        let told = match (count, self.photos.n_items()) {
            (0, 0) => String::new(),
            (0, _) => tr("Tick the photos to bring back to their album."),
            _ => ngettext("{} photo selected", "{} photos selected", count)
                .replace("{}", &count.to_string()),
        };
        self.tell(&told);
    }

    /// Says something beside the button that brings photos back.
    pub fn tell(&self, text: &str) {
        self.chosen_told.set_text(text);
    }

    fn ask_to_bring_back(&self) {
        let Some(look) = self.look.borrow().clone() else {
            return;
        };
        let selected = self.selection.selection();
        let mut photos: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for at in 0..selected.size() {
            let item = self.selection.item(selected.nth(at as u32));
            let Some(item) = item.and_downcast::<glib::BoxedAnyObject>() else {
                continue;
            };
            let shown = item.borrow::<Shown>();
            let stem = shown.photo.files[0].stem.clone();
            photos.entry(shown.folder.clone()).or_default().push(stem);
        }
        let storage = self.storage;
        post(
            &self.source.log,
            Message::BringBack {
                storage,
                look,
                photos,
            },
        );
    }

    /// Shows a photo on the whole screen: its small picture until the photo
    /// itself is there.
    fn look_at_photo(&self, at: u32) {
        let Some(item) = self.photos.item(at) else {
            return;
        };
        self.at.set(at);
        let item = item
            .downcast::<glib::BoxedAnyObject>()
            .expect("the list holds photos");
        let shown = item.borrow::<Shown>();
        let Some(look) = self.look.borrow().clone() else {
            return;
        };
        self.stop();
        self.film.set_media_stream(gtk::MediaStream::NONE);
        self.zoom.reset();
        self.picture.set_paintable(small_of(&shown).as_ref());
        self.kinds.set_visible_child(&self.zoom.scroller);
        let file = shown.file();
        self.words.set_text(&match file {
            Some(_) => shown.words(),
            None => format!("{}\n{}", shown.words(), tr("Not in the storage")),
        });
        self.coming.set_visible(file.is_some());
        self.came.set_text(&tr("Asking the storage…"));
        if !self.is_on_photo() {
            self.pages.set_visible_child_name(PHOTO);
            self.window.fullscreen();
            self.viewer.grab_focus();
        }
        if let Some(name) = file {
            let wish = Wish::Photo(look, shown.folder.clone(), name.to_string());
            self.ask(&self.ask_photos, wish);
        }
    }

    fn show_photo(&self, file: &std::path::Path, picture: Option<gdk::Texture>) {
        self.coming.set_visible(false);
        match picture {
            Some(picture) => self.picture.set_paintable(Some(&picture)),
            None => {
                self.film.set_filename(Some(file));
                self.kinds.set_visible_child(&self.film);
            }
        }
    }

    fn step(&self, by: i32) {
        if let Some(to) = self.at.get().checked_add_signed(by) {
            self.look_at_photo(to);
        }
    }

    fn toggle_full_screen(&self) {
        match self.window.is_fullscreen() {
            true => self.window.unfullscreen(),
            false => self.window.fullscreen(),
        }
    }

    fn leave_photo(&self) {
        self.stop();
        self.film.set_media_stream(gtk::MediaStream::NONE);
        self.picture.set_paintable(gdk::Paintable::NONE);
        self.window.unfullscreen();
        self.pages.set_visible_child_name(LISTS);
        self.grid
            .scroll_to(self.at.get(), gtk::ListScrollFlags::FOCUS, None);
        self.grid.grab_focus();
    }
}

fn small_of(shown: &Shown) -> Option<gdk::Texture> {
    // One that cannot be read shows as one there is none of.
    gdk::Texture::from_bytes(shown.small.as_ref()?).ok()
}

/// What draws the photos of the grid.
fn cells(selection: &gtk::MultiSelection) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let selection = selection.clone();
    let list_item = |item: &glib::Object| {
        item.clone()
            .downcast::<gtk::ListItem>()
            .expect("the factory makes list items")
    };
    factory.connect_setup(move |_, item| {
        // The picture lies over a frame of fixed size, so that a cell keeps
        // its size whatever the size of its picture.
        let space = gtk::Box::new(gtk::Orientation::Vertical, 0);
        space.add_css_class("backup-photo");
        let picture = gtk::Picture::new();
        let film = gtk::Image::from_icon_name("media-playback-start-symbolic");
        film.add_css_class("film-mark");
        film.set_halign(gtk::Align::Center);
        film.set_valign(gtk::Align::Center);
        let lacking = gtk::Label::new(Some(&tr("Not in the storage")));
        lacking.add_css_class("badge");
        lacking.set_halign(gtk::Align::Center);
        lacking.set_valign(gtk::Align::End);
        let frame = gtk::Overlay::new();
        frame.set_child(Some(&space));
        for over in [
            picture.upcast_ref::<gtk::Widget>(),
            film.upcast_ref(),
            lacking.upcast_ref(),
        ] {
            frame.add_overlay(over);
        }
        let item = list_item(item);
        // Ticking a photo selects it along with those already selected.
        let tick = gtk::CheckButton::new();
        tick.add_css_class("photo-tick");
        tick.set_tooltip_text(Some(&tr(
            "Select this photo along with those already selected, to bring them back together",
        )));
        tick.set_halign(gtk::Align::End);
        tick.set_valign(gtk::Align::End);
        item.bind_property("selected", &tick, "active")
            .sync_create()
            .build();
        let (ticked, chosen) = (item.downgrade(), selection.clone());
        tick.connect_toggled(move |tick| {
            // Nothing to do when the tick only follows the selection.
            let line = ticked.upgrade();
            let Some(line) = line.filter(|line| line.is_selected() != tick.is_active()) else {
                return;
            };
            match tick.is_active() {
                true => chosen.select_item(line.position(), false),
                false => chosen.unselect_item(line.position()),
            };
        });
        frame.add_overlay(&tick);
        item.set_child(Some(&frame));
    });
    factory.connect_bind(move |_, item| {
        let item = list_item(item);
        let (Some(frame), Some(row)) = (
            item.child(),
            item.item().and_downcast::<glib::BoxedAnyObject>(),
        ) else {
            return;
        };
        let shown = row.borrow::<Shown>();
        frame.set_tooltip_text(Some(&shown.words()));
        let is_there = shown.file().is_some();
        let mut child = frame.first_child();
        while let Some(part) = child {
            if let Some(picture) = part.downcast_ref::<gtk::Picture>() {
                picture.set_paintable(small_of(&shown).as_ref());
            } else if part.has_css_class("film-mark") {
                part.set_visible(is_film(&shown.photo.files[0].name));
            } else if part.has_css_class("badge") {
                part.set_visible(!is_there);
            }
            child = part.next_sibling();
        }
        match is_there {
            true => frame.remove_css_class("lacking"),
            false => frame.add_css_class("lacking"),
        }
    });
    factory
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(name: Option<&str>, folders: &[&str]) -> Restorable {
        Restorable {
            name: name.map(str::to_string),
            folders: folders.iter().map(|folder| folder.to_string()).collect(),
            ..Restorable::default()
        }
    }

    #[test]
    fn the_latest_albums_come_first_and_the_photos_in_none_last() {
        let albums = vec![
            album(None, &["2026/2026-12-27"]),
            album(Some("Lunch"), &["2025/2025-03 Lunch"]),
            album(Some("Trip"), &["2024/2024-12 Trip", "2026/2026-01 Trip"]),
        ];
        let albums = in_order(albums, |album| album);
        let names: Vec<_> = albums.iter().map(|album| album.name.as_deref()).collect();
        assert_eq!(names, [Some("Trip"), Some("Lunch"), None]);
        assert_eq!(year_of(&albums[0]), "2026");
    }

    #[test]
    fn a_photo_is_looked_at_in_the_first_file_the_storage_holds() {
        use rangee_core::folder_db::{FileRecord, PositionOrigin};
        use rangee_core::scan::Kind;
        let file = |name: &str| FileRecord {
            name: name.to_string(),
            stem: "A".to_string(),
            size: 1,
            mtime: 0,
            sha256: String::new(),
            kind: Kind::of(name),
            taken_at: String::new(),
            dated: true,
            imported_at: String::new(),
            verified_at: None,
            position: None,
            position_origin: PositionOrigin::Photo,
            marked: false,
        };
        let mut shown = Shown {
            folder: "2026/2026-01 Trip".to_string(),
            photo: rangee_core::backup::look::Photo {
                files: vec![file("A.JPG"), file("raw/A.RAF")],
                said: Default::default(),
                lacking: Vec::new(),
            },
            small: None,
        };
        assert_eq!(shown.file(), Some("A.JPG"));
        assert_eq!(shown.words(), "A.JPG");
        shown.photo.lacking.push("A.JPG".to_string());
        shown.photo.said.caption = "On the way ".to_string();
        assert_eq!(shown.file(), Some("raw/A.RAF"));
        assert_eq!(shown.words(), "On the way");
        shown.photo.lacking.push("raw/A.RAF".to_string());
        assert_eq!(shown.file(), None);
    }
}
