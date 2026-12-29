//! A code hidden in a picture: a faint pattern, stronger where the photo has
//! detail, that no one sees and that survives what websites do to photos.
//!
//! It is read with the photo it was hidden in: the copy found is laid over
//! the photo, what both show is taken away, and what is left is compared with
//! the pattern of each code the photo was shared with.

use crate::heif::Pixels;

/// The longer side of what patterns are made for: photos are looked at, and
/// patterns stretched, at this size.
const SIDE: usize = 1024;
/// How strong the pattern is where the photo is plain, in levels of grey, and
/// what detail adds to it.
const STRENGTH: f32 = 0.5;
const PLAIN: f32 = 0.7;
const DETAILED: f32 = 0.35;
const MOST: f32 = 3.0;
/// How far above chance a code must stand. In the trials, wrong codes went up
/// to 4 and hidden ones stood far above.
const SURE: f32 = 6.0;
/// How many places the pattern is moved to, to know what chance gives.
const BY_CHANCE: usize = 60;
/// How much of the copy must lie on the photo as it should for both to be
/// the same picture.
const SAME: f32 = 0.5;

/// One value for each point of a picture.
#[derive(Debug, Clone)]
struct Grid {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Grid {
    fn empty(width: usize, height: usize) -> Grid {
        Grid {
            width,
            height,
            values: vec![0.0; width * height],
        }
    }

    /// How light each point of a picture is.
    fn of(picture: &Pixels) -> Grid {
        let (points, _) = picture.rgb.as_chunks::<3>();
        Grid {
            width: picture.width as usize,
            height: picture.height as usize,
            values: points
                .iter()
                .map(|[r, g, b]| {
                    0.299 * f32::from(*r) + 0.587 * f32::from(*g) + 0.114 * f32::from(*b)
                })
                .collect(),
        }
    }

    fn longer(&self) -> usize {
        self.width.max(self.height)
    }

    fn with(&self, other: &Grid, of_both: impl Fn(f32, f32) -> f32) -> Grid {
        let values = self.values.iter().zip(&other.values);
        Grid {
            values: values.map(|(a, b)| of_both(*a, *b)).collect(),
            ..Grid::empty(0, 0)
        }
        .shaped_as(self)
    }

    fn shaped_as(self, other: &Grid) -> Grid {
        Grid {
            width: other.width,
            height: other.height,
            ..self
        }
    }

    fn squared(&self) -> Grid {
        self.with(self, |a, b| a * b)
    }

    fn mirrored(&self) -> Grid {
        let mut mirrored = self.clone();
        for row in mirrored.values.chunks_mut(self.width) {
            row.reverse();
        }
        mirrored
    }

    /// The value between points, by a cubic curve through those around it.
    fn between(&self, x: f32, y: f32) -> f32 {
        let weight = |away: f32| {
            let away = away.abs();
            if away < 1.0 {
                1.5 * away.powi(3) - 2.5 * away.powi(2) + 1.0
            } else if away < 2.0 {
                -0.5 * away.powi(3) + 2.5 * away.powi(2) - 4.0 * away + 2.0
            } else {
                0.0
            }
        };
        let (left, top) = (x.floor(), y.floor());
        let across: [f32; 4] = std::array::from_fn(|at| weight(x - left - (at as f32 - 1.0)));
        let mut sum = 0.0;
        for down in -1..3 {
            let row = (top as i32 + down).clamp(0, self.height as i32 - 1) as usize * self.width;
            let mut of_row = 0.0;
            for (at, across) in across.iter().enumerate() {
                let column = (left as i32 + at as i32 - 1).clamp(0, self.width as i32 - 1);
                of_row += across * self.values[row + column as usize];
            }
            sum += weight(y - top - down as f32) * of_row;
        }
        sum
    }

    /// Softened by three boxes along each direction, close to a bell curve of
    /// this width.
    fn blurred(&self, by: f32) -> Grid {
        let half = ((4.0 * by * by + 1.0).sqrt() / 2.0 - 0.5).max(0.0);
        let mut along = self.clone();
        for _ in 0..2 {
            for _ in 0..3 {
                along = along.boxed(half);
            }
            along = along.turned();
        }
        along
    }

