//! One picture made of several photos, on a regular grid.
//!
//! All squares of the grid are the same. A photo takes one, or two of them,
//! side by side or one above the other. It is cut to fill them, but never
//! through the eyes or the mouth of someone: a photo that cannot be cut that
//! much keeps a band on two sides. Many ways to fill the grid are tried, to
//! find one that cuts little and gives the most room to the best photos.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{fs, io, thread};

use chrono::NaiveDateTime;
use fast_image_resize as fr;

use crate::albums::Change;
use crate::error::{Error, Result};
use crate::faces::FaceFinder;
use crate::heif::Pixels;
use crate::import::{Batch, ImportReport, import_batches};
use crate::library_db::Library;
use crate::metadata::{EXIF_DATE_FORMAT, EXIF_HEAD};
use crate::scan::describe;
use crate::thumbs::{encoded, picture_within, resized};

/// The space between two photos, and around all, next to the side of a
/// square.
const GAP: f64 = 0.03;
/// The shapes wanted for the whole, the width over the height.
const SHAPES: [f64; 2] = [0.7, 1.8];
/// The shape liked best, and how much others cost.
const SHAPE: f64 = 1.3;
const SHAPE_COST: f64 = 0.05;
/// How many photos take two squares, next to all, and how much more or less
/// is tried.
const DOUBLE: f64 = 0.35;
const DOUBLE_ROOM: f64 = 0.15;
/// What it costs to cut a whole photo away, to leave a whole place empty,
/// and to give one of the best photos a single square.
const CUT: f64 = 1.0;
const EMPTY: f64 = 4.0;
const SMALL: f64 = 0.3;
/// How high the title is below the photos, next to a square.
const BAR: f64 = 0.8;
/// How many grids are filled for one arrangement.
const TRIES: usize = 60;
/// The longer side of the pictures faces are looked for in.
const LOOKED_AT: u32 = 1920;
/// How many photos are read at once: one takes about 100 MB.
const READERS: usize = 4;

/// What the names of the mosaics start with: by it they are known again,
/// whatever the album and the drive.
const NAME: &str = "rangee-mosaic-";

/// Where the title is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    None,
    /// Below all the photos, as wide as they are together.
    Bar,
    /// Among them, in two squares side by side.
    Tile,
}

/// A photo to place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Photo {
    /// Its width over its height.
    pub shape: f64,
    /// The part that is always shown, if any: its sides, left, top, right
    /// and bottom, from 0 to 1.
    pub kept: Option<[f64; 4]>,
}

/// Where something is. The width of the whole is 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a photo is, and which part of it is seen there, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub place: Place,
    pub part: Place,
}

/// What is seen between the photos, and around them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    Black,
    White,
}

/// Where each photo is, in the order they were given.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrangement {
    /// The height of the whole; its width is 1.
    pub height: f64,
    /// How many squares there are across and down, without the title below.
    pub squares: [usize; 2],
    pub photos: Vec<Placed>,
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
        (self.next() % count.max(1) as u64) as usize
    }

    fn mix<T>(&mut self, all: &mut [T]) {
        for place in (1..all.len()).rev() {
            all.swap(place, self.below(place + 1));
        }
    }
}

/// The squares a photo takes, across and down.
type Span = [usize; 2];
const SPANS: [Span; 3] = [[1, 1], [2, 1], [1, 2]];

/// The first square of a photo, across and down, and how many it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    at: [usize; 2],
    /// Which of [`SPANS`].
    kind: usize,
}

/// The length of so many squares, with the spaces between them.
fn length(squares: usize) -> f64 {
    squares as f64 + (squares as f64 - 1.0) * GAP
}

/// What is seen of a photo along the side that is cut: where it starts and
/// how much. `fits` is what its place has room for, `kept` what is needed.
fn cut(fits: f64, kept: Option<[f64; 2]>) -> [f64; 2] {
    let [from, to] = kept.unwrap_or([0.5, 0.5]);
    let seen = fits.max(to - from);
    // The middle, unless what is needed is not in it.
    // Not `clamp`: rounded, the ends of a full part may cross.
    let start = (0.5 - seen / 2.0).max(to - seen).min(from);
    let start = start.min(1.0 - seen).max(0.0);
    [start, seen]
}

