//! The blocks of the Backup tab: one for each backup, whatever its kind, all
//! saying the same things in the same order.

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;

use crate::backup_status::Standing;
use crate::button_face::{dress, dress_menu};
use crate::message::{Message, post};
use crate::window::left_label;

const PADDING: i32 = 14;
/// Where the words begin, beside the tick.
const INDENT: i32 = 30;

/// Something that can be done with a backup.
pub struct Action {
    pub icon: &'static str,
    pub words: String,
    pub tooltip: String,
    /// Greyed while it cannot be done.
    pub ready: bool,
    pub message: Box<dyn Fn() -> Message>,
}

/// What a block says of its backup.
pub struct Told {
    pub name: String,
    /// Such as “Disk” or “S3”.
    pub kind: String,
    /// Whether it is used, and what being ticked means.
    pub ticked: bool,
    pub about_tick: String,
    pub standing: Option<Standing>,
    /// How it stands, in words.
    pub stands: String,
    /// A line for each fact, some with more to say under the pointer.
    pub lines: Vec<(String, Option<String>)>,
    pub buttons: Vec<Action>,
    /// What is seldom done, under “More”.
    pub more: Vec<Action>,
}

/// What a disk or a network folder holds, and what goes to an account.
pub fn about_files() -> String {
    tr("Ordinary files: any program opens them")
}

pub fn about_encrypted() -> String {
    tr("Encrypted on your computer before it leaves")
}

/// How a backup that is not ticked stands.
pub fn not_used() -> String {
    tr("Not used: it is not ticked")
}

fn does(sender: &Sender<Message>, button: &gtk::Button, action: Action) {
    button.set_tooltip_text(Some(&action.tooltip));
    button.set_sensitive(action.ready);
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, (action.message)()));
}

fn more(sender: &Sender<Message>, actions: Vec<Action>) -> gtk::MenuButton {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let popover = gtk::Popover::new();
    for action in actions {
        let line = gtk::Button::new();
        dress(&line, action.icon, &action.words);
        line.add_css_class("flat");
        if let Some(words) = line.child() {
            words.set_halign(gtk::Align::Start);
        }
        let above = popover.downgrade();
        line.connect_clicked(move |_| {
            if let Some(above) = above.upgrade() {
                above.popdown();
            }
        });
        does(sender, &line, action);
        lines.append(&line);
    }
    popover.set_child(Some(&lines));
    let more = gtk::MenuButton::new();
    dress_menu(&more, "view-more-symbolic", &tr("More"));
    more.set_tooltip_text(Some(&tr("What else can be done with this backup")));
    more.set_popover(Some(&popover));
    more
}

/// The block of a backup; `ticked` is told when the user ticks it or not.
pub fn block(
    sender: &Sender<Message>,
    told: Told,
    ticked: impl Fn(bool) -> Message + 'static,
) -> gtk::Box {
    let name = left_label(&told.name, Some("heading"));
    name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    let check = gtk::CheckButton::new();
    check.set_child(Some(&name));
    check.set_active(told.ticked);
    check.set_tooltip_text(Some(&told.about_tick));
    check.update_property(&[gtk::accessible::Property::Label(&told.name)]);
    let asked = sender.clone();
    check.connect_toggled(move |check| post(&asked, ticked(check.is_active())));
    let kind = gtk::Label::new(Some(&told.kind));
    kind.add_css_class("backup-kind");
    kind.set_valign(gtk::Align::Center);
    let stands = left_label(&told.stands, None);
    stands.set_xalign(1.0);
    stands.set_hexpand(true);
    stands.set_halign(gtk::Align::End);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    top.append(&check);
    top.append(&kind);
    top.append(&stands);
    if let Some(standing) = told.standing {
        top.append(&standing.picture(&told.stands));
    }

    let lines = gtk::Box::new(gtk::Orientation::Vertical, 3);
    lines.set_margin_start(INDENT);
    for (text, tooltip) in told.lines {
        let line = left_label(&text, None);
        line.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        line.set_tooltip_text(tooltip.as_deref());
        lines.append(&line);
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_margin_start(INDENT);
    for action in told.buttons {
        let button = gtk::Button::new();
        dress(&button, action.icon, &action.words);
        does(sender, &button, action);
        buttons.append(&button);
    }
    buttons.append(&more(sender, told.more));

    let inside = gtk::Box::new(gtk::Orientation::Vertical, 10);
    inside.set_margin_top(PADDING);
    inside.set_margin_bottom(PADDING);
    inside.set_margin_start(PADDING);
    inside.set_margin_end(PADDING);
    inside.append(&top);
    inside.append(&lines);
    inside.append(&buttons);
    let block = gtk::Box::new(gtk::Orientation::Vertical, 0);
    block.add_css_class("card");
    block.append(&inside);
    block
}

/// The place of the blocks of some backups, one under the other.
pub fn blocks() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 12)
}

/// Puts these blocks in place of those there.
pub fn replace(blocks: &gtk::Box, by: Vec<gtk::Box>) {
    while let Some(block) = blocks.first_child() {
        blocks.remove(&block);
    }
    blocks.set_visible(!by.is_empty());
    for block in by {
        blocks.append(&block);
    }
}