    fn turned(&self) -> Grid {
        let mut turned = Grid::empty(self.height, self.width);
        for (y, row) in self.values.chunks(self.width).enumerate() {
            for (x, value) in row.iter().enumerate() {
                turned.values[x * self.height + y] = *value;
            }
        }
        turned
    }

    /// The mean of each point and of those `half` a box away on its row.
    fn boxed(&self, half: f32) -> Grid {
        let whole = half.floor() as i32;
        let part = half - whole as f32;
        let share = 1.0 / (2.0 * half + 1.0);
        let last = self.width as i32 - 1;
        let mut boxed = Grid::empty(self.width, self.height);
        let rows = self.values.chunks(self.width);
        for (row, into) in rows.zip(boxed.values.chunks_mut(self.width)) {
            let at = |x: i32| row[x.clamp(0, last) as usize];
            let mut sum: f64 = (-whole..=whole).map(|x| f64::from(at(x))).sum();
            for (x, into) in into.iter_mut().enumerate() {
                let x = x as i32;
                let ends = at(x - whole - 1) + at(x + whole + 1);
                *into = (sum as f32 + part * ends) * share;
                sum += f64::from(at(x + whole + 1)) - f64::from(at(x - whole));
            }
        }
        boxed
    }

    fn resized(&self, width: usize, height: usize) -> Grid {
        let (across, down) = (
            self.width as f32 / width as f32,
            self.height as f32 / height as f32,
        );
        let finest = across.max(down);
        let soft;
        let from = if finest > 1.0 {
            soft = self.blurred(0.45 * finest);
            &soft
        } else {
            self
        };
        let mut resized = Grid::empty(width, height);
        for (y, row) in resized.values.chunks_mut(width).enumerate() {
            let y = (y as f32 + 0.5) * down - 0.5;
            for (x, value) in row.iter_mut().enumerate() {
                *value = from.between((x as f32 + 0.5) * across - 0.5, y);
            }
        }
        resized
    }

    /// Resized for its longer side to be this long.
    fn within(&self, side: usize) -> Grid {
        let scale = side as f32 / self.longer() as f32;
        let sized = |length: usize| ((length as f32 * scale).round() as usize).max(1);
        self.resized(sized(self.width), sized(self.height))
    }

    /// Its lines and its details, as strong in dark places as in light ones.
    fn edges(&self) -> Grid {
        let edges = self.blurred(1.0).with(&self.blurred(4.0), |a, b| a - b);
        let around = edges.squared().blurred(8.0);
        edges.with(&around, |edge, around| edge / (around.sqrt() + 2.0))
    }

    /// What is as fine as the patterns.
    fn fine(&self) -> Grid {
        self.blurred(0.8).with(&self.blurred(3.0), |a, b| a - b)
    }

    /// How strong a pattern may be at each point of a photo.
    fn strength(&self) -> Grid {
        let mut detail = self.with(&self.blurred(3.0), |a, b| (a - b).abs().min(20.0));
        detail = detail.blurred(5.0);
        for value in &mut detail.values {
            *value = (PLAIN + DETAILED * *value).min(MOST);
        }
        detail
    }
}

/// The pattern of a code. Copies shared long ago bear it: it must never
/// change.
fn pattern(code: &str) -> Grid {
    // FNV-1a, then SplitMix64.
    let mut state = code.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });
    let mut noise = Grid::empty(SIDE, SIDE);
    for value in &mut noise.values {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        *value = if mixed & 1 == 1 { 1.0 } else { -1.0 };
    }
    let mut pattern = noise.blurred(1.2).with(&noise.blurred(3.5), |a, b| a - b);
    let squares: f32 = pattern.values.iter().map(|value| value * value).sum();
    let usual = (squares / pattern.values.len() as f32).sqrt();
    for value in &mut pattern.values {
        *value /= usual;
    }
    pattern
}

