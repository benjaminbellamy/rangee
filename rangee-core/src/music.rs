//! The music of the slideshows: pieces listed on the website of rangée,
//! downloaded from there, and kept beside the same list.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::{Value, json};

use crate::download::{Site, Told, is_plain};
use crate::{Error, Result, news};

/// The list, in the folder of the pieces as on the website.
const LIST: &str = "music.json";
/// For one piece, over a slow line.
const PIECE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// More than any piece needs: a mistake in the list must not hurt ears.
const LOUDEST: f64 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its name in the folder.
    pub file: String,
    pub title: String,
    pub artist: String,
    /// The page of the artist, when the list tells it.
    pub artist_page: Option<String>,
    pub album: Option<String>,
    pub licence: String,
    /// The page of the licence.
    pub terms: String,
    /// The page the piece comes from.
    pub page: String,
    /// In bytes.
    pub size: u64,
    /// By how much to multiply its sound, for all the pieces to be as loud.
    pub volume: f64,
    sha256: String,
}

impl Piece {
    fn read(told: &Value) -> Option<Piece> {
        let word = |name: &str| told[name].as_str().map(str::to_string);
        let link = |name: &str| word(name).filter(|link| link.starts_with("https://"));
        Some(Piece {
            file: word("file").filter(|name| is_plain(name) && name != LIST)?,
            title: word("title")?,
            artist: word("artist")?,
            artist_page: link("artist_page"),
            album: word("album"),
            licence: word("licence")?,
            terms: link("terms")?,
            page: link("page")?,
            size: told["size"].as_u64()?,
            volume: match &told["volume"] {
                Value::Null => 1.0,
                volume => volume.as_f64().filter(|it| (0.0..=LOUDEST).contains(it))?,
            },
            sha256: word("sha256")?,
        })
    }

    fn told(&self) -> Value {
        json!({
            "file": self.file,
            "title": self.title,
            "artist": self.artist,
            "artist_page": self.artist_page,
            "album": self.album,
            "licence": self.licence,
            "terms": self.terms,
            "page": self.page,
            "size": self.size,
            "volume": self.volume,
            "sha256": self.sha256,
        })
    }
}

fn pieces_of(text: &str) -> Option<Vec<Piece>> {
    let told: Value = serde_json::from_str(text).ok()?;
    told["pieces"].as_array()?.iter().map(Piece::read).collect()
}

/// The pieces the website has. `address` is the one of the list.
pub fn read(address: &str, identity: &str) -> Result<Vec<Piece>> {
    let text = news::page(address, identity).map_err(|error| match error {
        Error::News(why) => Error::Music(why),
        other => other,
    })?;
    pieces_of(&text).ok_or_else(|| Error::Music("the list cannot be understood".to_string()))
}

fn list_in(folder: &Path) -> Result<Vec<Piece>> {
    let list = folder.join(LIST);
    let text = match fs::read_to_string(&list) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(&list)(error)),
    };
    pieces_of(&text).ok_or_else(|| Error::Music(format!("{} is damaged", list.display())))
}

/// The pieces of this folder that are there whole.
pub fn kept(folder: &Path) -> Result<Vec<Piece>> {
    let mut pieces = list_in(folder)?;
    pieces.retain(|piece| {
        fs::metadata(folder.join(&piece.file)).is_ok_and(|file| file.len() == piece.size)
    });
    Ok(pieces)
}

fn keep_list(folder: &Path, pieces: &[Piece]) -> Result<()> {
    let told: Vec<Value> = pieces.iter().map(Piece::told).collect();
    let (list, new) = (folder.join(LIST), folder.join(format!("{LIST}.part")));
    fs::write(&new, json!({ "pieces": told }).to_string()).map_err(Error::io(&new))?;
    fs::rename(&new, &list).map_err(Error::io(&list))
}

/// Those of `pieces` that are not in `kept`, or are another file there.
pub fn missing(pieces: &[Piece], kept: &[Piece]) -> Vec<Piece> {
    let is_kept = |piece: &Piece| {
        let mut same = kept.iter().filter(|one| one.file == piece.file);
        same.any(|one| one.sha256 == piece.sha256)
    };
    pieces
        .iter()
        .filter(|piece| !is_kept(piece))
        .cloned()
        .collect()
}

/// Downloads these pieces to the folder, each checked before it counts.
/// Those that are done stay when it fails or is cancelled, which gives false. `on_bytes` is
/// told how much more came.
pub fn fetch(
    address: &str,
    identity: &str,
    pieces: &[Piece],
    folder: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<bool> {
    fs::create_dir_all(folder).map_err(Error::io(folder))?;
    let site = Site::of(address, identity, PIECE_TIMEOUT);
    let mut kept = kept(folder)?;
    for piece in pieces {
        let told = Told {
            file: &piece.file,
            size: piece.size,
            sha256: &piece.sha256,
        };
        let failed = |why: String| Error::Music(format!("“{}”: {why}", piece.title));
        let to = folder.join(&piece.file);
        if !site.fetch(&told, &to, cancel, on_bytes, &failed)? {
            return Ok(false);
        }
        kept.retain(|one| one.file != piece.file);
        kept.push(piece.clone());
        keep_list(folder, &kept)?;
    }
    Ok(true)
}

/// Deletes the pieces of this folder, and nothing else there.
pub fn delete(folder: &Path) -> Result<()> {
    for piece in kept(folder)? {
        let file = folder.join(&piece.file);
        fs::remove_file(&file).map_err(Error::io(&file))?;
    }
    keep_list(folder, &[])
}
