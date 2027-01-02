//! Looks at the photos of a backup without bringing it back. What tells an
//! album, its texts and its small pictures, is brought and kept readable on
//! this computer; a photo itself only comes when it is asked for. Nothing is
//! ever sent.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    Backup, BackupEvent, Day, List, Listed, NOT_THERE, One, Restorable, stays_inside, unreadable,
};
use crate::copy::remove_empty_incoming;
use crate::elsewhere::refuse_name_elsewhere;
use crate::folder_db::{
    FileRecord, FolderDb, RANGEE_DIR, TRASH_DIR, has_folder_db, write_atomically,
};
use crate::hash::to_hex;
use crate::import::ensure_space;
use crate::library_db::{AlbumTarget, KnownThere, Library, unix_seconds};
use crate::lock;
use crate::names::{EXPORT_DIRS, file_part, is_export_of, with_slashes};
use crate::platform::available_space;
use crate::sync::album_of;
use crate::thumbs::ThumbStore;
use crate::xmp::{Annotations, sidecar_name};
use crate::{Error, Result};

/// What rangée keeps of an album beside its photos.
const TEXTS: &str = ".rangee/folder.db";
const PICTURES: &str = ".rangee/thumbs.db";
/// Which of these an album kept here was made from.
const MADE_FROM: &str = "MADE_FROM";
const ALBUMS: &str = "albums";
/// Ends the name of a day whose list is where an earlier rangée put them.
const ALONE: &str = " alone";

/// Where photos wait until they are whole, under the `.rangee` folder of
/// the drive they come back to: an album never holds half of one.
const COMING_BACK_DIR: &str = "coming-back";

/// Why a photo does not come back to its album.
pub const NAME_TAKEN: &str = "another photo of its album has this name";

/// A photo of a backup.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// Its files, the one to look at first. None is empty.
    pub files: Vec<FileRecord>,
    pub said: Annotations,
    /// The names of those of its files the store does not hold.
    pub lacking: Vec<String>,
}

/// What bringing photos back to their albums did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BroughtBack {
    /// The photos that are in their album again.
    pub photos: usize,
    /// Those that were on the drive already, in this album or another.
    pub already: usize,
    /// The place of each file that did not come, with why.
    pub failed: Vec<(String, String)>,
    pub stopped: bool,
}

/// A photo to download: its files, and those that go with them.
struct Coming<'a> {
    photo: Photo,
    files: Vec<&'a Listed>,
    beside: Vec<&'a Listed>,
}

/// What is to be done for photos to come back.
#[derive(Default)]
struct Plan<'a> {
    /// Files the drive tells of and lost, with the folder and the name each
    /// is to have again.
    lost: Vec<Vec<(PathBuf, Listed)>>,
    /// Photos in the trash of their album: nothing is to be downloaded.
    trashed: Vec<(AlbumTarget, Vec<String>)>,
    /// By folder of the backup.
    coming: Vec<(&'a str, Vec<Coming<'a>>)>,
}

/// A backup of a library as it was made one day.
pub struct Look {
    list: List,
    /// The contents it tells of that the store does not hold.
    lacking: HashSet<String>,
    /// Where what was brought is kept: a folder for the backups of this
    /// library alone.
    kept: PathBuf,
}

/// The days that can be looked at without the store, the last one at the
/// end, as [`Backup::lists`] tells them.
pub fn days_kept(kept: &Path) -> Result<Vec<Day>> {
    let entries = match fs::read_dir(kept) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io(kept))?,
    };
    let mut days = Vec::new();
    for entry in entries {
        let folder = entry.map_err(Error::io(kept))?.path();
        let library = folder.file_name().and_then(|name| name.to_str());
        let Some(library) = library.filter(|_| folder.is_dir()) else {
            continue;
        };
        for entry in fs::read_dir(&folder).map_err(Error::io(&folder))? {
            let name = entry.map_err(Error::io(&folder))?.file_name();
            let stem = name.to_str().and_then(|name| name.strip_suffix(".json"));
            let Some((when, alone)) = stem.map(|stem| match stem.strip_suffix(ALONE) {
                Some(when) => (when, true),
                None => (stem, false),
            }) else {
                continue;
            };
            days.push(Day {
                when: when.to_string(),
                library: library.to_string(),
                alone,
            });
        }
    }
    days.sort();
    Ok(days)
}

