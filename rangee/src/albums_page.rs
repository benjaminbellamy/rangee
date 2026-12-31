//! The page of the albums: all of them in a table, with what is worth
//! knowing of each and whether each storage gets it.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::gio;
use gtk::glib::{self, format_size};
use gtk::prelude::*;
use rangee_core::album_memory::AlbumAway;
use rangee_core::backup::Albums;
use rangee_core::library_db::AlbumTarget;
use rangee_core::tally::{AlbumSum, Safety};

use crate::albums_away;
use crate::backup_status::{self, Standing, Underway};
use crate::cost;
use crate::local_copies::{self, Copies, LocalCopy};
use crate::message::{Message, post};
use crate::online_backup::called;
use crate::place::Place;
use crate::safety;
use crate::settings::Storage;

/// The room around the page.
const PAGE_MARGIN: i32 = 24;

/// An album of the table.
#[derive(Debug, Clone)]
pub struct AlbumRow {
    pub sum: AlbumSum,
    /// How many of its photos each storage holds, by the number of the
    /// storage, as far as this computer remembers.
    pub there: Vec<(u32, usize)>,
    /// The open drive that holds it: none for an album that is away.
    pub drive: Option<PathBuf>,
    /// Whether that is the drive the backups are made of.
    pub on_first: bool,
    /// Told when no open drive holds it.
    pub away: Option<Arc<AlbumAway>>,
}

impl AlbumRow {
    fn of_away(away: &Arc<AlbumAway>) -> AlbumRow {
        let album = &away.album;
        AlbumRow {
            sum: AlbumSum {
                name: Some(album.name.clone()),
                photos: album.photos.len(),
                bytes: album.bytes,
                seen: album.photos.clone(),
                ..AlbumSum::default()
            },
            there: Vec::new(),
            drive: None,
            on_first: false,
            away: Some(away.clone()),
        }
    }

    pub fn there(&self, storage: u32) -> usize {
        let held = self.there.iter().find(|(id, _)| *id == storage);
        held.map_or(0, |(_, photos)| *photos)
    }

    /// Where a click leads: none for the photos without an album.
    fn place(&self) -> Option<Place> {
        match &self.away {
            Some(away) => albums_away::place_of(away),
            None => place_of(&self.sum.folders),
        }
    }
}

/// The page of the album that has these folders.
pub fn place_of(folders: &[String]) -> Option<Place> {
    let first = AlbumTarget::from_relative_path(folders.first()?)?;
    let root = first.album_root()?;
    Some(match folders {
        [only] if *only == root => Place::Album(first),
        _ => Place::AlbumFolder(root),
    })
}

/// How far each album of the active drive follows the 3-2-1 rule, by name.
pub type Safeties = Rc<RefCell<HashMap<String, Safety>>>;

/// The albums of the open drives, and their copies.
#[derive(Debug)]
pub struct Summed {
    pub albums: Vec<AlbumRow>,
    pub copies: Vec<LocalCopy>,
    /// Whether each open drive keeps all the albums, the first one first.
    pub whole: Vec<(PathBuf, bool)>,
}

/// Where an album can go besides the active drive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Keeper {
    /// By its number.
    Storage(u32),
    /// By its place.
    Copy(PathBuf),
}

impl Keeper {
    /// What tells that an album goes there or not.
    pub fn told(&self, album: Option<String>, said: Option<bool>) -> Message {
        match self {
            Keeper::Storage(storage) => Message::AlbumBackup {
                storage: *storage,
                album,
                send: said,
            },
            Keeper::Copy(copy) => Message::AlbumCopy {
                copy: copy.clone(),
                album,
                said,
            },
        }
    }
}

/// The three choices there are for an album on a storage, the first one
/// telling what it comes to.
pub fn choices(sends: &Albums) -> [String; 3] {
    [
        if sends.by_default {
            tr("Default (back up)")
        } else {
            tr("Default (do not back up)")
        },
        tr("Back up"),
        tr("Do not back up"),
    ]
}

/// The same for a copy.
pub fn copy_choices(copied: &Albums) -> [String; 3] {
    [
        if copied.by_default {
            tr("Default (copy)")
        } else {
            tr("Default (do not copy)")
        },
        tr("Copy"),
        tr("Do not copy"),
    ]
}

/// What each of [`choices`] says of an album.
pub const SAID: [Option<bool>; 3] = [None, Some(true), Some(false)];

