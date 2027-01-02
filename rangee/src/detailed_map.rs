//! The detailed map of the world: a file the user may download, drawn in
//! place of the map that comes with rangée.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib;
use gtk::prelude::*;

use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::music_window::IDENTITY;

/// What the website tells of the map.
pub const ADDRESS: &str = "https://rangee.benjaminbellamy.fr/map/map.json";

/// Where the map is kept, when it was downloaded.
pub fn file() -> PathBuf {
    glib::user_data_dir()
        .join("rangee")
        .join("map")
        .join("world.map")
}

/// The button of the settings: it downloads the map, or deletes it.
pub struct Choice {
    pub button: gtk::Button,
    downloading: Cell<bool>,
}

impl Choice {
    pub fn new(sender: &Sender<Message>) -> Choice {
        let button = gtk::Button::new();
        let sender = sender.clone();
        button.connect_clicked(move |_| {
            let asked = match file().is_file() {
                true => Message::DeleteDetailedMap,
                false => Message::DownloadDetailedMap,
            };
            post(&sender, asked);
        });
        let choice = Choice {
            button,
            downloading: Cell::new(false),
        };
        choice.show();
        choice
    }

    /// While it is downloading, neither can be asked.
    pub fn set_downloading(&self, downloading: bool) {
        self.downloading.set(downloading);
        self.show();
    }

    pub fn show(&self) {
        let (icon, words, why) = match file().is_file() {
            true => (
                "user-trash-symbolic",
                tr("Delete the detailed map"),
                tr(
                    "To make room on your computer. The rough map stays, and you can download the detailed one again",
                ),
            ),
            false => (
                "folder-download-symbolic",
                tr("Download the detailed map"),
                tr(
                    "To see more towns and roads around your photos, without the internet. It is of no use if your photos have no position",
                ),
            ),
        };
        dress_in_full(&self.button, icon, &words);
        self.button.set_tooltip_text(Some(&why));
        self.button.set_sensitive(!self.downloading.get());
    }
}

/// Downloads the map, as a task.
pub fn spawn_download(
    sender: Sender<Message>,
    task: u64,
    address: String,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut on_bytes = |came: u64, size: u64| {
            let progress = Message::Progress {
                task,
                fraction: (came as f64 / size.max(1) as f64).min(1.0),
                text: format!("{} / {}", glib::format_size(came), glib::format_size(size)),
            };
            post(&sender, progress);
        };
        let to = file();
        let got = rangee_core::detailed_map::fetch(&address, IDENTITY, &to, &cancel, &mut on_bytes);
        let (summary, failed) = match got {
            Ok(true) => (tr("The detailed map is there."), false),
            Ok(false) => (tr("Download stopped. The rough map stays."), false),
            Err(error) => (
                format!("{} {error}", tr("The detailed map did not come:")),
                true,
            ),
        };
        post(&sender, Message::DetailedMapDownloaded);
        crate::tasks::finish(&sender, task, summary, failed);
    });
}
