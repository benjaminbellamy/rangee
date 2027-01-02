//! The map page: the photos of the working drive where they were taken.
//! Photos close to each other on the screen share one circle that tells how
//! many they are; a photo alone is shown in its circle.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gdk, glib};
use rangee_core::library_db::MapPhoto;
use rangee_core::places::PlaceName;
use shumate::prelude::*;

use crate::detailed_map;
use crate::keywords;
use crate::message::{Message, post};
use crate::place::Place;
use crate::tasks;
use crate::world_map;

/// Photos closer than this on the screen, in pixels, share a circle.
const CELL: f64 = 96.0;
/// Side of a map tile in pixels: at zoom level 0 the world is one tile.
pub const TILE: f64 = 256.0;
const PHOTO_CIRCLE: i32 = 64;
/// Room left around the photos when the map is framed on them, in pixels.
const FRAME_MARGIN: f64 = 80.0;
/// How far a click zooms in on a circle whose photos share no place.
const ZOOM_IN: f64 = 2.0;
/// Closer than the tiles of OpenStreetMap go is of no use.
const MAX_ZOOM: f64 = 18.0;
/// Without a move for that long, the map is still.
const STILL_AFTER: Duration = Duration::from_millis(100);
/// Closer than this, the map of rangée has little left to show around a
/// photo. The user can still go closer, to part photos.
const OFFLINE_ZOOM: f64 = 8.0;
/// The same for the detailed map.
const DETAILED_ZOOM: f64 = 11.0;

/// A position on the flat map the tiles draw: both from 0 to 1, from the
/// west to the east and from the north to the south.
fn flat((latitude, longitude): (f64, f64)) -> (f64, f64) {
    let x = (longitude + 180.0) / 360.0;
    let sine = latitude.to_radians().sin();
    let y = 0.5 - ((1.0 + sine) / (1.0 - sine)).ln() / (4.0 * std::f64::consts::PI);
    (x, y)
}

/// The latitude and longitude of a position on the flat map.
fn round((x, y): (f64, f64)) -> (f64, f64) {
    let longitude = x * 360.0 - 180.0;
    let latitude = (std::f64::consts::PI * (1.0 - 2.0 * y))
        .sinh()
        .atan()
        .to_degrees();
    (latitude, longitude)
}

/// Photos that share a circle on the map: where the circle is, and which
/// photos, as indexes.
#[derive(Debug, PartialEq)]
pub struct Circle {
    pub position: (f64, f64),
    pub photos: Vec<usize>,
}

/// The circles to draw at a zoom level for photos at `positions`. A photo
/// joins the nearest circle begun less than CELL pixels away, else begins
/// one; each circle is drawn in the middle of its photos.
pub fn circles(positions: &[(f64, f64)], zoom: f64) -> Vec<Circle> {
    let pixels = TILE * 2f64.powf(zoom);
    // Where each circle was begun, in pixels, and its photos; and, to find
    // the circles near a photo without looking at them all, the circles
    // begun in each square of CELL pixels.
    let mut begun: Vec<((f64, f64), Vec<usize>)> = Vec::new();
    let mut by_square: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, position) in positions.iter().enumerate() {
        let (x, y) = flat(*position);
        let (x, y) = (x * pixels, y * pixels);
        let square = ((x / CELL).floor() as i64, (y / CELL).floor() as i64);
        let nearest = (-1..=1)
            .flat_map(|across| (-1..=1).map(move |down| (square.0 + across, square.1 + down)))
            .filter_map(|near| by_square.get(&near))
            .flatten()
            .map(|circle| {
                let (begun_x, begun_y) = begun[*circle].0;
                ((begun_x - x).hypot(begun_y - y), *circle)
            })
            .filter(|(distance, _)| *distance < CELL)
            .min_by(|one, other| one.0.total_cmp(&other.0));
        match nearest {
            Some((_, circle)) => begun[circle].1.push(index),
            None => {
                by_square.entry(square).or_default().push(begun.len());
                begun.push(((x, y), vec![index]));
            }
        }
    }
    begun
        .into_iter()
        .map(|(_, photos)| {
            let count = photos.len() as f64;
            let (x, y) = photos
                .iter()
                .map(|index| flat(positions[*index]))
                .fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
            Circle {
                position: round((x / count, y / count)),
                photos,
            }
        })
        .collect()
}

