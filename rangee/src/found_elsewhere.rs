//! What a search found on the drives that are not the active one, above the
//! photos of the page.

use std::sync::Arc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use rangee_core::album_memory::AlbumAway;
use rangee_core::elsewhere::FoundElsewhere;

use crate::albums_away;
use crate::kept;
use crate::message::{Message, post};
use crate::window::{cover, folder_name, left_label};

/// The side of the pictures of an album.
const PICTURE_SIZE: i32 = 48;
/// How high the list may be before it scrolls: the photos of the page come
/// under it.
const MOST_HIGH: i32 = 210;
/// So that the scrollbar is never over an album.
const BESIDE_SCROLLBAR: i32 = 16;

pub struct FoundList {
    pub root: gtk::Box,
    sender: Sender<Message>,
    albums: adw::WrapBox,
}

impl FoundList {
    pub fn new(sender: &Sender<Message>) -> FoundList {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.set_margin_start(12);
        root.set_margin_end(12);
        root.set_margin_bottom(12);
        root.append(&left_label(&tr("In your other libraries"), Some("heading")));
        let albums = adw::WrapBox::new();
        albums.set_child_spacing(8);
        albums.set_line_spacing(8);
        albums.set_margin_end(BESIDE_SCROLLBAR);
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
        scrolled.set_propagate_natural_height(true);
        scrolled.set_max_content_height(MOST_HIGH);
        scrolled.set_child(Some(&albums));
        root.append(&scrolled);
        root.set_visible(false);
        FoundList {
            root,
            sender: sender.clone(),
            albums,
        }
    }

    pub fn clear(&self) {
        self.root.set_visible(false);
        while let Some(card) = self.albums.first_child() {
            self.albums.remove(&card);
        }
    }

    /// Shows the albums found, each opening its page if it is one of those
    /// `away`.
    pub fn show(&self, found: &[FoundElsewhere], away: &[Arc<AlbumAway>]) {
        self.clear();
        for one in found {
            let album = one.album.as_deref().and_then(|name| {
                let holds = |away: &&Arc<AlbumAway>| {
                    let mut drives = one.drives.iter();
                    drives.any(|(copy, _)| albums_away::is_of(away, copy, name))
                };
                away.iter().find(holds)
            });
            self.albums.append(&self.card(one, album));
        }
        self.root.set_visible(!found.is_empty());
    }

    fn card(&self, found: &FoundElsewhere, away: Option<&Arc<AlbumAway>>) -> gtk::Widget {
        let card = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        if let Some(away) = away {
            let kept = kept::album_pictures(&kept::pictures_folder(), away);
            // Why one cannot be shown was told in the Log when it was kept.
            for texture in (kept.unwrap_or_default().iter()).filter_map(|one| cover(one).ok()) {
                let picture = gtk::Image::from_paintable(Some(&texture));
                picture.set_pixel_size(PICTURE_SIZE);
                picture.add_css_class("home-tile");
                picture.set_overflow(gtk::Overflow::Hidden);
                // As the albums that are away in the left panel.
                picture.set_opacity(0.5);
                card.append(&picture);
            }
        }
        let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let name = found.album.clone().unwrap_or_else(|| tr("No album"));
        words.append(&left_label(&name, Some("heading")));
        let photos = ngettext("{} photo found", "{} photos found", found.photos as u32);
        words.append(&left_label(
            &photos.replace("{}", &found.photos.to_string()),
            Some("dim-label"),
        ));
        for (_, root) in &found.drives {
            let on = tr("on “{}”").replace("{}", &folder_name(root));
            words.append(&left_label(&on, Some("dim-label")));
        }
        card.append(&words);
        let Some(place) = away.and_then(|away| albums_away::place_of(away)) else {
            card.set_margin_top(6);
            card.set_margin_bottom(6);
            card.set_margin_start(10);
            card.set_margin_end(10);
            card.set_tooltip_text(Some(&tr(
                "These photos are not in the open libraries. Connect the library named here to see them",
            )));
            return card.upcast();
        };
        let button = gtk::Button::new();
        button.set_child(Some(&card));
        button.set_tooltip_text(Some(&tr(
            "See the libraries, the backups and the shared pages where you can find this album",
        )));
        let sender = self.sender.clone();
        button.connect_clicked(move |_| post(&sender, Message::Go(place.clone())));
        button.upcast()
    }
}
