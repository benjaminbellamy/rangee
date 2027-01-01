//! A grid that photos fill together. Others take their place one by one,
//! here and there. A photo takes one square or several, and always the place
//! of whole photos: none is ever seen half covered.
//!
//! The height of the screen is the unit of all measures here.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};

use crate::heading::{Lines, Title};
use crate::moving::framed;
use crate::slideshow::Read;

/// The space between two photos.
const GAP: f64 = 0.008;
/// How wide the title is at most.
const TITLE: f64 = 1.2;
/// How many squares a photo may take, across and down.
const SPANS: [[usize; 2]; 6] = [[1, 1], [2, 2], [1, 2], [2, 1], [1, 3], [3, 1]];
const BIG: [usize; 2] = [2, 2];
/// How much of a photo is to be seen at least where it stands.
const LEAST_SEEN: f64 = 0.7;
/// Among how many of the next photos one is looked for that suits a place.
const TOGETHER: usize = 9;
/// How many changes are worked out ahead, and kept to go back.
const AHEAD: usize = 6;
const BEHIND: usize = 6;
/// How many other changes there are at least before a photo that came leaves.
const STAYS: usize = 3;
/// How many photos may have the same squares one after the other, when they
/// are several: then the layout changes.
const TURNS: usize = 2;
/// How many times photos are laid out by chance before giving up.
const TRIES: usize = 40;
/// How many seconds a photo takes to slide into its place.
const SLIDES: f64 = 0.8;
/// How many seconds there are between the first photos.
const FIRST: f64 = 0.35;

/// How many squares the grid has across and down. With few photos it has
/// less: none is to be seen twice at once, and one is to be left to come.
fn squares(photos: usize) -> usize {
    match photos {
        0..=4 => 1,
        5..=9 => 2,
        _ => 3,
    }
}

/// A photo and the squares it takes: the first one, and how many across and
/// down.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tile {
    photo: usize,
    at: [usize; 2],
    span: [usize; 2],
    /// The side it slides from, as the way to go across and down.
    from: [f64; 2],
    /// How many photos had these very squares one after the other, with it.
    turn: usize,
}

/// Some squares of the grid, that make a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    at: [usize; 2],
    span: [usize; 2],
}

impl Area {
    fn holds(&self, other: &Area) -> bool {
        (0..2).all(|way| {
            self.at[way] <= other.at[way]
                && other.at[way] + other.span[way] <= self.at[way] + self.span[way]
        })
    }

    fn meets(&self, other: &Area) -> bool {
        (0..2).all(|way| {
            self.at[way] < other.at[way] + other.span[way]
                && other.at[way] < self.at[way] + self.span[way]
        })
    }

    /// From left to right, then down.
    fn squares(&self) -> Vec<[usize; 2]> {
        let [across, down] = [0, 1].map(|way| self.at[way]..self.at[way] + self.span[way]);
        down.flat_map(|down| across.clone().map(move |across| [across, down]))
            .collect()
    }

    /// Where it is on the screen: its corner and its size.
    fn on(&self, squares: usize, screen: f64) -> ([f64; 2], [f64; 2]) {
        let side = [screen, 1.0].map(|whole| (whole + GAP) / squares as f64);
        (
            [0, 1].map(|way| self.at[way] as f64 * side[way]),
            [0, 1].map(|way| self.span[way] as f64 * side[way] - GAP),
        )
    }
}

impl Tile {
    /// Whether another photo may have the same squares after it.
    fn may_be_replaced(&self) -> bool {
        self.span == [1, 1] || self.turn < TURNS
    }

    fn area(&self) -> Area {
        Area {
            at: self.at,
            span: self.span,
        }
    }
}

/// Photos that take the place of others.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    gone: Vec<Tile>,
    come: Vec<Tile>,
}

impl Change {
    fn apply(&self, tiles: &mut Vec<Tile>) {
        tiles.retain(|tile| !self.gone.contains(tile));
        tiles.extend(&self.come);
    }

    fn undo(&self, tiles: &mut Vec<Tile>) {
        tiles.retain(|tile| !self.come.contains(tile));
        tiles.extend(&self.gone);
    }
}

/// Gives a number drawn by chance below the one given.
type Chance<'a> = &'a mut dyn FnMut(usize) -> usize;

fn any<T: Copy>(among: &[T], chance: Chance) -> Option<T> {
    (!among.is_empty()).then(|| among[chance(among.len())])
}

/// A side of the screen, by chance.
fn a_side(chance: Chance) -> [f64; 2] {
    [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]][chance(4)]
}

