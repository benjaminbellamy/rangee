//! The albums shared by a link, as the settings and the right panel list
//! them.

use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use rangee_core::link::SharedAlbum;
use rangee_core::publish::SharedTogether;

use crate::button_face::dress;
use crate::message::Message;
use crate::window::{labelled_button, left_label, local_time};

/// How long the button that copies says that it did.
const COPIED_SHOWN: Duration = Duration::from_secs(2);

/// "Copy" and "Open", for a link.
pub fn link_buttons(link: &str, sender: &Sender<Message>) -> [gtk::Button; 2] {
    let copy = gtk::Button::new();
    dress(&copy, "edit-copy-symbolic", &tr("Copy"));
    copy.set_tooltip_text(Some(&tr("Copy the link")));
    let copied = link.to_string();
    copy.connect_clicked(move |copy| {
        copy.clipboard().set_text(&copied);
        dress(copy, "object-select-symbolic", &tr("Copied"));
        let copy = copy.clone();
        glib::timeout_add_local_once(COPIED_SHOWN, move || {
            dress(&copy, "edit-copy-symbolic", &tr("Copy"));
        });
    });
    let link = link.to_string();
    let open = labelled_button(
        sender,
        "web-browser-symbolic",
        tr("Open"),
        tr("Open the shared album in your browser"),
        move || Message::OpenLink(link.clone()),
    );
    [copy, open]
}

/// What is known around a shared album.
pub struct Around {
    /// What it is called where nothing else says it.
    pub heading: Option<String>,
    /// The connection it is shared from, as it is called; `None` when it is
    /// no longer in the settings.
    pub place: Option<String>,
    /// Whether the drive in use holds its photos.
    pub drive_here: bool,
}

/// What is said of a shared album. `place` is its connection, if that is
/// still in the settings.
fn state(album: &SharedAlbum, place: Option<&str>) -> Vec<String> {
    let when = |at: &str| local_time(at).unwrap_or_default();
    let mut said = vec![if album.complete {
        let photos = ngettext("{} photo", "{} photos", album.photos as u32);
        let photos = photos.replace("{}", &album.photos.to_string());
        match album.whole {
            Some(_) => format!("{} {photos}", tr("The whole album:")),
            None => photos,
        }
    } else if album.whole.is_some() {
        tr("Not finished: press Update to go on")
    } else {
        tr("Not finished: stop sharing it, then share these photos again")
    }];
    let (made, changed) = (when(&album.made), when(&album.changed));
    // Sending it the first time takes a moment too: to the minute, that is
    // no update.
    let updated = album.complete && changed != made;
    said.push(format!("{} {made}", tr("Shared:")));
    if updated {
        said.push(format!("{} {changed}", tr("Updated:")));
    }
    said.push(match place {
        Some(place) => format!("{} {place}", tr("From:")),
        None => tr(
            "Its connection is no longer in the settings: add it again to update the album or stop sharing it",
        ),
    });
    said
}

/// What was shared: its heading, a fact a line, and its buttons.
fn told(heading: Option<&str>, facts: &[String]) -> (gtk::Box, adw::WrapBox) {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
    if let Some(heading) = heading {
        lines.append(&left_label(heading, None));
    }
    for fact in facts {
        let fact = left_label(fact, Some("caption"));
        fact.add_css_class("dim-label");
        lines.append(&fact);
    }
    let buttons = adw::WrapBox::new();
    buttons.set_child_spacing(6);
    buttons.set_line_spacing(6);
    buttons.set_margin_top(6);
    lines.append(&buttons);
    (lines, buttons)
}

/// Photos of an album shared elsewhere than by a link: they can only be seen
/// there.
pub fn elsewhere(service: &str, share: &SharedTogether, sender: &Sender<Message>) -> gtk::Box {
    let photos = ngettext("{} photo", "{} photos", share.photos as u32);
    let at = local_time(&share.at).unwrap_or_default();
    let facts = [
        photos.replace("{}", &share.photos.to_string()),
        format!("{} {at}", tr("Shared:")),
    ];
    let (lines, buttons) = told(Some(service), &facts);
    let link = share.link.clone();
    buttons.append(&labelled_button(
        sender,
        "web-browser-symbolic",
        tr("Open"),
        tr("Open it in your browser: the first photo, when each has a page of its own"),
        move || Message::OpenLink(link.clone()),
    ));
    lines
}

