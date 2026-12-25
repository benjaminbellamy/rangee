//! How the stars of a photo are drawn: a row of five cameras for those the
//! user gave, a row of five sparkles for those rangée gives by itself, so
//! that neither is taken for the other.

use gettextrs::gettext as tr;
use gtk::prelude::*;
use rangee_core::xmp::{Annotations, Label, MOST_STARS};

/// Who gave the stars of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Giver {
    User,
    Rangee,
}

/// The icons of a row: the stars given are full, the others empty.
fn icons(giver: Giver, given: u8) -> Vec<&'static str> {
    let (full, empty) = match giver {
        Giver::User => (
            "rangee-camera-full-symbolic",
            "rangee-camera-empty-symbolic",
        ),
        Giver::Rangee => (
            "rangee-sparkle-full-symbolic",
            "rangee-sparkle-empty-symbolic",
        ),
    };
    (0..MOST_STARS)
        .map(|star| if star < given { full } else { empty })
        .collect()
}

/// A row of five icons.
pub fn row(giver: Giver, given: u8) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    if giver == Giver::Rangee {
        row.add_css_class("sparkles");
    }
    for icon in icons(giver, given) {
        row.append(&gtk::Image::from_icon_name(icon));
    }
    row
}

/// The stars that a click on one of the icons of a row asks for: as many as
/// up to that icon, or none when it is the last one that is full.
fn clicked(index: u8, given: u8) -> u8 {
    match index + 1 == given {
        true => 0,
        false => index + 1,
    }
}

/// How many stars a row shows as given.
fn given_in(row: &gtk::Widget) -> u8 {
    std::iter::successors(row.first_child(), |icon| icon.next_sibling())
        .filter_map(|icon| icon.downcast::<gtk::Image>().ok()?.icon_name())
        .filter(|name| name.contains("-full-"))
        .count() as u8
}

/// A badge for the stars of a photo, one row above the other; filled by
/// [`show`]. `rate` is called with the stars asked for when its cameras are
/// clicked, `process` when its grey sparkles are.
pub fn badge(process: impl Fn() + 'static, rate: impl Fn(u8) + 'static) -> gtk::Box {
    let badge = gtk::Box::new(gtk::Orientation::Vertical, 1);
    badge.add_css_class("badge");
    badge.add_css_class("stars");
    let click = gtk::GestureClick::new();
    click.connect_pressed(move |click, _, across, down| {
        let Some(badge) = click.widget() else {
            return;
        };
        let Some(row) =
            std::iter::successors(badge.first_child(), |row| row.next_sibling()).find(|row| {
                row.compute_bounds(&badge)
                    .is_some_and(|bounds| f64::from(bounds.y() + bounds.height()) >= down)
            })
        else {
            return;
        };
        if row.has_css_class("cameras") {
            let Some(bounds) = row.compute_bounds(&badge) else {
                return;
            };
            let room = f64::from(bounds.width()) / f64::from(MOST_STARS);
            let index = ((across - f64::from(bounds.x())) / room).floor();
            if (0.0..f64::from(MOST_STARS)).contains(&index) {
                // The photo under the badge is neither selected nor opened.
                click.set_state(gtk::EventSequenceState::Claimed);
                rate(clicked(index as u8, given_in(&row)));
            }
        } else if row.has_css_class("to-process") {
            click.set_state(gtk::EventSequenceState::Claimed);
            process();
        }
    });
    badge.add_controller(click);
    badge
}

/// Five cameras to click, for the photos selected.
#[derive(Clone)]
pub struct Editor {
    pub row: gtk::Box,
    given: std::rc::Rc<std::cell::Cell<u8>>,
}

impl Editor {
    pub fn new(rate: impl Fn(u8) + Clone + 'static) -> Editor {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("rating-editor");
        row.set_valign(gtk::Align::Center);
        row.set_tooltip_text(Some(&tr(
            "Your rating: click a camera, or press a key from 0 to 5",
        )));
        let given = std::rc::Rc::<std::cell::Cell<u8>>::default();
        for index in 0..MOST_STARS {
            let button = gtk::Button::new();
            button.add_css_class("flat");
            let (rate, given) = (rate.clone(), given.clone());
            button.connect_clicked(move |_| rate(clicked(index, given.get())));
            row.append(&button);
        }
        let editor = Editor { row, given };
        editor.show(0);
        editor
    }

