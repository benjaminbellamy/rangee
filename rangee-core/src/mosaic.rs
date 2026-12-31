//! One picture made of several photos, large and small, side by side.
//!
//! No photo is cut: the space is split in two again and again, and each part
//! takes the shape its photos need. The shape of the whole follows from
//! theirs, and so do their sizes: many ways to split are tried, to find one
//! where the best photos are the largest and none is too small.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use fast_image_resize as fr;

use crate::error::{Error, Result};
use crate::heif::Pixels;
use crate::thumbs::picture_within;

/// The space between two photos, and around all, next to the width.
const GAP: f64 = 0.006;
/// The shapes wanted for the whole, the width over the height.
const SHAPES: [f64; 2] = [0.66, 1.8];
/// How much a shape out of these costs, next to photos of a wrong size.
const SHAPE_COST: f64 = 40.0;
/// What a photo with no room left is said to have, to be told from others
/// that lack more.
const NOTHING: f64 = 1e-4;
/// How much larger than the others the best photos are, and one in how many
/// photos: first the few largest, then the next ones.
const LARGE: [(usize, f64); 2] = [(8, 4.5), (3, 2.0)];
/// The shape of the title, below all the photos and among them, and how
/// large it is there.
const BAR: f64 = 9.0;
const TILE: f64 = 1.6;
const TILE_SIZE: f64 = 2.0;
/// How many changes are tried, for each photo and at most.
const TRIES: usize = 1500;
const MOST_TRIES: usize = 240_000;
/// How much worse a change may be and still be kept, at first and at last.
const HEAT: [f64; 2] = [1.0, 0.005];
/// How many photos are read at once: one takes about 100 MB.
const READERS: usize = 4;

/// Where the title is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    None,
    /// Below all the photos, as wide as they are together.
    Bar,
    /// Among them, as if it were one.
    Tile,
}

/// Where a photo is. The width of the whole is 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// Where each photo is, in the order they were given.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrangement {
    /// The height of the whole; its width is 1.
    pub height: f64,
    pub photos: Vec<Place>,
    pub title: Option<Place>,
}

/// Numbers that look drawn by chance, the same for the same seed.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    /// From 0 to 1.
    fn part(&mut self) -> f64 {
        self.next() as f64 / u64::MAX as f64
    }
}

#[derive(Debug, Clone, Copy)]
enum Node {
    Leaf(usize),
    /// Two parts, one above the other or side by side.
    Split {
        stacked: bool,
        parts: [usize; 2],
    },
}

/// The height a part takes for a width: `slope * width + more`. The spaces
/// between photos keep their size, hence the second number.
#[derive(Debug, Clone, Copy)]
struct Rise {
    slope: f64,
    more: f64,
}

#[derive(Clone)]
struct Splits {
    nodes: Vec<Node>,
    root: usize,
}

impl Splits {
    /// The photos by chance, with as many on both sides of each split. The
    /// parts are nearly square: from thin ones, no good way is found.
    fn new(shapes: &[f64], chance: &mut Chance) -> Splits {
        let leaves = shapes.len();
        let mut shapes = shapes.to_vec();
        let mut nodes: Vec<Node> = (0..leaves).map(Node::Leaf).collect();
        for place in (1..leaves).rev() {
            let other = chance.below(place + 1);
            nodes.swap(place, other);
            shapes.swap(place, other);
        }
        let mut row: Vec<usize> = (0..leaves).collect();
        while row.len() > 1 {
            row = row
                .chunks(2)
                .map(|parts| match *parts {
                    [first, second] => {
                        let beside = shapes[first] + shapes[second];
                        let above = 1.0 / (1.0 / shapes[first] + 1.0 / shapes[second]);
                        let stacked = beside.ln().abs() > above.ln().abs();
                        shapes.push(if stacked { above } else { beside });
                        nodes.push(Node::Split {
                            stacked,
                            parts: [first, second],
                        });
                        nodes.len() - 1
                    }
                    _ => parts[0],
                })
                .collect();
        }
        Splits {
            nodes,
            root: row[0],
        }
    }

