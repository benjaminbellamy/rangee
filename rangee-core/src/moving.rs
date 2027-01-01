//! The files an import moves, written down on the drive from before they
//! leave their folder until the databases list them: when the import is cut
//! short in between, by a power cut or an unplugged disk, this alone tells
//! where they were.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use crate::copy::rename_to_free;
use crate::folder_db::{FolderDb, RANGEE_DIR, has_folder_db};
use crate::lock;
use crate::names::split_extension;
use crate::scan::is_xmp;
use crate::{Error, Result};

fn list_of(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join("moving")
}

/// Writes down that files are about to move to `album_dir`, and waits until
/// the drive holds it. Each is told by where it is and by its name there.
pub(crate) fn note<'a>(
    root: &Path,
    album_dir: &Path,
    moves: impl Iterator<Item = (&'a Path, &'a str)>,
) -> Result<()> {
    let album = from_root(root, album_dir)?;
    let mut lines = String::new();
    for (from, name) in moves {
        let line = serde_json::json!([from_root(root, from)?, album, name]);
        lines.push_str(&format!("{line}\n"));
    }
    let list = list_of(root);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&list)
        .and_then(|mut file| {
            file.write_all(lines.as_bytes())?;
            file.sync_all()
        })
        .map_err(Error::io(&list))
}

/// Forgets the files written down: the databases list them.
pub(crate) fn forget(root: &Path) -> Result<()> {
    let list = list_of(root);
    fs::remove_file(&list).map_err(Error::io(&list))
}

/// Puts back where they were the files an import cut short had moved without
/// listing them, and returns their paths there. A locked drive is left as it
/// is. Not to be called while an import goes on.
pub fn put_back(root: &Path) -> Result<Vec<PathBuf>> {
    if lock::is_locked(root) {
        return Ok(Vec::new());
    }
    let list = list_of(root);
    let text = match fs::read_to_string(&list) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(&list)(error)),
    };
    let real_root = root.canonicalize().map_err(Error::io(root))?;
    let mut back = Vec::new();
    for line in text.lines() {
        // The last line may be cut short: its file had not moved yet.
        let Ok((from, album, name)) = serde_json::from_str::<(String, String, String)>(line) else {
            continue;
        };
        let (from, album_dir) = (real_root.join(from), real_root.join(album));
        let moved = album_dir.join(&name);
        let listed =
            has_folder_db(&album_dir) && lists(&FolderDb::open_or_create(&album_dir)?, &name)?;
        if listed || !moved.is_file() || from.exists() {
            continue;
        }
        rename_to_free(&moved, &from).map_err(Error::io(&from))?;
        back.push(from.components().fold(PathBuf::new(), plain));
    }
    forget(root)?;
    Ok(back)
}

/// Whether an album lists a file, or the photo it is the XMP file of.
fn lists(album: &FolderDb, name: &str) -> Result<bool> {
    if !is_xmp(name) {
        return album.has_name(name);
    }
    let about = split_extension(name).0;
    Ok(album.has_name(name)? || album.has_name(about)? || album.has_photo(about)?)
}

/// Adds a part to a path, going up where it says so.
fn plain(mut path: PathBuf, part: Component<'_>) -> PathBuf {
    match part {
        Component::ParentDir => {
            path.pop();
        }
        part => path.push(part),
    }
    path
}

/// The way from the root of the drive to `path`, up first if need be: a disk
/// is not always found at the same place of the computer.
fn from_root(root: &Path, path: &Path) -> Result<String> {
    let real = |path: &Path| path.canonicalize().map_err(Error::io(path));
    let (root, real_path) = (real(root)?, real(path)?);
    let shared = root
        .components()
        .zip(real_path.components())
        .take_while(|(ours, theirs)| ours == theirs)
        .count();
    let up = root.components().skip(shared).map(|_| Component::ParentDir);
    let way: PathBuf = up.chain(real_path.components().skip(shared)).collect();
    let way = way.to_str().map(str::to_string);
    way.ok_or_else(|| Error::io(path)(io::Error::other("a name that is not Unicode")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drive, and beside it a folder whose photo was just moved to an
    /// album of the drive, as an import cut short leaves them.
    fn cut_short() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let disk = dir.path().canonicalize().unwrap().join("disk");
        let (root, old) = (disk.join("photos"), disk.join("old/Italy"));
        let album = root.join("2026/2026-06 Rome");
        for folder in [&root.join(RANGEE_DIR), &album, &old] {
            fs::create_dir_all(folder).unwrap();
        }
        let from = old.join("1.JPG");
        fs::write(&from, "one").unwrap();
        note(&root, &album, [(&*from, "1.JPG")].into_iter()).unwrap();
        fs::rename(&from, album.join("1.JPG")).unwrap();
        (dir, root, album, from)
    }

    #[test]
    fn a_photo_moved_and_not_listed_goes_back() {
        let (_dir, root, album, from) = cut_short();

        assert_eq!(put_back(&root).unwrap(), std::slice::from_ref(&from));

        assert_eq!(fs::read_to_string(&from).unwrap(), "one");
        assert!(!album.join("1.JPG").exists());
        assert!(put_back(&root).unwrap().is_empty());
    }

    #[test]
    fn it_goes_back_on_a_disk_found_elsewhere() {
        let (dir, root, _, from) = cut_short();
        let disk = dir.path().canonicalize().unwrap().join("disk");
        let moved = disk.with_file_name("disk1");
        fs::rename(&disk, &moved).unwrap();
        let now = |path: &Path| moved.join(path.strip_prefix(&disk).unwrap());

        assert_eq!(put_back(&now(&root)).unwrap(), [now(&from)]);

        assert!(now(&from).exists());
    }

    #[test]
    fn what_had_not_moved_or_is_there_again_is_left_alone() {
        let (_dir, root, album, from) = cut_short();
        fs::write(&from, "another").unwrap();

        assert!(put_back(&root).unwrap().is_empty());

        assert_eq!(fs::read_to_string(&from).unwrap(), "another");
        assert_eq!(fs::read_to_string(album.join("1.JPG")).unwrap(), "one");
    }

    #[test]
    fn a_line_cut_short_is_passed_over() {
        let (_dir, root, _, from) = cut_short();
        let mut list = fs::read_to_string(list_of(&root)).unwrap();
        list.push_str("[\"../old/It");
        fs::write(list_of(&root), list).unwrap();

        assert_eq!(put_back(&root).unwrap(), [from]);
    }

    #[test]
    fn a_photo_the_album_lists_stays_there() {
        use crate::import::{Batch, move_batches};
        let dir = tempfile::tempdir().unwrap();
        let (root, old) = (dir.path().join("photos"), dir.path().join("old"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("NOTE.TXT"), "one").unwrap();
        let mut library = crate::library_db::Library::open_or_create(&root).unwrap();
        let batch = Batch {
            album: Some("Rome".to_string()),
            files: crate::scan::scan_folder(&old).unwrap(),
            said: Default::default(),
        };
        let never = std::sync::atomic::AtomicBool::new(false);
        let reports = move_batches(&mut library, vec![batch], &never, &mut |_| {}).unwrap();
        let album = &reports[0].album_dir;
        // The power was cut after the photo was listed, before the list of
        // those that move was removed.
        let line = serde_json::json!([
            "../old/NOTE.TXT",
            from_root(&root, album).unwrap(),
            "NOTE.TXT"
        ]);
        fs::write(list_of(&root), format!("{line}\n")).unwrap();

        assert!(put_back(&root).unwrap().is_empty());

        assert!(album.join("NOTE.TXT").exists());
        assert!(!old.join("NOTE.TXT").exists());
    }
}
