//! The text written on a photo: signs, posters, labels, clothes. Where it is
//! and what it says are told by the models of PaddleOCR (PP-OCRv5), compiled
//! into the program and run on this computer (see `models/README.md`).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use fast_image_resize as fr;
use icu_normalizer::DecomposingNormalizerBorrowed;
use tract_onnx::prelude::*;

use crate::folder_db::FolderDb;
use crate::heif::Pixels;
use crate::quality::NotMeasured;
use crate::thumbs::picture_within;
use crate::{Error, Result};

static FINDER: &[u8] = include_bytes!("../models/text_finder_ppocrv5_mobile.onnx");
static LATIN: &[u8] = include_bytes!("../models/text_reader_latin_ppocrv5_mobile.onnx");
static LATIN_SIGNS: &str = include_str!("../models/text_reader_latin_ppocrv5_mobile.txt");
static ASIAN: &[u8] = include_bytes!("../models/text_reader_ppocrv5_mobile.onnx");
static ASIAN_SIGNS: &str = include_str!("../models/text_reader_ppocrv5_mobile.txt");

/// The way of reading, kept with what was read: a photo read in an earlier
/// way is read again.
pub const VERSION: i64 = 1;

/// The longer side of the picture text is looked for in, in pixels: smaller,
/// small text is lost; larger, it takes much longer for little more.
const FINDER_EDGE: u32 = 2048;
/// The longer side of the picture it is read from.
const READER_EDGE: u32 = 4096;
/// The finder wants sides that are a multiple of this.
const FINDER_STEP: usize = 32;
/// The colours the finder was trained on: their mean and how far they
/// spread, blue first.
const FINDER_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const FINDER_SPREAD: [f32; 3] = [0.229, 0.224, 0.225];
/// A pixel is text from here on, and a place is when its pixels are this
/// much on average; it is then made larger, for the finder marks the middle
/// of the letters only. These three are those its authors give.
const TEXT_PIXEL: f32 = 0.3;
const TEXT_PLACE: f32 = 0.6;
const ROOM_AROUND_TEXT: f32 = 1.5;
/// The fewest pixels of the finder that make a place.
const SMALLEST_PLACE: usize = 10;

/// The height a reader wants a line of text at, in pixels, and the widths it
/// is run for, since it is made ready for each: a line takes the first it
/// fits in. A longer one is squeezed.
const LINE_HEIGHT: usize = 48;
const LINE_WIDTHS: [usize; 5] = [160, 320, 640, 1280, 2560];
/// A place this much taller than wide is a line that goes down.
const GOES_DOWN: f32 = 1.5;
/// How many points are looked at, each way, for a pixel of a line.
const MOST_POINTS: usize = 4;

/// How sure a reader must be of a line for it to be kept.
const SURE: f32 = 0.65;
/// The Latin reader is right when it is this sure; below, the Asian one is
/// asked too.
const SURE_OF_LATIN: f32 = 0.9;
/// The fewest letters and digits that make a line worth keeping.
const LEAST_LETTERS: usize = 2;

/// A model, made ready for each size of picture the first time it is met.
struct Model {
    file: &'static [u8],
    by_size: HashMap<(usize, usize), Arc<TypedRunnableModel>>,
}

impl Model {
    fn new(file: &'static [u8]) -> Model {
        Model {
            file,
            by_size: HashMap::new(),
        }
    }

    /// What the model answers when shown a picture: a list of numbers.
    fn answer(&mut self, shown: tract_ndarray::Array4<f32>) -> TractResult<Vec<f32>> {
        let (_, _, height, width) = shown.dim();
        let ready = match self.by_size.entry((width, height)) {
            Entry::Occupied(ready) => ready.into_mut(),
            Entry::Vacant(place) => {
                // The sizes these files tell of their own are left open,
                // which tract does not match with those of a picture.
                let model = tract_onnx::onnx()
                    .with_ignore_value_info(true)
                    .with_ignore_output_shapes(true)
                    .model_for_read(&mut &self.file[..])?
                    .with_input_fact(0, f32::fact([1, 3, height, width]).into())?
                    .into_optimized()?
                    .into_runnable()?;
                place.insert(model)
            }
        };
        let answer = ready.run(tvec!(shown.into_tensor().into()))?;
        let numbers = answer[0].to_plain_array_view::<f32>()?;
        Ok(numbers.iter().copied().collect())
    }
}

