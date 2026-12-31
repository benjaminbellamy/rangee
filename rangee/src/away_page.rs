//! The page of an album the active drive does not hold: its pictures, where
//! it is, how safe it is, and how to open it.

use std::io;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib::format_size;
use rangee_core::album_memory::{AlbumAway, Holder};
use rangee_core::disk::DiskKind;

use crate::albums_away::{holder_name, last_seen};
use crate::albums_page::days_told;
use crate::message::Message;
use crate::online_backup::called;
use crate::settings::Storage;
use crate::window::{away_hint, cover, drive_icon, drive_title, labelled_button, left_label};
use crate::{kept, safety};

const MARGIN: i32 = 24;
/// The size of each of the pictures.
const PICTURE: (i32, i32) = (220, 150);
/// How wide the text may be.
const WIDTH: i32 = 960;

pub struct AwayPage {
    pub root: gtk::ScrolledWindow,
    sender: Sender<Message>,
    holder: adw::Clamp,
}

impl AwayPage {
    pub fn new(sender: &Sender<Message>) -> AwayPage {
        let holder = adw::Clamp::new();
        holder.set_maximum_size(WIDTH);
        holder.set_margin_top(MARGIN);
        holder.set_margin_bottom(MARGIN);
        holder.set_margin_start(MARGIN);
        holder.set_margin_end(MARGIN);
        let root = gtk::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk::PolicyType::Never);
        root.set_vexpand(true);
        root.set_child(Some(&holder));
        AwayPage {
            root,
            sender: sender.clone(),
            holder,
        }
    }

    /// Shows the album called `name`, or that it is `away` no longer.
    /// `shares` is the list of where its photos are shared, if any is.
    pub fn show(
        &self,
        name: &str,
        away: Option<&AlbumAway>,
        shares: Option<gtk::Box>,
        storages: &[Storage],
    ) {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.append(&left_label(name, Some("title-1")));
        self.holder.set_child(Some(&page));
        let Some(away) = away else {
            page.append(&left_label(
                &tr("rangée does not remember this album on another drive any more."),
                Some("dim-label"),
            ));
            return;
        };
        page.append(&left_label(
            &tr("This album is not on the drive you use now."),
            Some("dim-label"),
        ));
        page.append(&self.pictures(away));
        page.append(&about(away));
        if let Some(shares) = shares {
            page.append(&heading(&tr("Shared")));
            page.append(&shares);
        }
        page.append(&heading(&tr("Drives that hold it")));
        for holder in &away.holders {
            page.append(&self.drive(holder));
        }
        let backups = storages.iter().filter(|storage| {
            let name = storage.name();
            away.online.contains(&name)
        });
        let mut backups: Vec<gtk::Box> = backups.map(|storage| self.backup(storage)).collect();
        let is_set_up = |name: &String| storages.iter().any(|storage| storage.name() == *name);
        for name in away.online.iter().filter(|name| !is_set_up(name)) {
            let words = [
                tr("All the photos of this album are there."),
                tr(
                    "This backup is not set up on your computer: add its account in Settings to restore from it.",
                ),
            ];
            backups.push(place(drive_icon(DiskKind::Online), name, &words, None));
        }
        if !backups.is_empty() {
            page.append(&heading(&tr("Online backups that hold it")));
            backups.iter().for_each(|backup| page.append(backup));
        }
        page.append(&heading(&safety::title()));
        page.append(&safety::lines(away.safety));
    }

    fn pictures(&self, away: &AlbumAway) -> adw::WrapBox {
        let pictures = adw::WrapBox::new();
        pictures.set_child_spacing(8);
        pictures.set_line_spacing(8);
        let kept: io::Result<Vec<_>> = kept::album_pictures(&kept::pictures_folder(), away);
        // Why one cannot be shown was told in the Log when it was kept.
        for texture in (kept.unwrap_or_default().iter()).filter_map(|one| cover(one).ok()) {
            let picture = gtk::Picture::for_paintable(&texture);
            picture.set_content_fit(gtk::ContentFit::Cover);
            picture.set_can_shrink(true);
            picture.set_size_request(PICTURE.0, PICTURE.1);
            picture.add_css_class("home-tile");
            picture.set_overflow(gtk::Overflow::Hidden);
            pictures.append(&picture);
        }
        pictures
    }

    /// A drive that holds the album, with what opens it there.
    fn drive(&self, holder: &Holder) -> gtk::Box {
        let state = if holder.connected {
            tr("Connected")
        } else {
            capital(&last_seen(holder.read_at))
        };
        let mut words = vec![format!("{}, {state}", drive_title(holder.kind))];
        let (root, album) = (holder.root.clone(), holder.album.clone());
        let button = if holder.connected {
            words.push(tr(
                "The photos you import after switching go to this drive.",
            ));
            Some(labelled_button(
                &self.sender,
                "rangee-choose-drive-symbolic",
                tr("Switch to this drive and open"),
                tr("Make it the active working drive, where imports go, and open this album there"),
                move || Message::OpenAlbumOn {
                    root: root.clone(),
                    album: album.clone(),
                },
            ))
        } else {
            words.push(away_hint(holder.kind));
            (holder.kind == DiskKind::Network).then(|| {
                labelled_button(
                    &self.sender,
                    "network-server-symbolic",
                    tr("Connect"),
                    tr("Connect to this network folder"),
                    move || Message::ConnectDrive(root.clone()),
                )
            })
        };
        let line = place(
            drive_icon(holder.kind),
            &holder_name(holder),
            &words,
            button,
        );
        line.set_tooltip_text(Some(&holder.root.display().to_string()));
        line
    }

    fn backup(&self, storage: &Storage) -> gtk::Box {
        let id = storage.id;
        let restore = labelled_button(
            &self.sender,
            "document-save-symbolic",
            tr("Restore…"),
            tr("Bring back photos from this storage to an empty folder"),
            move || Message::Restore(id),
        );
        let words = [tr("All the photos of this album are there.")];
        place(
            drive_icon(DiskKind::Online),
            &called(storage),
            &words,
            Some(restore),
        )
    }
}

fn heading(text: &str) -> gtk::Label {
    let heading = left_label(text, Some("title-4"));
    heading.set_margin_top(12);
    heading
}

/// With a capital, for what comes on its own.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The number of photos, their days and their weight, a line for each.
fn about(away: &AlbumAway) -> gtk::Box {
    let photos = away.album.photos.len();
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
    for line in [
        ngettext("{} photo", "{} photos", photos as u32).replace("{}", &photos.to_string()),
        days_told(away.album.days()),
        format_size(away.album.bytes).to_string(),
    ] {
        lines.append(&left_label(&line, None));
    }
    lines
}

/// A place that holds the album: its name, a fact per line, and what can be
/// done with it.
fn place(icon: &str, name: &str, words: &[String], button: Option<gtk::Button>) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.add_css_class("card");
    line.add_css_class("away-place");
    let icon = gtk::Image::from_icon_name(icon);
    icon.set_pixel_size(32);
    line.append(&icon);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
    column.set_hexpand(true);
    column.append(&left_label(name, Some("heading")));
    for word in words {
        column.append(&left_label(word, Some("dim-label")));
    }
    line.append(&column);
    if let Some(button) = button {
        button.set_valign(gtk::Align::Center);
        line.append(&button);
    }
    line
}
