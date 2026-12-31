//! The albums of every drive, as they are remembered on the computer for when
//! the drive is not there, and which of them the active drive does not hold.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::disk::{DiskKind, disk_of};
use crate::glance::COVERS;
use crate::library_db::{Library, Stars};
use crate::metadata::{Thumbnail, read_thumbnail};
use crate::publish::{Published, SharedTogether, shared_together};
use crate::sync::album_of;
use crate::tally::{
    AlbumSum, Drive, DriveSeen, Safety, Seen, Whereabouts, kind_name, kind_named, seen_id,
};
use crate::{Error, Result};

/// Of how many photos the preview is looked for, when some have none.
const MOST_TRIED: usize = 12;

/// An album as it is remembered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumSeen {
    pub name: String,
    /// The first of its folders, from the root of the drive.
    pub folder: String,
    pub bytes: u64,
    /// What the user gave its photos.
    pub given: Stars,
    pub photos: Vec<Seen>,
    /// The photos the pictures kept of it are of.
    pub pictures: Vec<u64>,
    /// Where some of its photos were shared.
    pub shares: Vec<SharedTogether>,
}

/// The albums of a drive when it was last read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveAlbums {
    /// The library it holds a copy of, and which copy it is: drives that
    /// come at the same place one after the other are told apart by it.
    pub library: String,
    pub copy: String,
    pub root: PathBuf,
    pub kind: DiskKind,
    /// In seconds since 1970.
    pub read_at: i64,
    pub albums: Vec<AlbumSeen>,
}

/// A drive that holds an album.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub copy: String,
    /// What the album is called there.
    pub album: String,
    /// Whether it can be opened now.
    pub connected: bool,
    pub root: PathBuf,
    pub kind: DiskKind,
    pub read_at: i64,
}

/// An album the active drive does not hold, as it was on the drive that was
/// read last among those that hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumAway {
    pub album: AlbumSeen,
    /// The one read last comes first: its pictures are those of the album.
    pub holders: Vec<Holder>,
    /// The online backups that hold all its photos.
    pub online: Vec<String>,
    /// `None` when that is not known.
    pub safety: Option<Safety>,
}

/// The albums of the other drives, gathered around those of the active one.
#[derive(Debug, Default)]
pub struct Gathered {
    pub away: Vec<AlbumAway>,
    /// The other drives that hold each album of the active one, by its name.
    pub elsewhere: HashMap<String, Vec<Holder>>,
    pub clashes: Vec<Clash>,
}

/// Two albums that have one name, on two drives. rangée lets nobody make
/// them, but the drives may never have met before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    /// As it is written on the first drive.
    pub name: String,
    /// Where the drives were, `None` for the active one, which comes first.
    pub drives: [Option<PathBuf>; 2],
}

/// What is known now of all the drives and online backups.
pub struct Known<'a> {
    pub drives: Vec<Drive<'a>>,
    /// The copies that are connected.
    pub connected: HashSet<String>,
}

impl AlbumSeen {
    /// The days its first and its last photos were taken.
    pub fn days(&self) -> Option<(NaiveDate, NaiveDate)> {
        let days = || self.photos.iter().map(|photo| photo.day);
        let date = NaiveDate::from_num_days_from_ce_opt;
        date(days().min()?).zip(date(days().max()?))
    }

    /// Whether the pictures kept of it `before` still stand for it.
    fn keeps_pictures_of(&self, before: &AlbumSeen) -> bool {
        let held: HashSet<u64> = self.photos.iter().map(|photo| photo.id).collect();
        let all_there = before.pictures.iter().all(|picture| held.contains(picture));
        // Fewer than it could have: photos without a preview, which are not
        // read again until others come.
        let enough = before.pictures.len() == COVERS || before.photos.len() == self.photos.len();
        !before.pictures.is_empty() && all_there && enough
    }
}