/// Where a line of text is, in pixels of the picture: a rectangle, maybe
/// turned. `along` is the way it is read, of length 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    centre: (f32, f32),
    along: (f32, f32),
    half_length: f32,
    half_height: f32,
}

impl Place {
    /// The ways the line may be read: of one that goes down, both, for
    /// letters lie on either side.
    fn ways(self) -> Vec<Place> {
        if self.half_height <= GOES_DOWN * self.half_length {
            return vec![self];
        }
        let (x, y) = self.along;
        [(-y, x), (y, -x)]
            .map(|along| Place {
                along,
                half_length: self.half_height,
                half_height: self.half_length,
                ..self
            })
            .to_vec()
    }
}

/// One of the two models that read a line.
struct Reader {
    model: Model,
    /// What each answer stands for; the first, nothing, is left out.
    signs: Vec<&'static str>,
}

/// What a reader makes of a line, and how sure it is.
#[derive(Debug, Clone, PartialEq)]
struct Read {
    text: String,
    sure: f32,
}

impl Reader {
    fn new(model: &'static [u8], signs: &'static str) -> Reader {
        // The space is the last one, and is not in the list.
        let signs = signs.lines().chain([" "]).collect();
        Reader {
            model: Model::new(model),
            signs,
        }
    }

    fn read(&mut self, picture: &Pixels, place: Place) -> TractResult<Read> {
        let wanted = LINE_HEIGHT as f32 * place.half_length / place.half_height;
        let fits = |width: &usize| *width as f32 >= wanted;
        let width = LINE_WIDTHS
            .into_iter()
            .find(fits)
            .unwrap_or(LINE_WIDTHS[LINE_WIDTHS.len() - 1]);
        let filled = (wanted.ceil() as usize).clamp(1, width);
        let line = line_of(picture, place, filled, width);
        let answers = self.model.answer(line)?;
        Ok(self.said(&answers))
    }

    /// The text in the answers of the model, which says for each step along
    /// the line how likely each sign is: a sign told several times in a row
    /// is one, unless nothing is told between.
    fn said(&self, answers: &[f32]) -> Read {
        let (mut text, mut sure, mut count, mut last) = (String::new(), 0.0, 0, 0);
        for step in answers.chunks_exact(self.signs.len() + 1) {
            let (best, likely) =
                step.iter()
                    .copied()
                    .enumerate()
                    .fold(
                        (0, f32::MIN),
                        |best, one| if one.1 > best.1 { one } else { best },
                    );
            if best != 0 && best != last {
                text.push_str(self.signs[best - 1]);
                sure += likely;
                count += 1;
            }
            last = best;
        }
        Read {
            text: text.trim().to_string(),
            sure: sure / count.max(1) as f32,
        }
    }
}

/// A line of text cut out of a picture and laid flat, `filled` pixels of the
/// `width` a reader is given.
fn line_of(
    picture: &Pixels,
    place: Place,
    filled: usize,
    width: usize,
) -> tract_ndarray::Array4<f32> {
    let mut line = tract_ndarray::Array4::zeros((1, 3, LINE_HEIGHT, width));
    let (x_along, y_along) = place.along;
    // A pixel of the line is the mean of what it covers in the picture.
    let points =
        ((2.0 * place.half_height / LINE_HEIGHT as f32).ceil() as usize).clamp(1, MOST_POINTS);
    let part = |pixel: usize, point: usize, of: usize| {
        ((pixel as f32 + (point as f32 + 0.5) / points as f32) / of as f32) * 2.0 - 1.0
    };
    for y in 0..LINE_HEIGHT {
        for x in 0..filled {
            let mut sums = [0.0; 3];
            for down in 0..points {
                for across in 0..points {
                    let u = part(x, across, filled) * place.half_length;
                    let v = part(y, down, LINE_HEIGHT) * place.half_height;
                    let colour = colour_near(
                        picture,
                        place.centre.0 + u * x_along - v * y_along,
                        place.centre.1 + u * y_along + v * x_along,
                    );
                    for (sum, one) in sums.iter_mut().zip(colour) {
                        *sum += one;
                    }
                }
            }
            for (colour, sum) in sums.into_iter().enumerate() {
                // The readers want blue first, from -1 to 1.
                let mean = sum / (points * points) as f32;
                line[[0, 2 - colour, y, x]] = mean / 127.5 - 1.0;
            }
        }
    }
    line
}

