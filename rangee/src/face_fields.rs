//! The faces of the photo selected, in the panel beside the photos: the
//! small picture of each, and a field for the name of the person.

use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, pango};
use rangee_core::drives::{FaceKey, Folder};
use rangee_core::library_db::PhotoFace;

use crate::message::{Message, post};

/// The side of the picture of a face, in pixels.
const SIDE: i32 = 56;

struct Field {
    key: FaceKey,
    picture: gtk::Picture,
    entry: gtk::Entry,
    /// The name the drive holds.
    kept: String,
}

pub struct FaceFields {
    pub root: gtk::Box,
    fields: Vec<Field>,
}

/// What a field shows when it is made anew: what was being typed in it, or
/// else what the drive holds.
fn text_after(typed: &str, kept_before: &str, kept: &str) -> String {
    if typed.trim() == kept_before {
        kept.to_string()
    } else {
        typed.to_string()
    }
}

impl FaceFields {
    /// `before` are the fields these replace: for the same faces, their
    /// pictures and what was being typed are taken over.
    pub fn new(
        sender: &Sender<Message>,
        faces: Vec<PhotoFace<Folder>>,
        names: Vec<String>,
        before: Option<&FaceFields>,
    ) -> FaceFields {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let names = Rc::new(names);
        let mut fields = Vec::new();
        for face in faces {
            let before = before.and_then(|before| before.field(&face.key));
            let kept = match face.maybe {
                true => String::new(),
                false => face.person.clone(),
            };
            let picture = gtk::Picture::new();
            picture.set_content_fit(gtk::ContentFit::Cover);
            picture.set_paintable(before.and_then(|field| field.picture.paintable()).as_ref());
            // Laid over an empty box, which gives the size.
            let framed = gtk::Overlay::new();
            framed.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
            framed.add_overlay(&picture);
            framed.set_size_request(SIDE, SIDE);
            framed.set_valign(gtk::Align::Start);
            framed.set_overflow(gtk::Overflow::Hidden);
            framed.add_css_class("home-tile");

            let entry = name_field(sender, &face.key, &kept);
            let suggested = suggestions(&entry, &names);
            if let Some(field) = before {
                entry.set_text(&text_after(&field.entry.text(), &field.kept, &kept));
            }
            let words = gtk::Box::new(gtk::Orientation::Vertical, 4);
            words.set_hexpand(true);
            words.set_valign(gtk::Align::Center);
            words.append(&entry);
            words.append(&suggested);
            if face.maybe {
                words.append(&question(sender, &face));
            }
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            line.append(&framed);
            line.append(&words);
            root.append(&line);
            fields.push(Field {
                key: face.key,
                picture,
                entry,
                kept,
            });
        }
        FaceFields { root, fields }
    }

    fn field(&self, key: &FaceKey) -> Option<&Field> {
        self.fields.iter().find(|field| field.key == *key)
    }

    /// The faces whose picture is still to be read.
    pub fn without_picture(&self) -> Vec<FaceKey> {
        self.fields
            .iter()
            .filter(|field| field.picture.paintable().is_none())
            .map(|field| field.key.clone())
            .collect()
    }

    pub fn set_picture(&self, key: &FaceKey, picture: &gdk::Texture) {
        if let Some(field) = self.field(key) {
            field.picture.set_paintable(Some(picture));
        }
    }

    /// The face whose name is being typed, and where in it.
    pub fn typing(&self) -> Option<(FaceKey, i32)> {
        self.fields
            .iter()
            .find(|field| {
                let state = field.entry.state_flags();
                state.contains(gtk::StateFlags::FOCUS_WITHIN)
            })
            .map(|field| (field.key.clone(), field.entry.position()))
    }

    /// Goes on typing the name of a face.
    pub fn type_on(&self, (key, position): &(FaceKey, i32)) {
        if let Some(field) = self.field(key) {
            field.entry.grab_focus_without_selecting();
            field.entry.set_position(*position);
        }
    }
}