    /// What the part `node` takes, and all those in it.
    fn rise(&self, node: usize, shapes: &[f64], rises: &mut [Rise]) -> Rise {
        let rise = match self.nodes[node] {
            Node::Leaf(photo) => Rise {
                slope: 1.0 / shapes[photo],
                more: 0.0,
            },
            Node::Split { stacked, parts } => {
                let [a, b] = parts.map(|part| self.rise(part, shapes, rises));
                if stacked {
                    Rise {
                        slope: a.slope + b.slope,
                        more: a.more + b.more + GAP,
                    }
                } else {
                    let slope = 1.0 / (1.0 / a.slope + 1.0 / b.slope);
                    Rise {
                        slope,
                        more: slope * (a.more / a.slope + b.more / b.slope - GAP),
                    }
                }
            }
        };
        rises[node] = rise;
        rise
    }

    fn put(&self, node: usize, place: Place, rises: &[Rise], places: &mut [Place]) {
        match self.nodes[node] {
            Node::Leaf(photo) => places[photo] = place,
            Node::Split { stacked, parts } => {
                let [first, second] = parts;
                let Rise { slope, more } = rises[first];
                let (mut before, mut after) = (place, place);
                if stacked {
                    before.height = slope * place.width + more;
                    after.top += before.height + GAP;
                    after.height -= before.height + GAP;
                } else {
                    before.width = (place.height - more) / slope;
                    after.left += before.width + GAP;
                    after.width -= before.width + GAP;
                }
                self.put(first, before, rises, places);
                self.put(second, after, rises, places);
            }
        }
    }

    /// Each photo at its place, without the space around all.
    fn places(&self, shapes: &[f64]) -> (f64, Vec<Place>) {
        let mut rises = vec![
            Rise {
                slope: 0.0,
                more: 0.0
            };
            self.nodes.len()
        ];
        let whole = self.rise(self.root, shapes, &mut rises);
        let place = Place {
            left: 0.0,
            top: 0.0,
            width: 1.0,
            height: whole.slope + whole.more,
        };
        let mut places = vec![place; shapes.len()];
        self.put(self.root, place, &rises, &mut places);
        (place.height, places)
    }

    fn change(&mut self, chance: &mut Chance) {
        let (one, other) = (
            chance.below(self.nodes.len()),
            chance.below(self.nodes.len()),
        );
        if let Node::Split { stacked, .. } = &mut self.nodes[one]
            && chance.below(2) == 0
        {
            *stacked = !*stacked;
        } else if !self.holds(one, other) && !self.holds(other, one) {
            // Whatever they hold goes with them.
            self.nodes.swap(one, other);
        }
    }

    fn holds(&self, node: usize, other: usize) -> bool {
        node == other
            || match self.nodes[node] {
                Node::Leaf(_) => false,
                Node::Split { parts, .. } => parts.iter().any(|part| self.holds(*part, other)),
            }
    }
}

/// How large each photo is to be next to the others, the best first.
fn sizes(photos: usize) -> Vec<f64> {
    let mut sizes = vec![1.0; photos];
    let mut from = 0;
    for (one_in, size) in LARGE {
        let to = from + photos / one_in;
        sizes[from..to].fill(size);
        from = to;
    }
    sizes
}

/// How far these places are from what is wanted.
fn cost(height: f64, bar: f64, places: &[Place], sizes: &[f64]) -> f64 {
    let all: f64 = sizes.iter().sum();
    let mut cost = 0.0;
    for (place, size) in places.iter().zip(sizes) {
        // The spaces may leave less than nothing for a photo.
        let part = place.width.max(NOTHING) * place.height.max(NOTHING) / height;
        cost += (part * all / size).ln().powi(2);
    }
    let shape = 1.0 / (height + bar);
    let out = (shape / shape.clamp(SHAPES[0], SHAPES[1])).ln();
    cost / places.len() as f64 + SHAPE_COST * out * out
}