/// Hides a code in a picture.
pub fn hide(picture: &mut Pixels, code: &str) {
    let small = Grid::of(picture).within(SIDE);
    let mut added = small.strength();
    let pattern = pattern(code);
    for (row, pattern) in added
        .values
        .chunks_mut(small.width)
        .zip(pattern.values.chunks(SIDE))
    {
        for (value, pattern) in row.iter_mut().zip(pattern) {
            *value *= STRENGTH * pattern;
        }
    }
    let width = picture.width as usize;
    let across = small.width as f32 / width as f32;
    let down = small.height as f32 / picture.height as f32;
    in_rows(&mut picture.rgb, width * 3, |y, row| {
        let y = (y as f32 + 0.5) * down - 0.5;
        for (x, point) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let more = added.between((x as f32 + 0.5) * across - 0.5, y);
            for channel in point {
                *channel = (f32::from(*channel) + more).round().clamp(0.0, 255.0) as u8;
            }
        }
    });
}

/// Works on the rows of a picture, several at once.
fn in_rows(bytes: &mut [u8], long: usize, on_row: impl Fn(usize, &mut [u8]) + Sync) {
    let rows = bytes.len() / long;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let each = rows.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (part, bytes) in bytes.chunks_mut(each * long).enumerate() {
            let on_row = &on_row;
            scope.spawn(move || {
                for (y, row) in bytes.chunks_mut(long).enumerate() {
                    on_row(part * each + y, row);
                }
            });
        }
    });
}

/// Pictures as the waves they are made of, to lay one over another at every
/// place at once. All are squares of the same side, a power of two.
#[derive(Clone)]
struct Waves {
    re: Vec<f32>,
    im: Vec<f32>,
}

struct Fourier {
    side: usize,
    turns: Vec<(f32, f32)>,
}

impl Fourier {
    fn new(side: usize) -> Fourier {
        let turn = -2.0 * std::f32::consts::PI / side as f32;
        Fourier {
            side,
            turns: (0..side / 2)
                .map(|at| ((turn * at as f32).cos(), (turn * at as f32).sin()))
                .collect(),
        }
    }

    fn line(&self, re: &mut [f32], im: &mut [f32], back: bool) {
        let side = self.side;
        let mut other = 0;
        for at in 1..side {
            let mut bit = side >> 1;
            while other & bit != 0 {
                other ^= bit;
                bit >>= 1;
            }
            other |= bit;
            if at < other {
                re.swap(at, other);
                im.swap(at, other);
            }
        }
        let mut long = 2;
        while long <= side {
            for start in (0..side).step_by(long) {
                for at in 0..long / 2 {
                    let (cos, sin) = self.turns[at * (side / long)];
                    let sin = if back { -sin } else { sin };
                    let (a, b) = (start + at, start + at + long / 2);
                    let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                    re[b] = re[a] - x;
                    im[b] = im[a] - y;
                    re[a] += x;
                    im[a] += y;
                }
            }
            long *= 2;
        }
    }

    fn turned(&self, values: &[f32]) -> Vec<f32> {
        let mut turned = vec![0.0; values.len()];
        for (y, row) in values.chunks(self.side).enumerate() {
            for (x, value) in row.iter().enumerate() {
                turned[x * self.side + y] = *value;
            }
        }
        turned
    }

    fn transformed(&self, mut waves: Waves, back: bool) -> Waves {
        for _ in 0..2 {
            let rows = waves.re.chunks_mut(self.side);
            for (re, im) in rows.zip(waves.im.chunks_mut(self.side)) {
                self.line(re, im, back);
            }
            waves = Waves {
                re: self.turned(&waves.re),
                im: self.turned(&waves.im),
            };
        }
        waves
    }

    fn of(&self, grid: &Grid) -> Waves {
        let mut re = vec![0.0; self.side * self.side];
        let rows = grid.values.chunks(grid.width);
        for (row, into) in rows.zip(re.chunks_mut(self.side)) {
            let long = row.len().min(self.side);
            into[..long].copy_from_slice(&row[..long]);
        }
        let im = vec![0.0; re.len()];
        self.transformed(Waves { re, im }, false)
    }
}