fn name_field(sender: &Sender<Message>, key: &FaceKey, kept: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_text(kept);
    entry.set_width_chars(8);
    entry.set_placeholder_text(Some(&tr("Name of the person")));
    entry.set_tooltip_text(Some(&tr(
        "With a name, you find all the photos of this person at once. Press Enter to keep it; an empty name takes it away",
    )));
    // Seen while the name typed is not the one kept.
    let save = kept.to_string();
    entry.connect_changed(move |entry| {
        let unsaved = entry.text().trim() != save;
        let side = gtk::EntryIconPosition::Secondary;
        entry.set_icon_from_icon_name(side, unsaved.then_some("object-select-symbolic"));
        entry.set_icon_tooltip_text(side, unsaved.then(|| tr("Save name")).as_deref());
    });
    entry.connect_icon_press(|entry, _| entry.emit_activate());
    let (sender, key, kept) = (sender.clone(), key.clone(), kept.to_string());
    entry.connect_activate(move |entry| {
        let name = entry.text().trim().to_string();
        if name != kept {
            let faces = vec![key.clone()];
            post(&sender, Message::FacesNamed { faces, name });
        }
    });
    entry
}

/// Under a field, the people already named whose name holds what is typed.
/// They are in the panel itself: it is made anew too often for a popover.
fn suggestions(entry: &gtk::Entry, names: &Rc<Vec<String>>) -> gtk::Box {
    let shown = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let (list, names) = (shown.downgrade(), names.clone());
    entry.connect_changed(move |entry| {
        let Some(list) = list.upgrade() else {
            return;
        };
        while let Some(child) = list.first_child() {
            list.remove(&child);
        }
        let typed = entry.text().trim().to_lowercase();
        for name in crate::window::names_holding(&names, &typed) {
            let label = gtk::Label::new(Some(&name));
            label.set_xalign(0.0);
            label.set_ellipsize(pango::EllipsizeMode::End);
            let choice = gtk::Button::new();
            choice.set_child(Some(&label));
            choice.add_css_class("flat");
            choice.set_tooltip_text(Some(&tr("Give this name to the face")));
            let field = entry.downgrade();
            choice.connect_clicked(move |_| {
                if let Some(field) = field.upgrade() {
                    // Emptied by the change, this button goes with the list.
                    field.set_text(&name);
                    field.emit_activate();
                }
            });
            list.append(&choice);
        }
    });
    shown
}

/// Asks whether a face is of the person it looks like.
fn question(sender: &Sender<Message>, face: &PhotoFace<Folder>) -> gtk::Box {
    let asked = gtk::Label::new(Some(&tr("Is it {}?").replace("{}", &face.person)));
    asked.set_xalign(0.0);
    asked.set_wrap(true);
    let answers = adw::WrapBox::new();
    answers.set_child_spacing(4);
    answers.set_line_spacing(4);
    let answer = |label: String, tooltip: String, message: Message| {
        let button = gtk::Button::with_label(&label);
        button.set_tooltip_text(Some(&tooltip));
        let (sender, message) = (sender.clone(), std::cell::Cell::new(Some(message)));
        // Once: the panel is made anew after the answer.
        button.connect_clicked(move |_| {
            if let Some(message) = message.take() {
                post(&sender, message);
            }
        });
        answers.append(&button);
    };
    answer(
        tr("Yes, it is"),
        tr("Give this name to the face"),
        Message::FacesNamed {
            faces: vec![face.key.clone()],
            name: face.person.clone(),
        },
    );
    answer(
        tr("No, it is not"),
        tr("This face is not that person: the name will not be proposed again"),
        Message::FaceRefused {
            face: face.key.clone(),
            name: face.person.clone(),
        },
    );
    let question = gtk::Box::new(gtk::Orientation::Vertical, 4);
    question.append(&asked);
    question.append(&answers);
    question
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_being_typed_is_kept_when_the_fields_are_made_anew() {
        assert_eq!(text_after("Man", "", ""), "Man");
        assert_eq!(text_after("Man", "", "Lou"), "Man");
        assert_eq!(text_after("", "", "Lou"), "Lou");
        assert_eq!(text_after("Lou", "Lou", ""), "");
        assert_eq!(text_after("Lou", "", "Lou"), "Lou");
    }
}
