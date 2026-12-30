//! Under a script being written: the line where a model is asked to write,
//! correct or explain it, and what it would change, before it is accepted.

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::gdk;

use crate::button_face::{dress, dress_in_full, tooltip_with_key};
use crate::message::Message;
use crate::settings::Ai;
use crate::window::{sparkle_spinner, tell_why_off, why_off_label};

/// What the user does on the line.
pub enum Act {
    Ask(Wish),
    Stop,
    Accept,
    Refuse,
}

pub enum Wish {
    Write(String),
    Correct,
    Explain,
}

pub struct HelpLine {
    pub widget: gtk::Box,
    pages: gtk::Stack,
    field: gtk::Entry,
    correct: gtk::Button,
    asking: gtk::Box,
    why_off: gtk::Label,
    waits_for: gtk::Label,
    offered: gtk::Label,
}

const ASKING: &str = "asking";
const WAITING: &str = "waiting";
const OFFERING: &str = "offering";

impl HelpLine {
    pub fn new(sender: &Sender<Message>, act: impl Fn(Act) + Clone + 'static) -> HelpLine {
        let button = |icon: &str, label: &str, tooltip: &str, made: fn() -> Act| {
            let button = gtk::Button::new();
            dress(&button, icon, label);
            button.set_tooltip_text(Some(tooltip));
            button.set_valign(gtk::Align::Center);
            let act = act.clone();
            button.connect_clicked(move |_| act(made()));
            button
        };

        let field = gtk::Entry::new();
        field.set_hexpand(true);
        field.set_placeholder_text(Some(&tr("What should the script do?")));
        field.set_tooltip_text(Some(&tooltip_with_key(
            &tr("Say it in your own words, or what to change in the script. Enter asks the LLM"),
            "<Control>l",
        )));
        let ask = gtk::Button::new();
        dress(&ask, "rangee-sparkle-full-symbolic", &tr("Ask"));
        ask.set_tooltip_text(Some(&tr(
            "Have the LLM write the script. You see the changes before you accept them",
        )));
        ask.set_sensitive(false);
        let could = ask.clone();
        field.connect_changed(move |field| could.set_sensitive(!field.text().trim().is_empty()));
        let asks = {
            let (field, act) = (field.downgrade(), act.clone());
            move || {
                let words = field.upgrade().map(|field| field.text().trim().to_string());
                if let Some(words) = words.filter(|words| !words.is_empty()) {
                    act(Act::Ask(Wish::Write(words)));
                }
            }
        };
        let entered = asks.clone();
        field.connect_activate(move |_| entered());
        ask.connect_clicked(move |_| asks());
        let correct = button(
            "document-edit-symbolic",
            &tr("Correct"),
            &tr("Have the LLM put the mistake of the last try right"),
            || Act::Ask(Wish::Correct),
        );
        correct.set_visible(false);
        let explain = button(
            "help-about-symbolic",
            &tr("Explain"),
            &tr("Have the LLM say in plain words what the script does"),
            || Act::Ask(Wish::Explain),
        );
        let asking = line();
        asking.append(&field);
        asking.append(&ask);
        asking.append(&correct);
        asking.append(&explain);

        let waits_for = words();
        let waiting = line();
        waiting.append(&sparkle_spinner(24));
        waiting.append(&waits_for);
        waiting.append(&button(
            "media-playback-stop-symbolic",
            &tr("Stop"),
            &tr("Stop waiting for the LLM"),
            || Act::Stop,
        ));

        let offered = words();
        let offering = line();
        offering.append(&offered);
        for (icon, label, tooltip, made) in [
            (
                "window-close-symbolic",
                tr("Refuse"),
                tr("Keep the script as it was"),
                (|| Act::Refuse) as fn() -> Act,
            ),
            (
                "object-select-symbolic",
                tr("Accept"),
                tr("Take these changes. They are not saved yet, and can be undone"),
                || Act::Accept,
            ),
        ] {
            let button = button(icon, &label, &tooltip, made);
            dress_in_full(&button, icon, &label);
            offering.append(&button);
        }

        let pages = gtk::Stack::new();
        pages.set_vhomogeneous(false);
        pages.add_named(&asking, Some(ASKING));
        pages.add_named(&waiting, Some(WAITING));
        pages.add_named(&offering, Some(OFFERING));
        let why_off = why_off_label(sender);
        why_off.set_margin_start(12);
        why_off.set_margin_bottom(6);
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        widget.append(&pages);
        widget.append(&why_off);
        HelpLine {
            widget,
            pages,
            field,
            correct,
            asking,
            why_off,
            waits_for,
            offered,
        }
    }

    /// Turns it off, and says why, when no model may be asked.
    pub fn allow(&self, ai: Ai) {
        self.asking.set_sensitive(ai.asks_llm());
        tell_why_off(&self.why_off, ai, ai.asks_llm());
    }

