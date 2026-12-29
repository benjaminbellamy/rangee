//! The settings of the copies on other disks: their list, and what is to be
//! on each.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib::format_size;
use gtk::prelude::*;

use crate::backup_status::Standing;
use crate::local_copies::{Copies, LocalCopy, Seen, icon_told};
use crate::message::{Message, post};
use crate::online_backup::{button, column, note, sends_told};
use crate::place::Place;

/// The name of the tab of the settings about it.
pub const TAB: &str = "copies";

/// How a copy stands, a line for each fact.
fn state_of(copy: &LocalCopy, running: bool) -> Vec<String> {
    let Some(seen) = &copy.seen else {
        return vec![tr("Reading this copy…")];
    };
    let mut lines = Vec::new();
    if !copy.connected {
        lines.push(tr("Away. As seen on {}").replace("{}", &seen.day));
    }
    match seen.standing_of_all(running) {
        Standing::Done => lines.push(tr("All the photos to copy are there")),
        Standing::Nothing => lines.push(tr("No photo is there yet")),
        Standing::Ongoing => lines.push(tr("Being copied…")),
        Standing::Interrupted => lines.push(tr("The last sync was interrupted")),
        Standing::Failed => lines.push(tr("The last sync failed: see the Log")),
        Standing::Pending | Standing::LeftThere => {}
    }
    if !running {
        lines.extend(seen.to_do().told());
    }
    lines
}

/// The room a sync needs, against that there is.
fn room_told(seen: &Seen) -> String {
    let to_do = seen.to_do();
    let mut lines = vec![format!("{} {}", tr("To copy:"), format_size(to_do.to_copy))];
    if to_do.to_free > 0 {
        lines.push(format!("{} {}", tr("To free:"), format_size(to_do.to_free)));
    }
    lines.push(format!(
        "{} {}",
        tr("Free on its disk:"),
        format_size(seen.free)
    ));
    if !seen.has_room() {
        lines.push(tr(
            "There is not enough room: say “Do not copy” of some albums, or make room on the disk.",
        ));
    }
    lines.join("\n")
}

pub struct Setup {
    pub list: gtk::ListBox,
    /// Whether the active drive keeps all the albums.
    pub keep_all: gtk::Switch,
    pub add: gtk::Button,
    pub sync: gtk::Button,
    /// Why there is no copy to show.
    pub none: gtk::Label,
    /// The tabs above the details, one for each copy. Its pages are empty: the
    /// details are the same for all.
    tabs: gtk::Stack,
    /// Holds the details, shown for one copy at a time.
    pub details: gtk::Box,
    stands: gtk::Label,
    pub folder: gtk::Label,
    pub by_default: gtk::Switch,
    pub chosen: gtk::Label,
    pub choose: gtk::Button,
    pub room: gtk::Label,
    sender: Sender<Message>,
    copies: Rc<Copies>,
    edited: RefCell<Option<PathBuf>>,
    /// Set while the details are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
}