/// The grid as it changes, worked out in advance.
struct Course {
    squares: usize,
    screen: f64,
    /// The photos that can come, the next one first. Those that came are at
    /// the end.
    next: VecDeque<usize>,
    /// What the grid holds after all the changes, the latest last.
    tiles: Vec<Tile>,
    changes: Vec<Change>,
}

impl Course {
    fn new(photos: VecDeque<usize>, screen: f64) -> Course {
        Course {
            squares: squares(photos.len()),
            screen,
            next: photos,
            tiles: Vec::new(),
            changes: Vec::new(),
        }
    }

    /// How a photo may stand: without too much of it hidden. It never takes
    /// the whole grid, unless this one has a single square.
    fn spans(&self, ratio: f64) -> Vec<[usize; 2]> {
        let whole = [self.squares; 2];
        let spans = SPANS.into_iter().filter(|span| {
            let (_, size) = Area {
                at: [0, 0],
                span: *span,
            }
            .on(self.squares, self.screen);
            let place = size[0] / size[1];
            let fits = span.iter().all(|side| *side <= self.squares);
            let seen = (place / ratio).min(ratio / place);
            fits && (*span != whole || self.squares == 1) && seen >= LEAST_SEEN
        });
        spans.collect()
    }

    fn places(&self, span: [usize; 2]) -> Vec<Area> {
        let last = span.map(|side| self.squares - side);
        (0..=last[1])
            .flat_map(|down| (0..=last[0]).map(move |across| [across, down]))
            .map(|at| Area { at, span })
            .collect()
    }