/// The colour of a picture at a place between its pixels, or at its edge
/// for a place outside.
fn colour_near(picture: &Pixels, x: f32, y: f32) -> [f32; 3] {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let x = x.clamp(0.0, (width - 1) as f32);
    let y = y.clamp(0.0, (height - 1) as f32);
    let (left, top) = (x as usize, y as usize);
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (across, down) = (x - left as f32, y - top as f32);
    let at =
        |x: usize, y: usize, colour: usize| f32::from(picture.rgb[(y * width + x) * 3 + colour]);
    [0, 1, 2].map(|colour| {
        (at(left, top, colour) * (1.0 - across) + at(right, top, colour) * across) * (1.0 - down)
            + (at(left, bottom, colour) * (1.0 - across) + at(right, bottom, colour) * across)
                * down
    })
}

/// The smallest rectangle around points, whose sides go any way.
fn around(points: &mut [(f32, f32)]) -> Option<Place> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let turns_left = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0) > 0.0
    };
    // The outline of the points, one half after the other.
    let half = |points: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut outline: Vec<(f32, f32)> = Vec::new();
        for point in points {
            while let [.., before, last] = outline[..]
                && !turns_left(before, last, point)
            {
                outline.pop();
            }
            outline.push(point);
        }
        outline.pop();
        outline
    };
    let mut outline = half(&mut points.iter().copied());
    outline.extend(half(&mut points.iter().rev().copied()));
    // One of its sides lies on a side of the outline.
    (0..outline.len())
        .filter_map(|at| {
            let (from, to) = (outline[at], outline[(at + 1) % outline.len()]);
            let length = (to.0 - from.0).hypot(to.1 - from.1);
            if length == 0.0 {
                return None;
            }
            let along = ((to.0 - from.0) / length, (to.1 - from.1) / length);
            let span = |value: &dyn Fn((f32, f32)) -> f32| {
                outline
                    .iter()
                    .map(|point| value(*point))
                    .fold((f32::MAX, f32::MIN), |(least, most), one| {
                        (least.min(one), most.max(one))
                    })
            };
            let (left, right) = span(&|(x, y)| x * along.0 + y * along.1);
            let (top, bottom) = span(&|(x, y)| y * along.0 - x * along.1);
            let (u, v) = ((left + right) / 2.0, (top + bottom) / 2.0);
            Some(Place {
                centre: (u * along.0 - v * along.1, u * along.1 + v * along.0),
                along,
                half_length: (right - left) / 2.0,
                half_height: (bottom - top) / 2.0,
            })
        })
        .min_by(|a, b| (a.half_length * a.half_height).total_cmp(&(b.half_length * b.half_height)))
}

/// A rectangle read from left to right, whichever side of it was found
/// first.
fn from_the_left(place: Place) -> Place {
    let (x, y) = place.along;
    let turned = match x.abs() >= y.abs() {
        true => place,
        false => Place {
            along: (y, -x),
            half_length: place.half_height,
            half_height: place.half_length,
            ..place
        },
    };
    let (x, y) = turned.along;
    match x < 0.0 {
        true => Place {
            along: (-x, -y),
            ..turned
        },
        false => turned,
    }
}

