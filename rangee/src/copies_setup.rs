//! The settings of the copies on other disks: their list, and what is to be
//! on each.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib::format_size;
use gtk::prelude::*;

use crate::backup_blocks::{self, Action, Told, about_files, not_used};
use crate::backup_status::Standing;
use crate::local_copies::{Copies, LocalCopy, Seen};
use crate::message::{Message, post};
use crate::online_backup::{button, note, sends_told};
use crate::place::Place;
use crate::setting_pages;
use crate::window::{is_on_network, when_told};

/// How a copy stands, in a few words.
fn stands(copy: &LocalCopy, running: bool) -> String {
    let Some(seen) = &copy.seen else {
        return tr("Reading this copy…");
    };
    if !copy.used {
        return not_used();
    }
    match seen.standing_of_all(running) {
        Standing::Done => tr("Up to date"),
        Standing::Nothing => tr("No photo is there yet"),
        Standing::Ongoing => tr("Being copied…"),
        Standing::Interrupted => tr("The last sync was interrupted"),
        Standing::Failed => tr("The last sync failed: see the Log"),
        Standing::Pending | Standing::LeftThere => tr("Waiting for the next sync"),
    }
}

/// What is told of a copy, a line for each fact; `synced` is when it last
/// was, if that is known.
fn facts(copy: &LocalCopy, running: bool, synced: Option<&str>) -> Vec<String> {
    let mut lines = vec![about_files()];
    let Some(seen) = &copy.seen else {
        return lines;
    };
    lines.push(sends_told(&seen.choice.albums));
    if !copy.connected {
        lines.push(tr("Away. As seen on {}").replace("{}", &seen.day));
    }
    if !running {
        lines.extend(seen.to_do().told());
    }
    if let Some(when) = synced.and_then(when_told) {
        lines.push(format!("{} {when}", tr("Last synced:")));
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
    pub list: gtk::Box,
    /// Whether the active drive keeps all the albums.
    pub keep_all: gtk::Switch,
    /// Why there is no copy to show.
    pub none: gtk::Label,
    /// What the page of a copy is about, and how that copy stands.
    pub title: gtk::Label,
    pub stands: gtk::Label,
    pub folder: gtk::Label,
    pub by_default: gtk::Switch,
    pub chosen: gtk::Label,
    pub choose: gtk::Button,
    pub room: gtk::Label,
    sender: Sender<Message>,
    copies: Rc<Copies>,
    /// The copy its page is about.
    edited: Rc<RefCell<Option<PathBuf>>>,
    /// Set while the details are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
}

impl Setup {
    pub fn new(sender: &Sender<Message>, copies: Rc<Copies>) -> Setup {
        let filling = Rc::new(Cell::new(false));
        let keep_all = gtk::Switch::new();
        keep_all.set_halign(gtk::Align::End);
        keep_all.set_valign(gtk::Align::Center);
        keep_all.set_tooltip_text(Some(&tr(
            "On for a drive that is to hold everything: every sync brings it the albums it lacks. Off for a small one, such as the disk of a laptop: it keeps the albums it holds and those you choose",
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
            "On so that no new album is ever forgotten. Off if this disk is too small for all of them: you then choose album by album",
        )));
        let choose = button(
            &tr("See the albums"),
            &tr(
                "For the albums that are not to follow the choice above, such as one too heavy for this copy",
            ),
        );
        let asked = sender.clone();
        choose.connect_clicked(move |_| post(&asked, Message::Go(Place::Albums)));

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

        let edited: Rc<RefCell<Option<PathBuf>>> = Rc::default();
        let setup = Setup {
            list: backup_blocks::blocks(),
            keep_all,
            none: note(),
            title: setting_pages::title(""),
            stands,
            folder,
            by_default,
            chosen,
            choose,
            room,
            sender: sender.clone(),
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
        self.none.set_text(none);
        self.none.set_visible(copies.is_empty() && !none.is_empty());
        self.fill_list(&copies);
        self.filling.set(true);
        self.keep_all.set_active(self.copies.whole.get());
        self.filling.set(false);
        self.keep_all.set_sensitive(!copies.is_empty());
        let Some(copy) = edited else {
            return;
        };
        self.filling.set(true);
        self.title.set_text(&copy.called());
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
        let synced = self.copies.synced.borrow();
        let blocks = copies.iter().map(|copy| {
            let running = self.copies.is_running(&copy.root);
            let root = &copy.root;
            let about = |message: fn(PathBuf) -> Message| -> Box<dyn Fn() -> Message> {
                let root = root.clone();
                Box::new(move || message(root.clone()))
            };
            let told = Told {
                name: copy.called(),
                kind: match is_on_network(root) {
                    true => tr("Network folder"),
                    false => tr("Disk"),
                },
                ticked: copy.used,
                about_tick: tr("Untick it to leave this copy as it is for a while, without losing what you set here"),
                standing: copy
                    .seen
                    .as_ref()
                    .filter(|_| copy.used)
                    .map(|seen| seen.standing_of_all(running)),
                stands: stands(copy, running),
                lines: facts(copy, running, synced.get(root).map(String::as_str))
                    .into_iter()
                    .map(|line| (line, None))
                    .collect(),
                buttons: vec![
                    Action {
                        icon: "view-refresh-symbolic",
                        words: tr("Sync"),
                        tooltip: tr(
                            "Sync with the active working drive: bring to each what the other has more, and what is said of the photos",
                        ),
                        ready: copy.answers() && self.copies.is_free(root),
                        message: about(Message::SyncCopy),
                    },
                    Action {
                        icon: "rangee-settings-symbolic",
                        words: tr("Settings"),
                        tooltip: tr("Open the page of this copy: its folder, its albums and its room"),
                        ready: true,
                        message: about(Message::ShowCopy),
                    },
                ],
                more: vec![Action {
                    icon: "list-remove-symbolic",
                    words: tr("Remove"),
                    tooltip: tr("Take this copy off the list. What it holds stays on its disk"),
                    ready: !running,
                    message: about(Message::RemoveDrive),
                }],
            };
            let root = root.clone();
            backup_blocks::block(&self.sender, told, move |used| {
                Message::CopyTicked(root.clone(), used)
            })
        });
        backup_blocks::replace(&self.list, blocks.collect());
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
    fn a_copy_says_how_it_stands_then_its_facts() {
        assert_eq!(stands(&copy(1, 0), false), "Waiting for the next sync");
        assert_eq!(stands(&copy(1, 0), true), "Being copied…");
        assert_eq!(stands(&copy(3, 0), false), "Up to date");
        let (files, all) = (
            "Ordinary files: any program opens them",
            "All the albums, and those to come",
        );
        assert_eq!(
            facts(&copy(1, 0), false, None),
            [files, all, "2 photos to copy"]
        );
        assert_eq!(facts(&copy(1, 0), true, None), [files, all]);
        let synced = facts(&copy(3, 0), false, Some("2026-12-27T10:00:00Z"));
        assert!(synced[2].starts_with("Last synced: ") && synced[2].contains("2026"));
        let mut away = copy(1, 0);
        away.connected = false;
        assert_eq!(
            facts(&away, false, None),
            [
                files,
                all,
                "Away. As seen on 2026-12-28",
                "2 photos to copy"
            ]
        );
        away.used = false;
        assert_eq!(stands(&away, false), "Not used: it is not ticked");
        away.seen = None;
        assert_eq!(stands(&away, false), "Reading this copy…");
        assert_eq!(facts(&away, false, None), [files]);
    }

    #[test]
    fn a_disk_that_is_too_small_is_told() {
        let told = |free| room_told(copy(1, free).seen.as_ref().unwrap());
        assert!(told(99).contains("not enough room"));
        assert!(!told(100).contains("not enough room"));
    }
}
