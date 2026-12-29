//! The small pictures shown in place of the photos, made once and kept in
//! each album's hidden folder, all in one file: a hard disk reads one file
//! far faster than thousands.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use fast_image_resize as fr;
use rusqlite::{Connection, OptionalExtension, params};

use crate::folder_db::{FolderDb, RANGEE_DIR};
use crate::heif::Pixels;
use crate::lens_ratio;
use crate::metadata::read_picture;
use crate::scan::Kind;
use crate::{Error, Result};

const DB_NAME: &str = "thumbs.db";
const SCHEMA_VERSION: i64 = 1;
/// The longer side of a small picture, in pixels.
pub const EDGE: u32 = 512;
const QUALITY: u8 = 80;

/// The small pictures of one album, by the stem of their photo.
pub struct ThumbStore {
    conn: Connection,
    db_path: PathBuf,
}

impl ThumbStore {
    /// Opens the album's small pictures, creating an empty store when it
    /// has none yet.
    pub fn open_or_create(album_dir: &Path) -> Result<ThumbStore> {
        let rangee_dir = album_dir.join(RANGEE_DIR);
        fs::create_dir_all(&rangee_dir).map_err(Error::io(&rangee_dir))?;
        let db_path = rangee_dir.join(DB_NAME);
        let conn = Connection::open(&db_path).map_err(Error::db(&db_path))?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(Error::db(&db_path))?;
        match version {
            0 => conn
                .execute_batch(&format!(
                    "BEGIN;
                     CREATE TABLE thumbs (
                         stem TEXT PRIMARY KEY COLLATE NOCASE,
                         jpeg BLOB NOT NULL
                     );
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
                ))
                .map_err(Error::db(&db_path))?,
            SCHEMA_VERSION => {}
            found => {
                return Err(Error::SchemaVersion {
                    path: db_path,
                    found,
                    expected: SCHEMA_VERSION,
                });
            }
        }
        Ok(ThumbStore { conn, db_path })
    }

    pub fn has(&self, stem: &str) -> Result<bool> {
        self.conn
            .query_row("SELECT 1 FROM thumbs WHERE stem = ?1", [stem], |_| Ok(()))
            .optional()
            .map(|found| found.is_some())
            .map_err(Error::db(&self.db_path))
    }

