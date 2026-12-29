//! The small window that asks how photos are shared on Immich.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::immich::HeldAlbum;
use rangee_core::publish::Destination;

use crate::message::{Message, post};
use crate::move_window::arrows_choose;
use crate::rights;

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Choice {
    /// An album to make, by its name.
    New(String),
    /// In no album.
    Timeline,
    Held(HeldAlbum),
}

/// What is offered for the words typed, and which is chosen until the user
/// says. With nothing typed: the album of the `proposed` name, to make when
/// the server holds none, no album, then all the others it holds, in the
/// order given. Otherwise
/// the albums whose name holds the words, then a new one of that name.
fn choices(held: &[HeldAlbum], proposed: &str, typed: &str) -> (Vec<Choice>, usize) {
    let typed = typed.trim();
    let name = if typed.is_empty() { proposed } else { typed };
    let mut offered: Vec<Choice> = held
        .iter()
        .filter(|album| album.name.to_lowercase().contains(&typed.to_lowercase()))
        .cloned()
        .map(Choice::Held)
        .collect();
    let new = (!name.is_empty() && !held.iter().any(|album| album.name == name))
        .then(|| Choice::New(name.to_string()));
    let named = offered
        .iter()
        .position(|choice| matches!(choice, Choice::Held(album) if album.name == name));
    if typed.is_empty() {
        // First, to be in view: it is the one chosen.
        let first = new.or_else(|| named.map(|named| offered.remove(named)));
        offered.splice(0..0, first.into_iter().chain([Choice::Timeline]));
        return (offered, 0);
    }
    offered.extend(new);
    (offered, named.unwrap_or(0))
}

fn line(choice: &Choice) -> gtk::ListBoxRow {
    let (icon, words, tooltip) = match choice {
        Choice::New(name) => (
            "folder-new-symbolic",
            tr("New album “{}”").replace("{}", name),
            tr("Make this album in Immich and put the photos in it"),
        ),
        Choice::Timeline => (
            "x-office-calendar-symbolic",
            tr("No album"),
            tr("The photos only go to the timeline of Immich"),
        ),
        Choice::Held(album) => (
            "folder-symbolic",
            album.name.clone(),
            tr("Put the photos in this album of Immich"),
        ),
    };
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for set in [gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
        set(&content, 6);
    }
    content.append(&gtk::Image::from_icon_name(icon));
    let label = gtk::Label::new(Some(&words));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&label);
    if let Choice::Held(album) = choice {
        let count = gtk::Label::new(Some(&album.count.to_string()));
        count.add_css_class("dim-label");
        content.append(&count);
    }
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(&tooltip));
    row
}

/// How wide each of the two columns is.
const COLUMN: i32 = 350;
/// Left empty beside what scrolls: the scrollbar lies over it.
const SCROLLBAR_ROOM: i32 = 16;

pub struct ImmichWindow {
    entry: gtk::SearchEntry,
    list: gtk::ListBox,
    note: gtk::Label,
    proposed: String,
    held: RefCell<Vec<HeldAlbum>>,
    /// What the list offers, and which of it was chosen for the user.
    offered: RefCell<(Vec<Choice>, usize)>,
}

