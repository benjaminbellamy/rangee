//! The names of the settings one can be led to: tabs, the sections of the
//! Sharing tab, and the pages of the Backup tab.

use std::cell::Cell;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib;
use gtk::prelude::*;

use crate::button_face::dress_in_full;
use crate::message::{Message, post};

/// The space left above a title that was scrolled to.
const ABOVE: f64 = 12.0;

/// The tabs, each also the name of its first page.
pub const ACCOUNTS: &str = "accounts";
pub const SHARING: &str = "sharing";
pub const BACKUP: &str = "backup";
/// The sections and the pages of a tab begin with its name.
pub const LINK: &str = "sharing-link";
pub const IMMICH: &str = "sharing-immich";
pub const PIXELFED: &str = "sharing-pixelfed";
pub const COMMONS: &str = "sharing-commons";
pub const COPY: &str = "backup-copy";
pub const STORAGE: &str = "backup-storage";

/// The tab a page or a section is in.
pub fn tab_of(page: &str) -> &str {
    page.split_once('-').map_or(page, |(tab, _)| tab)
}

/// The title of a page.
pub fn title(text: &str) -> gtk::Label {
    let title = gtk::Label::new(Some(text));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.add_css_class("title-2");
    title
}

/// The top of a page: the way back to the one it was opened from, and what
/// it is about.
pub fn top(
    sender: &Sender<Message>,
    title: &gtk::Label,
    back: &str,
    back_to: &'static str,
) -> gtk::Box {
    let button = gtk::Button::new();
    dress_in_full(&button, "go-previous-symbolic", back);
    button.set_tooltip_text(Some(&tr("Back to “{}”").replace("{}", back)));
    button.set_halign(gtk::Align::Start);
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, Message::ShowSettings(back_to)));
    let top = gtk::Box::new(gtk::Orientation::Vertical, 12);
    top.set_margin_top(18);
    top.append(&button);
    top.append(title);
    top
}

/// Brings a title of the settings to the top of the page.
pub fn scroll_to(title: &gtk::Label, scroller: &gtk::ScrolledWindow) {
    let scroller = scroller.clone();
    let laid_out = Cell::new(false);
    title.add_tick_callback(move |title, _| {
        // The tab may only now be shown: where things are is known one frame
        // later.
        if !laid_out.replace(true) {
            return glib::ControlFlow::Continue;
        }
        let adjustment = scroller.vadjustment();
        if let Some(at) = title.compute_point(&scroller, &gtk::graphene::Point::zero()) {
            adjustment.set_value(adjustment.value() + f64::from(at.y()) - ABOVE);
        }
        glib::ControlFlow::Break
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_in_the_tab_its_name_begins_with() {
        for page in [LINK, IMMICH, PIXELFED, COMMONS, SHARING] {
            assert_eq!(tab_of(page), SHARING);
        }
        for page in [COPY, STORAGE, BACKUP] {
            assert_eq!(tab_of(page), BACKUP);
        }
    }
}