fn at(said: Option<bool>) -> u32 {
    SAID.iter().position(|one| *one == said).unwrap_or(0) as u32
}

fn choice_list(tooltip: &str) -> gtk::DropDown {
    let list = gtk::DropDown::from_strings(&[]);
    list.set_halign(gtk::Align::Start);
    list.set_valign(gtk::Align::Center);
    list.set_tooltip_text(Some(tooltip));
    list
}

fn about_storage() -> String {
    tr(
        "Back up the albums you could not bear to lose; leave out those not worth paying for. An album goes whole or not at all",
    )
}

fn about_copy() -> String {
    tr(
        "Leave out the albums you do not need there, to save room. The next sync does it: “Do not copy” deletes the album from this copy",
    )
}

fn show_choice(list: &gtk::DropDown, names: [String; 3], said: Option<bool>) {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    list.set_model(Some(&gtk::StringList::new(&names)));
    list.set_selected(at(said));
}

/// The title of what is about a storage.
pub fn storage_title(storage: &Storage) -> String {
    format!("{} {}", tr("Backup:"), called(storage))
}

/// The title of what is about a copy.
pub fn copy_title(copy: &LocalCopy) -> String {
    format!("{} {}", tr("Copy:"), copy.called())
}

/// The name of a storage and, under it, the list that says whether an album
/// goes there. `said` is what was said of the album, and `chosen` is told
/// what is said next.
pub fn backup_choice(
    storage: &Storage,
    said: Option<bool>,
    chosen: impl Fn(Option<bool>) + 'static,
) -> gtk::Box {
    let list = choice_list(&about_storage());
    show_choice(&list, choices(&storage.sends), said);
    titled_choice(&storage_title(storage), list, chosen)
}

/// The same for a copy, which cannot be chosen while it is away.
pub fn copy_choice(
    copy: &LocalCopy,
    said: Option<bool>,
    chosen: impl Fn(Option<bool>) + 'static,
) -> gtk::Box {
    let list = choice_list(&about_copy());
    show_copy_choice(&list, copy, said);
    titled_choice(&copy_title(copy), list, chosen)
}

fn show_copy_choice(list: &gtk::DropDown, copy: &LocalCopy, said: Option<bool>) {
    if let Some(seen) = &copy.seen {
        show_choice(list, copy_choices(&seen.choice.albums), said);
    }
    list.set_visible(copy.seen.is_some());
    list.set_sensitive(copy.answers());
}

fn titled_choice(
    title: &str,
    list: gtk::DropDown,
    chosen: impl Fn(Option<bool>) + 'static,
) -> gtk::Box {
    list.connect_selected_notify(move |list| {
        if let Some(send) = SAID.get(list.selected() as usize) {
            chosen(*send);
        }
    });
    let title = gtk::Label::new(Some(title));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.add_css_class("caption");
    title.add_css_class("dim-label");
    let choice = gtk::Box::new(gtk::Orientation::Vertical, 2);
    choice.append(&title);
    choice.append(&list);
    choice
}

/// What is said of a backup that stands so, on a storage that holds `there` of
/// the photos.
fn backup_told(standing: Standing, photos: usize, there: usize) -> String {
    let counted = |text: String, count: usize| text.replace("{}", &count.to_string());
    let to_send = photos.saturating_sub(there);
    let sent_later = || {
        let text = ngettext("{} photo to send", "{} photos to send", to_send as u32);
        counted(text, to_send)
    };
    match standing {
        Standing::Done => tr("Backed up"),
        Standing::Nothing => tr("Not backed up"),
        Standing::Ongoing => tr("Being sent…"),
        Standing::Pending => sent_later(),
        Standing::Interrupted => format!("{} {}", tr("Interrupted:"), sent_later()),
        Standing::Failed => format!("{} {}", tr("Failed:"), sent_later()),
        Standing::LeftThere => {
            let text = ngettext(
                "No longer backed up, {} photo is still online",
                "No longer backed up, {} photos are still online",
                there as u32,
            );
            counted(text, there)
        }
    }
}

fn small_line(text: &str) -> gtk::Label {
    let line = gtk::Label::new(Some(text));
    line.set_xalign(0.0);
    line.add_css_class("caption");
    line.add_css_class("dim-label");
    line
}

