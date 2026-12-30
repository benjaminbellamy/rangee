//! Backups kept in a folder of a server.

use std::sync::LazyLock;

use super::*;
use crate::backup::{Albums, Backup, NOT_AS_SENT, Report};
use crate::store::{Arrived, Place, Store};

const PASSPHRASE: &str = "four plain words together";
const OTHER: &str = "four other plain words";
const WHEN: &str = "2026-12-30T20:00:00Z";

impl Place for Stand {
    fn store(&self) -> Result<Box<dyn Store>> {
        Ok(Box::new(self.space()))
    }
}

/// More than two pieces, none like the other.
static LARGE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut state = 1_u32;
    let next = |_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    (0..17_000_000).map(next).collect()
});

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

fn send(store: &dyn Store, key: &str, body: &[u8]) -> Result<Arrived> {
    let mut arriving = store.begin(key, "")?;
    for part in body.chunks(8 * 1024 * 1024) {
        arriving.send(part)?;
    }
    arriving.finish(&never())
}

fn held(store: &dyn Store, key: &str) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    store.read(key).unwrap()?.read_to_end(&mut body).unwrap();
    Some(body)
}

/// A drive with one album: a small photo, and a large one.
fn drive(dir: &Path) -> PathBuf {
    let card = dir.join("DCIM");
    fs::create_dir(&card).unwrap();
    fs::write(card.join("DSCF0001.JPG"), b"one").unwrap();
    fs::write(card.join("DSCF0002.JPG"), LARGE.as_slice()).unwrap();
    let root = dir.join("drive");
    let album = AlbumTarget::Album {
        year: 2026,
        month: 8,
        name: "Aix".to_string(),
    };
    let mut library = Library::open_or_create(&root).unwrap();
    let files = scan_card(dir).unwrap();
    import(&mut library, files, &album, &never(), &mut |_| {}).unwrap();
    root
}

fn back_up(stand: &Stand, root: &Path) -> Result<Report> {
    let backup = Backup::open(stand, PASSPHRASE)?.unwrap();
    backup.send_library(root, &Albums::all(), WHEN, &never(), &mut |_| {})
}

/// The names of all the files of the server.
fn files_of(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_of(&path));
        } else {
            found.push(path.to_string_lossy().into_owned());
        }
    }
    found
}

#[test]
fn a_library_goes_to_a_server_and_comes_back() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let dir = tempfile::tempdir().unwrap();
        let root = drive(dir.path());
        assert!(Backup::open(&stand, PASSPHRASE).unwrap().is_none());
        Backup::open_or_start(&stand, PASSPHRASE).unwrap();
        let report = back_up(&stand, &root).unwrap();
        assert_eq!(report.failed, [], "{way:?}");
        assert!(report.files >= 2);
        // Nothing is sent twice.
        assert_eq!(back_up(&stand, &root).unwrap().files, 0, "{way:?}");
        for file in files_of(&stand.folder()) {
            assert!(file.ends_with(".age"), "{file}");
        }

        let backup = Backup::open(&stand, PASSPHRASE).unwrap().unwrap();
        let list = backup.list(backup.lists().unwrap().last().unwrap());
        let to = dir.path().join("back");
        fs::create_dir(&to).unwrap();
        let report = backup
            .restore(&list.unwrap(), None, &to, &never(), &mut |_| {})
            .unwrap();
        assert_eq!(report.failed, [], "{way:?}");
        for name in ["DSCF0001.JPG", "DSCF0002.JPG"] {
            let place = Path::new("2026/2026-08 Aix").join(name);
            let same = fs::read(to.join(&place)).unwrap() == fs::read(root.join(&place)).unwrap();
            assert!(same, "{way:?} {name}");
        }
    }
}

#[test]
fn another_passphrase_takes_the_place_of_the_first() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        Backup::open_or_start(&stand, PASSPHRASE).unwrap();
        Backup::change_passphrase(&stand, PASSPHRASE, OTHER).unwrap();
        assert!(matches!(
            Backup::open(&stand, PASSPHRASE),
            Err(Error::WrongPassphrase)
        ));
        Backup::open(&stand, OTHER).unwrap().unwrap();
        assert_eq!(files_of(&stand.folder()).len(), 1, "{way:?}");
        // One that is there is never written over by a new one.
        stand.space().put_new("key.age", b"new").unwrap();
        Backup::open(&stand, OTHER).unwrap().unwrap();
    }
}

