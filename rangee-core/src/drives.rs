//! The drives that are open, asked together: each answers for what it holds,
//! and a photo is told by its drive as well as by its folder and its name.
//! Two drives may hold files of the same name in folders of the same name,
//! those filed by day at least.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{NaiveDate, TimeDelta};

use crate::albums::TrashedPhoto;
use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, has_folder_db};
use crate::lens_check::{Doubt, KnownLens};
use crate::library_db::{
    AlbumInfo, AlbumTarget, Borrowable, FaceSet, InTrash, Levelled, Library, ListedFace, MapPhoto,
    NamedPerson, People, PhotoFace, PhotoRow, PositionChoice, Ranked, Whereabouts, discover_albums,
};
use crate::places::{PlaceKey, PlaceName};
use crate::publish::Published;
use crate::search::Search;
use crate::tally::Counts;
use crate::xmp::Annotations;

/// What Linux, Windows, macOS or a network storage put by themselves at the
/// root of a disk where the user keeps nothing, in lowercase.
const OF_THE_SYSTEM: [&str; 20] = [
    "lost+found",
    ".trash",
    ".directory",
    ".snapshots",
    "system volume information",
    "$recycle.bin",
    "recycler",
    "desktop.ini",
    "thumbs.db",
    ".trashes",
    ".ds_store",
    ".spotlight-v100",
    ".fseventsd",
    ".temporaryitems",
    ".documentrevisions-v100",
    ".volumeicon.icns",
    ".apdisk",
    "@eadir",
    "#recycle",
    "#snapshot",
];

/// Checks that a new drive can be started in the folder at `root`: it holds
/// nothing, and is in no other drive.
pub fn can_start_in(root: &Path) -> Result<()> {
    in_no_library(root)?;
    holds_nothing(root)
}

/// Whether the folder at `root`, that lost the list of its albums, is a drive
/// all the same: opening it makes that list again.
pub fn was_a_drive(root: &Path) -> Result<bool> {
    let hidden = root.join(RANGEE_DIR);
    if hidden.is_dir() && !has_folder_db(root) {
        return Ok(true);
    }
    // An album over several years is at the root too, but so may be a whole
    // other drive: only the folders of years tell.
    let in_a_year = |album: &AlbumTarget| {
        let path = album.relative_path();
        let first = path.split('/').next().unwrap_or_default();
        first.len() == 4 && first.bytes().all(|byte| byte.is_ascii_digit())
    };
    Ok(discover_albums(root)?.iter().any(in_a_year))
}

pub(crate) fn in_no_library(folder: &Path) -> Result<()> {
    let mut above = folder.ancestors().skip(1);
    match above.any(|above| above.join(RANGEE_DIR).is_dir()) {
        true => Err(Error::InALibrary(folder.to_path_buf())),
        false => Ok(()),
    }
}

/// Checks that the user keeps nothing in `folder`. What a system put there by
/// itself does not count: a disk just formatted holds some.
pub fn holds_nothing(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(Error::io(folder))? {
        let name = entry.map_err(Error::io(folder))?.file_name();
        let name = name.to_string_lossy().to_lowercase();
        // `._` begins the file macOS puts beside each of its own.
        let by_itself = OF_THE_SYSTEM.contains(&&*name)
            || name.starts_with(".trash-")
            || name.starts_with("._");
        if !by_itself {
            return Err(Error::NotEmpty(folder.to_path_buf()));
        }
    }
    Ok(())
}

/// A folder of photos: the drive it is on, and its path there. It reads as
/// that path.
#[derive(Clone)]
pub struct Folder {
    drive: Arc<Path>,
    path: String,
}

impl Folder {
    pub fn new(drive: impl Into<Arc<Path>>, path: impl Into<String>) -> Folder {
        Folder {
            drive: drive.into(),
            path: path.into(),
        }
    }

    /// The root of its drive.
    pub fn drive(&self) -> &Path {
        &self.drive
    }

    /// Its path on its drive.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where it is on the computer.
    pub fn dir(&self) -> PathBuf {
        self.drive.join(&self.path)
    }

    /// Another folder of the same drive.
    pub fn beside(&self, path: impl Into<String>) -> Folder {
        Folder::new(self.drive.clone(), path)
    }
}

