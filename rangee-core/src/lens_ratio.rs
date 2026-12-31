//! Lenses that squeeze a picture along one side, as anamorphic lenses do,
//! and by how much. The files are left as they are: rangée puts the picture
//! right each time it reads one. Kept at the root of the drive, so that every
//! computer shows its photos the same way.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, has_folder_db, write_atomically};
use crate::image_copy::{CopyAs, Metadata, jpeg_of};
use crate::library_db::Library;
use crate::lock;
use crate::metadata::read_how_taken;
use crate::scan::Kind;
use crate::thumbs::ThumbStore;
use crate::xmp::{SaidLens, read_sidecar, sidecar_name};

const FILE_NAME: &str = "LENSES";
/// The ratios a lens may have: 1 for one that squeezes nothing.
pub const SMALLEST: f64 = 1.0;
pub const LARGEST: f64 = 2.5;
/// Written in place of a ratio nobody gave.
const NOT_GIVEN: &str = "-";
/// A picture this many times longer than it is wide was put right already,
/// by the software that made it: no sensor is that long.
const LONGEST_SENSOR: f64 = 2.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Lens {
    /// What the user said, if anything.
    given: Option<f64>,
    /// The ratio the small pictures of its photos were made with.
    applied: Option<f64>,
}

/// The lenses of a drive something is known of, by their name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lenses {
    lenses: BTreeMap<String, Lens>,
}

/// The ratio the name of a lens tells: a number a ratio can be, when it also
/// says that the lens is anamorphic.
fn told_by_name(lens: &str) -> Option<f64> {
    if !lens.to_lowercase().contains("anamorphic") {
        return None;
    }
    lens.split(|character: char| character.is_whitespace() || "()x×X|".contains(character))
        .filter_map(|word| word.parse().ok())
        .find(|ratio| (SMALLEST + 0.01..=LARGEST).contains(ratio))
}

impl Lenses {
    /// Takes what `other` was told of the lenses these were not.
    fn learn(&mut self, other: &Lenses) {
        for (name, lens) in &other.lenses {
            let known = self.lenses.entry(name.clone()).or_default();
            known.given = known.given.or(lens.given);
        }
    }

    /// By how much photos taken with this lens are squeezed: what the user
    /// said, else what its name tells, else 1.
    pub fn ratio(&self, lens: &str) -> f64 {
        self.lenses
            .get(lens)
            .and_then(|known| known.given)
            .or_else(|| told_by_name(lens))
            .unwrap_or(SMALLEST)
    }

    /// Those of the drive that holds this folder or file; none known on no
    /// drive.
    fn of_folder(folder: &Path) -> Result<Lenses> {
        for folder in folder.ancestors() {
            if file(folder).is_file() {
                return read(folder);
            }
        }
        Ok(Lenses::default())
    }
}

/// The lens said beside a photo file of an album, in its XMP file. One that
/// cannot be read is told when the album is: it is no reason not to show the
/// photo.
pub fn said_beside(path: &Path) -> Option<SaidLens> {
    // The raw files of an album are in a folder of their own.
    let album = path
        .ancestors()
        .skip(1)
        .take(2)
        .find(|dir| has_folder_db(dir))?;
    let sidecar = album.join(sidecar_name(path.file_stem()?.to_str()?));
    read_sidecar(&sidecar).ok()??.lens
}

/// By how much the picture in a photo file is squeezed, from the lens said
/// beside it, else from the one the file names.
pub fn of_photo(path: &Path) -> Result<f64> {
    let lens = match said_beside(path) {
        Some(lens) => Some(lens.name),
        None => read_how_taken(path).map_err(Error::io(path))?.lens,
    };
    Ok(match lens {
        Some(lens) => Lenses::of_folder(path)?.ratio(&lens),
        None => SMALLEST,
    })
}

/// The size a picture is to be shown at. The lens squeezed it along its
/// longer side, so that the shorter one is too long: it is the one that
/// shrinks, whichever way the camera was held.
pub fn corrected(width: u32, height: u32, ratio: f64) -> (u32, u32) {
    let (longer, shorter) = (width.max(height), width.min(height));
    if ratio <= SMALLEST || f64::from(longer) > LONGEST_SENSOR * f64::from(shorter) {
        return (width, height);
    }
    let shrunk = ((f64::from(shorter) / ratio).round() as u32).max(1);
    if height <= width {
        (width, shrunk)
    } else {
        (shrunk, height)
    }
}

/// How well a copy put right is kept: little of what a JPEG loses shows.
const COPY_QUALITY: u8 = 95;

