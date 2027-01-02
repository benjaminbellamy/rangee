//! Changing an album shared by a link where it is, without the drive its
//! photos come from: what its page says, its photos, its address.
//!
//! `root` is where the album is remembered: a drive, or what stands for one
//! on the computer.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use crate::link::{
    ASK_AGAIN, Former, HTML, Host, PAGE, SharedAlbum, album_folder, empty, folder_name, held,
    is_free_for_albums, is_ours, later_than, put_map, read, refused, remember,
};
use crate::link_map::Map;
use crate::link_page::{OnPage, page, way_to};
use crate::{Error, Result};

const PICTURE_TIMEOUT: Duration = Duration::from_secs(20);
/// Far more than a small copy weighs.
const LARGEST_PICTURE: u64 = 8 * 1024 * 1024;

/// The address an album is to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub words: String,
    /// Whether letters drawn at random follow, for it not to be guessed.
    pub letters: bool,
    /// Whether the addresses it had lead to the new one. Else they show
    /// nothing.
    pub leads: bool,
}

/// Stands for the letters not drawn yet, in an address that is only shown.
const TO_DRAW: &str = "0000000000";

impl Address {
    /// What the address of an album shared there would look like; `None` when
    /// it lacks words, or when the backup uses it.
    pub fn shown(&self, host: &dyn Host) -> Option<String> {
        let words = folder_name(&self.words, false);
        let id = match (self.letters, words) {
            (false, Ok(words)) if is_free_for_albums(&words) => words,
            (false, Ok(_)) => return None,
            (false, Err(_)) => return None,
            (true, Ok(words)) => format!("{words}-{TO_DRAW}"),
            (true, Err(_)) => TO_DRAW.to_string(),
        };
        let link = host.address_of(&format!("{id}/{PAGE}"));
        let shown = id.replace(TO_DRAW, "…");
        Some(link.replace(&format!("/{id}/"), &format!("/{shown}/")))
    }

    /// Whether the album is there already.
    pub fn is_of(&self, album: &SharedAlbum) -> bool {
        let words = folder_name(&self.words, false).unwrap_or_default();
        self.letters == album.letters && words == album.words()
    }
}

/// The small picture of a photo the page of an album shows, asked for as
/// anyone would.
pub fn small_picture(album: &SharedAlbum, photo: &OnPage) -> Result<Vec<u8>> {
    let folder = album.link.rsplit_once('/').map_or("", |(folder, _)| folder);
    let unreachable = |error: ureq::Error| Error::Unreachable(error.to_string());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(PICTURE_TIMEOUT))
        .build()
        .into();
    let mut answer = agent
        .get(format!("{folder}/{}", photo.small))
        .call()
        .map_err(unreachable)?;
    let read = answer.body_mut().with_config().limit(LARGEST_PICTURE);
    read.read_to_vec().map_err(unreachable)
}

impl SharedAlbum {
    /// Has the addresses it had show nothing, once settled.
    pub(crate) fn lead_nowhere(&mut self) {
        for former in self.former.iter_mut().filter(|former| former.leads) {
            (former.leads, former.settled) = (false, false);
        }
    }
}

/// What is remembered now of an album that can be changed there.
fn current(root: &Path, host: &dyn Host, album: &SharedAlbum) -> Result<SharedAlbum> {
    let known = read(root)?.into_iter().find(|known| known.uid == album.uid);
    let known = known.ok_or_else(|| refused("this album is not known"))?;
    known.check_place(host)?;
    if known.stopped || !known.complete {
        return Err(refused("this album is not shared, or not whole"));
    }
    Ok(known)
}

/// Sees to it that the addresses an album had are as they should be.
pub(crate) fn settle(root: &Path, host: &dyn Host, mut album: SharedAlbum) -> Result<SharedAlbum> {
    for at in 0..album.former.len() {
        let former = album.former[at].clone();
        if former.settled {
            continue;
        }
        // Another album may have taken an address left free since.
        let taken = read(root)?
            .iter()
            .any(|other| other.uid != album.uid && !other.stopped && other.link == former.link);
        if !taken && former.leads {
            let key = format!("{}/{PAGE}", former.id);
            host.put(&key, way_to(&album.link).as_bytes(), HTML, ASK_AGAIN)?;
            for photo in held(host, &former.id)?.iter().filter(|held| **held != key) {
                host.delete(photo)?;
            }
        } else if !taken {
            empty(host, &former.id)?;
        }
        album.former[at].settled = true;
        album.changed = later_than(&album.changed);
        remember(root, &album)?;
    }
    Ok(album)
}

