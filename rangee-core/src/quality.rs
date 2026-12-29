//! What rangée measures of a photo to tell the good ones from the others:
//! how sharp it is, how it is exposed, and a fingerprint that photos which
//! look alike nearly share. Measured once on a reduced picture and kept in
//! the album's database.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use fast_image_resize as fr;

use crate::faces::{FaceFinder, FaceMeasures, FacePart};
use crate::folder_db::{FileRecord, FolderDb};
use crate::heif::Pixels;
use crate::lens_check::Look;
use crate::metadata::{read_maker_note, sensor_width};
use crate::thumbs::{picture_stretched, picture_within};
use crate::{Error, Result};

/// The longer side of the picture photos are measured on, in pixels: the
/// same for every camera, so that their photos compare.
const EDGE: u32 = 1920;
/// Raised when the way photos are measured changes: what was measured
/// before is then measured again.
pub const VERSION: i64 = 5;

/// The side of the areas sharpness is looked for in, and how far apart
/// they start.
const AREA: usize = 64;
const AREA_STEP: usize = 32;
/// The share of the areas, the sharpest ones, that tell how sharp the
/// subject is: a portrait is sharp on its subject only.
const SHARPEST_SHARE: f64 = 0.05;
/// Greys from this one up are blown, down to this one crushed.
const BLOWN_FROM: u8 = 250;
const CRUSHED_TO: u8 = 5;
/// Grain is looked for in areas of this side, one in four, where nothing
/// else shows: neither dark nor light, and whose squares of `GRAIN_CELL`
/// are within `SMOOTH` greys of each other. The first quarter of them, from the
/// smoothest, tells: the others may hold detail. Under `LEAST_SMOOTH` areas
/// nothing is said.
const GRAIN_AREA: usize = 32;
const GRAIN_CELL: usize = 8;
const SMOOTH: f64 = 6.0;
const GRAIN_GREYS: std::ops::Range<f64> = 40.0..215.0;
const LEAST_SMOOTH: usize = 10;
/// The fingerprint tells the `FINGERPRINT_SIDE`² lowest frequencies of the
/// picture reduced to a square of `FINGERPRINT_PICTURE` pixels.
const FINGERPRINT_SIDE: usize = 16;
const FINGERPRINT_PICTURE: usize = 64;

/// The measures of one photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Measures {
    /// How much detail the whole picture holds; the higher the sharper.
    pub sharpness: f64,
    /// The same of its sharpest areas only.
    pub sharpest_areas: f64,
    /// The part of the picture that is nearly white, in percent.
    pub blown: f64,
    /// The part of the picture that is nearly black, in percent.
    pub crushed: f64,
    /// The mean grey, from 0 (black) to 255 (white).
    pub brightness: f64,
    /// How far greys spread around their mean.
    pub contrast: f64,
    /// 256 bits; pictures that look alike differ by few of them.
    pub fingerprint: [u8; 32],
    /// What was measured of its faces, when some were found.
    pub face: Option<FaceMeasures>,
    /// Where the eyes and the mouth are that count in it.
    pub face_parts: Vec<FacePart>,
    /// How much grain its smooth areas show at full size; `None` when it
    /// has too few, or when the camera was asked to add some.
    pub grain: Option<f64>,
    /// How many degrees it leans by, for a camera that writes it.
    pub leans: Option<f64>,
}

/// How many bits two fingerprints differ by, from 0 to 256.
pub fn distance(a: &[u8; 32], b: &[u8; 32]) -> u32 {
    a.iter().zip(b).map(|(a, b)| (a ^ b).count_ones()).sum()
}

/// How many bits the fingerprints of two photos differ by at most when
/// they are nearly the same picture, so that one description suits both.
/// Pictures that have nothing in common differ by about half of the 256.
/// Photos that look alike may differ more: see [`crate::alike`].
pub const USUAL_ALIKE_LIMIT: u32 = 80;

