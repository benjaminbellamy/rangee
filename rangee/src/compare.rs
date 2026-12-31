//! Photos shown side by side to choose among them: each in a room of the
//! same size, enlarged and moved together unless told otherwise. One of
//! them is the chosen one, which the keys act on. The wheel, the keys +
//! and - and the buttons above enlarge; dragging moves.

use rangee_core::drives::PhotoKey;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::gdk;
use gtk::prelude::*;

use crate::message::{Message, post};
use crate::zoom::Zoom;

/// How many photos are compared at least and at most.
pub const FEWEST: usize = 2;
pub const MOST: usize = 16;
/// Up to this many photos are shown with every pixel they have; more are
/// shown at `REDUCED_EDGE` pixels on their longer side, or they would take
/// gigabytes of memory.
const FULL_SIZE_UP_TO: usize = 4;
const REDUCED_EDGE: i32 = 3200;

/// How many rooms across for `count` photos: as many rows as columns, or
/// one row less.
pub fn columns(count: usize) -> usize {
    (1..).find(|across| across * across >= count).unwrap_or(1)
}

/// The longer side photos are decoded to when `count` are compared; `None`
/// for all they have.
pub fn edge_for(count: usize) -> Option<i32> {
    (count > FULL_SIZE_UP_TO).then_some(REDUCED_EDGE)
}

/// A photo to compare.
pub struct Compared {
    /// The relative path of its album and its lowercase stem.
    pub key: PhotoKey,
    pub name: String,
    /// The file to show.
    pub path: PathBuf,
    /// Its small picture, shown until the file is decoded.
    pub small: Option<gdk::Texture>,
}

/// One photo of the view.
pub struct Pane {
    pub key: PhotoKey,
    path: PathBuf,
    frame: gtk::Overlay,
    picture: gtk::Picture,
    /// Its stars, written by the window as in the grid.
    pub stars: gtk::Box,
    /// Shown on a photo marked to be moved to the trash.
    pub trash: gtk::Image,
    zoom: Rc<Zoom>,
}

/// Shows a button only while the pointer is on the photo it lies over.
pub fn show_under_pointer(photo: &gtk::Overlay, button: &gtk::Button) {
    let pointer = gtk::EventControllerMotion::new();
    pointer
        .bind_property("contains-pointer", button, "visible")
        .sync_create()
        .build();
    photo.add_controller(pointer);
}

/// The place `step` away from `place` among `count`, if there is one.
fn beside(place: usize, step: i32, count: usize) -> Option<usize> {
    place
        .checked_add_signed(step as isize)
        .filter(|place| *place < count)
}

pub struct Compare {
    /// The whole view: this goes in the window.
    pub root: gtk::Box,
    rooms: gtk::Grid,
    panes: Rc<RefCell<Vec<Pane>>>,
    chosen: Rc<Cell<usize>>,
    together: Rc<Cell<bool>>,
    sender: Sender<Message>,
}