impl Deref for Folder {
    type Target = str;

    fn deref(&self) -> &str {
        &self.path
    }
}

impl PartialEq for Folder {
    fn eq(&self, other: &Folder) -> bool {
        // Folders of one drive share its root: reading it is rarely needed.
        self.path == other.path
            && (Arc::ptr_eq(&self.drive, &other.drive) || self.drive == other.drive)
    }
}

impl Eq for Folder {}

impl Hash for Folder {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Few drives hold the same one: comparing tells them apart.
        self.path.hash(state);
    }
}

impl PartialOrd for Folder {
    fn partial_cmp(&self, other: &Folder) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Folder {
    fn cmp(&self, other: &Folder) -> std::cmp::Ordering {
        let drive = || match Arc::ptr_eq(&self.drive, &other.drive) {
            true => std::cmp::Ordering::Equal,
            false => self.drive.cmp(&other.drive),
        };
        self.path.cmp(&other.path).then_with(drive)
    }
}

impl fmt::Display for Folder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)
    }
}

impl fmt::Debug for Folder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} on {:?}", self.path, self.drive)
    }
}

/// A photo: its folder and its name there.
pub type PhotoKey = (Folder, String);

/// A face: its photo, and its rank among the faces of that photo.
pub type FaceKey = (Folder, String, usize);

struct Open {
    root: Arc<Path>,
    library: Library,
}

/// The drives that are open: one at least.
pub struct OpenDrives {
    first: Open,
    others: Vec<Open>,
}

impl From<Library> for OpenDrives {
    fn from(library: Library) -> OpenDrives {
        OpenDrives {
            first: Open::new(library),
            others: Vec::new(),
        }
    }
}

impl Open {
    fn new(library: Library) -> Open {
        Open {
            root: library.root().into(),
            library,
        }
    }

    fn folder(&self, path: impl Into<String>) -> Folder {
        Folder::new(self.root.clone(), path)
    }

    fn row(&self, photo: PhotoRow) -> PhotoRow<Folder> {
        let folder = self.folder(photo.album.as_str());
        photo.held_in(folder)
    }
}

/// The key a list of photos is sorted by, as each drive sorts its own.
fn by_folder_and_name(photo: &PhotoRow<Folder>) -> (Folder, String) {
    (photo.album.clone(), photo.stem.to_ascii_lowercase())
}

/// Adds up what several drives counted of the same thing, sorted by `order`.
fn added<K: PartialEq, O: Ord>(counts: Vec<(K, u64)>, order: impl Fn(&K) -> O) -> Vec<(K, u64)> {
    let mut counts = counts;
    counts.sort_by_cached_key(|(what, _)| order(what));
    let mut sums: Vec<(K, u64)> = Vec::with_capacity(counts.len());
    for (what, count) in counts {
        match sums
            .last_mut()
            .filter(|(last, _)| order(last) == order(&what))
        {
            Some((_, sum)) => *sum += count,
            None => sums.push((what, count)),
        }
    }
    sums
}

impl OpenDrives {
    /// Opens the drives at these roots, the first one first.
    pub fn at(roots: &[PathBuf]) -> Result<Option<OpenDrives>> {
        let mut drives: Option<OpenDrives> = None;
        for root in roots {
            let library = Library::open_or_create(root)?;
            match &mut drives {
                Some(drives) => drives.add(library),
                None => drives = Some(library.into()),
            }
        }
        Ok(drives)
    }

    /// Opens one more drive beside the others. One that is open already, or
    /// a copy of it, is replaced: an album is shown once, whatever holds it.
    pub fn add(&mut self, library: Library) {
        let one = library.identity().library.clone();
        let same = std::iter::once(&mut self.first)
            .chain(&mut self.others)
            .find(|open| open.library.identity().library == one);
        match same {
            Some(open) => *open = Open::new(library),
            None => self.others.push(Open::new(library)),
        }
    }

    /// Has the drive at `root`, if it is open, come first: the one that
    /// `importing` tells of.
    pub fn put_first(&mut self, root: &Path) {
        if let Some(place) = self.others.iter().position(|open| *open.root == *root) {
            let wanted = self.others.remove(place);
            let before = std::mem::replace(&mut self.first, wanted);
            self.others.insert(0, before);
        }
    }

