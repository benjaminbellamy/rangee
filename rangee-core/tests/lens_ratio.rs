//! Photos taken with a lens that squeezes the picture.

#[allow(dead_code)]
mod common;

use std::path::Path;
use std::sync::atomic::AtomicBool;

use common::{card, import_card, jpeg_taken_with, picture, target};
use rangee_core::lens_ratio::{copy_put_right, forget_outdated_thumbnails, give};
use rangee_core::library_db::Library;
use rangee_core::metadata::{read_all_fields, read_how_taken, read_taken_at};
use rangee_core::thumbs::{ThumbStore, fill_thumbnails};

const SIRUI: &str = "Sirui 35mm anamorphic 1.6";
const DATE: &str = "2026:08:12 10:00:00";

/// A photo of 240 by 160 pixels that names its lens.
fn photo_with(lens: &str) -> Vec<u8> {
    let said = jpeg_taken_with(DATE, ("FUJIFILM", "X-T6"), lens, 200);
    let shown = picture(240, 160, [90, 40, 40], 1);
    // The block that names the lens comes first: it is the one read.
    [&said[..said.len() - 2], &shown[2..]].concat()
}

fn size_of(jpeg: &[u8]) -> (u16, u16) {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg);
    decoder.read_info().unwrap();
    let info = decoder.info().unwrap();
    (info.width, info.height)
}

fn small_picture(album: &Path, stem: &str) -> (u16, u16) {
    let store = ThumbStore::open_or_create(album).unwrap();
    size_of(&store.get(stem).unwrap().expect("it was made"))
}

#[test]
fn photos_of_an_anamorphic_lens_are_shown_as_they_should_be() {
    let dir = tempfile::tempdir().unwrap();
    let card_root = card(
        &dir.path().join("card"),
        &[
            ("DSCF0001.JPG", photo_with(SIRUI)),
            ("DSCF0002.JPG", photo_with("Samyang 12mm f/2")),
        ],
    );
    let mut library = Library::open_or_create(&dir.path().join("drive")).unwrap();
    let album = import_card(&mut library, &card_root, &target(2026, 8, "Shoot")).album_dir;
    let root = library.root().to_path_buf();
    let never = AtomicBool::new(false);
    let made_again = |library: &Library| {
        let forgotten = forget_outdated_thumbnails(library).unwrap();
        fill_thumbnails(&album, &never, &mut |_, _| {}).unwrap();
        forgotten
    };

    // Its name says it, from the import on.
    assert_eq!(small_picture(&album, "DSCF0001"), (240, 100));
    assert_eq!(small_picture(&album, "DSCF0002"), (240, 160));
    assert_eq!(made_again(&library), 1);
    assert_eq!(made_again(&library), 0);

    give(&root, SIRUI, 1.0).unwrap();
    give(&root, "Samyang 12mm f/2", 2.0).unwrap();
    assert_eq!(made_again(&library), 2);
    assert_eq!(small_picture(&album, "DSCF0001"), (240, 160));
    assert_eq!(small_picture(&album, "DSCF0002"), (240, 80));
}

#[test]
fn the_copy_for_other_software_keeps_what_the_file_says() {
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("DSCF0001.JPG");
    std::fs::write(&photo, photo_with(SIRUI)).unwrap();
    let ordinary = dir.path().join("DSCF0002.JPG");
    std::fs::write(&ordinary, photo_with("Samyang 12mm f/2")).unwrap();

    let copy = copy_put_right(&photo).unwrap().expect("it is squeezed");

    assert_eq!(size_of(&copy), (240, 100));
    // The same each time: a service tells by it what it holds already.
    assert_eq!(copy_put_right(&photo).unwrap().unwrap(), copy);
    let copied = dir.path().join("copy.jpg");
    std::fs::write(&copied, copy).unwrap();
    assert_eq!(
        read_how_taken(&copied).unwrap(),
        read_how_taken(&photo).unwrap()
    );
    assert_eq!(
        read_taken_at(&copied).unwrap(),
        read_taken_at(&photo).unwrap()
    );
    assert_eq!(
        read_all_fields(&copied).unwrap().len(),
        read_all_fields(&photo).unwrap().len()
    );
    assert_eq!(copy_put_right(&ordinary).unwrap(), None);
}
