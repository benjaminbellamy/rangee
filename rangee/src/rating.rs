//! How the stars of a photo are drawn: a row of five cameras for those the
//! user gave, a row of five sparkles for those rangée gives by itself, so
//! that neither is taken for the other.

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
/// [`show`].
pub fn badge() -> gtk::Box {
    let badge = gtk::Box::new(gtk::Orientation::Vertical, 1);
    badge.add_css_class("badge");
    badge.add_css_class("stars");
    badge.set_can_target(false);
    badge.set_visible(false);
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
/// stars rangée gives it by itself, none when it was not measured.
pub fn show(badge: &gtk::Box, said: Option<&Annotations>, own: u8) {
    let nothing = Annotations::default();
    let said = said.unwrap_or(&nothing);
    while let Some(child) = badge.first_child() {
        badge.remove(&child);
    }
    let (given, own, dot) = shown(said, own);
    if let Some(given) = given {
        badge.append(&row(Giver::User, given));
    }
    if let Some(own) = own {
        badge.append(&row(Giver::Rangee, own));
    }
    if dot {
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