fn kept_as(day: &Day, kept: &Path) -> PathBuf {
    let alone = if day.alone { ALONE } else { "" };
    kept.join(&day.library)
        .join(format!("{}{alone}.json", day.when))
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
    /// Asks the store for the lists of some of [`Backup::lists`], and keeps
    /// them.
    pub fn at(backup: &Backup, days: &[Day], kept: &Path) -> Result<Vec<Look>> {
        let held = backup.held()?;
        let looks = days.iter().map(|day| Look::of(backup, day, &held, kept));
        looks.collect()
    }

    fn of(backup: &Backup, day: &Day, held: &HashSet<String>, kept: &Path) -> Result<Look> {
        let list = backup.list(day)?;
        let told = list.folders.values().flatten();
        let lacking: HashSet<String> = told
            .filter(|file| !held.contains(&backup.object_of(&file.sha256)))
            .map(|file| file.sha256.clone())
            .collect();
        let folder = kept.join(&day.library);
        fs::create_dir_all(&folder).map_err(Error::io(&folder))?;
        let list_text = String::from_utf8(list.write()).map_err(|_| unreadable(&day.when))?;
        let text = json!({ "list": list_text, "lacking": lacking }).to_string();
        write_atomically(&kept_as(day, kept), &text)?;
        Ok(Look {
            list,
            lacking,
            kept: folder,
        })
    }

    /// The same without the store, for one of [`days_kept`].
    pub fn at_kept(day: &Day, kept: &Path) -> Result<Look> {
        let path = kept_as(day, kept);
        let text = fs::read(&path).map_err(Error::io(&path))?;
        let read = || {
            let value: Value = serde_json::from_slice(&text).ok()?;
            let lacking = value["lacking"].as_array()?.iter();
            Some(Look {
                list: List::parse(value["list"].as_str()?.as_bytes())?,
                lacking: lacking
                    .map(|sha256| sha256.as_str().map(str::to_string))
                    .collect::<Option<_>>()?,
                kept: kept.join(&day.library),
            })
        };
        read().ok_or_else(|| unreadable(&day.when))
    }

    /// When the backup was made.
    pub fn when(&self) -> &str {
        &self.list.when
    }

    /// The library it is of.
    pub fn library(&self) -> &str {
        &self.list.library
    }

    /// What its drive is called, if the backup tells.
    pub fn drive(&self) -> Option<&str> {
        self.list.drive.as_deref()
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
        // Two albums may have a photo of the same name, and two drives a
        // folder of the same name.
        let dir = to.join(&self.list.library).join(stands_for(folder));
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

    /// Puts photos of this backup back in their albums on the drive of
    /// `library`, with their raw files and all that was known of them, each
    /// file checked. `wanted` tells the names of the photos, by folder of
    /// the backup; these folders were brought. An album that is no longer
    /// there is made again. A photo the drive holds already is left alone,
    /// and one in the trash of its album leaves it.
    ///
    /// Stopped or cut short, the photos that were whole by then are back.
    pub fn bring_back(
        &self,
        backup: &Backup,
        library: &mut Library,
        wanted: &BTreeMap<String, Vec<String>>,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<BroughtBack> {
        lock::refuse(library.root())?;
        let mut report = BroughtBack::default();
        let plan = self.plan(library, wanted, &mut report)?;
        for (place, why) in &report.failed {
            on_event(BackupEvent::Failed(place, why));
        }
        let lost = plan.lost.iter().flatten().map(|(_, file)| file);
        let coming = plan.coming.iter().flat_map(|(_, photos)| photos);
        let coming = coming.flat_map(|one| one.files.iter().chain(&one.beside).copied());
        let sizes: Vec<u64> = lost.chain(coming).map(|file| file.size).collect();
        let bytes = sizes.iter().sum();
        let root = library.root().to_path_buf();
        ensure_space(bytes, available_space(&root).map_err(Error::io(&root))?)?;
        on_event(BackupEvent::ToDo {
            files: sizes.len(),
            bytes,
        });
        for (album, stems) in &plan.trashed {
            let moved = library.restore_photos(album, stems)?;
            report.photos += moved.moved;
            taken(&mut report, &album.relative_path(), moved.kept, on_event);
        }
        for files in &plan.lost {
            let mut whole = true;
            for (dir, file) in files {
                let place = dir.join(&file.name).display().to_string();
                whole &= fetch(backup, file, dir, &place, cancel, on_event, &mut report)?;
                remove_empty_incoming(dir).map_err(Error::io(dir))?;
            }
            if report.stopped {
                return Ok(report);
            }
            report.photos += usize::from(whole);
        }
        for (folder, photos) in &plan.coming {
            self.bring_folder_back(
                backup,
                library,
                folder,
                photos,
                cancel,
                on_event,
                &mut report,
            )?;
            if report.stopped {
                break;
            }
        }
        Ok(report)
    }

    /// Sorts the photos wanted by what is to be done of each.
    fn plan<'a>(
        &'a self,
        library: &Library,
        wanted: &'a BTreeMap<String, Vec<String>>,
        report: &mut BroughtBack,
    ) -> Result<Plan<'a>> {
        let mut plan = Plan::default();
        for (folder, stems) in wanted {
            let stems: HashSet<String> = stems.iter().map(|stem| stem.to_lowercase()).collect();
            let trashed = trashed_of(library, folder)?;
            let mut coming = Vec::new();
            for photo in self.photos(folder)? {
                if !stems.contains(&photo.files[0].stem.to_lowercase()) {
                    continue;
                }
                let mut files = Vec::new();
                let mut lacking = Vec::new();
                for record in &photo.files {
                    let listed = self.listed(folder, &record.name);
                    match listed.filter(|file| self.is_there(file)) {
                        Some(file) => files.push(file),
                        None => lacking.push(format!("{folder}/{}", record.name)),
                    }
                }
                if let Some(lost) = lost_of(library, &photo, &files)? {
                    match lost.is_empty() {
                        true => report.already += 1,
                        false => plan.lost.push(lost),
                    }
                    continue;
                }
                let in_trash = |(_, file): &&(AlbumTarget, FileRecord)| {
                    photo.files.iter().any(|own| own.sha256 == file.sha256)
                };
                if let Some((album, file)) = trashed.iter().find(in_trash) {
                    plan.trashed.push((album.clone(), vec![file.stem.clone()]));
                    continue;
                }
                let lacking = lacking.into_iter();
                report
                    .failed
                    .extend(lacking.map(|place| (place, NOT_THERE.to_string())));
                if !files.is_empty() {
                    let beside = self.beside(folder, &photo);
                    coming.push(Coming {
                        photo,
                        files,
                        beside,
                    });
                }
            }
            if !coming.is_empty() {
                plan.coming.push((folder, coming));
            }
        }
        Ok(plan)
    }

    /// The files of a folder that go with a photo: its XMP files, and the
    /// copies other software exported.
    fn beside(&self, folder: &str, photo: &Photo) -> Vec<&Listed> {
        let stem = &photo.files[0].stem;
        let mut names = vec![sidecar_name(stem)];
        names.extend(photo.files.iter().map(|file| sidecar_name(&file.name)));
        let exported = |name: &str| {
            EXPORT_DIRS
                .iter()
                .any(|dir| name.rsplit_once('/').is_some_and(|(of, _)| of == *dir))
                && is_export_of(stem, file_part(name))
        };
        let files = self.list.folders.get(folder).into_iter().flatten();
        files
            .filter(|file| names.contains(&file.name) || exported(&file.name))
            .filter(|file| self.is_there(file) && stays_inside(&file.name))
            .collect()
    }

    /// Downloads photos of a folder beside the albums of the drive, then
    /// moves them to theirs as photos of any album are moved.
    #[allow(clippy::too_many_arguments)]
    fn bring_folder_back(
        &self,
        backup: &Backup,
        library: &mut Library,
        folder: &str,
        photos: &[Coming],
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
        report: &mut BroughtBack,
    ) -> Result<()> {
        // Before anything is downloaded.
        if let Some(name) = album_of(folder)
            && library.folders_of_album(&name)?.is_empty()
        {
            let files = photos.iter().flat_map(|coming| &coming.photo.files);
            let files: Vec<KnownThere> = files.map(KnownThere::from).collect();
            refuse_name_elsewhere(library, &name, &files)?;
        }
        let waiting = library.root().join(RANGEE_DIR).join(COMING_BACK_DIR);
        // What an earlier one, cut short, left there.
        forget(&waiting)?;
        fs::create_dir_all(&waiting).map_err(Error::io(&waiting))?;
        let mut held = FolderDb::open_or_create(&waiting)?;
        let thumbs = ThumbStore::open_or_create(&waiting)?;
        let mut small: BTreeMap<String, Vec<u8>> = self.pictures(folder)?.into_iter().collect();
        let mut stems = Vec::new();
        let mut fetched = Ok(());
        for coming in photos {
            let mut one = || -> Result<bool> {
                let mut whole = Vec::new();
                for file in coming.files.iter().chain(&coming.beside) {
                    let place = format!("{folder}/{}", file.name);
                    if !stays_inside(&place) {
                        return Err(unreadable(&place));
                    }
                    if fetch(backup, file, &waiting, &place, cancel, on_event, report)? {
                        whole.push(file.name.as_str());
                    }
                    if report.stopped {
                        return Ok(false);
                    }
                }
                let files = coming.photo.files.iter();
                let mut any = false;
                for record in files.filter(|record| whole.contains(&record.name.as_str())) {
                    let path = waiting.join(&record.name);
                    // Read from the drive: its file system may keep a
                    // coarser time.
                    let modified = fs::metadata(&path)
                        .and_then(|metadata| metadata.modified())
                        .map_err(Error::io(&path))?;
                    held.insert_file(&FileRecord {
                        mtime: unix_seconds(modified),
                        verified_at: None,
                        // It comes back to stay.
                        marked: false,
                        ..record.clone()
                    })?;
                    any = true;
                }
                Ok(any)
            };
            match one() {
                Ok(true) => {
                    let stem = coming.photo.files[0].stem.clone();
                    if let Some(jpeg) = small.remove(&stem) {
                        thumbs.put(&stem, &jpeg)?;
                    }
                    stems.push(stem);
                }
                Ok(false) if report.stopped => break,
                Ok(false) => {}
                // Those that are whole are not lost for that.
                Err(error) => {
                    fetched = Err(error);
                    break;
                }
            }
        }
        if !stems.is_empty() {
            held.take_known(&self.brought(folder)?, &stems)?;
            held.unmarked_now(&stems)?;
            let album = album_of(folder);
            let moved = library.take_photos_of(&waiting, &mut held, &stems, album.as_deref())?;
            report.photos += moved.moved;
            taken(report, folder, moved.kept, on_event);
        }
        drop((held, thumbs));
        forget(&waiting)?;
        fetched
    }
}