impl DriveAlbums {
    /// The albums of a connected drive. Those that are as they were `before`
    /// keep their pictures; the others are without any.
    pub fn of(library: &Library, before: Option<&DriveAlbums>, now: i64) -> Result<DriveAlbums> {
        let root = library.root();
        let mut given: HashMap<String, Stars> = HashMap::new();
        for info in library.albums()? {
            if let Some(name) = info.target.name() {
                *given.entry(name.to_string()).or_default() += info.given;
            }
        }
        let known: HashMap<&str, &AlbumSeen> = before
            .iter()
            .flat_map(|drive| &drive.albums)
            .map(|album| (album.name.as_str(), album))
            .collect();
        let mut published: HashMap<String, Vec<Published>> = HashMap::new();
        for (folder, _, place) in library.published()? {
            if let Some(name) = album_of(&folder) {
                published.entry(name).or_default().push(place);
            }
        }
        let albums = library.album_sums()?.into_iter().filter_map(|sum| {
            let name = sum.name?;
            let mut album = AlbumSeen {
                given: given.get(&name).copied().unwrap_or_default(),
                folder: sum.folders.into_iter().next()?,
                bytes: sum.bytes,
                photos: sum.seen,
                pictures: Vec::new(),
                shares: shared_together(published.get(&name).into_iter().flatten()),
                name,
            };
            if let Some(before) = known.get(album.name.as_str())
                && album.keeps_pictures_of(before)
            {
                album.pictures = before.pictures.clone();
            }
            Some(album)
        });
        Ok(DriveAlbums {
            library: library.identity().library.clone(),
            copy: library.identity().copy.clone(),
            root: root.to_path_buf(),
            kind: disk_of(root).map_err(Error::io(root))?.kind,
            read_at: now,
            albums: albums.collect(),
        })
    }

    /// Forgets one of the albums, and in what the drive was `seen` to hold,
    /// its photos that are in no other. Tells whether it was there.
    pub fn forget(&mut self, album: &str, seen: Option<&mut DriveSeen>) -> bool {
        let Some(at) = self.albums.iter().position(|one| one.name == album) else {
            return false;
        };
        let gone = self.albums.remove(at);
        if let Some(seen) = seen {
            let mut photos: HashSet<u64> = gone.photos.iter().map(|photo| photo.id).collect();
            for photo in self.albums.iter().flat_map(|one| &one.photos) {
                photos.remove(&photo.id);
            }
            seen.photos.retain(|photo| !photos.contains(&photo.id));
        }
        true
    }

