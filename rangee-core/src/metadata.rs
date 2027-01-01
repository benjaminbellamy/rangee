//! Reads the shooting date, the position and the embedded preview of a photo.

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::NaiveDateTime;

const RAF_MAGIC: &[u8; 16] = b"FUJIFILMCCD-RAW ";
/// A RAF header stores, big-endian, the offset of its embedded JPEG at byte 84
/// and its length at byte 88.
const RAF_HEADER_LEN: usize = 92;
/// The EXIF block is the first segment of the embedded JPEG, and a JPEG
/// segment cannot exceed 64 KiB. Reading no more keeps scanning a card fast.
const RAF_EXIF_WINDOW: usize = 128 * 1024;

pub(crate) const EXIF_DATE_FORMAT: &str = "%Y:%m:%d %H:%M:%S";
/// What begins the part of a JPEG that holds EXIF.
pub(crate) const EXIF_HEAD: &[u8] = b"Exif\0\0";

/// The small preview a camera stores in the EXIF block of a photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub jpeg: Vec<u8>,
    /// EXIF orientation of the photo, 1 to 8; the preview is stored unrotated.
    pub orientation: u32,
    /// Width and height of the photo in pixels. The preview has its own
    /// fixed shape and pads the difference with black bars.
    pub photo_size: Option<(u32, u32)>,
}

/// The EXIF block of a JPEG or of the JPEG embedded in a RAF, or `None` when
/// the file carries none. Only failures to read the file are errors.
fn read_exif(path: &Path) -> io::Result<Option<exif::Exif>> {
    let mut file = File::open(path)?;
    let mut header = [0u8; RAF_HEADER_LEN];
    let read = read_up_to(&mut file, &mut header)?;

    let parsed = if read == RAF_HEADER_LEN && &header[..16] == RAF_MAGIC {
        let offset = u32::from_be_bytes([header[84], header[85], header[86], header[87]]);
        let length = u32::from_be_bytes([header[88], header[89], header[90], header[91]]);
        let mut jpeg_start = vec![0u8; (length as usize).min(RAF_EXIF_WINDOW)];
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        file.read_exact(&mut jpeg_start)?;
        exif::Reader::new().read_from_container(&mut Cursor::new(jpeg_start))
    } else {
        file.seek(SeekFrom::Start(0))?;
        exif::Reader::new().read_from_container(&mut BufReader::new(file))
    };
    match parsed {
        Ok(exif) => Ok(Some(exif)),
        Err(exif::Error::Io(error)) => Err(error),
        // Not a format with EXIF, or no EXIF in it.
        Err(_) => Ok(None),
    }
}

/// The picture a file holds, as a JPEG, with the EXIF orientation (1 to 8)
/// it is to be looked at: a JPEG file itself, or the JPEG embedded in a RAF.
/// `None` for any other file.
pub fn read_picture(path: &Path) -> io::Result<Option<(Vec<u8>, u32)>> {
    let mut file = File::open(path)?;
    let mut header = [0u8; RAF_HEADER_LEN];
    let read = read_up_to(&mut file, &mut header)?;
    let jpeg = if read == RAF_HEADER_LEN && &header[..16] == RAF_MAGIC {
        let offset = u32::from_be_bytes([header[84], header[85], header[86], header[87]]);
        let length = u32::from_be_bytes([header[88], header[89], header[90], header[91]]);
        let mut jpeg = vec![0u8; length as usize];
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        file.read_exact(&mut jpeg)?;
        jpeg
    } else if header.starts_with(&[0xFF, 0xD8]) {
        let mut jpeg = header[..read].to_vec();
        file.read_to_end(&mut jpeg)?;
        jpeg
    } else {
        return Ok(None);
    };
    let orientation = exif::Reader::new()
        .read_from_container(&mut Cursor::new(&jpeg))
        .ok()
        .and_then(|exif| {
            exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
                .value
                .get_uint(0)
        })
        // Absent means "as stored", which is what 1 says.
        .unwrap_or(1);
    Ok(Some((jpeg, orientation)))
}

/// When and where a photo was taken, as far as the file says.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shot {
    /// Local time, or `None` when the file carries no usable date.
    pub taken_at: Option<NaiveDateTime>,
    /// Latitude and longitude in degrees, north and east positive.
    pub position: Option<(f64, f64)>,
}

/// What the file says of when and where it was taken. Only failures to read
/// the file are errors.
pub fn read_shot(path: &Path) -> io::Result<Shot> {
    Ok(read_exif(path)?
        .map(|exif| Shot {
            taken_at: taken_at(&exif),
            position: position(&exif),
        })
        .unwrap_or_default())
}