    pub fn put(&self, stem: &str, jpeg: &[u8]) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO thumbs (stem, jpeg) VALUES (?1, ?2)",
                params![stem, jpeg],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Starts a group of changes written to the drive in one go by `commit`.
    pub(crate) fn begin(&self) -> Result<()> {
        self.conn
            .execute_batch("BEGIN")
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn commit(&self) -> Result<()> {
        self.conn
            .execute_batch("COMMIT")
            .map_err(Error::db(&self.db_path))
    }

    /// Forgets the small picture of a photo that left the album.
    pub fn remove(&self, stem: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM thumbs WHERE stem = ?1", [stem])
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Records that a photo has no picture to show, so that none is looked
    /// for again.
    pub fn put_none(&self, stem: &str) -> Result<()> {
        self.put(stem, &[])
    }

    /// The small picture of a photo, as a JPEG; empty when the photo is
    /// known to have none.
    pub fn get(&self, stem: &str) -> Result<Option<Vec<u8>>> {
        self.conn
            .query_row("SELECT jpeg FROM thumbs WHERE stem = ?1", [stem], |row| {
                row.get(0)
            })
            .optional()
            .map_err(Error::db(&self.db_path))
    }

    /// Every small picture of the album with the stem of its photo; empty
    /// for a photo known to have none. Those of the photos in the trash,
    /// kept under a name holding a `/`, are left out.
    pub fn all(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let mut statement = self
            .conn
            .prepare("SELECT stem, jpeg FROM thumbs WHERE instr(stem, '/') = 0 ORDER BY stem")
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }
}

/// The small picture of a photo file, as an upright JPEG; `None` for a file
/// that holds no picture rangée can read (a video, a raw file without an
/// embedded JPEG).
pub fn make_thumbnail(path: &Path) -> Result<Option<Vec<u8>>> {
    let unreadable = |reason: String| Error::Picture {
        path: path.to_path_buf(),
        reason,
    };
    let Some(small) = picture_within(path, EDGE)? else {
        return Ok(None);
    };
    encoded(&small, QUALITY).map(Some).map_err(unreadable)
}

/// The picture of a photo file, upright, its longer side no more than
/// `edge` pixels; `None` for a file that holds no picture rangée can read.
pub(crate) fn picture_within(path: &Path, edge: u32) -> Result<Option<Pixels>> {
    picture_stretched(path, edge, lens_ratio::of_photo(path)?)
}

/// The same picture as its lens made it, or put right after one that
/// squeezed it by `ratio`.
pub(crate) fn picture_stretched(path: &Path, edge: u32, ratio: f64) -> Result<Option<Pixels>> {
    let name = path.file_name().and_then(|name| name.to_str());
    let (picture, orientation) = if name.map(Kind::of) == Some(Kind::Heif) {
        // libheif gives the picture upright already.
        (crate::heif::decode(path, Some(edge))?, 1)
    } else {
        let Some(read) = jpeg_pixels(path, edge)? else {
            return Ok(None);
        };
        read
    };
    resized(picture, orientation, edge, ratio)
        .map(Some)
        .map_err(|reason| Error::Picture {
            path: path.to_path_buf(),
            reason,
        })
}

/// The small picture of pixels that come from elsewhere than a photo file:
/// a frame of a film, given upright. Fails with the reason.
pub fn thumbnail_of_pixels(picture: Pixels) -> std::result::Result<Vec<u8>, String> {
    resized(picture, 1, EDGE, 1.0).and_then(|small| encoded(&small, QUALITY))
}

/// A picture shrunk to a longer side of `edge` at most and turned the way
/// its EXIF orientation says, put right when a lens squeezed it by `ratio`.
pub(crate) fn resized(
    picture: Pixels,
    orientation: u32,
    edge: u32,
    ratio: f64,
) -> std::result::Result<Pixels, String> {
    let Pixels { width, height, rgb } = picture;
    let (right_width, right_height) = lens_ratio::corrected(width, height, ratio);
    let (small_width, small_height) = fit(right_width, right_height, edge);
    let source = fr::images::Image::from_vec_u8(width, height, rgb, fr::PixelType::U8x3)
        .map_err(|error| error.to_string())?;
    let mut small = fr::images::Image::new(small_width, small_height, fr::PixelType::U8x3);
    fr::Resizer::new()
        .resize(&source, &mut small, None)
        .map_err(|error| error.to_string())?;
    let (rgb, width, height) = upright(small.buffer(), small_width, small_height, orientation);
    Ok(Pixels { width, height, rgb })
}

/// A picture put right after a lens squeezed it by `ratio`, at the size it
/// is to be shown.
pub fn put_right(picture: Pixels, ratio: f64) -> std::result::Result<Pixels, String> {
    resized(picture, 1, u32::MAX, ratio)
}

/// A picture as a small JPEG.
pub(crate) fn encoded_small(picture: &Pixels) -> std::result::Result<Vec<u8>, String> {
    encoded(picture, QUALITY)
}

/// A picture as a JPEG.
pub(crate) fn encoded(picture: &Pixels, quality: u8) -> std::result::Result<Vec<u8>, String> {
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, quality)
        .encode(
            &picture.rgb,
            picture.width as u16,
            picture.height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .map_err(|error| error.to_string())?;
    Ok(jpeg)
}

/// The pixels of a JPEG file, or of the JPEG embedded in a raw file, no
/// bigger than a picture of a longer side of `edge` needs, with the EXIF
/// orientation they are to be looked at. `None` for any other file.
fn jpeg_pixels(path: &Path, edge: u32) -> Result<Option<(Pixels, u32)>> {
    let Some((jpeg, orientation)) = read_picture(path).map_err(Error::io(path))? else {
        return Ok(None);
    };
    let unreadable = |reason: String| Error::Picture {
        path: path.to_path_buf(),
        reason,
    };
    let mut decoder = jpeg_decoder::Decoder::new(jpeg.as_slice());
    decoder
        .read_info()
        .map_err(|error| unreadable(error.to_string()))?;
    let info = decoder.info().expect("read_info succeeded");
    let (wanted_width, wanted_height) = fit(info.width.into(), info.height.into(), edge);
    // The decoder can leave out detail the wanted picture has no use for.
    let (width, height) = decoder
        .scale(wanted_width as u16, wanted_height as u16)
        .map_err(|error| unreadable(error.to_string()))?;
    let pixels = decoder
        .decode()
        .map_err(|error| unreadable(error.to_string()))?;
    let rgb = in_rgb(pixels, info.pixel_format).map_err(unreadable)?;
    let picture = Pixels {
        width: u32::from(width),
        height: u32::from(height),
        rgb,
    };
    Ok(Some((picture, orientation)))
}

/// What a JPEG holds, as red, green and blue.
fn in_rgb(
    pixels: Vec<u8>,
    stored: jpeg_decoder::PixelFormat,
) -> std::result::Result<Vec<u8>, String> {
    match stored {
        jpeg_decoder::PixelFormat::RGB24 => Ok(pixels),
        jpeg_decoder::PixelFormat::L8 => Ok(pixels.iter().flat_map(|grey| [*grey; 3]).collect()),
        other => Err(format!("colours stored as {other:?}")),
    }
}

/// The pixels of a small picture, about `edge` wide or high at least.
pub(crate) fn small_pixels(jpeg: &[u8], edge: u16) -> std::result::Result<Pixels, String> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    let (width, height) = decoder
        .scale(edge, edge)
        .map_err(|error| error.to_string())?;
    let pixels = decoder.decode().map_err(|error| error.to_string())?;
    let info = decoder.info().expect("it was decoded");
    Ok(Pixels {
        width: u32::from(width),
        height: u32::from(height),
        rgb: in_rgb(pixels, info.pixel_format)?,
    })
}

/// The size of a picture shrunk so that its longer side is `edge`; a
/// picture already smaller keeps its size.
fn fit(width: u32, height: u32, edge: u32) -> (u32, u32) {
    let longer = width.max(height);
    if longer <= edge {
        return (width.max(1), height.max(1));
    }
    let shrink =
        |side: u32| ((u64::from(side) * u64::from(edge) / u64::from(longer)) as u32).max(1);
    (shrink(width), shrink(height))
}

/// Turns RGB pixels the way an EXIF orientation (1 to 8) says they are to be
/// looked at. Returns the pixels with their new width and height.
fn upright(pixels: &[u8], width: u32, height: u32, orientation: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (width as usize, height as usize);
    let turned = matches!(orientation, 5..=8);
    let (out_w, out_h) = if turned { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(pixels.len());
    for y in 0..out_h {
        for x in 0..out_w {
            let (from_x, from_y) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                8 => (w - 1 - y, x),
                // 1, and anything a camera should not write: as stored.
                _ => (x, y),
            };
            let at = 3 * (from_y * w + from_x);
            out.extend_from_slice(&pixels[at..at + 3]);
        }
    }
    (out, out_w as u32, out_h as u32)
}

/// A photo of an album that could not be given a small picture, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoThumbnail {
    pub name: String,
    pub reason: String,
}

