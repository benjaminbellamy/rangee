//! A photo that fills the screen and moves slowly over it: it comes closer,
//! goes away or slides, towards the faces when they are known.

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};

/// How much larger than needed to fill the screen a photo gets.
const CLOSER: f64 = 1.25;
/// How much larger a photo that slides is: this leaves room to slide.
const TO_SLIDE: f64 = 1.15;
/// A photo of which less than this fits on the screen always slides:
/// otherwise most of it would never be seen.
const MUCH_HIDDEN: f64 = 0.6;
/// How far a photo slides at most, as a part of the screen. Further, it
/// would go too fast to be looked at.
const FURTHEST: f64 = 0.5;
/// The room kept around the faces, as a part of what they take.
const AROUND_FACES: f64 = 1.3;

/// Where a face is in its photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// The tip of its nose, from 0 to 1 across and down.
    pub x: f64,
    pub y: f64,
    /// As a part of the longer side of the photo.
    pub width: f64,
}

/// What is seen of a photo: the place in the middle of the screen, from 0
/// to 1 across and down, and how much larger than needed to fill the screen
/// the photo is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    at: [f64; 2],
    zoom: f64,
}

/// How large a photo is drawn for it to fill the screen, no more.
fn filling(photo: [f64; 2], screen: [f64; 2]) -> f64 {
    (screen[0] / photo[0]).max(screen[1] / photo[1])
}

/// What part of the photo is seen across and down, at this zoom.
fn seen(photo: [f64; 2], screen: [f64; 2], zoom: f64) -> [f64; 2] {
    let scale = filling(photo, screen) * zoom;
    [0, 1].map(|way| screen[way] / (photo[way] * scale))
}

/// The nearest to `at` that leaves no edge of the photo on the screen.
fn within(at: [f64; 2], seen: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|way| {
        let half = (seen[way] / 2.0).min(0.5);
        at[way].clamp(half, 1.0 - half)
    })
}

/// The middle of the faces, and what part of the photo they take with some
/// room around them.
fn around(faces: &[Face], photo: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    let longer = photo[0].max(photo[1]);
    let sides = [0, 1].map(|way| {
        let ends = faces.iter().map(|face| {
            let nose = [face.x, face.y][way];
            // About as much each way from the nose, hair and chin included.
            let half = face.width * longer / photo[way] * [0.5, 0.8][way];
            (nose - half, nose + half)
        });
        ends.reduce(|(low, high), (first, last)| (low.min(first), high.max(last)))
    });
    let [Some(across), Some(down)] = sides else {
        return None;
    };
    Some((
        [across, down].map(|(low, high)| (low + high) / 2.0),
        [across, down].map(|(low, high)| (high - low) * AROUND_FACES),
    ))
}

/// How a photo moves: what is seen of it first and last. `turn` changes the
/// move from one photo to the next.
fn moves(photo: [f64; 2], screen: [f64; 2], faces: &[Face], turn: usize) -> [View; 2] {
    let whole = seen(photo, screen, 1.0);
    let faces = around(faces, photo);
    let target = faces.map_or([0.5, 0.5], |(middle, _)| middle);
    // Coming closer is not to push some of the faces out.
    let closest = faces.map_or(CLOSER, |(_, taken)| {
        (whole[0] / taken[0])
            .min(whole[1] / taken[1])
            .clamp(1.0, CLOSER)
    });
    let much_hidden = whole[0].min(whole[1]) < MUCH_HIDDEN;
    if !much_hidden && turn % 3 != 2 {
        let views = [1.0, closest].map(|zoom| View {
            at: within(target, seen(photo, screen, zoom)),
            zoom,
        });
        return match turn % 3 {
            0 => views,
            _ => [views[1], views[0]],
        };
    }
    let zoom = match much_hidden {
        true => 1.0,
        false => TO_SLIDE,
    };
    let shown = seen(photo, screen, zoom);
    // Along the side with the most to discover.
    let hidden = [0, 1].map(|way| (1.0 - shown[way]) / shown[way]);
    let way = usize::from(hidden[1] > hidden[0]);
    let far = (1.0 - shown[way]).min(shown[way] * FURTHEST);
    let mut last = within(target, shown);
    let mut first = last;
    // From the side with the most room; without faces, from one side then
    // from the other, by the middle.
    let from_start = match faces {
        Some(_) => last[way] > 0.5,
        None => turn.is_multiple_of(2),
    };
    let back = if from_start { -far } else { far };
    if faces.is_none() {
        last[way] -= back / 2.0;
    }
    first[way] = last[way] + back;
    [first, last].map(|at| View {
        at: within(at, shown),
        zoom,
    })
}

