//! The small window that asks which albums of another drive to bring to the
//! active one.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::other_library::{Fate, OtherAlbum};

/// "3 new photos", in the language of the application.
fn counted(count: usize, words: fn(u32) -> String) -> String {
    words(count as u32).replace("{}", &count.to_string())
}

/// What bringing an album would do, for the line under its name.
pub fn told(album: &OtherAlbum) -> String {
    let count = |wanted: fn(&Fate) -> bool| {
        album
            .photos
            .iter()
            .filter(|photo| wanted(&photo.fate))
            .count()
    };
    let new = album.new_photos();
    let more = album
        .photos
        .iter()
        .filter(|photo| photo.fate != Fate::New && photo.brings_something())
        .count();
    let thrown = count(|fate| *fate == Fate::ThrownAway);
    let mut parts = Vec::new();
    if new > 0 {
        parts.push(counted(new, |n| {
            ngettext("{} new photo", "{} new photos", n)
        }));
    }
    if more > 0 {
        parts.push(counted(more, |n| {
            ngettext("{} photo to complete", "{} photos to complete", n)
        }));
    }
    if album.is_another {
        parts.push(tr("another album has this name"));
    }
    if parts.is_empty() {
        parts.push(tr("nothing new"));
    }
    if thrown > 0 {
        parts.push(counted(thrown, |n| {
            ngettext(
                "{} left out, in the trash of the import library",
                "{} left out, in the trash of the import library",
                n,
            )
        }));
    }
    parts.join(", ")
}

/// Asks which of these albums of the drive named `from` go to the one named
/// `to`, all ticked at first, and hands over those chosen.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    from: &str,
    to: &str,
    albums: Vec<OtherAlbum>,
    chosen: impl Fn(Vec<OtherAlbum>) + 'static,
) {
    let dialog = adw::AlertDialog::new(
        Some(&format!("{} — {from} → {to}", tr("Bring photos"))),
        Some(&tr(
            "Tick the albums to bring. Nothing changes in the library they come from while they are copied.",
        )),
    );
    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let all = gtk::CheckButton::with_label(&tr("All the albums"));
    all.set_active(true);
    all.set_tooltip_text(Some(&tr(
        "Quicker than one by one: untick it, then tick the few you want",
    )));
    let boxes: Rc<Vec<gtk::CheckButton>> = Rc::new(
        albums
            .iter()
            .map(|album| {
                let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
                let name = album.name.clone();
                let name = gtk::Label::new(Some(&name.unwrap_or_else(|| tr("Filed by day"))));
                let under = gtk::Label::new(Some(&told(album)));
                under.add_css_class("dim-label");
                under.add_css_class("caption");
                for label in [&name, &under] {
                    label.set_xalign(0.0);
                    label.set_wrap(true);
                    texts.append(label);
                }
                let check = gtk::CheckButton::new();
                check.set_child(Some(&texts));
                check.set_active(true);
                check.set_tooltip_text(Some(&tr("Untick it to leave this album where it is, for example when there is not enough room")));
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
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 12);
    fields.append(&all);
    fields.append(&scroller);
    fields.append(&sum);
    dialog.set_extra_child(Some(&fields));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("bring", &tr("Bring"));
    dialog.set_response_appearance("bring", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("bring"));
    dialog.set_close_response("cancel");

    let albums = Rc::new(albums);
    let (asking, ticked, held) = (dialog.downgrade(), boxes.clone(), albums.clone());
    let all_box = all.clone();
    let tell = Rc::new(move || {
        let wanted = || {
            held.iter()
                .zip(ticked.iter())
                .filter(|(_, check)| check.is_active())
                .map(|(album, _)| album)
        };
        let count = wanted().count();
        let bytes: u64 = wanted().map(OtherAlbum::bytes).sum();
        sum.set_text(&format!(
            "{}, {}",
            counted(wanted().map(OtherAlbum::new_photos).sum(), |n| ngettext(
                "{} new photo",
                "{} new photos",
                n
            )),
            gtk::glib::format_size(bytes)
        ));
        // Some ticked and some not is neither yes nor no.
        all_box.set_inconsistent(count > 0 && count < held.len());
        if count == 0 || count == held.len() {
            all_box.set_active(count > 0);
        }
        if let Some(dialog) = asking.upgrade() {
            dialog.set_response_enabled("bring", count > 0);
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
    dialog.connect_response(Some("bring"), move |_, _| {
        chosen(
            albums
                .iter()
                .zip(boxes.iter())
                .filter(|(_, check)| check.is_active())
                .map(|(album, _)| album.clone())
                .collect(),
        );
    });
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::other_library::OtherPhoto;

    fn album(fates: Vec<Fate>) -> OtherAlbum {
        OtherAlbum {
            name: None,
            photos: fates
                .into_iter()
                .map(|fate| OtherPhoto {
                    folder: "2026/2026-08 Tour".to_string(),
                    stem: "A".to_string(),
                    bytes: 0,
                    fate,
                })
                .collect(),
            is_another: false,
        }
    }

    #[test]
    fn an_album_tells_what_bringing_it_would_do() {
        let held = |lacking: &[&str]| Fate::Held {
            folder: String::new(),
            stem: String::new(),
            lacking: lacking.iter().map(|name| name.to_string()).collect(),
            said: Vec::new(),
            beside: Vec::new(),
            differing: Vec::new(),
        };
        assert_eq!(told(&album(vec![held(&[])])), "nothing new");
        assert_eq!(
            told(&album(vec![Fate::New, Fate::New, held(&["A.RAF"])])),
            "2 new photos, 1 photo to complete"
        );
        assert_eq!(
            told(&album(vec![Fate::ThrownAway])),
            "nothing new, 1 left out, in the trash of the import library"
        );
        let another = OtherAlbum {
            is_another: true,
            ..album(vec![Fate::New])
        };
        assert_eq!(told(&another), "1 new photo, another album has this name");
    }
}
