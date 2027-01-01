//! The small window that asks which album the selected photos move to, or a
//! mosaic is saved in.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, glib};
use rangee_core::search::plain;

/// Why an album is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// To move that many photos.
    Move(usize),
    /// To save a mosaic.
    Mosaic,
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// An album of the drive.
    Album(String),
    /// An album to make, by the name typed.
    New(String),
    /// The folders of photos filed by day.
    ByDay,
}

/// What is offered for the words typed: the albums whose name holds them,
/// those used last first, then a new album of that name when there is none.
/// The names of albums are the same whatever their case, as on the drive;
/// without its accents, a name finds an album but may be that of another.
pub fn choices(
    albums: &[String],
    recent: &[String],
    out_of_album: bool,
    typed: &str,
) -> Vec<Choice> {
    let typed = typed.trim();
    let (wanted, held_by) = (typed.to_lowercase(), plain(typed));
    let mut held: Vec<&String> = albums
        .iter()
        .filter(|name| plain(name).contains(&held_by))
        .collect();
    held.sort_by_key(|name| {
        let used = recent.iter().position(|recent| recent == *name);
        (used.unwrap_or(recent.len()), name.to_lowercase())
    });
    let known = albums.iter().any(|name| name.to_lowercase() == wanted);
    let mut choices: Vec<Choice> = held.into_iter().cloned().map(Choice::Album).collect();
    if !typed.is_empty() && !known {
        choices.push(Choice::New(typed.to_string()));
    }
    if typed.is_empty() && out_of_album {
        choices.push(Choice::ByDay);
    }
    choices
}

fn line(choice: &Choice, purpose: Purpose) -> gtk::ListBoxRow {
    let moving = purpose != Purpose::Mosaic;
    let (icon, words, tooltip) = match choice {
        Choice::Album(name) => (
            "folder-symbolic",
            name.clone(),
            match moving {
                true => tr("Move the photos to this album"),
                false => tr("Keep the mosaic with the photos of this album"),
            },
        ),
        Choice::New(name) => (
            "folder-new-symbolic",
            tr("New album “{}”").replace("{}", name),
            match moving {
                true => tr("Make this album and move the photos to it"),
                false => tr("Make this album and save the mosaic in it"),
            },
        ),
        Choice::ByDay => (
            "x-office-calendar-symbolic",
            tr("No album"),
            tr(
                "Take the photos out of their album: they go to the folder of the day they were taken",
            ),
        ),
    };
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for set in [gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
        set(&content, 6);
    }
    content.append(&gtk::Image::from_icon_name(icon));
    let label = gtk::Label::new(Some(&words));
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&label);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(&tooltip));
    row
}

/// Lets the arrows move along the list while a name is typed in the field.
pub fn arrows_choose(entry: &gtk::SearchEntry, list: &gtk::ListBox) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let moved = list.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let step = match key {
            gdk::Key::Down => 1,
            gdk::Key::Up => -1,
            _ => return glib::Propagation::Proceed,
        };
        if let Some(list) = moved.upgrade() {
            let now = list.selected_row().map_or(-1, |row| row.index());
            if let Some(row) = list.row_at_index((now + step).max(0)) {
                list.select_row(Some(&row));
                // The list follows, the typing stays in the field.
                if let (Some(bounds), Some(adjustment)) =
                    (row.compute_bounds(&list), list.adjustment())
                {
                    let top = f64::from(bounds.y());
                    adjustment.clamp_page(top, top + f64::from(bounds.height()));
                }
            }
        }
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
}