/// The places of text in the map the finder gives, how likely each pixel is
/// to be text, in pixels of that map.
fn places(map: &[f32], width: usize) -> Vec<Place> {
    let height = map.len() / width;
    let mut seen: Vec<bool> = map.iter().map(|likely| *likely <= TEXT_PIXEL).collect();
    let mut found = Vec::new();
    for start in 0..map.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut waiting, mut points, mut likely) = (vec![start], Vec::new(), 0.0);
        while let Some(pixel) = waiting.pop() {
            let (x, y) = (pixel % width, pixel / width);
            points.push((x as f32, y as f32));
            likely += map[pixel];
            for y in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for x in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    let beside = y * width + x;
                    if !seen[beside] {
                        seen[beside] = true;
                        waiting.push(beside);
                    }
                }
            }
        }
        if points.len() < SMALLEST_PLACE || likely / (points.len() as f32) < TEXT_PLACE {
            continue;
        }
        let Some(place) = around(&mut points) else {
            continue;
        };
        // Half a pixel more on each side: a pixel is not a point.
        let (length, height) = (place.half_length + 0.5, place.half_height + 0.5);
        let room = ROOM_AROUND_TEXT * length * height / (length + height);
        found.push(from_the_left(Place {
            half_length: length + room,
            half_height: height + room,
            ..place
        }));
    }
    found
}

/// Whether a sign is of a script the Latin reader does not know.
fn is_asian(sign: char) -> bool {
    matches!(sign, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}')
}

/// Finds the text of pictures and reads it.
pub struct TextReader {
    finder: Model,
    latin: Reader,
    asian: Reader,
}

impl Default for TextReader {
    fn default() -> TextReader {
        TextReader::new()
    }
}

impl TextReader {
    pub fn new() -> TextReader {
        TextReader {
            finder: Model::new(FINDER),
            latin: Reader::new(LATIN, LATIN_SIGNS),
            asian: Reader::new(ASIAN, ASIAN_SIGNS),
        }
    }

    /// The lines of text written on an upright picture, from its top to its
    /// bottom.
    pub fn read(&mut self, picture: &Pixels) -> std::result::Result<Vec<String>, String> {
        self.lines_of(picture).map_err(|error| format!("{error:#}"))
    }

    fn lines_of(&mut self, picture: &Pixels) -> TractResult<Vec<String>> {
        let mut found = self.find(picture)?;
        found.sort_by(|a, b| a.centre.1.total_cmp(&b.centre.1));
        let mut lines = Vec::new();
        for place in found {
            let read = self.read_line(picture, place)?;
            let letters = read.text.chars().filter(|sign| sign.is_alphanumeric());
            if read.sure >= SURE && letters.count() >= LEAST_LETTERS {
                lines.push(read.text);
            }
        }
        Ok(lines)
    }

    /// Where the text of a picture is, in its pixels.
    fn find(&mut self, picture: &Pixels) -> TractResult<Vec<Place>> {
        let (width, height) = (picture.width as f32, picture.height as f32);
        let shrunk = (FINDER_EDGE as f32 / width.max(height)).min(1.0);
        let side = |length: f32| {
            ((length * shrunk / FINDER_STEP as f32).round() as usize).max(1) * FINDER_STEP
        };
        let (across, down) = (side(width), side(height));
        let source = fr::images::ImageRef::new(
            picture.width,
            picture.height,
            &picture.rgb,
            fr::PixelType::U8x3,
        )?;
        let mut small = fr::images::Image::new(across as u32, down as u32, fr::PixelType::U8x3);
        fr::Resizer::new().resize(&source, &mut small, None)?;
        let pixels = small.buffer();
        let shown = tract_ndarray::Array4::from_shape_fn((1, 3, down, across), |(_, c, y, x)| {
            let value = f32::from(pixels[(y * across + x) * 3 + 2 - c]) / 255.0;
            (value - FINDER_MEAN[c]) / FINDER_SPREAD[c]
        });
        let map = self.finder.answer(shown)?;
        let (wider, taller) = (width / across as f32, height / down as f32);
        Ok(places(&map, across)
            .into_iter()
            .map(|place| Place {
                centre: (place.centre.0 * wider, place.centre.1 * taller),
                half_length: place.half_length * wider,
                half_height: place.half_height * taller,
                ..place
            })
            .collect())
    }

    /// What is written at a place, by the reader that is the surest.
    fn read_line(&mut self, picture: &Pixels, place: Place) -> TractResult<Read> {
        let ways = place.ways();
        let mut best = self.latin.read(picture, ways[0])?;
        for way in &ways[1..] {
            let read = self.latin.read(picture, *way)?;
            if read.sure > best.sure {
                best = read;
            }
        }
        if best.sure < SURE_OF_LATIN {
            // Letters that go down are read as if they lay on their left
            // side: the first way.
            let read = self.asian.read(picture, ways[0])?;
            if read.sure > best.sure && read.text.chars().any(is_asian) {
                best = read;
            }
        }
        Ok(best)
    }
}