/// Where a copy lies on a photo: the point (x, y) of the photo, at the size
/// patterns are made for, is at (`0`x + `1`y + `2`, `3`x + `4`y + `5`).
type Laid = [f32; 6];

/// The copy as large as it may be on a photo, seen both ways round.
struct Try {
    /// Its longer side, in longer sides of the photo.
    scale: f32,
    width: usize,
    height: usize,
    /// The copy, then the same in a mirror.
    seen: [Waves; 2],
}

/// How well a copy lies on a photo.
#[derive(Debug, Clone, Copy)]
struct Fit {
    score: f32,
    scale: f32,
    mirrored: bool,
    /// In points of the photo at the size of the [`Overlay`].
    shift: (f32, f32),
    width: usize,
    height: usize,
}

/// Finds where a copy lies on photos made `side` points long.
struct Overlay {
    side: usize,
    fourier: Fourier,
}

/// The step from a size of the copy to the next one tried: larger ones miss
/// the photo.
const ROUGH_STEP: f32 = 1.036;
const FINE_STEP: f32 = 1.018;
/// The copy shows from a sixth of the photo to a photo with as much around.
const SMALLEST: f32 = 0.18;
const LARGEST: f32 = 1.95;
/// How much a copy looks like a photo when its size is sure, and how long the
/// pieces are at most that need a closer look.
const CLEAR: f32 = 0.5;
const SMALL_PIECE: f32 = 0.6;
/// Copies no wider than this many points could lie anywhere.
const FEWEST_POINTS: usize = 12;

impl Overlay {
    fn new(side: usize) -> Overlay {
        Overlay {
            side,
            fourier: Fourier::new(side * 2),
        }
    }

    fn try_at(&self, copies: &[Grid], scale: f32) -> Option<Try> {
        let largest = &copies[0];
        let by = scale * self.side as f32 / largest.longer() as f32;
        let width = (largest.width as f32 * by).round() as usize;
        let height = (largest.height as f32 * by).round() as usize;
        if width < FEWEST_POINTS || height < FEWEST_POINTS {
            return None;
        }
        let from = copies
            .iter()
            .rev()
            .find(|copy| copy.width >= width && copy.height >= height)
            .unwrap_or(largest);
        let mut edges = from.resized(width, height).edges();
        let whole = edges.values.iter().map(|value| value * value).sum::<f32>();
        let whole = whole.sqrt().max(1e-6);
        for value in &mut edges.values {
            *value /= whole;
        }
        Some(Try {
            scale,
            width,
            height,
            seen: [self.fourier.of(&edges), self.fourier.of(&edges.mirrored())],
        })
    }

    /// A photo ready for copies to be laid on it.
    fn photo(&self, photo: &Grid) -> Waves {
        let mut edges = photo.within(self.side).edges();
        let whole = edges.values.iter().map(|value| value * value).sum::<f32>();
        let whole = whole.sqrt().max(1e-6);
        for value in &mut edges.values {
            *value /= whole;
        }
        self.fourier.of(&edges)
    }

    fn fit(&self, photo: &Waves, tried: &Try) -> Fit {
        let [one, two] = &tried.seen;
        let all = photo.re.len();
        let mut both = Waves {
            re: vec![0.0; all],
            im: vec![0.0; all],
        };
        // Two answers for the work of one: what is laid as it is comes back
        // in the first part, what is mirrored in the second.
        for at in 0..all {
            let (re, im) = (photo.re[at], photo.im[at]);
            let laid = |seen: &Waves| {
                (
                    re * seen.re[at] + im * seen.im[at],
                    im * seen.re[at] - re * seen.im[at],
                )
            };
            let ((a, b), (c, d)) = (laid(one), laid(two));
            both.re[at] = a - d;
            both.im[at] = b + c;
        }
        let both = self.fourier.transformed(both, true);
        let best = |values: &[f32]| {
            let best = values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
            best.map_or((0, 0.0), |(at, value)| (at, *value))
        };
        let (plain, mirror) = (best(&both.re), best(&both.im));
        let mirrored = mirror.1 > plain.1;
        let (at, score) = if mirrored { mirror } else { plain };
        let side = self.fourier.side;
        // Beyond the photo and the copy, what is meant is before zero.
        let shift = |at: usize| match at as f32 {
            at if at > self.side as f32 * 1.02 => at - side as f32,
            at => at,
        };
        Fit {
            score: score / all as f32,
            scale: tried.scale,
            mirrored,
            shift: (shift(at % side), shift(at / side)),
            width: tried.width,
            height: tried.height,
        }
    }
}

