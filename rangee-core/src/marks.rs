//! What the copies of the photos that are shared bear: a text everyone sees,
//! and a watermark nobody sees, that tells where a copy was shared. The
//! photos of the library are never marked.

use std::collections::BTreeSet;
use std::path::Path;

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{PixelType, Resizer};

use crate::folder_db::{FolderDb, listed_exports};
use crate::heif::Pixels;
use crate::hidden;
use crate::library_db::Library;
use crate::publish::{Files, files_to_send};
use crate::thumbs::picture_within;
use crate::{Error, Result};

/// The letters a code is made of: none that looks like another, and no vowel,
/// so that no code is a word.
const CODE_LETTERS: &str = "23456789BCDFGHJKMNPQRSTVWXZ";
const LETTERS_IN_CODE: usize = 4;

/// Left around the text, next to the shorter side of the photo.
const MARGIN: f64 = 0.035;
/// How opaque the shade is that parts the letters from what is under, next
/// to them.
const SHADE: f64 = 0.47;

/// Where the text goes on a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    TopLeft,
    TopCentre,
    TopRight,
    BottomLeft,
    BottomCentre,
    #[default]
    BottomRight,
}

impl Placement {
    pub const ALL: [Placement; 6] = [
        Placement::TopLeft,
        Placement::TopCentre,
        Placement::TopRight,
        Placement::BottomLeft,
        Placement::BottomCentre,
        Placement::BottomRight,
    ];

    /// The name it is kept under in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Placement::TopLeft => "top-left",
            Placement::TopCentre => "top-centre",
            Placement::TopRight => "top-right",
            Placement::BottomLeft => "bottom-left",
            Placement::BottomCentre => "bottom-centre",
            Placement::BottomRight => "bottom-right",
        }
    }

    pub fn parse(code: &str) -> Option<Placement> {
        Placement::ALL.into_iter().find(|one| one.code() == code)
    }
}

/// Letters drawn beforehand: how much of each pixel they cover, row by row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawn {
    pub width: u32,
    pub height: u32,
    pub covered: Vec<u8>,
}

/// A text to write on the copies, and how it looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub drawn: Drawn,
    pub placement: Placement,
    /// How wide it is, in percent of the width of the photo.
    pub size: u8,
    /// `None` for light on dark, and dark on light.
    pub colour: Option<[u8; 3]>,
    /// In percent.
    pub opacity: u8,
}

/// The marks a copy is to bear.
#[derive(Clone, Copy)]
pub(crate) struct Borne<'a> {
    pub marks: &'a Marks,
    /// What the watermark holds.
    pub code: Option<&'a str>,
}

/// What the copies are to bear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    /// The text to write, when there is one.
    pub text: Option<Text>,
    /// Whether each copy is to have a watermark of its own, that no one
    /// sees.
    pub hidden: bool,
}

impl Marks {
    /// Nothing but a watermark.
    pub(crate) fn unseen() -> Marks {
        Marks {
            text: None,
            hidden: true,
        }
    }

    /// Hides the watermark in a picture, and writes the text on it.
    pub(crate) fn put_on(
        &self,
        picture: &mut Pixels,
        code: Option<&str>,
    ) -> std::result::Result<(), String> {
        if self.hidden {
            hidden::hide(picture, code.ok_or("it was given no code")?);
        }
        self.write_on(picture)
    }

    /// Writes the text.
    fn write_on(&self, picture: &mut Pixels) -> std::result::Result<(), String> {
        let Some(text) = &self.text else {
            return Ok(());
        };
        let whole = &text.drawn;
        if whole.width == 0 || whole.height == 0 {
            return Ok(());
        }
        let (wide, tall) = (picture.width as usize, picture.height as usize);
        let margin = (wide.min(tall) as f64 * MARGIN).round() as usize;
        // A wide text is written smaller than asked when it would not fit.
        let room = |side: usize| side.saturating_sub(2 * margin) as f64;
        let times = (wide as f64 * f64::from(text.size) / 100.0)
            .min(room(wide))
            .min(room(tall) * f64::from(whole.width) / f64::from(whole.height))
            / f64::from(whole.width);
        let width = (f64::from(whole.width) * times).round() as usize;
        let height = (f64::from(whole.height) * times).round() as usize;
        if width == 0 || height == 0 {
            return Err("the picture is too small to write on".to_string());
        }
        let covered = resized(whole, width, height)?;
        let left = match text.placement {
            Placement::TopLeft | Placement::BottomLeft => margin,
            Placement::TopCentre | Placement::BottomCentre => (wide - width) / 2,
            Placement::TopRight | Placement::BottomRight => wide - margin - width,
        };
        let top = match text.placement {
            Placement::TopLeft | Placement::TopCentre | Placement::TopRight => margin,
            _ => tall - margin - height,
        };
        let ink = text.colour.unwrap_or_else(|| {
            let light = brightness(picture, left, top, width, height) < 0.55;
            [if light { 255 } else { 0 }; 3]
        });
        // The shade is the opposite of the letters, for them to be read.
        let shade = if light_of(ink) > 127.5 { 0.0 } else { 255.0 };
        let opacity = f64::from(text.opacity) / 100.0;
        let around = spread(&covered, width, height, (height / 12).max(1));
        for row in 0..height {
            for column in 0..width {
                let at = row * width + column;
                let shaded = f64::from(around[at]) / 255.0 * SHADE * opacity;
                let inked = f64::from(covered[at]) / 255.0 * opacity;
                let pixel = ((top + row) * wide + left + column) * 3;
                for (channel, ink) in picture.rgb[pixel..pixel + 3].iter_mut().zip(ink) {
                    let under = f64::from(*channel) * (1.0 - shaded) + shade * shaded;
                    *channel = (under * (1.0 - inked) + f64::from(ink) * inked).round() as u8;
                }
            }
        }
        Ok(())
    }