/// The part seen of a photo that takes a place of this shape. When it is
/// wider or higher than the place, bands are left.
fn part_in(photo: &Photo, shape: f64) -> Place {
    if photo.shape > shape {
        let kept = photo.kept.map(|[left, _, right, _]| [left, right]);
        let [left, width] = cut(shape / photo.shape, kept);
        Place {
            left,
            top: 0.0,
            width,
            height: 1.0,
        }
    } else {
        let kept = photo.kept.map(|[_, top, _, bottom]| [top, bottom]);
        let [top, height] = cut(photo.shape / shape, kept);
        Place {
            left: 0.0,
            top,
            width: 1.0,
            height,
        }
    }
}

/// How much of its place a photo leaves empty, from 0 to 1.
fn empty(photo: &Photo, part: &Place, shape: f64) -> f64 {
    let seen = photo.shape * part.width / part.height;
    1.0 - (seen / shape).min(shape / seen)
}

/// How bad it is for a photo to take these squares.
fn cost(photo: &Photo, best: bool, span: Span) -> f64 {
    let shape = length(span[0]) / length(span[1]);
    let part = part_in(photo, shape);
    let small = if best && span == [1, 1] { SMALL } else { 0.0 };
    CUT * (1.0 - part.width * part.height) + EMPTY * empty(photo, &part, shape) + small
}

/// Fills a grid: `doubles` places of two squares, the others of one. `None`
/// when they do not fit the way they were drawn.
fn filled([across, down]: [usize; 2], doubles: usize, chance: &mut Chance) -> Option<Vec<Slot>> {
    let (mut taken, mut left) = (vec![false; across * down], doubles);
    let mut singles = across * down - 2 * doubles;
    let mut slots = Vec::with_capacity(singles + doubles);
    for square in 0..across * down {
        if taken[square] {
            continue;
        }
        let at = [square % across, square / across];
        let beside = at[0] + 1 < across && !taken[square + 1];
        let below = at[1] + 1 < down;
        let double = left > 0 && (beside || below) && chance.below(left + singles) < left;
        let kind = if double || singles == 0 {
            left = left.checked_sub(1)?;
            match (beside, below) {
                (true, true) => 1 + chance.below(2),
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => return None,
            }
        } else {
            singles -= 1;
            0
        };
        let span = SPANS[kind];
        // The last of its squares: the first is not looked at again.
        taken[square + (span[0] - 1) + across * (span[1] - 1)] = true;
        slots.push(Slot { at, kind });
    }
    (left == 0 && singles == 0).then_some(slots)
}

/// Which slot each photo takes, and how bad that is. Starts from the slots
/// as they are, then swaps two photos as long as it helps.
fn shared(costs: &[[f64; 3]], slots: &[Slot]) -> (f64, Vec<usize>) {
    // By kind of place: all of one kind are worth the same.
    let mut kinds: Vec<usize> = slots.iter().map(|slot| slot.kind).collect();
    loop {
        let mut helped = false;
        for one in 0..costs.len() {
            for other in one + 1..costs.len() {
                let (a, b) = (kinds[one], kinds[other]);
                if a != b
                    && costs[one][b] + costs[other][a] + 1e-9 < costs[one][a] + costs[other][b]
                {
                    kinds.swap(one, other);
                    helped = true;
                }
            }
        }
        if !helped {
            break;
        }
    }
    let mut free: [Vec<usize>; 3] = Default::default();
    for (place, slot) in slots.iter().enumerate() {
        free[slot.kind].push(place);
    }
    let total = costs.iter().zip(&kinds).map(|(costs, kind)| costs[*kind]);
    let total = total.sum::<f64>();
    let slots = (kinds.iter())
        .map(|kind| {
            free[*kind]
                .pop()
                .expect("as many photos as slots of a kind")
        })
        .collect();
    (total, slots)
}