/// What the EXIF part of a photo says, when a phone or a camera hands that
/// part over on its own: bare, or still wrapped as the JPEG segment that
/// carried it.
pub fn shot_in_exif_part(part: &[u8]) -> Shot {
    exif_in_part(part)
        .map(|exif| Shot {
            taken_at: taken_at(&exif),
            position: position(&exif),
        })
        .unwrap_or_default()
}

/// The preview stored in such a part, or `None` when it has none.
pub fn thumbnail_in_exif_part(part: &[u8]) -> Option<Thumbnail> {
    let exif = exif_in_part(part)?;
    let jpeg = preview_in(&exif)?;
    Some(thumbnail_of(&exif, jpeg))
}

fn exif_in_part(part: &[u8]) -> Option<exif::Exif> {
    // The segment's marker and length come before the mark, never more.
    let bare = match part
        .windows(EXIF_HEAD.len())
        .take(8)
        .position(|w| w == EXIF_HEAD)
    {
        Some(at) => &part[at + EXIF_HEAD.len()..],
        None => part,
    };
    exif::Reader::new().read_raw(bare.to_vec()).ok()
}

fn number_in(exif: &exif::Exif, tag: exif::Tag, ifd: exif::In) -> Option<u32> {
    exif.get_field(tag, ifd)
        .and_then(|field| field.value.get_uint(0))
}

/// The preview an EXIF block holds, as a JPEG.
fn preview_in(exif: &exif::Exif) -> Option<Vec<u8>> {
    let offset = number_in(exif, exif::Tag::JPEGInterchangeFormat, exif::In::THUMBNAIL)?;
    let length = number_in(
        exif,
        exif::Tag::JPEGInterchangeFormatLength,
        exif::In::THUMBNAIL,
    )?;
    let (start, end) = (offset as usize, offset as usize + length as usize);
    // A preview that runs past the block was cut off; there is none to
    // show.
    exif.buf().get(start..end).map(<[u8]>::to_vec)
}

/// A preview with what its EXIF block says of the photo it stands for.
fn thumbnail_of(exif: &exif::Exif, jpeg: Vec<u8>) -> Thumbnail {
    let width = number_in(exif, exif::Tag::PixelXDimension, exif::In::PRIMARY);
    let height = number_in(exif, exif::Tag::PixelYDimension, exif::In::PRIMARY);
    Thumbnail {
        jpeg,
        // Absent means "as stored", which is what 1 says.
        orientation: number_in(exif, exif::Tag::Orientation, exif::In::PRIMARY).unwrap_or(1),
        photo_size: width.zip(height),
    }
}

/// What a camera wrote of how a photo was taken. Each is `None` when the
/// file does not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    /// Maker and model.
    pub camera: Option<String>,
    pub lens: Option<String>,
    /// With its unit, such as `23 mm`.
    pub focal_length: Option<String>,
    /// Such as `f/2.8`.
    pub aperture: Option<String>,
    /// Such as `1/250 s`.
    pub exposure_time: Option<String>,
    /// The ISO value.
    pub sensitivity: Option<String>,
    /// Such as `-0.33 EV`.
    pub exposure_bias: Option<String>,
    pub flash_fired: Option<bool>,
    /// Width and height in pixels.
    pub size: Option<(u32, u32)>,
    pub position: Option<(f64, f64)>,
}

/// What the camera wrote in a photo file; all `None` for a file without an
/// EXIF block. Only failures to read the file are errors.
pub fn read_details(path: &Path) -> io::Result<Details> {
    let Some(exif) = read_exif(path)? else {
        return Ok(Details::default());
    };
    let field = |tag| exif.get_field(tag, exif::In::PRIMARY);
    let text = |tag| text_of(&exif, tag);
    let measure = |tag| field(tag).map(|field| field.display_value().with_unit(&exif).to_string());
    let number = |tag| field(tag).and_then(|field| field.value.get_uint(0));
    Ok(Details {
        camera: camera(&exif),
        lens: text(exif::Tag::LensModel),
        focal_length: measure(exif::Tag::FocalLength),
        aperture: measure(exif::Tag::FNumber),
        exposure_time: measure(exif::Tag::ExposureTime),
        sensitivity: measure(exif::Tag::PhotographicSensitivity),
        exposure_bias: measure(exif::Tag::ExposureBiasValue),
        // The lowest bit says whether it fired; the others, how.
        flash_fired: number(exif::Tag::Flash).map(|flash| flash & 1 == 1),
        size: number(exif::Tag::PixelXDimension).zip(number(exif::Tag::PixelYDimension)),
        position: position(&exif),
    })
}