/// A shared album, with what can be done of it.
pub fn lines(album: &SharedAlbum, around: &Around, sender: &Sender<Message>) -> gtk::Box {
    let connected = around.place.is_some();
    let facts = state(album, around.place.as_deref());
    let (lines, buttons) = told(around.heading.as_deref(), &facts);
    if album.complete {
        for button in link_buttons(&album.link, sender) {
            buttons.append(&button);
        }
    }
    if album.complete || album.whole.is_some() {
        let id = album.uid.clone();
        let tooltip = match around.drive_here {
            true => {
                tr("Send what changed since: new photos, other titles. The link stays the same")
            }
            false => tr("Needs the drive that holds these photos: switch to it first"),
        };
        let update = labelled_button(
            sender,
            "view-refresh-symbolic",
            tr("Update…"),
            tooltip,
            move || Message::UpdateSharedAlbum(id.clone()),
        );
        update.set_sensitive(connected && around.drive_here);
        buttons.append(&update);
    }
    if album.complete {
        let id = album.uid.clone();
        // Shared before a page could be written again without its drive.
        let known = !album.on_page.is_empty();
        let tooltip = match known {
            true => tr("Change the title, the address or what the page shows, or take photos out"),
            false => tr("Press Update… once first"),
        };
        let edit = labelled_button(
            sender,
            "document-edit-symbolic",
            tr("Edit…"),
            tooltip,
            move || Message::EditSharedAlbum(id.clone()),
        );
        edit.set_sensitive(connected && known);
        buttons.append(&edit);
    }
    let id = album.uid.clone();
    let stop = labelled_button(
        sender,
        "process-stop-symbolic",
        tr("Stop sharing…"),
        tr("Delete the page and the copies online: the link then shows nothing"),
        move || Message::StopSharingAlbum(id.clone()),
    );
    stop.set_sensitive(connected);
    buttons.append(&stop);
    lines
}

/// What the reminder of this album is known by.
pub fn reminder_of(album: &SharedAlbum) -> String {
    format!("link {}", album.uid)
}

/// Goes to the album this reminder is about, in the list of the settings.
pub fn show_reminded(list: &gtk::ListBox, reminds_of: &str) {
    let mut rows = (0..).map_while(|at| list.row_at_index(at));
    if let Some(row) = rows.find(|row| row.widget_name() == reminds_of) {
        // The page scrolls to it only once it is laid out.
        row.add_tick_callback(|row, _| {
            if row.height() == 0 {
                return glib::ControlFlow::Continue;
            }
            row.grab_focus();
            glib::ControlFlow::Break
        });
    }
}

/// Lists the albums that are shared, for the settings.
pub fn fill_list(
    list: &gtk::ListBox,
    albums: &[SharedAlbum],
    around: impl Fn(&SharedAlbum) -> Around,
    sender: &Sender<Message>,
) {
    list.remove_all();
    for album in albums {
        let lines = lines(album, &around(album), sender);
        lines.set_margin_top(8);
        lines.set_margin_bottom(8);
        lines.set_margin_start(12);
        lines.set_margin_end(12);
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_widget_name(&reminder_of(album));
        row.set_child(Some(&lines));
        list.append(&row);
    }
    list.set_visible(!albums.is_empty());
}

#[cfg(test)]
pub mod tests {
    use rangee_core::s3::{Access, Bucket};

    use super::*;

    pub fn album() -> SharedAlbum {
        let bucket = Bucket::new(&Access {
            address: "https://s3.example".to_string(),
            bucket: "shared".to_string(),
            key_id: String::new(),
            secret: String::new(),
        });
        SharedAlbum {
            photos: 12,
            complete: true,
            ..SharedAlbum::new(&bucket, "Summer").unwrap()
        }
    }

    #[test]
    fn a_shared_album_says_how_it_stands() {
        let mut album = album();
        let there = Some("photos (OVH)");
        let said = state(&album, there);
        assert_eq!(said[0], "12 photos");
        assert_eq!(said[2], "From: photos (OVH)");
        assert_eq!(said.len(), 3);
        album.changed = "2027-01-02T10:00:00Z".to_string();
        assert_eq!(state(&album, there).len(), 4);
        assert!(state(&album, None)[3].contains("add it again"));
        album.whole = Some("Summer".to_string());
        assert_eq!(state(&album, there)[0], "The whole album: 12 photos");
        (album.complete, album.whole) = (false, None);
        assert!(state(&album, there)[0].contains("stop sharing it"));
        album.whole = Some("Summer".to_string());
        assert!(state(&album, there)[0].contains("press Update"));
    }
}
