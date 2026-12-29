//! How far one album follows the 3-2-1 rule, part by part.

use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use rangee_core::tally::Safety;

use crate::dashboard::{round_icon, rule};

const GREEN: (&str, &str) = ("dash-green", "object-select-symbolic");
const YELLOW: (&str, &str) = ("dash-yellow", "document-open-recent-symbolic");
const RED: (&str, &str) = ("dash-red", "dialog-warning-symbolic");
const UNKNOWN: (&str, &str) = ("dash-none", "content-loading-symbolic");

pub fn title() -> String {
    tr("3-2-1 rule")
}

/// A part of the rule: its name, what it asks for, how the album stands, and
/// the colour and the icon of that.
struct Part {
    name: String,
    meaning: String,
    said: String,
    look: (&'static str, &'static str),
}

/// `safety` is `None` when it is not known where all the photos are.
fn parts(safety: Option<Safety>) -> [Part; 3] {
    let said = match safety {
        None => [(); 3].map(|()| (tr("not known yet"), UNKNOWN)),
        Some(safety) => {
            let count = |text: String, count: usize| text.replace("{}", &count.to_string());
            let (copies, kinds) = (safety.copies, safety.kinds);
            let look = |follows, some| match (follows, some) {
                (true, _) => GREEN,
                (false, true) => YELLOW,
                (false, false) => RED,
            };
            let [three, two, one] = safety.follows();
            [
                (
                    count(
                        ngettext("{} copy now", "{} copies now", copies as u32),
                        copies,
                    ),
                    look(three, copies > 1),
                ),
                (
                    count(
                        ngettext("{} kind of disk now", "{} kinds of disk now", kinds as u32),
                        kinds,
                    ),
                    look(two, false),
                ),
                (
                    if one {
                        tr("a copy is somewhere else")
                    } else {
                        tr("no copy somewhere else")
                    },
                    look(one, false),
                ),
            ]
        }
    };
    let mut said = said.into_iter();
    rule().map(|(name, meaning)| {
        let (said, look) = said.next().expect("the rule has three parts");
        Part {
            name,
            meaning,
            said,
            look,
        }
    })
}

/// A line for each part, with its words.
pub fn lines(safety: Option<Safety>) -> gtk::Box {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
    for part in parts(safety) {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.append(&round_icon(part.look.1, part.look.0));
        let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
        words.set_valign(gtk::Align::Center);
        for (text, class) in [(&part.name, "heading"), (&part.said, "caption")] {
            let label = gtk::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.add_css_class(class);
            words.append(&label);
        }
        line.append(&words);
        line.set_tooltip_text(Some(&part.meaning));
        lines.append(&line);
    }
    lines
}

/// The three icons alone, for a table: the words are under the pointer.
pub fn icons(safety: Option<Safety>) -> gtk::Box {
    let icons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    icons.set_halign(gtk::Align::Start);
    icons.set_valign(gtk::Align::Center);
    let parts = parts(safety);
    let told = (parts.iter()).map(|part| format!("{}: {}", part.name, part.said));
    icons.set_tooltip_text(Some(&told.collect::<Vec<_>>().join("\n")));
    for part in &parts {
        let icon = round_icon(part.look.1, part.look.0);
        icon.add_css_class("small");
        icons.append(&icon);
    }
    icons
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_of_the_rule_says_how_the_album_stands() {
        let told = |safety| parts(safety).map(|part| (part.said, part.look.0));
        let some = Safety {
            copies: 2,
            kinds: 1,
            elsewhere: false,
        };
        assert_eq!(
            told(Some(some)),
            [
                ("2 copies now".to_string(), "dash-yellow"),
                ("1 kind of disk now".to_string(), "dash-red"),
                ("no copy somewhere else".to_string(), "dash-red"),
            ]
        );
        let all = Safety {
            copies: 4,
            kinds: 2,
            elsewhere: true,
        };
        assert_eq!(told(Some(all)).map(|(_, colour)| colour), ["dash-green"; 3]);
        assert_eq!(told(None).map(|(_, colour)| colour), ["dash-none"; 3]);
    }
}