    /// Fills squares, told from left to right then down, with some of these
    /// photos, but not all with one. `None` when none was found that suit
    /// them.
    fn fill(
        &self,
        squares: &[[usize; 2]],
        photos: &[(usize, f64)],
        chance: Chance,
    ) -> Option<Vec<Tile>> {
        'tries: for _ in 0..TRIES {
            let mut tiles: Vec<Tile> = Vec::new();
            let mut free = squares.to_vec();
            let mut left = photos.to_vec();
            while let Some(at) = free.first().copied() {
                let big = tiles.iter().any(|tile| tile.span == BIG);
                let found = left.iter().enumerate().find_map(|(index, (photo, ratio))| {
                    let mut spans = self.spans(*ratio);
                    spans.retain(|span| {
                        let taken = Area { at, span: *span }.squares();
                        taken.iter().all(|square| free.contains(square))
                            && (taken.len() < squares.len() || taken.len() == 1)
                            && !(big && *span == BIG)
                    });
                    any(&spans, chance).map(|span| (index, *photo, span))
                });
                let Some((index, photo, span)) = found else {
                    continue 'tries;
                };
                left.remove(index);
                let from = a_side(chance);
                let tile = Tile {
                    photo,
                    at,
                    span,
                    from,
                    turn: 1,
                };
                let taken = tile.area().squares();
                free.retain(|square| !taken.contains(square));
                tiles.push(tile);
            }
            return Some(tiles);
        }
        None
    }

    /// Puts one of these photos, that suits it, in a large place that is met
    /// by no photo to be `kept`, and others around it for all the squares
    /// of those that leave to be taken.
    fn large(&self, photos: &[(usize, f64)], kept: &[Area], chance: Chance) -> Option<Vec<Tile>> {
        let suits = |(_, ratio): &(usize, f64)| self.spans(*ratio).contains(&BIG);
        let index = photos.iter().position(suits)?;
        let mut others = photos.to_vec();
        let (photo, _) = others.remove(index);
        let mut areas = self.places(BIG);
        while !areas.is_empty() {
            let area = areas.swap_remove(chance(areas.len()));
            if kept.iter().any(|kept| kept.meets(&area)) {
                continue;
            }
            let around: Vec<[usize; 2]> = if self.tiles.is_empty() {
                self.places([1, 1]).iter().map(|square| square.at).collect()
            } else {
                let met = self.tiles.iter().filter(|tile| tile.area().meets(&area));
                met.flat_map(|tile| tile.area().squares()).collect()
            };
            let inside = area.squares();
            let mut around: Vec<[usize; 2]> = around
                .into_iter()
                .filter(|square| !inside.contains(square))
                .collect();
            around.sort_unstable_by_key(|[across, down]| (*down, *across));
            // One large photo is enough.
            if let Some(mut tiles) = self.fill(&around, &others, chance)
                && tiles.iter().all(|tile| tile.span != BIG)
            {
                tiles.push(Tile {
                    photo,
                    at: area.at,
                    span: area.span,
                    from: a_side(chance),
                    turn: 1,
                });
                return Some(tiles);
            }
        }
        None
    }

    /// Works out the next change, or the first ones. Tells which photos must
    /// be read before, if any.
    fn extend(&mut self, known: &[Option<Known>], chance: Chance) -> Vec<usize> {
        self.next
            .retain(|photo| known[*photo] != Some(Known::Unreadable));
        let shown = |photo: &usize| self.tiles.iter().any(|tile| tile.photo == *photo);
        let soon = self
            .next
            .iter()
            .filter(|photo| !shown(photo))
            .take(TOGETHER);
        let mut photos = Vec::new();
        let mut unread = Vec::new();
        for photo in soon {
            match known[*photo] {
                Some(Known::Ratio(ratio)) => photos.push((*photo, ratio)),
                _ => unread.push(*photo),
            }
        }
        if !unread.is_empty() || photos.is_empty() {
            return unread;
        }
        if self.tiles.is_empty() {
            // Fewer may be readable than there seemed to be.
            self.squares = self.squares.min(squares(self.next.len()));
            for tile in self.first(&photos, chance) {
                self.add(Change {
                    gone: Vec::new(),
                    come: vec![tile],
                });
            }
        } else {
            let change = self.change(&photos, chance);
            self.add(change);
        }
        unread
    }

    fn add(&mut self, change: Change) {
        for tile in &change.come {
            self.next.retain(|photo| *photo != tile.photo);
            self.next.push_back(tile.photo);
        }
        change.apply(&mut self.tiles);
        self.changes.push(change);
    }

    /// The photos that fill the grid first, in the order they come.
    fn first(&self, photos: &[(usize, f64)], chance: Chance) -> Vec<Tile> {
        let whole = Area {
            at: [0, 0],
            span: [self.squares; 2],
        };
        let found = match self.large(photos, &[], chance) {
            Some(tiles) => Some(tiles),
            None => self.fill(&whole.squares(), photos, chance),
        };
        let mut tiles = found.unwrap_or_else(|| {
            // None suits: one in each square, whatever is hidden of it.
            let squares = self.places([1, 1]).into_iter().zip(photos);
            let tile = |(square, (photo, _)): (Area, &(usize, f64))| Tile {
                photo: *photo,
                at: square.at,
                span: square.span,
                from: a_side(chance),
                turn: 1,
            };
            squares.map(tile).collect()
        });
        let mut mixed = Vec::new();
        while !tiles.is_empty() {
            mixed.push(tiles.swap_remove(chance(tiles.len())));
        }
        mixed
    }

    /// Where the photos are that came not long ago, and stay for a while:
    /// those of the last changes, and half of all at least.
    fn recent(&self) -> Vec<Area> {
        let mut recent = Vec::new();
        for (before, change) in self.changes.iter().rev().enumerate() {
            let there = change.come.iter().filter(|tile| self.tiles.contains(tile));
            let there: Vec<Area> = there.map(Tile::area).collect();
            let enough = before >= STAYS && 2 * recent.len() >= self.tiles.len();
            // One is always to give its place.
            if enough || recent.len() + there.len() >= self.tiles.len() {
                break;
            }
            recent.extend(there);
        }
        recent
    }

    /// Finds a place for the first of these photos that has one: that of
    /// one photo, of several, or with others that of a larger one.
    fn change(&self, photos: &[(usize, f64)], chance: Chance) -> Change {
        let recent = self.recent();
        let any_big = self.tiles.iter().any(|tile| tile.span == BIG);
        if !any_big
            && chance(3) != 0
            && let Some(come) = self.large(photos, &recent, chance)
        {
            return self.in_place_of(come);
        }
        // Most often the layout changes, with the first photo that lets it.
        let other_layout = (chance(5) != 0).then_some(true);
        let passes = other_layout.into_iter().chain([false]);
        let tried = passes.flat_map(|other| photos.iter().map(move |photo| (other, photo)));
        for (other_layout, (photo, ratio)) in tried {
            let (mut same, mut larger) = (Vec::new(), Vec::new());
            for area in self
                .spans(*ratio)
                .into_iter()
                .flat_map(|span| self.places(span))
            {
                let mut met = self.tiles.iter().filter(|tile| tile.area().meets(&area));
                let whole = met.clone().all(|tile| area.holds(&tile.area()));
                let another = |tile: &Tile| tile.span == BIG && !area.holds(&tile.area());
                if !whole
                    || met.any(|tile| recent.contains(&tile.area()))
                    || (area.span == BIG && self.tiles.iter().any(another))
                {
                    continue;
                }
                match self.tiles.iter().find(|tile| tile.area() == area) {
                    Some(tile) if tile.may_be_replaced() => same.push(area),
                    Some(_) => {}
                    None => larger.push(area),
                }
            }
            let apart: Vec<Vec<Tile>> = self
                .tiles
                .iter()
                .enumerate()
                .filter(|(_, tile)| !recent.contains(&tile.area()))
                // A large photo stays longer than the others.
                .filter(|(age, tile)| match tile.span {
                    [1, 1] => false,
                    BIG => *age == 0 || !tile.may_be_replaced(),
                    _ => true,
                })
                .map(|(_, tile)| tile)
                .filter_map(|tile| self.fill(&tile.area().squares(), photos, chance))
                .collect();
            let kinds: &[usize] = match (other_layout, chance(2)) {
                (true, 0) => &[1, 2],
                (true, _) => &[2, 1],
                (false, 0) => &[0, 1, 2],
                (false, _) => &[0, 2, 1],
            };
            for &kind in kinds {
                let among = [&same, &larger];
                let come = match among.get(kind) {
                    Some(areas) => any(areas, chance).map(|area| {
                        vec![Tile {
                            photo: *photo,
                            at: area.at,
                            span: area.span,
                            from: a_side(chance),
                            turn: 1,
                        }]
                    }),
                    None if apart.is_empty() => None,
                    None => Some(apart[chance(apart.len())].clone()),
                };
                if let Some(come) = come {
                    return self.in_place_of(come);
                }
            }
        }
        // None suits any place: one takes the oldest, whatever is hidden.
        let may = |tile: &&Tile| tile.may_be_replaced();
        let oldest = *self.tiles.iter().find(may).unwrap_or(&self.tiles[0]);
        self.in_place_of(vec![Tile {
            photo: photos[0].0,
            from: a_side(chance),
            ..oldest
        }])
    }

    fn in_place_of(&self, mut come: Vec<Tile>) -> Change {
        for tile in &mut come {
            let mut there = self.tiles.iter();
            let before = there.find(|before| before.area() == tile.area());
            tile.turn = before.map_or(1, |before| before.turn + 1);
        }
        let covered = |tile: &&Tile| come.iter().any(|new| new.area().meets(&tile.area()));
        Change {
            gone: self.tiles.iter().filter(covered).copied().collect(),
            come,
        }
    }
}