    /// The drives left open once the one at `root` is closed, if any.
    pub fn without(self, root: &Path) -> Option<OpenDrives> {
        let mut left = std::iter::once(self.first)
            .chain(self.others)
            .filter(|open| *open.root != *root);
        Some(OpenDrives {
            first: left.next()?,
            others: left.collect(),
        })
    }

    /// The open drives, the first one first.
    pub fn libraries(&self) -> impl Iterator<Item = &Library> {
        self.all().map(|open| &open.library)
    }

    pub fn is_open(&self, root: &Path) -> bool {
        self.all().any(|open| *open.root == *root)
    }

    /// What the drives hold together, in numbers.
    pub fn counts(&self, language: &str) -> Result<Counts> {
        let mut all = self.importing().counts(language)?;
        if !self.several() {
            return Ok(all);
        }
        for open in &self.others {
            let more = open.library.counts(language)?;
            all.faces += more.faces;
            all.marked += more.marked;
            all.trashed += more.trashed;
            all.trashed_bytes += more.trashed_bytes;
        }
        // What two drives have in common counts once.
        let albums: HashSet<String> = self
            .each(
                |library| Ok(library.album_names()?.into_iter().collect()),
                |_, name: String| name.to_lowercase(),
            )?
            .into_iter()
            .collect();
        let lenses = self.lenses()?.into_iter().map(|(_, lens, _)| lens);
        let places = self.photos_by_place(language)?.into_iter();
        let countries = places.filter_map(|(place, _)| match place {
            Whereabouts::Named(place) => Some(place.country).filter(|name| !name.is_empty()),
            _ => None,
        });
        all.albums = albums.len();
        all.cameras = self.cameras()?.0.len();
        all.lenses = lenses.flatten().collect::<HashSet<_>>().len();
        all.countries = countries.collect::<HashSet<_>>().len();
        all.keywords = self.keywords()?.len();
        Ok(all)
    }

    fn all(&self) -> impl Iterator<Item = &Open> {
        std::iter::once(&self.first).chain(&self.others)
    }

    fn several(&self) -> bool {
        !self.others.is_empty()
    }

    /// The drive that new photos and new albums go to.
    pub fn importing(&self) -> &Library {
        &self.first.library
    }

    pub fn importing_mut(&mut self) -> &mut Library {
        &mut self.first.library
    }

    fn holding(&self, folder: &Folder) -> Result<&Library> {
        self.all()
            .find(|open| *open.root == *folder.drive)
            .map(|open| &open.library)
            .ok_or_else(|| Error::NoSuchAlbum(folder.to_string()))
    }

    /// The open library of a folder.
    pub fn holding_mut(&mut self, folder: &Folder) -> Result<&mut Library> {
        std::iter::once(&mut self.first)
            .chain(&mut self.others)
            .find(|open| *open.root == *folder.drive)
            .map(|open| &mut open.library)
            .ok_or_else(|| Error::NoSuchAlbum(folder.to_string()))
    }

    /// What each drive answers, one after the other.
    fn each<T, U>(
        &self,
        ask: impl Fn(&Library) -> Result<Vec<T>>,
        told: impl Fn(&Open, T) -> U,
    ) -> Result<Vec<U>> {
        let mut answers = Vec::new();
        for open in self.all() {
            let answer = ask(&open.library)?;
            answers.extend(answer.into_iter().map(|one| told(open, one)));
        }
        Ok(answers)
    }

    /// What each drive tells of its photos: the folder and the name of each,
    /// and something.
    fn of_photos<T>(
        &self,
        ask: impl Fn(&Library) -> Result<Vec<(String, String, T)>>,
    ) -> Result<Vec<(Folder, String, T)>> {
        self.each(ask, |open, (folder, stem, told)| {
            (open.folder(folder), stem, told)
        })
    }

    fn photos(
        &self,
        ask: impl Fn(&Library) -> Result<Vec<PhotoRow>>,
    ) -> Result<Vec<PhotoRow<Folder>>> {
        let mut photos = self.each(ask, Open::row)?;
        if self.several() {
            photos.sort_by_cached_key(by_folder_and_name);
        }
        Ok(photos)
    }

    // ----- folders ------------------------------------------------------