/// Where the photo is drawn, `done` being how much of its move is done from
/// 0 to 1: left, top, width and height.
fn moving(
    photo: [f64; 2],
    screen: [f64; 2],
    faces: &[Face],
    turn: usize,
    done: f64,
) -> ([f64; 2], [f64; 2]) {
    let [first, last] = moves(photo, screen, faces, turn);
    let between = |first: f64, last: f64| first + (last - first) * done;
    let scale = filling(photo, screen) * between(first.zoom, last.zoom);
    let size = photo.map(|side| side * scale);
    let corner =
        [0, 1].map(|way| screen[way] / 2.0 - between(first.at[way], last.at[way]) * size[way]);
    (corner, size)
}

/// Where the photo is drawn to fill a place, with the faces in it.
pub fn framed(photo: [f64; 2], place: [f64; 2], faces: &[Face]) -> ([f64; 2], [f64; 2]) {
    let scale = filling(photo, place);
    let size = photo.map(|side| side * scale);
    let target = around(faces, photo).map_or([0.5, 0.5], |(middle, _)| middle);
    let at = within(target, seen(photo, place, 1.0));
    (
        [0, 1].map(|way| place[way] / 2.0 - at[way] * size[way]),
        size,
    )
}

/// Where the photo is drawn to be seen whole.
fn still(photo: [f64; 2], screen: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let scale = (screen[0] / photo[0]).min(screen[1] / photo[1]);
    let size = photo.map(|side| side * scale);
    ([0, 1].map(|way| (screen[way] - size[way]) / 2.0), size)
}

