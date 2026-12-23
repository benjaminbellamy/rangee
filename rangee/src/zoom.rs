//! Zooming into the photo shown full size: Ctrl and the scroll wheel, or
//! two fingers pinching on a trackpad, make it larger or smaller around
//! the pointer; scrolling alone then moves over it. Several photos shown
//! side by side can be made to do so as one, and there the wheel alone
//! enlarges: dragging is what moves.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gdk, glib};

/// How large a photo may get: this many times what fits the window.
const LARGEST: f64 = 8.0;

/// How much one notch of the wheel enlarges.
const STEP: f64 = 1.25;

/// How far two fingers slide on a trackpad, in pixels, to enlarge as much
/// as one notch of a wheel: a trackpad tells many small moves, a wheel few
/// large ones.
const PIXELS_PER_NOTCH: f64 = 50.0;

/// How many notches of a wheel a scroll stands for: what a wheel tells is
/// in notches already, what a trackpad tells is in pixels.
pub fn notches(turned: f64, unit: gdk::ScrollUnit) -> f64 {
    match unit {
        gdk::ScrollUnit::Surface => turned / PIXELS_PER_NOTCH,
        _ => turned,
    }
}

/// The level two fingers bring a photo to, from the level it had when they
/// touched the trackpad: `spread` is how far apart they are compared with
/// then.
pub fn pinched_level(level_at_start: f64, spread: f64) -> f64 {
    (level_at_start * spread).clamp(1.0, LARGEST)
}

/// The level after the wheel turned by `turned` notches, down being
/// positive, as the system tells it. 1 is the photo fitting the window.
pub fn next_level(level: f64, turned: f64) -> f64 {
    (level * STEP.powf(-turned)).clamp(1.0, LARGEST)
}

/// Whether Ctrl is held during the scroll a controller is telling about.
pub fn with_ctrl(controller: &gtk::EventControllerScroll) -> bool {
    controller
        .current_event_state()
        .contains(gdk::ModifierType::CONTROL_MASK)
}

/// What stays under the pointer when the size changes, along one
/// direction: which part of the whole photo, from 0 to 1, how far from the
/// edge of the window the pointer is, and how long the photo was.
#[derive(Clone, Copy)]
struct Anchor {
    part: f64,
    pointer: f64,
    length_before: f64,
}

/// Where to scroll to for the anchored part of a photo, now `length` long,
/// to be under the pointer again.
fn scrolled_to(anchor: Anchor, length: f64) -> f64 {
    anchor.part * length - anchor.pointer
}

pub struct Zoom {
    /// What scrolls over the photo: this goes in the window.
    pub scroller: gtk::ScrolledWindow,
    picture: gtk::Picture,
    level: Cell<f64>,
    /// Whether the wheel enlarges without Ctrl.
    wheel_alone: Cell<bool>,
    pointer: Cell<(f64, f64)>,
    /// Across and down: what to put back under the pointer once the photo
    /// has its new size, which is known after the window laid it out.
    anchors: [Cell<Option<Anchor>>; 2],
    /// The photos shown beside this one that follow it while the flag is
    /// set.
    linked: RefCell<Option<Linked>>,
}

/// The photos shown beside one, and whether they follow it.
struct Linked {
    together: Rc<Cell<bool>>,
    others: Vec<Weak<Zoom>>,
}

