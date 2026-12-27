//! The page of the albums: all of them in a table, with what is worth
//! knowing of each and whether each storage gets it.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::gio;
use gtk::glib::{self, format_size};
use gtk::prelude::*;
use rangee_core::backup::Albums;
use rangee_core::library_db::AlbumTarget;
use rangee_core::tally::AlbumSum;

use crate::backup_status::{self, Standing, Underway};
use crate::cost;
use crate::message::{Message, post};
use crate::online_backup::called;
use crate::place::Place;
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
}

impl AlbumRow {
    pub fn there(&self, storage: u32) -> usize {
        let held = self.there.iter().find(|(id, _)| *id == storage);
        held.map_or(0, |(_, photos)| *photos)
    }

    /// Where a click leads: none for the photos without an album.
    fn place(&self) -> Option<Place> {
        let first = AlbumTarget::from_relative_path(self.sum.folders.first()?)?;
        let root = first.album_root()?;
        Some(match self.sum.folders.as_slice() {
            [only] if *only == root => Place::Album(first),
            _ => Place::AlbumFolder(root),
        })
    }
}

/// The three choices there are for an album, the first one telling what it
/// comes to.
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

/// What each of [`choices`] says of an album.
pub const SAID: [Option<bool>; 3] = [None, Some(true), Some(false)];

fn at(said: Option<bool>) -> u32 {
    SAID.iter().position(|one| *one == said).unwrap_or(0) as u32
}

fn choice_list() -> gtk::DropDown {
    let list = gtk::DropDown::from_strings(&[]);
    list.set_halign(gtk::Align::Start);
    list.set_valign(gtk::Align::Center);
    list.set_tooltip_text(Some(&tr(
        "Whether this album goes to this storage. An album goes whole or not at all",
    )));
    list
}

fn show_choice(list: &gtk::DropDown, sends: &Albums, said: Option<bool>) {
    let names = choices(sends);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    list.set_model(Some(&gtk::StringList::new(&names)));
    list.set_selected(at(said));
}

/// The name of a storage and, under it, the list that says whether an album
/// goes there. `said` is what was said of the album, and `chosen` is told
/// what is said next.
pub fn backup_choice(
    storage: &Storage,
    said: Option<bool>,
    chosen: impl Fn(Option<bool>) + 'static,
) -> gtk::Box {
    let list = choice_list();
    show_choice(&list, &storage.sends, said);
    list.connect_selected_notify(move |list| {
        if let Some(send) = SAID.get(list.selected() as usize) {
            chosen(*send);
        }
    });
    let title = gtk::Label::new(Some(&format!("{} {}", tr("Backup:"), called(storage))));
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

/// How the backup of an album stands on a storage, after its icon, and what
/// it costs there.
fn standing_lines(storage: &Storage, underway: &Underway, row: &AlbumRow) -> gtk::Box {
    let (album, photos) = (row.sum.name.as_deref(), row.sum.photos);
    let there = row.there(storage.id);
    let running = underway.running.borrow();
    let standing = backup_status::of_album(storage, running.as_ref(), album, photos, there);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&standing.picture());
    line.append(&small_line(&backup_told(standing, photos, there)));
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
    lines.append(&line);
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

fn days_told(sum: &AlbumSum) -> String {
    match sum.days() {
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
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_sorter(Some(&sorter(order)));
    column.set_resizable(true);
    column
}

pub struct AlbumsPage {
    pub root: gtk::Box,
    sender: Sender<Message>,
    view: gtk::ColumnView,
    rows: gio::ListStore,
    /// The storages, as they are now.
    storages: Rc<RefCell<Vec<Storage>>>,
    underway: Rc<Underway>,
    /// The column of each storage, with what its title says.
    backups: RefCell<Vec<(u32, String, gtk::ColumnViewColumn)>>,
}

impl AlbumsPage {
    pub fn new(
        sender: &Sender<Message>,
        storages: Rc<RefCell<Vec<Storage>>>,
        underway: Rc<Underway>,
    ) -> AlbumsPage {
        let title = gtk::Label::new(Some(&tr("Albums")));
        title.set_xalign(0.0);
        title.add_css_class("title-1");
        let note = gtk::Label::new(Some(&tr(
            "Click an album to open it. An album is backed up whole or not at all: never only some of its photos.",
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
            |row| days_told(&row.sum),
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
            |row| analysed_told(row.sum.photos, row.sum.analysed),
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
        let sorted = gtk::SortListModel::new(Some(rows.clone()), view.sorter());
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
        root.append(&scroller);
        AlbumsPage {
            root,
            sender: sender.clone(),
            view,
            rows,
            storages,
            underway,
            backups: RefCell::default(),
        }
    }

    /// Whether, and how, each album goes to a storage.
    fn backup_column(&self, storage: u32, title: &str) -> gtk::ColumnViewColumn {
        let factory = gtk::SignalListItemFactory::new();
        // Set while a line is given another album: nobody chose anything.
        let filling = Rc::new(Cell::new(false));
        let (sender, being_filled) = (self.sender.clone(), filling.clone());
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let list = choice_list();
            let (sender, filling, about) = (sender.clone(), being_filled.clone(), item.downgrade());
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
                    let send = *send;
                    post(
                        &sender,
                        Message::AlbumBackup {
                            storage,
                            album,
                            send,
                        },
                    );
                }
            });
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 6);
            cell.append(&list);
            item.set_child(Some(&cell));
        });
        let (storages, underway) = (self.storages.clone(), self.underway.clone());
        factory.connect_bind(move |_, item| {
            if let Some(item) = item.downcast_ref::<gtk::ListItem>()
                && let Some(cell) = item.child().and_downcast::<gtk::Box>()
                && let Some(list) = cell.first_child().and_downcast::<gtk::DropDown>()
                && let Some(object) = item.item()
                && let Some(row) = row_of(&object)
                && let Some(of) = storages.borrow().iter().find(|one| one.id == storage)
            {
                let album = row.sum.name.as_deref();
                filling.set(true);
                show_choice(&list, &of.sends, of.sends.said_of(album));
                filling.set(false);
                if let Some(before) = list.next_sibling() {
                    cell.remove(&before);
                }
                cell.append(&standing_lines(of, &underway, &row));
            }
        });
        let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
        column.set_resizable(true);
        column
    }

    pub fn show(&self, albums: Vec<AlbumRow>) {
        let wanted: Vec<(u32, String)> = self
            .storages
            .borrow()
            .iter()
            .filter(|storage| storage.takes_albums())
            .map(|storage| (storage.id, format!("{} {}", tr("Backup:"), called(storage))))
            .collect();
        let shown = self.backups.borrow();
        let same = shown.len() == wanted.len()
            && shown
                .iter()
                .zip(&wanted)
                .all(|((id, title, _), (other, wanted))| id == other && title == wanted);
        drop(shown);
        if !same {
            let columns: Vec<_> = wanted
                .into_iter()
                .map(|(id, title)| {
                    let column = self.backup_column(id, &title);
                    self.view.append_column(&column);
                    (id, title, column)
                })
                .collect();
            for (_, _, column) in self.backups.replace(columns) {
                self.view.remove_column(&column);
            }
        }
        let albums: Vec<glib::BoxedAnyObject> =
            albums.into_iter().map(glib::BoxedAnyObject::new).collect();
        self.rows.splice(0, self.rows.n_items(), &albums);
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

    /// Shows again how an album is backed up, once that was changed.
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