#[test]
fn a_key_whose_change_was_cut_is_found_again() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        Backup::open_or_start(&stand, PASSPHRASE).unwrap();
        let key = stand.folder().join("key.age");
        fs::rename(&key, stand.folder().join("key.age.before")).unwrap();
        Backup::open(&stand, PASSPHRASE).unwrap().unwrap();
        assert!(key.exists());
    }
}

#[test]
fn a_file_the_server_damages_is_told_and_not_kept() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        stand.server.damages.store(1, Ordering::SeqCst);
        let sent = send(&space, "files/ab/one.age", b"one").unwrap();
        assert_eq!(sent, Arrived::Damaged, "{way:?}");
        assert!(files_of(&stand.folder()).is_empty());

        let dir = tempfile::tempdir().unwrap();
        let root = drive(dir.path());
        Backup::open_or_start(&stand, PASSPHRASE).unwrap();
        // The database of the album goes first, and is not said to be there.
        stand.server.damages.store(1, Ordering::SeqCst);
        let told = format!("{:?}", back_up(&stand, &root).map(|report| report.failed));
        assert!(told.contains(NOT_AS_SENT), "{told}");
        let report = back_up(&stand, &root).unwrap();
        assert_eq!(report.failed, []);
        assert_eq!(report.lacking.unwrap().len(), 0);
    }
}

#[test]
fn a_server_without_room_says_so() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        Store::put(&stand.space(), "one.age", b"one").unwrap();
        stand.server.is_full.store(true, Ordering::SeqCst);
        let told = reason(send(&stand.space(), "two.age", b"two"));
        assert!(told.contains("no room is left"), "{way:?} {told}");
        assert_eq!(files_of(&stand.folder()).len(), 1);
    }
}

#[test]
fn a_line_cut_anywhere_never_leaves_a_wrong_file() {
    let body = LARGE.as_slice();
    for way in Way::ALL {
        for cut in [1, 2, 4] {
            let stand = Stand::new(way);
            let space = stand.space();
            space.sign_in().unwrap();
            stand.server.hang_up_in.store(cut, Ordering::SeqCst);
            let sent = send(&space, "files/ab/one.age", body).unwrap();
            let there = held(&space, "files/ab/one.age");
            match sent {
                Arrived::Whole => assert!(there == Some(body.to_vec()), "{way:?} {cut}"),
                _ => assert!(there.is_none(), "{way:?} {cut}"),
            }
        }
        // While it is read.
        let stand = Stand::new(way);
        let space = stand.space();
        assert_eq!(send(&space, "one.age", body).unwrap(), Arrived::Whole);
        let mut reading = space.read("one.age").unwrap().unwrap();
        stand.server.hang_up_in.store(1, Ordering::SeqCst);
        let mut read = Vec::new();
        reading.read_to_end(&mut read).unwrap();
        assert!(read == body, "{way:?}");
    }
}

#[test]
fn a_backup_stopped_leaves_nothing_half_there() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        let mut arriving = space.begin("files/ab/one.age", "").unwrap();
        arriving.send(&LARGE[..9_000_000]).unwrap();
        arriving.drop_it().unwrap();
        assert!(files_of(&stand.folder()).is_empty(), "{way:?}");
        let mut arriving = space.begin("files/ab/one.age", "").unwrap();
        arriving.send(b"one").unwrap();
        let stopped = arriving.finish(&AtomicBool::new(true)).unwrap();
        assert_eq!(stopped, Arrived::Stopped);
        assert!(files_of(&stand.folder()).is_empty(), "{way:?}");
    }
}

#[test]
fn a_file_left_before_its_end_does_not_trouble_the_next() {
    for way in Way::ALL {
        let stand = Stand::new(way);
        let space = stand.space();
        send(&space, "one.age", &LARGE).unwrap();
        send(&space, "two.age", b"two").unwrap();
        drop(space.read("one.age").unwrap());
        assert_eq!(held(&space, "two.age").unwrap(), b"two", "{way:?}");
        assert!(space.read("three.age").unwrap().is_none());
    }
}
