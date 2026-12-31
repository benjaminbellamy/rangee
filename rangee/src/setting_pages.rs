//! The names of the settings one can be led to: tabs, and the sections of the
//! Sharing tab.

use std::cell::Cell;

use gtk::glib;
use gtk::prelude::*;

/// The space left above a title that was scrolled to.
const ABOVE: f64 = 12.0;

/// The tabs, each also the name of its first page.
pub const ACCOUNTS: &str = "accounts";
pub const SHARING: &str = "sharing";
/// The sections of a tab begin with its name.
pub const LINK: &str = "sharing-link";
pub const IMMICH: &str = "sharing-immich";
pub const PIXELFED: &str = "sharing-pixelfed";
pub const COMMONS: &str = "sharing-commons";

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
    }
}