impl Zoom {
    pub fn new(picture: &gtk::Picture) -> Rc<Zoom> {
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_child(Some(picture));
        scroller.set_hexpand(true);
        scroller.set_vexpand(true);
        let zoom = Rc::new(Zoom {
            scroller,
            picture: picture.clone(),
            level: Cell::new(1.0),
            wheel_alone: Cell::new(false),
            pointer: Cell::default(),
            anchors: Default::default(),
            linked: RefCell::default(),
        });

        let motion = gtk::EventControllerMotion::new();
        let moved = Rc::downgrade(&zoom);
        motion.connect_motion(move |_, x, y| {
            if let Some(zoom) = moved.upgrade() {
                zoom.pointer.set((x, y));
            }
        });
        zoom.scroller.add_controller(motion);

        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        // Before the scrolling itself, which would take the wheel.
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        let turned = Rc::downgrade(&zoom);
        wheel.connect_scroll(move |wheel, _, down| {
            let Some(zoom) = turned
                .upgrade()
                .filter(|zoom| zoom.wheel_alone.get() || with_ctrl(wheel))
            else {
                return glib::Propagation::Proceed;
            };
            zoom.set_level_with_followers(next_level(
                zoom.level.get(),
                notches(down, wheel.unit()),
            ));
            glib::Propagation::Stop
        });
        zoom.scroller.add_controller(wheel);

        let pinch = gtk::GestureZoom::new();
        pinch.set_propagation_phase(gtk::PropagationPhase::Capture);
        let level_at_start = Rc::new(Cell::new(1.0));
        let (begun, start) = (Rc::downgrade(&zoom), level_at_start.clone());
        pinch.connect_begin(move |_, _| {
            if let Some(zoom) = begun.upgrade() {
                start.set(zoom.level.get());
            }
        });
        let pinched = Rc::downgrade(&zoom);
        pinch.connect_scale_changed(move |_, spread| {
            if let Some(zoom) = pinched.upgrade() {
                zoom.set_level_with_followers(pinched_level(level_at_start.get(), spread));
            }
        });
        zoom.scroller.add_controller(pinch);

        for (direction, adjustment) in zoom.adjustments().into_iter().enumerate() {
            let resized = Rc::downgrade(&zoom);
            adjustment.connect_changed(move |adjustment| {
                let Some(zoom) = resized.upgrade() else {
                    return;
                };
                let waiting = &zoom.anchors[direction];
                if let Some(anchor) = waiting.get()
                    && adjustment.upper() != anchor.length_before
                {
                    waiting.set(None);
                    adjustment.set_value(scrolled_to(anchor, adjustment.upper()));
                }
            });
        }
        zoom
    }