    pub fn to_text(&self) -> String {
        let album = |album: &AlbumSeen| {
            let photos: Vec<Value> = album
                .photos
                .iter()
                .map(|photo| json!([photo.id, photo.day]))
                .collect();
            json!({
                "name": album.name,
                "folder": album.folder,
                "bytes": album.bytes,
                "given": [album.given.photos, album.given.sum],
                "photos": photos,
                "pictures": album.pictures,
                "shares": (album.shares.iter())
                    .map(|share| json!([share.service, share.link, share.at, share.photos]))
                    .collect::<Vec<Value>>(),
            })
        };
        json!({
            "library": self.library,
            "copy": self.copy,
            "root": self.root.to_string_lossy(),
            "kind": kind_name(self.kind),
            "read_at": self.read_at,
            "albums": self.albums.iter().map(album).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// `None` for a text that is not one of those.
    pub fn from_text(text: &str) -> Option<DriveAlbums> {
        let drive: Value = serde_json::from_str(text).ok()?;
        let said = |of: &Value, key: &str| Some(of.get(key)?.as_str()?.to_string());
        let album = |album: &Value| {
            let [photos, sum] = album.get("given")?.as_array()?.as_slice() else {
                return None;
            };
            let photo = |photo: &Value| {
                Some(Seen {
                    id: photo.get(0)?.as_u64()?,
                    day: photo.get(1)?.as_i64()?.try_into().ok()?,
                })
            };
            let share = |share: &Value| {
                let text = |at: usize| Some(share.get(at)?.as_str()?.to_string());
                Some(SharedTogether {
                    service: text(0)?,
                    link: text(1)?,
                    at: text(2)?,
                    photos: share.get(3)?.as_u64()?.try_into().ok()?,
                })
            };
            Some(AlbumSeen {
                name: said(album, "name")?,
                folder: said(album, "folder")?,
                bytes: album.get("bytes")?.as_u64()?,
                given: Stars {
                    photos: photos.as_u64()?,
                    sum: sum.as_u64()?,
                },
                photos: (album.get("photos")?.as_array()?.iter())
                    .map(photo)
                    .collect::<Option<_>>()?,
                pictures: (album.get("pictures")?.as_array()?.iter())
                    .map(Value::as_u64)
                    .collect::<Option<_>>()?,
                // Not told by what was kept before shares were.
                shares: (album.get("shares").and_then(Value::as_array).into_iter())
                    .flatten()
                    .map(share)
                    .collect::<Option<_>>()?,
            })
        };
        Some(DriveAlbums {
            library: said(&drive, "library")?,
            copy: said(&drive, "copy")?,
            root: said(&drive, "root")?.into(),
            kind: kind_named(&said(&drive, "kind")?)?,
            read_at: drive.get("read_at")?.as_i64()?,
            albums: (drive.get("albums")?.as_array()?.iter())
                .map(album)
                .collect::<Option<_>>()?,
        })
    }
}

/// The files that can stand for each album, the best spread first: four of
/// them over its time, then the others. Photos marked for the trash are left
/// out.
pub fn files_to_show(library: &Library) -> Result<HashMap<String, Vec<(u64, PathBuf)>>> {
    let mut albums: BTreeMap<String, Vec<(u64, PathBuf)>> = BTreeMap::new();
    for (folder, name, sha256) in library.photos_to_show()? {
        if let Some((album, id)) = album_of(&folder).zip(seen_id(&sha256)) {
            let file = library.root().join(folder).join(name);
            albums.entry(album).or_default().push((id, file));
        }
    }
    let spread = |(album, files)| (album, spread(files));
    Ok(albums.into_iter().map(spread).collect())
}

fn spread<T>(files: Vec<T>) -> Vec<T> {
    let last = files.len().saturating_sub(1);
    let first: HashSet<usize> = (0..COVERS).map(|at| at * last / (COVERS - 1)).collect();
    let (mut chosen, mut others) = (Vec::new(), Vec::new());
    for (at, file) in files.into_iter().enumerate() {
        match first.contains(&at) {
            true => chosen.push(file),
            false => others.push(file),
        }
    }
    chosen.append(&mut others);
    chosen
}

/// The previews that stand for an album, four at most, each with its photo,
/// and why some could not be read.
pub fn pictures_among(files: &[(u64, PathBuf)]) -> (Vec<(u64, Thumbnail)>, Vec<Error>) {
    let (mut pictures, mut errors) = (Vec::new(), Vec::new());
    for (id, file) in files.iter().take(MOST_TRIED) {
        if pictures.len() == COVERS {
            break;
        }
        match read_thumbnail(file).map_err(Error::io(file)) {
            Ok(picture) => pictures.extend(picture.map(|picture| (*id, picture))),
            Err(error) => errors.push(error),
        }
    }
    (pictures, errors)
}

/// An album while the drives are gone through.
struct Group {
    libraries: HashSet<String>,
    holders: Vec<Holder>,
    of: Of,
}

enum Of {
    /// An album of the active drive, by its name.
    Active(String),
    Away(AlbumSeen),
}

impl Group {
    fn is_active(&self) -> bool {
        matches!(self.of, Of::Active(_))
    }
}

/// The names that several of the groups have, each told once.
fn clashes(groups: &[Group]) -> Vec<Clash> {
    let mut first: BTreeMap<String, (usize, &str, Option<&PathBuf>)> = BTreeMap::new();
    let mut told: BTreeMap<String, Clash> = BTreeMap::new();
    // The groups of the active drive are the first ones.
    for (index, group) in groups.iter().enumerate() {
        let active = match &group.of {
            Of::Active(name) => Some((name.as_str(), None)),
            Of::Away(_) => None,
        };
        let away = group.holders.iter();
        let away = away.map(|holder| (holder.album.as_str(), Some(&holder.root)));
        for (name, drive) in active.into_iter().chain(away) {
            let key = name.to_lowercase();
            let (of, name, before) = *first.entry(key.clone()).or_insert((index, name, drive));
            if of != index {
                told.entry(key).or_insert_with(|| Clash {
                    name: name.to_string(),
                    drives: [before.cloned(), drive.cloned()],
                });
            }
        }
    }
    told.into_values().collect()
}

/// The albums of the `others` that the active drive, of a library and with
/// its albums, does not hold, and which of them hold those it does. Two albums of one name are the same when their
/// drives are copies of one library or when they share a photo; an album that
/// has another name elsewhere is known by half of its photos. Each is told
/// with what is `known` of its copies.
pub fn albums_away(
    active: Option<(&str, &[AlbumSum])>,
    mut others: Vec<DriveAlbums>,
    known: &Known,
) -> Gathered {
    let mut groups: Vec<Group> = Vec::new();
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    let mut held: HashMap<u64, Vec<usize>> = HashMap::new();
    if let Some((library, albums)) = active {
        for album in albums {
            let Some(name) = &album.name else {
                continue;
            };
            let group = groups.len();
            named.entry(name.to_lowercase()).or_default().push(group);
            for photo in &album.seen {
                held.entry(photo.id).or_default().push(group);
            }
            groups.push(Group {
                libraries: HashSet::from([library.to_string()]),
                holders: Vec::new(),
                of: Of::Active(name.clone()),
            });
        }
    }
    others.sort_by_key(|drive| -drive.read_at);
    for drive in others {
        let holder = |album: &str| Holder {
            connected: known.connected.contains(&drive.copy),
            copy: drive.copy.clone(),
            album: album.to_string(),
            root: drive.root.clone(),
            kind: drive.kind,
            read_at: drive.read_at,
        };
        // An album is not the same as another one of its own drive.
        let mut of_this_drive: HashSet<usize> = HashSet::new();
        for album in drive.albums {
            let mut shared: HashMap<usize, usize> = HashMap::new();
            let mut on_active = 0;
            for photo in &album.photos {
                let holders = held.get(&photo.id).map(Vec::as_slice).unwrap_or_default();
                on_active += usize::from(holders.iter().any(|one| groups[*one].is_active()));
                for one in holders {
                    *shared.entry(*one).or_default() += 1;
                }
            }
            let same_name = named
                .get(&album.name.to_lowercase())
                .into_iter()
                .flatten()
                .copied();
            let same_name = same_name
                .filter(|one| !of_this_drive.contains(one))
                .find(|one| {
                    shared.contains_key(one) || groups[*one].libraries.contains(&drive.library)
                });
            let is_half = |photos: usize| photos * 2 >= album.photos.len();
            let split = same_name.is_none() && on_active > 0 && is_half(on_active);
            let most_shared = shared
                .into_iter()
                .filter(|(one, photos)| !of_this_drive.contains(one) && is_half(*photos))
                .filter(|(one, _)| !split || groups[*one].is_active())
                .max_by_key(|(one, photos)| (*photos, usize::MAX - one))
                .map(|(one, _)| one);
            if split {
                // Split over several albums of the active drive, it is none
                // of them.
                if let Some(one) = most_shared {
                    groups[one].holders.push(holder(&album.name));
                }
                continue;
            }
            let group = same_name.or(most_shared).unwrap_or_else(|| {
                groups.push(Group {
                    libraries: HashSet::new(),
                    holders: Vec::new(),
                    of: Of::Away(album.clone()),
                });
                groups.len() - 1
            });
            of_this_drive.insert(group);
            groups[group].libraries.insert(drive.library.clone());
            groups[group].holders.push(holder(&album.name));
            if !groups[group].is_active() {
                named
                    .entry(album.name.to_lowercase())
                    .or_default()
                    .push(group);
                for photo in &album.photos {
                    held.entry(photo.id).or_default().push(group);
                }
            }
        }
    }
    let places = Whereabouts::of(&known.drives);
    let backups: Vec<(&str, HashSet<u64>)> = (known.drives.iter())
        .filter(|drive| drive.seen.disk.kind == DiskKind::Online)
        .map(|drive| {
            let photos = drive.seen.photos.iter().map(|photo| photo.id);
            (drive.seen.disk.id.as_str(), photos.collect())
        })
        .collect();
    let mut gathered = Gathered {
        clashes: clashes(&groups),
        ..Gathered::default()
    };
    for Group { holders, of, .. } in groups {
        let album = match of {
            Of::Active(name) => {
                if !holders.is_empty() {
                    gathered.elsewhere.insert(name, holders);
                }
                continue;
            }
            Of::Away(album) => album,
        };
        let holds = |held: &HashSet<u64>| album.photos.iter().all(|one| held.contains(&one.id));
        let online = (backups.iter())
            .filter(|(_, held)| holds(held))
            .map(|(name, _)| name.to_string());
        gathered.away.push(AlbumAway {
            online: online.collect(),
            safety: places.safety(&album.photos),
            holders,
            album,
        });
    }
    gathered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::Disk;
    use crate::tally::Room;

    fn album(name: &str, photos: std::ops::Range<u64>) -> AlbumSeen {
        AlbumSeen {
            name: name.to_string(),
            folder: format!("2026/2026-08 {name}"),
            bytes: 5,
            given: Stars { photos: 2, sum: 9 },
            photos: photos.map(|id| Seen { id, day: 739_000 }).collect(),
            pictures: vec![],
            shares: vec![SharedTogether {
                service: "link".to_string(),
                link: "https://a.example/summer/".to_string(),
                at: "2026-12-29T10:00:00Z".to_string(),
                photos: 3,
            }],
        }
    }

    fn drive(library: &str, copy: &str, read_at: i64, albums: Vec<AlbumSeen>) -> DriveAlbums {
        DriveAlbums {
            library: library.to_string(),
            copy: copy.to_string(),
            root: PathBuf::from("/media/Photos"),
            kind: DiskKind::External,
            read_at,
            albums,
        }
    }

    fn nothing_known() -> Known<'static> {
        Known {
            drives: Vec::new(),
            connected: HashSet::new(),
        }
    }

    /// The names of the albums away, each with the drives that hold it.
    fn away(active: &[AlbumSeen], others: Vec<DriveAlbums>) -> Vec<(String, Vec<String>)> {
        let sums: Vec<AlbumSum> = active
            .iter()
            .map(|album| AlbumSum {
                name: Some(album.name.clone()),
                seen: album.photos.clone(),
                ..AlbumSum::default()
            })
            .collect();
        albums_away(Some(("ours", &sums)), others, &nothing_known())
            .away
            .into_iter()
            .map(|away| {
                let copies = away.holders.into_iter().map(|holder| holder.copy);
                (away.album.name, copies.collect())
            })
            .collect()
    }

    fn told(name: &str, copies: &[&str]) -> (String, Vec<String>) {
        let copies = copies.iter().map(|copy| copy.to_string()).collect();
        (name.to_string(), copies)
    }

    #[test]
    fn what_a_drive_holds_is_read_as_it_was_written() {
        let mut one = album("Été\n\"Rome\"", 0..3);
        one.photos[0].id = u64::MAX;
        one.pictures = vec![u64::MAX, 2];
        let seen = drive("ours", "a", 1_800_000_000, vec![one, album("Lunch", 5..6)]);
        assert_eq!(DriveAlbums::from_text(&seen.to_text()), Some(seen.clone()));
        let text = seen.to_text();
        assert_eq!(DriveAlbums::from_text(&text[..text.len() - 1]), None);
    }

    #[test]
    fn an_album_of_another_drive_is_away_until_the_active_one_holds_it() {
        let others = || vec![drive("ours", "b", 1, vec![album("Rome", 0..9)])];
        assert_eq!(away(&[], others()), [told("Rome", &["b"])]);
        // Only some of it is here, and none of the photos it had there.
        assert_eq!(away(&[album("Rome", 0..1)], others()), []);
        assert_eq!(away(&[album("Rome", 20..22)], others()), []);
        // It has another name here, or was split.
        assert_eq!(away(&[album("Roma", 0..9)], others()), []);
        assert_eq!(
            away(&[album("Day 1", 0..3), album("Day 2", 3..6)], others()),
            []
        );
        // One of its photos went to another album.
        assert_eq!(
            away(&[album("Best", 0..1)], others()),
            [told("Rome", &["b"])]
        );
    }

    #[test]
    fn two_albums_of_one_name_are_two_when_nothing_ties_them() {
        let theirs = |photos| vec![drive("theirs", "b", 1, vec![album("Lunch", photos)])];
        assert_eq!(
            away(&[album("Lunch", 0..4)], theirs(10..14)),
            [told("Lunch", &["b"])]
        );
        assert_eq!(away(&[album("Lunch", 0..4)], theirs(3..14)), []);
    }

    #[test]
    fn two_albums_of_one_name_are_told_with_their_drives() {
        let at = |place: &str, library: &str, read_at, albums| DriveAlbums {
            root: PathBuf::from(place),
            ..drive(library, place, read_at, albums)
        };
        let here = |name: &str, photos| AlbumSum {
            name: Some(name.to_string()),
            seen: album(name, photos).photos,
            ..AlbumSum::default()
        };
        let clashes = |sums: &[AlbumSum], others| {
            let gathered = albums_away(Some(("ours", sums)), others, &nothing_known());
            let of = |clash: Clash| {
                let place = |one: Option<PathBuf>| one.map(|root| root.display().to_string());
                (clash.name, clash.drives.map(place))
            };
            gathered.clashes.into_iter().map(of).collect::<Vec<_>>()
        };
        let sums = [here("Lunch", 0..4), here("Rome", 10..14)];
        let old = |photos| at("/old", "theirs", 2, vec![album("lunch", photos)]);
        let copy = at("/copy", "ours", 1, vec![album("Rome", 20..22)]);

        // A copy of this drive holds the same album, with whatever photos.
        assert_eq!(clashes(&sums, vec![old(3..9), copy.clone()]), []);

        let of_active = ("Lunch".to_string(), [None, Some("/old".to_string())]);
        assert_eq!(clashes(&sums, vec![old(30..34), copy]), [of_active]);

        let older = at("/older", "other", 1, vec![album("Lunch", 50..52)]);
        let of_others = [Some("/old".to_string()), Some("/older".to_string())];
        assert_eq!(
            clashes(&sums[1..], vec![old(30..34), older]),
            [("lunch".to_string(), of_others)]
        );
    }

    #[test]
    fn an_album_of_the_active_drive_tells_which_others_hold_it() {
        let sum = |name: &str, photos| AlbumSum {
            name: Some(name.to_string()),
            seen: album(name, photos).photos,
            ..AlbumSum::default()
        };
        let sums = [
            sum("Rome", 0..4),
            sum("Roma", 10..14),
            sum("Day 1", 20..22),
            sum("Day 2", 22..24),
            sum("Alone", 40..41),
        ];
        let others = vec![
            drive(
                "ours",
                "a",
                2,
                vec![album("Rome", 0..4), album("Trip", 10..14)],
            ),
            // Split since, over albums that hold less than half of it each.
            drive("ours", "b", 1, vec![album("Days", 20..27)]),
        ];
        let elsewhere = albums_away(Some(("ours", &sums)), others, &nothing_known()).elsewhere;
        let mut told: Vec<(&str, &str, &str)> = (elsewhere.iter())
            .flat_map(|(name, holders)| holders.iter().map(move |one| (name, one)))
            .map(|(name, one)| (name.as_str(), one.copy.as_str(), one.album.as_str()))
            .collect();
        told.sort();
        assert_eq!(told, [("Roma", "a", "Trip"), ("Rome", "a", "Rome")]);
    }

    #[test]
    fn a_forgotten_album_takes_only_its_own_photos_with_it() {
        let mut one = drive(
            "ours",
            "a",
            1,
            vec![album("Rome", 0..4), album("Best", 3..5)],
        );
        let mut seen = DriveSeen {
            disk: Disk {
                id: "disk".to_string(),
                kind: DiskKind::External,
            },
            room: Room::default(),
            photos: (0..9).map(|id| Seen { id, day: 1 }).collect(),
        };
        assert!(!one.forget("Paris", Some(&mut seen)));
        assert_eq!(seen.photos.len(), 9);
        assert!(one.forget("Rome", Some(&mut seen)));
        assert_eq!(one.albums, [album("Best", 3..5)]);
        let left: Vec<u64> = seen.photos.iter().map(|photo| photo.id).collect();
        assert_eq!(left, [3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn an_album_on_several_drives_comes_once_as_it_was_read_last() {
        let others = vec![
            drive("ours", "old", 1, vec![album("Rom", 0..4)]),
            drive("theirs", "new", 2, vec![album("Rome", 0..5)]),
            drive("theirs", "older", 0, vec![album("Rome", 7..9)]),
        ];
        assert_eq!(away(&[], others), [told("Rome", &["new", "old", "older"])]);
    }

    #[test]
    fn an_album_away_tells_where_its_copies_are_and_which_can_be_opened() {
        let seen = |id: &str, kind, photos: std::ops::Range<u64>| DriveSeen {
            disk: Disk {
                id: id.to_string(),
                kind,
            },
            room: Room::default(),
            photos: photos.map(|id| Seen { id, day: 1 }).collect(),
        };
        let disk = seen("disk", DiskKind::External, 0..4);
        let whole = seen("bucket", DiskKind::Online, 0..4);
        let some = seen("other bucket", DiskKind::Online, 0..3);
        let on = |seen, elsewhere| Drive {
            seen,
            active: false,
            connected: false,
            elsewhere,
        };
        let known = Known {
            drives: vec![on(&disk, false), on(&whole, true), on(&some, true)],
            connected: HashSet::from(["b".to_string()]),
        };
        let others = vec![
            drive("ours", "a", 2, vec![album("Rome", 0..4)]),
            drive("ours", "b", 1, vec![album("Roma", 0..4)]),
        ];

        let away = albums_away(None, others, &known).away;

        let [rome] = away.as_slice() else {
            panic!("{away:?}");
        };
        // The last photo is not in the second backup.
        let safety = Safety {
            copies: 2,
            kinds: 2,
            elsewhere: true,
        };
        assert_eq!(rome.safety, Some(safety));
        assert_eq!(rome.online, ["bucket"]);
        let holders: Vec<(&str, bool)> = (rome.holders.iter())
            .map(|holder| (holder.album.as_str(), holder.connected))
            .collect();
        assert_eq!(holders, [("Rome", false), ("Roma", true)]);
    }

    #[test]
    fn two_albums_of_one_drive_stay_two_though_they_hold_the_same_photos() {
        let others = || {
            vec![
                drive(
                    "ours",
                    "b",
                    2,
                    vec![album("All", 0..4), album("Same", 0..4)],
                ),
                drive(
                    "ours",
                    "c",
                    1,
                    vec![album("All", 0..4), album("Same", 0..4)],
                ),
            ]
        };
        assert_eq!(
            away(&[], others()),
            [told("All", &["b", "c"]), told("Same", &["b", "c"])]
        );
    }

    #[test]
    fn pictures_are_kept_while_their_photos_are_there() {
        let mut before = album("Rome", 0..9);
        assert!(!album("Rome", 0..9).keeps_pictures_of(&before));
        before.pictures = vec![0, 3, 5, 8];
        assert!(album("Rome", 0..20).keeps_pictures_of(&before));
        assert!(!album("Rome", 1..9).keeps_pictures_of(&before));
        // One was all there was to show: others may have come.
        before.pictures = vec![3];
        assert!(album("Rome", 0..9).keeps_pictures_of(&before));
        assert!(!album("Rome", 0..10).keeps_pictures_of(&before));
    }

    #[test]
    fn the_pictures_go_over_the_whole_album() {
        assert_eq!(spread((0..10).collect())[..4], [0, 3, 6, 9]);
        assert_eq!(spread((0..10).collect::<Vec<_>>()).len(), 10);
        assert_eq!(spread(vec![1, 2]), [1, 2]);
        assert!(spread(Vec::<u8>::new()).is_empty());
    }
}