/// Asks where photos go, and hands over the name of the album, or
/// `None` for the folders by day. `out_of_album` tells whether some of them
/// are in an album, and so can leave it.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    purpose: Purpose,
    albums: Vec<String>,
    recent: Vec<String>,
    out_of_album: bool,
    chosen: impl Fn(Option<String>) + 'static,
) {
    let (title, explained, accept) = match purpose {
        Purpose::Move(count) => {
            let title = ngettext(
                "Move {} photo to an album",
                "Move {} photos to an album",
                count as u32,
            );
            (
                title.replace("{}", &count.to_string()),
                tr("A photo is in one album only: it leaves the one it is in."),
                tr("Move"),
            )
        }
        Purpose::Mosaic => (
            tr("Save the mosaic to an album"),
            tr("It becomes a photo of that album, with the date of the latest photo in it."),
            tr("Save"),
        ),
    };
    let dialog = adw::AlertDialog::new(Some(&title), Some(&explained));
    let entry = gtk::SearchEntry::new();
    entry.set_placeholder_text(Some(&tr("Name of an album")));
    entry.set_tooltip_text(Some(&tr(
        "An album keeps the photos of an event together. Type part of its name, or the name of a new one",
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
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 12);
    fields.append(&entry);
    fields.append(&scroller);
    dialog.set_extra_child(Some(&fields));
    dialog.set_focus(Some(&entry));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("move", &accept);
    dialog.set_response_appearance("move", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("move"));
    dialog.set_close_response("cancel");

    let offered: Rc<RefCell<Vec<Choice>>> = Rc::default();
    let fill = {
        let (list, offered) = (list.clone(), offered.clone());
        move |typed: &str| {
            let found = choices(&albums, &recent, out_of_album, typed);
            list.remove_all();
            for choice in &found {
                list.append(&line(choice, purpose));
            }
            // Leaving its album is never what happens by just pressing Enter.
            let first = match found.first() {
                Some(Choice::ByDay) => None,
                _ => list.row_at_index(0),
            };
            list.select_row(first.as_ref());
            offered.replace(found);
        }
    };
    let asking = dialog.downgrade();
    let can_move = move |row: Option<&gtk::ListBoxRow>| {
        if let Some(dialog) = asking.upgrade() {
            dialog.set_response_enabled("move", row.is_some());
        }
    };
    can_move(None);
    list.connect_row_selected(move |_, row| can_move(row));
    fill("");
    entry.connect_search_changed(move |entry| fill(&entry.text()));

    let go = Rc::new({
        let list = list.downgrade();
        move || {
            let row = list.upgrade().and_then(|list| list.selected_row());
            let choice = row.and_then(|row| offered.borrow().get(row.index() as usize).cloned());
            match choice {
                Some(Choice::Album(name) | Choice::New(name)) => chosen(Some(name)),
                Some(Choice::ByDay) => chosen(None),
                None => {}
            }
        }
    });
    let accept = {
        let (go, asking) = (go.clone(), dialog.downgrade());
        move || {
            if let Some(dialog) = asking.upgrade()
                && dialog.is_response_enabled("move")
            {
                go();
                dialog.force_close();
            }
        }
    };
    let activated = accept.clone();
    list.connect_row_activated(move |_, _| activated());
    entry.connect_activate(move |_| accept());
    arrows_choose(&entry, &list);
    dialog.connect_response(Some("move"), move |_, _| go());
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn album(name: &str) -> Choice {
        Choice::Album(name.to_string())
    }

    #[test]
    fn the_albums_used_last_come_first() {
        let albums = names(&["beach", "Concert", "Tour"]);
        let recent = names(&["Tour", "Gone since"]);
        assert_eq!(
            choices(&albums, &recent, true, ""),
            [
                album("Tour"),
                album("beach"),
                album("Concert"),
                Choice::ByDay
            ]
        );
    }

    #[test]
    fn photos_in_no_album_cannot_leave_one() {
        assert_eq!(choices(&names(&["Tour"]), &[], false, ""), [album("Tour")]);
    }

    #[test]
    fn a_new_album_is_offered_for_a_name_no_album_has() {
        let albums = names(&["Tour", "Tour 2025"]);
        assert_eq!(
            choices(&albums, &[], true, " tou "),
            [
                album("Tour"),
                album("Tour 2025"),
                Choice::New("tou".to_string())
            ]
        );
        // An album is found without its accents, which make another name.
        assert_eq!(
            choices(&names(&["Été"]), &[], true, "ete"),
            [album("Été"), Choice::New("ete".to_string())]
        );
        // Whatever its case, that name is taken.
        assert_eq!(
            choices(&albums, &[], true, "tour"),
            [album("Tour"), album("Tour 2025")]
        );
    }
}