    pub fn can_correct(&self, can: bool) {
        self.correct.set_visible(can);
    }

    pub fn take_focus(&self) {
        self.field.grab_focus();
    }

    pub fn ask(&self) {
        self.pages.set_visible_child_name(ASKING);
    }

    /// A wish granted is not asked twice.
    pub fn forget_wish(&self) {
        self.field.set_text("");
    }

    pub fn wait_for(&self, model: &str) {
        let reads = tr("{} is working on your script…").replace("{}", model);
        self.waits_for.set_text(&reads);
        self.pages.set_visible_child_name(WAITING);
    }

    /// Shows what the model says of its changes, to accept or refuse.
    pub fn offer(&self, about: &str, model: &str) {
        let warning = tr("{} wrote this. It makes mistakes: once accepted, try the script.")
            .replace("{}", model);
        self.offered.set_text(&match about {
            "" => warning,
            about => format!("{about}\n{warning}"),
        });
        self.pages.set_visible_child_name(OFFERING);
    }
}

fn line() -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line.set_margin_start(12);
    line.set_margin_end(12);
    line
}

fn words() -> gtk::Label {
    let words = gtk::Label::new(None);
    words.set_xalign(0.0);
    words.set_wrap(true);
    words.set_hexpand(true);
    words
}

/// What becomes of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Kept,
    Added,
    TakenAway,
}

/// The lines of two texts in one list: the most lines they share, in the
/// same order, are kept.
fn compared<'a>(before: &'a str, after: &'a str) -> Vec<(Fate, &'a str)> {
    let old: Vec<&str> = before.trim_end().lines().collect();
    let new: Vec<&str> = after.trim_end().lines().collect();
    // How many lines are shared from each pair of lines to the end.
    let mut shared = vec![vec![0; new.len() + 1]; old.len() + 1];
    for (i, was) in old.iter().enumerate().rev() {
        for (j, is) in new.iter().enumerate().rev() {
            shared[i][j] = match was == is {
                true => shared[i + 1][j + 1] + 1,
                false => shared[i + 1][j].max(shared[i][j + 1]),
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push((Fate::Kept, old[i]));
            (i, j) = (i + 1, j + 1);
        } else if j == new.len() || (i < old.len() && shared[i + 1][j] >= shared[i][j + 1]) {
            lines.push((Fate::TakenAway, old[i]));
            i += 1;
        } else {
            lines.push((Fate::Added, new[j]));
            j += 1;
        }
    }
    lines
}

pub fn are_alike(before: &str, after: &str) -> bool {
    compared(before, after)
        .iter()
        .all(|(fate, _)| *fate == Fate::Kept)
}

/// The changes of a script: what is added in green after a +, what is taken
/// away in red after a -.
pub fn changes_view(before: &str, after: &str) -> sourceview5::View {
    let buffer = sourceview5::Buffer::new(None);
    let tinted = |color: gdk::RGBA| {
        let tag = gtk::TextTag::builder()
            .paragraph_background_rgba(&color)
            .build();
        buffer.tag_table().add(&tag);
        tag
    };
    let added = tinted(gdk::RGBA::new(0.18, 0.76, 0.49, 0.28));
    let taken = tinted(gdk::RGBA::new(0.88, 0.11, 0.14, 0.22));
    for (fate, line) in compared(before, after) {
        let mut end = buffer.end_iter();
        match fate {
            Fate::Kept => buffer.insert(&mut end, &format!("  {line}\n")),
            Fate::Added => buffer.insert_with_tags(&mut end, &format!("+ {line}\n"), &[&added]),
            Fate::TakenAway => buffer.insert_with_tags(&mut end, &format!("- {line}\n"), &[&taken]),
        }
    }
    let view = sourceview5::View::with_buffer(&buffer);
    view.set_monospace(true);
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_top_margin(6);
    view.set_bottom_margin(6);
    view.set_left_margin(6);
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_added_and_taken_away_are_told_among_those_kept() {
        assert_eq!(
            compared("a\nb\nc\n", "a\nx\nc\nd\n"),
            [
                (Fate::Kept, "a"),
                (Fate::TakenAway, "b"),
                (Fate::Added, "x"),
                (Fate::Kept, "c"),
                (Fate::Added, "d"),
            ]
        );
    }

    #[test]
    fn texts_that_differ_by_their_end_only_are_alike() {
        assert!(are_alike("a\nb", "a\nb\n\n"));
        assert!(!are_alike("a\nb", "b\na"));
    }

    #[test]
    fn a_text_may_be_empty() {
        assert_eq!(compared("", "a"), [(Fate::Added, "a")]);
        assert_eq!(compared("a", ""), [(Fate::TakenAway, "a")]);
    }
}