fn text_of(exif: &exif::Exif, tag: exif::Tag) -> Option<String> {
    let exif::Value::Ascii(ref values) = exif.get_field(tag, exif::In::PRIMARY)?.value else {
        return None;
    };
    let text = std::str::from_utf8(values.first()?).ok()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The name of the author, as the camera or other software wrote it in a
/// photo.
pub(crate) fn read_author(path: &Path) -> io::Result<Option<String>> {
    Ok(read_exif(path)?.and_then(|exif| text_of(&exif, exif::Tag::Artist)))
}

/// Maker and model of what took the photo.
fn camera(exif: &exif::Exif) -> Option<String> {
    match (
        text_of(exif, exif::Tag::Make),
        text_of(exif, exif::Tag::Model),
    ) {
        // Some makers repeat their name in the model.
        (Some(make), Some(model)) if model.starts_with(&make) => Some(model),
        (Some(make), Some(model)) => Some(format!("{make} {model}")),
        (make, model) => make.or(model),
    }
}

/// What took a photo and how it was set, as names to look for and numbers
/// to compare. Each is `None` when the file does not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HowTaken {
    /// Maker and model.
    pub camera: Option<String>,
    pub lens: Option<String>,
    /// In millimetres.
    pub focal_length: Option<f64>,
    /// The f-number: 2.8 for f/2.8.
    pub aperture: Option<f64>,
    /// In seconds.
    pub exposure_time: Option<f64>,
    pub iso: Option<u32>,
    pub flash_fired: Option<bool>,
}

/// What a photo file says of what took it; all `None` for a file without
/// an EXIF block. Only failures to read the file are errors.
pub fn read_how_taken(path: &Path) -> io::Result<HowTaken> {
    let Some(exif) = read_exif(path)? else {
        return Ok(HowTaken::default());
    };
    let field = |tag| exif.get_field(tag, exif::In::PRIMARY);
    let fraction = |tag| -> Option<f64> {
        let exif::Value::Rational(ref parts) = field(tag)?.value else {
            return None;
        };
        let part = parts.first()?;
        // A fraction over zero is what a camera writes for "not known".
        (part.denom != 0).then(|| part.to_f64())
    };
    let number = |tag| field(tag).and_then(|field| field.value.get_uint(0));
    Ok(HowTaken {
        camera: camera(&exif),
        lens: text_of(&exif, exif::Tag::LensModel),
        focal_length: fraction(exif::Tag::FocalLength),
        aperture: fraction(exif::Tag::FNumber),
        exposure_time: fraction(exif::Tag::ExposureTime),
        iso: number(exif::Tag::PhotographicSensitivity),
        // The lowest bit says whether it fired; the others, how.
        flash_fired: number(exif::Tag::Flash).map(|flash| flash & 1 == 1),
    })
}

/// How much lighter or darker than it measured the camera was asked for, in
/// steps of exposure.
pub(crate) fn read_exposure_bias(path: &Path) -> io::Result<Option<f64>> {
    let exif = read_exif(path)?;
    let field = exif
        .as_ref()
        .and_then(|exif| exif.get_field(exif::Tag::ExposureBiasValue, exif::In::PRIMARY));
    Ok(match field.map(|field| &field.value) {
        Some(exif::Value::SRational(parts)) => parts
            .first()
            .filter(|part| part.denom != 0)
            .map(|part| part.to_f64()),
        _ => None,
    })
}

/// The software that made a file, as it signs it.
pub(crate) fn read_edited_with(path: &Path) -> io::Result<Option<String>> {
    Ok(read_exif(path)?.and_then(|exif| text_of(&exif, exif::Tag::Software)))
}

/// The most degrees a photo leans by without meaning to. More is a choice,
/// or a camera held upright.
const MOST_LEAN: f64 = 10.0;

/// What a Fujifilm camera writes of a photo in a part of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct MakerNote {
    /// How many degrees off level the camera was held, either way; 0 for
    /// less than one.
    pub leans: Option<f64>,
    /// Whether the camera was asked to add grain, as on film.
    pub grain_added: bool,
}

