//! What a script asks for, done on a drive then taken back.

#[allow(dead_code)]
mod common;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use common::{card, import_card, jpeg, target};
use rangee_core::albums::Change;
use rangee_core::library_db::Library;
use rangee_core::script::{Agreed, Asking, Done, Photo, carry_out, run, take_back};
use rangee_core::xmp::Annotations;

/// The photos of the drive as a script reads them.
fn photos(library: &Library) -> Vec<(String, String, Photo)> {
    let said = library.annotated().unwrap();
    let marked = library.photos_marked().unwrap();
    let mut photos = Vec::new();
    for folder in library.album_paths().unwrap() {
        let album = rangee_core::library_db::AlbumTarget::from_relative_path(&folder).unwrap();
        for row in library.photos_in_album(&folder).unwrap() {
            let here = |path: &str, stem: &str| path == folder && stem == row.stem;
            let said = said.iter().find(|(path, stem, _)| here(path, stem));
            let photo = Photo {
                name: row.stem.clone(),
                filename: format!("{}.JPG", row.stem),
                album: album.name().map(str::to_string),
                taken_at: row.taken_at.clone(),
                said: said.map_or_else(Annotations::default, |(_, _, said)| said.clone()),
                marked: marked.iter().any(|(path, stem)| here(path, stem)),
                ..Photo::default()
            };
            photos.push((folder.clone(), row.stem.clone(), photo));
        }
    }
    photos
}

fn agreed(library: &Library, text: &str) -> Vec<Agreed> {
    let photos = photos(library);
    let read: Vec<Photo> = photos.iter().map(|(_, _, photo)| photo.clone()).collect();
    let ran = run(
        text,
        "test.lua",
        &read,
        Asking::Off,
        &Arc::default(),
        &mut |_| {},
    );
    let wishes = ran.unwrap().unwrap().wishes;
    photos
        .into_iter()
        .zip(wishes)
        .map(|((folder, stem, was), wish)| Agreed {
            file: format!("{folder}/{stem}.JPG"),
            folder,
            stem,
            was,
            wish,
        })
        .collect()
}

fn library_of_four(dir: &std::path::Path) -> Library {
    let days = ["10", "10", "11", "11"];
    let files: Vec<(String, Vec<u8>)> = days
        .iter()
        .enumerate()
        .map(|(nth, day)| {
            let date = format!("2026:08:{day} 12:00:0{nth}");
            (format!("DSCF000{nth}.JPG"), jpeg(&date, &[nth as u8]))
        })
        .collect();
    let files: Vec<(&str, Vec<u8>)> = files
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();
    let card_root = card(&dir.join("card"), &files);
    let mut library = Library::open_or_create(&dir.join("drive")).unwrap();
    import_card(&mut library, &card_root, &target(2026, 8, "Tour"));
    library
}

const SCRIPT: &str = r#"
    if image.filename == "DSCF0000.JPG" then image.rating = 5 end
    if image.exif_datetime_taken:sub(1, 10) == "2026:08:11" then
        image:attach_tag("concert")
        image.title = "Last day"
        image:mark()
        image:move_to("Best")
    end
"#;

#[test]
fn what_a_script_did_can_be_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library_of_four(dir.path());
    let folder = library.album_paths().unwrap()[0].clone();
    let tour = rangee_core::library_db::AlbumTarget::from_relative_path(&folder).unwrap();
    let change = Change {
        title: Some("Mine".to_string()),
        ..Change::default()
    };
    library
        .annotate(&tour, &["DSCF0002".to_string()], &change)
        .unwrap();
    let before = photos(&library);

    let agreed = agreed(&library, SCRIPT);
    let mut told = Vec::new();
    let (done, result) = carry_out(
        &mut library,
        &agreed,
        &AtomicBool::new(false),
        &mut |some, of| {
            told.push((some, of));
        },
    );
    result.unwrap();
    assert_eq!((done.photos, done.kept.len()), (3, 0));
    assert_eq!(told.last(), Some(&(7, 7)));
    assert!(done.can_be_taken_back());

    let after = photos(&library);
    let of = |name: &str| &after.iter().find(|(_, stem, _)| stem == name).unwrap().2;
    assert_eq!(of("DSCF0000").said.stars, 5);
    assert_eq!(of("DSCF0001"), &before[1].2);
    for name in ["DSCF0002", "DSCF0003"] {
        let photo = of(name);
        assert_eq!(photo.album.as_deref(), Some("Best"));
        assert_eq!(photo.said.title, "Last day");
        assert_eq!(photo.said.keywords, ["concert"]);
        assert!(photo.marked);
    }

    assert!(take_back(&mut library, &done).unwrap().is_empty());
    let photos_of = |list: Vec<(String, String, Photo)>| -> Vec<Photo> {
        list.into_iter().map(|(_, _, photo)| photo).collect()
    };
    assert_eq!(photos_of(photos(&library)), photos_of(before));
    assert_eq!(library.album_named("best").unwrap(), None);
}

#[test]
fn a_script_stopped_before_it_writes_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library_of_four(dir.path());
    let before = photos(&library);
    let agreed = agreed(&library, SCRIPT);
    let (done, result) = carry_out(
        &mut library,
        &agreed,
        &AtomicBool::new(true),
        &mut |_, _| {},
    );
    result.unwrap();
    assert_eq!(done, Done::default());
    assert_eq!(photos(&library), before);
}

#[test]
fn what_was_done_before_an_error_can_be_taken_back_too() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library_of_four(dir.path());
    let before = photos(&library);
    let mut agreed = agreed(&library, SCRIPT);
    // A photo that went away in the meantime.
    agreed.last_mut().unwrap().stem = "DSCF0009".to_string();
    let (done, result) = carry_out(
        &mut library,
        &agreed,
        &AtomicBool::new(false),
        &mut |_, _| {},
    );
    assert!(result.unwrap_err().to_string().contains("DSCF0009"));
    assert_eq!(done.photos, 1);
    take_back(&mut library, &done).unwrap();
    assert_eq!(photos(&library), before);
}

#[test]
fn a_script_joins_the_album_that_is_there_whatever_the_case() {
    let dir = tempfile::tempdir().unwrap();
    let mut library = library_of_four(dir.path());
    let one = agreed(
        &library,
        "if image.filename == \"DSCF0000.JPG\" then image:move_to(\"Best\") end",
    );
    let (_, result) = carry_out(&mut library, &one, &AtomicBool::new(false), &mut |_, _| {});
    result.unwrap();
    let two = agreed(&library, "image:move_to(\"BEST\")");
    // The one that is there already is not asked to move.
    assert_eq!(two.iter().filter(|one| one.wish.album.is_some()).count(), 3);
    let (done, result) = carry_out(&mut library, &two, &AtomicBool::new(false), &mut |_, _| {});
    result.unwrap();
    assert_eq!(done.photos, 3);
    let albums: Vec<Option<String>> = photos(&library)
        .into_iter()
        .map(|one| one.2.album)
        .collect();
    assert_eq!(albums, vec![Some("Best".to_string()); 4]);
}
