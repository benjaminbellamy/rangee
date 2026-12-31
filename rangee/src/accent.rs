//! The main colour of the application: that of the desktop, or one of GNOME's
//! that the user chose.

use std::cell::Cell;

use adw::AccentColor;
use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::gdk;

use crate::message::{Message, post};
use crate::settings::ACCENTS;

pub const STYLE: &str = "
.accent-choice { min-width: 26px; min-height: 26px; padding: 0; border-radius: 999px; }
.accent-choice:checked { outline: 2px solid currentColor; outline-offset: 2px; }
";

/// Those of [`ACCENTS`], after the one that follows the system.
const COLOURS: [AccentColor; ACCENTS.len() - 1] = [
    AccentColor::Blue,
    AccentColor::Teal,
    AccentColor::Green,
    AccentColor::Yellow,
    AccentColor::Orange,
    AccentColor::Red,
    AccentColor::Pink,
    AccentColor::Purple,
    AccentColor::Slate,
];

thread_local! {
    static CHOSEN: Cell<Option<AccentColor>> = const { Cell::new(None) };
    static RULES: gtk::CssProvider = gtk::CssProvider::new();
}

fn colour_of(accent: &str) -> Option<AccentColor> {
    let position = ACCENTS.iter().position(|name| *name == accent)?;
    COLOURS.get(position.checked_sub(1)?).copied()
}

/// The colour in use, for what is drawn by hand.
pub fn rgba() -> gdk::RGBA {
    match CHOSEN.get() {
        Some(colour) => colour.to_rgba(),
        None => adw::StyleManager::default().accent_color_rgba(),
    }
}

/// Uses one of [`ACCENTS`] from now on.
pub fn choose(accent: &str, display: &gdk::Display) {
    CHOSEN.set(colour_of(accent));
    RULES.with(|rules| {
        gtk::style_context_add_provider_for_display(
            display,
            rules,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    follow_the_theme();
}

/// Writes the rules of the colour again: its shade for words is not the same
/// on a dark theme.
pub fn follow_the_theme() {
    let dark = adw::StyleManager::default().is_dark();
    let rules = CHOSEN.get().map(|colour| {
        rules(
            &colour.to_rgba().to_string(),
            &colour.to_standalone_rgba(dark).to_string(),
        )
    });
    RULES.with(|provider| provider.load_from_string(&rules.unwrap_or_default()));
}

/// The desktop's theme has the colour both as names and as variables.
fn rules(fill: &str, words: &str) -> String {
    format!(
        "@define-color accent_bg_color {fill};\n@define-color accent_color {words};\n\
         :root {{ --accent-bg-color: {fill}; --accent-color: {words}; }}\n"
    )
}

/// The line of choices for the settings: automatic, then a disc of each
/// colour.
pub fn choices(current: &str, sender: &Sender<Message>) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.set_valign(gtk::Align::Center);
    line.set_tooltip_text(Some(&tr(
        "To tell the window of rangée from the others at a glance, or because you like this colour",
    )));
    let automatic = gtk::ToggleButton::with_label(&tr("Automatic"));
    automatic.set_tooltip_text(Some(&tr("The colour chosen in the settings of the system")));
    let names = [
        tr("Blue"),
        tr("Teal"),
        tr("Green"),
        tr("Yellow"),
        tr("Orange"),
        tr("Red"),
        tr("Pink"),
        tr("Purple"),
        tr("Slate"),
    ];
    let discs = COLOURS.iter().zip(&names).map(|(colour, name)| {
        let disc = gtk::ToggleButton::new();
        disc.add_css_class("accent-choice");
        disc.set_valign(gtk::Align::Center);
        disc.set_tooltip_text(Some(name));
        disc.update_property(&[gtk::accessible::Property::Label(name)]);
        disc.set_group(Some(&automatic));
        disc.set_child(Some(&painted(colour.to_rgba())));
        disc
    });
    let buttons: Vec<gtk::ToggleButton> = [automatic.clone()].into_iter().chain(discs).collect();
    for ((index, button), accent) in buttons.iter().enumerate().zip(ACCENTS) {
        button.set_active(accent == current);
        let sender = sender.clone();
        button.connect_toggled(move |button| {
            if button.is_active() {
                post(&sender, Message::AccentChosen(index as u32));
            }
        });
        line.append(button);
    }
    line
}

fn painted(colour: gdk::RGBA) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(26);
    area.set_content_height(26);
    area.set_draw_func(move |_, context, width, height| {
        let radius = f64::from(width.min(height)) / 2.0;
        context.set_source_color(&colour);
        let (x, y) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        context.arc(x, y, radius, 0.0, std::f64::consts::TAU);
        // What cannot be drawn is told by the tooltip.
        let _ = context.fill();
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_can_be_chosen_and_automatic_is_none() {
        assert_eq!(colour_of("auto"), None);
        assert_eq!(colour_of("mauve"), None);
        assert_eq!(colour_of("blue"), Some(AccentColor::Blue));
        assert_eq!(colour_of("slate"), Some(AccentColor::Slate));
        for (accent, colour) in ACCENTS[1..].iter().zip(COLOURS) {
            assert_eq!(*accent, format!("{colour:?}").to_lowercase());
        }
    }

    #[test]
    fn a_chosen_colour_replaces_all_those_of_the_desktop() {
        let rules = rules("rgb(1,2,3)", "rgb(4,5,6)");
        assert_eq!(rules.matches("rgb(1,2,3)").count(), 2);
        assert_eq!(rules.matches("rgb(4,5,6)").count(), 2);
    }
}
