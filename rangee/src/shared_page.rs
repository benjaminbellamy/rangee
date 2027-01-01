//! What the home page and its own page show of a connection for shared
//! albums: the albums shared there, from all drives.

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::link::{OnPage, SharedAlbum};

use crate::message::Message;
use crate::setting_pages::LINK;
use crate::settings::SharedPlace;
use crate::window::{labelled_button, left_label};

const MARGIN: i32 = 24;
/// How wide the text may be.
const WIDTH: i32 = 960;
/// How many pictures a card shows.
const PICTURES: usize = 4;

/// How many albums and how many photos are shared, each in a line.
pub fn counts(albums: &[SharedAlbum]) -> [String; 2] {
    let photos: usize = albums.iter().map(|album| album.photos).sum();
    let said = |words: String, count: usize| words.replace("{}", &count.to_string());
    [
        said(
            ngettext("{} album", "{} albums", albums.len() as u32),
            albums.len(),
        ),
        said(ngettext("{} photo", "{} photos", photos as u32), photos),
    ]
}

/// The photos that stand for a connection: the first one of each album, then
/// the second ones, and so on.
pub fn to_picture(albums: &[SharedAlbum]) -> Vec<(SharedAlbum, OnPage)> {
    let most = (albums.iter().map(|album| album.on_page.len())).max();
    let turns = (0..most.unwrap_or(0)).flat_map(|turn| {
        let photos = albums.iter().map(move |album| (album, turn));
        photos.filter_map(|(album, turn)| Some((album.clone(), album.on_page.get(turn)?.clone())))
    });
    turns.take(PICTURES).collect()
}

pub struct SharedPage {
    pub root: gtk::ScrolledWindow,
    sender: Sender<Message>,
    holder: adw::Clamp,
}

impl SharedPage {
    pub fn new(sender: &Sender<Message>) -> SharedPage {
        let holder = adw::Clamp::new();
        holder.set_maximum_size(WIDTH);
        for margin in [
            adw::Clamp::set_margin_top,
            adw::Clamp::set_margin_bottom,
            adw::Clamp::set_margin_start,
            adw::Clamp::set_margin_end,
        ] {
            margin(&holder, MARGIN);
        }
        let root = gtk::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk::PolicyType::Never);
        root.set_vexpand(true);
        root.set_child(Some(&holder));
        SharedPage {
            root,
            sender: sender.clone(),
            holder,
        }
    }

    /// Shows a connection, or that it is no longer there. `lines` are the
    /// albums shared from it, each with its buttons; `None` until they are
    /// read.
    pub fn show(
        &self,
        place: Option<&SharedPlace>,
        albums: &[SharedAlbum],
        lines: Option<Vec<gtk::Box>>,
    ) {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        self.holder.set_child(Some(&page));
        let dim = |words: &str| left_label(words, Some("dim-label"));
        let Some(place) = place else {
            page.append(&left_label(&tr("Shared albums"), Some("title-1")));
            page.append(&dim(&tr("This place is no longer in the settings.")));
            return;
        };
        page.append(&left_label(&place.account.called(), Some("title-1")));
        page.append(&dim(&tr(
            "The albums you share from here as a web page, whatever library holds their photos.",
        )));
        let settings = labelled_button(
            &self.sender,
            "rangee-settings-symbolic",
            tr("Settings"),
            tr("Open the settings of the albums shared as web pages"),
            || Message::ShowSettings(LINK),
        );
        settings.set_halign(gtk::Align::Start);
        page.append(&settings);
        let Some(lines) = lines else {
            page.append(&dim(&tr("Reading…")));
            return;
        };
        if lines.is_empty() {
            page.append(&dim(&tr("No album is shared from here.")));
            return;
        }
        for count in counts(albums) {
            page.append(&left_label(&count, None));
        }
        for album in lines {
            album.add_css_class("card");
            album.add_css_class("away-place");
            page.append(&album);
        }
    }
}

#[cfg(test)]
mod tests {
    use rangee_core::link::Said;

    use super::*;

    fn album(title: &str, photos: usize) -> SharedAlbum {
        let on_page = (0..photos).map(|at| OnPage {
            name: format!("{title}{at}"),
            small: String::new(),
            of: String::new(),
            size: (3, 2),
            small_size: (3, 2),
            said: Said::default(),
            author: None,
        });
        SharedAlbum {
            photos,
            on_page: on_page.collect(),
            ..crate::shared_albums::tests::album()
        }
    }

    #[test]
    fn each_album_has_a_picture_before_one_has_two() {
        let named = |albums: &[SharedAlbum]| -> Vec<String> {
            let chosen = to_picture(albums).into_iter();
            chosen.map(|(_, photo)| photo.name).collect()
        };
        let albums = [album("a", 5), album("b", 1), album("c", 2)];
        assert_eq!(named(&albums), ["a0", "b0", "c0", "a1"]);
        assert_eq!(named(&albums[1..2]), ["b0"]);
        assert!(named(&[]).is_empty());
    }

    #[test]
    fn albums_and_photos_are_counted() {
        assert_eq!(counts(&[album("a", 1)]), ["1 album", "1 photo"]);
        let two = [album("a", 5), album("b", 1)];
        assert_eq!(counts(&two), ["2 albums", "6 photos"]);
    }
}