/// A grid with its photos: `of` is the slot each one takes.
struct Filled {
    cost: f64,
    squares: [usize; 2],
    slots: Vec<Slot>,
    of: Vec<usize>,
}

/// The grids of so many squares, and what their shapes cost with a title
/// `bar` squares high below.
fn grids(squares: usize, bar: f64) -> Vec<([usize; 2], f64)> {
    let shapes = (1..=squares).filter(|across| squares.is_multiple_of(*across));
    shapes
        .map(|across| {
            let grid = [across, squares / across];
            let shape = length(across) / (length(grid[1]) + bar);
            let out = (shape / shape.clamp(SHAPES[0], SHAPES[1])).ln().abs();
            (grid, SHAPE_COST * (shape / SHAPE).ln().abs() + 10.0 * out)
        })
        .collect()
}

/// Places these photos, the best first. Another `seed` gives another
/// arrangement.
pub fn arrange(photos: &[Photo], heading: Heading, seed: u64) -> Option<Arrangement> {
    if photos.is_empty() {
        return None;
    }
    let count = photos.len();
    let wanted = ((count as f64 * DOUBLE).round() as usize).max(1);
    let mut costs: Vec<[f64; 3]> = (photos.iter().enumerate())
        .map(|(rank, photo)| SPANS.map(|span| cost(photo, rank < wanted, span)))
        .collect();
    let bar = if heading == Heading::Bar {
        GAP + BAR
    } else {
        0.0
    };
    let titled = usize::from(heading == Heading::Tile);
    if titled == 1 {
        // As if it were a photo that can only be in two squares side by side.
        costs.push([1e6, 0.0, 1e6]);
    }

    let mut chance = Chance(seed);
    let room = (count as f64 * DOUBLE_ROOM).ceil() as usize;
    // One photo in two squares at least, unless it is alone.
    let least = wanted.saturating_sub(room).max(usize::from(count > 1));
    let most = (wanted + room).min(count);
    let mut ways: Vec<(usize, [usize; 2], f64)> = Vec::new();
    for doubles in least..=most {
        let doubles = doubles + titled;
        let squares = costs.len() + doubles;
        ways.extend((grids(squares, bar).into_iter()).map(|(grid, cost)| (doubles, grid, cost)));
    }
    // Those of a good shape, or the best there is.
    let best = ways.iter().map(|way| way.2).fold(f64::INFINITY, f64::min);
    ways.retain(|way| way.2 <= best.max(SHAPE_COST));

    let mut found: Option<Filled> = None;
    for tried in 0.. {
        if tried >= TRIES && found.is_some() || tried > 100 * TRIES {
            break;
        }
        let (doubles, grid, shape) = ways[chance.below(ways.len())];
        let Some(mut slots) = filled(grid, doubles, &mut chance) else {
            continue;
        };
        chance.mix(&mut slots);
        let (cost, of) = shared(&costs, &slots);
        let cost = cost / count as f64 + shape;
        if found.as_ref().is_none_or(|found| cost < found.cost) {
            found = Some(Filled {
                cost,
                squares: grid,
                slots,
                of,
            });
        }
    }
    let Filled {
        squares, slots, of, ..
    } = found?;

    let whole = length(squares[0]) + 2.0 * GAP;
    let height = length(squares[1]) + 2.0 * GAP + bar;
    let mut places = of.iter().map(|slot| {
        let Slot { at, kind } = slots[*slot];
        let span = SPANS[kind];
        let start = |square: usize| GAP + square as f64 * (1.0 + GAP);
        Place {
            left: start(at[0]) / whole,
            top: start(at[1]) / whole,
            width: length(span[0]) / whole,
            height: length(span[1]) / whole,
        }
    });
    let placed = photos.iter().zip(places.by_ref()).map(|(photo, place)| {
        let part = part_in(photo, place.width / place.height);
        // What is left of its place once a photo that is not cut enough is
        // in the middle of it.
        let shape = photo.shape * part.width / part.height;
        let (width, height) = (
            place.width.min(place.height * shape),
            place.height.min(place.width / shape),
        );
        let place = Place {
            left: place.left + (place.width - width) / 2.0,
            top: place.top + (place.height - height) / 2.0,
            width,
            height,
        };
        Placed { place, part }
    });
    let placed = placed.collect();
    let title = match heading {
        Heading::None => None,
        Heading::Tile => places.next(),
        Heading::Bar => Some(Place {
            left: GAP / whole,
            top: (height - GAP - BAR) / whole,
            width: 1.0 - 2.0 * GAP / whole,
            height: BAR / whole,
        }),
    };
    Some(Arrangement {
        height: height / whole,
        squares,
        photos: placed,
        title,
    })
}