    /// The picture of a photo that would be shared, its longer side no more
    /// than `edge` pixels, to show the marks on it. `None` when it has none.
    pub fn picture_to_try(album_dir: &Path, stem: &str, edge: u32) -> Result<Option<Pixels>> {
        let photos = FolderDb::open_read_only(album_dir)?.files_by_photo()?;
        let Some(photo) = photos.iter().find(|files| files[0].stem == stem) else {
            return Err(Error::NoSuchPhoto {
                album: album_dir.to_path_buf(),
                stem: stem.to_string(),
            });
        };
        let exports = listed_exports(album_dir)?;
        let files = files_to_send(album_dir, photo, &exports, Files::BestOnly)?;
        match files.first() {
            Some(file) => picture_within(&file.path, edge),
            None => Ok(None),
        }
    }

    /// The same picture with the text on it.
    pub fn tried_on(&self, mut picture: Pixels) -> std::result::Result<Pixels, String> {
        self.write_on(&mut picture)?;
        Ok(picture)
    }
}

fn resized(drawn: &Drawn, width: usize, height: usize) -> std::result::Result<Vec<u8>, String> {
    let from = ImageRef::new(drawn.width, drawn.height, &drawn.covered, PixelType::U8)
        .map_err(|error| error.to_string())?;
    let mut to = Image::new(width as u32, height as u32, PixelType::U8);
    Resizer::new()
        .resize(&from, &mut to, None)
        .map_err(|error| error.to_string())?;
    Ok(to.into_vec())
}

/// How bright a colour is, from 0 to 255.
fn light_of([red, green, blue]: [u8; 3]) -> f64 {
    0.299 * f64::from(red) + 0.587 * f64::from(green) + 0.114 * f64::from(blue)
}

/// How bright a part of a picture is, from 0 to 1.
fn brightness(picture: &Pixels, left: usize, top: usize, width: usize, height: usize) -> f64 {
    let mut sum = 0.0;
    for row in top..top + height {
        let start = (row * picture.width as usize + left) * 3;
        for pixel in picture.rgb[start..start + width * 3].as_chunks::<3>().0 {
            sum += light_of(*pixel);
        }
    }
    sum / (width * height) as f64 / 255.0
}

/// The letters made thicker by `by` pixels on each side, with soft edges.
fn spread(covered: &[u8], width: usize, height: usize, by: usize) -> Vec<u8> {
    let around = |at: usize, end: usize| at.saturating_sub(by)..(at + by + 1).min(end);
    let along: Vec<u32> = (0..height * width)
        .map(|at| {
            let row = at / width * width;
            around(at % width, width)
                .map(|column| u32::from(covered[row + column]))
                .sum()
        })
        .collect();
    let most = (2 * by + 1) as u32;
    (0..height * width)
        .map(|at| {
            let sum: u32 = around(at / width, height)
                .map(|row| along[row * width + at % width])
                .sum();
            // Twice the mean: full where half of what is around is covered.
            (2 * sum / (most * most)).min(255) as u8
        })
        .collect()
}

/// Gives codes no photo of a library was shared with.
pub(crate) struct Codes(BTreeSet<String>);