/// How long the photos are made to tell which one a copy is of, then to lay
/// it on that one.
const ROUGH: usize = 128;
const FINE: usize = 256;

/// A copy found somewhere, ready to be compared with photos.
pub struct FoundCopy {
    /// Smaller and smaller.
    copies: Vec<Grid>,
    rough: Overlay,
    fine: Overlay,
    tries: Vec<Try>,
}

/// How much a copy looks like a photo, from [`FoundCopy::likeness`].
#[derive(Debug, Clone, Copy)]
pub struct Likeness(Fit);

impl Likeness {
    /// From 0 to 1; larger is closer.
    pub fn score(self) -> f32 {
        self.0.score
    }
}

/// What a photo tells of a copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// Whether the copy is of this photo.
    pub same: bool,
    /// The one of its codes that is hidden in the copy.
    pub code: Option<String>,
}

impl FoundCopy {
    pub fn new(picture: &Pixels) -> FoundCopy {
        let mut copies = vec![Grid::of(picture)];
        // No more is needed than what patterns are made for, twice as large.
        if copies[0].longer() > SIDE * 2 {
            copies = vec![copies[0].within(SIDE * 2)];
        }
        while let Some(last) = copies.last()
            && last.longer() > 90
        {
            let less = |length: usize| (length * 7 / 10).max(16);
            copies.push(last.resized(less(last.width), less(last.height)));
        }
        let rough = Overlay::new(ROUGH);
        let mut tries = Vec::new();
        let mut scale = SMALLEST;
        while scale < LARGEST {
            tries.extend(rough.try_at(&copies, scale));
            scale *= ROUGH_STEP;
        }
        FoundCopy {
            copies,
            rough,
            fine: Overlay::new(FINE),
            tries,
        }
    }

    /// How much the copy looks like this photo, or part of it, whatever its
    /// size and even mirrored; `None` for a copy too small to tell.
    pub fn likeness(&self, photo: &Pixels) -> Option<Likeness> {
        let photo = self.rough.photo(&Grid::of(photo));
        self.tries
            .iter()
            .map(|tried| self.rough.fit(&photo, tried))
            .max_by(|a, b| a.score.total_cmp(&b.score))
            .map(Likeness)
    }

    /// Looks closely at a photo for whether the copy is of it, and which of
    /// these codes it bears.
    pub fn compare(&self, photo: &Pixels, likeness: Likeness, codes: &[String]) -> Told {
        let photo = Grid::of(photo).within(SIDE);
        let waves = self.fine.photo(&photo);
        let mut around = [-2, -1, 0, 1, 2]
            .map(|by| likeness.0.scale * FINE_STEP.powi(by))
            .to_vec();
        if likeness.0.score < CLEAR {
            // A small piece shows too little to be sure of its size.
            let sizes = std::iter::successors(Some(SMALLEST), |scale| Some(scale * FINE_STEP));
            around.extend(sizes.take_while(|scale| *scale < SMALL_PIECE));
        }
        let fit = around
            .into_iter()
            .filter_map(|scale| self.fine.try_at(&self.copies, scale))
            .map(|tried| self.fine.fit(&waves, &tried))
            .max_by(|a, b| a.score.total_cmp(&b.score));
        let not = Told {
            same: false,
            code: None,
        };
        let Some(fit) = fit else {
            return not;
        };
        let copy = match fit.mirrored {
            true => self.copies[0].mirrored(),
            false => self.copies[0].clone(),
        };
        let (across, down) = (
            copy.width as f32 / fit.width as f32,
            copy.height as f32 / fit.height as f32,
        );
        let to_fine = FINE as f32 / SIDE as f32;
        let laid = [
            to_fine * across,
            0.0,
            -fit.shift.0 * across,
            0.0,
            to_fine * down,
            -fit.shift.1 * down,
        ];
        let Some((laid, share)) = settled(&photo, &copy, laid) else {
            return not;
        };
        let left = Left::of(&photo, &copy, &laid);
        let code = codes
            .iter()
            .map(|code| (left.above_chance(&pattern(code)), code))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(above, _)| *above > SURE)
            .map(|(_, code)| code.clone());
        Told {
            // The code is proof enough, however little of the photo is left.
            same: code.is_some() || share >= SAME,
            code,
        }
    }
}