/// The most precise place photos share, given the name of the place of
/// each: their district, else their city, else their country. `None` when
/// they share none, as photos of two countries, or of a named place and of
/// one without a name.
pub fn shared_place(names: &[Option<&PlaceName>]) -> Option<Place> {
    let first = names.first()?;
    let Some(first) = first else {
        return names
            .iter()
            .all(Option::is_none)
            .then_some(Place::UnnamedPlaces);
    };
    let mut named = Vec::new();
    for name in names {
        named.push((*name)?);
    }
    if named.iter().any(|name| name.country != first.country) {
        return None;
    }
    let same_city = !first.city.is_empty() && named.iter().all(|name| name.city == first.city);
    let same_district = same_city
        && !first.district.is_empty()
        && named.iter().all(|name| name.district == first.district);
    Some(Place::TakenAt {
        country: first.country.clone(),
        city: same_city.then(|| first.city.clone()),
        district: same_district.then(|| first.district.clone()),
    })
}

/// Where to centre a map `width` by `height` pixels, and its zoom level, so
/// that it shows all the `positions`; `None` when there is none.
pub fn frame(positions: &[(f64, f64)], width: f64, height: f64) -> Option<((f64, f64), f64)> {
    let flat_positions: Vec<(f64, f64)> = positions.iter().map(|at| flat(*at)).collect();
    let first = *flat_positions.first()?;
    let (mut west, mut north, mut east, mut south) = (first.0, first.1, first.0, first.1);
    for (x, y) in &flat_positions {
        west = west.min(*x);
        east = east.max(*x);
        north = north.min(*y);
        south = south.max(*y);
    }
    // The level at which what lies between the outermost photos fills the
    // room: the world is TILE × 2^zoom pixels wide.
    let level = |span: f64, room: f64| {
        if span > 0.0 {
            // A map smaller than usual keeps smaller margins.
            let margin = FRAME_MARGIN.min(room / 6.0);
            ((room - 2.0 * margin) / (span * TILE)).log2()
        } else {
            MAX_ZOOM
        }
    };
    let zoom = level(east - west, width)
        .min(level(south - north, height))
        .clamp(0.0, MAX_ZOOM)
        .floor();
    Some((round(((west + east) / 2.0, (north + south) / 2.0)), zoom))
}

/// The map of the world with a layer for markers; `None` when it cannot
/// be built, which is said in the Log.
fn map_with_markers(
    sender: &Sender<Message>,
    online: &Rc<Cell<bool>>,
) -> Option<(shumate::SimpleMap, shumate::Viewport, shumate::MarkerLayer)> {
    let map = shumate::SimpleMap::new();
    let viewport = map.viewport()?;
    let themes = adw::StyleManager::default();
    if !draw_world(&map, online.get(), sender) {
        return None;
    }
    let (weak, told, online) = (map.downgrade(), sender.clone(), online.clone());
    themes.connect_dark_notify(move |_| {
        if let Some(map) = weak.upgrade() {
            draw_world(&map, online.get(), &told);
        }
    });
    draw_once_still(&viewport);
    let layer = shumate::MarkerLayer::new(&viewport);
    map.add_overlay_layer(&layer);
    Some((map, viewport, layer))
}

/// Has the map drawn again once it no longer moves. After a jump, the map
/// library waits for the next frame to draw the closer tiles; when two frames
/// fall at the same time, it forgets to, and the map stays blurred.
fn draw_once_still(viewport: &shumate::Viewport) {
    let waiting: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    for moved in ["latitude", "longitude", "zoom-level"] {
        let waiting = waiting.clone();
        viewport.connect_notify_local(Some(moved), move |viewport, _| {
            if let Some(earlier) = waiting.take() {
                earlier.remove();
            }
            let (viewport, done) = (viewport.downgrade(), waiting.clone());
            let wait = glib::timeout_add_local_once(STILL_AFTER, move || {
                done.take();
                if let Some(viewport) = viewport.upgrade() {
                    // Any property does: the map only looks again.
                    viewport.notify("min-zoom-level");
                }
            });
            waiting.replace(Some(wait));
        });
    }
}