impl Compare {
    pub fn new(sender: &Sender<Message>, close_label: &str, together_label: &str) -> Rc<Compare> {
        let together = Rc::new(Cell::new(true));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        for margin in [
            gtk::Box::set_margin_top,
            gtk::Box::set_margin_bottom,
            gtk::Box::set_margin_start,
            gtk::Box::set_margin_end,
        ] {
            margin(&bar, 8);
        }
        let lock = gtk::ToggleButton::with_label(together_label);
        lock.set_active(true);
        lock.set_tooltip_text(Some(&tr(
            "While pressed, every photo is enlarged and moved along with the one you act on",
        )));
        let flag = together.clone();
        lock.connect_toggled(move |button| flag.set(button.is_active()));
        bar.append(&lock);
        let panes: Rc<RefCell<Vec<Pane>>> = Rc::default();
        let chosen: Rc<Cell<usize>> = Rc::default();
        // Its icon, what it says, what it does to the chosen photo.
        type ZoomButton = (&'static str, String, fn(&Zoom));
        let buttons: [ZoomButton; 3] = [
            ("zoom-out-symbolic", tr("Smaller (-)"), |zoom| {
                zoom.step(false)
            }),
            ("zoom-in-symbolic", tr("Larger (+, or the wheel)"), |zoom| {
                zoom.step(true)
            }),
            (
                "zoom-fit-best-symbolic",
                tr("Whole photos again (*)"),
                Zoom::fit,
            ),
        ];
        for (icon, tooltip, act) in buttons {
            let button = gtk::Button::from_icon_name(icon);
            button.set_tooltip_text(Some(&tooltip));
            let (panes, chosen) = (panes.clone(), chosen.clone());
            button.connect_clicked(move |_| {
                if let Some(pane) = panes.borrow().get(chosen.get()) {
                    act(&pane.zoom);
                }
            });
            bar.append(&button);
        }
        let spring = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spring.set_hexpand(true);
        bar.append(&spring);
        let close = gtk::Button::with_label(close_label);
        close.set_tooltip_text(Some(&tr(
            "Leave the comparison and show the list of photos again",
        )));
        let closed = sender.clone();
        close.connect_clicked(move |_| crate::message::post(&closed, Message::CloseCompare));
        bar.append(&close);

        let rooms = gtk::Grid::new();
        rooms.set_row_homogeneous(true);
        rooms.set_column_homogeneous(true);
        rooms.set_row_spacing(2);
        rooms.set_column_spacing(2);
        rooms.set_hexpand(true);
        rooms.set_vexpand(true);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_focusable(true);
        root.append(&bar);
        root.append(&rooms);
        Rc::new(Compare {
            root,
            rooms,
            panes,
            chosen,
            together,
            sender: sender.clone(),
        })
    }

    /// Shows these photos, the first being the chosen one.
    pub fn show(&self, photos: Vec<Compared>) {
        self.clear();
        let across = columns(photos.len());
        let mut zooms = Vec::new();
        let mut panes = Vec::new();
        for (index, photo) in photos.into_iter().enumerate() {
            let picture = gtk::Picture::new();
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.set_paintable(photo.small.as_ref());
            let zoom = Zoom::new(&picture);
            zoom.move_by_dragging();
            zoom.enlarge_with_the_wheel_alone();
            let frame = gtk::Overlay::new();
            frame.add_css_class("compare-pane");
            frame.set_child(Some(&zoom.scroller));
            let badge = |text: &str, halign| {
                let label = gtk::Label::new(Some(text));
                label.add_css_class("badge");
                label.set_halign(halign);
                label.set_valign(gtk::Align::End);
                label.set_can_target(false);
                label
            };
            frame.add_overlay(&badge(&photo.name, gtk::Align::Start));
            let (asked, (album, _), name) =
                (self.sender.clone(), photo.key.clone(), photo.name.clone());
            let (rated, album_of, name_of) = (asked.clone(), album.clone(), name.clone());
            let stars = crate::rating::badge(
                move || post(&asked, Message::ProcessPhoto(album.clone(), name.clone())),
                move |stars| {
                    let (album, name) = (album_of.clone(), name_of.clone());
                    post(&rated, Message::RatePhoto(album, name, stars));
                },
            );
            stars.set_halign(gtk::Align::Center);
            stars.set_valign(gtk::Align::End);
            frame.add_overlay(&stars);
            let trash = gtk::Image::from_icon_name("user-trash-symbolic");
            trash.add_css_class("badge");
            trash.set_halign(gtk::Align::End);
            trash.set_valign(gtk::Align::End);
            trash.set_can_target(false);
            trash.set_visible(false);
            frame.add_overlay(&trash);
            let whole_screen = gtk::Button::from_icon_name("view-fullscreen-symbolic");
            whole_screen.add_css_class("osd");
            whole_screen.add_css_class("circular");
            whole_screen.set_tooltip_text(Some(&tr("This photo on the full screen")));
            whole_screen.set_halign(gtk::Align::End);
            whole_screen.set_valign(gtk::Align::Start);
            whole_screen.set_margin_top(12);
            whole_screen.set_margin_end(12);
            let alone = self.sender.clone();
            whole_screen.connect_clicked(move |_| post(&alone, Message::CompareAlone(index)));
            frame.add_overlay(&whole_screen);
            show_under_pointer(&frame, &whole_screen);
            // A click chooses the photo; it is left to the dragging too.
            let click = gtk::GestureClick::new();
            let chosen = self.sender.clone();
            click.connect_released(move |_, _, _, _| {
                crate::message::post(&chosen, Message::CompareChoose(index));
            });
            frame.add_controller(click);
            self.rooms.attach(
                &frame,
                (index % across) as i32,
                (index / across) as i32,
                1,
                1,
            );
            zooms.push(zoom.clone());
            panes.push(Pane {
                zoom,
                key: photo.key,
                path: photo.path,
                frame,
                picture,
                stars,
                trash,
            });
        }
        Zoom::link(&zooms, &self.together);
        self.panes.replace(panes);
        self.choose(0);
        self.root.grab_focus();
    }

    /// Gives a photo its decoded picture, if it is still shown.
    pub fn set_picture(&self, path: &std::path::Path, photo: &gdk::Texture) {
        for pane in self.panes.borrow().iter().filter(|pane| pane.path == path) {
            pane.picture.set_paintable(Some(photo));
        }
    }

    /// Makes a photo the chosen one, which shows by its frame.
    pub fn choose(&self, index: usize) {
        self.chosen.set(index);
        for (place, pane) in self.panes.borrow().iter().enumerate() {
            if place == index {
                pane.frame.add_css_class("chosen");
            } else {
                pane.frame.remove_css_class("chosen");
            }
        }
    }

    /// Makes the chosen photo larger or smaller, with the others when
    /// they go together.
    pub fn step(&self, larger: bool) {
        if let Some(pane) = self.panes.borrow().get(self.chosen.get()) {
            pane.zoom.step(larger);
        }
    }

    /// Shows the chosen photo whole again, with the others when they go
    /// together.
    pub fn fit(&self) {
        if let Some(pane) = self.panes.borrow().get(self.chosen.get()) {
            pane.zoom.fit();
        }
    }

    /// The chosen photo; `None` when nothing is compared.
    pub fn chosen_key(&self) -> Option<PhotoKey> {
        self.panes
            .borrow()
            .get(self.chosen.get())
            .map(|pane| pane.key.clone())
    }

    /// The place of the photo so many steps from the chosen one; `None`
    /// past the first and the last.
    pub fn beside_chosen(&self, step: i32) -> Option<usize> {
        beside(self.chosen.get(), step, self.panes.borrow().len())
    }

    /// Calls `each` with every photo shown.
    pub fn for_each_pane(&self, mut each: impl FnMut(&Pane)) {
        for pane in self.panes.borrow().iter() {
            each(pane);
        }
    }

    /// The photos compared, in the order they are shown.
    pub fn keys(&self) -> Vec<PhotoKey> {
        self.panes
            .borrow()
            .iter()
            .map(|pane| pane.key.clone())
            .collect()
    }

    /// Lets go of the photos: decoded, they are large.
    pub fn clear(&self) {
        for pane in self.panes.take() {
            self.rooms.remove(&pane.frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_are_laid_out_in_as_many_rows_as_columns_or_one_less() {
        let across: Vec<usize> = (1..=16).map(columns).collect();
        assert_eq!(across, [1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4]);
    }

    #[test]
    fn going_from_photo_to_photo_stops_at_the_first_and_the_last() {
        assert_eq!(beside(0, 1, 3), Some(1));
        assert_eq!(beside(2, -1, 3), Some(1));
        assert_eq!(beside(0, -1, 3), None);
        assert_eq!(beside(2, 1, 3), None);
    }

    #[test]
    fn only_a_few_photos_are_shown_with_all_their_pixels() {
        assert_eq!(edge_for(2), None);
        assert_eq!(edge_for(4), None);
        assert_eq!(edge_for(5), Some(3200));
        assert_eq!(edge_for(16), Some(3200));
    }
}