/// The groups of photos that look alike among those whose fingerprints are
/// given: two photos are in the same group when their fingerprints differ
/// by `limit` bits at most, or when a chain of such photos links them. Each
/// group tells its photos by their place in `fingerprints`, in order; a
/// photo like no other is in none.
pub fn alike_groups(fingerprints: &[[u8; 32]], limit: u32) -> Vec<Vec<usize>> {
    // As four numbers each, which compare faster than 32 bytes.
    let words: Vec<[u64; 4]> = fingerprints
        .iter()
        .map(|bytes| {
            let (parts, _) = bytes.as_chunks::<8>();
            [0, 1, 2, 3].map(|part| u64::from_be_bytes(parts[part]))
        })
        .collect();
    // Each photo points to an earlier one of its group, or to itself.
    let mut leader: Vec<usize> = (0..words.len()).collect();
    fn find(leader: &mut [usize], mut photo: usize) -> usize {
        while leader[photo] != photo {
            leader[photo] = leader[leader[photo]];
            photo = leader[photo];
        }
        photo
    }
    for later in 1..words.len() {
        for earlier in 0..later {
            let differing: u32 = (0..4)
                .map(|part| (words[later][part] ^ words[earlier][part]).count_ones())
                .sum();
            if differing <= limit {
                let (a, b) = (find(&mut leader, later), find(&mut leader, earlier));
                leader[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); words.len()];
    for photo in 0..words.len() {
        let first = find(&mut leader, photo);
        groups[first].push(photo);
    }
    groups.retain(|group| group.len() > 1);
    groups
}

/// What each measure weighs in the score of a photo, as in the tool
/// rangée takes its measures from: the subject being sharp matters most.
const SHARPNESS_WEIGHT: f64 = 3.0;
const SHARPEST_AREAS_WEIGHT: f64 = 6.0;
const BLOWN_WEIGHT: f64 = 1.0;
const CRUSHED_WEIGHT: f64 = 1.0;
const BALANCE_WEIGHT: f64 = 1.0;
const CONTRAST_WEIGHT: f64 = 1.0;
const EYES_SHARPNESS_WEIGHT: f64 = 4.0;
const EYES_OPEN_WEIGHT: f64 = 4.0;
const SMILE_WEIGHT: f64 = 2.0;
const GRAIN_WEIGHT: f64 = 1.0;
/// Shown only: a photo may lean on purpose.
const STRAIGHT_WEIGHT: f64 = 0.0;
/// The most stars a photo is given.
const MOST_STARS: usize = 5;

/// How many measures a photo is judged by.
pub const LEVELS: usize = 11;
/// Which of the [`levels`] tell the smile, and how open the eyes are.
pub const SMILE: usize = 3;
pub const EYES_OPEN: usize = 4;
/// What each of them weighs in the score, in the order of [`levels`].
const WEIGHTS: [f64; LEVELS] = [
    SHARPNESS_WEIGHT,
    SHARPEST_AREAS_WEIGHT,
    EYES_SHARPNESS_WEIGHT,
    SMILE_WEIGHT,
    EYES_OPEN_WEIGHT,
    BLOWN_WEIGHT,
    CRUSHED_WEIGHT,
    BALANCE_WEIGHT,
    CONTRAST_WEIGHT,
    GRAIN_WEIGHT,
    STRAIGHT_WEIGHT,
];

/// Where each measure of each photo of a group stands between the lowest
/// and the highest of the group, from 0 (the worst) to 1 (the best): its
/// sharpness, that of its sharpest areas, that of the eyes, the smile, how
/// open the eyes are, how little is blown, how little is crushed, how close
/// to mid grey it is, its contrast, how little grain it shows, how straight
/// it is. A photo without a face has none of the three that are of the face,
/// nor one whose grain or lean is not known the last two.
pub fn levels(album: &[Measures]) -> Vec<[Option<f64>; LEVELS]> {
    // How far a photo is from mid grey counts against it.
    let balance = |measures: &Measures| -(measures.brightness - 128.0).abs();
    type Part = Box<dyn Fn(&Measures) -> Option<f64>>;
    let parts: [Part; LEVELS] = [
        Box::new(|m| Some(m.sharpness)),
        Box::new(|m| Some(m.sharpest_areas)),
        Box::new(|m| m.face.map(|face| face.eyes_sharpness)),
        Box::new(|m| m.face.map(|face| face.smile)),
        Box::new(|m| m.face.map(|face| face.eyes_open)),
        Box::new(|m| Some(-m.blown)),
        Box::new(|m| Some(-m.crushed)),
        Box::new(move |m| Some(balance(m))),
        Box::new(|m| Some(m.contrast)),
        Box::new(|m| m.grain.map(|grain| -grain)),
        Box::new(|m| m.leans.map(|leans| -leans)),
    ];
    let mut levels = vec![[None; LEVELS]; album.len()];
    for (part, value) in parts.iter().enumerate() {
        let values: Vec<Option<f64>> = album.iter().map(value).collect();
        let known = || values.iter().flatten().copied();
        let lowest = known().fold(f64::INFINITY, f64::min);
        let highest = known().fold(f64::NEG_INFINITY, f64::max);
        for (levels, value) in levels.iter_mut().zip(&values) {
            // A measure every photo shares tells none from the others.
            levels[part] = value.map(|value| {
                if highest > lowest {
                    (value - lowest) / (highest - lowest)
                } else {
                    1.0
                }
            });
        }
    }
    levels
}

/// How good each photo of a group is next to the others, from 0 to 1: the
/// weighted mean of its [`levels`]. A photo without a face is scored by its
/// other measures alone.
pub fn scores(album: &[Measures]) -> Vec<f64> {
    levels(album).iter().map(score).collect()
}

/// The score of a photo whose [`levels`] are known.
pub fn score(levels: &[Option<f64>; LEVELS]) -> f64 {
    let known = || {
        levels
            .iter()
            .zip(WEIGHTS)
            .filter_map(|(level, weight)| Some(((*level)?, weight)))
    };
    let sum: f64 = known().map(|(level, weight)| level * weight).sum();
    sum / known().map(|(_, weight)| weight).sum::<f64>()
}

/// How many pixels of a picture have each value of red, of green and of
/// blue, from 0 to 255.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    pub red: [u32; 256],
    pub green: [u32; 256],
    pub blue: [u32; 256],
}

/// The histogram of a picture given as its pixels, `channels` bytes each,
/// of which the first three are red, green and blue.
pub fn histogram(pixels: &[u8], channels: usize) -> Histogram {
    let mut histogram = Histogram {
        red: [0; 256],
        green: [0; 256],
        blue: [0; 256],
    };
    for pixel in pixels.chunks_exact(channels) {
        histogram.red[usize::from(pixel[0])] += 1;
        histogram.green[usize::from(pixel[1])] += 1;
        histogram.blue[usize::from(pixel[2])] += 1;
    }
    histogram
}

/// The place of each score among the others, 1 for the best; equal scores
/// share a place.
pub fn ranks(scores: &[f64]) -> Vec<usize> {
    scores
        .iter()
        .map(|score| 1 + scores.iter().filter(|other| *other > score).count())
        .collect()
}

/// The stars rangée gives by itself to each photo of an album, from 1 to
/// 5, by comparing them: their scores rank the photos, and each fifth of
/// them, from the worst, gets one more star. Photos that rank the same get
/// the same stars; the best always get 5.
pub fn automatic_stars(album: &[Measures]) -> Vec<u8> {
    let scores = scores(album);
    scores
        .iter()
        .map(|score| {
            let no_better = scores.iter().filter(|other| *other <= score).count();
            (no_better * MOST_STARS).div_ceil(album.len()) as u8
        })
        .collect()
}

/// How much grain the smooth areas of a picture show: how far each pixel is
/// from what those around it tell, once slopes and curves are taken out
/// (Immerkær's method). To be given at full size: a reduced one hides it.
fn grain(picture: &Pixels) -> Option<f64> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let grey = grey_of(picture);
    let across = GRAIN_AREA / GRAIN_CELL;
    let mut found = Vec::new();
    // A pixel short of the edges: each one is compared with its neighbours.
    for top in (1..height.saturating_sub(GRAIN_AREA)).step_by(2 * GRAIN_AREA) {
        for left in (1..width.saturating_sub(GRAIN_AREA)).step_by(2 * GRAIN_AREA) {
            let mut cells = [0u32; (GRAIN_AREA / GRAIN_CELL).pow(2)];
            let mut squares = 0i64;
            for y in 0..GRAIN_AREA {
                let row = (top + y) * width + left;
                for x in 0..GRAIN_AREA {
                    let at = row + x;
                    let of = |place: usize| i64::from(grey[place]);
                    let (above, below) = (at - width, at + width);
                    let odd = of(above - 1) + of(above + 1) + of(below - 1) + of(below + 1)
                        - 2 * (of(above) + of(below) + of(at - 1) + of(at + 1))
                        + 4 * of(at);
                    squares += odd * odd;
                    cells[y / GRAIN_CELL * across + x / GRAIN_CELL] += u32::from(grey[at]);
                }
            }
            let means = cells.map(|sum| f64::from(sum) / GRAIN_CELL.pow(2) as f64);
            let darkest = means.into_iter().fold(f64::INFINITY, f64::min);
            let lightest = means.into_iter().fold(f64::NEG_INFINITY, f64::max);
            if GRAIN_GREYS.contains(&darkest)
                && GRAIN_GREYS.contains(&lightest)
                && lightest - darkest < SMOOTH
            {
                // 36 is the sum of the squares of what each pixel counts for.
                let pixels = (GRAIN_AREA * GRAIN_AREA) as f64;
                found.push((squares as f64 / pixels / 36.0).sqrt());
            }
        }
    }
    if found.len() < LEAST_SMOOTH {
        return None;
    }
    found.sort_by(f64::total_cmp);
    Some(found[found.len() / 4])
}

