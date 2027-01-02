//! The settings of a copy on another disk, in their window: what is to be on
//! it.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib::format_size;

use crate::backup_status::Standing;
use crate::local_copies::{Copies, LocalCopy, Seen};
use crate::message::{Message, post};
use crate::online_backup::{button, note, sends_told};
use crate::place::Place;
use crate::window::folder_name;

const WIDTH: i32 = 820;

/// How a copy stands, in a few words.
fn stands(copy: &LocalCopy, running: bool) -> String {
    let Some(seen) = &copy.seen else {
        return tr("Reading this copy…");
    };
    match seen.standing_of_all(running) {
        Standing::Done => tr("Up to date"),
        Standing::Nothing => tr("No photo is there yet"),
        Standing::Ongoing => tr("Being copied…"),
        Standing::Interrupted => tr("The last sync was interrupted"),
        Standing::Failed => tr("The last sync failed: see the Log"),
        Standing::Pending | Standing::LeftThere => tr("Waiting for the next sync"),
    }
}

/// The room a sync needs, against that there is.
fn room_told(seen: &Seen) -> String {
    let to_do = seen.to_do();
    let mut lines = to_do.told();
    lines.push(format!("{} {}", tr("To copy:"), format_size(to_do.to_copy)));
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

fn keep_all_told() -> String {
    tr(
        "On for the library that is to hold all your photos, such as the one on your big disk: when you press Sync, the albums that only its copies hold are copied into it. Off for a small one, such as the one on your laptop, so that they do not fill it",
    )
}

pub struct Setup {
    /// All that is set of a copy, shown in its window.
    pub panel: gtk::Box,
    /// Whether each open drive keeps all the albums, a line each.
    pub keep_all: gtk::Box,
    sender: Sender<Message>,
    /// How that copy stands.
    pub stands: gtk::Label,
    pub folder: gtk::Label,
    pub by_default: gtk::Switch,
    pub chosen: gtk::Label,
    pub choose: gtk::Button,
    pub room: gtk::Label,
    copies: Rc<Copies>,
    /// The copy its page is about.
    edited: Rc<RefCell<Option<PathBuf>>>,
    /// Set while the details are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
}

impl Setup {
    pub fn new(sender: &Sender<Message>, copies: Rc<Copies>) -> Setup {
        let filling = Rc::new(Cell::new(false));
        let by_default = gtk::Switch::new();
        by_default.set_halign(gtk::Align::End);
        by_default.set_valign(gtk::Align::Center);
        by_default.set_tooltip_text(Some(&tr(
            "On so that no new album is ever forgotten. Off if this disk is too small for all of them: you then choose album by album",
        )));
        let choose = button(
            &tr("See the albums"),
            &tr(
                "For the albums that are not to follow the choice above, such as one too heavy for this copy",
            ),
        );
        let asked = sender.clone();
        choose.connect_clicked(move |button| {
            let dialog = button.ancestor(adw::Dialog::static_type());
            if let Some(dialog) = dialog.and_downcast::<adw::Dialog>() {
                dialog.close();
            }
            post(&asked, Message::Go(Place::Albums));
        });

        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");
        let folder = note();
        folder.set_visible(true);
        folder.set_selectable(true);
        folder.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        let room = note();
        room.set_visible(true);
        let chosen = note();
        chosen.set_visible(true);

        let keep_all = gtk::Box::new(gtk::Orientation::Vertical, 6);
        keep_all.set_tooltip_text(Some(&keep_all_told()));

        let edited: Rc<RefCell<Option<PathBuf>>> = Rc::default();
        let setup = Setup {
            panel: gtk::Box::new(gtk::Orientation::Vertical, 6),
            keep_all,
            sender: sender.clone(),
            stands,
            folder,
            by_default,
            chosen,
            choose,
            room,
            copies,
            edited: edited.clone(),
            filling,
        };
        let (asked, being_filled) = (sender.clone(), setup.filling.clone());
        setup.by_default.connect_active_notify(move |switch| {
            if !being_filled.get()
                && let Some(copy) = edited.borrow().clone()
            {
                post(&asked, Message::CopyByDefault(copy, switch.is_active()));
            }
        });
        setup.show();
        setup
    }

    /// Opens the window of this copy.
    pub fn open(&self, copy: &Path, above: &adw::ApplicationWindow) {
        let Some(shown) = self.copies.find(copy) else {
            return;
        };
        self.edited.replace(Some(copy.to_path_buf()));
        self.show();
        self.panel.set_margin_start(24);
        self.panel.set_margin_end(24);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&self.panel)
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&scroller));
        let dialog = adw::Dialog::builder()
            .title(shown.called())
            .content_width(WIDTH)
            .child(&view)
            .build();
        // The next window shows it too.
        dialog.connect_closed(move |_| scroller.set_child(None::<&gtk::Widget>));
        dialog.present(Some(above));
    }

    /// Lists the open drives, each with whether it keeps all the albums.
    fn show_keep_all(&self, copies: &[LocalCopy]) {
        while let Some(line) = self.keep_all.first_child() {
            self.keep_all.remove(&line);
        }
        for (drive, whole) in self.copies.whole.borrow().iter() {
            let name = gtk::Label::new(Some(&folder_name(drive)));
            name.set_hexpand(true);
            name.set_halign(gtk::Align::End);
            let switch = gtk::Switch::new();
            switch.set_valign(gtk::Align::Center);
            switch.set_active(*whole);
            // Without a copy, there is nothing to bring it albums from.
            let has_copy = copies.iter().any(|copy| copy.of == *drive);
            switch.set_sensitive(has_copy);
            let why = match has_copy {
                true => keep_all_told(),
                false => tr(
                    "This library has no copy yet: there is nowhere to bring missing albums from",
                ),
            };
            let (asked, drive) = (self.sender.clone(), drive.clone());
            switch.connect_active_notify(move |switch| {
                let all = switch.is_active();
                let drive = drive.clone();
                post(&asked, Message::KeepAll { drive, all });
            });
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.append(&name);
            line.append(&switch);
            line.set_tooltip_text(Some(&why));
            self.keep_all.append(&line);
        }
    }

    /// Shows the copy its window is about, as it is now.
    pub fn show(&self) {
        let copies = self.copies.list.borrow();
        let edited = self.edited.borrow().clone();
        let edited = copies
            .iter()
            .find(|copy| Some(&copy.root) == edited.as_ref());
        self.show_keep_all(&copies);
        let Some(copy) = edited else {
            return;
        };
        self.filling.set(true);
        self.stands
            .set_text(&stands(copy, self.copies.is_running(&copy.root)));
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
            of: PathBuf::from("/home/Photos"),
            connected: true,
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
    fn a_copy_says_how_it_stands() {
        let mut read = copy(1, 0);
        assert_eq!(stands(&read, false), "Waiting for the next sync");
        assert_eq!(stands(&read, true), "Being copied…");
        assert_eq!(stands(&copy(3, 0), false), "Up to date");
        read.seen = None;
        assert_eq!(stands(&read, false), "Reading this copy…");
    }

    #[test]
    fn a_disk_that_is_too_small_is_told() {
        let told = |free| room_told(copy(1, free).seen.as_ref().unwrap());
        assert!(told(99).contains("not enough room"));
        assert!(!told(100).contains("not enough room"));
    }
}