    /// The folders of photos, each with what it holds on all the drives.
    pub fn albums(&self) -> Result<Vec<AlbumInfo>> {
        let mut albums = self.each(Library::albums, |_, album| album)?;
        if !self.several() {
            return Ok(albums);
        }
        albums.sort_by_cached_key(|album| album.target.relative_path());
        albums.dedup_by(|next, album| {
            let same = next.target == album.target;
            if same {
                album.photos += next.photos;
                album.given += next.given;
                album.taken = match (album.taken, next.taken) {
                    (Some((from, to)), Some((first, last))) => {
                        Some((from.min(first), to.max(last)))
                    }
                    (taken, other) => taken.or(other),
                };
            }
            same
        });
        Ok(albums)
    }

    /// Where these folders of photos are: each on every drive that has it.
    pub fn folders(&self, targets: &[AlbumTarget]) -> Result<Vec<Folder>> {
        let mut folders = Vec::new();
        for open in self.all() {
            let held: HashSet<String> = open.library.album_paths()?.into_iter().collect();
            let paths = targets.iter().map(AlbumTarget::relative_path);
            folders.extend(
                paths
                    .filter(|path| held.contains(path))
                    .map(|path| open.folder(path)),
            );
        }
        Ok(folders)
    }

    pub fn folders_of_album(&self, name: &str) -> Result<Vec<AlbumTarget>> {
        self.each(|library| library.folders_of_album(name), |_, folder| folder)
    }

    // ----- photos -------------------------------------------------------