/// The grain of the photo in `path`, and by how much it leans: the two that
/// are not measured on its reduced picture.
fn grain_and_lean(path: &Path) -> Result<(Option<f64>, Option<f64>)> {
    let note = read_maker_note(path).map_err(Error::io(path))?;
    let grain = match note.grain_added {
        // Chosen, not suffered; and the full size takes long to read.
        true => None,
        // As the lens made it: put right, a squeezed photo would have its
        // grain smoothed.
        false => picture_stretched(path, u32::MAX, 1.0)?.and_then(|picture| grain(&picture)),
    };
    Ok((grain, note.leans))
}

fn grey_of(picture: &Pixels) -> Vec<u8> {
    picture
        .rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|rgb| {
            let weighted =
                299 * u32::from(rgb[0]) + 587 * u32::from(rgb[1]) + 114 * u32::from(rgb[2]);
            ((weighted + 500) / 1000) as u8
        })
        .collect()
}

/// Measures a reduced picture, but for its faces: see `FaceFinder`. Its
/// grain and its lean are told by its file: see `grain_and_lean`.
pub fn measure(picture: &Pixels) -> std::result::Result<Measures, String> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let grey = grey_of(picture);
    if grey.is_empty() || grey.len() != width * height {
        return Err(format!(
            "{} pixels in a picture of {width} by {height}",
            grey.len()
        ));
    }

    let count = grey.len() as f64;
    let share = |wanted: &dyn Fn(u8) -> bool| {
        100.0 * grey.iter().filter(|value| wanted(**value)).count() as f64 / count
    };
    let (brightness, grey_variance) = mean_and_variance(grey.iter().map(|value| f64::from(*value)));
    let detail = Detail::of(&grey, width, height);
    Ok(Measures {
        sharpness: detail.variance(0, 0, detail.width, detail.height),
        sharpest_areas: detail.of_sharpest_areas(),
        blown: share(&|value| value >= BLOWN_FROM),
        crushed: share(&|value| value <= CRUSHED_TO),
        brightness,
        contrast: grey_variance.sqrt(),
        fingerprint: fingerprint(&grey, width, height)?,
        face: None,
        face_parts: Vec::new(),
        grain: None,
        leans: None,
    })
}