/// What is known of a photo before it has a place.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Known {
    /// How many times wider than high it is.
    Ratio(f64),
    Unreadable,
}

/// What a mosaic is made of.
pub struct Play {
    pub paths: Vec<PathBuf>,
    /// The photo that comes first.
    pub first: usize,
    /// How long a photo stays in the other modes.
    pub seconds: f64,
    pub title: Title,
}

/// A change under way: how much of it is done, from 0 to 1.
#[derive(Clone, Copy)]
struct Moving {
    forward: bool,
    done: f64,
}

/// A mosaic that plays.
struct Playing {
    first: usize,
    seconds: f64,
    title: Option<Title>,
    /// Made once the screen is known.
    course: Option<Course>,
    /// What is seen, the change under way included, and how many changes
    /// that is.
    tiles: Vec<Tile>,
    changed: usize,
    known: Vec<Option<Known>>,
    photos: HashMap<usize, Read>,
    asked: HashSet<usize>,
    ask: mpsc::Sender<usize>,
    moving: Option<Moving>,
    /// For how many seconds nothing came.
    still: f64,
    last: Option<i64>,
}

impl Playing {
    /// Works out what comes next, asks for the photos needed soon and lets
    /// go of the others.
    fn prepare(&mut self, screen: f64) {
        let same = |course: &Course| (course.screen - screen).abs() < 0.001;
        if !self.course.as_ref().is_some_and(same) {
            let count = self.known.len();
            let photos = (0..count).map(|step| (self.first + step) % count);
            self.course = Some(Course::new(photos.collect(), screen));
            self.tiles.clear();
            self.changed = 0;
            self.moving = None;
        }
        let Some(course) = &mut self.course else {
            return;
        };
        let mut wanted = HashSet::new();
        if course.changes.len() < self.changed + AHEAD {
            let mut chance = |below: usize| glib::random_int_range(0, below as i32) as usize;
            wanted.extend(course.extend(&self.known, &mut chance));
        }
        let near = course.changes.iter().take(self.changed + 2 * AHEAD);
        let near = near.skip(self.changed.saturating_sub(BEHIND));
        let near = near.flat_map(|change| change.gone.iter().chain(&change.come));
        wanted.extend(near.chain(&self.tiles).map(|tile| tile.photo));
        // Those read and without a place yet are about to have one.
        let soon: HashSet<usize> = course.next.iter().take(TOGETHER).copied().collect();
        self.photos
            .retain(|photo, _| wanted.contains(photo) || soon.contains(photo));
        for photo in wanted {
            if !self.photos.contains_key(&photo) && self.asked.insert(photo) {
                self.ask
                    .send(photo)
                    .expect("the reading thread lives as long as the mosaic");
            }
        }
    }