    /// The photos filed under this path, whatever the drive.
    pub fn photos_in_album(&self, path: &str) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_in_album(path))
    }

    /// The photos of one folder of one drive.
    pub fn photos_in(&self, folder: &Folder) -> Result<Vec<PhotoRow<Folder>>> {
        let photos = self.holding(folder)?.photos_in_album(folder)?;
        Ok(photos
            .into_iter()
            .map(|photo| photo.held_in(folder.clone()))
            .collect())
    }

    pub fn photos_under(&self, folder: &str) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_under(folder))
    }

    pub fn photos_newest_first(&self) -> Result<Vec<PhotoRow<Folder>>> {
        let mut photos = self.each(Library::photos_newest_first, Open::row)?;
        if self.several() {
            photos.sort_by_cached_key(|photo| std::cmp::Reverse(by_folder_and_name(photo)));
        }
        Ok(photos)
    }

    pub fn photos_in_year(&self, year: i32) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_in_year(year))
    }

    pub fn photos_in_month(&self, year: i32, month: u32) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_in_month(year, month))
    }

    pub fn photos_on_day(&self, day: NaiveDate) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_on_day(day))
    }

    pub fn photos_with_keyword(&self, word: &str) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_with_keyword(word))
    }

    pub fn photos_with_keywords(&self, words: &[String]) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_with_keywords(words))
    }

    pub fn photos_matching(&self, search: &Search) -> Result<Vec<PhotoRow<Folder>>> {
        // Who is named on one drive is not looked for under another name on
        // the others.
        let search = search.with_names(|name| {
            let named = self.each(|open| Ok(vec![open.is_named(name)?]), |_, named| named)?;
            Ok(named.contains(&true))
        })?;
        self.photos(|library| library.photos_matching(&search))
    }

    pub fn photos_taken_in(
        &self,
        language: &str,
        country: &str,
        city: Option<&str>,
        district: Option<&str>,
    ) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_taken_in(language, country, city, district))
    }

    pub fn photos_at_unnamed_places(&self, language: &str) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_at_unnamed_places(language))
    }

    pub fn photos_without_position(&self, longest: TimeDelta) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(|library| library.photos_without_position(longest))
    }

    pub fn photos_refused_a_position(&self) -> Result<Vec<PhotoRow<Folder>>> {
        self.photos(Library::photos_refused_a_position)
    }

    /// A photo borrows from those of its own drive.
    pub fn photos_that_can_borrow(
        &self,
        longest: TimeDelta,
        language: &str,
    ) -> Result<Vec<Borrowable<Folder>>> {
        let mut found = self.each(
            |library| library.photos_that_can_borrow(longest, language),
            |open, found| Borrowable {
                photo: open.row(found.photo),
                position: found.position,
                place: found.place,
            },
        )?;
        if self.several() {
            found.sort_by_cached_key(|found| by_folder_and_name(&found.photo));
        }
        Ok(found)
    }

    /// The photos that say where they were taken, each with its file.
    pub fn photos_on_map(&self, language: &str) -> Result<Vec<MapPhoto>> {
        self.each(
            |library| library.photos_on_map(language),
            |open, photo| MapPhoto {
                picture: open.root.join(&photo.picture),
                ..photo
            },
        )
    }

    // ----- what is known of photos --------------------------------------

    pub fn annotated(&self) -> Result<Vec<(Folder, String, Annotations)>> {
        self.of_photos(Library::annotated)
    }

    pub fn automatic_stars(&self) -> Result<Vec<(Folder, String, u8)>> {
        self.of_photos(Library::automatic_stars)
    }

    pub fn camera_of_photos(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::camera_of_photos)
    }

    pub fn lens_of_photos(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::lens_of_photos)
    }

    pub fn people_of_photos(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::people_of_photos)
    }

    pub fn described_by(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::described_by)
    }

    pub fn published(&self) -> Result<Vec<(Folder, String, Published)>> {
        self.of_photos(Library::published)
    }

    pub fn other_sidecars(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::other_sidecars)
    }

    pub fn exports(&self) -> Result<Vec<(Folder, String, String)>> {
        self.of_photos(Library::exports)
    }

    pub fn photos_without_contacts(&self) -> Result<Vec<(Folder, String, Option<String>)>> {
        self.of_photos(Library::photos_without_contacts)
    }

    pub fn photos_with_a_face(&self) -> Result<Vec<PhotoKey>> {
        self.each(Library::photos_with_a_face, |open, (folder, stem)| {
            (open.folder(folder), stem)
        })
    }

    pub fn photos_marked(&self) -> Result<Vec<PhotoKey>> {
        self.each(Library::photos_marked, |open, (folder, stem)| {
            (open.folder(folder), stem)
        })
    }

    pub fn photos_in_trash(&self) -> Result<InTrash<Folder>> {
        let mut all = InTrash::default();
        for open in self.all() {
            let trash = open.library.photos_in_trash()?;
            all.bytes += trash.bytes;
            let photos = trash.photos.into_iter();
            all.photos
                .extend(photos.map(|(folder, stem)| (open.folder(folder), stem)));
        }
        Ok(all)
    }

    pub fn trashed_photos(&self, folder: &Folder) -> Result<Vec<TrashedPhoto>> {
        self.holding(folder)?.trashed_photos(&target(folder)?)
    }

    pub fn trashed_thumbnail(&self, folder: &Folder, stem: &str) -> Result<Option<Vec<u8>>> {
        self.holding(folder)?
            .trashed_thumbnail(&target(folder)?, stem)
    }

    /// Where a photo was taken, as its drive knows.
    pub fn place_of(
        &self,
        folder: &Folder,
        stem: &str,
        language: &str,
    ) -> Result<Option<PlaceName>> {
        self.holding(folder)?.place_of(folder, stem, language)
    }

    /// Photos of the drive that receives imports, told with their drive.
    pub fn of_importing(&self, photos: Vec<PhotoRow>) -> Vec<PhotoRow<Folder>> {
        photos
            .into_iter()
            .map(|photo| self.first.row(photo))
            .collect()
    }

    pub fn file_sizes(&self, folder: &Folder, stem: &str) -> Result<Vec<(String, u64)>> {
        self.holding(folder)?.file_sizes(folder, stem)
    }

    pub fn text_of(&self, folder: &Folder, stem: &str) -> Result<Vec<String>> {
        self.holding(folder)?.text_of(folder, stem)
    }

    pub fn levels_in_album(&self, folder: &Folder) -> Result<HashMap<String, Levelled>> {
        self.holding(folder)?.levels_in_album(folder)
    }

    /// The groups of photos of one drive that look alike.
    pub fn alike_photos(&self, difference: u32) -> Result<Vec<Vec<PhotoKey>>> {
        self.each(
            |library| library.alike_photos(difference),
            |open, group| {
                let photos = group.into_iter();
                photos
                    .map(|(folder, stem)| (open.folder(folder), stem))
                    .collect()
            },
        )
    }

    pub fn alike_ranks(&self, difference: u32) -> Result<Vec<Ranked<Folder>>> {
        self.each(
            |library| library.alike_ranks(difference),
            |open, ranked| Ranked {
                album: open.folder(ranked.album),
                stem: ranked.stem,
                rank: ranked.rank,
                of: ranked.of,
                score: ranked.score,
            },
        )
    }

    pub fn lens_doubts(&self) -> Result<Vec<Doubt<Folder>>> {
        self.each(Library::lens_doubts, |open, doubt| Doubt {
            album: open.folder(doubt.album),
            stem: doubt.stem,
            reason: doubt.reason,
            suggested: doubt.suggested,
        })
    }

    // ----- counts -------------------------------------------------------

    pub fn years(&self) -> Result<Vec<(i32, u64)>> {
        let years = self.each(Library::years, |_, year| year)?;
        Ok(added(years, |year| *year))
    }

    pub fn months(&self) -> Result<Vec<(i32, u32, u64)>> {
        let months = self.each(Library::months, |_, (year, month, photos)| {
            ((year, month), photos)
        })?;
        let months = added(months, |month| *month).into_iter();
        Ok(months
            .map(|((year, month), photos)| (year, month, photos))
            .collect())
    }

    pub fn days(&self) -> Result<Vec<(NaiveDate, u64)>> {
        let days = self.each(Library::days, |_, day| day)?;
        Ok(added(days, |day| *day))
    }

    pub fn keywords(&self) -> Result<Vec<(String, u64)>> {
        let words = self.each(Library::keywords, |_, word| word)?;
        Ok(added(words, |word| word.to_ascii_lowercase()))
    }

    pub fn count_keywords_under<K: Eq + Hash>(
        &self,
        lines_of: impl Fn(&str) -> Vec<K>,
    ) -> Result<HashMap<K, u64>> {
        let mut counts = HashMap::new();
        for open in self.all() {
            for (line, photos) in open.library.count_keywords_under(&lines_of)? {
                *counts.entry(line).or_default() += photos;
            }
        }
        Ok(counts)
    }

    /// The cameras with their photos, and how many photos name none.
    pub fn cameras(&self) -> Result<(Vec<(String, u64)>, u64)> {
        let mut unnamed = 0;
        let mut cameras = Vec::new();
        for open in self.all() {
            let (named, others) = open.library.cameras()?;
            cameras.extend(named);
            unnamed += others;
        }
        let cameras = added(cameras, |name| (name.to_ascii_lowercase(), name.clone()));
        Ok((cameras, unnamed))
    }

    pub fn lenses(&self) -> Result<Vec<(String, Option<String>, u64)>> {
        type Pair = (String, Option<String>);
        let lenses = self.each(Library::lenses, |_, (camera, lens, photos)| {
            ((camera, lens), photos)
        })?;
        let order = |(camera, lens): &Pair| {
            let lower = |name: &String| name.to_ascii_lowercase();
            // The photos that name no lens come last.
            let lens = (lens.is_none(), lens.as_ref().map(lower), lens.clone());
            (lower(camera), camera.clone(), lens)
        };
        let lenses = added(lenses, order).into_iter();
        Ok(lenses
            .map(|((camera, lens), photos)| (camera, lens, photos))
            .collect())
    }

    /// The lenses without contacts, once each: as the drive that knows the
    /// longest focal length of it says.
    pub fn lenses_without_contacts(&self) -> Result<Vec<KnownLens>> {
        let mut lenses = self.each(Library::lenses_without_contacts, |_, lens| lens)?;
        if self.several() {
            lenses.sort_by_cached_key(|known| {
                let name = &known.lens.name;
                let focal = std::cmp::Reverse(known.lens.focal_tenths);
                (name.to_ascii_lowercase(), name.clone(), focal)
            });
            lenses.dedup_by(|next, known| next.lens.name == known.lens.name);
        }
        Ok(lenses)
    }

    pub fn can_borrow_count(&self, longest: TimeDelta) -> Result<u64> {
        self.all()
            .map(|open| open.library.can_borrow_count(longest))
            .sum()
    }

    pub fn refused_position_count(&self) -> Result<u64> {
        self.all()
            .map(|open| open.library.refused_position_count())
            .sum()
    }

    pub fn photos_by_place(&self, language: &str) -> Result<Vec<(Whereabouts, u64)>> {
        let places = self.each(
            |library| library.photos_by_place(language),
            |_, place| place,
        )?;
        if !self.several() {
            return Ok(places);
        }
        // Those without a name first, those that say nothing last.
        Ok(added(places, |place| match place {
            Whereabouts::Unnamed => (0, [String::new(), String::new(), String::new()]),
            Whereabouts::Named(name) => {
                let name = name.clone();
                (1, [name.country, name.city, name.district])
            }
            Whereabouts::NoPosition => (2, [String::new(), String::new(), String::new()]),
        }))
    }

    /// What a place is called, as the first drive that knows it says.
    pub fn place_name(&self, place: PlaceKey, language: &str) -> Result<Option<PlaceName>> {
        for open in self.all() {
            if let Some(name) = open.library.place_name(place, language)? {
                return Ok(Some(name));
            }
        }
        Ok(None)
    }

    // ----- people -------------------------------------------------------

    /// The people of all the drives. The groups of faces nobody named are of
    /// one drive each, and numbered so that the number tells which.
    pub fn people(&self) -> Result<People> {
        let drives = self.all().count();
        let mut all = People::default();
        for (index, open) in self.all().enumerate() {
            let people = open.library.people()?;
            for person in people.named {
                match all.named.iter_mut().find(|known| known.name == person.name) {
                    Some(known) => {
                        known.faces += person.faces;
                        known.maybe += person.maybe;
                    }
                    None => all.named.push(person),
                }
            }
            let groups = people.groups.into_iter();
            all.groups
                .extend(groups.map(|(group, faces)| (group * drives + index, faces)));
            all.set_aside += people.set_aside;
        }
        if self.several() {
            let order =
                |person: &NamedPerson| (person.name.to_ascii_lowercase(), person.name.clone());
            all.named.sort_by_cached_key(order);
            all.groups
                .sort_by_key(|(group, faces)| (std::cmp::Reverse(*faces), *group));
        }
        Ok(all)
    }

    pub fn faces_in(&self, set: &FaceSet) -> Result<Vec<ListedFace<Folder>>> {
        let drives = self.all().count();
        let mut faces = Vec::new();
        for (index, open) in self.all().enumerate() {
            let here = match set {
                FaceSet::Group(group) if group % drives != index => continue,
                FaceSet::Group(group) => FaceSet::Group(group / drives),
                set => set.clone(),
            };
            let found = open.library.faces_in(&here)?.into_iter();
            faces.extend(found.map(|face| ListedFace {
                key: open.face(face.key),
                maybe: face.maybe,
            }));
        }
        if self.several() {
            faces.sort_by_cached_key(|face| (face.maybe, face.key.clone()));
        }
        Ok(faces)
    }

    pub fn faces_of_photo(&self, folder: &Folder, stem: &str) -> Result<Vec<PhotoFace<Folder>>> {
        let faces = self.holding(folder)?.faces_of_photo(folder, stem)?;
        Ok(faces
            .into_iter()
            .map(|face| PhotoFace {
                key: (folder.clone(), face.key.1, face.key.2),
                person: face.person,
                maybe: face.maybe,
            })
            .collect())
    }

    // ----- changes ------------------------------------------------------

    /// Records what the user decided about where photos were taken.
    pub fn decide_positions(&mut self, choices: &[(Folder, String, PositionChoice)]) -> Result<()> {
        for open in std::iter::once(&mut self.first).chain(&mut self.others) {
            let here: Vec<(String, String, PositionChoice)> = choices
                .iter()
                .filter(|(folder, _, _)| *folder.drive == *open.root)
                .map(|(folder, stem, choice)| (folder.path.clone(), stem.clone(), *choice))
                .collect();
            if !here.is_empty() {
                open.library.decide_positions(&here)?;
            }
        }
        Ok(())
    }
}

impl Open {
    fn face(&self, (folder, stem, rank): crate::library_db::FaceKey) -> FaceKey {
        (self.folder(folder), stem, rank)
    }
}

fn target(folder: &Folder) -> Result<AlbumTarget> {
    AlbumTarget::from_relative_path(folder).ok_or_else(|| Error::NoSuchAlbum(folder.to_string()))
}