fn mean_and_variance(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (mut count, mut sum, mut squares) = (0.0, 0.0, 0.0);
    for value in values {
        count += 1.0;
        sum += value;
        squares += value * value;
    }
    if count == 0.0 {
        return (0.0, 0.0);
    }
    let mean = sum / count;
    (mean, (squares / count - mean * mean).max(0.0))
}

/// How each pixel differs from its four neighbours (the Laplacian), for
/// every pixel that has four: a blurred picture has little of it anywhere,
/// so that how much it varies tells how sharp the picture is.
struct Detail {
    width: usize,
    height: usize,
    values: Vec<i32>,
}

impl Detail {
    fn of(grey: &[u8], width: usize, height: usize) -> Detail {
        let (inner_width, inner_height) = (width.saturating_sub(2), height.saturating_sub(2));
        let mut values = Vec::with_capacity(inner_width * inner_height);
        let at = |x: usize, y: usize| i32::from(grey[y * width + x]);
        for y in 1..=inner_height {
            for x in 1..=inner_width {
                values
                    .push(at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1) - 4 * at(x, y));
            }
        }
        Detail {
            width: inner_width,
            height: inner_height,
            values,
        }
    }

    fn variance(&self, left: usize, top: usize, width: usize, height: usize) -> f64 {
        let rows = (top..top + height).flat_map(|y| {
            let start = y * self.width + left;
            &self.values[start..start + width]
        });
        mean_and_variance(rows.map(|value| f64::from(*value))).1
    }

    /// The mean of the sharpest areas; of the whole picture when it is too
    /// small to hold one.
    fn of_sharpest_areas(&self) -> f64 {
        if self.width < AREA || self.height < AREA {
            return self.variance(0, 0, self.width, self.height);
        }
        let mut areas = Vec::new();
        for top in (0..=self.height - AREA).step_by(AREA_STEP) {
            for left in (0..=self.width - AREA).step_by(AREA_STEP) {
                areas.push(self.variance(left, top, AREA, AREA));
            }
        }
        areas.sort_by(|a, b| b.total_cmp(a));
        let kept = ((areas.len() as f64 * SHARPEST_SHARE) as usize).max(1);
        areas[..kept].iter().sum::<f64>() / kept as f64
    }
}

/// The fingerprint of a picture: of its lowest frequencies (a discrete
/// cosine transform of the picture reduced to a small square), which are
/// above their median. Small changes of framing or light change few bits.
fn fingerprint(grey: &[u8], width: usize, height: usize) -> std::result::Result<[u8; 32], String> {
    const N: usize = FINGERPRINT_PICTURE;
    const SIDE: usize = FINGERPRINT_SIDE;
    let source = fr::images::ImageRef::new(width as u32, height as u32, grey, fr::PixelType::U8)
        .map_err(|error| error.to_string())?;
    let mut small = fr::images::Image::new(N as u32, N as u32, fr::PixelType::U8);
    fr::Resizer::new()
        .resize(&source, &mut small, None)
        .map_err(|error| error.to_string())?;
    let small = small.buffer();

    let cosine = |frequency: usize, at: usize| {
        (std::f64::consts::PI * frequency as f64 * (2 * at + 1) as f64 / (2 * N) as f64).cos()
    };
    // Down the columns first, then along the rows, the lowest only.
    let mut columns = [[0.0; N]; SIDE];
    for (v, row) in columns.iter_mut().enumerate() {
        for (x, value) in row.iter_mut().enumerate() {
            *value = (0..N)
                .map(|y| f64::from(small[y * N + x]) * cosine(v, y))
                .sum();
        }
    }
    let mut lowest = [0.0; SIDE * SIDE];
    for v in 0..SIDE {
        for u in 0..SIDE {
            lowest[v * SIDE + u] = (0..N).map(|x| columns[v][x] * cosine(u, x)).sum();
        }
    }
    let mut sorted = lowest;
    sorted.sort_by(f64::total_cmp);
    let median = (sorted[SIDE * SIDE / 2 - 1] + sorted[SIDE * SIDE / 2]) / 2.0;
    let mut bits = [0u8; 32];
    for (index, value) in lowest.iter().enumerate() {
        if *value > median {
            bits[index / 8] |= 0x80 >> (index % 8);
        }
    }
    Ok(bits)
}

/// A file of an album that could not be measured, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotMeasured {
    pub name: String,
    pub reason: String,
}

/// What is worked out of the pictures of an album: either can be asked
/// for alone, and both come from one reading of each picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looking {
    /// Sharpness, exposure, contrast, and what tells look-alikes.
    pub measures: bool,
    /// The faces that show.
    pub faces: bool,
}

impl Looking {
    pub const BOTH: Looking = Looking {
        measures: true,
        faces: true,
    };
}

/// Measures the photos of an album that were not yet, and looks for their
/// faces: see [`fill`].
pub fn fill_measures(
    album_dir: &Path,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize, usize),
) -> Result<Vec<NotMeasured>> {
    fill(album_dir, Looking::BOTH, cancel, on_photo)
}

