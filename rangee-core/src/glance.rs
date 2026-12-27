//! What a drive or a card holds, at a glance: a few previews, its dates and
//! its room. Reads a handful of files, never the whole content.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::library_db::Library;
use crate::metadata::{Thumbnail, read_taken_at, read_thumbnail};
use crate::platform::{available_space, total_space};
use crate::scan::{DCIM, Kind};
use crate::{Error, Result};

const LATEST_COVERS: usize = 3;
/// How many photos stand for a drive or a card, when it holds that many.
pub(crate) const COVERS: usize = 4;

/// Adds photos from `more` to `covers` until there are `COVERS` of them. A
/// photo already there is not added again, were it by its other file (the
/// raw file of a JPEG).
pub(crate) fn fill_covers(covers: &mut Vec<PathBuf>, more: impl IntoIterator<Item = PathBuf>) {
    let photo = |file: &Path| file.with_extension("").to_string_lossy().to_lowercase();
    for file in more {
        if covers.len() >= COVERS {
            break;
        }
        if !covers.iter().any(|cover| photo(cover) == photo(&file)) {
            covers.push(file);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Glance {
    /// Previews of the latest photos of the three latest albums or folders,
    /// then of the oldest photo, then of other recent photos when that makes
    /// fewer than four. Photos without a preview are left out.
    pub covers: Vec<Thumbnail>,
    /// Month of the oldest photo, as `2018-04`.
    pub oldest_month: Option<String>,
    /// Day of the latest photo, as `2026-08-12`.
    pub latest_day: Option<String>,
    /// Size of the file system, and what can still be written on it.
    pub total: u64,
    pub free: u64,
    /// Albums and photos of a drive; a card is not counted.
    pub contents: Option<(usize, u64)>,
    /// The library a drive holds a copy of; a card holds none.
    pub library: Option<String>,
}

fn covers_of(files: &[PathBuf]) -> Result<Vec<Thumbnail>> {
    let mut covers = Vec::new();
    for file in files {
        covers.extend(read_thumbnail(file).map_err(Error::io(file))?);
    }
    Ok(covers)
}

/// The previews that stand for the photos an online storage holds of a
/// library.
pub fn covers_among(library: &Library, held: &HashSet<u64>) -> Result<Vec<Thumbnail>> {
    covers_of(&library.cover_files_among(held)?)
}

fn room(root: &Path) -> Result<(u64, u64)> {
    Ok((
        total_space(root).map_err(Error::io(root))?,
        available_space(root).map_err(Error::io(root))?,
    ))
}

/// A drive, from its master database and four of its photos.
pub fn drive_glance(root: &Path) -> Result<Glance> {
    let library = Library::open_or_create(root)?;
    let range = library.date_range()?;
    let (total, free) = room(root)?;
    Ok(Glance {
        covers: covers_of(&library.cover_files()?)?,
        // Dates are stored as `2026-08-12T20:22:40`.
        oldest_month: range.as_ref().map(|(oldest, _)| oldest[..7].to_string()),
        latest_day: range.as_ref().map(|(_, latest)| latest[..10].to_string()),
        total,
        free,
        contents: Some((
            library.album_names()?.len(),
            library.albums()?.iter().map(|album| album.photos).sum(),
        )),
        library: Some(library.identity().library.clone()),
    })
}

/// The photos of one folder of a card, sorted by name.
fn photos_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut photos = Vec::new();
    for entry in fs::read_dir(folder).map_err(Error::io(folder))? {
        let entry = entry.map_err(Error::io(folder))?;
        let is_photo = entry
            .file_name()
            .to_str()
            .is_some_and(|name| Kind::of(name) != Kind::Other);
        if is_photo && entry.file_type().map_err(Error::io(folder))?.is_file() {
            photos.push(entry.path());
        }
    }
    photos.sort();
    Ok(photos)
}

/// A card, from the names of its folders and four of its photos. Cameras
/// number folders and files as they shoot, so names stand for dates here:
/// reading every date would take as long as scanning the card.
pub fn card_glance(card_root: &Path) -> Result<Glance> {
    let dcim = card_root.join(DCIM);
    let mut folders = Vec::new();
    for entry in fs::read_dir(&dcim).map_err(Error::io(&dcim))? {
        let entry = entry.map_err(Error::io(&dcim))?;
        if entry.file_type().map_err(Error::io(&dcim))?.is_dir() {
            folders.push(entry.path());
        }
    }
    folders.sort();
    let mut filled = Vec::new();
    for folder in &folders {
        let photos = photos_in(folder)?;
        if !photos.is_empty() {
            filled.push(photos);
        }
    }

    let oldest = filled.first().and_then(|photos| photos.first());
    let latest = filled.last().and_then(|photos| photos.last());
    let mut cover_files: Vec<PathBuf> = filled
        .iter()
        .rev()
        .take(LATEST_COVERS)
        .filter_map(|photos| photos.last().cloned())
        .collect();
    cover_files.extend(oldest.cloned());
    fill_covers(
        &mut cover_files,
        filled
            .iter()
            .rev()
            .flat_map(|photos| photos.iter().rev().cloned()),
    );

    let taken = |file: Option<&PathBuf>, format: &str| -> Result<Option<String>> {
        let Some(file) = file else {
            return Ok(None);
        };
        let taken_at = read_taken_at(file).map_err(Error::io(file))?;
        Ok(taken_at.map(|taken_at| taken_at.format(format).to_string()))
    };
    let (total, free) = room(card_root)?;
    Ok(Glance {
        covers: covers_of(&cover_files)?,
        oldest_month: taken(oldest, "%Y-%m")?,
        latest_day: taken(latest, "%Y-%m-%d")?,
        total,
        free,
        contents: None,
        library: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_filled_up_to_four_with_other_photos() {
        let files = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let mut covers = files(&["a/9.RAF", "a/1.JPG"]);
        fill_covers(
            &mut covers,
            files(&["a/9.JPG", "a/8.JPG", "a/8.RAF", "a/7.JPG", "a/6.JPG"]),
        );
        // 9.JPG and 8.RAF are photos already there.
        assert_eq!(covers, files(&["a/9.RAF", "a/1.JPG", "a/8.JPG", "a/7.JPG"]));

        let mut few = files(&["a/2.JPG", "a/1.JPG"]);
        fill_covers(&mut few, files(&["a/2.JPG", "a/1.JPG"]));
        assert_eq!(few.len(), 2);
    }
}