/// Places photos of these shapes, their width over their height, the best
/// first. Another `seed` gives another arrangement.
pub fn arrange(photos: &[f64], heading: Heading, seed: u64) -> Option<Arrangement> {
    if photos.is_empty() {
        return None;
    }
    let (mut shapes, mut sizes) = (photos.to_vec(), sizes(photos.len()));
    if heading == Heading::Tile {
        shapes.push(TILE);
        sizes.push(TILE_SIZE);
    }
    let bar = match heading {
        Heading::Bar => GAP + 1.0 / BAR,
        _ => 0.0,
    };
    let mut chance = Chance(seed);
    let costs = |splits: &Splits| {
        let (height, places) = splits.places(&shapes);
        cost(height, bar, &places, &sizes)
    };
    let mut splits = Splits::new(&shapes, &mut chance);
    let mut now = costs(&splits);
    let mut best = (now, splits.clone());
    let tries = (TRIES * shapes.len()).min(MOST_TRIES);
    for tried in 0..tries {
        let heat = HEAT[0] * (HEAT[1] / HEAT[0]).powf(tried as f64 / tries as f64);
        let mut changed = splits.clone();
        changed.change(&mut chance);
        let then = costs(&changed);
        if then <= now || chance.part() < ((now - then) / heat).exp() {
            (splits, now) = (changed, then);
            if now < best.0 {
                best = (now, splits.clone());
            }
        }
    }

    let (mut height, mut places) = best.1.places(&shapes);
    let mut title = (heading == Heading::Tile).then(|| places.pop()).flatten();
    if heading == Heading::Bar {
        title = Some(Place {
            left: 0.0,
            top: height + GAP,
            width: 1.0,
            height: 1.0 / BAR,
        });
        height += bar;
    }
    // Room for the same space around all as between two photos.
    let shrink = 1.0 / (1.0 + 2.0 * GAP);
    for place in places.iter_mut().chain(&mut title) {
        *place = Place {
            left: (place.left + GAP) * shrink,
            top: (place.top + GAP) * shrink,
            width: place.width * shrink,
            height: place.height * shrink,
        };
    }
    Some(Arrangement {
        height: (height + 2.0 * GAP) * shrink,
        photos: places,
        title,
    })
}

impl Place {
    /// Its first and last pixels, across and down, when 1 is `scale` pixels.
    /// Both sides of a space are rounded alike.
    pub fn pixels(&self, scale: f64) -> [[u32; 2]; 2] {
        let at = |place: f64| (place * scale).round() as u32;
        [
            [at(self.left), at(self.left + self.width)],
            [at(self.top), at(self.top + self.height)],
        ]
    }
}

impl Arrangement {
    /// How many pixels its width takes, when its longer side has `longest`.
    pub fn scale(&self, longest: u32) -> f64 {
        f64::from(longest) / self.height.max(1.0)
    }

    /// The picture, on black, its longer side `longest` pixels. `title` is
    /// drawn already, as large as its place. Fails on the first photo that
    /// cannot be read.
    pub fn picture(
        &self,
        photos: &[PathBuf],
        title: Option<&Pixels>,
        longest: u32,
    ) -> Result<Pixels> {
        let scale = self.scale(longest);
        let (width, height) = (scale.round() as u32, (self.height * scale).round() as u32);
        let mut whole = Pixels {
            width,
            height,
            rgb: vec![0; width as usize * height as usize * 3],
        };
        if let (Some(place), Some(title)) = (&self.title, title) {
            paint(&mut whole, title, place.pixels(scale));
        }
        let next = AtomicUsize::new(0);
        let whole = Mutex::new(whole);
        let read = || -> Result<()> {
            loop {
                let one = next.fetch_add(1, Ordering::Relaxed);
                let (Some(path), Some(place)) = (photos.get(one), self.photos.get(one)) else {
                    return Ok(());
                };
                let place = place.pixels(scale);
                let photo = photo_for(path, place).inspect_err(|_| {
                    // The others have no more use.
                    next.store(photos.len(), Ordering::Relaxed);
                })?;
                let mut whole = whole.lock().expect("no reader panics while it paints");
                paint(&mut whole, &photo, place);
            }
        };
        thread::scope(|scope| {
            let readers: Vec<_> = (0..READERS).map(|_| scope.spawn(read)).collect();
            readers
                .into_iter()
                .map(|reader| reader.join().expect("a reader does not panic"))
                .collect::<Result<Vec<()>>>()
        })?;
        Ok(whole.into_inner().expect("no reader panicked"))
    }
}

