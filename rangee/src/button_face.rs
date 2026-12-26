//! What the buttons of the bars and of the drives show: an icon, words, or
//! both, as the user chose. Those of the bottom bar always show both.

use std::cell::Cell;

use gtk::glib::object::{Cast, IsA};
use gtk::prelude::{AccessibleExtManual, BoxExt, ButtonExt, WidgetExt};

/// As written in the settings; the first is the usual one.
pub const FACES: [&str; 3] = ["both", "icons", "words"];

const ICON: &str = "face-icon";
const WORDS: &str = "face-words";

thread_local! {
    /// The choice, for the buttons made after it: the widgets live on this
    /// thread only.
    static FACE: Cell<&'static str> = const { Cell::new(FACES[0]) };
}

/// Whether the icon, then the words, are shown.
fn parts_of(face: &str) -> (bool, bool) {
    (face != "words", face != "icons")
}

fn face(icon: &str, words: &str) -> gtk::Box {
    let (with_icon, with_words) = parts_of(FACE.get());
    let (picture, label) = (
        gtk::Image::from_icon_name(icon),
        gtk::Label::new(Some(words)),
    );
    picture.add_css_class(ICON);
    picture.set_visible(with_icon);
    label.add_css_class(WORDS);
    label.set_visible(with_words);
    side_by_side(&picture, &label)
}

fn side_by_side(picture: &gtk::Image, label: &gtk::Label) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.set_halign(gtk::Align::Center);
    line.append(picture);
    line.append(label);
    line
}

/// Gives a button its icon and its words, both shown whatever the choice.
/// Returns the icon.
pub fn dress_in_full(button: &gtk::Button, icon: &str, words: &str) -> gtk::Image {
    // Without the classes the choice goes by, it does not reach them.
    let picture = gtk::Image::from_icon_name(icon);
    let line = side_by_side(&picture, &gtk::Label::new(Some(words)));
    button.set_child(Some(&line));
    button.add_css_class("faced");
    button.update_property(&[gtk::accessible::Property::Label(words)]);
    picture
}

/// Gives a button its icon and its words. Screen readers say the words,
/// even when only the icon is seen.
pub fn dress(button: &gtk::Button, icon: &str, words: &str) {
    button.set_child(Some(&face(icon, words)));
    button.add_css_class("faced");
    button.update_property(&[gtk::accessible::Property::Label(words)]);
}

pub fn dress_menu(button: &gtk::MenuButton, icon: &str, words: &str) {
    button.set_child(Some(&face(icon, words)));
    button.add_css_class("faced");
    button.update_property(&[gtk::accessible::Property::Label(words)]);
}

/// A tooltip, with the key that does the same as the button: `key` as GTK
/// writes them, such as `<Alt>Left`, shown as the keyboard names it.
pub fn tooltip_with_key(tooltip: &str, key: &str) -> String {
    let (key, held) = gtk::accelerator_parse(key).expect("a key GTK knows");
    format!("{tooltip} ({})", gtk::accelerator_get_label(key, held))
}

/// A button that says which of its states it is in, by an icon and words,
/// and goes to the next at each press, after the last to the first. It is as wide as the longest, so
/// that nothing moves under the pointer.
pub fn with_states(
    states: Vec<(&str, String)>,
    now: usize,
    chosen: impl Fn(usize) + 'static,
) -> gtk::Button {
    let faces = gtk::Stack::new();
    for (index, (icon, name)) in states.iter().enumerate() {
        faces.add_named(&face(icon, name), Some(&index.to_string()));
    }
    let names: Vec<String> = states.into_iter().map(|(_, name)| name).collect();
    let button = gtk::Button::new();
    button.set_child(Some(&faces));
    button.add_css_class("faced");
    let count = names.len();
    let show = move |button: &gtk::Button, state: usize| {
        faces.set_visible_child_name(&state.to_string());
        button.update_property(&[gtk::accessible::Property::Label(&names[state])]);
    };
    show(&button, now);
    let state = Cell::new(now);
    button.connect_clicked(move |button| {
        state.set((state.get() + 1) % count);
        show(button, state.get());
        chosen(state.get());
    });
    button
}

/// Takes the choice, and applies it to every button already under `root`.
pub fn choose(face: &'static str, root: &impl IsA<gtk::Widget>) {
    FACE.set(face);
    show(root.upcast_ref(), parts_of(face));
}

fn show(widget: &gtk::Widget, parts: (bool, bool)) {
    if widget.has_css_class(ICON) {
        widget.set_visible(parts.0);
    } else if widget.has_css_class(WORDS) {
        widget.set_visible(parts.1);
    }
    let mut child = widget.first_child();
    while let Some(shown) = child {
        show(&shown, parts);
        child = shown.next_sibling();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_always_shows_something() {
        assert_eq!(
            FACES.map(parts_of),
            [(true, true), (true, false), (false, true)]
        );
    }
}