    /// Makes photos shown side by side, in rooms of the same size, zoom
    /// and move as one while `together` is set.
    pub fn link(zooms: &[Rc<Zoom>], together: &Rc<Cell<bool>>) {
        for (index, zoom) in zooms.iter().enumerate() {
            let others = zooms
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, other)| Rc::downgrade(other))
                .collect();
            zoom.linked.replace(Some(Linked {
                together: together.clone(),
                others,
            }));
            for (direction, adjustment) in zoom.adjustments().into_iter().enumerate() {
                let moved = Rc::downgrade(zoom);
                adjustment.connect_value_changed(move |adjustment| {
                    let Some(zoom) = moved.upgrade() else {
                        return;
                    };
                    // One that is there already tells nothing in turn, so
                    // that this ends.
                    for other in zoom.followers() {
                        other.adjustments()[direction].set_value(adjustment.value());
                    }
                });
            }
        }
    }

    /// The photos that follow this one now.
    fn followers(&self) -> Vec<Rc<Zoom>> {
        match &*self.linked.borrow() {
            Some(linked) if linked.together.get() => {
                linked.others.iter().filter_map(Weak::upgrade).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Has the wheel enlarge the photo without Ctrl: for a photo that is
    /// moved by dragging it.
    pub fn enlarge_with_the_wheel_alone(&self) {
        self.wheel_alone.set(true);
    }

    /// Makes the photo one notch larger or smaller around its middle, and
    /// those that follow it with it.
    pub fn step(&self, larger: bool) {
        self.pointer.set((
            f64::from(self.scroller.width()) / 2.0,
            f64::from(self.scroller.height()) / 2.0,
        ));
        let turned = if larger { -1.0 } else { 1.0 };
        self.set_level_with_followers(next_level(self.level.get(), turned));
    }

    /// Back to the photo fitting its room, and those that follow it too.
    pub fn fit(&self) {
        self.set_level_with_followers(1.0);
    }

    /// Lets the photo be moved by dragging it, once enlarged.
    pub fn move_by_dragging(self: &Rc<Zoom>) {
        let drag = gtk::GestureDrag::new();
        let from: Rc<Cell<(f64, f64)>> = Rc::default();
        let (begun, start) = (Rc::downgrade(self), from.clone());
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(zoom) = begun.upgrade() {
                let [across, down] = zoom.adjustments();
                start.set((across.value(), down.value()));
            }
        });
        let dragged = Rc::downgrade(self);
        drag.connect_drag_update(move |_, x, y| {
            if let Some(zoom) = dragged.upgrade() {
                let [across, down] = zoom.adjustments();
                across.set_value(from.get().0 - x);
                down.set_value(from.get().1 - y);
            }
        });
        self.scroller.add_controller(drag);
    }

    fn adjustments(&self) -> [gtk::Adjustment; 2] {
        [self.scroller.hadjustment(), self.scroller.vadjustment()]
    }

    /// Gives the photo a size, and the same around the same point to those
    /// beside it that follow it.
    fn set_level_with_followers(&self, level: f64) {
        self.set_level(level);
        for other in self.followers() {
            other.pointer.set(self.pointer.get());
            other.set_level(self.level.get());
        }
    }

    fn set_level(&self, level: f64) {
        if level == self.level.get() {
            return;
        }
        let pointer = self.pointer.get();
        for ((adjustment, pointer), waiting) in self
            .adjustments()
            .iter()
            .zip([pointer.0, pointer.1])
            .zip(&self.anchors)
        {
            // Sizes asked faster than the window lays the photo out: what
            // was under the pointer at the first is still what is to stay
            // there, and where the photo is scrolled to says nothing yet.
            // With the pointer elsewhere, it is another zoom.
            if waiting
                .get()
                .is_some_and(|anchor| anchor.pointer == pointer)
            {
                continue;
            }
            let length = adjustment.upper();
            waiting.set((length > 0.0).then(|| Anchor {
                part: (adjustment.value() + pointer) / length,
                pointer,
                length_before: length,
            }));
        }
        self.level.set(level);
        if level == 1.0 {
            self.picture.set_size_request(-1, -1);
        } else {
            self.picture.set_size_request(
                (f64::from(self.scroller.width()) * level) as i32,
                (f64::from(self.scroller.height()) * level) as i32,
            );
        }
    }

    /// Back to the photo fitting the window: for another photo.
    pub fn reset(&self) {
        for waiting in &self.anchors {
            waiting.set(None);
        }
        self.level.set(1.0);
        self.picture.set_size_request(-1, -1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_enlarges_up_and_shrinks_down_within_limits() {
        assert_eq!(next_level(1.0, -1.0), 1.25);
        assert_eq!(next_level(1.25, 1.0), 1.0);
        // Never smaller than what fits, never larger than the limit.
        assert_eq!(next_level(1.0, 1.0), 1.0);
        assert_eq!(next_level(7.5, -3.0), 8.0);
    }

    #[test]
    fn a_trackpad_enlarges_little_by_little_and_a_wheel_by_notches() {
        assert_eq!(notches(-1.0, gdk::ScrollUnit::Wheel), -1.0);
        // Five pixels of a trackpad are a tenth of a notch.
        assert_eq!(notches(-5.0, gdk::ScrollUnit::Surface), -0.1);
        let level = next_level(1.0, notches(-5.0, gdk::ScrollUnit::Surface));
        assert!(level > 1.0 && level < 1.03);
    }

    #[test]
    fn two_fingers_enlarge_by_how_far_apart_they_go_within_limits() {
        assert_eq!(pinched_level(2.0, 1.5), 3.0);
        assert_eq!(pinched_level(2.0, 0.1), 1.0);
        assert_eq!(pinched_level(4.0, 5.0), 8.0);
    }

    #[test]
    fn what_was_under_the_pointer_stays_under_it() {
        // A photo 1000 wide, scrolled to 200, pointer 300 from the edge:
        // the pointer is on its middle.
        let anchor = Anchor {
            part: 0.5,
            pointer: 300.0,
            length_before: 1000.0,
        };
        // Twice as long, its middle is at 1000: 300 from the edge when
        // scrolled to 700.
        assert_eq!(scrolled_to(anchor, 2000.0), 700.0);
    }
}