/// The icon of a standing, that says `under_pointer`, then its words.
fn standing_line(standing: Standing, under_pointer: &str, words: &str) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&standing.picture(under_pointer));
    line.append(&small_line(words));
    line
}

/// How an album stands on a copy, and when that was seen if the copy is
/// away.
fn copy_lines(copy: &LocalCopy, copies: &Copies, album: Option<&str>, photos: usize) -> gtk::Box {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let Some(seen) = &copy.seen else {
        lines.append(&small_line(&tr("Reading this copy…")));
        return lines;
    };
    let standing = seen.standing(album, photos, copies.is_running(&copy.root));
    lines.append(&standing_line(
        standing,
        &local_copies::icon_told(standing),
        &seen.told(standing, album, photos),
    ));
    if !copy.connected {
        let when = small_line(&tr("Away. As seen on {}").replace("{}", &seen.day));
        when.set_tooltip_text(Some(&tr("Connect this copy to choose its albums")));
        lines.append(&when);
    }
    lines
}

/// How the backup of an album stands on a storage, after its icon, and what
/// it costs there.
fn standing_lines(storage: &Storage, underway: &Underway, row: &AlbumRow) -> gtk::Box {
    let (album, photos) = (row.sum.name.as_deref(), row.sum.photos);
    let there = row.there(storage.id);
    let running = underway.running.borrow();
    let standing = backup_status::of_album(storage, running.as_ref(), album, photos, there);
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
    lines.append(&standing_line(
        standing,
        &standing.told(),
        &backup_told(standing, photos, there),
    ));
    // Of an album that does not go there: what it would cost.
    let (says, bytes) = match standing {
        Standing::Nothing => (tr("It would cost"), row.sum.bytes),
        _ => (tr("It costs"), cost::paid_for(storage, row)),
    };
    if let Some(euros) = cost::a_month(storage, bytes) {
        let price = small_line(&format!("{says} {}", cost::told(euros)));
        price.set_tooltip_text(Some(&cost::how()));
        lines.append(&price);
    }
    lines
}

/// How many of the photos of an album were analysed.
fn analysed_told(photos: usize, analysed: usize) -> String {
    if analysed >= photos {
        tr("All")
    } else if analysed == 0 {
        tr("None")
    } else {
        format!("{analysed} / {photos}")
    }
}

/// The first and the last days of an album.
pub fn days_told(days: Option<(chrono::NaiveDate, chrono::NaiveDate)>) -> String {
    match days {
        Some((first, last)) if first == last => first.to_string(),
        Some((first, last)) => format!("{first} → {last}"),
        None => String::new(),
    }
}

fn row_of(item: &glib::Object) -> Option<std::cell::Ref<'_, AlbumRow>> {
    item.downcast_ref::<glib::BoxedAnyObject>()
        .map(|item| item.borrow::<AlbumRow>())
}

fn sorter(order: fn(&AlbumRow, &AlbumRow) -> Ordering) -> gtk::CustomSorter {
    gtk::CustomSorter::new(move |a, b| match (row_of(a), row_of(b)) {
        (Some(a), Some(b)) => order(&a, &b).into(),
        _ => gtk::Ordering::Equal,
    })
}