/// The copy brought back onto the photo, and where there is any of it.
fn brought_back(copy: &Grid, laid: &Laid, width: usize, height: usize) -> (Grid, Vec<bool>) {
    let finer = laid[0].hypot(laid[3]);
    let copy = match finer > 1.0 {
        true => copy.blurred(0.45 * finer),
        false => copy.clone(),
    };
    let (right, bottom) = (copy.width as f32 - 1.0, copy.height as f32 - 1.0);
    let mut back = Grid::empty(width, height);
    let mut there = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            let (across, down) = (x as f32, y as f32);
            let u = laid[0] * across + laid[1] * down + laid[2];
            let v = laid[3] * across + laid[4] * down + laid[5];
            let at = y * width + x;
            there[at] = (0.0..=right).contains(&u) && (0.0..=bottom).contains(&v);
            back.values[at] = copy.between(u.clamp(0.0, right), v.clamp(0.0, bottom));
        }
    }
    (back, there)
}

/// The side of the squares looked for one by one.
const SQUARE: usize = 40;
/// How much a square must look like the photo to tell where it lies.
const TELLS: f32 = 0.45;

/// A point of the photo, and where it is in the copy.
#[derive(Clone, Copy)]
struct Pair {
    photo: (f32, f32),
    copy: (f32, f32),
}

/// Lays the copy exactly: squares of it are looked for one by one around where
/// they should be, closer and closer. Tells how many of them agree; `None`
/// when too few are found.
fn settled(photo: &Grid, copy: &Grid, mut laid: Laid) -> Option<(Laid, f32)> {
    let photo_edges = photo.edges();
    let mut share = 0.0;
    for reach in [9, 4, 2, 2] {
        let (back, there) = brought_back(copy, &laid, photo.width, photo.height);
        let edges = back.edges();
        let mut squares = 0;
        let mut pairs = Vec::new();
        let starts = |length: usize| (reach..length.saturating_sub(SQUARE + reach)).step_by(SQUARE);
        for top in starts(photo.height) {
            for left in starts(photo.width) {
                let within = [
                    (0, 0),
                    (SQUARE - 1, 0),
                    (0, SQUARE - 1),
                    (SQUARE - 1, SQUARE - 1),
                ]
                .iter()
                .all(|(x, y)| there[(top + y) * photo.width + left + x]);
                if !within {
                    continue;
                }
                squares += 1;
                if let Some((x, y)) = moved(&edges, &photo_edges, left, top, reach) {
                    let middle = (SQUARE / 2) as f32;
                    let (across, down) = (left as f32 + middle, top as f32 + middle);
                    pairs.push(Pair {
                        photo: (across + x, down + y),
                        copy: (
                            laid[0] * across + laid[1] * down + laid[2],
                            laid[3] * across + laid[4] * down + laid[5],
                        ),
                    });
                }
            }
        }
        let (closer, agree) = agreed(&pairs)?;
        laid = closer;
        share = agree as f32 / squares as f32;
    }
    Some((laid, share))
}