impl ImmichWindow {
    /// Asks how to share these photos, each by its album and its name: the
    /// album `proposed`, whether raw files go too, `with_raw` at first, and
    /// what the photos say of their author.
    pub fn open(
        parent: &impl IsA<gtk::Widget>,
        sender: &async_channel::Sender<Message>,
        photos: Vec<(String, String)>,
        proposed: String,
        with_raw: bool,
        proposed_rights: rights::Proposed,
    ) -> Rc<ImmichWindow> {
        let title = ngettext(
            "Share {} photo on Immich",
            "Share {} photos on Immich",
            photos.len() as u32,
        );
        let dialog = adw::AlertDialog::new(
            Some(&title.replace("{}", &photos.len().to_string())),
            Some(&tr("Photos the server holds already are not sent again.")),
        );
        let entry = gtk::SearchEntry::new();
        entry.set_placeholder_text(Some(&tr("Name of an album")));
        entry.set_tooltip_text(Some(&tr(
            "Type part of the name of an album of Immich, or the name of a new one",
        )));
        let list = gtk::ListBox::new();
        list.set_activate_on_single_click(false);
        list.add_css_class("boxed-list");
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(280)
            .max_content_height(280)
            .child(&list)
            .build();
        let note = gtk::Label::new(Some(&tr("Asking Immich for its albums…")));
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        let raw =
            gtk::CheckButton::with_label(&tr("Send the raw files too, stacked under the picture"));
        raw.set_active(with_raw);
        raw.set_tooltip_text(Some(&tr(
            "Each raw file is sent with its picture, which stays the one shown",
        )));
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 12);
        fields.append(&entry);
        fields.append(&scroller);
        fields.append(&note);
        fields.append(&raw);
        let rights = rights::Fields::new(
            proposed_rights,
            &tr("Written in the JPEG files that are sent. The other files are sent as they are."),
            Some(&tr(
                "JPEG copies are sent in place of your files, without the raw files.",
            )),
        );
        // Beside the albums: the window would be too tall for some screens.
        fields.set_size_request(COLUMN, -1);
        let beside = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(600)
            .child(&rights.root)
            .build();
        rights.root.set_margin_end(SCROLLBAR_ROOM);
        rights.root.set_size_request(COLUMN, -1);
        let columns = gtk::Box::new(gtk::Orientation::Horizontal, 24);
        columns.append(&fields);
        columns.append(&beside);
        let whole = gtk::Box::new(gtk::Orientation::Vertical, 12);
        whole.append(&columns);
        let why_not = gtk::Label::new(None);
        why_not.set_xalign(0.0);
        why_not.set_wrap(true);
        why_not.add_css_class("error");
        whole.append(&why_not);
        dialog.set_extra_child(Some(&whole));
        dialog.set_prefer_wide_layout(true);
        dialog.set_focus(Some(&entry));
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("publish", &tr("Share"));
        dialog.set_response_appearance("publish", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("publish"));
        dialog.set_close_response("cancel");
        let (asking, told) = (dialog.downgrade(), Rc::downgrade(&rights));
        let raw_file = raw.clone();
        let look = move || {
            if let Some((dialog, rights)) = asking.upgrade().zip(told.upgrade()) {
                let why = rights.why_not();
                raw_file.set_sensitive(!rights.makes_copies());
                dialog.set_response_enabled("publish", why.is_none());
                why_not.set_visible(why.is_some());
                why_not.set_text(&why.unwrap_or_default());
            }
        };
        look();
        rights.connect_changed(look);

