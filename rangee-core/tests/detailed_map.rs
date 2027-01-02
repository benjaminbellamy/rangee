//! Downloading the detailed map, from a stand-in for the server on this
//! computer.

#[path = "common/website.rs"]
mod website;

use std::fs;
use std::sync::atomic::AtomicBool;

use rangee_core::detailed_map::{delete, fetch};
use serde_json::json;
use website::{sha256, website};

const MAP: &[u8] = &[7; 200_000];

fn told(file: &str, bytes: &[u8]) -> Vec<u8> {
    json!({ "file": file, "size": bytes.len(), "sha256": sha256(bytes) })
        .to_string()
        .into_bytes()
}

#[test]
fn the_map_comes_whole_then_can_be_deleted() {
    let address = website(
        "map.json",
        vec![
            ("map.json", told("world.map", MAP)),
            ("world.map", MAP.to_vec()),
        ],
    );
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("map").join("here.map");
    let mut last = (0, 0);
    let go_on = AtomicBool::new(false);
    let got = fetch(&address, "test", &to, &go_on, &mut |came, size| {
        last = (came, size);
    });
    assert!(got.unwrap());
    assert_eq!(last, (200_000, 200_000));
    assert_eq!(fs::read(&to).unwrap(), MAP);
    delete(&to).unwrap();
    assert!(!to.exists());
    delete(&to).unwrap();
}

#[test]
fn what_is_not_the_map_told_leaves_the_one_there() {
    for (list, sent) in [
        (told("world.map", MAP), b"another file".to_vec()),
        (told("../world.map", MAP), MAP.to_vec()),
        (b"no list".to_vec(), MAP.to_vec()),
    ] {
        let address = website("map.json", vec![("map.json", list), ("world.map", sent)]);
        let folder = tempfile::tempdir().unwrap();
        let to = folder.path().join("here.map");
        fs::write(&to, "the one before").unwrap();
        let go_on = AtomicBool::new(false);
        assert!(fetch(&address, "test", &to, &go_on, &mut |_, _| {}).is_err());
        assert_eq!(fs::read(&to).unwrap(), b"the one before");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}

#[test]
fn a_download_that_is_stopped_leaves_nothing() {
    let address = website(
        "map.json",
        vec![
            ("map.json", told("world.map", MAP)),
            ("world.map", MAP.to_vec()),
        ],
    );
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("here.map");
    let stop = AtomicBool::new(true);
    assert!(!fetch(&address, "test", &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}
