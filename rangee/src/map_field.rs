//! The choice of adding a map to a shared album, with the picture visitors
//! will see: a pin on each town, never on the place of a photo.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gdk, glib, graphene, gsk};
use rangee_core::link::{Map, Town};
use shumate::prelude::*;

use crate::copy_window::pixels_of;
use crate::map::{TILE, frame, offline, offline_zoom};
use crate::message::{Message, post};

/// The picture, in pixels: as wide as a page shows it.
const PICTURE: (i32, i32) = (960, 640);
/// How much smaller it is shown here.
const SHOWN: f32 = 0.375;
const LOOK_AGAIN: Duration = Duration::from_millis(300);

struct Drawn {
    map: shumate::Map,
    middle: (f64, f64),
    /// As OpenStreetMap counts it.
    level: u32,
    done: Cell<bool>,
}

pub struct MapField {
    pub tick: gtk::CheckButton,
    /// The picture, for the window to put where it has room.
    pub shown: gtk::Fixed,
    sender: Sender<Message>,
    /// `None` until they are known.
    towns: RefCell<Option<Vec<Town>>>,
    drawn: RefCell<Option<Rc<Drawn>>>,
    changed: RefCell<Option<Box<dyn Fn()>>>,
}

impl MapField {
    pub fn new(sender: &Sender<Message>, on: bool) -> Rc<MapField> {
        let tick = gtk::CheckButton::with_label(&tr("Add a map"));
        tick.set_active(on);
        tick.set_sensitive(false);
        let shown = gtk::Fixed::new();
        shown.set_halign(gtk::Align::Start);
        shown.set_overflow(gtk::Overflow::Hidden);
        shown.set_visible(false);
        let field = Rc::new(MapField {
            tick,
            shown,
            sender: sender.clone(),
            towns: RefCell::default(),
            drawn: RefCell::default(),
            changed: RefCell::default(),
        });
        let weak = Rc::downgrade(&field);
        field.tick.connect_toggled(move |_| {
            if let Some(field) = weak.upgrade() {
                field.draw();
            }
        });
        field
    }

    /// Calls this when the choice or the picture changes.
    pub fn connect_changed(&self, changed: impl Fn() + 'static) {
        self.changed.replace(Some(Box::new(changed)));
    }

    /// Shows these towns from now on.
    pub fn show(self: &Rc<Self>, towns: Vec<Town>) {
        if self.towns.borrow().as_ref() == Some(&towns) {
            return;
        }
        let has_some = !towns.is_empty();
        self.towns.replace(Some(towns));
        self.tick.set_sensitive(has_some);
        self.tick.set_tooltip_text(Some(&match has_some {
            true => tr(
                "So that visitors see at a glance where you went. The pins are on the towns, never on the exact places",
            ),
            false => tr("None of these photos says where it was taken, or no town is near"),
        }));
        if !has_some && self.tick.is_active() {
            // Which draws it.
            self.tick.set_active(false);
        } else {
            self.draw();
        }
    }

    /// Why no map can be added, whatever the photos say.
    pub fn refuse(&self, why: &str) {
        self.tick.set_active(false);
        self.tick.set_sensitive(false);
        self.tick.set_tooltip_text(Some(why));
    }

    /// The towns to show, when a map is wanted.
    pub fn wanted(&self) -> Option<Vec<Town>> {
        self.tick.is_active().then(|| self.towns.borrow().clone())?
    }

    /// Why the album cannot be shared as chosen, for now.
    pub fn why_not(&self) -> Option<String> {
        let is_drawn = (self.drawn.borrow().as_ref()).is_some_and(|drawn| drawn.done.get());
        (self.tick.is_active() && !is_drawn).then(|| tr("Drawing the map…"))
    }

    /// The map, when one is wanted.
    pub fn map(&self) -> Result<Option<Map>, String> {
        let Some(towns) = self.wanted() else {
            return Ok(None);
        };
        let drawn = self.drawn.borrow().clone();
        let drawn = drawn.ok_or_else(|| tr("The map could not be drawn"))?;
        let (width, height) = (PICTURE.0 as f32, PICTURE.1 as f32);
        let snapshot = gtk::Snapshot::new();
        let whole = graphene::Rect::new(0.0, 0.0, width, height);
        snapshot.append_color(&gdk::RGBA::WHITE, &whole);
        gtk::WidgetPaintable::new(Some(&drawn.map)).snapshot(
            &snapshot,
            width.into(),
            height.into(),
        );
        let picture = (drawn.map.native().and_then(|native| native.renderer()))
            .zip(snapshot.to_node())
            .map(|(renderer, node)| renderer.render_texture(node, Some(&whole)))
            .ok_or_else(|| tr("The map could not be drawn"))?;
        Map::of(&pixels_of(&picture), towns, drawn.middle, drawn.level)
            .map(Some)
            .map_err(|error| error.to_string())
    }