/// The picture of a photo file put right, as a JPEG that keeps what the file
/// says of how it was taken: for software that knows nothing of the lens.
/// `None` when the picture is right as it is, or is that of a raw file, which
/// no copy replaces.
pub fn copy_put_right(path: &Path) -> Result<Option<Vec<u8>>> {
    let kind = path
        .file_name()
        .map(|name| Kind::of(&name.to_string_lossy()));
    if !matches!(kind, Some(Kind::Jpeg | Kind::Heif)) || of_photo(path)? <= SMALLEST {
        return Ok(None);
    }
    jpeg_of(
        path,
        &CopyAs {
            longest: None,
            quality: COPY_QUALITY,
            metadata: Metadata::All,
        },
    )
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The lenses of the drive; empty when nothing was said of any.
pub fn read(root: &Path) -> Result<Lenses> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Lenses::default()),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let ratio = |text: &str| match text {
        NOT_GIVEN => Some(None),
        _ => text.parse().ok().map(Some),
    };
    let lenses = text
        .lines()
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            let read = (|| {
                let lens = Lens {
                    given: ratio(parts.next()?)?,
                    applied: ratio(parts.next()?)?,
                };
                Some((parts.next()?.to_string(), lens))
            })();
            read.ok_or_else(|| Error::BadValue {
                path: path.clone(),
                value: line.to_string(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(Lenses { lenses })
}

fn write(root: &Path, lenses: &Lenses) -> Result<()> {
    let ratio = |ratio: Option<f64>| match ratio {
        Some(ratio) => ratio.to_string(),
        None => NOT_GIVEN.to_string(),
    };
    let text: String = lenses
        .lenses
        .iter()
        .map(|(name, lens)| format!("{}\t{}\t{name}\n", ratio(lens.given), ratio(lens.applied)))
        .collect();
    write_atomically(&file(root), &text)
}

/// Says by how much a lens squeezes; 1 for a lens that does not, whatever
/// its name tells.
pub fn give(root: &Path, lens: &str, ratio: f64) -> Result<()> {
    lock::refuse(root)?;
    let mut lenses = read(root)?;
    // To the hundredth: what is typed, without what floats add to it.
    let ratio = (ratio.clamp(SMALLEST, LARGEST) * 100.0).round() / 100.0;
    lenses.lenses.entry(lens.to_string()).or_default().given = Some(ratio);
    write(root, &lenses)
}

/// Forgets the small pictures of the photos whose lens has another ratio
/// than the one they were made with, for them to be made again. Returns how
/// many photos that is.
pub fn forget_outdated_thumbnails(library: &Library) -> Result<usize> {
    let root = library.root();
    let mut lenses = read(root)?;
    let mut forgotten = 0;
    let mut changed = false;
    let mut names: Vec<String> = library
        .lenses()?
        .into_iter()
        .filter_map(|(_, lens, _)| lens)
        .collect();
    names.sort();
    names.dedup();
    for name in names {
        let ratio = lenses.ratio(&name);
        let applied = lenses.lenses.get(&name).and_then(|lens| lens.applied);
        if applied.unwrap_or(SMALLEST) == ratio {
            continue;
        }
        for (album, stem) in library.taken_with(&name)? {
            ThumbStore::open_or_create(&root.join(album))?.remove(&stem)?;
            forgotten += 1;
        }
        lenses.lenses.entry(name).or_default().applied = Some(ratio);
        changed = true;
    }
    // Last: cut short before it, the same is done again.
    if changed {
        write(root, &lenses)?;
    }
    Ok(forgotten)
}

/// Takes what was said on another drive of the lenses this one was told
/// nothing of. Nothing is written there.
pub(crate) fn take(here: &Path, there: &Path) -> Result<()> {
    let mut mine = read(here)?;
    let before = mine.clone();
    mine.learn(&read(there)?);
    if mine != before {
        write(here, &mine)?;
    }
    Ok(())
}

/// Has each of two copies of a drive know what was said of lenses on the
/// other; of a lens both know, each keeps what it was told, `here` first.
pub(crate) fn merge(here: &Path, there: &Path) -> Result<()> {
    let (mut mine, mut theirs) = (read(here)?, read(there)?);
    let before = (mine.clone(), theirs.clone());
    mine.learn(&theirs);
    for (name, lens) in &mine.lenses {
        let known = theirs.lenses.entry(name.clone()).or_default();
        known.given = lens.given.or(known.given);
    }
    if mine != before.0 {
        write(here, &mine)?;
    }
    if theirs != before.1 {
        write(there, &theirs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIRUI: &str = "Sirui 35mm anamorphic 1.6";

    fn a_drive() -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        drive
    }

    #[test]
    fn an_anamorphic_lens_tells_its_ratio_by_its_name() {
        assert_eq!(told_by_name(SIRUI), Some(1.6));
        assert_eq!(told_by_name("SIRUI 50mm f1.8 Anamorphic 1.33X"), Some(1.33));
        assert_eq!(told_by_name("Anamorphic 40mm"), None);
        assert_eq!(told_by_name("Samyang 12mm f/2"), None);
        assert_eq!(told_by_name("17-40mm F1.8 DC | Art 025"), None);
    }

    #[test]
    fn the_shorter_side_shrinks_unless_it_was_put_right_already() {
        assert_eq!(corrected(7728, 5152, 1.6), (7728, 3220));
        assert_eq!(corrected(5152, 7728, 1.6), (3220, 7728));
        assert_eq!(corrected(7728, 3220, 1.6), (7728, 3220));
        assert_eq!(corrected(7728, 5152, 1.0), (7728, 5152));
    }

    #[test]
    fn what_the_user_says_wins_over_the_name() {
        let drive = a_drive();
        assert_eq!(read(drive.path()).unwrap().ratio(SIRUI), 1.6);
        give(drive.path(), SIRUI, 1.0).unwrap();
        give(drive.path(), "Old\u{a0}projector", 1.501).unwrap();
        let lenses = read(drive.path()).unwrap();
        assert_eq!(lenses.ratio(SIRUI), 1.0);
        assert_eq!(lenses.ratio("Old\u{a0}projector"), 1.5);
        assert_eq!(lenses.ratio("another"), 1.0);
    }

    #[test]
    fn two_copies_know_the_same_ratios() {
        let (here, there) = (a_drive(), a_drive());
        give(here.path(), "one", 1.33).unwrap();
        give(there.path(), "one", 2.0).unwrap();
        give(there.path(), "two", 1.5).unwrap();
        merge(here.path(), there.path()).unwrap();
        for root in [here.path(), there.path()] {
            let lenses = read(root).unwrap();
            assert_eq!((lenses.ratio("one"), lenses.ratio("two")), (1.33, 1.5));
        }
    }
}