/// Makes the small pictures an album lacks, from the JPEG of each photo or
/// failing that from its raw file; a photo none of whose files gives one is
/// recorded as having none. `on_photo` is told, after each photo looked at,
/// how many were and how many there are. Returns the files whose picture
/// could not be read; stopping early is not an error.
pub fn fill_thumbnails(
    album_dir: &Path,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize, usize),
) -> Result<Vec<NoThumbnail>> {
    let mut files = FolderDb::open_or_create(album_dir)?.files()?;
    // The files of each photo together, the one to look at first.
    files.sort_by_key(|file| (file.stem.to_lowercase(), file.kind.rank()));
    let photos: Vec<_> = files
        .chunk_by(|a, b| a.stem.to_lowercase() == b.stem.to_lowercase())
        .collect();
    let store = ThumbStore::open_or_create(album_dir)?;
    let mut failed = Vec::new();
    for (index, photo) in photos.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let stem = &photo[0].stem;
        if !store.has(stem)? {
            let mut made = None;
            for file in photo.iter() {
                match make_thumbnail(&album_dir.join(&file.name)) {
                    Ok(Some(jpeg)) => {
                        made = Some(jpeg);
                        break;
                    }
                    Ok(None) => {}
                    Err(Error::Picture { reason, .. }) => failed.push(NoThumbnail {
                        name: file.name.clone(),
                        reason,
                    }),
                    Err(error) => return Err(error),
                }
            }
            match made {
                Some(jpeg) => store.put(stem, &jpeg)?,
                None => store.put_none(stem)?,
            }
        }
        on_photo(index + 1, photos.len());
    }
    Ok(failed)
}