impl Setup {
    pub fn new(sender: &Sender<Message>, copies: Rc<Copies>) -> Setup {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let add = button(
            &tr("Add a copy"),
            &tr(
                "Choose an empty folder, on another disk or a NAS, that becomes a second copy of the working drive",
            ),
        );
        let asked = sender.clone();
        add.connect_clicked(move |_| post(&asked, Message::MakeCopy));
        let sync = button(
            &tr("Sync now"),
            &tr("Sync every ticked copy that is connected, one after the other"),
        );
        let asked = sender.clone();
        sync.connect_clicked(move |_| post(&asked, Message::SyncCopies));
        let filling = Rc::new(Cell::new(false));
        let keep_all = gtk::Switch::new();
        keep_all.set_halign(gtk::Align::End);
        keep_all.set_valign(gtk::Align::Center);
        keep_all.set_tooltip_text(Some(&tr(
            "On: every sync brings here the albums this drive lacks. Off: this drive keeps those it holds now, and those you choose",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        keep_all.connect_active_notify(move |switch| {
            if !being_filled.get() {
                post(&asked, Message::KeepAll(switch.is_active()));
            }
        });
        let by_default = gtk::Switch::new();
        by_default.set_halign(gtk::Align::End);
        by_default.set_valign(gtk::Align::Center);
        by_default.set_tooltip_text(Some(&tr(
            "Whether an album is on this copy when nothing else is said of it",
        )));
        let choose = button(
            &tr("See the albums"),
            &tr("Show all the albums, and say of each whether it is on this copy"),
        );
        let asked = sender.clone();
        choose.connect_clicked(move |_| post(&asked, Message::Go(Place::Albums)));

        let tabs = gtk::Stack::new();
        let (asked, being_filled) = (sender.clone(), filling.clone());
        tabs.connect_visible_child_name_notify(move |tabs| {
            if !being_filled.get()
                && let Some(copy) = tabs.visible_child_name()
            {
                post(&asked, Message::EditCopy(PathBuf::from(copy.as_str())));
            }
        });
        let tab_bar = gtk::StackSwitcher::new();
        tab_bar.set_stack(Some(&tabs));
        tab_bar.set_halign(gtk::Align::Center);
        tab_bar.set_margin_top(18);
        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");
        stands.set_margin_top(12);
        let details = column();
        details.append(&tab_bar);
        details.append(&stands);
        let folder = note();
        folder.set_visible(true);
        folder.set_selectable(true);
        folder.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        let room = note();
        room.set_visible(true);
        let chosen = note();
        chosen.set_visible(true);

        let setup = Setup {
            list,
            keep_all,
            add,
            sync,
            none: note(),
            tabs,
            details,
            stands,
            folder,
            by_default,
            chosen,
            choose,
            room,
            sender: sender.clone(),
            copies,
            edited: RefCell::default(),
            filling,
        };
        let (asked, being_filled) = (sender.clone(), setup.filling.clone());
        let tabs = setup.tabs.clone();
        setup.by_default.connect_active_notify(move |switch| {
            if !being_filled.get()
                && let Some(copy) = tabs.visible_child_name()
            {
                let copy = PathBuf::from(copy.as_str());
                post(&asked, Message::CopyByDefault(copy, switch.is_active()));
            }
        });
        setup.show("");
        setup
    }

    /// Shows the details of this copy.
    pub fn edit(&self, copy: &Path, none: &str) {
        self.edited.replace(Some(copy.to_path_buf()));
        self.show(none);
    }

    /// Shows the copies as they are now, or `none`, which tells why there is
    /// none.
    pub fn show(&self, none: &str) {
        let copies = self.copies.list.borrow();
        let edited = self.edited.borrow().clone();
        let edited = copies
            .iter()
            .find(|copy| Some(&copy.root) == edited.as_ref());
        let edited = edited.or(copies.first());
        self.edited.replace(edited.map(|copy| copy.root.clone()));
        self.none.set_text(none);
        self.none.set_visible(copies.is_empty() && !none.is_empty());
        self.fill_list(&copies);
        self.filling.set(true);
        self.keep_all.set_active(self.copies.whole.get());
        self.filling.set(false);
        self.keep_all.set_sensitive(!copies.is_empty());
        let ready =
            |copy: &LocalCopy| copy.used && copy.answers() && self.copies.is_free(&copy.root);
        self.sync.set_sensitive(copies.iter().any(ready));
        self.details.set_visible(edited.is_some());
        let Some(copy) = edited else {
            return;
        };
        self.filling.set(true);
        self.fill_tabs(&copies, copy);
        self.stands.set_text(&match copy.used {
            true => tr("This copy is synced with the others."),
            false => tr("This copy is NOT synced with the others: it is not ticked."),
        });
        self.folder.set_text(&copy.root.display().to_string());
        self.by_default.set_sensitive(copy.answers());
        match &copy.seen {
            Some(seen) => {
                self.by_default.set_active(seen.choice.albums.by_default);
                self.chosen.set_text(&sends_told(&seen.choice.albums));
                self.room.set_text(&room_told(seen));
                if seen.has_room() {
                    self.room.remove_css_class("error");
                } else {
                    self.room.add_css_class("error");
                }
            }
            None => {
                self.chosen.set_text("");
                self.room.set_text(&tr("Reading this copy…"));
            }
        }
        self.filling.set(false);
    }

    fn fill_list(&self, copies: &[LocalCopy]) {
        self.list.remove_all();
        self.list.set_visible(!copies.is_empty());
        for copy in copies {
            let running = self.copies.is_running(&copy.root);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let name = gtk::Label::new(Some(&copy.called()));
            name.set_xalign(0.0);
            name.set_wrap(true);
            texts.append(&name);
            for text in state_of(copy, running) {
                let label = gtk::Label::new(Some(&text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.add_css_class("caption");
                label.add_css_class("dim-label");
                texts.append(&label);
            }
            let check = gtk::CheckButton::new();
            check.set_child(Some(&texts));
            check.set_hexpand(true);
            check.set_tooltip_text(Some(&tr(
                "Sync this copy with the others, and show it with the albums",
            )));
            check.set_active(copy.used);
            let (sender, root) = (self.sender.clone(), copy.root.clone());
            check.connect_toggled(move |check| {
                post(
                    &sender,
                    Message::CopyTicked(root.clone(), check.is_active()),
                );
            });
            line.append(&check);
            if let Some(seen) = &copy.seen {
                let standing = seen.standing_of_all(running);
                line.append(&standing.picture(&icon_told(standing)));
            }
            let edit = button(
                &tr("Edit"),
                &tr("Show the details of this copy below: its folder, its albums and its room"),
            );
            let (sender, root) = (self.sender.clone(), copy.root.clone());
            edit.connect_clicked(move |_| post(&sender, Message::EditCopy(root.clone())));
            line.append(&edit);
            let remove = button(
                &tr("Remove"),
                &tr("Take this copy off the list. What it holds stays on its disk"),
            );
            let (sender, root) = (self.sender.clone(), copy.root.clone());
            remove.connect_clicked(move |_| post(&sender, Message::RemoveDrive(root.clone())));
            remove.set_sensitive(!running);
            line.append(&remove);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&line));
            self.list.append(&row);
        }
    }

    /// One tab for each copy, `shown` being the one of the details.
    fn fill_tabs(&self, copies: &[LocalCopy], shown: &LocalCopy) {
        while let Some(page) = self.tabs.first_child() {
            self.tabs.remove(&page);
        }
        for copy in copies {
            let name = copy.root.display().to_string();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            self.tabs.add_titled(&page, Some(&name), &copy.called());
            if copy.root == shown.root {
                self.tabs.set_visible_child_name(&name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::local_copies::Held;
    use rangee_core::backup::Albums;
    use rangee_core::kept_albums::KeptAlbums;

    fn copy(there: usize, free: u64) -> LocalCopy {
        let held = Held {
            photos: 3,
            there,
            whole: there,
            bytes: 10,
            lacking: 100,
        };
        LocalCopy {
            root: PathBuf::from("/media/disk/Photos"),
            connected: true,
            used: true,
            seen: Some(Seen {
                library: "one".to_string(),
                free,
                day: "2026-12-28".to_string(),
                unfinished: None,
                choice: KeptAlbums::new(Albums::all(), BTreeSet::new()),
                albums: [(Some("Tour".to_string()), held)].into(),
            }),
        }
    }

    #[test]
    fn a_copy_says_what_is_to_be_done_and_when_it_was_seen() {
        assert_eq!(state_of(&copy(1, 0), false), ["2 photos to copy"]);
        assert_eq!(state_of(&copy(1, 0), true), ["Being copied…"]);
        assert_eq!(
            state_of(&copy(3, 0), false),
            ["All the photos to copy are there"]
        );
        let mut away = copy(1, 0);
        away.connected = false;
        assert_eq!(
            state_of(&away, false),
            ["Away. As seen on 2026-12-28", "2 photos to copy"]
        );
        away.seen = None;
        assert_eq!(state_of(&away, false), ["Reading this copy…"]);
    }

    #[test]
    fn a_disk_that_is_too_small_is_told() {
        let told = |free| room_told(copy(1, free).seen.as_ref().unwrap());
        assert!(told(99).contains("not enough room"));
        assert!(!told(100).contains("not enough room"));
    }
}
