//! The albums rangée saw on other drives, and that the active one does not
//! hold: what is told of them, and the button that shows or hides them.

use std::sync::Arc;

use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use rangee_core::album_memory::AlbumAway;

use crate::bell::day_said;
use crate::kept;
use crate::window::{cover, drive_title};

/// The side of the pictures shown under the pointer.
const PICTURE_SIZE: i32 = 72;

/// What the button that shows them says.
pub fn about_showing() -> String {
    tr("Show the albums that are not on this drive")
}

/// The button of the left panel that shows the albums away while it is
/// pressed.
pub fn button(shown: bool, chosen: impl Fn(bool) + 'static) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_icon_name("view-reveal-symbolic");
    button.set_tooltip_text(Some(&about_showing()));
    button.set_active(shown);
    button.add_css_class("flat");
    button.add_css_class("away");
    button.set_valign(gtk::Align::Center);
    button.set_can_focus(false);
    button.connect_toggled(move |button| chosen(button.is_active()));
    button
}

/// Says where the album is, with its pictures, when the pointer is over the
/// widget. `away` gives the album the widget shows then.
pub fn tell_on_hover(
    widget: &impl IsA<gtk::Widget>,
    away: impl Fn() -> Option<Arc<AlbumAway>> + 'static,
) {
    widget.set_has_tooltip(true);
    widget.connect_query_tooltip(move |_, _, _, _, tooltip| {
        let Some(away) = away() else {
            return false;
        };
        tooltip.set_custom(Some(&told(&away)));
        true
    });
}

/// One fact per line, each with its own words.
fn lines(away: &AlbumAway) -> Vec<String> {
    let photos = away.album.photos.len();
    let mut lines = vec![
        ngettext("{} photo", "{} photos", photos as u32).replace("{}", &photos.to_string()),
        tr("This album is not on the drive you use now. It is on:"),
    ];
    for holder in &away.holders {
        let name = holder.root.file_name().map_or_else(
            || holder.root.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let seen = chrono::DateTime::from_timestamp(holder.read_at, 0)
            .map(|at| day_said(at.with_timezone(&chrono::Local).date_naive()))
            .unwrap_or_default();
        let seen = tr("last seen on {date}").replace("{date}", &seen);
        lines.push(format!("• {}: {name}, {seen}", drive_title(holder.kind)));
    }
    lines
}

fn told(away: &AlbumAway) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let title = gtk::Label::new(Some(&away.album.name));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    column.append(&title);
    let pictures = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    // A picture that cannot be shown was told in the Log when it was kept.
    let kept = kept::album_pictures(&kept::pictures_folder(), away).unwrap_or_default();
    for texture in kept.iter().filter_map(|picture| cover(picture).ok()) {
        let picture = gtk::Image::from_paintable(Some(&texture));
        picture.set_pixel_size(PICTURE_SIZE);
        pictures.append(&picture);
    }
    if pictures.first_child().is_some() {
        column.append(&pictures);
    }
    for line in lines(away) {
        let label = gtk::Label::new(Some(&line));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_max_width_chars(50);
        column.append(&label);
    }
    column
}