    fn changes(&self) -> &[Change] {
        self.course.as_ref().map_or(&[], |course| &course.changes)
    }

    /// Goes to the next change, or back before the last one, when that is
    /// possible.
    fn go(&mut self, forward: bool) {
        // The one under way is done at once.
        self.end();
        if forward {
            let Some(next) = self.changes().get(self.changed).cloned() else {
                return;
            };
            if !next
                .come
                .iter()
                .all(|tile| self.photos.contains_key(&tile.photo))
            {
                return;
            }
            next.apply(&mut self.tiles);
            self.changed += 1;
        } else if self.changed <= 1 {
            return;
        }
        self.still = 0.0;
        self.moving = Some(Moving { forward, done: 0.0 });
    }

    fn end(&mut self) {
        if let Some(moving) = self.moving.take()
            && !moving.forward
        {
            self.changed -= 1;
            let last = self.changes()[self.changed].clone();
            last.undo(&mut self.tiles);
        }
    }

    fn pass(&mut self, passed: f64, paused: bool) {
        let between = self.between();
        if let Some(moving) = &mut self.moving {
            moving.done += passed / SLIDES.min(between * 0.8);
            if moving.done >= 1.0 {
                self.end();
            }
        }
        if !paused {
            self.still += passed;
            if self.still >= between {
                self.go(true);
            }
        }
    }

    /// Tells whether several photos just came: with the last change, or one
    /// after the other as the grid filled.
    fn came_together(&self) -> bool {
        let last = self.changed.checked_sub(1);
        last.is_some_and(|last| {
            let last = &self.changes()[last];
            last.come.len() > 1 || last.gone.is_empty()
        })
    }

    /// How many seconds there are between two changes.
    fn between(&self) -> f64 {
        let next = self.changes().get(self.changed);
        // Nothing leaves as the grid fills.
        let fills = next.map_or(self.changed == 0, |next| next.gone.is_empty());
        match (fills, self.changed, &self.title) {
            // The title is to be read first.
            (true, 0, Some(_)) => self.seconds.min(3.0),
            (true, ..) => FIRST,
            // Those that came together are to be looked at.
            _ if self.came_together() => self.seconds,
            // Several photos are seen at once: they need not all wait for
            // as long as one that is alone.
            _ if self
                .course
                .as_ref()
                .is_some_and(|course| course.squares > 1) =>
            {
                self.seconds / 2.0
            }
            _ => self.seconds,
        }
    }

