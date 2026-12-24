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

/// What a badge shows: the stars the user gave and those rangée gives,
/// each row only if there are some, and a dot for a colour label on a
/// photo that has neither.
fn shown(said: &Annotations, own: u8) -> (Option<u8>, Option<u8>, bool) {
    let some = |stars: u8| (stars > 0).then_some(stars);
    let (given, own) = (some(said.stars), some(own));
    (
        given,
        own,
        given.is_none() && own.is_none() && said.label.is_some(),
    )
}

/// A badge for the stars of a photo, one row above the other; filled by
/// [`show`]. `process` is called when its grey sparkles are clicked.
pub fn badge(process: impl Fn() + 'static) -> gtk::Box {
    let badge = gtk::Box::new(gtk::Orientation::Vertical, 1);
    badge.add_css_class("badge");
    badge.add_css_class("stars");
    badge.set_can_target(false);
    badge.set_visible(false);
    let click = gtk::GestureClick::new();
    click.connect_pressed(move |click, _, _, _| {
        // The photo under the badge is neither selected nor opened.
        click.set_state(gtk::EventSequenceState::Claimed);
        process();
    });
    badge.add_controller(click);
    badge
}

fn label_class(label: Label) -> &'static str {
    match label {
        Label::Red => "label-red",
        Label::Yellow => "label-yellow",
        Label::Green => "label-green",
        Label::Blue => "label-blue",
        Label::Purple => "label-purple",
    }
}

/// Fills the badge of a photo, in the colour of its label; `own` are the
/// stars rangée gives it by itself: 0 for a photo not processed yet, which
/// gets five grey sparkles to click, and none for what cannot be, a video.
pub fn show(badge: &gtk::Box, said: Option<&Annotations>, own: Option<u8>) {
    let to_process = own == Some(0);
    let nothing = Annotations::default();
    let said = said.unwrap_or(&nothing);
    while let Some(child) = badge.first_child() {
        badge.remove(&child);
    }
    let (given, own, dot) = shown(said, own.unwrap_or(0));
    if let Some(given) = given {
        badge.append(&row(Giver::User, given));
    }
    if let Some(own) = own {
        badge.append(&row(Giver::Rangee, own));
    }
    if to_process {
        let grey = row(Giver::Rangee, 0);
        grey.add_css_class("to-process");
        badge.append(&grey);
    }
    badge.set_can_target(to_process);
    badge.set_tooltip_text(
        to_process
            .then(|| {
                tr("Not processed yet. Click to work out its quality, its look-alikes, its people and a description")
            })
            .as_deref(),
    );
    if dot && !to_process {
        badge.append(&gtk::Label::new(Some("●")));
    }
    badge.set_visible(badge.first_child().is_some());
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

    fn said(stars: u8, label: Option<Label>) -> Annotations {
        Annotations {
            stars,
            label,
            ..Annotations::default()
        }
    }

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
    fn stars_given_and_those_of_rangee_are_shown_together() {
        assert_eq!(shown(&said(3, None), 4), (Some(3), Some(4), false));
        assert_eq!(shown(&said(0, None), 4), (None, Some(4), false));
        assert_eq!(shown(&said(3, None), 0), (Some(3), None, false));
        assert_eq!(shown(&said(0, None), 0), (None, None, false));
    }

    #[test]
    fn a_label_is_a_dot_only_without_any_star() {
        let red = Some(Label::Red);
        assert_eq!(shown(&said(0, red), 0), (None, None, true));
        assert_eq!(shown(&said(0, red), 2), (None, Some(2), false));
        assert_eq!(shown(&said(2, red), 0), (Some(2), None, false));
    }
}
