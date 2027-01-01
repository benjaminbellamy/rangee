//! The page that shows the faces of a person, or of a group of faces
//! nobody named yet, and lets the user say whose they are.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use rangee_core::drives::{FaceKey, Folder};
use rangee_core::library_db::{FaceSet, ListedFace};

use crate::message::{Message, post};
use crate::place::Place;

/// The side of the picture of a face on the page, in pixels.
const SIDE: i32 = 120;

pub struct FacesPage {
    pub root: gtk::Box,
    title: gtk::Label,
    name: gtk::Entry,
    photos: gtk::Button,
    confirm: gtk::Button,
    refuse: gtk::Button,
    set_aside: gtk::Button,
    take_back: gtk::Button,
    /// The list of the faces shown. Each showing has a new one: GTK's list
    /// goes on pointing at faces taken out of it (its keyboard place, a
    /// selection being dragged), and crashes when it next uses them.
    faces: RefCell<gtk::FlowBox>,
    scroller: gtk::ScrolledWindow,
    /// The faces shown, in the order of the page.
    shown: RefCell<Vec<ListedFace<Folder>>>,
    pictures: RefCell<HashMap<FaceKey, gtk::Picture>>,
    /// The tick of each face, in the order of the page.
    ticks: Rc<RefCell<Vec<gtk::CheckButton>>>,
    /// What can be done with faces, opened by a right click.
    menu: gtk::PopoverMenu,
    /// Which face the menu was opened on.
    clicked: Rc<Cell<Option<usize>>>,
}

/// The list of faces a tile is in and the place it has there, for the tile
/// or something on it.
fn place_of(on_tile: &impl IsA<gtk::Widget>) -> Option<(gtk::FlowBox, gtk::FlowBoxChild)> {
    let child: gtk::FlowBoxChild = on_tile
        .ancestor(gtk::FlowBoxChild::static_type())
        .and_downcast()?;
    Some((child.parent().and_downcast()?, child))
}