    /// Shows the stars the photos share, none when they differ.
    pub fn show(&self, stars: u8) {
        self.given.set(stars);
        let buttons = std::iter::successors(self.row.first_child(), |button| button.next_sibling());
        for (button, icon) in buttons.zip(icons(Giver::User, stars)) {
            if let Ok(button) = button.downcast::<gtk::Button>() {
                button.set_icon_name(icon);
            }
        }
    }
}

/// Five colours to click, for the photos selected.
#[derive(Clone)]
pub struct LabelPicker {
    pub row: gtk::Box,
}

impl LabelPicker {
    pub fn new(pick: impl Fn(Label) + Clone + 'static) -> LabelPicker {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("label-picker");
        row.set_valign(gtk::Align::Center);
        for (label, name) in Label::ALL.into_iter().zip([
            tr("Red label (F1)"),
            tr("Yellow label (F2)"),
            tr("Green label (F3)"),
            tr("Blue label (F4)"),
            tr("Purple label (F5)"),
        ]) {
            let colour = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            colour.add_css_class("label-colour");
            colour.add_css_class(label_class(label));
            colour.set_halign(gtk::Align::Center);
            colour.set_valign(gtk::Align::Center);
            let button = gtk::Button::new();
            button.set_child(Some(&colour));
            button.add_css_class("flat");
            button.set_tooltip_text(Some(&name));
            let pick = pick.clone();
            button.connect_clicked(move |_| pick(label));
            row.append(&button);
        }
        LabelPicker { row }
    }

    /// Marks the label the photos share.
    pub fn show(&self, chosen: Option<Label>) {
        let buttons = std::iter::successors(self.row.first_child(), |button| button.next_sibling());
        for (button, label) in buttons.zip(Label::ALL) {
            if chosen == Some(label) {
                button.add_css_class("chosen");
            } else {
                button.remove_css_class("chosen");
            }
        }
    }
}

pub fn label_class(label: Label) -> &'static str {
    match label {
        Label::Red => "label-red",
        Label::Yellow => "label-yellow",
        Label::Green => "label-green",
        Label::Blue => "label-blue",
        Label::Purple => "label-purple",
    }
}

/// Fills the badge of a photo, in the colour of its label: the stars the user
/// gave, then those rangée gives by itself, `own`: 0 for a photo not analysed
/// yet, which gets five grey sparkles to click, and none for what cannot be,
/// a video.
pub fn show(badge: &gtk::Box, said: Option<&Annotations>, own: Option<u8>) {
    let nothing = Annotations::default();
    let said = said.unwrap_or(&nothing);
    while let Some(child) = badge.first_child() {
        badge.remove(&child);
    }
    // Always there, for the user to know that a photo can be rated.
    let cameras = row(Giver::User, said.stars);
    cameras.add_css_class("cameras");
    cameras.set_tooltip_text(Some(&tr(
        "Your rating: click a camera, or press a key from 0 to 5",
    )));
    badge.append(&cameras);
    if let Some(own) = own {
        let sparkles = row(Giver::Rangee, own);
        if own == 0 {
            sparkles.add_css_class("to-process");
            sparkles.set_tooltip_text(Some(&tr(
                "Not analysed yet. Click to find its quality, its look-alikes, its people and a description",
            )));
        } else {
            sparkles.set_tooltip_text(Some(&tr(
                "The rating by rangée, among the photos of the album",
            )));
        }
        badge.append(&sparkles);
    }
    for label in Label::ALL {
        if said.label == Some(label) {
            badge.add_css_class(label_class(label));
        } else {
            badge.remove_css_class(label_class(label));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_five_icons_full_then_empty() {
        let (full, empty) = (
            "rangee-camera-full-symbolic",
            "rangee-camera-empty-symbolic",
        );
        assert_eq!(icons(Giver::User, 3), [full, full, full, empty, empty]);
        let (full, empty) = (
            "rangee-sparkle-full-symbolic",
            "rangee-sparkle-empty-symbolic",
        );
        assert_eq!(icons(Giver::Rangee, 4), [full, full, full, full, empty]);
        assert_eq!(icons(Giver::Rangee, 5), [full; 5]);
    }

    #[test]
    fn a_click_gives_as_many_stars_or_takes_them_away() {
        assert_eq!(clicked(2, 0), 3);
        assert_eq!(clicked(0, 3), 1);
        assert_eq!(clicked(4, 3), 5);
        // The last one given, clicked again.
        assert_eq!(clicked(2, 3), 0);
    }
}