/// Puts the world behind the markers: the map of rangée, or that of
/// OpenStreetMap when the user wants it `online`. Whether it could, as the
/// Log says otherwise.
fn draw_world(map: &shumate::SimpleMap, online: bool, sender: &Sender<Message>) -> bool {
    let dark = adw::StyleManager::default().is_dark();
    let source = match online {
        true => Ok(openstreetmap()),
        false => offline(dark, sender).map(Cast::upcast),
    };
    match source {
        Ok(source) => map.set_map_source(Some(&source)),
        Err(error) => {
            let failed = tr("The map is not available: {}");
            let failed = failed.replacen("{}", error.message(), 1);
            post(sender, Message::Log(failed));
            return false;
        }
    }
    true
}

/// How close to look at a photo without the internet.
pub fn offline_zoom() -> f64 {
    match detailed_map::file().is_file() {
        true => DETAILED_ZOOM,
        false => OFFLINE_ZOOM,
    }
}

/// The detailed map when it was downloaded, or the one of rangée.
pub fn offline(
    dark: bool,
    sender: &Sender<Message>,
) -> Result<shumate::VectorRenderer, glib::Error> {
    let (language, file) = (keywords::language(), detailed_map::file());
    if file.is_file() {
        match world_map::source(language, dark, Some(&file)) {
            Ok(source) => return Ok(source),
            Err(error) => {
                let failed = tr("The detailed map cannot be read: {}");
                let failed = failed.replacen("{}", error.message(), 1);
                post(sender, Message::Log(failed));
            }
        }
    }
    world_map::source(language, dark, None)
}

/// The map of OpenStreetMap, asked from its server as it is looked at.
fn openstreetmap() -> shumate::MapSource {
    // The tile server asks each program to say who it is.
    shumate::functions::set_user_agent(Some(&format!("Rangee/{}", env!("CARGO_PKG_VERSION"))));
    shumate::MapSourceRegistry::with_defaults()
        .by_id(shumate::MAP_SOURCE_OSM_MAPNIK.as_str())
        .expect("the map library knows OpenStreetMap")
}

/// How close the small map gets to a photo alone: its neighbourhood.
const SMALL_MAP_ZOOM: f64 = 14.0;
const SMALL_MAP_HEIGHT: i32 = 220;

/// The small map of the panel about the selected photos: a pin where each
/// was taken.
pub struct SmallMap {
    sender: Sender<Message>,
    online: Rc<Cell<bool>>,
    map: shumate::SimpleMap,
    viewport: shumate::Viewport,
    layer: shumate::MarkerLayer,
}

impl SmallMap {
    pub fn new(sender: &Sender<Message>, online: bool) -> Option<SmallMap> {
        let online = Rc::new(Cell::new(online));
        let (map, viewport, layer) = map_with_markers(sender, &online)?;
        map.set_size_request(-1, SMALL_MAP_HEIGHT);
        // No room for them in so small a map.
        map.set_show_zoom_buttons(false);
        map.set_visible(false);
        Some(SmallMap {
            sender: sender.clone(),
            online,
            map,
            viewport,
            layer,
        })
    }

    /// Draws the map of OpenStreetMap from now on, or that of rangée.
    pub fn use_online(&self, online: bool) {
        self.online.set(online);
        draw_world(&self.map, online, &self.sender);
    }

    pub fn widget(&self) -> &shumate::SimpleMap {
        &self.map
    }

    /// Pins these positions and frames the map on them; hides the map when
    /// there is none, so that no map is asked for.
    pub fn show(&self, positions: &[(f64, f64)]) {
        self.layer.remove_all();
        // Before the panel is first drawn the map has no width yet.
        let width = match self.map.width() {
            0 => SMALL_MAP_HEIGHT,
            width => width,
        };
        let Some(((latitude, longitude), zoom)) =
            frame(positions, f64::from(width), f64::from(SMALL_MAP_HEIGHT))
        else {
            self.map.set_visible(false);
            return;
        };
        for (latitude, longitude) in positions {
            let pin = gtk::Image::from_icon_name("mark-location-symbolic");
            pin.add_css_class("map-pin");
            let marker = shumate::Marker::new();
            marker.set_child(Some(&pin));
            marker.set_location(*latitude, *longitude);
            self.layer.add_marker(&marker);
        }
        let closest = match self.online.get() {
            true => SMALL_MAP_ZOOM,
            false => offline_zoom(),
        };
        self.viewport.set_zoom_level(zoom.min(closest));
        if let Some(map) = self.map.map() {
            map.center_on(latitude, longitude);
        }
        self.map.set_visible(true);
    }
}