/// Works out what `looking` asks of the photos of an album that lack it,
/// on the JPEG of each or failing that on its HEIF or raw file; a photo
/// none of whose files gives a picture is recorded as having nothing to
/// measure and no face. `on_photo` is told, after each photo looked at, how
/// many were and how many there were to look at.
/// Returns the files whose picture could not be read; stopping early is
/// not an error.
pub fn fill(
    album_dir: &Path,
    looking: Looking,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize, usize),
) -> Result<Vec<NotMeasured>> {
    fill_among(album_dir, looking, None, cancel, on_photo)
}

/// As [`fill`], for the photos named in `stems` only when given.
pub fn fill_among(
    album_dir: &Path,
    looking: Looking,
    stems: Option<&[String]>,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize, usize),
) -> Result<Vec<NotMeasured>> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    let mut photos = folder.files_by_photo()?;
    let lacks =
        |names: &[String], stem: &str| names.iter().any(|name| name.eq_ignore_ascii_case(stem));
    if let Some(stems) = stems {
        photos.retain(|photo| lacks(stems, &photo[0].stem));
    }
    let unmeasured = folder.unmeasured()?;
    let unlooked = folder.faces_unlooked()?;
    let not_placed = folder.faces_not_placed()?;
    let to_measure = |stem: &str| looking.measures && lacks(&unmeasured, stem);
    let to_look = |stem: &str| looking.faces && lacks(&unlooked, stem);
    // The faces of a photo also tell of its lens, when the camera could not.
    let lens_unlooked = folder.lens_unlooked()?;
    let to_check_lens = |stem: &str| looking.faces && lacks(&lens_unlooked, stem);
    let waiting = photos
        .iter()
        .map(|photo| &photo[0].stem)
        .filter(|stem| to_measure(stem) || to_look(stem) || to_check_lens(stem))
        .count();
    if waiting == 0 {
        return Ok(Vec::new());
    }
    // Made when a face is first looked for: measuring alone needs none.
    let mut finder = None;
    let mut failed = Vec::new();
    let mut looked_at = 0;
    for photo in &photos {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let stem = &photo[0].stem;
        let (measuring, looking_for_faces) = (to_measure(stem), to_look(stem));
        if to_check_lens(stem) {
            let finder = match &mut finder {
                Some(finder) => finder,
                none => none.insert(FaceFinder::new().map_err(Error::Faces)?),
            };
            folder.set_lens_look(stem, &lens_look(album_dir, photo, finder)?)?;
            if !measuring && !looking_for_faces {
                looked_at += 1;
                on_photo(looked_at, waiting);
            }
        }
        if !measuring && !looking_for_faces {
            continue;
        }
        // The main face counts in the stars of a photo: it is measured
        // again with the photo when its faces were looked for before.
        let with_faces = looking_for_faces || !lacks(&unlooked, stem);
        if with_faces && finder.is_none() {
            finder = Some(FaceFinder::new().map_err(Error::Faces)?);
        }
        let mut measured = None;
        let mut seen = None;
        for file in photo.iter() {
            let path = album_dir.join(&file.name);
            let read = picture_within(&path, EDGE).and_then(|picture| {
                picture
                    .map(|picture| {
                        let measures = measuring.then(|| measure(&picture)).transpose()?;
                        let looked = match (&finder, with_faces) {
                            (Some(finder), true) => Some(finder.look(&picture)?),
                            _ => None,
                        };
                        Ok((measures, looked))
                    })
                    .transpose()
                    .map_err(|reason: String| Error::Picture {
                        path: path.clone(),
                        reason,
                    })
            });
            let read = read.and_then(|mut found| {
                if let Some((Some(measures), _)) = &mut found {
                    (measures.grain, measures.leans) = grain_and_lean(&path)?;
                }
                Ok(found)
            });
            match read {
                Ok(Some((measures, looked))) => {
                    measured = measures;
                    seen = looked;
                    break;
                }
                Ok(None) => {}
                Err(Error::Picture { reason, .. }) => failed.push(NotMeasured {
                    name: file.name.clone(),
                    reason,
                }),
                Err(error) => return Err(error),
            }
        }
        // Faces known already are not lost with the picture they were on.
        if seen.is_none() && !measuring && lacks(&not_placed, stem) {
            folder.leave_faces_not_placed(stem)?;
            looked_at += 1;
            on_photo(looked_at, waiting);
            continue;
        }
        let seen = seen.unwrap_or_default();
        if measuring {
            if let Some(measures) = &mut measured {
                measures.face = seen.main;
                measures.face_parts = seen.parts.clone();
            }
            folder.set_measures(stem, measured.as_ref())?;
        }
        if looking_for_faces {
            if !measuring {
                folder.set_main_face(stem, seen.main.as_ref(), &seen.parts)?;
            }
            // A face that was given a name may be gone, now that the photo
            // is looked at again: its XMP file follows.
            let named = !folder.people_of(stem)?.is_empty();
            folder.set_faces(stem, &seen.clear)?;
            if named {
                folder.name_people_in_sidecar(stem)?;
            }
        }
        looked_at += 1;
        on_photo(looked_at, waiting);
    }
    // The album says more than it did: the master is to read it again.
    if looked_at > 0 {
        folder.write_manifest_and_state()?;
    }
    Ok(failed)
}

