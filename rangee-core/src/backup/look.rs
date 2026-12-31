//! Looks at the photos of a backup without bringing it back. What tells an
//! album, its texts and its small pictures, is brought and kept readable on
//! this computer; a photo itself only comes when it is asked for. Nothing is
//! ever sent.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    Backup, BackupEvent, List, Listed, NOT_THERE, One, Restorable, stays_inside, unreadable,
};
use crate::copy::remove_empty_incoming;
use crate::folder_db::{FileRecord, FolderDb, write_atomically};
use crate::hash::to_hex;
use crate::thumbs::ThumbStore;
use crate::xmp::Annotations;
use crate::{Error, Result};

/// What rangée keeps of an album beside its photos.
const TEXTS: &str = ".rangee/folder.db";
const PICTURES: &str = ".rangee/thumbs.db";
/// Which of these an album kept here was made from.
const MADE_FROM: &str = "MADE_FROM";
const ALBUMS: &str = "albums";

/// A photo of a backup.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// Its files, the one to look at first. None is empty.
    pub files: Vec<FileRecord>,
    pub said: Annotations,
    /// The names of those of its files the store does not hold.
    pub lacking: Vec<String>,
}

/// A backup as it was made one day.
pub struct Look {
    list: List,
    /// The contents it tells of that the store does not hold.
    lacking: HashSet<String>,
    /// Where what was brought is kept: a folder for this backup alone.
    kept: PathBuf,
}

/// The days that can be looked at without the store, the last one at the
/// end, named as [`Backup::lists`] does.
pub fn days_kept(kept: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(kept) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io(kept))?,
    };
    let mut days = Vec::new();
    for entry in entries {
        let name = entry.map_err(Error::io(kept))?.file_name();
        let day = name.to_str().and_then(|name| name.strip_suffix(".json"));
        days.extend(day.map(str::to_string));
    }
    days.sort();
    Ok(days)
}

/// Deletes all that was kept of a backup on this computer.
pub fn forget(kept: &Path) -> Result<()> {
    match fs::remove_dir_all(kept) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(kept)(error)),
        _ => Ok(()),
    }
}

/// The folder that stands for one of the drive, whatever that is called.
fn stands_for(folder: &str) -> String {
    to_hex(&Sha256::digest(folder)[..16])
}

impl Look {
    /// Asks the store for the list of one of [`Backup::lists`], and keeps
    /// it.
    pub fn at(backup: &Backup, day: &str, kept: &Path) -> Result<Look> {
        if day.contains('/') || !stays_inside(day) {
            return Err(unreadable(day));
        }
        let list = backup.list(day)?;
        let held = backup.held()?;
        let told = list.folders.values().flatten();
        let lacking: HashSet<String> = told
            .filter(|file| !held.contains(&backup.object_of(&file.sha256)))
            .map(|file| file.sha256.clone())
            .collect();
        fs::create_dir_all(kept).map_err(Error::io(kept))?;
        let list_text = String::from_utf8(list.write()).map_err(|_| unreadable(day))?;
        let text = json!({ "list": list_text, "lacking": lacking }).to_string();
        write_atomically(&kept.join(format!("{day}.json")), &text)?;
        Ok(Look {
            list,
            lacking,
            kept: kept.to_path_buf(),
        })
    }

    /// The same without the store, for one of [`days_kept`].
    pub fn at_kept(day: &str, kept: &Path) -> Result<Look> {
        let path = kept.join(format!("{day}.json"));
        let text = fs::read(&path).map_err(Error::io(&path))?;
        let read = || {
            let value: Value = serde_json::from_slice(&text).ok()?;
            let lacking = value["lacking"].as_array()?.iter();
            Some(Look {
                list: List::parse(value["list"].as_str()?.as_bytes())?,
                lacking: lacking
                    .map(|sha256| sha256.as_str().map(str::to_string))
                    .collect::<Option<_>>()?,
                kept: kept.to_path_buf(),
            })
        };
        read().ok_or_else(|| unreadable(day))
    }

    /// When the backup was made.
    pub fn when(&self) -> &str {
        &self.list.when
    }

    fn is_there(&self, file: &Listed) -> bool {
        !self.lacking.contains(&file.sha256)
    }

    /// Its albums, those filed by day first.
    pub fn albums(&self) -> Vec<Restorable> {
        self.list.restorable(|file| self.is_there(file))
    }

    /// A file of a folder, as the list tells it.
    fn listed(&self, folder: &str, name: &str) -> Option<&Listed> {
        let files = self.list.folders.get(folder)?;
        files.iter().find(|file| file.name == name)
    }

    fn album_dir(&self, folder: &str) -> PathBuf {
        self.kept.join(ALBUMS).join(stands_for(folder))
    }

    /// The files that tell an album, those the store holds, and what they
    /// are recognised by.
    fn made_from(&self, folder: &str) -> (Vec<&Listed>, String) {
        let files: Vec<&Listed> = [TEXTS, PICTURES]
            .into_iter()
            .filter_map(|name| self.listed(folder, name))
            .filter(|file| self.is_there(file))
            .collect();
        let sums: Vec<&str> = files.iter().map(|file| file.sha256.as_str()).collect();
        let sums = sums.join("\n");
        (files, sums)
    }