struct Shown {
    root: PathBuf,
    photos: Vec<MapPhoto>,
    /// The zoom level the circles were made for.
    level: Option<i32>,
    /// The circles of a photo alone that wait for its picture.
    waiting: HashMap<usize, gtk::Button>,
    /// The pictures read so far, kept for the next time their photo is alone.
    pictures: HashMap<usize, gdk::Texture>,
}

struct Inner {
    sender: Sender<Message>,
    online: Rc<Cell<bool>>,
    map: shumate::SimpleMap,
    viewport: shumate::Viewport,
    layer: shumate::MarkerLayer,
    shown: RefCell<Shown>,
    /// Counts the times the circles were made: pictures asked for earlier
    /// circles are no longer read.
    round: Arc<AtomicU64>,
}

pub struct MapPage {
    inner: Rc<Inner>,
}

impl MapPage {
    /// `None` when the map cannot be built, which is said in the Log.
    pub fn new(sender: &Sender<Message>, online: bool) -> Option<MapPage> {
        let online = Rc::new(Cell::new(online));
        let (map, viewport, layer) = map_with_markers(sender, &online)?;
        let inner = Rc::new(Inner {
            sender: sender.clone(),
            online,
            map,
            viewport,
            layer,
            shown: RefCell::new(Shown {
                root: PathBuf::new(),
                photos: Vec::new(),
                level: None,
                waiting: HashMap::new(),
                pictures: HashMap::new(),
            }),
            round: Arc::new(AtomicU64::new(0)),
        });
        let weak = Rc::downgrade(&inner);
        inner.viewport.connect_zoom_level_notify(move |_| {
            if let Some(inner) = weak.upgrade() {
                inner.zoomed();
            }
        });
        Some(MapPage { inner })
    }

    /// Draws the map of OpenStreetMap from now on, or that of rangée.
    pub fn use_online(&self, online: bool) {
        self.inner.online.set(online);
        draw_world(&self.inner.map, online, &self.inner.sender);
    }

    pub fn widget(&self) -> &shumate::SimpleMap {
        &self.inner.map
    }

    /// Shows the photos of the drive at `root`. The map is framed on them
    /// when the drive changes; otherwise it stays where it was left.
    pub fn show(&self, root: &Path, photos: Vec<MapPhoto>) {
        let inner = &self.inner;
        let new_drive = {
            let mut shown = inner.shown.borrow_mut();
            let new_drive = shown.root != root;
            if new_drive || shown.photos != photos {
                shown.pictures.clear();
            }
            shown.root = root.to_path_buf();
            shown.photos = photos;
            new_drive
        };
        if new_drive {
            let positions = inner.positions();
            // Before the page is first drawn it has no size yet.
            let size = |length: i32, usual: f64| {
                if length > 0 { f64::from(length) } else { usual }
            };
            if let Some(((latitude, longitude), zoom)) = frame(
                &positions,
                size(inner.map.width(), 1200.0),
                size(inner.map.height(), 800.0),
            ) && let Some(map) = inner.map.map()
            {
                let closest = match inner.online.get() {
                    true => MAX_ZOOM,
                    false => offline_zoom(),
                };
                inner.viewport.set_zoom_level(zoom.min(closest));
                map.center_on(latitude, longitude);
            }
        }
        inner.draw_circles();
    }

    /// The picture of a photo alone in its circle was read.
    pub fn show_picture(&self, round: u64, photo: usize, picture: gdk::Texture) {
        let inner = &self.inner;
        if round != inner.round.load(Ordering::Relaxed) {
            return;
        }
        let mut shown = inner.shown.borrow_mut();
        if let Some(circle) = shown.waiting.remove(&photo) {
            fill_with_picture(&circle, &picture);
        }
        shown.pictures.insert(photo, picture);
    }
}

fn fill_with_picture(circle: &gtk::Button, picture: &gdk::Texture) {
    let image = gtk::Image::from_paintable(Some(picture));
    image.set_pixel_size(PHOTO_CIRCLE);
    circle.set_child(Some(&image));
    // The round border clips the picture.
    circle.set_overflow(gtk::Overflow::Hidden);
    circle.add_css_class("photo");
}