fn text_column(
    title: &str,
    text: fn(&AlbumRow) -> String,
    order: fn(&AlbumRow, &AlbumRow) -> Ordering,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            let label = gtk::Label::new(None);
            label.set_xalign(0.0);
            let shown = item.downgrade();
            albums_away::tell_on_hover(&label, move || {
                let object = shown.upgrade()?.item()?;
                row_of(&object)?.away.clone()
            });
            item.set_child(Some(&label));
        }
    });
    factory.connect_bind(move |_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>()
            && let Some(label) = item.child().and_downcast::<gtk::Label>()
            && let Some(object) = item.item()
            && let Some(row) = row_of(&object)
        {
            label.set_text(&text(&row));
            match row.away {
                Some(_) => label.add_css_class("dim-label"),
                None => label.remove_css_class("dim-label"),
            }
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_sorter(Some(&sorter(order)));
    column.set_resizable(true);
    column
}

/// How far each album follows the 3-2-1 rule.
fn safety_column(safeties: &Safeties) -> gtk::ColumnViewColumn {
    let of = |safeties: &Safeties, row: &AlbumRow| match &row.away {
        Some(away) => away.safety,
        None => safeties.borrow().get(row.sum.name.as_ref()?).copied(),
    };
    let factory = gtk::SignalListItemFactory::new();
    let known = safeties.clone();
    factory.connect_bind(move |_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>()
            && let Some(object) = item.item()
            && let Some(row) = row_of(&object)
        {
            // The photos filed by day are no album.
            let shown = row.sum.name.is_some();
            item.set_child(shown.then(|| safety::icons(of(&known, &row))).as_ref());
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(&safety::title()), Some(factory));
    let known = safeties.clone();
    column.set_sorter(Some(&gtk::CustomSorter::new(move |a, b| {
        let followed = |item: &glib::Object| {
            let safety = row_of(item).and_then(|row| of(&known, &row))?;
            Some(safety.follows().into_iter().filter(|part| *part).count())
        };
        followed(a).cmp(&followed(b)).into()
    })));
    column.set_resizable(true);
    column
}

pub struct AlbumsPage {
    pub root: gtk::Box,
    sender: Sender<Message>,
    view: gtk::ColumnView,
    rows: gio::ListStore,
    /// Those that are only on other drives, below or among the others.
    away: gio::ListStore,
    show_away: gtk::CheckButton,
    /// The storages, as they are now.
    storages: Rc<RefCell<Vec<Storage>>>,
    underway: Rc<Underway>,
    copies: Rc<Copies>,
    /// The column of each copy and storage, with what its title says.
    keepers: RefCell<Vec<(Keeper, String, gtk::ColumnViewColumn)>>,
}

impl AlbumsPage {
    pub fn new(
        sender: &Sender<Message>,
        storages: Rc<RefCell<Vec<Storage>>>,
        underway: Rc<Underway>,
        copies: Rc<Copies>,
        safeties: Safeties,
    ) -> AlbumsPage {
        let title = gtk::Label::new(Some(&tr("Albums")));
        title.set_xalign(0.0);
        title.add_css_class("title-1");
        let note = gtk::Label::new(Some(&tr(
            "Click an album to open it. An album is copied, or backed up, whole or not at all: never only some of its photos.",
        )));
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");

        let rows = gio::ListStore::new::<glib::BoxedAnyObject>();
        let view = gtk::ColumnView::new(None::<gtk::NoSelection>);
        view.set_single_click_activate(true);
        view.set_show_row_separators(true);
        view.add_css_class("albums");
        let name = text_column(
            &tr("Album"),
            |row| row.sum.name.clone().unwrap_or_else(|| tr("Filed by day")),
            |a, b| {
                let key = |row: &AlbumRow| row.sum.name.as_ref().map(|name| name.to_lowercase());
                key(a).cmp(&key(b))
            },
        );
        // The name keeps its room beside the columns of the storages.
        name.set_fixed_width(220);
        name.set_expand(true);
        view.append_column(&name);
        let dates = text_column(
            &tr("Dates"),
            |row| days_told(row.sum.days()),
            |a, b| a.sum.days().cmp(&b.sum.days()),
        );
        view.append_column(&dates);
        view.append_column(&text_column(
            &tr("Photos"),
            |row| row.sum.photos.to_string(),
            |a, b| a.sum.photos.cmp(&b.sum.photos),
        ));
        view.append_column(&text_column(
            &tr("Size"),
            |row| format_size(row.sum.bytes).to_string(),
            |a, b| a.sum.bytes.cmp(&b.sum.bytes),
        ));
        view.append_column(&text_column(
            &tr("Analysed"),
            |row| match row.away {
                // Its drive is not read.
                Some(_) => String::new(),
                None => analysed_told(row.sum.photos, row.sum.analysed),
            },
            |a, b| {
                let left = |row: &AlbumRow| row.sum.photos.saturating_sub(row.sum.analysed);
                left(a).cmp(&left(b))
            },
        ));
        view.append_column(&text_column(
            &tr("Marked for the trash"),
            |row| match row.sum.marked {
                0 => String::new(),
                marked => marked.to_string(),
            },
            |a, b| a.sum.marked.cmp(&b.sum.marked),
        ));
        view.append_column(&safety_column(&safeties));
        let away = gio::ListStore::new::<glib::BoxedAnyObject>();
        let both = gio::ListStore::new::<gio::ListStore>();
        both.extend_from_slice(&[rows.clone(), away.clone()]);
        let all = gtk::FlattenListModel::new(Some(both));
        let sorted = gtk::SortListModel::new(Some(all), view.sorter());
        view.set_model(Some(&gtk::NoSelection::new(Some(sorted))));
        // The latest first, until another title is clicked.
        view.sort_by_column(Some(&dates), gtk::SortType::Descending);
        let to = sender.clone();
        view.connect_activate(move |view, position| {
            let item = view.model().and_then(|rows| rows.item(position));
            let place = item.and_then(|item| row_of(&item).and_then(|row| row.place()));
            if let Some(place) = place {
                post(&to, Message::Go(place));
            }
        });
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_child(Some(&view));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(PAGE_MARGIN);
        root.set_margin_bottom(PAGE_MARGIN);
        root.set_margin_start(PAGE_MARGIN);
        root.set_margin_end(PAGE_MARGIN);
        root.append(&title);
        root.append(&note);
        let show_away = gtk::CheckButton::with_label(&albums_away::about_showing());
        show_away.set_halign(gtk::Align::Start);
        show_away.set_tooltip_text(Some(&tr(
            "To find which drive an album is on, even when it is not connected. Those that are not on the drive you use now are grey.",
        )));
        show_away.set_visible(false);
        let to = sender.clone();
        show_away.connect_toggled(move |show| {
            post(&to, Message::ShowAlbumsAway(show.is_active()));
        });
        root.append(&show_away);
        root.append(&scroller);
        AlbumsPage {
            root,
            sender: sender.clone(),
            view,
            rows,
            away,
            show_away,
            storages,
            underway,
            copies,
            keepers: RefCell::default(),
        }
    }

    /// Whether, and how, each album goes to a storage or a copy.
    fn keeper_column(&self, keeper: &Keeper, title: &str) -> gtk::ColumnViewColumn {
        let factory = gtk::SignalListItemFactory::new();
        // Set while a line is given another album: nobody chose anything.
        let filling = Rc::new(Cell::new(false));
        let (sender, being_filled) = (self.sender.clone(), filling.clone());
        let to = keeper.clone();
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let list = choice_list(&match to {
                Keeper::Storage(_) => about_storage(),
                Keeper::Copy(_) => about_copy(),
            });
            let (sender, filling, about) = (sender.clone(), being_filled.clone(), item.downgrade());
            let to = to.clone();
            list.connect_selected_notify(move |list| {
                if filling.get() {
                    return;
                }
                let object = about.upgrade().and_then(|item| item.item());
                let album = object
                    .as_ref()
                    .and_then(row_of)
                    .map(|row| row.sum.name.clone());
                if let Some((album, send)) = album.zip(SAID.get(list.selected() as usize)) {
                    post(&sender, to.told(album, *send));
                }
            });
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 6);
            cell.append(&list);
            item.set_child(Some(&cell));
        });
        let (storages, underway) = (self.storages.clone(), self.underway.clone());
        let (copies, of) = (self.copies.clone(), keeper.clone());
        factory.connect_bind(move |_, item| {
            if let Some(item) = item.downcast_ref::<gtk::ListItem>()
                && let Some(cell) = item.child().and_downcast::<gtk::Box>()
                && let Some(list) = cell.first_child().and_downcast::<gtk::DropDown>()
                && let Some(object) = item.item()
                && let Some(row) = row_of(&object)
            {
                let album = row.sum.name.as_deref();
                // A copy only takes the albums of the drive it is a copy of.
                cell.set_visible(match &of {
                    Keeper::Storage(_) => row.on_first,
                    Keeper::Copy(root) => copies.find(root).map(|copy| copy.of) == row.drive,
                });
                filling.set(true);
                let lines = match &of {
                    Keeper::Storage(id) => {
                        let storages = storages.borrow();
                        storages.iter().find(|one| one.id == *id).map(|storage| {
                            let sends = &storage.sends;
                            show_choice(&list, choices(sends), sends.said_of(album));
                            standing_lines(storage, &underway, &row)
                        })
                    }
                    Keeper::Copy(root) => copies.find(root).map(|copy| {
                        show_copy_choice(&list, &copy, copy.said_of(album));
                        copy_lines(&copy, &copies, album, row.sum.photos)
                    }),
                };
                filling.set(false);
                if let Some(before) = list.next_sibling() {
                    cell.remove(&before);
                }
                if let Some(lines) = lines {
                    cell.append(&lines);
                }
            }
        });
        let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
        column.set_resizable(true);
        column
    }

    pub fn show(&self, albums: Vec<AlbumRow>) {
        self.show_keepers();
        let albums: Vec<glib::BoxedAnyObject> =
            albums.into_iter().map(glib::BoxedAnyObject::new).collect();
        self.rows.splice(0, self.rows.n_items(), &albums);
    }

    /// Shows again how far the albums follow the 3-2-1 rule.
    pub fn show_safety(&self) {
        self.fill_lines_again();
    }

    /// Lists the albums that are only on other drives, in grey, if they are to
    /// be `shown`.
    pub fn show_away(&self, albums: &[Arc<AlbumAway>], shown: bool) {
        self.show_away.set_visible(!albums.is_empty());
        self.show_away.set_active(shown);
        let albums = if shown { albums } else { &[] };
        let rows: Vec<glib::BoxedAnyObject> = albums
            .iter()
            .map(|away| glib::BoxedAnyObject::new(AlbumRow::of_away(away)))
            .collect();
        self.away.splice(0, self.away.n_items(), &rows);
    }

    /// Gives a column to each copy and storage that is ticked. The copies come
    /// before the storages.
    fn show_keepers(&self) {
        let mut wanted: Vec<(Keeper, String)> = Vec::new();
        for copy in &self.copies.all() {
            wanted.push((Keeper::Copy(copy.root.clone()), copy_title(copy)));
        }
        for storage in self.storages.borrow().iter() {
            if storage.takes_albums() {
                wanted.push((Keeper::Storage(storage.id), storage_title(storage)));
            }
        }
        let shown = self.keepers.borrow();
        let same = shown.len() == wanted.len()
            && shown
                .iter()
                .zip(&wanted)
                .all(|((id, title, _), (other, wanted))| id == other && title == wanted);
        drop(shown);
        if !same {
            let columns: Vec<_> = wanted
                .into_iter()
                .map(|(keeper, title)| {
                    let column = self.keeper_column(&keeper, &title);
                    self.view.append_column(&column);
                    (keeper, title, column)
                })
                .collect();
            for (_, _, column) in self.keepers.replace(columns) {
                self.view.remove_column(&column);
            }
        }
    }

    /// How much is paid for on each storage, by its number.
    pub fn weights(&self) -> HashMap<u32, u64> {
        let rows: Vec<glib::Object> = self.rows.iter::<glib::Object>().flatten().collect();
        let storages = self.storages.borrow();
        let weight = |storage: &Storage| {
            let albums = rows.iter().filter_map(row_of);
            albums.map(|album| cost::paid_for(storage, &album)).sum()
        };
        storages.iter().map(|one| (one.id, weight(one))).collect()
    }

    /// How heavy an album is on the drive.
    pub fn weight_of(&self, name: Option<&str>) -> u64 {
        let rows: Vec<glib::Object> = self.rows.iter::<glib::Object>().flatten().collect();
        let mut albums = rows.iter().filter_map(row_of);
        albums
            .find(|album| album.sum.name.as_deref() == name)
            .map_or(0, |album| album.sum.bytes)
    }

    /// How many photos each album of the drive at `drive` has.
    pub fn photos_on(&self, drive: &Path) -> Vec<(Option<String>, usize)> {
        let rows: Vec<glib::Object> = self.rows.iter::<glib::Object>().flatten().collect();
        let albums = rows.iter().filter_map(row_of);
        albums
            .filter(|album| album.drive.as_deref() == Some(drive))
            .map(|album| (album.sum.name.clone(), album.sum.photos))
            .collect()
    }

    /// How many albums each storage holds something of, by its number.
    pub fn albums_there(&self) -> HashMap<u32, usize> {
        let rows: Vec<glib::Object> = self.rows.iter::<glib::Object>().flatten().collect();
        let count = |storage: &Storage| {
            let albums = rows.iter().filter_map(row_of);
            albums
                .filter(|album| album.sum.name.is_some() && album.there(storage.id) > 0)
                .count()
        };
        let storages = self.storages.borrow();
        storages.iter().map(|one| (one.id, count(one))).collect()
    }

    /// How the backup of an album stands on a storage, for the right panel;
    /// `None` until the albums were counted.
    pub fn standing_of(&self, storage: &Storage, album: &str) -> Option<gtk::Box> {
        let objects = self.rows.iter::<glib::Object>().flatten();
        let rows: Vec<glib::Object> = objects.collect();
        let row = rows
            .iter()
            .filter_map(row_of)
            .find(|row| row.sum.name.as_deref() == Some(album))?;
        Some(standing_lines(storage, &self.underway, &row))
    }

    /// How an album stands on a copy, for the right panel.
    pub fn standing_on_copy(&self, copy: &LocalCopy, album: &str) -> gtk::Box {
        let objects = self.rows.iter::<glib::Object>().flatten();
        let rows: Vec<glib::Object> = objects.collect();
        let row = rows
            .iter()
            .filter_map(row_of)
            .filter(|row| row.drive.as_ref() == Some(&copy.of))
            .find(|row| row.sum.name.as_deref() == Some(album));
        let photos = row.map_or(0, |row| row.sum.photos);
        copy_lines(copy, &self.copies, Some(album), photos)
    }

    /// Shows the copies again, once what is known of them changed.
    pub fn show_copies_again(&self) {
        self.show_keepers();
        self.fill_lines_again();
    }

    /// A line given the same row is not filled again: each is given a copy.
    fn fill_lines_again(&self) {
        let rows: Vec<glib::Object> = self.rows.iter::<glib::Object>().flatten().collect();
        let anew: Vec<glib::BoxedAnyObject> = rows
            .iter()
            .filter_map(row_of)
            .map(|row| glib::BoxedAnyObject::new(row.clone()))
            .collect();
        self.rows.splice(0, self.rows.n_items(), &anew);
    }

    /// Shows again how an album is copied and backed up, once that was
    /// changed.
    pub fn show_again(&self, album: Option<&str>) {
        let at = (0..self.rows.n_items()).find(|at| {
            let object = self.rows.item(*at);
            let row = object.as_ref().and_then(row_of);
            row.is_some_and(|row| row.sum.name.as_deref() == album)
        });
        if let Some(at) = at {
            let row = self.rows.item(at);
            if let Some(row) = row.as_ref().and_then(row_of).map(|row| row.clone()) {
                self.rows.splice(at, 1, &[glib::BoxedAnyObject::new(row)]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_album_says_how_its_backup_stands() {
        let told = |standing, there| backup_told(standing, 3, there);
        assert_eq!(told(Standing::Done, 3), "Backed up");
        assert_eq!(told(Standing::Pending, 2), "1 photo to send");
        assert_eq!(told(Standing::Failed, 0), "Failed: 3 photos to send");
        assert_eq!(
            told(Standing::Interrupted, 1),
            "Interrupted: 2 photos to send"
        );
        assert_eq!(told(Standing::Nothing, 0), "Not backed up");
        assert!(told(Standing::LeftThere, 2).contains("2 photos are still online"));
    }

    #[test]
    fn the_default_says_what_it_comes_to() {
        assert!(copy_choices(&Albums::all())[0].contains("(copy)"));
        assert!(copy_choices(&Albums::default())[0].contains("(do not copy)"));
        assert!(choices(&Albums::all())[0].contains("(back up)"));
        assert!(choices(&Albums::default())[0].contains("(do not back up)"));
        for (index, said) in SAID.into_iter().enumerate() {
            assert_eq!(at(said), index as u32);
        }
    }

    #[test]
    fn a_click_leads_to_the_whole_album() {
        let row = |folders: &[&str]| AlbumRow {
            sum: AlbumSum {
                folders: folders.iter().map(|folder| folder.to_string()).collect(),
                ..AlbumSum::default()
            },
            there: vec![(2, 5)],
            drive: Some(PathBuf::from("/media/Photos")),
            on_first: true,
            away: None,
        };
        let one = row(&["2026/2026-08 Shoot"]);
        assert!(matches!(one.place(), Some(Place::Album(_))));
        assert_eq!((one.there(2), one.there(1)), (5, 0));
        let several = row(&[
            "2026/2026-08 Shoot/2026-08-12",
            "2026/2026-08 Shoot/2026-08-13",
        ]);
        assert_eq!(
            several.place(),
            Some(Place::AlbumFolder("2026/2026-08 Shoot".to_string()))
        );
        // The photos filed by day have no page of their own.
        assert_eq!(row(&["2026/2026-08/2026-08-12"]).place(), None);
    }

    #[test]
    fn the_analysis_is_told_shortly() {
        assert_eq!(analysed_told(3, 3), "All");
        assert_eq!(analysed_told(3, 0), "None");
        assert_eq!(analysed_told(3, 1), "1 / 3");
    }
}
