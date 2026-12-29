//! The pictures of HEIF files, decoded by the system's libheif.

use std::path::Path;

use libheif_rs::{ColorSpace, HeifContext, ImageHandle, ItemId, LibHeif, RgbChroma};

use crate::{Error, Result};

/// A decoded picture: rows of red, green and blue bytes, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// The picture of a HEIF file, upright. With `at_least`, a smaller picture
/// the file holds ready-made is given instead, when its longer side is that
/// long and it has the shape of the photo: a camera's 26 megapixels take
/// close to a second to decode, its ready-made pictures a fraction of that.
pub fn decode(path: &Path, at_least: Option<u32>) -> Result<Pixels> {
    let unreadable = |error: libheif_rs::HeifError| Error::Picture {
        path: path.to_path_buf(),
        reason: error.to_string(),
    };
    let lib = LibHeif::new();
    let context = open(path).map_err(unreadable)?;
    let photo = context.primary_image_handle().map_err(unreadable)?;
    if let Some(at_least) = at_least {
        let mut ready_made = smaller_pictures(&photo);
        ready_made.retain(|small| {
            let (width, height) = (u64::from(small.width()), u64::from(small.height()));
            let (across, down) = (u64::from(photo.width()), u64::from(photo.height()));
            // The same shape, to a hundredth: no black bars, not lying down.
            width.max(height) >= u64::from(at_least)
                && (width * down).abs_diff(height * across) * 100 <= width * down
        });
        ready_made.sort_by_key(ImageHandle::width);
        for small in ready_made {
            // One that cannot be decoded (the system lacks the decoder of
            // its format) is no loss: the photo itself is decoded instead.
            if let Ok(pixels) = pixels_of(&lib, &small) {
                return Ok(pixels);
            }
        }
    }
    pixels_of(&lib, &photo).map_err(unreadable)
}

/// The smallest picture a HEIF file holds ready-made, as stored: it may
/// have black bars and lie down, like the preview in the EXIF block of a
/// JPEG. `None` when the file holds none the system can decode.
pub fn preview(path: &Path) -> Result<Option<Pixels>> {
    let unreadable = |error: libheif_rs::HeifError| Error::Picture {
        path: path.to_path_buf(),
        reason: error.to_string(),
    };
    let lib = LibHeif::new();
    let context = open(path).map_err(unreadable)?;
    let photo = context.primary_image_handle().map_err(unreadable)?;
    let mut ready_made = smaller_pictures(&photo);
    ready_made.sort_by_key(ImageHandle::width);
    Ok(ready_made
        .iter()
        .find_map(|small| pixels_of(&lib, small).ok()))
}

fn open(path: &Path) -> std::result::Result<HeifContext<'static>, libheif_rs::HeifError> {
    // libheif takes the name as text; a name that is not is given as it
    // can be written, and libheif then says it finds no such file.
    HeifContext::read_from_file(&path.to_string_lossy())
}

fn smaller_pictures(photo: &ImageHandle) -> Vec<ImageHandle> {
    let mut ids: Vec<ItemId> = vec![0; photo.number_of_thumbnails()];
    let count = photo.thumbnail_ids(&mut ids);
    ids.truncate(count);
    ids.into_iter()
        .filter_map(|id| photo.thumbnail(id).ok())
        .collect()
}

fn pixels_of(
    lib: &LibHeif,
    picture: &ImageHandle,
) -> std::result::Result<Pixels, libheif_rs::HeifError> {
    let image = lib.decode(picture, ColorSpace::Rgb(RgbChroma::Rgb), None)?;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .expect("decoding to interleaved RGB gives an interleaved plane");
    let row = plane.width as usize * 3;
    let mut rgb = Vec::with_capacity(row * plane.height as usize);
    // A row may be stored longer than its pixels.
    for stored in plane.data.chunks(plane.stride).take(plane.height as usize) {
        rgb.extend_from_slice(&stored[..row]);
    }
    Ok(Pixels {
        width: plane.width,
        height: plane.height,
        rgb,
    })
}
