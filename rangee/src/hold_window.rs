//! The small window that asks which albums a copy of the working drive
//! holds, and the words for what could not leave it.

use std::collections::BTreeSet;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib::format_size;
use rangee_core::backup::Albums;
use rangee_core::choose::{AlbumToHold, ToHold};
use rangee_core::kept_albums::KeptAlbums;
use rangee_core::leave::{AlbumStays, Left, PhotoStays};

/// What a choice does to the copy, in bytes.
#[derive(Debug, Default, PartialEq, Eq)]
struct Room {
    to_copy: u64,
    to_free: u64,
    /// The photos to delete from the copy.
    leaving: usize,
}

/// What ticking these albums, and no other, does. `ticked` goes with
/// `albums`.
fn room_of(albums: &[AlbumToHold], ticked: &[bool]) -> Room {
    let mut room = Room::default();
    for (album, ticked) in albums.iter().zip(ticked) {
        if *ticked {
            room.to_copy += album.to_copy;
        } else {
            room.to_free += album.there;
            room.leaving += album.photos_there;
        }
    }
    room
}

/// The lines under the list, and whether it fits on a copy with `free`
/// bytes left.
fn room_told(room: &Room, free: u64) -> (String, bool) {
    let after = free.saturating_add(room.to_free);
    let fits = room.to_copy <= after;
    let last = if fits {
        format!(
            "{} {}",
            tr("Room left on the copy afterwards:"),
            format_size(after - room.to_copy)
        )
    } else {
        format!(
            "{} {}",
            tr("It does not fit. Room lacking on the copy:"),
            format_size(room.to_copy - after)
        )
    };
    let told = format!(
        "{} {}\n{} {}\n{last}",
        tr("To copy:"),
        format_size(room.to_copy),
        tr("To free:"),
        format_size(room.to_free),
    );
    (told, fits)
}

fn chosen(albums: &[AlbumToHold], ticked: &[bool]) -> KeptAlbums {
    if ticked.iter().all(|ticked| *ticked) {
        return KeptAlbums::new(Albums::all(), BTreeSet::new());
    }
    let mut chosen = KeptAlbums::default();
    // Without a line for them, the photos filed by day come with the first
    // of them.
    chosen.albums.say(None, Some(true));
    for (album, ticked) in albums.iter().zip(ticked) {
        if *ticked {
            chosen.albums.say(album.name.as_deref(), Some(true));
        } else {
            chosen.albums.say(album.name.as_deref(), None);
            chosen.leaving.insert(album.name.clone());
        }
    }
    chosen
}

/// How many photos leave the copy, and the room they free.
pub type Leaving = (usize, u64);

/// Asks which albums the copy named `copy` holds, those it holds ticked at
/// first. `new` when it is still to be made.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    copy: &str,
    new: bool,
    to_hold: ToHold,
    answer: impl Fn(KeptAlbums, Leaving) + 'static,
) {
    let ToHold { albums, free } = to_hold;
    let dialog = adw::AlertDialog::new(
        Some(&format!("{} — {copy}", tr("Albums of the copy"))),
        Some(&tr(
            "The active working drive always keeps everything. With every box ticked, the albums you make later are copied too; otherwise, you tick them here when you want them.",
        )),
    );
    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let all = gtk::CheckButton::with_label(&tr("All the albums"));
    all.set_tooltip_text(Some(&tr("Tick every album, or none")));
    let boxes: Rc<Vec<gtk::CheckButton>> = Rc::new(
        albums
            .iter()
            .map(|album| {
                let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
                let name = album.name.clone().unwrap_or_else(|| tr("Filed by day"));
                let name = gtk::Label::new(Some(&name));
                let photos = ngettext("{} photo", "{} photos", album.photos as u32)
                    .replace("{}", &album.photos.to_string());
                let under =
                    gtk::Label::new(Some(&format!("{photos}, {}", format_size(album.bytes))));
                under.add_css_class("dim-label");
                under.add_css_class("caption");
                for label in [&name, &under] {
                    label.set_xalign(0.0);
                    label.set_wrap(true);
                    texts.append(label);
                }
                let check = gtk::CheckButton::new();
                check.set_child(Some(&texts));
                check.set_active(album.held);
                check.set_tooltip_text(Some(&if album.there > 0 {
                    tr("Untick it to delete this album from the copy")
                } else {
                    tr("Tick it to have this album on the copy")
                }));
                list.append(&check);
                check
            })
            .collect(),
    );
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(360)
        .child(&list)
        .build();
    let sum = gtk::Label::new(None);
    sum.set_xalign(0.0);
    sum.set_wrap(true);
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 12);
    fields.append(&all);
    fields.append(&scroller);
    fields.append(&sum);
    dialog.set_extra_child(Some(&fields));
    dialog.add_response("cancel", &tr("Cancel"));
    let go = if new {
        tr("Make the copy")
    } else {
        tr("Sync these albums")
    };
    dialog.add_response("go", &go);
    dialog.set_response_appearance("go", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("cancel");

    let albums = Rc::new(albums);
    let ticked = |boxes: &[gtk::CheckButton]| -> Vec<bool> {
        boxes.iter().map(|check| check.is_active()).collect()
    };
    let (asking, checks, held) = (dialog.downgrade(), boxes.clone(), albums.clone());
    let all_box = all.clone();
    let tell = Rc::new(move || {
        let ticked = ticked(&checks);
        let count = ticked.iter().filter(|ticked| **ticked).count();
        let (told, fits) = room_told(&room_of(&held, &ticked), free);
        sum.set_text(&told);
        if fits {
            sum.remove_css_class("error");
        } else {
            sum.add_css_class("error");
        }
        // Some ticked and some not is neither yes nor no.
        all_box.set_inconsistent(count > 0 && count < held.len());
        if count == 0 || count == held.len() {
            all_box.set_active(count > 0);
        }
        if let Some(dialog) = asking.upgrade() {
            dialog.set_response_enabled("go", fits && count > 0);
        }
    });
    tell();
    for check in boxes.iter() {
        let tell = tell.clone();
        check.connect_toggled(move |_| tell());
    }
    let every = boxes.clone();
    all.connect_toggled(move |all| {
        for check in every.iter() {
            check.set_active(all.is_active());
        }
    });
    dialog.connect_response(Some("go"), move |_, _| {
        let ticked = ticked(&boxes);
        let room = room_of(&albums, &ticked);
        answer(chosen(&albums, &ticked), (room.leaving, room.to_free));
    });
    dialog.present(Some(parent));
}

