//! Builders for the smallest files the scanner accepts as dated photos.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use rangee_core::faces::{ClearFace, SIGNATURE_LENGTH};
use rangee_core::folder_db::{FolderDb, SaidOfFace};
use rangee_core::import::{ImportReport, import};
use rangee_core::library_db::{AlbumTarget, Library};
use rangee_core::scan::scan_card;

/// A JPEG holding only an EXIF block with `DateTimeOriginal` set to `date`
/// (`YYYY:MM:DD HH:MM:SS`), followed by `payload` to make its content unique.
pub fn jpeg(date: &str, payload: &[u8]) -> Vec<u8> {
    assert_eq!(date.len(), 19);
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    // IFD0: one entry pointing to the Exif IFD at offset 26.
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x8769u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&26u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    // Exif IFD: DateTimeOriginal, 20 ASCII bytes stored at offset 44.
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x9003u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&20u32.to_le_bytes());
    tiff.extend_from_slice(&44u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(date.as_bytes());
    tiff.push(0);

    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpeg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    jpeg.extend_from_slice(payload);
    jpeg
}

/// Like `jpeg`, with the position it was taken at: latitude and longitude in
/// degrees, north and east positive.
pub fn jpeg_at(date: &str, latitude: f64, longitude: f64, payload: &[u8]) -> Vec<u8> {
    assert_eq!(date.len(), 19);
    const EXIF_IFD: u32 = 38;
    const DATE: u32 = 56;
    const GPS_IFD: u32 = 76;
    const LATITUDE: u32 = 130;
    const LONGITUDE: u32 = 154;
    fn entry(tiff: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: [u8; 4]) {
        tiff.extend_from_slice(&tag.to_le_bytes());
        tiff.extend_from_slice(&kind.to_le_bytes());
        tiff.extend_from_slice(&count.to_le_bytes());
        tiff.extend_from_slice(&value);
    }
    /// Degrees, minutes and seconds as three fractions.
    fn sexagesimal(tiff: &mut Vec<u8>, degrees: f64) {
        let whole = degrees.abs().floor();
        let minutes = ((degrees.abs() - whole) * 60.0).floor();
        let seconds = ((degrees.abs() - whole) * 60.0 - minutes) * 60.0;
        for (numerator, denominator) in [
            (whole as u32, 1u32),
            (minutes as u32, 1),
            ((seconds * 10_000.0).round() as u32, 10_000),
        ] {
            tiff.extend_from_slice(&numerator.to_le_bytes());
            tiff.extend_from_slice(&denominator.to_le_bytes());
        }
    }
    const ASCII: u16 = 2;
    const LONG: u16 = 4;
    const RATIONAL: u16 = 5;

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    // IFD0: where the Exif and the GPS IFDs are.
    tiff.extend_from_slice(&2u16.to_le_bytes());
    entry(&mut tiff, 0x8769, LONG, 1, EXIF_IFD.to_le_bytes());
    entry(&mut tiff, 0x8825, LONG, 1, GPS_IFD.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff.len() as u32, EXIF_IFD);
    tiff.extend_from_slice(&1u16.to_le_bytes());
    entry(&mut tiff, 0x9003, ASCII, 20, DATE.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff.len() as u32, DATE);
    tiff.extend_from_slice(date.as_bytes());
    tiff.push(0);
    assert_eq!(tiff.len() as u32, GPS_IFD);
    let north_south = if latitude < 0.0 { b'S' } else { b'N' };
    let east_west = if longitude < 0.0 { b'W' } else { b'E' };
    tiff.extend_from_slice(&4u16.to_le_bytes());
    entry(&mut tiff, 1, ASCII, 2, [north_south, 0, 0, 0]);
    entry(&mut tiff, 2, RATIONAL, 3, LATITUDE.to_le_bytes());
    entry(&mut tiff, 3, ASCII, 2, [east_west, 0, 0, 0]);
    entry(&mut tiff, 4, RATIONAL, 3, LONGITUDE.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff.len() as u32, LATITUDE);
    sexagesimal(&mut tiff, latitude);
    assert_eq!(tiff.len() as u32, LONGITUDE);
    sexagesimal(&mut tiff, longitude);

    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpeg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    jpeg.extend_from_slice(payload);
    jpeg
}

