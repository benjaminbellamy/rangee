//! Copies of photos made for elsewhere than the drive: a JPEG of the picture
//! as rangée shows it, whatever the format of the photo.

use std::path::Path;

use crate::error::{Error, Result};
use crate::heif::Pixels;
use crate::marks::Marks;
use crate::metadata::exif_for_copy;
use crate::thumbs::{encoded, picture_within, resized};

/// What a copy keeps of what the file says beside its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metadata {
    All,
    /// All but where the photo was taken.
    AllButPlace,
    None,
}

impl Metadata {
    pub const ALL: [Metadata; 3] = [Metadata::All, Metadata::AllButPlace, Metadata::None];

    pub fn as_str(self) -> &'static str {
        match self {
            Metadata::All => "all",
            Metadata::AllButPlace => "all-but-place",
            Metadata::None => "none",
        }
    }

    pub fn parse(text: &str) -> Option<Metadata> {
        Metadata::ALL.into_iter().find(|kept| kept.as_str() == text)
    }
}

/// The sizes offered for shared copies, by their longer side in pixels.
pub const LARGEST: [u32; 3] = [4096, 2048, 1080];

/// How a copy is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyAs {
    /// The most pixels of its longer side; `None` for all the photo has.
    pub longest: Option<u32>,
    /// From 1 to 100.
    pub quality: u8,
    pub metadata: Metadata,
}

/// The picture of a photo file as a JPEG, upright, and put right when its
/// lens squeezed it. `None` for a file that holds no picture rangée can
/// read, such as a video.
pub fn jpeg_of(path: &Path, copy: &CopyAs) -> Result<Option<Vec<u8>>> {
    marked_jpeg_of(path, copy, None)
}

/// The picture of a photo file with the marks asked for.
fn marked_picture(
    path: &Path,
    longest: Option<u32>,
    marks: Option<(&Marks, Option<&str>)>,
) -> Result<Option<Pixels>> {
    let Some(mut picture) = picture_within(path, longest.unwrap_or(u32::MAX))? else {
        return Ok(None);
    };
    if let Some((marks, code)) = marks {
        marks
            .put_on(&mut picture, code)
            .map_err(|reason| Error::Picture {
                path: path.to_path_buf(),
                reason,
            })?;
    }
    Ok(Some(picture))
}

/// The longer side of the small copies a page shows many of, sharp on a
/// screen with twice the usual pixels.
const SMALL: u32 = 640;
const PAGE_QUALITY: u8 = 88;
const SMALL_QUALITY: u8 = 80;

/// The copies of a photo for a page. Their files say nothing beside the
/// picture.
pub(crate) struct TwoSizes {
    pub large: Vec<u8>,
    pub small: Vec<u8>,
    pub size: (u32, u32),
    pub small_size: (u32, u32),
}

/// Both copies, the small one made from the large one: it bears its marks.
pub(crate) fn two_sizes_of(
    path: &Path,
    longest: Option<u32>,
    marks: Option<(&Marks, Option<&str>)>,
) -> Result<Option<TwoSizes>> {
    let Some(picture) = marked_picture(path, longest, marks)? else {
        return Ok(None);
    };
    let size = (picture.width, picture.height);
    let made = encoded(&picture, PAGE_QUALITY).and_then(|large| {
        let small = resized(picture, 1, SMALL, 1.0)?;
        Ok(TwoSizes {
            large,
            small: encoded(&small, SMALL_QUALITY)?,
            size,
            small_size: (small.width, small.height),
        })
    });
    made.map(Some).map_err(|reason| Error::Picture {
        path: path.to_path_buf(),
        reason,
    })
}

/// The same with marks on it, and with this code when they ask for one.
pub(crate) fn marked_jpeg_of(
    path: &Path,
    copy: &CopyAs,
    marks: Option<(&Marks, Option<&str>)>,
) -> Result<Option<Vec<u8>>> {
    let Some(picture) = marked_picture(path, copy.longest, marks)? else {
        return Ok(None);
    };
    let refused = |error: jpeg_encoder::EncodingError| Error::Picture {
        path: path.to_path_buf(),
        reason: error.to_string(),
    };
    let mut jpeg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, copy.quality.clamp(1, 100));
    let said = match copy.metadata {
        Metadata::None => None,
        kept => exif_for_copy(path, picture.width, picture.height, kept == Metadata::All)
            .map_err(Error::io(path))?,
    };
    if let Some(said) = said {
        encoder.add_exif_metadata(&said).map_err(refused)?;
    }
    encoder
        .encode(
            &picture.rgb,
            picture.width as u16,
            picture.height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .map_err(refused)?;
    Ok(Some(jpeg))
}