/// How far a square of the copy must move to lie on what it shows.
fn moved(copy: &Grid, photo: &Grid, left: usize, top: usize, reach: usize) -> Option<(f32, f32)> {
    let step = if reach > 4 { 2 } else { 1 };
    let reach = reach as i32;
    let alike = |x: i32, y: i32| {
        let (mut both, mut one, mut other) = (0.0, 1e-3_f32, 1e-3_f32);
        for row in (0..SQUARE).step_by(step) {
            let here = (top + row) * copy.width + left;
            let there = ((top + row) as i32 + y) as usize * photo.width;
            let there = (there as i32 + left as i32 + x) as usize;
            let pairs = copy.values[here..here + SQUARE]
                .iter()
                .zip(&photo.values[there..there + SQUARE]);
            for (a, b) in pairs {
                both += a * b;
                one += a * a;
                other += b * b;
            }
        }
        both / (one * other).sqrt()
    };
    let mut best = (-1.0, 0, 0);
    for y in -reach..=reach {
        for x in -reach..=reach {
            let score = alike(x, y);
            if score > best.0 {
                best = (score, x, y);
            }
        }
    }
    let (score, x, y) = best;
    if score < TELLS || x.abs() == reach || y.abs() == reach {
        return None;
    }
    // The top of the curve through the best place and those beside it.
    let top_of = |before: f32, after: f32| {
        let bend = before - 2.0 * score + after;
        match bend < 0.0 {
            true => (0.5 * (before - after) / bend).clamp(-0.5, 0.5),
            false => 0.0,
        }
    };
    Some((
        x as f32 + top_of(alike(x - 1, y), alike(x + 1, y)),
        y as f32 + top_of(alike(x, y - 1), alike(x, y + 1)),
    ))
}

/// The way to lie most of these pairs agree on, and how many do.
fn agreed(pairs: &[Pair]) -> Option<(Laid, usize)> {
    const FEWEST: usize = 4;
    if pairs.len() < FEWEST {
        return None;
    }
    let mut kept = pairs.to_vec();
    let mut laid = [0.0; 6];
    for _ in 0..6 {
        let mut rows = [[[0.0_f64; 4]; 3]; 2];
        for pair in &kept {
            let known = [f64::from(pair.photo.0), f64::from(pair.photo.1), 1.0];
            for (rows, wanted) in rows.iter_mut().zip([pair.copy.0, pair.copy.1]) {
                for (row, by) in rows.iter_mut().zip(known) {
                    for (value, other) in row.iter_mut().zip(known) {
                        *value += by * other;
                    }
                    row[3] += by * f64::from(wanted);
                }
            }
        }
        let (across, down) = (solved(rows[0])?, solved(rows[1])?);
        laid =
            [across[0], across[1], across[2], down[0], down[1], down[2]].map(|value| value as f32);
        let scale = laid[0].hypot(laid[3]).max(1e-3);
        let off = |pair: &Pair| {
            let (x, y) = pair.photo;
            let across = laid[0] * x + laid[1] * y + laid[2] - pair.copy.0;
            let down = laid[3] * x + laid[4] * y + laid[5] - pair.copy.1;
            across.hypot(down) / scale
        };
        let mut all: Vec<f32> = pairs.iter().map(off).collect();
        all.sort_by(f32::total_cmp);
        let most = (2.5 * all[all.len() / 2]).max(0.4);
        kept = pairs
            .iter()
            .filter(|pair| off(pair) <= most)
            .copied()
            .collect();
        if kept.len() < FEWEST {
            return None;
        }
    }
    Some((laid, kept.len()))
}

/// Solves three equations of three unknowns.
fn solved(mut rows: [[f64; 4]; 3]) -> Option<[f64; 3]> {
    for at in 0..3 {
        let largest = (at..3).max_by(|a, b| rows[*a][at].abs().total_cmp(&rows[*b][at].abs()))?;
        rows.swap(at, largest);
        let first = rows[at];
        if first[at].abs() < 1e-9 {
            return None;
        }
        for (other, row) in rows.iter_mut().enumerate() {
            if other != at {
                let by = row[at] / first[at];
                for (value, first) in row.iter_mut().zip(first) {
                    *value -= by * first;
                }
            }
        }
    }
    Some(std::array::from_fn(|at| rows[at][3] / rows[at][at]))
}

/// What is left of a copy once the photo is taken away.
struct Left(Grid);

