//! The map of a shared album: a picture with a pin on each town its photos
//! were taken near. Nothing tells the exact places: a photo may have been
//! taken at home.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::folder_db::FolderDb;
use crate::hash::to_hex;
use crate::heif::Pixels;
use crate::link::{Chosen, is_ours, of_photo};
use crate::link_page::OnPage;
use crate::thumbs::encoded;
use crate::towns;
use crate::{Error, Result};

/// Flat colours and letters: they show the flaws of a strong compression.
const QUALITY: u8 = 92;
/// The closest a link to the map looks at a town: all of it, no street.
const TOWN_LEVEL: u32 = 11;

/// A town, and where its middle is.
#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub name: String,
    pub at: (f64, f64),
}

/// As the page of an album shows a map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapOnPage {
    pub name: String,
    pub size: (u32, u32),
    pub towns: Vec<Town>,
    /// What the picture shows: its middle, and how close it is.
    pub middle: (f64, f64),
    pub level: u32,
}

/// A map to be sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub(crate) jpeg: Vec<u8>,
    pub(crate) on_page: MapOnPage,
}

/// Exact enough for a town, and the same once written and read again.
fn short((latitude, longitude): (f64, f64)) -> (f64, f64) {
    let short = |degrees: f64| (degrees * 10_000.0).round() / 10_000.0;
    (short(latitude), short(longitude))
}

impl Map {
    pub fn of(picture: &Pixels, towns: Vec<Town>, middle: (f64, f64), level: u32) -> Result<Map> {
        let jpeg = encoded(picture, QUALITY).map_err(|reason| Error::Picture {
            path: PathBuf::from("map.jpg"),
            reason,
        })?;
        let sum = to_hex(&Sha256::digest(&jpeg)[..16]);
        Ok(Map {
            jpeg,
            on_page: MapOnPage {
                name: format!("{sum}.jpg"),
                size: (picture.width, picture.height),
                towns,
                middle: short(middle),
                level,
            },
        })
    }

    /// Whether it only shows towns of these photos: one may have been left
    /// out since the map was drawn.
    pub(crate) fn is_of(&self, photos: &[OnPage], language: &str) -> bool {
        let known = towns_on(photos, language);
        let is_known = |town: &Town| known.iter().any(|known| known.at == town.at);
        self.on_page.towns.iter().all(is_known)
    }
}

impl MapOnPage {
    /// The page of OpenStreetMap that shows the same part of the world.
    pub(crate) fn link(&self) -> String {
        let (latitude, longitude) = self.middle;
        let level = self.level;
        format!("https://www.openstreetmap.org/#map={level}/{latitude:.4}/{longitude:.4}")
    }

    pub(crate) fn written(&self) -> Value {
        let text = |(a, b): (f64, f64)| format!("{a:.4} {b:.4}");
        let towns = self.towns.iter();
        let towns: Vec<Value> = towns
            .map(|town| json!({"name": town.name, "at": text(town.at)}))
            .collect();
        json!({
            "name": self.name,
            "size": [self.size.0, self.size.1],
            "towns": towns,
            "middle": text(self.middle),
            "level": self.level,
        })
    }

    pub(crate) fn read(written: &Value) -> Option<MapOnPage> {
        let at = |value: &Value| {
            let (latitude, longitude) = value.as_str()?.split_once(' ')?;
            Some((latitude.parse().ok()?, longitude.parse().ok()?))
        };
        let number = |value: &Value| u32::try_from(value.as_u64()?).ok();
        let town = |written: &Value| {
            Some(Town {
                name: written["name"].as_str()?.to_string(),
                at: at(&written["at"])?,
            })
        };
        let name = written["name"].as_str()?.to_string();
        // What it names may be deleted online.
        is_ours(&name).then_some(())?;
        Some(MapOnPage {
            name,
            size: (number(&written["size"][0])?, number(&written["size"][1])?),
            towns: (written["towns"].as_array()?.iter())
                .map(town)
                .collect::<Option<_>>()?,
            middle: at(&written["middle"])?,
            level: number(&written["level"])?,
        })
    }
}

impl Town {
    /// The page of OpenStreetMap with a pin on it.
    pub(crate) fn link(&self) -> String {
        let (latitude, longitude) = self.at;
        format!(
            "https://www.openstreetmap.org/?mlat={latitude:.4}&mlon={longitude:.4}\
             #map={TOWN_LEVEL}/{latitude:.4}/{longitude:.4}"
        )
    }
}

fn towns_at(positions: impl Iterator<Item = (f64, f64)>, language: &str) -> Vec<Town> {
    let mut found: Vec<Town> = Vec::new();
    for position in positions {
        let Some((name, at)) = towns::near(position, language) else {
            continue;
        };
        let at = short(at);
        if !found.iter().any(|town| town.at == at) {
            found.push(Town {
                name: name.city,
                at,
            });
        }
    }
    found
}

/// The towns the photos of a page were taken near, each once.
pub fn towns_on(photos: &[OnPage], language: &str) -> Vec<Town> {
    let positions = photos.iter().filter_map(|photo| photo.said.place.as_ref());
    towns_at(positions.map(|(at, _)| *at), language)
}

/// The same of photos to share. Those marked for the trash are not, nor
/// those that were taken out of the page.
pub fn towns_of(
    root: &Path,
    photos: &[Chosen],
    taken_out: &[String],
    language: &str,
) -> Result<Vec<Town>> {
    let mut positions = Vec::new();
    let mut read: Option<(&str, _)> = None;
    for chosen in photos {
        // Photos of a folder mostly follow one another.
        if read
            .as_ref()
            .is_none_or(|(folder, _)| *folder != chosen.folder)
        {
            let files = FolderDb::open_read_only(&root.join(&chosen.folder))?.files_by_photo()?;
            read = Some((&chosen.folder, files));
        }
        let files = read.as_ref().map_or(&[][..], |(_, files)| files.as_slice());
        let Some(photo) = files.iter().find(|files| files[0].stem == chosen.stem) else {
            continue;
        };
        let file = &photo[0];
        if !file.marked && !taken_out.contains(&of_photo(file)) {
            positions.extend(file.position);
        }
    }
    Ok(towns_at(positions.into_iter(), language))
}