    fn told(&self) {
        if let Some(changed) = self.changed.borrow().as_ref() {
            changed();
        }
    }

    fn draw(self: &Rc<Self>) {
        self.drawn.take();
        if let Some(before) = self.shown.first_child() {
            self.shown.remove(&before);
        }
        let positions: Vec<(f64, f64)> = match self.towns.borrow().as_ref() {
            Some(towns) if self.tick.is_active() => towns.iter().map(|town| town.at).collect(),
            _ => Vec::new(),
        };
        let framed = frame(&positions, PICTURE.0.into(), PICTURE.1.into());
        self.shown.set_visible(framed.is_some());
        if let Some((middle, level)) = framed
            && let Err(why) = self.draw_at(&positions, middle, level)
        {
            self.shown.set_visible(false);
            return self.refuse(&why);
        }
        self.told();
    }

    fn draw_at(
        self: &Rc<Self>,
        positions: &[(f64, f64)],
        middle: (f64, f64),
        level: f64,
    ) -> Result<(), String> {
        // Light whatever the theme here: visitors have their own.
        let source = offline(false, &self.sender).map_err(|error| {
            let failed = tr("The map is not available: {}").replacen("{}", error.message(), 1);
            post(&self.sender, Message::Log(failed.clone()));
            failed
        })?;
        // A level is twice as close where tiles are twice as large.
        let closer = (f64::from(source.tile_size()) / TILE).log2();
        let zoom = (level - closer).max(0.0).min(offline_zoom());
        let map = shumate::Map::new();
        let viewport = map.viewport().expect("a map has a viewport");
        viewport.set_reference_map_source(Some(&source));
        let world = shumate::MapLayer::new(&source, &viewport);
        map.add_layer(&world);
        let pins = shumate::MarkerLayer::new(&viewport);
        for (latitude, longitude) in positions {
            let pin = gtk::Image::from_icon_name("mark-location-symbolic");
            pin.add_css_class("map-pin");
            // The middle of a marker is on the place: this has it be the
            // point of the pin.
            pin.set_margin_bottom(28);
            let marker = shumate::Marker::new();
            marker.set_child(Some(&pin));
            marker.set_location(*latitude, *longitude);
            pins.add_marker(&marker);
        }
        map.add_layer(&pins);
        map.set_size_request(PICTURE.0, PICTURE.1);
        // A picture, not a map to move.
        map.set_can_target(false);
        map.set_can_focus(false);
        viewport.set_zoom_level(zoom);
        map.center_on(middle.0, middle.1);

        let drawn = Rc::new(Drawn {
            map: map.clone(),
            middle,
            level: (zoom + closer) as u32,
            done: Cell::new(false),
        });
        let (weak, drawing) = (Rc::downgrade(self), Rc::downgrade(&drawn));
        world.connect_map_loaded(move |_, _| {
            let (Some(field), Some(drawn)) = (weak.upgrade(), drawing.upgrade()) else {
                return;
            };
            drawn.done.set(true);
            field.told();
        });
        // The map library may forget to draw a map that was just made: it is
        // told to look again until it has.
        let (drawing, looked_at) = (Rc::downgrade(&drawn), viewport.clone());
        glib::timeout_add_local(LOOK_AGAIN, move || {
            if drawing.upgrade().is_none_or(|drawn| drawn.done.get()) {
                return glib::ControlFlow::Break;
            }
            // Any property does.
            looked_at.notify("min-zoom-level");
            glib::ControlFlow::Continue
        });
        self.drawn.replace(Some(drawn));
        self.shown.put(&map, 0.0, 0.0);
        let smaller = gsk::Transform::new().scale(SHOWN, SHOWN);
        self.shown.set_child_transform(&map, Some(&smaller));
        Ok(())
    }
}