/// Tells the photos whose name another one has.
fn taken(
    report: &mut BroughtBack,
    folder: &str,
    stems: Vec<String>,
    on_event: &mut dyn FnMut(BackupEvent),
) {
    for stem in stems {
        let place = format!("{folder}/{stem}");
        on_event(BackupEvent::Failed(&place, NAME_TAKEN));
        report.failed.push((place, NAME_TAKEN.to_string()));
    }
}

/// Downloads a file to a folder; tells whether it is there, whole.
fn fetch(
    backup: &Backup,
    file: &Listed,
    dir: &Path,
    place: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(BackupEvent),
    report: &mut BroughtBack,
) -> Result<bool> {
    if cancel.load(Ordering::Relaxed) {
        report.stopped = true;
        return Ok(false);
    }
    match backup.restore_one(file, dir, cancel, on_event)? {
        One::Sent => {
            on_event(BackupEvent::Done(place));
            return Ok(true);
        }
        One::Failed(why) => {
            on_event(BackupEvent::Failed(place, &why));
            report.failed.push((place.to_string(), why));
        }
        One::Stopped => report.stopped = true,
    }
    Ok(false)
}

/// Of a photo the drive holds, its files that are to be put back where the
/// drive says they are: someone deleted them without rangée. `None` when
/// the drive holds no such photo.
fn lost_of(
    library: &Library,
    photo: &Photo,
    held: &[&Listed],
) -> Result<Option<Vec<(PathBuf, Listed)>>> {
    let mut is_known = false;
    let mut lost = Vec::new();
    for record in &photo.files {
        for known in library.find_by_size(record.size)? {
            // Of an album that went whole, nothing is known.
            let dir = known
                .path
                .ancestors()
                .skip(1)
                .find(|dir| has_folder_db(dir));
            let Some(dir) = dir.filter(|_| known.sha256 == record.sha256) else {
                continue;
            };
            is_known = true;
            if !known.path.exists()
                && let Some(file) = held.iter().find(|file| file.sha256 == record.sha256)
                && let Ok(name) = known.path.strip_prefix(dir)
                && let Some(name) = with_slashes(name)
            {
                let file = Listed {
                    name,
                    ..(*file).clone()
                };
                lost.push((dir.to_path_buf(), file));
            }
        }
    }
    Ok(is_known.then_some(lost))
}

/// The files in the trash of the album a folder of the backup is of, as the
/// drive has this album now.
fn trashed_of(library: &Library, folder: &str) -> Result<Vec<(AlbumTarget, FileRecord)>> {
    let albums = match album_of(folder) {
        Some(name) => library.folders_of_album(&name)?,
        None => AlbumTarget::from_relative_path(folder)
            .into_iter()
            .collect(),
    };
    let mut trashed = Vec::new();
    for album in albums {
        let dir = library.album_dir(&album);
        if !has_folder_db(&dir) {
            continue;
        }
        let trash = dir.join(RANGEE_DIR).join(TRASH_DIR);
        let files = FolderDb::open_or_create(&dir)?.trashed()?;
        let files = files.into_iter().map(|file| file.record);
        trashed.extend(
            files
                .filter(|file| trash.join(&file.name).exists())
                .map(|file| (album.clone(), file)),
        );
    }
    Ok(trashed)
}