/// How a photo is to move.
pub struct Move {
    pub faces: Vec<Face>,
    pub turn: usize,
    /// In seconds.
    pub lasts: f64,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Frame {
        pub photo: RefCell<Option<gdk::Texture>>,
        /// `None` for a photo that stays whole and still.
        pub moves: RefCell<Option<Move>>,
        /// For how many seconds it moved.
        pub moved: Cell<f64>,
        /// When it was last drawn, in microseconds, while it moves.
        pub last: Cell<Option<i64>>,
        pub paused: Cell<bool>,
        pub ticking: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Frame {
        const NAME: &'static str = "RangeeSlideshowFrame";
        type Type = super::Frame;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Frame {}

    impl WidgetImpl for Frame {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let photo = self.photo.borrow();
            let widget = self.obj();
            let screen = [widget.width(), widget.height()].map(f64::from);
            let Some(photo) = photo.as_ref().filter(|_| screen[0] * screen[1] > 0.0) else {
                return;
            };
            let sides = [photo.width(), photo.height()].map(f64::from);
            let (corner, size) = match &*self.moves.borrow() {
                Some(Move { faces, turn, lasts }) => {
                    let done = (self.moved.get() / lasts).min(1.0);
                    moving(sides, screen, faces, *turn, done)
                }
                None => still(sides, screen),
            };
            let [x, y, width, height] =
                [corner[0], corner[1], size[0], size[1]].map(|side| side as f32);
            let whole = graphene::Rect::new(0.0, 0.0, screen[0] as f32, screen[1] as f32);
            snapshot.push_clip(&whole);
            let place = graphene::Rect::new(x, y, width, height);
            snapshot.append_scaled_texture(photo, gsk::ScalingFilter::Linear, &place);
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    /// One photo on the whole screen, still or moving.
    pub struct Frame(ObjectSubclass<imp::Frame>) @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Frame {
    pub fn new() -> Frame {
        glib::Object::new()
    }

    pub fn show(&self, photo: &gdk::Texture, moves: Option<Move>) {
        let frame = self.imp();
        frame.photo.replace(Some(photo.clone()));
        frame.moves.replace(moves);
        frame.moved.set(0.0);
        self.queue_draw();
        self.go_on();
    }

    pub fn set_paused(&self, paused: bool) {
        self.imp().paused.set(paused);
        self.go_on();
    }

    fn moves_now(&self) -> bool {
        let frame = self.imp();
        let left = frame.moves.borrow().as_ref().map(|moves| moves.lasts);
        !frame.paused.get() && left.is_some_and(|lasts| frame.moved.get() < lasts)
    }

    /// Has the photo drawn again and again, only for as long as it moves.
    fn go_on(&self) {
        let frame = self.imp();
        if !self.moves_now() || frame.ticking.replace(true) {
            return;
        }
        self.add_tick_callback(|this, clock| {
            let frame = this.imp();
            if !this.moves_now() {
                frame.last.set(None);
                frame.ticking.set(false);
                return glib::ControlFlow::Break;
            }
            let now = clock.frame_time();
            if let Some(last) = frame.last.replace(Some(now)) {
                let passed = (now - last) as f64 / 1_000_000.0;
                frame.moved.set(frame.moved.get() + passed);
                this.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f64; 2] = [1920.0, 1080.0];
    const LYING: [f64; 2] = [3000.0, 2000.0];
    const STANDING: [f64; 2] = [2000.0, 3000.0];

    fn face(x: f64, y: f64) -> Face {
        Face { x, y, width: 0.1 }
    }

    /// What is on the screen of a place of the photo, from 0 to 1.
    fn on_screen(photo: [f64; 2], faces: &[Face], turn: usize, done: f64, at: [f64; 2]) -> bool {
        let (corner, size) = moving(photo, SCREEN, faces, turn, done);
        (0..2).all(|way| {
            let there = corner[way] + at[way] * size[way];
            (-0.01..=SCREEN[way] + 0.01).contains(&there)
        })
    }

    #[test]
    fn the_photo_always_fills_the_screen() {
        let faces = [
            vec![],
            vec![face(0.02, 0.05)],
            vec![face(0.9, 0.95)],
            vec![face(0.1, 0.2), face(0.9, 0.8)],
        ];
        for photo in [LYING, STANDING, [9000.0, 1500.0], [800.0, 800.0]] {
            for faces in &faces {
                for turn in 0..6 {
                    for done in [0.0, 0.3, 0.7, 1.0] {
                        let (corner, size) = moving(photo, SCREEN, faces, turn, done);
                        for way in 0..2 {
                            assert!(corner[way] <= 0.01, "{photo:?} {faces:?} {turn} {done}");
                            assert!(corner[way] + size[way] >= SCREEN[way] - 0.01);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_photo_moves_and_not_all_the_same_way() {
        for photo in [LYING, STANDING] {
            for turn in 0..6 {
                let [first, last] = moves(photo, SCREEN, &[], turn);
                assert_ne!(first, last);
            }
        }
        let zooms = [0, 1, 2].map(|turn| {
            let [first, last] = moves(LYING, SCREEN, &[], turn);
            last.zoom.total_cmp(&first.zoom) as i8
        });
        assert_eq!(zooms, [1, -1, 0]);
    }

    #[test]
    fn a_photo_goes_towards_the_faces_and_keeps_them_all() {
        let one = [face(0.8, 0.3)];
        let [first, last] = moves(LYING, SCREEN, &one, 0);
        assert!(last.at[0] > first.at[0] && last.at[1] < 0.5);
        // More of this photo is hidden above and below than at the sides:
        // it slides up to the face.
        let [first, last] = moves(LYING, SCREEN, &one, 2);
        assert!(last.at[1] < first.at[1]);
        let several = [face(0.15, 0.4), face(0.85, 0.5)];
        for turn in 0..2 {
            for done in [0.0, 0.5, 1.0] {
                for face in several {
                    assert!(on_screen(LYING, &several, turn, done, [face.x, face.y]));
                }
            }
        }
    }

    #[test]
    fn a_standing_photo_slides_up_or_down_and_ends_on_the_face() {
        let faces = [face(0.5, 0.2)];
        for turn in 0..3 {
            let [first, last] = moves(STANDING, SCREEN, &faces, turn);
            assert_eq!(first.zoom, last.zoom);
            assert!(first.at[1] > last.at[1]);
            assert!(on_screen(STANDING, &faces, turn, 1.0, [0.5, 0.2]));
        }
    }

    #[test]
    fn a_photo_fills_its_place_with_the_face_in_it() {
        let (corner, size) = framed(STANDING, [800.0, 900.0], &[face(0.5, 0.1)]);
        assert_eq!((corner, size), ([0.0, 0.0], [800.0, 1200.0]));
        let (corner, _) = framed(STANDING, [800.0, 900.0], &[]);
        assert_eq!(corner, [0.0, -150.0]);
    }

    #[test]
    fn a_still_photo_is_seen_whole() {
        assert_eq!(still(LYING, SCREEN), ([150.0, 0.0], [1620.0, 1080.0]));
    }
}