/// How many photos of an album were never looked at for a small picture.
pub fn missing_thumbnails(album_dir: &Path) -> Result<usize> {
    let store = ThumbStore::open_or_create(album_dir)?;
    let mut stems: Vec<String> = FolderDb::open_or_create(album_dir)?
        .files()?
        .into_iter()
        .map(|file| file.stem.to_lowercase())
        .collect();
    stems.sort();
    stems.dedup();
    let mut missing = 0;
    for stem in stems {
        if !store.has(&stem)? {
            missing += 1;
        }
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_from_elsewhere_than_a_photo_file_become_a_small_jpeg() {
        let frame = Pixels {
            width: 1920,
            height: 1080,
            rgb: [200u8, 30, 30].repeat(1920 * 1080),
        };

        let jpeg = thumbnail_of_pixels(frame).unwrap();

        let mut decoder = jpeg_decoder::Decoder::new(jpeg.as_slice());
        let pixels = decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        assert_eq!((info.width, info.height), (512, 288));
        // Red stays red, give or take what JPEG loses.
        assert!(pixels[0] > 180 && pixels[1] < 60 && pixels[2] < 60);
    }

    #[test]
    fn pixels_that_do_not_fill_their_size_are_refused() {
        let frame = Pixels {
            width: 1920,
            height: 1080,
            rgb: vec![0; 10],
        };
        assert!(thumbnail_of_pixels(frame).is_err());
    }

    #[test]
    fn a_picture_is_shrunk_to_its_longer_side_and_never_enlarged() {
        assert_eq!(fit(6240, 4160, EDGE), (512, 341));
        assert_eq!(fit(4160, 6240, EDGE), (341, 512));
        assert_eq!(fit(512, 512, EDGE), (512, 512));
        assert_eq!(fit(160, 120, EDGE), (160, 120));
        assert_eq!(fit(10_000, 1, EDGE), (512, 1));
    }

    #[test]
    fn pixels_are_turned_the_way_the_camera_says() {
        // Two pixels side by side, then one row under them: red, green,
        // blue, white.
        let (r, g, b, w) = ([255, 0, 0], [0, 255, 0], [0, 0, 255], [255; 3]);
        let stored = [r, g, b, w].concat();
        let turned = |orientation| {
            let (pixels, width, height) = upright(&stored, 2, 2, orientation);
            assert_eq!((width, height), (2, 2));
            pixels
        };
        assert_eq!(turned(1), [r, g, b, w].concat());
        assert_eq!(turned(2), [g, r, w, b].concat());
        assert_eq!(turned(3), [w, b, g, r].concat());
        assert_eq!(turned(4), [b, w, r, g].concat());
        assert_eq!(turned(5), [r, b, g, w].concat());
        // A quarter turn clockwise: the left column becomes the top row.
        assert_eq!(turned(6), [b, r, w, g].concat());
        assert_eq!(turned(7), [w, g, b, r].concat());
        assert_eq!(turned(8), [g, w, r, b].concat());

        // A wide picture turned a quarter becomes a tall one.
        let (pixels, width, height) = upright(&[r, g].concat(), 2, 1, 6);
        assert_eq!((width, height), (1, 2));
        assert_eq!(pixels, [r, g].concat());
    }
}
