//! What is written on the copies of the photos that are shared: the name of
//! their author, and a code that tells where a copy was shared. The photos
//! of the drive are never marked.

use std::collections::{BTreeMap, BTreeSet};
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
pub const CODE_LETTERS: &str = "23456789BCDFGHJKMNPQRSTVWXZ";
const LETTERS_IN_CODE: usize = 4;

/// How tall the letters stand on a photo, next to its shorter side.
const TALL: f64 = 0.05;
/// How opaque they are, and the shade that parts them from what is under.
const LETTERS: f64 = 0.85;
const SHADE: f64 = 0.4;

/// Where the marks go on a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    /// The name it is kept under in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }

    pub fn parse(code: &str) -> Option<Corner> {
        Corner::ALL.into_iter().find(|corner| corner.code() == code)
    }
}

/// Letters drawn beforehand: how much of each pixel they cover, row by row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawn {
    pub width: u32,
    pub height: u32,
    pub covered: Vec<u8>,
}

impl Drawn {
    /// Several drawings of the same height, one after the other.
    fn side_by_side(drawn: &[&Drawn]) -> Drawn {
        let height = drawn.first().map_or(0, |first| first.height);
        let mut whole = Drawn {
            width: drawn.iter().map(|one| one.width).sum(),
            height,
            covered: Vec::new(),
        };
        for row in 0..height as usize {
            for one in drawn {
                let wide = one.width as usize;
                whole
                    .covered
                    .extend_from_slice(&one.covered[row * wide..(row + 1) * wide]);
            }
        }
        whole
    }
}

/// The names to write on the copies, each with what parts it from the code
/// when there is one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Those the photos hold of their authors.
    pub found: BTreeMap<String, Drawn>,
    /// The one for the photos that hold none.
    pub typed: Option<Drawn>,
}

impl Names {
    fn of(&self, author: Option<&str>) -> Option<&Drawn> {
        match author {
            Some(author) => self.found.get(author),
            None => self.typed.as_ref(),
        }
    }
}

/// The marks a copy is to bear.
#[derive(Clone, Copy)]
pub(crate) struct Borne<'a> {
    pub marks: &'a Marks,
    pub code: Option<&'a str>,
    /// The name the photo holds of its author.
    pub author: Option<&'a str>,
}

/// What to write on the copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    pub corner: Corner,
    /// When each copy is to bear the name of its author.
    pub names: Option<Names>,
    /// Each of [`CODE_LETTERS`], as tall as the name, when each copy is to
    /// have its code.
    pub letters: Option<Vec<Drawn>>,
    /// Whether each copy is to have its code hidden in the picture, where no
    /// one sees it.
    pub hidden: bool,
}

impl Marks {
    /// Nothing but a code no one sees.
    pub(crate) fn unseen() -> Marks {
        Marks {
            corner: Corner::default(),
            names: None,
            letters: None,
            hidden: true,
        }
    }

    /// Whether each copy is to have a code.
    pub(crate) fn coded(&self) -> bool {
        self.letters.is_some() || self.hidden
    }

    /// Hides the code in a picture, and writes on it what is to be seen.
    pub(crate) fn put_on(
        &self,
        picture: &mut Pixels,
        code: Option<&str>,
        author: Option<&str>,
    ) -> std::result::Result<(), String> {
        if self.hidden {
            hidden::hide(picture, code.ok_or("it was given no code")?);
        }
        self.write_on(picture, code, author)
    }