/// What the faces of a photo tell of its lens, on the first of its files that
/// gives a picture. A file that gives none is told when it is measured.
fn lens_look(album_dir: &Path, photo: &[FileRecord], finder: &FaceFinder) -> Result<Look> {
    for file in photo {
        let path = album_dir.join(&file.name);
        let picture = match picture_stretched(&path, EDGE, 1.0) {
            Ok(Some(picture)) => picture,
            Ok(None) | Err(Error::Picture { .. }) => continue,
            Err(error) => return Err(error),
        };
        let film = sensor_width(&path).map_err(Error::io(&path))?;
        return finder
            .look_at_lens(&picture, film)
            .map_err(|reason| Error::Picture { path, reason });
    }
    Ok(Look::default())
}

/// Forgets what `looking` tells of the photos of an album, of those named
/// in `stems` when given, so that it can be worked out again. A face the
/// user said something of stays.
pub fn erase(album_dir: &Path, looking: Looking, stems: Option<&[String]>) -> Result<()> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    for stem in folder.photo_stems()? {
        if stems.is_some_and(|stems| !stems.iter().any(|named| named.eq_ignore_ascii_case(&stem))) {
            continue;
        }
        if looking.measures {
            folder.forget_measures(&stem)?;
        }
        if looking.faces {
            folder.forget_faces(&stem)?;
        }
    }
    // The album says less than it did: the master is to read it again.
    folder.write_manifest_and_state()?;
    Ok(())
}

/// How many photos of an album are still to measure.
pub fn missing_measures(album_dir: &Path) -> Result<usize> {
    Ok(FolderDb::open_or_create(album_dir)?.unmeasured()?.len())
}