impl Codes {
    /// The codes the photos of these drives bear.
    pub(crate) fn of<'a>(drives: impl IntoIterator<Item = &'a Path>) -> Result<Codes> {
        let mut codes = BTreeSet::new();
        for root in drives.into_iter().collect::<BTreeSet<_>>() {
            let published = Library::open_to_look(root)?.published()?;
            codes.extend(published.into_iter().filter_map(|(.., one)| one.code));
        }
        Ok(Codes(codes))
    }

    pub(crate) fn another(&mut self) -> Result<String> {
        loop {
            let mut drawn = [0; LETTERS_IN_CODE];
            getrandom::fill(&mut drawn).map_err(|error| Error::Publishing(error.to_string()))?;
            let code: String = drawn
                .into_iter()
                .map(|byte| CODE_LETTERS.as_bytes()[usize::from(byte) % CODE_LETTERS.len()] as char)
                .collect();
            if self.0.insert(code.clone()) {
                return Ok(code);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn grey(width: u32, height: u32, value: u8) -> Pixels {
        Pixels {
            width,
            height,
            rgb: vec![value; (width * height * 3) as usize],
        }
    }

    /// Where a picture changed: its first and last column and row.
    fn changed(before: &Pixels, after: &Pixels) -> Option<[u32; 4]> {
        let mut found: Option<[u32; 4]> = None;
        for at in 0..before.width * before.height {
            let bytes = (at * 3) as usize..(at * 3 + 3) as usize;
            if before.rgb[bytes.clone()] != after.rgb[bytes] {
                let (x, y) = (at % before.width, at / before.width);
                let [left, right, top, bottom] = found.unwrap_or([x, x, y, y]);
                found = Some([left.min(x), right.max(x), top.min(y), bottom.max(y)]);
            }
        }
        found
    }

    /// A text that covers all its room, as wide as it is asked to be.
    fn text(placement: Placement, width: u32) -> Text {
        Text {
            drawn: Drawn {
                width,
                height: 40,
                covered: vec![255; (width * 40) as usize],
            },
            placement,
            size: 20,
            colour: None,
            opacity: 85,
        }
    }

    fn written(before: &Pixels, text: Option<Text>) -> Pixels {
        let mut after = before.clone();
        let marks = Marks {
            text,
            hidden: false,
        };
        marks.write_on(&mut after).unwrap();
        after
    }

    #[test]
    fn the_text_stays_in_its_place_and_is_light_on_dark_and_dark_on_light() {
        // 300 pixels by 60, 35 from the edges.
        for (value, placement, [left, top]) in [
            (20, Placement::TopLeft, [35, 35]),
            (20, Placement::TopCentre, [600, 35]),
            (230, Placement::TopRight, [1165, 35]),
            (230, Placement::BottomLeft, [35, 905]),
            (230, Placement::BottomCentre, [600, 905]),
            (20, Placement::BottomRight, [1165, 905]),
        ] {
            let before = grey(1500, 1000, value);
            let after = written(&before, Some(text(placement, 200)));
            assert_eq!(
                changed(&before, &after),
                Some([left, left + 299, top, top + 59])
            );
            let middle = ((top + 16) * 1500 + left + 16) as usize * 3;
            assert_eq!(after.rgb[middle] > 128, value < 128);
        }
    }

    #[test]
    fn the_text_has_the_colour_and_the_opacity_that_were_chosen() {
        let before = grey(1500, 1000, 100);
        let middle = (935 * 1500 + 1300) * 3;
        let coloured = |opacity| {
            let asked = Text {
                colour: Some([200, 0, 50]),
                opacity,
                ..text(Placement::BottomRight, 200)
            };
            written(&before, Some(asked)).rgb[middle..middle + 3].to_vec()
        };
        assert_eq!(coloured(100), [200, 0, 50]);
        // Half the letters, over a shade that is as faint.
        let faint = coloured(50);
        assert!(faint[0] > 150 && faint[0] < 200 && faint[1] > 50 && faint[1] < 100);
    }

    #[test]
    fn a_text_too_large_is_made_to_fit_and_nothing_is_written_when_nothing_is_asked() {
        let before = grey(300, 1000, 20);
        let wide = Text {
            size: 100,
            ..text(Placement::BottomRight, 4000)
        };
        let [left, right, ..] = changed(&before, &written(&before, Some(wide))).unwrap();
        assert!(left >= 10 && right <= 289 && right - left > 270);

        let before = grey(1000, 300, 20);
        let tall = Text {
            size: 90,
            ..text(Placement::TopLeft, 40)
        };
        let [.., top, bottom] = changed(&before, &written(&before, Some(tall))).unwrap();
        assert!(top >= 10 && bottom <= 289 && bottom - top > 270);

        assert_eq!(changed(&before, &written(&before, None)), None);
    }

    #[test]
    fn no_code_is_given_twice() {
        let mut codes = Codes(BTreeSet::new());
        let given: BTreeSet<String> = (0..2000).map(|_| codes.another().unwrap()).collect();
        assert_eq!(given.len(), 2000);
        for code in given {
            assert_eq!(code.len(), 4);
            assert!(code.chars().all(|letter| CODE_LETTERS.contains(letter)));
        }
    }
}