/// The picture of a photo, as large as its place.
fn photo_for(path: &Path, [across, down]: [[u32; 2]; 2]) -> Result<Pixels> {
    let unreadable = |reason: String| Error::Picture {
        path: path.to_path_buf(),
        reason,
    };
    let (width, height) = (across[1] - across[0], down[1] - down[0]);
    let picture = picture_within(path, width.max(height))?
        .ok_or_else(|| unreadable("no picture in this file".to_string()))?;
    let exact = |picture: Pixels| -> std::result::Result<Pixels, String> {
        let kind = fr::PixelType::U8x3;
        let source =
            fr::images::Image::from_vec_u8(picture.width, picture.height, picture.rgb, kind)
                .map_err(|error| error.to_string())?;
        let mut sized = fr::images::Image::new(width, height, kind);
        fr::Resizer::new()
            .resize(&source, &mut sized, None)
            .map_err(|error| error.to_string())?;
        Ok(Pixels {
            width,
            height,
            rgb: sized.into_vec(),
        })
    };
    // It has the right shape already, but for a pixel, unless it is smaller
    // than its place.
    exact(picture).map_err(unreadable)
}

/// Puts a picture as large as its place there.
fn paint(whole: &mut Pixels, picture: &Pixels, [across, down]: [[u32; 2]; 2]) {
    let line = picture.width as usize * 3;
    debug_assert_eq!(picture.width, across[1] - across[0]);
    debug_assert_eq!(picture.height, down[1] - down[0]);
    for (row, pixels) in picture.rgb.chunks_exact(line).enumerate() {
        let start = ((down[0] as usize + row) * whole.width as usize + across[0] as usize) * 3;
        whole.rgb[start..start + line].copy_from_slice(pixels);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;

    /// Lying and standing photos, a square one and a very wide one.
    fn mixed(count: usize) -> Vec<f64> {
        let shapes = [1.5, 1.5, 0.67, 1.33, 1.5, 0.75, 1.0, 1.78, 0.67, 2.7];
        (0..count)
            .map(|photo| shapes[photo % shapes.len()])
            .collect()
    }

    /// Arrangements of few and many photos, worked out once for all tests.
    fn each(test: impl Fn(&[f64], Heading, &Arrangement)) {
        static ALL: LazyLock<Vec<(Vec<f64>, Heading, Arrangement)>> = LazyLock::new(|| {
            let mut all = Vec::new();
            for count in [1, 2, 3, 5, 12, 30, 80] {
                for heading in [Heading::None, Heading::Bar, Heading::Tile] {
                    for seed in 0..2 {
                        let photos = mixed(count);
                        let arranged = arrange(&photos, heading, seed).unwrap();
                        all.push((photos, heading, arranged));
                    }
                }
            }
            all
        });
        for (photos, heading, arranged) in ALL.iter() {
            assert_eq!(arranged.photos.len(), photos.len());
            assert_eq!(arranged.title.is_some(), *heading != Heading::None);
            test(photos, *heading, arranged);
        }
    }

    #[test]
    fn no_photo_is_cut_nor_stretched() {
        each(|photos, _, arranged| {
            for (shape, place) in photos.iter().zip(&arranged.photos) {
                let shown = place.width / place.height;
                assert!((shown / shape - 1.0).abs() < 1e-6, "{shown} {shape}");
            }
        });
    }

    #[test]
    fn photos_and_title_fill_all_without_meeting() {
        each(|_, _, arranged| {
            let places: Vec<&Place> = arranged.photos.iter().chain(&arranged.title).collect();
            // With half a space around each, they take the whole together.
            let gap = GAP / (1.0 + 2.0 * GAP);
            let area: f64 = places
                .iter()
                .map(|place| (place.width + gap) * (place.height + gap))
                .sum();
            let whole = (1.0 - gap) * (arranged.height - gap);
            assert!((area / whole - 1.0).abs() < 1e-6, "{area} {whole}");
            for (rank, a) in places.iter().enumerate() {
                assert!(a.left > gap * 0.99 && a.left + a.width < 1.0 - gap * 0.99);
                assert!(a.top > gap * 0.99 && a.top + a.height < arranged.height - gap * 0.99);
                for b in &places[rank + 1..] {
                    let apart = a.left + a.width < b.left
                        || b.left + b.width < a.left
                        || a.top + a.height < b.top
                        || b.top + b.height < a.top;
                    assert!(apart, "{a:?} {b:?}");
                }
            }
        });
    }

    #[test]
    fn the_whole_is_neither_too_wide_nor_too_tall() {
        each(|photos, _, arranged| {
            let shape = 1.0 / arranged.height;
            let wanted = SHAPES[0] * 0.95..SHAPES[1] * 1.05;
            assert!(photos.len() < 5 || wanted.contains(&shape), "{shape}");
        });
    }

    #[test]
    fn the_best_photos_are_large_and_none_is_tiny() {
        each(|photos, _, arranged| {
            if photos.len() < 12 {
                return;
            }
            let areas: Vec<f64> = arranged
                .photos
                .iter()
                .map(|place| place.width * place.height)
                .collect();
            let mean = |areas: &[f64]| areas.iter().sum::<f64>() / areas.len() as f64;
            let large = photos.len() / LARGE[0].0;
            let others = &areas[large + photos.len() / LARGE[1].0..];
            assert!(mean(&areas[..large]) > 1.8 * mean(others));
            let least = areas.iter().copied().fold(f64::INFINITY, f64::min);
            assert!(least > mean(&areas) / 6.0, "{least} {}", mean(&areas));
        });
    }

    #[test]
    fn another_seed_gives_another_arrangement_and_the_same_one_the_same() {
        let photos = mixed(12);
        let of = |seed| arrange(&photos, Heading::None, seed);
        assert_eq!(of(1), of(1));
        assert_ne!(of(1), of(2));
        assert_eq!(arrange(&[], Heading::Bar, 1), None);
    }

    /// A photo file of one colour.
    fn photo(folder: &tempfile::TempDir, name: &str, size: [u32; 2], colour: [u8; 3]) -> PathBuf {
        let path = folder.path().join(name);
        let pixels = Pixels {
            width: size[0],
            height: size[1],
            rgb: colour.repeat((size[0] * size[1]) as usize),
        };
        std::fs::write(&path, crate::thumbs::encoded(&pixels, 95).unwrap()).unwrap();
        path
    }

    #[test]
    fn the_picture_has_each_photo_at_its_place() {
        let folder = tempfile::tempdir().unwrap();
        let colours = [[200, 30, 30], [30, 200, 30], [30, 30, 200]];
        // The last one is smaller than its place.
        let sizes = [[600, 400], [400, 600], [30, 20]];
        let photos: Vec<PathBuf> = (0..3)
            .map(|one| photo(&folder, &format!("{one}.jpg"), sizes[one], colours[one]))
            .collect();
        let shapes: Vec<f64> = sizes
            .iter()
            .map(|[w, h]| f64::from(*w) / f64::from(*h))
            .collect();
        let arranged = arrange(&shapes, Heading::Bar, 4).unwrap();
        let scale = arranged.scale(1000);
        let [across, down] = arranged.title.unwrap().pixels(scale);
        let (width, height) = (across[1] - across[0], down[1] - down[0]);
        let title = Pixels {
            width,
            height,
            rgb: vec![255; (width * height * 3) as usize],
        };

        let picture = arranged.picture(&photos, Some(&title), 1000).unwrap();
        assert_eq!(picture.width.max(picture.height), 1000);
        let at = |x: u32, y: u32| {
            let start = ((y * picture.width + x) * 3) as usize;
            [0, 1, 2].map(|colour| picture.rgb[start + colour])
        };
        let near = |seen: [u8; 3], wanted: [u8; 3]| {
            seen.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) < 12)
        };
        let titled = arranged.title.iter().map(|place| (place, [255; 3]));
        for (place, colour) in arranged.photos.iter().zip(colours).chain(titled) {
            let [across, down] = place.pixels(scale);
            for (x, y) in [
                (across[0], down[0]),
                (across[1] - 1, down[1] - 1),
                ((across[0] + across[1]) / 2, (down[0] + down[1]) / 2),
            ] {
                assert!(near(at(x, y), colour), "{x} {y} {:?} {colour:?}", at(x, y));
            }
        }
        assert_eq!(at(0, 0), [0; 3]);
    }

    #[test]
    fn a_photo_that_cannot_be_read_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let good = photo(&folder, "good.jpg", [60, 40], [90; 3]);
        let bad = folder.path().join("bad.jpg");
        std::fs::write(&bad, b"not a picture").unwrap();
        let arranged = arrange(&[1.5, 1.5], Heading::None, 1).unwrap();
        let told = arranged.picture(&[good, bad], None, 500).err().unwrap();
        assert!(told.to_string().contains("bad.jpg"), "{told}");
    }
}