/// A JPEG holding only an EXIF block that says when it was taken, with
/// which camera and lens, and at which ISO.
pub fn jpeg_taken_with(date: &str, camera: (&str, &str), lens: &str, iso: u16) -> Vec<u8> {
    use exif::{Field, In, Tag, Value};
    let text = |tag, text: &str| Field {
        tag,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![text.as_bytes().to_vec()]),
    };
    let fields = [
        text(Tag::Make, camera.0),
        text(Tag::Model, camera.1),
        text(Tag::DateTimeOriginal, date),
        text(Tag::LensModel, lens),
        Field {
            tag: Tag::PhotographicSensitivity,
            ifd_num: In::PRIMARY,
            value: Value::Short(vec![iso]),
        },
    ];
    let mut writer = exif::experimental::Writer::new();
    for field in &fields {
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

/// A Fujifilm RAF reduced to its header and its embedded JPEG.
pub fn raf(date: &str, payload: &[u8]) -> Vec<u8> {
    const JPEG_OFFSET: u32 = 148;
    let embedded = jpeg(date, b"");
    let mut raf = b"FUJIFILMCCD-RAW ".to_vec();
    raf.resize(84, 0);
    raf.extend_from_slice(&JPEG_OFFSET.to_be_bytes());
    raf.extend_from_slice(&(embedded.len() as u32).to_be_bytes());
    raf.resize(JPEG_OFFSET as usize, 0);
    raf.extend_from_slice(&embedded);
    raf.extend_from_slice(payload);
    raf
}

/// Creates `<dir>/DCIM/100_FUJI/` holding the given files and returns the
/// card's root.
pub fn card(dir: &Path, files: &[(&str, Vec<u8>)]) -> PathBuf {
    let folder = dir.join("DCIM").join("100_FUJI");
    fs::create_dir_all(&folder).unwrap();
    for (name, content) in files {
        fs::write(folder.join(name), content).unwrap();
    }
    dir.to_path_buf()
}

pub fn on_card(card_root: &Path, name: &str) -> PathBuf {
    card_root.join("DCIM").join("100_FUJI").join(name)
}

pub fn target(year: i32, month: u32, name: &str) -> AlbumTarget {
    AlbumTarget::Album {
        year,
        month,
        name: name.to_string(),
    }
}

/// Scans the card and imports everything on it into `target`.
pub fn import_card(library: &mut Library, card_root: &Path, target: &AlbumTarget) -> ImportReport {
    let files = scan_card(card_root).unwrap();
    import(library, files, target, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

/// A JPEG that really holds a picture, `width` by `height` pixels, of one
/// colour; `orientation` is the EXIF orientation written in it.
pub fn picture(width: u16, height: u16, colour: [u8; 3], orientation: u16) -> Vec<u8> {
    let pixels: Vec<u8> = colour
        .iter()
        .copied()
        .cycle()
        .take(3 * usize::from(width) * usize::from(height))
        .collect();
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    // IFD0: one entry, the orientation, a SHORT stored in the entry itself.
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&u32::from(orientation).to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend_from_slice(&tiff);

    let mut jpeg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 90);
    encoder.add_app_segment(1, exif).unwrap();
    encoder
        .encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    jpeg
}

/// The same JPEG, whose first part says who took it, in place of what it
/// said.
pub fn taken_by(jpeg: &[u8], author: &str) -> Vec<u8> {
    use exif::{Field, In, Tag, Value};
    let field = Field {
        tag: Tag::Artist,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![author.as_bytes().to_vec()]),
    };
    let mut writer = exif::experimental::Writer::new();
    writer.push_field(&field);
    let mut tiff = std::io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let tiff = tiff.into_inner();
    let mut signed = vec![0xFF, 0xD8, 0xFF, 0xE1];
    signed.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    signed.extend_from_slice(b"Exif\0\0");
    signed.extend_from_slice(&tiff);
    signed.extend_from_slice(&jpeg[2..]);
    signed
}

/// A Fujifilm RAF reduced to its header and the given embedded JPEG.
pub fn raf_holding(embedded: &[u8], payload: &[u8]) -> Vec<u8> {
    const JPEG_OFFSET: u32 = 148;
    let mut raf = b"FUJIFILMCCD-RAW ".to_vec();
    raf.resize(84, 0);
    raf.extend_from_slice(&JPEG_OFFSET.to_be_bytes());
    raf.extend_from_slice(&(embedded.len() as u32).to_be_bytes());
    raf.resize(JPEG_OFFSET as usize, 0);
    raf.extend_from_slice(embedded);
    raf.extend_from_slice(payload);
    raf
}

/// Has a photo show someone.
pub fn show_someone(library: &mut Library, folder: &str, stem: &str, name: &str) {
    let mut kept = FolderDb::open_or_create(&library.root().join(folder)).unwrap();
    let face = ClearFace {
        x: 0.5,
        y: 0.4,
        width: 0.1,
        signature: [0.5; SIGNATURE_LENGTH],
        picture: b"a face".to_vec(),
    };
    kept.set_faces(stem, &[face]).unwrap();
    let is = SaidOfFace::Is(name.to_string());
    kept.say_of_face(stem, 0, &is).unwrap();
    drop(kept);
    library.rebuild().unwrap();
}