/// Reads that part; nothing is said by other cameras, nor by those of
/// Fujifilm that lack a tag.
pub(crate) fn read_maker_note(path: &Path) -> io::Result<MakerNote> {
    let Some(exif) = read_exif(path)? else {
        return Ok(MakerNote::default());
    };
    let note = exif.get_field(exif::Tag::MakerNote, exif::In::PRIMARY);
    Ok(match note.map(|field| &field.value) {
        Some(exif::Value::Undefined(note, _)) => fujifilm_note(note).unwrap_or_default(),
        _ => MakerNote::default(),
    })
}

/// The part as Fujifilm lays it out: its name, where its list of tags
/// starts, then that list, the numbers with their lowest byte first and
/// places counted from the start of the part. `None` for any other.
fn fujifilm_note(note: &[u8]) -> Option<MakerNote> {
    const NAME: &[u8] = b"FUJIFILM";
    const GRAIN_EFFECT: u16 = 0x1047;
    const ROLL_ANGLE: u16 = 0x144d;
    let short = |at: usize| Some(u16::from_le_bytes(note.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(i32::from_le_bytes(note.get(at..at + 4)?.try_into().ok()?));
    if !note.starts_with(NAME) {
        return None;
    }
    let list = usize::try_from(long(NAME.len())?).ok()?;
    let mut said = MakerNote::default();
    for entry in 0..usize::from(short(list)?) {
        let at = list + 2 + 12 * entry;
        let value = long(at + 8)?;
        match short(at)? {
            GRAIN_EFFECT => said.grain_added = value != 0,
            // A fraction, kept elsewhere in the part.
            ROLL_ANGLE => {
                let place = usize::try_from(value).ok()?;
                let (over, under) = (long(place)?, long(place + 4)?);
                said.leans = (under != 0)
                    .then(|| (f64::from(over) / f64::from(under)).abs())
                    .filter(|leans| *leans <= MOST_LEAN);
            }
            _ => {}
        }
    }
    Some(said)
}

/// How wide the sensor that took a photo is, in millimetres, from the focal
/// length and the one a film camera would have needed; that of film when the
/// file does not say.
pub(crate) fn sensor_width(path: &Path) -> io::Result<f64> {
    const FILM: f64 = 36.0;
    let Some(exif) = read_exif(path)? else {
        return Ok(FILM);
    };
    let number = |tag| {
        let field = exif.get_field(tag, exif::In::PRIMARY)?;
        match &field.value {
            exif::Value::Rational(parts) => parts.first().map(|part| part.to_f64()),
            value => value.get_uint(0).map(f64::from),
        }
        .filter(|number| number.is_normal())
    };
    let focal = number(exif::Tag::FocalLength);
    let on_film = number(exif::Tag::FocalLengthIn35mmFilm);
    Ok(match (focal, on_film) {
        (Some(focal), Some(on_film)) => FILM * focal / on_film,
        _ => FILM,
    })
}

/// The longest value `read_all_fields` gives whole: makers keep blocks of
/// thousands of bytes in some fields, which nobody reads.
const LONGEST_FIELD: usize = 200;

/// The EXIF block of a photo file, made to go with a copy of its picture
/// that is upright and of another size: what it says of how the picture is
/// stored is changed, and the small picture in it, which shows the one of
/// before, is left out; so is where the photo was taken unless `with_place`.
/// `None` for a file without such a block.
pub(crate) fn exif_for_copy(
    path: &Path,
    width: u32,
    height: u32,
    with_place: bool,
) -> io::Result<Option<Vec<u8>>> {
    Ok(read_exif(path)?
        .and_then(|exif| adapted(exif.buf().to_vec(), Some((width, height)), with_place)))
}

/// A JPEG with the very same picture, that no longer says where it was taken.
/// The parts where other software may repeat the place leave with it, as do
/// the pictures some cameras put after the first. `None` when it is no whole
/// JPEG.
pub(crate) fn without_place(jpeg: &[u8]) -> Option<Vec<u8>> {
    let mut kept = jpeg.strip_prefix(&[0xFF, 0xD8]).map(|_| vec![0xFF, 0xD8])?;
    let mut at = 2;
    loop {
        let marker = *jpeg.get(at + 1).filter(|_| jpeg[at] == 0xFF)?;
        match marker {
            // Filling before a marker.
            0xFF => {
                at += 1;
                continue;
            }
            // The end of the picture.
            0xD9 => {
                kept.extend([0xFF, 0xD9]);
                return Some(kept);
            }
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes(
            jpeg.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let mut end = at + 2 + length;
        let part = jpeg.get(at + 4..end)?;
        match marker {
            0xE1 if part.starts_with(EXIF_HEAD) => {
                let block = part[EXIF_HEAD.len()..].to_vec();
                if let Some(block) = adapted(block, None, false) {
                    kept.extend(&jpeg[at..at + 4]);
                    kept.extend(EXIF_HEAD);
                    kept.extend(block);
                }
            }
            // XMP, IPTC, comments, and the list of the other pictures.
            0xE1 | 0xED | 0xFE => {}
            0xE2 if part.starts_with(b"MPF\0") => {}
            // The picture itself follows: up to a marker that is neither a
            // written 0xFF nor a mark of its own.
            0xDA => {
                while !matches!(jpeg.get(end..end + 2)?, [0xFF, next] if *next != 0 && !(0xD0..=0xD7).contains(next))
                {
                    end += 1;
                }
                kept.extend(&jpeg[at..end]);
            }
            _ => kept.extend(&jpeg[at..end]),
        }
        at = end;
    }
}

/// `picture` is the size of the picture the block is to stand with, upright;
/// `None` when it stays with its own. `None` when the block is cut short.
fn adapted(mut block: Vec<u8>, picture: Option<(u32, u32)>, with_place: bool) -> Option<Vec<u8>> {
    const PLACE_FIELDS: u16 = 0x8825;
    const ORIENTATION: u16 = 0x0112;
    const EXIF_FIELDS: u16 = 0x8769;
    const WIDTH: u16 = 0xA002;
    const HEIGHT: u16 = 0xA003;
    const SHORT: u16 = 3;
    const ENTRY: usize = 12;
    let little = block.starts_with(b"II");
    let short = |block: &[u8], at: usize| -> Option<u16> {
        let bytes = block.get(at..at + 2)?.try_into().ok()?;
        Some(match little {
            true => u16::from_le_bytes(bytes),
            false => u16::from_be_bytes(bytes),
        })
    };
    let long = |block: &[u8], at: usize| -> Option<u32> {
        let bytes = block.get(at..at + 4)?.try_into().ok()?;
        Some(match little {
            true => u32::from_le_bytes(bytes),
            false => u32::from_be_bytes(bytes),
        })
    };
    // Each entry: its name, its type, how many values, then the value, or
    // where it is when four bytes do not hold it.
    if !with_place {
        let start = long(&block, 4)? as usize;
        let count = usize::from(short(&block, start)?);
        let entry_at = |index: usize| start + 2 + index * ENTRY;
        let place = (0..count).find(|index| short(&block, entry_at(*index)) == Some(PLACE_FIELDS));
        if let Some(index) = place {
            let fields = long(&block, entry_at(index) + 8)? as usize;
            let values = usize::from(short(&block, fields)?);
            for entry in (0..values).map(|index| fields + 2 + index * ENTRY) {
                let size = match short(&block, entry + 2)? {
                    3 | 8 => 2,
                    4 | 9 | 11 => 4,
                    5 | 10 | 12 => 8,
                    _ => 1,
                } * long(&block, entry + 4)? as usize;
                if size > 4 {
                    let at = long(&block, entry + 8)? as usize;
                    block.get_mut(at..at.checked_add(size)?)?.fill(0);
                }
            }
            block.get_mut(fields..fields + 2 + values * ENTRY)?.fill(0);
            // The entries after it, and what follows them, take its room.
            let end = entry_at(count) + 4;
            block.get(..end)?;
            block.copy_within(entry_at(index + 1)..end, entry_at(index));
            let left = (count - 1) as u16;
            let left = match little {
                true => left.to_le_bytes(),
                false => left.to_be_bytes(),
            };
            block[start..start + 2].copy_from_slice(&left);
        }
    }
    let Some((width, height)) = picture else {
        return Some(block);
    };
    let mut fields = vec![long(&block, 4)? as usize];
    let mut first = true;
    while let Some(start) = fields.pop() {
        let count = usize::from(short(&block, start)?);
        for entry in (0..count).map(|index| start + 2 + index * ENTRY) {
            let value = match short(&block, entry)? {
                EXIF_FIELDS if first => {
                    fields.push(long(&block, entry + 8)? as usize);
                    continue;
                }
                ORIENTATION => 1,
                WIDTH => width,
                HEIGHT => height,
                _ => continue,
            };
            let mut bytes = [0u8; 4];
            match (short(&block, entry + 2)? == SHORT, little) {
                (true, true) => bytes[..2].copy_from_slice(&(value as u16).to_le_bytes()),
                (true, false) => bytes[..2].copy_from_slice(&(value as u16).to_be_bytes()),
                (false, true) => bytes = value.to_le_bytes(),
                (false, false) => bytes = value.to_be_bytes(),
            }
            block
                .get_mut(entry + 8..entry + 12)?
                .copy_from_slice(&bytes);
        }
        if first {
            // Where the fields of the small picture would be.
            let next = start + 2 + count * ENTRY;
            block.get_mut(next..next + 4)?.fill(0);
            first = false;
        }
    }
    Some(block)
}

/// Every field of the EXIF block of a photo file that is about the photo
/// itself (not about the small picture embedded in it), in the order of
/// the file, as the name of the field and its value in words. Empty for
/// a file without an EXIF block.
pub fn read_all_fields(path: &Path) -> io::Result<Vec<(String, String)>> {
    let Some(exif) = read_exif(path)? else {
        return Ok(Vec::new());
    };
    Ok(exif
        .fields()
        .filter(|field| field.ifd_num == exif::In::PRIMARY)
        .map(|field| {
            let value = field.display_value().with_unit(&exif).to_string();
            let value = match value.char_indices().nth(LONGEST_FIELD) {
                Some((cut, _)) => format!("{}…", &value[..cut]),
                None => value,
            };
            (field.tag.to_string(), value)
        })
        .collect())
}

/// Local time at which the photo was taken, or `None` when the file carries no
/// usable date. Only failures to read the file are errors.
pub fn read_taken_at(path: &Path) -> io::Result<Option<NaiveDateTime>> {
    Ok(read_exif(path)?.and_then(|exif| taken_at(&exif)))
}

fn taken_at(exif: &exif::Exif) -> Option<NaiveDateTime> {
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(ref values) = field.value else {
        return None;
    };
    let text = values.first().and_then(|v| std::str::from_utf8(v).ok())?;
    // Cameras with an unset clock write zeros, which do not parse as a date.
    NaiveDateTime::parse_from_str(text, EXIF_DATE_FORMAT).ok()
}

fn position(exif: &exif::Exif) -> Option<(f64, f64)> {
    // Degrees, minutes and seconds, with a letter saying which side of the
    // equator or of Greenwich.
    let coordinate = |tag, side_tag, negative_side: u8| -> Option<f64> {
        let exif::Value::Rational(ref parts) = exif.get_field(tag, exif::In::PRIMARY)?.value else {
            return None;
        };
        let [degrees, minutes, seconds] = parts.as_slice() else {
            return None;
        };
        if parts.iter().any(|part| part.denom == 0) {
            return None;
        }
        let value = degrees.to_f64() + minutes.to_f64() / 60.0 + seconds.to_f64() / 3600.0;
        let exif::Value::Ascii(ref side) = exif.get_field(side_tag, exif::In::PRIMARY)?.value
        else {
            return None;
        };
        let side = *side.first()?.first()?;
        Some(if side == negative_side { -value } else { value })
    };
    let latitude = coordinate(exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef, b'S')?;
    let longitude = coordinate(exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef, b'W')?;
    // Zero and zero is what a camera writes when it has no position yet.
    let nowhere = latitude == 0.0 && longitude == 0.0;
    let on_earth = latitude.abs() <= 90.0 && longitude.abs() <= 180.0;
    (on_earth && !nowhere).then_some((latitude, longitude))
}

/// The preview stored in the photo, or `None` when it has none.
pub fn read_thumbnail(path: &Path) -> io::Result<Option<Thumbnail>> {
    let Some(exif) = read_exif(path)? else {
        return Ok(None);
    };
    let jpeg = match preview_in(&exif) {
        Some(jpeg) => jpeg,
        // A HEIF file keeps its preview beside the EXIF block, not in it.
        None if is_heif(path) => match heif_preview(path)? {
            Some(jpeg) => jpeg,
            // None the system can decode: the photo itself, made small.
            // That one is upright already and has no black bars.
            None => {
                let small = crate::thumbs::make_thumbnail(path).map_err(io::Error::other)?;
                return Ok(small.map(|jpeg| Thumbnail {
                    jpeg,
                    orientation: 1,
                    photo_size: None,
                }));
            }
        },
        None => return Ok(None),
    };
    Ok(Some(thumbnail_of(&exif, jpeg)))
}

fn is_heif(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| crate::scan::Kind::of(name) == crate::scan::Kind::Heif)
}

/// The smallest ready-made picture of a HEIF file, as a JPEG.
fn heif_preview(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(picture) = crate::heif::preview(path).map_err(io::Error::other)? else {
        return Ok(None);
    };
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 85)
        .encode(
            &picture.rgb,
            picture.width as u16,
            picture.height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .map_err(io::Error::other)?;
    Ok(Some(jpeg))
}

fn read_up_to(reader: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG whose EXIF block holds an orientation and a preview.
    fn jpeg_with_preview(orientation: u16, preview: &[u8]) -> Vec<u8> {
        const PREVIEW_OFFSET: u32 = 56;
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II*\0");
        tiff.extend_from_slice(&8u32.to_le_bytes());
        // IFD0 at 8: Orientation, then the offset of IFD1.
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x0112u16.to_le_bytes());
        tiff.extend_from_slice(&3u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&u32::from(orientation).to_le_bytes());
        tiff.extend_from_slice(&26u32.to_le_bytes());
        // IFD1 at 26: where the preview is and how long.
        tiff.extend_from_slice(&2u16.to_le_bytes());
        for (tag, value) in [(0x0201u16, PREVIEW_OFFSET), (0x0202, preview.len() as u32)] {
            tiff.extend_from_slice(&tag.to_le_bytes());
            tiff.extend_from_slice(&4u16.to_le_bytes());
            tiff.extend_from_slice(&1u32.to_le_bytes());
            tiff.extend_from_slice(&value.to_le_bytes());
        }
        tiff.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(tiff.len() as u32, PREVIEW_OFFSET);
        tiff.extend_from_slice(preview);

        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&tiff);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    #[test]
    fn the_preview_comes_out_with_the_orientation_of_its_photo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        std::fs::write(&path, jpeg_with_preview(6, b"the preview")).unwrap();
        assert_eq!(
            read_thumbnail(&path).unwrap(),
            Some(Thumbnail {
                jpeg: b"the preview".to_vec(),
                orientation: 6,
                photo_size: None,
            })
        );
    }

    #[test]
    fn the_preview_is_read_from_the_exif_part_a_device_hands_over() {
        let whole = jpeg_with_preview(8, b"the preview");
        // Between the start and end marks of the JPEG: the EXIF segment.
        let part = &whole[2..whole.len() - 2];
        assert_eq!(
            thumbnail_in_exif_part(part),
            Some(Thumbnail {
                jpeg: b"the preview".to_vec(),
                orientation: 8,
                photo_size: None,
            })
        );
        assert_eq!(thumbnail_in_exif_part(b"no exif here"), None);
    }

    #[test]
    fn every_field_of_a_photo_is_listed_by_name_and_long_ones_are_cut() {
        use exif::{Tag, Value};
        let field = |tag, value| exif::Field {
            tag,
            ifd_num: exif::In::PRIMARY,
            value,
        };
        let fields = [
            field(Tag::Artist, Value::Ascii(vec![b"Someone".to_vec()])),
            field(Tag::Copyright, Value::Ascii(vec![vec![b'c'; 300]])),
        ];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        std::fs::write(&path, jpeg_with_fields(&fields)).unwrap();
        let read = read_all_fields(&path).unwrap();
        let value = |name: &str| {
            read.iter()
                .find(|(known, _)| known == name)
                .unwrap()
                .1
                .clone()
        };
        assert_eq!(value("Artist"), "\"Someone\"");
        assert_eq!(value("Copyright").chars().count(), LONGEST_FIELD + 1);
        assert!(value("Copyright").ends_with('…'));
    }

    /// A JPEG whose EXIF block holds `fields`.
    fn jpeg_with_fields(fields: &[exif::Field]) -> Vec<u8> {
        let mut writer = exif::experimental::Writer::new();
        for field in fields {
            writer.push_field(field);
        }
        let mut tiff = std::io::Cursor::new(Vec::new());
        writer.write(&mut tiff, false).unwrap();
        let tiff = tiff.into_inner();
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&tiff);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    /// What a Fujifilm camera writes: whether it adds grain, and its lean in
    /// tenths of a degree.
    fn note_of(grain: i32, lean: i32) -> Vec<u8> {
        let mut note = b"FUJIFILM\x0c\0\0\0\x02\0".to_vec();
        for (tag, kind, value) in [(0x1047u16, 9u16, grain), (0x144d, 10, 42)] {
            note.extend(tag.to_le_bytes());
            note.extend(kind.to_le_bytes());
            note.extend(1u32.to_le_bytes());
            note.extend(value.to_le_bytes());
        }
        // What the list of tags ends with, then the fraction, at 42.
        note.extend([0; 4]);
        note.extend(lean.to_le_bytes());
        note.extend(10i32.to_le_bytes());
        note
    }

    #[test]
    fn a_fujifilm_camera_says_how_it_was_held_and_whether_it_adds_grain() {
        use exif::{Field, In, Tag, Value};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        let read = |note: Vec<u8>| {
            let field = Field {
                tag: Tag::MakerNote,
                ifd_num: In::PRIMARY,
                value: Value::Undefined(note, 0),
            };
            std::fs::write(&path, jpeg_with_fields(&[field])).unwrap();
            read_maker_note(&path).unwrap()
        };
        let said = |leans, grain_added| MakerNote { leans, grain_added };
        assert_eq!(read(note_of(0, -34)), said(Some(3.4), false));
        assert_eq!(read(note_of(64, 0)), said(Some(0.0), true));
        // Leaning on purpose, or held upright.
        assert_eq!(read(note_of(0, 450)), said(None, false));
        // Another maker, and a part cut short.
        assert_eq!(read(b"Nikon something".to_vec()), MakerNote::default());
        assert_eq!(read(note_of(64, 20)[..30].to_vec()), MakerNote::default());
    }

    #[test]
    fn the_details_say_how_the_photo_was_taken() {
        use exif::{Field, In, Rational, Tag, Value};
        let field = |tag, value| Field {
            tag,
            ifd_num: In::PRIMARY,
            value,
        };
        let ratio = |num, denom| Value::Rational(vec![Rational { num, denom }]);
        let fields = [
            field(Tag::Make, Value::Ascii(vec![b"FUJIFILM".to_vec()])),
            field(Tag::Model, Value::Ascii(vec![b"X-T4".to_vec()])),
            field(Tag::ExposureTime, ratio(1, 250)),
            field(Tag::FNumber, ratio(28, 10)),
            field(Tag::PhotographicSensitivity, Value::Short(vec![400])),
            field(Tag::Flash, Value::Short(vec![16])),
            field(Tag::FocalLength, ratio(23, 1)),
            field(Tag::PixelXDimension, Value::Long(vec![6240])),
            field(Tag::PixelYDimension, Value::Long(vec![4160])),
        ];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        std::fs::write(&path, jpeg_with_fields(&fields)).unwrap();
        assert_eq!(
            read_details(&path).unwrap(),
            Details {
                camera: Some("FUJIFILM X-T4".to_string()),
                lens: None,
                focal_length: Some("23 mm".to_string()),
                aperture: Some("f/2.8".to_string()),
                exposure_time: Some("1/250 s".to_string()),
                sensitivity: Some("400".to_string()),
                exposure_bias: None,
                flash_fired: Some(false),
                size: Some((6240, 4160)),
                position: None,
            }
        );
    }

    #[test]
    fn how_a_photo_was_taken_is_read_as_names_and_numbers() {
        use exif::{Field, In, Rational, Tag, Value};
        let field = |tag, value| Field {
            tag,
            ifd_num: In::PRIMARY,
            value,
        };
        let ratio = |num, denom| Value::Rational(vec![Rational { num, denom }]);
        let fields = [
            field(Tag::Make, Value::Ascii(vec![b"FUJIFILM".to_vec()])),
            field(Tag::Model, Value::Ascii(vec![b"X-T4".to_vec()])),
            field(
                Tag::LensModel,
                Value::Ascii(vec![b"XF23mmF2 R WR".to_vec()]),
            ),
            field(Tag::ExposureTime, ratio(1, 250)),
            field(Tag::FNumber, ratio(28, 10)),
            field(Tag::PhotographicSensitivity, Value::Short(vec![400])),
            field(Tag::Flash, Value::Short(vec![9])),
            // Not known, as some cameras write it.
            field(Tag::FocalLength, ratio(0, 0)),
        ];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        std::fs::write(&path, jpeg_with_fields(&fields)).unwrap();
        let silent = dir.path().join("notes.txt");
        std::fs::write(&silent, b"not a photo").unwrap();

        assert_eq!(
            read_how_taken(&path).unwrap(),
            HowTaken {
                camera: Some("FUJIFILM X-T4".to_string()),
                lens: Some("XF23mmF2 R WR".to_string()),
                focal_length: None,
                aperture: Some(2.8),
                exposure_time: Some(0.004),
                iso: Some(400),
                flash_fired: Some(true),
            }
        );
        assert_eq!(read_how_taken(&silent).unwrap(), HowTaken::default());
    }

    #[test]
    fn a_file_without_exif_has_no_details() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, b"not a photo").unwrap();
        assert_eq!(read_details(&path).unwrap(), Details::default());
    }

    #[test]
    fn a_file_without_exif_has_no_preview() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, b"not a photo").unwrap();
        assert_eq!(read_thumbnail(&path).unwrap(), None);
    }
}