/// An empty list of faces in `scroller`, whose ticks follow its selection.
fn new_list(
    scroller: &gtk::ScrolledWindow,
    ticks: &Rc<RefCell<Vec<gtk::CheckButton>>>,
) -> gtk::FlowBox {
    let faces = gtk::FlowBox::new();
    faces.set_selection_mode(gtk::SelectionMode::Multiple);
    faces.set_valign(gtk::Align::Start);
    faces.set_homogeneous(true);
    faces.set_max_children_per_line(40);
    faces.set_row_spacing(4);
    faces.set_column_spacing(4);
    faces.set_margin_start(12);
    faces.set_margin_end(12);
    // Moving with the keyboard scrolls the page with these.
    faces.set_hadjustment(&scroller.hadjustment());
    faces.set_vadjustment(&scroller.vadjustment());
    // The tick of a face follows the selection, however it was made.
    let followed = ticks.clone();
    faces.connect_selected_children_changed(move |faces| {
        for (index, tick) in followed.borrow().iter().enumerate() {
            let selected = faces
                .child_at_index(index as i32)
                .is_some_and(|child| child.is_selected());
            tick.set_active(selected);
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |keys, key, _, _| {
        let list = keys.widget().and_downcast::<gtk::FlowBox>();
        match list {
            Some(list) if key == gdk::Key::Escape => {
                list.unselect_all();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    faces.add_controller(keys);
    select_by_dragging(&faces);
    scroller.set_child(Some(&faces));
    faces
}

/// Where a drag over faces started: the face, and those selected before it.
type DragStart = Option<(i32, Vec<i32>)>;

/// Selects the faces from the one where a drag starts to the one it is over,
/// with those selected before when Ctrl or Shift is held.
///
/// In place of what GTK does: it draws a stepped line around the faces dragged
/// over, and cairo 1.18 crashes when the page is then drawn again only where
/// that line has an empty corner.
fn select_by_dragging(faces: &gtk::FlowBox) {
    let controllers = faces.observe_controllers();
    for controller in controllers.iter::<glib::Object>().flatten() {
        if let Some(of_gtk) = controller.downcast_ref::<gtk::GestureDrag>() {
            of_gtk.set_propagation_phase(gtk::PropagationPhase::None);
        }
    }
    let drag = gtk::GestureDrag::new();
    drag.set_button(gdk::BUTTON_PRIMARY);
    let start: Rc<RefCell<DragStart>> = Rc::default();
    let dragging = Rc::new(Cell::new(false));
    let (begun, still) = (start.clone(), dragging.clone());
    drag.connect_drag_begin(move |drag, x, y| {
        still.set(false);
        let list = drag.widget().and_downcast::<gtk::FlowBox>();
        *begun.borrow_mut() = list.and_then(|list| {
            let first = list.child_at_pos(x as i32, y as i32)?.index();
            let adds = drag
                .current_event_state()
                .intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK);
            let before = match adds {
                true => list
                    .selected_children()
                    .iter()
                    .map(|face| face.index())
                    .collect(),
                false => Vec::new(),
            };
            Some((first, before))
        });
    });
    drag.connect_drag_update(move |drag, along, down| {
        let Some(list) = drag.widget().and_downcast::<gtk::FlowBox>() else {
            return;
        };
        let (start, Some((x, y))) = (start.borrow(), drag.start_point()) else {
            return;
        };
        let Some((first, before)) = &*start else {
            return;
        };
        let (to_x, to_y) = (x + along, y + down);
        // A click that trembles is a click; a drag that comes back to where
        // it started stays a drag.
        if !dragging.get() {
            if !list.drag_check_threshold(x as i32, y as i32, to_x as i32, to_y as i32) {
                return;
            }
            dragging.set(true);
            drag.set_state(gtk::EventSequenceState::Claimed);
        }
        // Between two faces, the last one dragged over stays the end.
        let Some(last) = list.child_at_pos(to_x as i32, to_y as i32) else {
            return;
        };
        let dragged = (*first).min(last.index())..=(*first).max(last.index());
        for (index, face) in (0..).map_while(|index| Some((index, list.child_at_index(index)?))) {
            let wanted = dragged.contains(&index) || before.contains(&index);
            if wanted != face.is_selected() {
                match wanted {
                    true => list.select_child(&face),
                    false => list.unselect_child(&face),
                }
            }
        }
    });
    faces.add_controller(drag);
}

fn button(
    sender: &Sender<Message>,
    label: String,
    tooltip: String,
    message: impl Fn() -> Message + 'static,
) -> gtk::Button {
    let button = gtk::Button::with_label(&label);
    button.add_css_class("flat");
    button.set_tooltip_text(Some(&tooltip));
    let pressed = sender.clone();
    button.connect_clicked(move |_| post(&pressed, message()));
    button
}

impl FacesPage {
    pub fn new(sender: &Sender<Message>) -> FacesPage {
        let title = gtk::Label::new(None);
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.add_css_class("title-3");
        let name = gtk::Entry::new();
        name.set_placeholder_text(Some(&tr("Name of the person")));
        name.set_tooltip_text(Some(&tr(
            "With a name, you find all the photos of this person at once. Press Enter: the faces shown take that name",
        )));
        name.set_width_chars(24);
        let typed = sender.clone();
        name.connect_activate(move |_| post(&typed, Message::FacesName));
        let give_name = button(
            sender,
            tr("Save name"),
            tr(
                "Give this name to the selected faces, or to all the faces of the page when none is selected",
            ),
            || Message::FacesName,
        );
        let photos = button(
            sender,
            tr("Photos"),
            tr("Show the photos of this person"),
            || Message::FacesPhotos,
        );
        let confirm = button(
            sender,
            tr("Yes, it is"),
            tr("The selected faces marked “?” are this person; all of them when none is selected"),
            || Message::FacesConfirm,
        );
        let refuse = button(
            sender,
            tr("No, it is not"),
            tr("The selected faces are not this person: they will not be proposed again"),
            || Message::FacesRefuse,
        );
        let set_aside = button(
            sender,
            tr("Set aside"),
            tr(
                "The selected faces are not faces, or nobody to name: they are no longer listed among people",
            ),
            || Message::FacesAside(true),
        );
        let take_back = button(
            sender,
            tr("Take back"),
            tr("List the selected faces among people again; all of them when none is selected"),
            || Message::FacesAside(false),
        );
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.set_margin_top(8);
        bar.set_margin_bottom(8);
        bar.set_margin_start(12);
        bar.set_margin_end(12);
        bar.append(&title);
        bar.append(&name);
        bar.append(&give_name);
        bar.append(&photos);
        bar.append(&confirm);
        bar.append(&refuse);
        bar.append(&set_aside);
        bar.append(&take_back);

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_vexpand(true);
        let ticks: Rc<RefCell<Vec<gtk::CheckButton>>> = Rc::default();
        let faces = new_list(&scroller, &ticks);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bar);
        root.append(&scroller);
        let actions = gio::SimpleActionGroup::new();
        let about_faces = |name: &str, message: fn() -> Message| {
            let action = gio::SimpleAction::new(name, None);
            let chosen = sender.clone();
            action.connect_activate(move |_, _| post(&chosen, message()));
            actions.add_action(&action);
        };
        about_faces("confirm", || Message::FacesConfirm);
        about_faces("refuse", || Message::FacesRefuse);
        about_faces("name", || Message::FacesAskName);
        about_faces("aside", || Message::FacesAside(true));
        about_faces("take-back", || Message::FacesAside(false));
        about_faces("photo", || Message::FacesShowPhoto);
        about_faces("mark", || Message::FacesMarkPhotos);
        root.insert_action_group("faces", Some(&actions));
        let menu = gtk::PopoverMenu::from_model(gio::MenuModel::NONE);
        menu.set_parent(&root);
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);
        FacesPage {
            root,
            title,
            name,
            photos,
            confirm,
            refuse,
            set_aside,
            take_back,
            faces: RefCell::new(faces),
            scroller,
            shown: RefCell::default(),
            pictures: RefCell::default(),
            ticks,
            menu,
            clicked: Rc::default(),
        }
    }

    /// Shows the faces of a set, their pictures still to come.
    pub fn show(&self, set: &FaceSet, title: &str, faces: Vec<ListedFace<Folder>>) {
        self.title.set_text(title);
        let person = matches!(set, FaceSet::Person(_));
        let aside = *set == FaceSet::SetAside;
        self.name.set_text(match set {
            FaceSet::Person(name) => name,
            _ => "",
        });
        self.photos
            .set_visible(person && faces.iter().any(|face| !face.maybe));
        self.confirm
            .set_visible(person && faces.iter().any(|face| face.maybe));
        self.refuse.set_visible(person);
        self.set_aside.set_visible(!aside);
        self.take_back.set_visible(aside);
        let entries = gio::Menu::new();
        if person && faces.iter().any(|face| face.maybe) {
            entries.append(Some(&tr("Yes, it is")), Some("faces.confirm"));
        }
        if person {
            entries.append(Some(&tr("No, it is not")), Some("faces.refuse"));
        }
        entries.append(Some(&tr("Name…")), Some("faces.name"));
        if aside {
            entries.append(Some(&tr("Take back")), Some("faces.take-back"));
        } else {
            entries.append(Some(&tr("Set aside")), Some("faces.aside"));
        }
        let of_photo = gio::Menu::new();
        of_photo.append(Some(&tr("Show the photo")), Some("faces.photo"));
        of_photo.append(
            Some(&tr("Mark the photo for the trash")),
            Some("faces.mark"),
        );
        entries.append_section(None, &of_photo);
        self.menu.set_menu_model(Some(&entries));
        self.ticks.borrow_mut().clear();
        let list = new_list(&self.scroller, &self.ticks);
        self.faces.replace(list.clone());
        let mut pictures = HashMap::new();
        for face in &faces {
            let picture = gtk::Picture::new();
            picture.set_size_request(SIDE, SIDE);
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Cover);
            let tile = gtk::Overlay::new();
            tile.set_child(Some(&picture));
            tile.set_tooltip_text(Some(&format!("{}/{}", face.key.0, face.key.1)));
            if face.maybe {
                let mark = gtk::Label::new(Some("?"));
                mark.add_css_class("maybe-mark");
                mark.set_halign(gtk::Align::End);
                mark.set_valign(gtk::Align::Start);
                tile.add_overlay(&mark);
            }
            // Ticking a face selects it along with those already
            // selected, which a plain click does not.
            let tick = gtk::CheckButton::new();
            tick.add_css_class("photo-tick");
            tick.set_tooltip_text(Some(&tr(
                "Select this face along with those already selected",
            )));
            tick.set_halign(gtk::Align::End);
            tick.set_valign(gtk::Align::End);
            tile.add_overlay(&tick);
            list.insert(&tile, -1);
            // A tile finds its list and its place there when it is clicked:
            // holding them here would keep each tile alive for ever.
            tick.connect_toggled(move |tick| {
                let Some((list, child)) = place_of(tick) else {
                    return;
                };
                // Nothing to do when the tick only follows the selection.
                if tick.is_active() == child.is_selected() {
                    return;
                }
                if tick.is_active() {
                    list.select_child(&child);
                } else {
                    list.unselect_child(&child);
                }
            });
            // A plain click selects a face alone, as on the pages of
            // photos; while several are selected it adds the face to them
            // or takes it away. Left to itself the list only ever adds.
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_released(move |gesture, _, _, _| {
                let with_a_key = gesture
                    .current_event_state()
                    .intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK);
                let Some((list, child)) = gesture.widget().as_ref().and_then(place_of) else {
                    return;
                };
                if with_a_key {
                    return;
                }
                gesture.set_state(gtk::EventSequenceState::Claimed);
                if list.selected_children().len() < 2 {
                    list.unselect_all();
                    list.select_child(&child);
                } else if child.is_selected() {
                    list.unselect_child(&child);
                } else {
                    list.select_child(&child);
                }
            });
            tile.add_controller(click);
            // The menu is about the face under the pointer, unless it is
            // one of several selected: it is then about them all.
            let right_click = gtk::GestureClick::new();
            right_click.set_button(gdk::BUTTON_SECONDARY);
            let (menu, pointed) = (self.menu.clone(), self.clicked.clone());
            right_click.connect_pressed(move |gesture, _, x, y| {
                let Some(tile) = gesture.widget() else {
                    return;
                };
                let Some((list, child)) = place_of(&tile) else {
                    return;
                };
                if !child.is_selected() {
                    list.unselect_all();
                    list.select_child(&child);
                }
                pointed.set(usize::try_from(child.index()).ok());
                crate::window::popup_at(&menu, &tile, x, y);
            });
            tile.add_controller(right_click);
            pictures.insert(face.key.clone(), picture);
            self.ticks.borrow_mut().push(tick);
        }
        *self.pictures.borrow_mut() = pictures;
        *self.shown.borrow_mut() = faces;
        self.clicked.set(None);
    }

    /// Puts the keyboard on the first face, once the page is on screen:
    /// the arrow keys then move from face to face at once.
    pub fn focus(&self) {
        // Moving in as the Tab key does tells the list where its
        // keyboard is, which taking the focus alone does not; it selects
        // that face, and the page starts with none selected.
        let faces = self.faces.borrow();
        faces.child_focus(gtk::DirectionType::TabForward);
        faces.unselect_all();
    }

    /// The face the menu was opened on.
    pub fn clicked(&self) -> Option<ListedFace<Folder>> {
        self.shown.borrow().get(self.clicked.get()?).cloned()
    }

    pub fn set_picture(&self, key: &FaceKey, picture: &gdk::Texture) {
        if let Some(shown) = self.pictures.borrow().get(key) {
            shown.set_paintable(Some(picture));
        }
    }

    /// The name typed, without the spaces around it.
    pub fn name(&self) -> String {
        self.name.text().trim().to_string()
    }

    pub fn all(&self) -> Vec<ListedFace<Folder>> {
        self.shown.borrow().clone()
    }

    pub fn selected(&self) -> Vec<ListedFace<Folder>> {
        let shown = self.shown.borrow();
        self.faces
            .borrow()
            .selected_children()
            .iter()
            .filter_map(|child| shown.get(child.index() as usize).cloned())
            .collect()
    }
}

/// The page of the people of a drive: one face each, with their name. A
/// click on a face goes to the place it stands for; a click on the name
/// under it asks for a name.
pub struct PeoplePage {
    pub root: gtk::Box,
    sender: Sender<Message>,
    tiles: gtk::FlowBox,
    places: Rc<RefCell<Vec<Place>>>,
    pictures: RefCell<HashMap<FaceKey, gtk::Picture>>,
}

impl PeoplePage {
    pub fn new(sender: &Sender<Message>) -> PeoplePage {
        let title = gtk::Label::new(Some(&tr("People")));
        title.set_xalign(0.0);
        title.add_css_class("title-3");
        title.set_margin_top(8);
        title.set_margin_bottom(8);
        title.set_margin_start(12);
        let tiles = gtk::FlowBox::new();
        tiles.set_selection_mode(gtk::SelectionMode::None);
        tiles.set_activate_on_single_click(true);
        tiles.set_valign(gtk::Align::Start);
        tiles.set_homogeneous(true);
        tiles.set_max_children_per_line(40);
        tiles.set_row_spacing(8);
        tiles.set_column_spacing(4);
        tiles.set_margin_start(12);
        tiles.set_margin_end(12);
        let places: Rc<RefCell<Vec<Place>>> = Rc::default();
        let (to, known) = (sender.clone(), places.clone());
        tiles.connect_child_activated(move |_, child| {
            if let Some(place) = known.borrow().get(child.index() as usize) {
                post(&to, Message::Go(place.clone()));
            }
        });
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_child(Some(&tiles));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&title);
        root.append(&scroller);
        PeoplePage {
            root,
            sender: sender.clone(),
            tiles,
            places,
            pictures: RefCell::default(),
        }
    }

    /// Shows the people: for each, what they are called, the face that
    /// stands for them, where a click on it leads and whose faces they
    /// are. Pictures are still to come.
    /// Each comes with its caption, as markup.
    pub fn show(&self, people: Vec<(String, FaceKey, Place, FaceSet)>) {
        self.tiles.remove_all();
        let mut pictures = HashMap::new();
        let mut places = Vec::new();
        for (label, face, place, set) in people {
            let picture = gtk::Picture::new();
            picture.set_size_request(SIDE, SIDE);
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Cover);
            let text = gtk::Label::new(None);
            text.set_markup(&label);
            text.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.set_max_width_chars(14);
            let name = gtk::Button::new();
            name.set_child(Some(&text));
            name.add_css_class("flat");
            name.set_tooltip_text(Some(&match &set {
                FaceSet::Person(_) => tr("Rename this person"),
                _ => tr("Name these faces"),
            }));
            let sender = self.sender.clone();
            name.connect_clicked(move |_| post(&sender, Message::NamePeople(set.clone())));
            let tile = gtk::Box::new(gtk::Orientation::Vertical, 4);
            tile.append(&picture);
            tile.append(&name);
            self.tiles.insert(&tile, -1);
            pictures.insert(face, picture);
            places.push(place);
        }
        *self.pictures.borrow_mut() = pictures;
        *self.places.borrow_mut() = places;
    }

    pub fn set_picture(&self, key: &FaceKey, picture: &gdk::Texture) {
        if let Some(shown) = self.pictures.borrow().get(key) {
            shown.set_paintable(Some(picture));
        }
    }
}