/// Asks before photos are deleted from the copy named `copy`.
pub fn ask_to_delete(
    parent: &impl IsA<gtk::Widget>,
    copy: &str,
    (photos, bytes): Leaving,
    yes: impl Fn() + 'static,
) {
    let heading = ngettext(
        "Delete {} photo from the copy “{copy}”?",
        "Delete {} photos from the copy “{copy}”?",
        photos as u32,
    )
    .replace("{}", &photos.to_string())
    .replace("{copy}", copy);
    let body = format!(
        "{}\n\n{}",
        tr("This frees {}. Nothing is deleted from the active working drive.")
            .replace("{}", &format_size(bytes)),
        tr(
            "Each photo is first read on the active working drive and compared. One that is missing or damaged there stays on the copy, and you are told which.",
        )
    );
    let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("delete", &tr("Delete from the copy"));
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.connect_response(Some("delete"), move |_, _| yes());
    dialog.present(Some(parent));
}

/// What could not leave the copy, a line for each album or photo.
pub fn stays_told(left: &[Left]) -> Vec<String> {
    let mut lines = Vec::new();
    for album in left {
        let name = album.album.clone().unwrap_or_else(|| tr("Filed by day"));
        match &album.stays {
            Some(AlbumStays::InTrash(files)) => lines.push(format!(
                "{name}: {}",
                ngettext(
                    "{} file is in its trash on the copy. Empty it, then sync again.",
                    "{} files are in its trash on the copy. Empty it, then sync again.",
                    *files as u32,
                )
                .replace("{}", &files.to_string())
            )),
            Some(AlbumStays::OtherFiles(files)) => lines.push(format!(
                "{name}: {} {}",
                tr("the active working drive does not have these files, or not the same:"),
                files.join(", ")
            )),
            None => {}
        }
        for (folder, stem, why) in &album.kept {
            let why = match why {
                PhotoStays::Missing => tr("missing on the active working drive"),
                PhotoStays::Differs => tr("damaged or different on the active working drive"),
                PhotoStays::Unreadable(error) => {
                    format!(
                        "{} ({error})",
                        tr("cannot be read on the active working drive")
                    )
                }
                PhotoStays::SaidHereOnly => {
                    tr("what is said of it did not reach the active working drive")
                }
            };
            lines.push(format!("{folder}/{stem}: {why}"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(name: Option<&str>, to_copy: u64, there: u64) -> AlbumToHold {
        AlbumToHold {
            name: name.map(str::to_string),
            photos: 5,
            photos_there: usize::from(there > 0) * 5,
            bytes: to_copy + there,
            to_copy,
            there,
            held: there > 0,
        }
    }

    #[test]
    fn what_leaves_makes_room_for_what_comes() {
        let albums = [
            album(None, 0, 10),
            album(Some("Here"), 0, 300),
            album(Some("New"), 400, 0),
        ];
        let room = room_of(&albums, &[true, false, true]);
        assert_eq!(
            room,
            Room {
                to_copy: 400,
                to_free: 300,
                leaving: 5
            }
        );
        assert!(room_told(&room, 100).1);
        assert!(!room_told(&room, 99).1);
        let chosen = chosen(&albums, &[true, false, true]);
        assert!(chosen.albums.wants(None) && chosen.albums.wants(Some("New")));
        assert!(!chosen.albums.wants(Some("Here")) && !chosen.albums.wants(Some("Later")));
        assert_eq!(chosen.leaving, [Some("Here".to_string())].into());
        // Every box ticked: the albums to come too.
        assert!(super::chosen(&albums, &[true; 3]).is_whole());
    }

    #[test]
    fn what_stays_on_the_copy_is_told_with_why() {
        let left = [
            Left {
                album: Some("Tour".to_string()),
                kept: vec![("2026/T".to_string(), "A".to_string(), PhotoStays::Missing)],
                ..Left::default()
            },
            Left {
                album: Some("Home".to_string()),
                stays: Some(AlbumStays::InTrash(2)),
                ..Left::default()
            },
        ];
        assert_eq!(
            stays_told(&left),
            [
                "2026/T/A: missing on the active working drive",
                "Home: 2 files are in its trash on the copy. Empty it, then sync again.",
            ]
        );
        assert!(stays_told(&[Left::default()]).is_empty());
    }
}
