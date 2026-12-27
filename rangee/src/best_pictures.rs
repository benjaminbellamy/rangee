//! The very small pictures at the end of the right panel: the best photos
//! of the page, as many as there is room for.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::message::{Message, post};

/// About how large a picture is, and the room between two, in pixels.
const WIDTH: i32 = 64;
const HEIGHT: i32 = 48;
const GAP: i32 = 3;
/// The rows there are however little room is left: the panel then scrolls.
const LEAST_ROWS: i32 = 2;

/// A photo that may be shown: its place in the page, its folder from the
/// root of the drive, and its stem.
pub struct BestPhoto {
    pub index: u32,
    pub album: String,
    pub stem: String,
}

/// How many of these fit side by side in `room`, one at least, and how
/// large each then is for them to fill it.
fn fitting(room: i32, size: i32) -> (i32, i32) {
    let count = ((room + GAP) / (size + GAP)).max(1);
    (count, (room + GAP) / count - GAP)
}

/// The small picture of a photo of the folder at `folder`, if it has one.
pub fn small_texture(folder: &Path, stem: &str) -> Result<Option<gdk::Texture>, String> {
    let jpeg = rangee_core::thumbs::ThumbStore::open_or_create(folder)
        .and_then(|store| store.get(stem))
        .map_err(|error| error.to_string())?;
    match jpeg {
        Some(jpeg) if !jpeg.is_empty() => gdk::Texture::from_bytes(&glib::Bytes::from_owned(jpeg))
            .map(Some)
            .map_err(|error| format!("{stem}: {error}")),
        _ => Ok(None),
    }
}

struct Pictures {
    root: PathBuf,
    sender: Sender<Message>,
    table: gtk::Grid,
    /// The photos with no button yet, the best first.
    left: std::vec::IntoIter<BestPhoto>,
    /// The buttons made so far: those that no longer fit are kept for when
    /// there is room again.
    made: Vec<gtk::Button>,
}

impl Pictures {
    /// Puts in the room as many pictures as fill it.
    fn fill(&mut self, width: i32, height: i32) {
        let (columns, wide) = fitting(width, WIDTH);
        let (rows, high) = fitting(height, HEIGHT);
        let count = (columns * rows) as usize;
        let mut wanted = Vec::new();
        while self.made.len() < count
            && let Some(photo) = self.left.next()
        {
            let (button, picture) = self.button(&photo);
            self.made.push(button);
            wanted.push((photo, picture.downgrade()));
        }
        while let Some(shown) = self.table.first_child() {
            self.table.remove(&shown);
        }
        for (place, button) in (0..).zip(self.made.iter().take(count)) {
            button.set_size_request(wide, high);
            self.table
                .attach(button, place % columns, place / columns, 1, 1);
        }
        self.read(wanted);
    }

    fn button(&self, photo: &BestPhoto) -> (gtk::Button, gtk::Picture) {
        let picture = gtk::Picture::new();
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_can_shrink(true);
        let button = gtk::Button::new();
        button.set_child(Some(&picture));
        button.add_css_class("flat");
        button.add_css_class("best-photo");
        button.set_overflow(gtk::Overflow::Hidden);
        button.set_tooltip_text(Some(&format!("{}\n{}", photo.stem, tr("Go to this photo"))));
        let (sender, index) = (self.sender.clone(), photo.index);
        button.connect_clicked(move |_| {
            post(&sender, Message::GoToPhoto(index));
        });
        (button, picture)
    }

    /// Reads and decodes pictures away from the main loop, one after the
    /// other. A panel filled anew meanwhile has dropped them.
    fn read(&self, wanted: Vec<(BestPhoto, glib::WeakRef<gtk::Picture>)>) {
        let (root, sender) = (self.root.clone(), self.sender.clone());
        glib::spawn_future_local(async move {
            for (BestPhoto { album, stem, .. }, picture) in wanted {
                if picture.upgrade().is_none() {
                    return;
                }
                let folder = root.join(album);
                let read = gio::spawn_blocking(move || small_texture(&folder, &stem)).await;
                let error = match (read, picture.upgrade()) {
                    (_, None) => return,
                    (Ok(Ok(texture)), Some(picture)) => {
                        picture.set_paintable(texture.as_ref());
                        continue;
                    }
                    (Ok(Err(error)), _) => error,
                    (Err(_), _) => tr("its small picture was not decoded"),
                };
                post(&sender, Message::Log(error));
            }
        });
    }
}

/// The room left at the end of the panel, filled with the pictures of
/// `photos`, the best first, for as long as there are some.
pub fn best_pictures(
    root: PathBuf,
    sender: Sender<Message>,
    photos: Vec<BestPhoto>,
) -> gtk::Overlay {
    let table = gtk::Grid::new();
    table.set_column_spacing(GAP as u32);
    table.set_row_spacing(GAP as u32);
    table.set_halign(gtk::Align::Start);
    table.set_valign(gtk::Align::Start);
    // It takes the room whatever the pictures ask for, and tells its size.
    let room = gtk::DrawingArea::new();
    room.set_vexpand(true);
    room.set_content_height(LEAST_ROWS * (HEIGHT + GAP) - GAP);
    let holder = gtk::Overlay::new();
    holder.set_child(Some(&room));
    holder.add_overlay(&table);
    let pictures = Rc::new(RefCell::new(Pictures {
        root,
        sender,
        table,
        left: photos.into_iter(),
        made: Vec::new(),
    }));
    room.connect_resize(move |_, width, height| {
        // Not while sizes are being given out: once that is done.
        let pictures = pictures.clone();
        glib::idle_add_local_once(move || pictures.borrow_mut().fill(width, height));
    });
    holder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fill_the_room_there_is() {
        // Three of 48 and two gaps of 3 are 150 high.
        assert_eq!(fitting(150, 48), (3, 48));
        assert_eq!(fitting(180, 48), (3, 58));
        assert_eq!(fitting(201, 48), (4, 48));
        // However small it is, there is one.
        assert_eq!(fitting(20, 48), (1, 20));
    }
}