    /// Writes what is to be seen, light or dark by what is under it.
    fn write_on(
        &self,
        picture: &mut Pixels,
        code: Option<&str>,
        author: Option<&str>,
    ) -> std::result::Result<(), String> {
        let mut drawn: Vec<&Drawn> = Vec::new();
        if let Some(names) = &self.names {
            // The files were read before, to draw the names.
            drawn.push(names.of(author).ok_or("the name of its author changed")?);
        }
        if let Some(letters) = &self.letters {
            for letter in code.unwrap_or_default().chars() {
                let at = CODE_LETTERS.chars().position(|known| known == letter);
                drawn.push(
                    at.and_then(|at| letters.get(at))
                        .ok_or_else(|| format!("{letter} is no letter of a code"))?,
                );
            }
        }
        let whole = Drawn::side_by_side(&drawn);
        if whole.width == 0 || whole.height == 0 {
            return Ok(());
        }
        let (wide, tall) = (picture.width as usize, picture.height as usize);
        let margin = (wide.min(tall) as f64 * TALL * 0.7).round() as usize;
        // A long name on a narrow photo is written smaller.
        let height = (wide.min(tall) as f64 * TALL)
            .min(whole.height as f64 * wide.saturating_sub(2 * margin) as f64 / whole.width as f64);
        let width = (whole.width as f64 * height / whole.height as f64).round() as usize;
        let height = height.round() as usize;
        if width == 0 || height == 0 {
            return Err("the picture is too small to write on".to_string());
        }
        let covered = resized(&whole, width, height)?;
        let left = match self.corner {
            Corner::TopLeft | Corner::BottomLeft => margin,
            Corner::TopRight | Corner::BottomRight => wide - margin - width,
        };
        let top = match self.corner {
            Corner::TopLeft | Corner::TopRight => margin,
            Corner::BottomLeft | Corner::BottomRight => tall - margin - height,
        };
        let light = brightness(picture, left, top, width, height) < 0.55;
        let (ink, shade) = if light { (255.0, 0.0) } else { (0.0, 255.0) };
        let around = spread(&covered, width, height, (height / 12).max(1));
        for row in 0..height {
            for column in 0..width {
                let at = row * width + column;
                let shaded = f64::from(around[at]) / 255.0 * SHADE;
                let inked = f64::from(covered[at]) / 255.0 * LETTERS;
                let pixel = ((top + row) * wide + left + column) * 3;
                for channel in &mut picture.rgb[pixel..pixel + 3] {
                    let under = f64::from(*channel) * (1.0 - shaded) + shade * shaded;
                    *channel = (under * (1.0 - inked) + ink * inked).round() as u8;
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

    /// The same picture with the marks on it.
    pub fn tried_on(
        &self,
        mut picture: Pixels,
        code: &str,
        author: Option<&str>,
    ) -> std::result::Result<Pixels, String> {
        self.write_on(&mut picture, Some(code), author)?;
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

/// How bright a part of a picture is, from 0 to 1.
fn brightness(picture: &Pixels, left: usize, top: usize, width: usize, height: usize) -> f64 {
    let mut sum = 0.0;
    for row in top..top + height {
        let start = (row * picture.width as usize + left) * 3;
        for pixel in picture.rgb[start..start + width * 3].as_chunks::<3>().0 {
            sum += 0.299 * f64::from(pixel[0])
                + 0.587 * f64::from(pixel[1])
                + 0.114 * f64::from(pixel[2]);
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

    /// Letters that cover all of a square.
    pub(crate) fn square() -> Drawn {
        Drawn {
            width: 40,
            height: 40,
            covered: vec![255; 1600],
        }
    }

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

    fn typed(name: Drawn) -> Option<Names> {
        Some(Names {
            typed: Some(name),
            ..Names::default()
        })
    }

    fn marks(corner: Corner) -> Marks {
        Marks {
            corner,
            names: typed(square()),
            letters: Some(vec![square(); CODE_LETTERS.len()]),
            hidden: false,
        }
    }

    #[test]
    fn the_marks_stay_in_their_corner_and_are_light_on_dark_and_dark_on_light() {
        for (value, corner) in [
            (20, Corner::TopLeft),
            (20, Corner::BottomRight),
            (230, Corner::TopRight),
            (230, Corner::BottomLeft),
        ] {
            let before = grey(1500, 1000, value);
            let mut after = before.clone();
            marks(corner)
                .write_on(&mut after, Some("R7K2"), None)
                .unwrap();
            // Five squares of 50 pixels, 35 from the edges.
            let across = match corner {
                Corner::TopLeft | Corner::BottomLeft => [35, 284],
                Corner::TopRight | Corner::BottomRight => [1215, 1464],
            };
            let down = match corner {
                Corner::TopLeft | Corner::TopRight => [35, 84],
                Corner::BottomLeft | Corner::BottomRight => [915, 964],
            };
            assert_eq!(
                changed(&before, &after),
                Some([across[0], across[1], down[0], down[1]])
            );
            let middle = ((down[0] + 16) * 1500 + across[0] + 16) as usize * 3;
            assert_eq!(after.rgb[middle] > 128, value < 128);
        }
    }

    #[test]
    fn a_long_name_fits_a_narrow_photo_and_nothing_is_written_when_nothing_is_asked() {
        let long = Marks {
            names: typed(Drawn {
                width: 4000,
                height: 40,
                covered: vec![255; 160_000],
            }),
            ..marks(Corner::BottomRight)
        };
        let before = grey(300, 1000, 20);
        let mut after = before.clone();
        long.write_on(&mut after, None, None).unwrap();
        let [left, right, ..] = changed(&before, &after).unwrap();
        assert!(left >= 10 && right <= 289 && right - left > 270);

        let none = Marks {
            names: None,
            letters: None,
            hidden: false,
            corner: Corner::TopLeft,
        };
        let mut same = before.clone();
        none.write_on(&mut same, None, None).unwrap();
        assert_eq!(changed(&before, &same), None);
        assert!(long.write_on(&mut same, Some("O"), None).is_err());
    }

    #[test]
    fn a_photo_bears_the_name_it_holds_and_never_another() {
        let wide = |width: u32| Drawn {
            width,
            height: 40,
            covered: vec![255; (width * 40) as usize],
        };
        let marks = Marks {
            names: Some(Names {
                found: BTreeMap::from([("Grace".to_string(), wide(80))]),
                typed: Some(wide(40)),
            }),
            letters: None,
            ..marks(Corner::TopLeft)
        };
        let before = grey(1000, 1000, 20);
        let written = |author| {
            let mut after = before.clone();
            marks.write_on(&mut after, None, author)?;
            Ok::<_, String>(changed(&before, &after).unwrap()[1])
        };
        assert_eq!(written(Some("Grace")), Ok(35 + 100 - 1));
        assert_eq!(written(None), Ok(35 + 50 - 1));
        assert!(written(Some("Bob")).is_err());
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