        let window = Rc::new(ImmichWindow {
            entry,
            list,
            note,
            proposed,
            held: RefCell::default(),
            offered: RefCell::default(),
        });
        window.fill(None);
        let typed = Rc::downgrade(&window);
        window.entry.connect_changed(move |_| {
            if let Some(window) = typed.upgrade() {
                window.fill(None);
            }
        });
        arrows_choose(&window.entry, &window.list);
        // Closing answers what the window answers when it is closed.
        let answer = |response: &'static str| {
            let asking = dialog.downgrade();
            move || {
                let dialog = asking.upgrade();
                if let Some(dialog) = dialog.filter(|dialog| dialog.is_response_enabled(response)) {
                    dialog.set_close_response(response);
                    dialog.close();
                }
            }
        };
        let share = answer("publish");
        window.entry.connect_activate(move |_| share());
        let share = answer("publish");
        window.list.connect_row_activated(move |_, _| share());
        let leave = answer("cancel");
        window.entry.connect_stop_search(move |_| leave());
        let (answered, sender) = (window.clone(), sender.clone());
        dialog.connect_response(Some("publish"), move |_, _| {
            let into = match answered.chosen() {
                Some(Choice::New(name)) => Some(Destination::Named(name)),
                Some(Choice::Held(album)) => Some(Destination::Held(album.id)),
                Some(Choice::Timeline) => None,
                None => return,
            };
            let marks = match rights.marks(&sender) {
                Ok(marks) => marks,
                Err(error) => return post(&sender, Message::NotMarked(error)),
            };
            post(
                &sender,
                Message::PublishConfirmed {
                    photos: photos.clone(),
                    into,
                    with_raw: raw.is_active(),
                    rights: rights.rights(),
                    marks,
                    largest: rights.largest(),
                },
            );
        });
        dialog.present(Some(parent));
        window
    }

    fn chosen(&self) -> Option<Choice> {
        let row = self.list.selected_row()?;
        self.offered.borrow().0.get(row.index() as usize).cloned()
    }

    /// Fills the list for what is typed, with this choice selected when it
    /// is still offered.
    fn fill(&self, keep: Option<Choice>) {
        let (offered, usual) = choices(&self.held.borrow(), &self.proposed, &self.entry.text());
        self.list.remove_all();
        for choice in &offered {
            self.list.append(&line(choice));
        }
        let kept = keep.and_then(|keep| offered.iter().position(|choice| *choice == keep));
        let row = self.list.row_at_index(kept.unwrap_or(usual) as i32);
        self.list.select_row(row.as_ref());
        self.offered.replace((offered, usual));
    }

    /// Shows the albums the server holds, or why they are not known. What
    /// the user chose meanwhile stays chosen.
    pub fn show_albums(&self, albums: Result<Vec<HeldAlbum>, String>) {
        match albums {
            Ok(albums) => {
                self.note.set_visible(false);
                self.held.replace(albums);
                let usual = {
                    let offered = self.offered.borrow();
                    offered.0.get(offered.1).cloned()
                };
                self.fill(
                    self.chosen()
                        .filter(|chosen| Some(chosen) != usual.as_ref()),
                );
            }
            Err(error) => {
                self.note
                    .set_text(&tr("Immich did not tell its albums: {}").replace("{}", &error));
                self.note.remove_css_class("dim-label");
                self.note.add_css_class("warning");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(name: &str) -> HeldAlbum {
        HeldAlbum {
            id: format!("id of {name}"),
            name: name.to_string(),
            count: 1,
        }
    }

    #[test]
    fn all_the_albums_are_offered_in_order_after_a_new_one() {
        let held = [album("Winter"), album("Autumn")];
        assert_eq!(
            choices(&held, "Lunch", ""),
            (
                vec![
                    Choice::New("Lunch".to_string()),
                    Choice::Timeline,
                    Choice::Held(album("Winter")),
                    Choice::Held(album("Autumn")),
                ],
                0
            )
        );
        // Photos of several albums: no name is proposed.
        assert_eq!(choices(&held, "", "").0[0], Choice::Timeline);
    }

    #[test]
    fn an_album_that_has_the_name_already_comes_first_and_is_chosen() {
        let held = [album("Winter"), album("Lunch")];
        assert_eq!(
            choices(&held, "Lunch", ""),
            (
                vec![
                    Choice::Held(album("Lunch")),
                    Choice::Timeline,
                    Choice::Held(album("Winter")),
                ],
                0
            )
        );
    }

    #[test]
    fn typing_finds_an_album_or_names_a_new_one() {
        let held = [album("Winter 2"), album("Winter"), album("Autumn")];
        let (offered, chosen) = choices(&held, "Lunch", " winter ");
        assert_eq!(
            offered,
            [
                Choice::Held(album("Winter 2")),
                Choice::Held(album("Winter")),
                Choice::New("winter".to_string()),
            ]
        );
        assert_eq!(chosen, 0);
        let (offered, chosen) = choices(&held, "Lunch", "Winter");
        assert_eq!(offered[chosen], Choice::Held(album("Winter")));
        assert_eq!(offered.len(), 2);
    }
}