    /// The photos to draw, in order, each with how far in its place it is
    /// from 0 to 1; and how much of the title is seen.
    fn seen(&self) -> (Vec<(Tile, f64)>, f64) {
        let done = self.moving.map_or(1.0, |moving| match moving.forward {
            true => moving.done,
            false => 1.0 - moving.done,
        });
        // Fast at first, then slower.
        let there = 1.0 - (1.0 - done.clamp(0.0, 1.0)).powi(3);
        let last = match self.moving {
            Some(_) => self
                .changed
                .checked_sub(1)
                .map(|last| &self.changes()[last]),
            None => None,
        };
        let comes = |tile: &Tile| last.is_some_and(|last| last.come.contains(tile));
        let mut seen: Vec<(Tile, f64)> = Vec::new();
        seen.extend(
            last.iter()
                .flat_map(|last| &last.gone)
                .map(|tile| (*tile, 1.0)),
        );
        let stay = self.tiles.iter().filter(|tile| !comes(tile));
        seen.extend(stay.map(|tile| (*tile, 1.0)));
        let come = self.tiles.iter().filter(|tile| comes(tile));
        seen.extend(come.map(|tile| (*tile, there)));
        let title = match self.changed {
            0 => 1.0,
            1 => 1.0 - there,
            _ => 0.0,
        };
        (seen, title)
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Mosaic {
        pub(super) playing: RefCell<Option<Playing>>,
        pub paused: Cell<bool>,
        pub ticking: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Mosaic {
        const NAME: &'static str = "RangeeMosaic";
        type Type = super::Mosaic;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Mosaic {}

    impl WidgetImpl for Mosaic {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let height = f64::from(widget.height());
            let playing = self.playing.borrow();
            let Some(playing) = playing.as_ref() else {
                return;
            };
            let (seen, title_seen) = playing.seen();
            if let Some(title) = playing.title.as_ref().filter(|_| title_seen > 0.0) {
                snapshot.push_opacity(title_seen);
                let lines = Lines::new(&*widget, title, 0.13 * height, TITLE * height);
                let y = (height - lines.size[1]) / 2.0;
                lines.draw(snapshot, [0.1 * height, y], &gdk::RGBA::WHITE);
                snapshot.pop();
            }
            let Some(course) = &playing.course else {
                return;
            };
            for (tile, there) in seen {
                if let Some(photo) = playing.photos.get(&tile.photo) {
                    let (at, size) = tile.area().on(course.squares, course.screen);
                    let place = [at, size].map(|sides| sides.map(|side| side * height));
                    let away = tile.from.map(|way| way * (1.0 - there));
                    draw(snapshot, photo, place, away, GAP * height);
                }
            }
        }
    }
}

/// Draws a photo in its place, a corner and a size, or on its way to it:
/// `away` is how far, as a part of that size, and `border` how wide the
/// space around it is.
fn draw(snapshot: &gtk::Snapshot, photo: &Read, place: [[f64; 2]; 2], away: [f64; 2], border: f64) {
    let rect = |at: [f64; 2], size: [f64; 2]| {
        let [x, y, wide, high] = [at[0], at[1], size[0], size[1]].map(|side| side as f32);
        graphene::Rect::new(x, y, wide, high)
    };
    let [at, size] = place;
    let sides = [photo.picture.width(), photo.picture.height()].map(f64::from);
    let (corner, whole) = framed(sides, size, &photo.faces);
    // From where nothing of it is seen yet, the space around it included.
    let moved = [0, 1].map(|way| at[way] + away[way] * (size[way] + 2.0 * border));
    let around = |at: [f64; 2]| {
        rect(
            at.map(|side| side - border),
            size.map(|side| side + 2.0 * border),
        )
    };
    // That space comes with it, over what a larger photo that leaves showed
    // there.
    snapshot.push_clip(&around(at));
    snapshot.append_color(&gdk::RGBA::BLACK, &around(moved));
    snapshot.pop();
    snapshot.push_clip(&rect(at, size));
    snapshot.append_scaled_texture(
        &photo.picture,
        gsk::ScalingFilter::Trilinear,
        &rect([0, 1].map(|way| moved[way] + corner[way]), whole),
    );
    snapshot.pop();
}

glib::wrapper! {
    /// The mosaic on the whole screen.
    pub struct Mosaic(ObjectSubclass<imp::Mosaic>) @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Mosaic {
    pub fn new() -> Mosaic {
        glib::Object::new()
    }

    /// Plays this mosaic from its start, `read_photo` being what reads each
    /// photo. `failed` is told when no photo can
    /// be read.
    pub fn play(
        &self,
        play: Play,
        mut read_photo: impl FnMut(&Path) -> Result<Read, String> + Send + 'static,
        failed: impl Fn(String) + 'static,
    ) {
        let (ask, asked) = mpsc::channel::<usize>();
        let (told, read) = async_channel::unbounded();
        let count = play.paths.len();
        thread::spawn(move || {
            // Ends with the mosaic.
            for photo in asked {
                let picture = read_photo(&play.paths[photo]);
                if told.send_blocking((photo, picture)).is_err() {
                    break;
                }
            }
        });
        self.imp().playing.replace(Some(Playing {
            first: play.first,
            seconds: play.seconds,
            title: Some(play.title),
            course: None,
            tiles: Vec::new(),
            changed: 0,
            known: vec![None; count],
            photos: HashMap::new(),
            asked: HashSet::new(),
            ask,
            moving: None,
            still: 0.0,
            last: None,
        }));
        let this = self.downgrade();
        glib::spawn_future_local(async move {
            while let Ok((photo, picture)) = read.recv().await {
                let Some(this) = this.upgrade() else {
                    return;
                };
                if let Some(error) = this.take(photo, picture) {
                    failed(error);
                }
            }
        });
        self.go_on();
    }

    /// Takes a photo that was read. Gives the error when it was the last
    /// hope.
    fn take(&self, photo: usize, read: Result<Read, String>) -> Option<String> {
        let mut playing = self.imp().playing.borrow_mut();
        let playing = playing.as_mut()?;
        playing.asked.remove(&photo);
        match read {
            Ok(read) => {
                let picture = &read.picture;
                let ratio = f64::from(picture.width()) / f64::from(picture.height());
                playing.known[photo] = Some(Known::Ratio(ratio));
                playing.photos.insert(photo, read);
                // Paused, one that was missing still shows.
                self.go_on();
                None
            }
            Err(error) => {
                playing.known[photo] = Some(Known::Unreadable);
                let none = |known: &Option<Known>| *known == Some(Known::Unreadable);
                playing.known.iter().all(none).then_some(error)
            }
        }
    }

    /// Lets go of the mosaic and of its photos.
    pub fn stop(&self) {
        self.imp().playing.replace(None);
    }

    pub fn set_paused(&self, paused: bool) {
        self.imp().paused.set(paused);
        self.go_on();
    }

    /// Has the next photo take its place now, or the last one leave.
    pub fn step(&self, forward: bool) {
        if let Some(playing) = self.imp().playing.borrow_mut().as_mut() {
            playing.go(forward);
        }
        self.go_on();
    }

    /// The photo that came last.
    pub fn place(&self) -> Option<usize> {
        let playing = self.imp().playing.borrow();
        let playing = playing.as_ref()?;
        playing.tiles.last().map(|tile| tile.photo)
    }

    /// Has the time pass for the mosaic, for as long as it plays.
    fn go_on(&self) {
        if self.imp().ticking.replace(true) {
            return;
        }
        self.add_tick_callback(|this, clock| {
            let mosaic = this.imp();
            let mut playing = mosaic.playing.borrow_mut();
            let Some(playing) = playing.as_mut() else {
                mosaic.ticking.set(false);
                return glib::ControlFlow::Break;
            };
            if this.width() == 0 || this.height() == 0 {
                return glib::ControlFlow::Continue;
            }
            playing.prepare(f64::from(this.width()) / f64::from(this.height()));
            let now = clock.frame_time();
            let passed = playing.last.replace(now).map_or(0, |last| now - last);
            let paused = mosaic.paused.get();
            let moved = playing.moving.is_some();
            playing.pass(passed as f64 / 1_000_000.0, paused);
            if moved || playing.moving.is_some() || playing.changed == 0 {
                this.queue_draw();
            }
            if paused && playing.moving.is_none() {
                playing.last = None;
                mosaic.ticking.set(false);
                // One read again to go back may have come since.
                this.queue_draw();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: f64 = 16.0 / 9.0;

    /// Numbers that look drawn by chance, the same each time.
    fn chances(mut seed: u64) -> impl FnMut(usize) -> usize {
        move |below| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        }
    }

    /// Lying and standing.
    fn mixed(count: usize) -> Vec<Option<Known>> {
        let ratios = [1.5, 1.5, 0.667, 1.333, 1.5, 0.75, 1.778];
        let ratio = |at: usize| Some(Known::Ratio(ratios[at * 3 % 7]));
        (0..count).map(ratio).collect()
    }

    /// The course of these photos, over many changes.
    fn course(known: &[Option<Known>], seed: u64) -> Course {
        let mut course = Course::new((0..known.len()).collect(), SCREEN);
        let mut chance = chances(seed);
        for _ in 0..200 {
            assert!(course.extend(known, &mut chance).is_empty());
        }
        course
    }

    /// What is seen after each change, once the grid is full.
    fn grids(course: &Course) -> Vec<Vec<Tile>> {
        let mut tiles = Vec::new();
        let mut grids = Vec::new();
        for change in &course.changes {
            change.apply(&mut tiles);
            if !change.gone.is_empty() {
                grids.push(tiles.clone());
            }
        }
        grids
    }

    #[test]
    fn each_square_always_holds_one_photo() {
        for (count, seed) in [(3, 1), (6, 2), (10, 3), (11, 4), (40, 5), (40, 6)] {
            let course = course(&mixed(count), seed);
            for tiles in grids(&course) {
                for square in course.places([1, 1]) {
                    let there = tiles.iter().filter(|tile| tile.area().meets(&square));
                    assert_eq!(there.count(), 1);
                }
            }
        }
    }

    #[test]
    fn a_photo_only_takes_the_place_of_whole_ones() {
        let course = course(&mixed(40), 7);
        for change in &course.changes {
            let squares = |tiles: &[Tile]| -> usize {
                tiles.iter().map(|tile| tile.span[0] * tile.span[1]).sum()
            };
            if !change.gone.is_empty() {
                assert_eq!(squares(&change.gone), squares(&change.come));
            }
        }
    }

    #[test]
    fn no_photo_is_seen_twice_at_once() {
        for count in 1..15 {
            for tiles in grids(&course(&mixed(count), 8)) {
                let photos: HashSet<usize> = tiles.iter().map(|tile| tile.photo).collect();
                assert_eq!(photos.len(), tiles.len(), "{count} photos");
            }
        }
    }

    #[test]
    fn photos_have_different_sizes_and_one_is_large_at_most() {
        let grids = grids(&course(&mixed(40), 9));
        let big = |tiles: &Vec<Tile>| tiles.iter().filter(|tile| tile.span == BIG).count();
        assert!(grids.iter().all(|tiles| big(tiles) <= 1));
        let some = grids.iter().filter(|tiles| big(tiles) == 1).count();
        assert!(some > grids.len() / 4, "{some} of {}", grids.len());
    }

    #[test]
    fn little_is_hidden_of_lying_and_standing_photos() {
        let known = mixed(40);
        let course = course(&known, 10);
        let come = course.changes.iter().flat_map(|change| &change.come);
        for tile in come {
            let Some(Known::Ratio(ratio)) = known[tile.photo] else {
                panic!("a photo that was not read");
            };
            assert!(course.spans(ratio).contains(&tile.span));
        }
    }

    #[test]
    fn no_photo_leaves_soon_after_it_came() {
        for seed in 20..40 {
            let course = course(&mixed(40), seed);
            for (came, change) in course.changes.iter().enumerate() {
                for tile in &change.come {
                    let mut later = course.changes[came + 1..].iter();
                    let left = later.position(|change| change.gone.contains(tile));
                    assert!(left.is_none_or(|others| others >= STAYS), "{left:?}");
                }
            }
        }
    }

    #[test]
    fn a_layout_is_never_kept_for_more_than_two_photos() {
        for (count, seed) in (0..30).map(|seed| (12 + seed as usize, seed + 50)) {
            let course = course(&mixed(count), seed);
            for square in course.places([1, 1]) {
                // The photos over this square, one after the other.
                let mut there: Vec<Tile> = Vec::new();
                for tiles in grids(&course) {
                    let holds = |tile: &&Tile| tile.area().meets(&square);
                    let tile = *tiles.iter().find(holds).unwrap();
                    if there.last() != Some(&tile) {
                        there.push(tile);
                    }
                }
                let areas: Vec<Area> = there.iter().map(Tile::area).collect();
                for three in areas.windows(3) {
                    let same = three.iter().all(|area| *area == three[0]);
                    assert!(!same || three[0].span == [1, 1], "{three:?}, seed {seed}");
                }
            }
        }
    }

    #[test]
    fn the_layout_changes_more_often_than_not() {
        let courses: Vec<Course> = (1..20).map(|seed| course(&mixed(40), seed)).collect();
        let changes = courses.iter().flat_map(|course| &course.changes);
        let changes = changes.filter(|one| !one.gone.is_empty());
        let areas = |tiles: &[Tile]| -> Vec<Area> { tiles.iter().map(Tile::area).collect() };
        let (all, other) = changes.fold((0, 0), |(all, other), one| {
            let other_layout = areas(&one.gone) != areas(&one.come);
            (all + 1, other + usize::from(other_layout))
        });
        assert!(other > all / 2, "{other} of {all}");
    }

    #[test]
    fn every_photo_comes_in_its_turn() {
        let course = course(&mixed(40), 11);
        let come = course.changes.iter().flat_map(|change| &change.come);
        let photos: HashSet<usize> = come.take(80).map(|tile| tile.photo).collect();
        assert_eq!(photos.len(), 40);
    }

    #[test]
    fn going_back_finds_the_same_photos() {
        let course = course(&mixed(20), 12);
        let mut tiles = Vec::new();
        let mut before = Vec::new();
        for change in &course.changes {
            before.push(tiles.clone());
            change.apply(&mut tiles);
        }
        for (change, before) in course.changes.iter().zip(before).rev() {
            change.undo(&mut tiles);
            assert_eq!(tiles.len(), before.len());
            assert!(before.iter().all(|tile| tiles.contains(tile)));
        }
    }

    #[test]
    fn a_photo_that_cannot_be_read_is_left_out_and_one_not_read_is_asked_for() {
        let mut known = mixed(12);
        known[2] = Some(Known::Unreadable);
        let played = course(&known, 13);
        let mut come = played.changes.iter().flat_map(|change| &change.come);
        assert!(come.all(|tile| tile.photo != 2));
        known[3] = None;
        let mut course = Course::new((0..12).collect(), SCREEN);
        assert_eq!(course.extend(&known, &mut chances(13)), [3]);
        assert!(course.changes.is_empty());
    }
}