/// From how many letters on a word may be read with a letter wrong, and with
/// two, and still be found: in shorter ones that makes other words of them,
/// "livre" of "libre".
const ONE_WRONG: usize = 6;
const TWO_WRONG: usize = 9;
/// From how many letters on a word is also looked for inside longer ones: a
/// reader sometimes misses the space between two.
const INSIDE: usize = 4;

/// A text without what a reader or someone typing leaves out: capitals and
/// accents.
pub(crate) fn plain(text: &str) -> String {
    let apart = DecomposingNormalizerBorrowed::new_nfd().normalize(text);
    apart
        .to_lowercase()
        .chars()
        .filter(|sign| !matches!(sign, '\u{300}'..='\u{36F}'))
        .collect::<String>()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .replace('ß', "ss")
}

fn words_of(text: &str) -> Vec<&str> {
    text.split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// How many letters must be changed, added or taken out to make one word of
/// the other.
fn letters_wrong(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, one) in a.iter().enumerate() {
        let mut before = i;
        row[0] = i + 1;
        for (j, other) in b.iter().enumerate() {
            let changed = before + usize::from(one != other);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// Whether a word that was read is the one wanted, or nearly.
fn is_nearly(read: &str, wanted: &str) -> bool {
    let (read, wanted): (Vec<char>, Vec<char>) = (read.chars().collect(), wanted.chars().collect());
    let allowed = match wanted.len() {
        TWO_WRONG.. => 2,
        ONE_WRONG.. => 1,
        _ => 0,
    };
    read.len().abs_diff(wanted.len()) <= allowed && letters_wrong(&read, &wanted) <= allowed
}

/// Whether lines of text read on a photo say this, a word or several that
/// follow one another, whatever their capitals and accents. The longer a
/// word, the more letters of it may have been read wrong.
pub fn says(lines: &str, wanted: &str) -> bool {
    let (lines, wanted) = (plain(lines), plain(wanted));
    let words = words_of(&wanted);
    let read = words_of(&lines);
    if words.is_empty() {
        return false;
    }
    let together = words.join(" ");
    // Without spaces between them, Asian words are always inside others.
    let may_be_inside = together.chars().count() >= INSIDE || together.chars().any(is_asian);
    may_be_inside && read.join(" ").contains(&together)
        || read.windows(words.len()).any(|some| {
            some.iter()
                .zip(&words)
                .all(|(read, wanted)| is_nearly(read, wanted))
        })
}

/// Reads the text of the photos of an album whose text was not read yet, of
/// those named in `stems` when given, on the JPEG of each or failing that on
/// its HEIF or raw file; a photo none of whose files gives a picture is
/// recorded as having none. `on_photo` is told, after each photo, how many
/// were read and how many there were to read.
/// Returns the files whose picture could not be read; stopping early is
/// not an error.
pub fn fill_text(
    album_dir: &Path,
    stems: Option<&[String]>,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize, usize),
) -> Result<Vec<NotMeasured>> {
    let folder = FolderDb::open_or_create(album_dir)?;
    let named =
        |names: &[String], stem: &str| names.iter().any(|name| name.eq_ignore_ascii_case(stem));
    let unread = folder.text_unread()?;
    let mut photos = folder.files_by_photo()?;
    photos.retain(|photo| {
        named(&unread, &photo[0].stem) && stems.is_none_or(|stems| named(stems, &photo[0].stem))
    });
    let mut reader = TextReader::new();
    let mut failed = Vec::new();
    let mut done = 0;
    for photo in &photos {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let mut lines = Vec::new();
        for file in photo {
            let path = album_dir.join(&file.name);
            let picture = match picture_within(&path, READER_EDGE) {
                Ok(Some(picture)) => picture,
                Ok(None) => continue,
                Err(Error::Picture { reason, .. }) => {
                    failed.push(NotMeasured {
                        name: file.name.clone(),
                        reason,
                    });
                    continue;
                }
                Err(error) => return Err(error),
            };
            lines = reader
                .read(&picture)
                .map_err(|reason| Error::Picture { path, reason })?;
            break;
        }
        folder.set_text(&photo[0].stem, &lines)?;
        done += 1;
        on_photo(done, photos.len());
    }
    // The album says more than it did: the master is to read it again.
    if done > 0 {
        folder.write_manifest_and_state()?;
    }
    Ok(failed)
}

/// Forgets the text read on the photos of an album, on those named in
/// `stems` when given, so that it can be read again.
pub fn erase_text(album_dir: &Path, stems: Option<&[String]>) -> Result<()> {
    let folder = FolderDb::open_or_create(album_dir)?;
    for stem in folder.photo_stems()? {
        if stems.is_none_or(|stems| stems.iter().any(|named| named.eq_ignore_ascii_case(&stem))) {
            folder.forget_text(&stem)?;
        }
    }
    folder.write_manifest_and_state()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_told_several_times_in_a_row_is_one_unless_nothing_is_told_between() {
        let reader = Reader::new(LATIN, "a\nb\n");
        // Nothing, a, b, then the space, for each step.
        let step = |best: usize| {
            let mut step = [0.0; 4];
            step[best] = 0.8;
            step
        };
        let answers = [0, 1, 1, 0, 1, 2, 2, 3].map(step).concat();
        let read = reader.said(&answers);
        assert_eq!(read.text, "aab");
        assert!((read.sure - 0.8).abs() < 1e-6);
    }

    #[test]
    fn the_smallest_rectangle_around_a_leaning_line_leans_with_it() {
        let angle = 0.3_f32;
        let along = (angle.cos(), angle.sin());
        let mut points: Vec<(f32, f32)> = (-40..=40)
            .flat_map(|u| (-5..=5).map(move |v| (u as f32, v as f32)))
            .map(|(u, v)| {
                (
                    100.0 + u * along.0 - v * along.1,
                    60.0 + u * along.1 + v * along.0,
                )
            })
            .collect();
        let place = from_the_left(around(&mut points).unwrap());
        for (found, expected) in [
            (place.centre.0, 100.0),
            (place.centre.1, 60.0),
            (place.half_length, 40.0),
            (place.half_height, 5.0),
            (place.along.0, along.0),
            (place.along.1, along.1),
        ] {
            assert!((found - expected).abs() < 0.01, "{place:?}");
        }
    }

    #[test]
    fn a_word_is_found_whatever_its_accents_and_a_wrong_letter_in_a_long_one() {
        let sign = "MON CHER WASON\nANON VÉGETARIEN\nLivres de cuis\nMİLLIONS D'ORDİS";
        for wanted in [
            "watson",
            "Mon cher Watson",
            "végétarien",
            "vegetar",
            "livre",
            "millions d'ordis",
            "mon",
        ] {
            assert!(says(sign, wanted), "{wanted}");
        }
        for wanted in ["libre", "on", "cher mon", "wagons", "", " - "] {
            assert!(!says(sign, wanted), "{wanted}");
        }
        assert!(says("TAEKHOND", "taekwondo"));
        assert!(says("olutionopen-source", "open source"));
        assert!(says("寿司酒場", "寿司"));
        assert!(!says("寿司酒場", "場寿"));
    }

    #[test]
    fn each_reader_knows_as_many_signs_as_it_answers() {
        let blank = Pixels {
            width: 160,
            height: 48,
            rgb: vec![255; 160 * 48 * 3],
        };
        for (file, signs) in [(LATIN, LATIN_SIGNS), (ASIAN, ASIAN_SIGNS)] {
            let mut reader = Reader::new(file, signs);
            let place = Place {
                centre: (80.0, 24.0),
                along: (1.0, 0.0),
                half_length: 80.0,
                half_height: 24.0,
            };
            let line = line_of(&blank, place, 160, 160);
            let answers = reader.model.answer(line).unwrap();
            // Nothing is told by the first answer, and all add up to one.
            let step: f32 = answers[..reader.signs.len() + 1].iter().sum();
            assert_eq!(answers.len() % (reader.signs.len() + 1), 0);
            assert!((step - 1.0).abs() < 1e-3, "{step}");
        }
    }
}