/// How many photos of an album lack something of what `looking` asks.
pub fn missing(album_dir: &Path, looking: Looking) -> Result<usize> {
    let folder = FolderDb::open_or_create(album_dir)?;
    let mut lacking = Vec::new();
    if looking.measures {
        lacking.extend(folder.unmeasured()?);
    }
    if looking.faces {
        lacking.extend(folder.faces_unlooked()?);
        lacking.extend(folder.lens_unlooked()?);
    }
    lacking.sort_by_key(|stem| stem.to_lowercase());
    lacking.dedup_by_key(|stem| stem.to_lowercase());
    Ok(lacking.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of `width` by `height` whose grey at each place is given.
    fn picture(width: u32, height: u32, grey: impl Fn(u32, u32) -> u8) -> Pixels {
        let mut rgb = Vec::new();
        for y in 0..height {
            for x in 0..width {
                rgb.extend_from_slice(&[grey(x, y); 3]);
            }
        }
        Pixels { width, height, rgb }
    }

    /// Squares of `size` pixels, black and white in turn.
    fn checkers(size: u32) -> impl Fn(u32, u32) -> u8 {
        move |x, y| {
            if (x / size + y / size).is_multiple_of(2) {
                255
            } else {
                0
            }
        }
    }

    /// The mean of each square of `radius` around a pixel: a blur.
    fn blurred(sharp: &Pixels, radius: i64) -> Pixels {
        let (width, height) = (i64::from(sharp.width), i64::from(sharp.height));
        picture(sharp.width, sharp.height, |x, y| {
            let (mut sum, mut count) = (0u32, 0u32);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let (px, py) = (i64::from(x) + dx, i64::from(y) + dy);
                    if (0..width).contains(&px) && (0..height).contains(&py) {
                        sum += u32::from(sharp.rgb[(py * width + px) as usize * 3]);
                        count += 1;
                    }
                }
            }
            (sum / count) as u8
        })
    }

    #[test]
    fn a_flat_picture_has_no_detail_and_no_contrast() {
        let measures = measure(&picture(200, 100, |_, _| 128)).unwrap();
        assert_eq!(measures.sharpness, 0.0);
        assert_eq!(measures.sharpest_areas, 0.0);
        assert_eq!(measures.contrast, 0.0);
        assert_eq!(measures.brightness, 128.0);
        assert_eq!((measures.blown, measures.crushed), (0.0, 0.0));
    }

    #[test]
    fn exposure_tells_the_white_and_the_black_parts() {
        // A quarter white, a quarter black, the rest mid grey.
        let measures = measure(&picture(400, 100, |x, _| match x {
            0..100 => 255,
            100..200 => 0,
            _ => 128,
        }))
        .unwrap();
        assert_eq!((measures.blown, measures.crushed), (25.0, 25.0));
        assert_eq!(measures.brightness, 127.75);
        // Greys of 250 and of 5 count, 249 and 6 do not.
        let edges = measure(&picture(4, 1, |x, _| [250, 249, 5, 6][x as usize])).unwrap();
        assert_eq!((edges.blown, edges.crushed), (25.0, 25.0));
    }

    #[test]
    fn a_blurred_picture_is_less_sharp() {
        let sharp = picture(320, 240, checkers(8));
        let sharp_measures = measure(&sharp).unwrap();
        let blurred_measures = measure(&blurred(&sharp, 3)).unwrap();
        assert!(sharp_measures.sharpness > 10.0 * blurred_measures.sharpness);
        assert!(sharp_measures.sharpest_areas > 10.0 * blurred_measures.sharpest_areas);
    }

    #[test]
    fn a_picture_sharp_in_one_corner_is_sharp_by_its_sharpest_areas() {
        // Detail in the top left sixteenth only, as a portrait in front of
        // a blurred background.
        let corner = picture(640, 640, |x, y| {
            if x < 160 && y < 160 {
                checkers(4)(x, y)
            } else {
                128
            }
        });
        let all_over = picture(640, 640, checkers(4));
        let (corner, all_over) = (measure(&corner).unwrap(), measure(&all_over).unwrap());
        assert!(corner.sharpness < all_over.sharpness / 10.0);
        assert!(corner.sharpest_areas > all_over.sharpest_areas * 0.9);
    }

    #[test]
    fn a_picture_smaller_than_an_area_is_measured_whole() {
        let measures = measure(&picture(40, 30, checkers(2))).unwrap();
        assert!(measures.sharpness > 0.0);
        assert_eq!(measures.sharpest_areas, measures.sharpness);
    }

    #[test]
    fn pictures_that_look_alike_have_close_fingerprints() {
        let scene = |shift: u32, light: u8| {
            picture(600, 400, move |x, y| {
                let x = x + shift;
                let value = (x * 255 / 600 + ((x / 60 + y / 80) % 2) * 60).min(235) as u8;
                value + light
            })
        };
        let first = measure(&scene(0, 0)).unwrap().fingerprint;
        assert_eq!(distance(&first, &first), 0);
        // The same scene a little to the side and a little lighter.
        let again = measure(&scene(6, 12)).unwrap().fingerprint;
        // Another scene altogether.
        let other = measure(&picture(600, 400, |x, y| ((x / 7) * (y / 5) % 256) as u8))
            .unwrap()
            .fingerprint;
        let (alike, unlike) = (distance(&first, &again), distance(&first, &other));
        // Unrelated pictures differ by about half of the 256 bits.
        assert!(unlike > 100, "{unlike}");
        assert!(alike < unlike / 2, "{alike} against {unlike}");
    }

    fn measures(sharpest_areas: f64) -> Measures {
        Measures {
            sharpness: 50.0,
            sharpest_areas,
            blown: 0.0,
            crushed: 0.0,
            brightness: 128.0,
            contrast: 60.0,
            fingerprint: [0; 32],
            face: None,
            face_parts: Vec::new(),
            grain: None,
            leans: None,
        }
    }

    #[test]
    fn the_photos_of_an_album_get_stars_by_fifths_from_the_worst() {
        let album: Vec<Measures> = [
            300.0, 100.0, 500.0, 200.0, 400.0, 150.0, 250.0, 350.0, 450.0, 50.0,
        ]
        .map(measures)
        .to_vec();
        assert_eq!(automatic_stars(&album), [3, 1, 5, 2, 4, 2, 3, 4, 5, 1]);
    }

    #[test]
    fn the_best_photo_of_an_album_has_five_stars_however_few_there_are() {
        assert_eq!(automatic_stars(&[]), [] as [u8; 0]);
        assert_eq!(automatic_stars(&[measures(10.0)]), [5]);
        assert_eq!(automatic_stars(&[measures(10.0), measures(20.0)]), [3, 5]);
        // Photos nothing tells apart rank the same.
        assert_eq!(
            automatic_stars(&[measures(7.0), measures(7.0), measures(7.0)]),
            [5, 5, 5]
        );
    }

    #[test]
    fn scores_put_the_best_of_a_group_at_one_and_rank_the_photos() {
        let group = [measures(300.0), measures(100.0), measures(500.0)];
        let scored = scores(&group);
        // What the three share counts the same for each: only what tells
        // them apart spreads them, and the best on every measure has 1.
        assert_eq!(scored[2], 1.0);
        assert!(scored[1] < scored[0] && scored[0] < scored[2]);
        assert!(scored[1] >= 0.0);
        assert_eq!(ranks(&scored), [2, 3, 1]);
        // Photos nothing tells apart score the same, and share a place.
        let same = scores(&[measures(7.0), measures(7.0)]);
        assert_eq!(same, [1.0, 1.0]);
        assert_eq!(ranks(&same), [1, 1]);
        assert_eq!(ranks(&[0.5, 0.9, 0.5, 0.1]), [2, 1, 2, 4]);
    }

    #[test]
    fn levels_place_each_measure_between_the_worst_and_the_best_of_the_group() {
        let soft_and_dark = Measures {
            crushed: 30.0,
            ..measures(100.0)
        };
        let placed = levels(&[measures(500.0), soft_and_dark, measures(300.0)]);
        // The second measure is the sharpness of the sharpest areas.
        assert_eq!(
            [placed[0][1], placed[1][1], placed[2][1]],
            [Some(1.0), Some(0.0), Some(0.5)]
        );
        // The less is crushed, the better.
        assert_eq!([placed[0][6], placed[1][6]], [Some(1.0), Some(0.0)]);
        // None has a face: nothing is said of eyes or smile.
        assert_eq!(placed[0][2..5], [None, None, None]);
    }

    #[test]
    fn a_histogram_counts_the_pixels_of_each_value_of_each_colour() {
        // Two pixels with a fourth byte that is not a colour.
        let counted = histogram(&[255, 0, 10, 99, 255, 3, 10, 99], 4);
        assert_eq!(counted.red[255], 2);
        assert_eq!((counted.green[0], counted.green[3]), (1, 1));
        assert_eq!(counted.blue[10], 2);
        assert_eq!(counted.red.iter().sum::<u32>(), 2);
        assert_eq!(counted.blue[99], 0);
    }

    #[test]
    fn sharpness_on_the_subject_outweighs_exposure() {
        let sharp_but_dark = Measures {
            crushed: 30.0,
            brightness: 60.0,
            ..measures(900.0)
        };
        let soft_but_well_exposed = measures(100.0);
        assert_eq!(
            automatic_stars(&[sharp_but_dark, soft_but_well_exposed]),
            [5, 3]
        );
    }

    /// A fingerprint with its `bits` first bits set.
    fn print(bits: usize) -> [u8; 32] {
        let mut fingerprint = [0u8; 32];
        for bit in 0..bits {
            fingerprint[bit / 8] |= 0x80 >> (bit % 8);
        }
        fingerprint
    }

    #[test]
    fn photos_within_the_limit_of_one_another_are_a_group() {
        // 0 and 10 bits are 10 apart, 200 and 205 are 5 apart; 100 is far
        // from all.
        let prints = [print(0), print(200), print(10), print(100), print(205)];
        assert_eq!(alike_groups(&prints, 10), [vec![0, 2], vec![1, 4]]);
        // One bit stricter, and the first two are no longer alike.
        assert_eq!(alike_groups(&prints, 9), [vec![1, 4]]);
        assert_eq!(alike_groups(&prints, 4), [] as [Vec<usize>; 0]);
        assert_eq!(alike_groups(&[], 80), [] as [Vec<usize>; 0]);
    }

    #[test]
    fn a_chain_of_photos_alike_two_by_two_is_one_group() {
        // Each is 10 from the next, the first 30 from the last.
        let prints = [print(30), print(0), print(20), print(10)];
        assert_eq!(alike_groups(&prints, 10), [vec![0, 1, 2, 3]]);
    }

    #[test]
    fn grain_is_told_in_smooth_areas_and_not_from_what_the_photo_shows() {
        // Noise that comes out the same each time, `strength` greys either
        // way, over a slope.
        let noisy = |strength: u32| {
            picture(1200, 800, |x, y| {
                let mixed = (x * 7919 + y * 104_729).wrapping_mul(2_654_435_761);
                let noise = (mixed ^ (mixed >> 15)).wrapping_mul(2_246_822_519) >> 16;
                (100 + x / 20 + noise % (2 * strength + 1) - strength) as u8
            })
        };
        let (clean, some, more) = (grain(&noisy(0)), grain(&noisy(2)), grain(&noisy(6)));
        assert!(clean.unwrap() < 0.4, "{clean:?}");
        assert!(
            some.unwrap() > 1.0 && more.unwrap() > 2.0 * some.unwrap(),
            "{some:?} {more:?}"
        );
        // Detail everywhere, or a photo all white: nothing is said.
        let busy = picture(
            1200,
            800,
            |x, y| if (x / 9 + y / 9) % 2 == 0 { 60 } else { 200 },
        );
        assert_eq!(grain(&picture(1200, 800, |_, _| 255)), None);
        assert_eq!(grain(&picture(20, 20, |_, _| 128)), None);
        assert_eq!(grain(&busy), None);
    }

    #[test]
    fn grain_lowers_the_score_and_a_lean_is_only_shown() {
        let with = |grain: f64, leans: f64| Measures {
            grain: Some(grain),
            leans: Some(leans),
            ..measures(100.0)
        };
        let album = [with(0.5, 0.0), with(2.0, 0.0), with(0.5, 4.0)];
        let scored = scores(&album);
        assert!(scored[1] < scored[0]);
        assert_eq!(scored[2], scored[0]);
        let placed = levels(&album);
        assert_eq!([placed[0][9], placed[1][9]], [Some(1.0), Some(0.0)]);
        assert_eq!([placed[0][10], placed[2][10]], [Some(1.0), Some(0.0)]);
        // The first is the best at all it is judged by, whatever it leans.
        assert_eq!(score(&placed[0]), 1.0);
        assert_eq!(score(&placed[2]), 1.0);
        // A camera that writes no lean: no level.
        assert_eq!(levels(&[measures(1.0)])[0][9..], [None, None]);
    }

    #[test]
    fn a_face_counts_for_the_photos_that_have_one() {
        let with_face = |eyes_sharpness: f64, eyes_open: f64| Measures {
            face: Some(FaceMeasures {
                eyes_sharpness,
                eyes_open,
                smile: 0.4,
            }),
            face_parts: Vec::new(),
            ..measures(100.0)
        };
        // The same but for the eyes: sharp and open, sharp and closed,
        // blurred and closed.
        let album = [
            with_face(600.0, 0.3),
            with_face(600.0, 0.02),
            with_face(10.0, 0.02),
        ];
        assert_eq!(automatic_stars(&album), [5, 4, 2]);
        // A photo without a face is neither above nor below those with
        // one for that: the same measures otherwise rank it with the best.
        let album = [
            with_face(600.0, 0.3),
            measures(100.0),
            with_face(10.0, 0.02),
        ];
        assert_eq!(automatic_stars(&album), [5, 5, 2]);
    }

    #[test]
    fn a_picture_without_pixels_is_refused() {
        assert!(
            measure(&Pixels {
                width: 0,
                height: 0,
                rgb: Vec::new()
            })
            .is_err()
        );
    }
}
