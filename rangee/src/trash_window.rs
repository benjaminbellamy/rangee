//! The window of the trash of an album: the photos moved there, which can
//! be put back, and the button that deletes them for good.

use std::cell::RefCell;
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use gtk::{gdk, glib};
use rangee_core::albums::TrashedPhoto;
use rangee_core::drives::{Folder, PhotoKey};
use rangee_core::library_db::AlbumTarget;

use crate::message::{Message, post};
use crate::window::close_on_escape;

/// How wide the small picture of a photo is shown in the list.
const PICTURE_WIDTH: i32 = 120;

/// A photo in the trash, as the window lists it.
pub struct TrashEntry {
    /// The folder whose trash it is in, as its drive and its path there.
    pub folder: Folder,
    pub photo: TrashedPhoto,
    /// Its small picture, as a JPEG, when it has one.
    pub picture: Option<Vec<u8>>,
}

pub struct TrashWindow {
    /// The folders whose trash is shown: an album over several days is one
    /// folder per day, each with its own trash.
    pub folders: Vec<AlbumTarget>,
    window: gtk::Window,
    list: gtk::ListBox,
    restore: gtk::Button,
    empty: gtk::Button,
    summary: gtk::Label,
    /// The photos listed, in the order of the lines.
    entries: RefCell<Vec<TrashEntry>>,
    /// Shows a UTC timestamp as the local date and time.
    local_time: fn(&str) -> Option<String>,
}

/// What the window says of all it lists.
pub fn trash_summary(photos: usize, size: &str) -> String {
    if photos == 0 {
        return tr("The trash is empty.");
    }
    format!(
        "{photos} {} — {size}",
        ngettext("photo in the trash", "photos in the trash", photos as u32)
    )
}

impl TrashWindow {
    pub fn open(
        parent: &impl IsA<gtk::Window>,
        sender: &Sender<Message>,
        title: &str,
        folders: Vec<AlbumTarget>,
        local_time: fn(&str) -> Option<String>,
    ) -> Rc<TrashWindow> {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Multiple);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_child(Some(&list));
        scroller.set_vexpand(true);
        let summary = gtk::Label::new(None);
        summary.set_xalign(0.0);
        summary.add_css_class("dim-label");
        for margin in [
            gtk::Label::set_margin_top,
            gtk::Label::set_margin_bottom,
            gtk::Label::set_margin_start,
            gtk::Label::set_margin_end,
        ] {
            margin(&summary, 12);
        }
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&summary);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&scroller);

        let restore = gtk::Button::with_label(&tr("Restore"));
        restore.set_tooltip_text(Some(&tr(
            "Put the selected photos back where they were in the album",
        )));
        restore.add_css_class("suggested-action");
        let empty = gtk::Button::with_label(&tr("Empty the trash…"));
        empty.set_tooltip_text(Some(&tr(
            "Delete for good every photo listed here: they cannot be taken back afterwards",
        )));
        empty.add_css_class("destructive-action");
        let header = gtk::HeaderBar::new();
        header.pack_start(&restore);
        header.pack_end(&empty);

        let window = gtk::Window::builder()
            .transient_for(parent)
            .title(format!("{} — {title}", tr("Trash")))
            .default_width(640)
            .default_height(720)
            .child(&body)
            .build();
        window.set_titlebar(Some(&header));
        close_on_escape(&window);

        let trash = Rc::new(TrashWindow {
            folders,
            window,
            list,
            restore,
            empty,
            summary,
            entries: RefCell::default(),
            local_time,
        });
        let shown = Rc::downgrade(&trash);
        trash.list.connect_selected_rows_changed(move |list| {
            if let Some(trash) = shown.upgrade() {
                trash
                    .restore
                    .set_sensitive(!list.selected_rows().is_empty());
            }
        });
        let (shown, restored) = (Rc::downgrade(&trash), sender.clone());
        trash.restore.connect_clicked(move |_| {
            let Some(trash) = shown.upgrade() else {
                return;
            };
            let entries = trash.entries.borrow();
            let photos: Vec<PhotoKey> = trash
                .list
                .selected_rows()
                .iter()
                .filter_map(|row| entries.get(row.index() as usize))
                .map(|entry| (entry.folder.clone(), entry.photo.stem.clone()))
                .collect();
            post(&restored, Message::RestoreTrashed(photos));
        });
        let emptied = sender.clone();
        trash
            .empty
            .connect_clicked(move |_| post(&emptied, Message::EmptyTrash));
        trash.window.present();
        trash
    }

    pub fn close(&self) {
        self.window.close();
    }

    /// The window itself, for what is asked over it.
    pub fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// How many photos are listed, and the size of their files.
    pub fn held(&self) -> (usize, u64) {
        let entries = self.entries.borrow();
        (
            entries.len(),
            entries.iter().map(|entry| entry.photo.size).sum(),
        )
    }

    /// Lists the photos now in the trash.
    pub fn fill(&self, entries: Vec<TrashEntry>) {
        self.list.remove_all();
        let several_folders = self.folders.len() > 1;
        for entry in &entries {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.set_margin_top(6);
            line.set_margin_bottom(6);
            line.set_margin_start(12);
            line.set_margin_end(12);
            let picture = gtk::Picture::new();
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.set_can_shrink(true);
            // The picture lies over a frame of fixed size: left to itself
            // it would take the room of its full size.
            let room = gtk::Box::new(gtk::Orientation::Vertical, 0);
            room.set_size_request(PICTURE_WIDTH, PICTURE_WIDTH * 2 / 3);
            let frame = gtk::Overlay::new();
            frame.set_child(Some(&room));
            frame.add_overlay(&picture);
            frame.set_valign(gtk::Align::Center);
            // A photo without a picture, or whose picture cannot be read,
            // keeps an empty frame: the trash is still listed whole.
            if let Some(jpeg) = entry.picture.as_ref().filter(|jpeg| !jpeg.is_empty())
                && let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from(jpeg))
            {
                picture.set_paintable(Some(&texture));
            }
            line.append(&frame);
            let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
            words.set_valign(gtk::Align::Center);
            let label = |text: &str, class: Option<&str>| {
                let label = gtk::Label::new(Some(text));
                label.set_xalign(0.0);
                if let Some(class) = class {
                    label.add_css_class(class);
                }
                label
            };
            words.append(&label(&entry.photo.files.join(", "), Some("heading")));
            words.append(&label(
                &format!(
                    "{} — {}",
                    entry.photo.taken_at.replace('T', " "),
                    glib::format_size(entry.photo.size)
                ),
                None,
            ));
            let since = (self.local_time)(&entry.photo.trashed_at)
                .unwrap_or_else(|| entry.photo.trashed_at.clone());
            words.append(&label(
                &format!("{} {since}", tr("In the trash since")),
                Some("dim-label"),
            ));
            if several_folders {
                words.append(&label(&entry.folder, Some("dim-label")));
            }
            line.append(&words);
            self.list.append(&line);
        }
        let size: u64 = entries.iter().map(|entry| entry.photo.size).sum();
        self.summary
            .set_text(&trash_summary(entries.len(), &glib::format_size(size)));
        self.empty.set_sensitive(!entries.is_empty());
        self.restore.set_sensitive(false);
        self.entries.replace(entries);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_says_how_much_the_trash_holds() {
        assert_eq!(trash_summary(0, "0 bytes"), "The trash is empty.");
        assert_eq!(trash_summary(1, "24 MB"), "1 photo in the trash — 24 MB");
        assert_eq!(trash_summary(3, "80 MB"), "3 photos in the trash — 80 MB");
    }
}