impl Inner {
    fn positions(&self) -> Vec<(f64, f64)> {
        self.shown
            .borrow()
            .photos
            .iter()
            .map(|photo| (photo.latitude, photo.longitude))
            .collect()
    }

    /// Photos part or join as the map is zoomed; the circles are made again
    /// at each whole level, not at every step of the movement.
    fn zoomed(self: &Rc<Self>) {
        let level = self.viewport.zoom_level().round() as i32;
        if self.shown.borrow().level != Some(level) {
            self.draw_circles();
        }
    }

    fn draw_circles(self: &Rc<Self>) {
        let zoom = self.viewport.zoom_level().round();
        let round = self.round.fetch_add(1, Ordering::Relaxed) + 1;
        self.layer.remove_all();
        let positions = self.positions();
        let mut shown = self.shown.borrow_mut();
        shown.level = Some(zoom as i32);
        shown.waiting.clear();
        let mut to_read = Vec::new();
        for circle in circles(&positions, zoom) {
            let button = gtk::Button::with_label(&circle.photos.len().to_string());
            button.add_css_class("map-circle");
            button.set_can_focus(false);
            let names: Vec<Option<&PlaceName>> = circle
                .photos
                .iter()
                .map(|index| shown.photos[*index].place.as_ref())
                .collect();
            let place = shared_place(&names);
            button.set_tooltip_text(Some(&match &place {
                Some(_) => tr("Show the photos taken here"),
                None => tr("Look closer: these photos were taken at different places"),
            }));
            if let [alone] = circle.photos[..] {
                match shown.pictures.get(&alone) {
                    Some(picture) => fill_with_picture(&button, picture),
                    None => {
                        to_read.push((alone, shown.root.join(&shown.photos[alone].picture)));
                        shown.waiting.insert(alone, button.clone());
                    }
                }
            }
            let (latitude, longitude) = circle.position;
            let (sender, weak) = (self.sender.clone(), Rc::downgrade(self));
            button.connect_clicked(move |_| match &place {
                Some(place) => post(&sender, Message::Go(place.clone())),
                // Photos that share no place: a closer look parts them.
                None => {
                    if let Some(inner) = weak.upgrade()
                        && let Some(map) = inner.map.map()
                    {
                        let closer = (inner.viewport.zoom_level() + ZOOM_IN).min(MAX_ZOOM);
                        map.go_to_full(latitude, longitude, closer);
                    }
                }
            });
            let marker = shumate::Marker::new();
            marker.set_child(Some(&button));
            marker.set_location(latitude, longitude);
            self.layer.add_marker(&marker);
        }
        if !to_read.is_empty() {
            tasks::spawn_map_pictures(self.sender.clone(), self.round.clone(), round, to_read);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIGALLE: (f64, f64) = (48.8822, 2.3372);
    const SENTIER: (f64, f64) = (48.8686, 2.3472);
    const LYON: (f64, f64) = (45.7705, 4.8556);

    fn named(country: &str, city: &str, district: &str) -> PlaceName {
        PlaceName {
            country: country.to_string(),
            city: city.to_string(),
            district: district.to_string(),
        }
    }

    #[test]
    fn photos_join_in_one_circle_from_afar_and_part_up_close() {
        let positions = [PIGALLE, SENTIER, LYON];
        // The whole world on one tile: one circle for France.
        let world = circles(&positions, 0.0);
        assert_eq!(world.len(), 1);
        assert_eq!(world[0].photos, [0, 1, 2]);
        assert!(world[0].position.0 > LYON.0 && world[0].position.0 < PIGALLE.0);
        // The country: Paris and Lyon apart, the districts of Paris together.
        let country: Vec<Vec<usize>> = circles(&positions, 6.0)
            .into_iter()
            .map(|circle| circle.photos)
            .collect();
        assert_eq!(country, [vec![0, 1], vec![2]]);
        // The street: each photo alone, where it was taken.
        let street = circles(&positions, 16.0);
        assert_eq!(street.len(), 3);
        assert!((street[1].position.0 - SENTIER.0).abs() < 1e-9);
        assert!((street[1].position.1 - SENTIER.1).abs() < 1e-9);
    }

    #[test]
    fn photos_close_on_the_screen_share_a_circle_wherever_they_are() {
        // Twenty metres apart: one circle at the level of a town, whichever
        // side of a line of the map each of them is on.
        for step in 0..200 {
            let west = (45.0, 5.0 + f64::from(step) * 0.0001);
            let east = (west.0, west.1 + 0.00025);
            assert_eq!(circles(&[west, east], 14.0).len(), 1, "at {west:?}");
        }
    }

    #[test]
    fn a_circle_leads_to_the_most_precise_place_its_photos_share() {
        let pigalle = named("France", "Paris", "Pigalle");
        let sentier = named("France", "Paris", "Sentier");
        let lyon = named("France", "Lyon", "");
        let rome = named("Italy", "Rome", "");
        let at = |country: &str, city: Option<&str>, district: Option<&str>| {
            Some(Place::TakenAt {
                country: country.to_string(),
                city: city.map(str::to_string),
                district: district.map(str::to_string),
            })
        };
        assert_eq!(
            shared_place(&[Some(&pigalle), Some(&pigalle)]),
            at("France", Some("Paris"), Some("Pigalle"))
        );
        assert_eq!(
            shared_place(&[Some(&pigalle), Some(&sentier)]),
            at("France", Some("Paris"), None)
        );
        assert_eq!(
            shared_place(&[Some(&pigalle), Some(&lyon)]),
            at("France", None, None)
        );
        assert_eq!(
            shared_place(&[Some(&lyon)]),
            at("France", Some("Lyon"), None)
        );
        assert_eq!(shared_place(&[Some(&pigalle), Some(&rome)]), None);
        // Places without a name have their own page; mixed with named ones,
        // no page holds them all.
        assert_eq!(shared_place(&[None, None]), Some(Place::UnnamedPlaces));
        assert_eq!(shared_place(&[Some(&pigalle), None]), None);
        assert_eq!(shared_place(&[None, Some(&pigalle)]), None);
        assert_eq!(shared_place(&[]), None);
    }

    /// The map of the panel is smaller than a tile.
    #[test]
    fn a_small_map_shows_its_outermost_pins_whole() {
        let (width, height) = (262.0, 220.0);
        // At a whole level, 250 pixels from one to the other.
        let apart = 250.0 / (TILE * 4096.0);
        let ends = [round((0.5, 0.35)), round((0.5, 0.35 + apart))];
        let (centre, zoom) = frame(&ends, width, height).unwrap();
        let pixels = TILE * zoom.exp2();
        let (centre, pin) = (flat(centre), 24.0);
        for end in ends {
            let (x, y) = flat(end);
            assert!((x - centre.0).abs() * pixels <= width / 2.0 - pin);
            assert!((y - centre.1).abs() * pixels <= height / 2.0 - pin);
        }
    }

    #[test]
    fn the_map_is_framed_on_all_the_photos() {
        assert_eq!(frame(&[], 1200.0, 800.0), None);
        // One photo: as close as the map goes, on it.
        let ((latitude, longitude), zoom) = frame(&[LYON], 1200.0, 800.0).unwrap();
        assert!((latitude - LYON.0).abs() < 1e-9 && (longitude - LYON.1).abs() < 1e-9);
        assert_eq!(zoom, MAX_ZOOM);
        // Paris and Lyon: between them, and far enough to show both.
        let ((latitude, longitude), zoom) = frame(&[PIGALLE, LYON], 1200.0, 800.0).unwrap();
        assert!(latitude > LYON.0 && latitude < PIGALLE.0);
        assert!(longitude > PIGALLE.1 && longitude < LYON.1);
        let pixels = TILE * 2f64.powf(zoom);
        let (paris, lyon) = (flat(PIGALLE), flat(LYON));
        assert!((lyon.0 - paris.0) * pixels <= 1200.0 - 2.0 * FRAME_MARGIN);
        assert!((lyon.1 - paris.1) * pixels <= 800.0 - 2.0 * FRAME_MARGIN);
        // One level closer would cut one of them off.
        assert!((lyon.1 - paris.1) * pixels * 2.0 > 800.0 - 2.0 * FRAME_MARGIN);
    }
}
