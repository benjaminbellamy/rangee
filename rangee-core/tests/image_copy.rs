//! The copies of photos made for elsewhere.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod common;

use common::{jpeg_at, picture};
use rangee_core::image_copy::{CopyAs, Metadata, jpeg_of};
use rangee_core::metadata::{read_all_fields, read_details, read_taken_at};

const DATE: &str = "2026:08:12 10:00:00";

fn copy(longest: Option<u32>, quality: u8, metadata: Metadata) -> CopyAs {
    CopyAs {
        longest,
        quality,
        metadata,
    }
}

#[test]
fn a_copy_is_as_big_as_asked_and_keeps_what_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("DSCF0001.JPG");
    let said = jpeg_at(DATE, 48.868, 2.3478, b"");
    let shown = picture(300, 200, [120, 60, 60], 1);
    // The block that says when and where comes first: it is the one read.
    std::fs::write(&photo, [&said[..said.len() - 2], &shown[2..]].concat()).unwrap();
    let copied = dir.path().join("copy.jpg");
    let made = |how: CopyAs| {
        let jpeg = jpeg_of(&photo, &how).unwrap().expect("it holds a picture");
        std::fs::write(&copied, &jpeg).unwrap();
        let mut decoder = jpeg_decoder::Decoder::new(jpeg.as_slice());
        decoder.read_info().unwrap();
        let info = decoder.info().unwrap();
        ((info.width, info.height), jpeg)
    };

    let (size, _) = made(copy(None, 85, Metadata::All));
    assert_eq!(size, (300, 200));
    let place = read_details(&photo).unwrap().position;
    assert!(place.is_some());
    assert_eq!(read_details(&copied).unwrap().position, place);

    let (size, jpeg) = made(copy(Some(150), 85, Metadata::AllButPlace));
    assert_eq!(size, (150, 100));
    assert_eq!(read_details(&copied).unwrap().position, None);
    assert_eq!(
        read_taken_at(&copied).unwrap(),
        read_taken_at(&photo).unwrap()
    );
    let fields = read_all_fields(&copied).unwrap();
    assert!(
        !fields.iter().any(|(name, _)| name.starts_with("GPS")),
        "{fields:?}"
    );
    // Not only unlisted: the numbers themselves are gone.
    let latitude = [48u32.to_le_bytes(), 1u32.to_le_bytes()].concat();
    assert!(
        std::fs::read(&photo)
            .unwrap()
            .windows(8)
            .any(|bytes| bytes == latitude)
    );
    assert!(!jpeg.windows(8).any(|bytes| bytes == latitude));

    made(copy(Some(150), 85, Metadata::None));
    assert!(read_all_fields(&copied).unwrap().is_empty());
}

#[test]
fn a_file_without_a_picture_has_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("DSCF0001.MOV");
    std::fs::write(&film, "a film").unwrap();
    assert_eq!(
        jpeg_of(&film, &copy(None, 85, Metadata::None)).unwrap(),
        None
    );
}