/// Changes what the page of an album says, as `wanted` has it: its title, its
/// text, whether photos can be downloaded, and what is told of them. Takes
/// out of it the photos of these names.
pub fn edit(
    root: &Path,
    host: &dyn Host,
    wanted: &SharedAlbum,
    out: &[String],
    map: Option<&Map>,
) -> Result<SharedAlbum> {
    let mut album = current(root, host, wanted)?;
    if album.on_page.is_empty() || !held(host, &album.id)?.contains(&album.key(PAGE)) {
        return Err(refused("this album must be updated from its library first"));
    }
    album.title = wanted.title.clone();
    album.text = wanted.text.clone();
    album.download = wanted.download;
    (album.dates, album.texts, album.places) = (wanted.dates, wanted.texts, wanted.places);
    let (gone, stay): (Vec<_>, Vec<_>) =
        (album.on_page.into_iter()).partition(|photo| out.contains(&photo.name));
    if stay.is_empty() {
        return Err(refused("no photo would be left: stop sharing it instead"));
    }
    (album.photos, album.on_page) = (stay.len(), stay);
    if map.is_some_and(|map| !map.is_of(&album.on_page, &album.language)) {
        return Err(refused("the map shows a town of a photo that is taken out"));
    }
    let map_before = album.map.take();
    if let Some(map) = map {
        album.map = Some(map.on_page.clone());
        put_map(host, &album, map)?;
    }
    let html = page(&album, &album.on_page);
    host.put(&album.key(PAGE), html.as_bytes(), HTML, ASK_AGAIN)?;
    let shown: BTreeSet<&String> = album.on_page.iter().map(|photo| &photo.name).collect();
    for photo in &gone {
        // Two photos may be the same picture.
        if !shown.contains(&photo.name) {
            host.delete(&album.key(&photo.name))?;
            host.delete(&album.key(&photo.small))?;
        }
    }
    if let Some(before) = map_before
        && album.map.as_ref().is_none_or(|map| map.name != before.name)
    {
        host.delete(&album.key(&before.name))?;
    }
    album
        .taken_out
        .extend(gone.into_iter().map(|photo| photo.of));
    album.changed = later_than(&album.changed);
    remember(root, &album)?;
    settle(root, host, album)
}

/// Gives an album another address. The album is never missing from both:
/// what is at the old one goes last. When only that fails, the album has its
/// new address, and what is left is taken away by the next change; the inner
/// error tells why.
pub fn rename(
    root: &Path,
    host: &dyn Host,
    album: &SharedAlbum,
    address: &Address,
) -> Result<(SharedAlbum, Result<()>)> {
    let mut album = current(root, host, album)?;
    let id = album_folder(&address.words, address.letters)?;
    if address.is_of(&album) {
        return Ok((album, Ok(())));
    }
    // Going back to an address that leads here: it is no longer in the way.
    if let Some(former) = album.former.iter_mut().find(|former| former.id == id) {
        (former.leads, former.settled) = (false, false);
    }
    let mut album = settle(root, host, album)?;
    let link = host.address_of(&format!("{id}/{PAGE}"));
    if !host.names_in(&id)?.is_empty() {
        return Err(refused(format!("something is at {link} already")));
    }
    let names: Vec<String> = (host.names_in(&album.id)?.into_iter())
        .filter(|name| is_ours(name))
        .collect();
    if !names.iter().any(|name| name == PAGE) {
        return Err(refused("this album must be updated from its library first"));
    }
    album.former.retain(|former| former.id != id);

    // Known before anything goes: what is there can always be taken away.
    let mut going = album.clone();
    going.former.push(Former {
        id: id.clone(),
        link: link.clone(),
        leads: false,
        settled: false,
    });
    going.changed = later_than(&going.changed);
    remember(root, &going)?;
    let going_changed = going.changed.clone();
    if let Err(error) = host.bring(&album.id, &id, &names) {
        let has_page = |folder: &str| -> Result<bool> {
            Ok(host.names_in(folder)?.iter().any(|name| name == PAGE))
        };
        if has_page(&album.id)? {
            settle(root, host, going)?;
            return Err(error);
        }
        // The answer was lost, but it was done.
        if !has_page(&id)? {
            return Err(error);
        }
    }

    if !address.leads {
        album.lead_nowhere();
    }
    // Those that lead here lead straight to the new address.
    for former in album.former.iter_mut().filter(|former| former.leads) {
        former.settled = false;
    }
    album.former.push(Former {
        id: std::mem::replace(&mut album.id, id),
        link: std::mem::replace(&mut album.link, link),
        leads: address.leads,
        settled: false,
    });
    album.letters = address.letters;
    album.changed = later_than(&going_changed);
    remember(root, &album)?;
    let after = host.keep_unlisted(&album.id);
    match after.and_then(|()| settle(root, host, album.clone())) {
        Ok(album) => Ok((album, Ok(()))),
        Err(error) => Ok((album, Err(error))),
    }
}