impl Left {
    fn of(photo: &Grid, copy: &Grid, laid: &Laid) -> Left {
        let (back, there) = brought_back(copy, laid, photo.width, photo.height);
        let there = Grid {
            values: there
                .iter()
                .map(|there| f32::from(u8::from(*there)))
                .collect(),
            ..Grid::empty(0, 0)
        }
        .shaped_as(photo)
        .blurred(4.0);
        let (photo_fine, copy_fine) = (photo.fine(), back.fine());
        let squares = photo_fine.squared().blurred(10.0);
        let common = photo_fine.with(&copy_fine, |a, b| a * b).blurred(10.0);
        let gain = common.with(&squares, |common, squares| common / (squares + 0.5));
        let taken = photo_fine.with(&gain, |photo, gain| photo * gain);
        let mut left = copy_fine.with(&taken, |copy, taken| copy - taken);
        let usual = left.squared().blurred(10.0);
        let strength = photo.strength();
        for (at, value) in left.values.iter_mut().enumerate() {
            let usual = (usual.values[at] + 0.3).sqrt();
            *value = match there.values[at] > 0.98 {
                true => (*value / usual).clamp(-3.0, 3.0) * strength.values[at] / usual,
                false => 0.0,
            };
        }
        Left(left)
    }

    /// How much this looks like a pattern moved by so many points.
    fn like(&self, pattern: &Grid, across: usize, down: usize) -> f32 {
        let (mut both, mut whole) = (0.0_f64, 1e-9_f64);
        for (y, row) in self.0.values.chunks(self.0.width).enumerate() {
            let line = &pattern.values[(y + down) % SIDE * SIDE..][..SIDE];
            let (before, after) = line.split_at(across);
            let (mut of_row, mut squares) = (0.0_f32, 0.0_f32);
            for (left, pattern) in row.iter().zip(after.iter().chain(before)) {
                let product = left * pattern;
                of_row += product;
                squares += product * product;
            }
            both += f64::from(of_row);
            whole += f64::from(squares);
        }
        (both / whole.sqrt()) as f32
    }

    /// How many times more it looks like the pattern than like the same moved
    /// elsewhere, where only chance makes them alike.
    fn above_chance(&self, pattern: &Grid) -> f32 {
        let squares: f32 = (1..=BY_CHANCE)
            .map(|at| self.like(pattern, at * 397 % SIDE, at * 211 % SIDE))
            .map(|like| like * like)
            .sum();
        let chance = (squares / BY_CHANCE as f32).sqrt().max(1e-6);
        self.like(pattern, 0, 0) / chance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with something to see everywhere.
    fn scene(width: u32, height: u32) -> Pixels {
        let seed = 1.3;
        let mut rgb = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (x as f32 / width as f32, y as f32 / width as f32);
                let mut light = 128.0;
                for wave in 1..9 {
                    let wave = wave as f32;
                    let across = x * wave * (9.0 + seed) + (y * wave * 7.0 + seed).sin() * 2.0;
                    light += 60.0 / wave * (across + y * wave * wave * seed).sin();
                }
                rgb.extend([light, light * 0.8, 255.0 - light].map(|value| value as u8));
            }
        }
        Pixels { width, height, rgb }
    }

    #[test]
    fn a_hidden_code_changes_a_photo_too_little_to_be_seen_and_is_not_taken_for_another() {
        let photo = scene(900, 600);
        let mut copy = photo.clone();
        hide(&mut copy, "R7K2");
        let changes = photo.rgb.iter().zip(&copy.rgb);
        let changes: Vec<f64> = changes.map(|(a, b)| f64::from(a.abs_diff(*b))).collect();
        let usual = (changes.iter().map(|by| by * by).sum::<f64>() / changes.len() as f64).sqrt();
        assert!((0.3..2.5).contains(&usual), "{usual}");

        // Read with a code it does not bear: none is found in it.
        let found = FoundCopy::new(&copy);
        let told = found.compare(
            &photo,
            found.likeness(&photo).unwrap(),
            &["K7R2".to_string()],
        );
        assert_eq!((told.same, told.code), (true, None));
    }
}