    /// Whether a folder of photos can be shown without the store.
    pub fn is_kept(&self, folder: &str) -> bool {
        let read = fs::read_to_string(self.album_dir(folder).join(MADE_FROM));
        read.is_ok_and(|made_from| made_from == self.made_from(folder).1)
    }

    /// Brings what tells a folder of photos, unless it is kept already, in
    /// place of what another day told of it. Whether it is there: not when
    /// it was stopped.
    pub fn bring(
        &self,
        backup: &Backup,
        folder: &str,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<bool> {
        if self.is_kept(folder) {
            return Ok(true);
        }
        let (files, made_from) = self.made_from(folder);
        if files.first().is_none_or(|file| file.name != TEXTS) {
            return Err(Error::Backup(format!("{folder}: {NOT_THERE}")));
        }
        on_event(BackupEvent::ToDo {
            files: files.len(),
            bytes: files.iter().map(|file| file.size).sum(),
        });
        let there = self.album_dir(folder);
        let coming = there.with_extension("new");
        forget(&coming)?;
        fs::create_dir_all(&coming).map_err(Error::io(&coming))?;
        for file in files {
            match backup.restore_one(file, &coming, cancel, on_event)? {
                One::Sent => {}
                One::Failed(why) => {
                    forget(&coming)?;
                    return Err(Error::Backup(format!("{folder}/{}: {why}", file.name)));
                }
                One::Stopped => {
                    forget(&coming)?;
                    return Ok(false);
                }
            }
        }
        remove_empty_incoming(&coming).map_err(Error::io(&coming))?;
        write_atomically(&coming.join(MADE_FROM), &made_from)?;
        forget(&there)?;
        fs::rename(&coming, &there).map_err(Error::io(&there))?;
        Ok(true)
    }

    /// Where a folder of photos was brought. Opened before, its databases
    /// would be made, empty.
    fn brought(&self, folder: &str) -> Result<PathBuf> {
        match self.is_kept(folder) {
            true => Ok(self.album_dir(folder)),
            false => Err(Error::Backup(format!("{folder} was not brought yet"))),
        }
    }

    /// The photos of a folder that was brought, in the order they were
    /// taken. Those in its trash are left out.
    pub fn photos(&self, folder: &str) -> Result<Vec<Photo>> {
        // An earlier rangée may have written it.
        let texts = FolderDb::open_or_create(&self.brought(folder)?)?;
        let mut said: BTreeMap<String, Annotations> = texts
            .annotations()?
            .into_iter()
            .map(|one| (one.stem, one.annotations))
            .collect();
        let mut photos: Vec<Photo> = texts
            .files_by_photo()?
            .into_iter()
            .map(|files| Photo {
                said: said.remove(&files[0].stem).unwrap_or_default(),
                lacking: files
                    .iter()
                    .filter(|file| {
                        let listed = self.listed(folder, &file.name);
                        !listed.is_some_and(|listed| self.is_there(listed))
                    })
                    .map(|file| file.name.clone())
                    .collect(),
                files,
            })
            .collect();
        photos.sort_by(|a, b| {
            let order =
                |photo: &Photo| (photo.files[0].taken_at.clone(), photo.files[0].stem.clone());
            order(a).cmp(&order(b))
        });
        Ok(photos)
    }

    /// The small pictures of a folder that was brought, by the name of their
    /// photo; empty for one that has none.
    pub fn pictures(&self, folder: &str) -> Result<Vec<(String, Vec<u8>)>> {
        ThumbStore::open_or_create(&self.brought(folder)?)?.all()
    }

    /// Brings one file of a photo to the folder `to`, checked, unless it is
    /// there already, and tells where it is. `None` when it was stopped.
    pub fn file(
        &self,
        backup: &Backup,
        folder: &str,
        name: &str,
        to: &Path,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<Option<PathBuf>> {
        let listed = self.listed(folder, name);
        let Some(file) = listed.filter(|file| self.is_there(file)) else {
            return Err(Error::Backup(format!("{name}: {NOT_THERE}")));
        };
        if !stays_inside(name) {
            return Err(unreadable(name));
        }
        // Two albums may have a photo of the same name.
        let dir = to.join(stands_for(folder));
        let path = dir.join(name);
        // Only files proven whole are ever at their place.
        if path.exists() {
            return Ok(Some(path));
        }
        fs::create_dir_all(&dir).map_err(Error::io(&dir))?;
        on_event(BackupEvent::ToDo {
            files: 1,
            bytes: file.size,
        });
        let brought = backup.restore_one(file, &dir, cancel, on_event)?;
        remove_empty_incoming(&dir).map_err(Error::io(&dir))?;
        match brought {
            One::Sent => Ok(Some(path)),
            One::Failed(why) => Err(Error::Backup(format!("{name}: {why}"))),
            One::Stopped => Ok(None),
        }
    }
}