/// A photo read to be placed and shown.
pub struct Read {
    pub photo: Photo,
    /// Its longer side is as long as asked, at most.
    pub picture: Pixels,
}

fn unreadable(path: &Path) -> impl Fn(String) -> Error {
    |reason| Error::Picture {
        path: path.to_path_buf(),
        reason,
    }
}

/// The picture of a photo, its longer side `edge` pixels at most.
fn picture_of(path: &Path, edge: u32) -> Result<Pixels> {
    picture_within(path, edge)?
        .ok_or_else(|| unreadable(path)("no picture in this file".to_string()))
}

/// Reads a photo. Without `finder`, nobody can tell where the eyes are: it
/// is then always shown whole.
pub fn read(path: &Path, edge: u32, finder: Option<&FaceFinder>) -> Result<Read> {
    let picture = picture_of(path, LOOKED_AT.max(edge))?;
    let kept = match finder {
        Some(finder) => finder.all_eyes_and_mouths(&picture).map_err(Error::Faces)?,
        None => Some([0.0, 0.0, 1.0, 1.0]),
    };
    let shape = f64::from(picture.width) / f64::from(picture.height);
    Ok(Read {
        photo: Photo { shape, kept },
        picture: resized(picture, 1, edge, 1.0).map_err(unreadable(path))?,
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

    /// The picture, its longer side `longest` pixels. `title` is drawn
    /// already, as large as its place. Fails on the first photo that cannot
    /// be read.
    fn picture(
        &self,
        photos: &[PathBuf],
        title: Option<&Pixels>,
        background: Background,
        longest: u32,
    ) -> Result<Pixels> {
        let empty = match background {
            Background::Black => 0,
            Background::White => 255,
        };
        let scale = self.scale(longest);
        let (width, height) = (scale.round() as u32, (self.height * scale).round() as u32);
        let mut whole = Pixels {
            width,
            height,
            rgb: vec![empty; width as usize * height as usize * 3],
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
                let (part, place) = (place.part, place.place.pixels(scale));
                let photo = photo_for(path, &part, place).inspect_err(|_| {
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

/// The same picture as a JPEG.
pub fn jpeg_of(
    arranged: &Arrangement,
    photos: &[PathBuf],
    title: Option<&Pixels>,
    background: Background,
    longest: u32,
    quality: u8,
) -> Result<Vec<u8>> {
    let picture = arranged.picture(photos, title, background, longest)?;
    encoded(&picture, quality.clamp(1, 100)).map_err(|reason| Error::Picture {
        path: PathBuf::from("mosaic.jpg"),
        reason,
    })
}

/// The part of a photo that is seen, as large as its place.
fn photo_for(path: &Path, part: &Place, [across, down]: [[u32; 2]; 2]) -> Result<Pixels> {
    let (width, height) = (across[1] - across[0], down[1] - down[0]);
    // As large as the whole photo needs to be for this part to fill the place.
    let edge = (f64::from(width) / part.width).max(f64::from(height) / part.height);
    let picture = picture_of(path, edge.ceil() as u32)?;
    let exact = |picture: Pixels| -> std::result::Result<Pixels, String> {
        let kind = fr::PixelType::U8x3;
        let (across, down) = (f64::from(picture.width), f64::from(picture.height));
        let seen = fr::ResizeOptions::new().crop(
            part.left * across,
            part.top * down,
            part.width * across,
            part.height * down,
        );
        let source =
            fr::images::Image::from_vec_u8(picture.width, picture.height, picture.rgb, kind)
                .map_err(|error| error.to_string())?;
        let mut sized = fr::images::Image::new(width, height, kind);
        fr::Resizer::new()
            .resize(&source, &mut sized, &seen)
            .map_err(|error| error.to_string())?;
        Ok(Pixels {
            width,
            height,
            rgb: sized.into_vec(),
        })
    };
    exact(picture).map_err(unreadable(path))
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

/// Whether a file, or a photo told by its name, is a mosaic made here. One
/// has no place in another, nor among the photos of a memory.
pub fn is_mosaic(name: &str) -> bool {
    name.get(..NAME.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(NAME))
}

/// The same JPEG, which says when it was `taken`.
fn dated(jpeg: &[u8], taken: NaiveDateTime) -> io::Result<Vec<u8>> {
    let said = taken.format(EXIF_DATE_FORMAT).to_string();
    let field = exif::Field {
        tag: exif::Tag::DateTimeOriginal,
        ifd_num: exif::In::PRIMARY,
        value: exif::Value::Ascii(vec![said.into_bytes()]),
    };
    let mut writer = exif::experimental::Writer::new();
    writer.push_field(&field);
    let mut tiff = io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).map_err(io::Error::other)?;
    let block = [EXIF_HEAD, tiff.get_ref().as_slice()].concat();
    let start = [0xFF, 0xD8];
    let picture = jpeg
        .strip_prefix(&start)
        .ok_or_else(|| io::Error::other("not a JPEG"))?;
    let length = (block.len() as u16 + 2).to_be_bytes();
    Ok([start.as_slice(), &[0xFF, 0xE1], &length, &block, picture].concat())
}

/// Puts a mosaic in an album, as an import does: written, then read back.
/// It takes the date of its latest photo, for the album to cover the same
/// days as before. `scratch` is a folder where it waits meanwhile.
pub fn save(
    library: &mut Library,
    album: &str,
    jpeg: &[u8],
    taken: NaiveDateTime,
    said: Change,
    scratch: &Path,
    cancel: &AtomicBool,
) -> Result<Vec<ImportReport>> {
    fs::create_dir_all(scratch).map_err(Error::io(scratch))?;
    let path = scratch.join(format!("{NAME}{}.jpg", taken.format("%Y%m%d-%H%M%S")));
    let written = dated(jpeg, taken)
        .and_then(|jpeg| fs::write(&path, jpeg))
        .map_err(Error::io(&path));
    let saved = written.and_then(|()| {
        let batch = Batch {
            album: Some(album.to_string()),
            files: vec![describe(&path)?],
            said,
        };
        import_batches(library, vec![batch], cancel, &mut |_| {})
    });
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            saved.and(Err(Error::io(&path)(error)))
        }
        _ => saved,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;

    /// Lying and standing photos, a square one and a very wide one. Of some,
    /// a part is kept: a face in the middle or at an end, a whole group.
    fn mixed(count: usize) -> Vec<Photo> {
        let shapes = [1.5, 1.5, 0.67, 1.33, 1.5, 0.75, 1.0, 1.78, 0.67, 2.7, 1.5];
        let kept = [
            None,
            Some([0.4, 0.3, 0.6, 0.5]),
            Some([0.7, 0.1, 0.95, 0.3]),
            None,
            Some([0.05, 0.4, 0.95, 0.6]),
            Some([0.3, 0.02, 0.6, 0.99]),
            None,
        ];
        (0..count)
            .map(|photo| Photo {
                shape: shapes[photo % shapes.len()],
                kept: kept[photo % kept.len()],
            })
            .collect()
    }

    /// Arrangements of few and many photos, worked out once for all tests.
    fn each(test: impl Fn(&[Photo], Heading, &Arrangement)) {
        static ALL: LazyLock<Vec<(Vec<Photo>, Heading, Arrangement)>> = LazyLock::new(|| {
            let mut all = Vec::new();
            for count in (1..=20).chain([30, 31, 80, 150]) {
                for heading in [Heading::None, Heading::Bar, Heading::Tile] {
                    for seed in 0..3 {
                        let photos = mixed(count);
                        let arranged = arrange(&photos, heading, seed)
                            .unwrap_or_else(|| panic!("{count} {heading:?} {seed}"));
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

    /// The side of a square, and how many of them a place takes, bands
    /// included.
    fn squares_of(arranged: &Arrangement, placed: &Placed) -> [usize; 2] {
        let side = 1.0 / (length(arranged.squares[0]) + 2.0 * GAP);
        [placed.place.width, placed.place.height].map(|length| match length > side * 1.01 {
            true => 2,
            false => 1,
        })
    }

    #[test]
    fn photos_take_one_or_two_squares_of_a_regular_grid() {
        each(|photos, heading, arranged| {
            let side = 1.0 / (length(arranged.squares[0]) + 2.0 * GAP);
            let mut taken = vec![0; arranged.squares[0] * arranged.squares[1]];
            let mut take = |place: &Place| {
                let middle = |start: f64, length: f64| (start + length / 2.0) / side - GAP;
                let (x, y) = (
                    middle(place.left, place.width),
                    middle(place.top, place.height),
                );
                // In the middle of one square, or between two.
                let first = |middle: f64| (((middle - 0.5) / (1.0 + GAP)) * 2.0).round() as usize;
                let (x, y) = (first(x), first(y));
                assert!(x % 2 + y % 2 < 2, "two squares at most");
                for row in y / 2..=y.div_ceil(2) {
                    for column in x / 2..=x.div_ceil(2) {
                        taken[row * arranged.squares[0] + column] += 1;
                    }
                }
            };
            arranged.photos.iter().for_each(|photo| take(&photo.place));
            if heading == Heading::Tile {
                take(&arranged.title.unwrap());
            }
            assert!(taken.iter().all(|times| *times == 1), "{taken:?}");
            assert_eq!(photos.len(), arranged.photos.len());
        });
    }

    #[test]
    fn some_photos_take_two_squares_and_most_take_one() {
        each(|photos, _, arranged| {
            let spans = arranged.photos.iter().map(|one| squares_of(arranged, one));
            let double = spans.filter(|span| span[0] + span[1] == 3).count();
            assert!(photos.len() < 2 || double > 0);
            assert!(
                photos.len() < 8 || double * 3 < photos.len() * 2,
                "{double}"
            );
        });
    }

    #[test]
    fn eyes_and_mouths_are_always_seen_and_nothing_is_stretched() {
        each(|photos, _, arranged| {
            for (photo, Placed { place, part }) in photos.iter().zip(&arranged.photos) {
                let seen = photo.shape * part.width / part.height;
                assert!((seen / (place.width / place.height) - 1.0).abs() < 1e-6);
                assert!(part.left > -1e-9 && part.left + part.width < 1.0 + 1e-9);
                assert!(part.top > -1e-9 && part.top + part.height < 1.0 + 1e-9);
                if let Some([left, top, right, bottom]) = photo.kept {
                    assert!(part.left < left + 1e-9 && part.left + part.width > right - 1e-9);
                    assert!(part.top < top + 1e-9 && part.top + part.height > bottom - 1e-9);
                }
            }
        });
    }

    #[test]
    fn a_band_is_left_only_when_eyes_would_be_cut() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let lying = |kept| Photo { shape: 1.5, kept };
        // Nobody: the middle.
        let part = part_in(&lying(None), 1.0);
        assert!(near(part.width, 1.0 / 1.5) && near(part.left, 0.5 - 1.0 / 3.0));
        // Someone at the right end: that end.
        let part = part_in(&lying(Some([0.8, 0.2, 1.0, 0.4])), 1.0);
        assert!(near(part.width, 1.0 / 1.5) && near(part.left, 1.0 / 3.0));
        // A group all across: more than would fill the square.
        let group = lying(Some([0.1, 0.4, 0.9, 0.6]));
        let part = part_in(&group, 1.0);
        assert!(near(part.width, 0.8) && near(part.left, 0.1));
        assert!(empty(&group, &part, 1.0) > 0.1);
        assert!(near(empty(&group, &part_in(&group, 2.0), 2.0), 0.0));
    }

    #[test]
    fn groups_and_the_best_photos_take_two_squares() {
        let plain = Photo {
            shape: 1.5,
            kept: None,
        };
        let group = Photo {
            shape: 1.5,
            kept: Some([0.05, 0.4, 0.95, 0.6]),
        };
        // The two best, and a group that comes last.
        let mut photos = vec![plain; 12];
        photos.push(group);
        let arranged = arrange(&photos, Heading::None, 1).unwrap();
        for one in [0, 1, 12] {
            let span = squares_of(&arranged, &arranged.photos[one]);
            assert_eq!(span, [2, 1], "{one}");
        }
    }

    #[test]
    fn the_whole_is_neither_too_wide_nor_too_tall() {
        each(|photos, _, arranged| {
            let shape = 1.0 / arranged.height;
            let wanted = SHAPES[0] * 0.99..SHAPES[1] * 1.01;
            assert!(
                photos.len() < 5 || wanted.contains(&shape),
                "{} {shape}",
                photos.len()
            );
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
        std::fs::write(&path, encoded(&pixels, 95).unwrap()).unwrap();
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
        let read: Vec<Photo> = photos
            .iter()
            .map(|path| read(path, 100, None).unwrap().photo)
            .collect();
        assert_eq!(read[0].shape, 1.5);
        let arranged = arrange(&read, Heading::Bar, 4).unwrap();
        let scale = arranged.scale(1000);
        let [across, down] = arranged.title.unwrap().pixels(scale);
        let (width, height) = (across[1] - across[0], down[1] - down[0]);
        let title = Pixels {
            width,
            height,
            rgb: vec![255; (width * height * 3) as usize],
        };

        let on = |background| {
            arranged
                .picture(&photos, Some(&title), background, 1000)
                .unwrap()
        };
        assert_eq!(on(Background::White).rgb[..3], [255; 3]);
        let picture = on(Background::Black);
        assert_eq!(picture.width.max(picture.height), 1000);
        let at = |x: u32, y: u32| {
            let start = ((y * picture.width + x) * 3) as usize;
            [0, 1, 2].map(|colour| picture.rgb[start + colour])
        };
        let near = |seen: [u8; 3], wanted: [u8; 3]| {
            seen.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) < 12)
        };
        let places = arranged.photos.iter().map(|placed| placed.place);
        let titled = arranged.title.map(|place| (place, [255; 3]));
        for (place, colour) in places.zip(colours).chain(titled) {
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
    fn only_the_part_seen_is_painted() {
        // Red on the left half, blue on the right one.
        let folder = tempfile::tempdir().unwrap();
        let row = [[200, 30, 30].repeat(300), [30, 30, 200].repeat(300)].concat();
        let pixels = Pixels {
            width: 600,
            height: 400,
            rgb: row.repeat(400),
        };
        let path = folder.path().join("two.jpg");
        std::fs::write(&path, encoded(&pixels, 95).unwrap()).unwrap();
        let right = Place {
            left: 0.55,
            top: 0.0,
            width: 0.4,
            height: 1.0,
        };
        let seen = photo_for(&path, &right, [[10, 70], [5, 105]]).unwrap();
        assert_eq!((seen.width, seen.height), (60, 100));
        assert!(
            seen.rgb
                .as_chunks::<3>()
                .0
                .iter()
                .all(|[red, _, blue]| blue > red)
        );
    }

    #[test]
    fn a_photo_that_cannot_be_read_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let good = photo(&folder, "good.jpg", [60, 40], [90; 3]);
        let bad = folder.path().join("bad.jpg");
        std::fs::write(&bad, b"not a picture").unwrap();
        let arranged = arrange(&mixed(2), Heading::None, 1).unwrap();
        let told = arranged
            .picture(&[good, bad], None, Background::Black, 500)
            .err()
            .unwrap();
        assert!(told.to_string().contains("bad.jpg"), "{told}");
    }
}
