//! Sending photos to a service that shows them to others. Each service is
//! a module of its own that does what [`Service`] asks; what is common to
//! all is here: which files of a photo go, and what the albums keep of
//! where their photos went.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use crate::drives::Folder;
use crate::folder_db::{FileRecord, FolderDb, listed_exports};
use crate::marks::Codes;
use crate::names::{file_part, is_export_of};
use crate::rights::author_of;
use crate::scan::Kind;
use crate::xmp::Annotations;
use crate::{Error, Result, now_utc};

/// Where a photo was published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    /// The name of the service, as [`Service::name`] gives it.
    pub service: String,
    /// When, as [`now_utc`] writes it.
    pub at: String,
    /// The address that shows the photo there.
    pub link: String,
    /// The code the copy bears, if it bears one.
    pub code: Option<String>,
}

/// Photos of an album that were shared together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedTogether {
    pub service: String,
    /// Where they are shown, or the first of them when each has an address of
    /// its own.
    pub link: String,
    /// When, for the last of them, as [`now_utc`] writes it.
    pub at: String,
    pub photos: usize,
}

/// What was shared of an album, from where each of its photos was, the
/// latest first. Services that show each photo at an address of its own give
/// one of these a day.
pub fn shared_together<'a>(places: impl IntoIterator<Item = &'a Published>) -> Vec<SharedTogether> {
    let mut together: BTreeMap<(&str, &str), SharedTogether> = BTreeMap::new();
    for place in places {
        let by = match place.service.as_str() {
            crate::immich::NAME | crate::commons::NAME | crate::commons::TEST_NAME => {
                place.at.get(..10).unwrap_or(&place.at)
            }
            _ => &place.link,
        };
        let known = together.entry((&place.service, by));
        let known = known.or_insert_with(|| SharedTogether {
            service: place.service.clone(),
            link: place.link.clone(),
            at: place.at.clone(),
            photos: 0,
        });
        known.photos += 1;
        if place.at > known.at {
            known.at = place.at.clone();
        }
    }
    let mut together: Vec<SharedTogether> = together.into_values().collect();
    together.sort_by(|a, b| b.at.cmp(&a.at));
    together
}

/// Which files of a photo are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    /// The one to look at: the latest copy other software exported of the
    /// photo, failing that its JPEG, its HEIF, its raw file.
    BestOnly,
    /// That one, then the JPEG, the HEIF and the raw file of the photo.
    WithRaw,
}

/// A file of a photo to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingFile {
    pub path: PathBuf,
    /// Its name, without the folder it is in.
    pub name: String,
    /// Modification time, in seconds since the Unix epoch.
    pub mtime: i64,
}

/// The album of a service photos go into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// The one of this name, made when there is none.
    Named(String),
    /// One the service holds, by what the service calls it: several may
    /// have the same name.
    Held(String),
}

/// A photo to send: its files, the one to show first, and what is said of
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub stem: String,
    pub files: Vec<OutgoingFile>,
    pub said: Annotations,
    /// The address that shows what was last sent of it, if anything was.
    pub before: Option<String>,
    /// The code to write on it, when the service marks what it sends so.
    pub code: Option<String>,
    /// The name it holds of its author.
    pub author: Option<String>,
}

/// A photo or a file that was not published, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotPublished {
    pub name: String,
    pub reason: String,
}

/// A photo a service holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// What the service calls the photo.
    pub id: String,
    /// The address that shows it there.
    pub link: String,
    /// Whether a file of it was sent: not when the service held them all.
    pub new: bool,
    /// The files of the photo the service did not take.
    pub left_out: Vec<NotPublished>,
}

/// What a service is given of the photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sends {
    /// The files themselves.
    Files,
    /// A copy made of each photo.
    Copies,
    /// The same, each with a code of its own.
    CodedCopies,
}

/// What a service does for rangée. An `Err` is a failure that makes going
/// on pointless: the service does not answer, or refuses the account.
pub trait Service {
    /// The name records are kept under: short, lowercase, never changed.
    fn name(&self) -> &'static str;

    fn sends(&self) -> Sends {
        Sends::Files
    }

    /// Whether it is this account that shows what is at `link`, as far as the
    /// address tells: photos may go to several accounts of a service.
    fn shows(&self, _link: &str) -> bool {
        true
    }

    /// Checks that the service answers and takes the account; returns what
    /// to tell the user of it.
    fn check(&self) -> Result<String>;

    /// Sends a photo, or finds it there when the service holds it already.
    /// The inner `Err` says why the service takes none of its files.
    fn send(&self, photo: &Outgoing) -> Result<std::result::Result<Sent, String>>;

    /// Puts photos the service holds into one of its albums. Returns the
    /// address that shows the album.
    fn gather(&self, album: &Destination, ids: &[String]) -> Result<String>;
}

/// What became of the photos to publish.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The photos sent.
    pub new: usize,
    /// The photos the service held already.
    pub already: usize,
    /// The photos and the files the service did not take.
    pub not_published: Vec<NotPublished>,
    /// The address of the album the photos were put into.
    pub album: Option<String>,
}

fn outgoing_file(path: PathBuf) -> Result<OutgoingFile> {
    let changed = fs::metadata(&path)
        .and_then(|about| about.modified())
        .map_err(Error::io(&path))?;
    let mtime = match changed.duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_secs() as i64,
        Err(before) => -(before.duration().as_secs() as i64),
    };
    Ok(OutgoingFile {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path,
        mtime,
    })
}

/// The files to send of a photo of an album: `exports` are the copies
/// other software made of the photos of the album, by their place in it.
pub(crate) fn files_to_send(
    album_dir: &Path,
    photo: &[FileRecord],
    exports: &[String],
    files: Files,
) -> Result<Vec<OutgoingFile>> {
    let stem = &photo[0].stem;
    let mut exported = Vec::new();
    for export in exports {
        if is_export_of(stem, file_part(export)) {
            exported.push(outgoing_file(album_dir.join(export))?);
        }
    }
    let latest = exported.into_iter().max_by_key(|file| file.mtime);
    let own = photo
        .iter()
        .filter(|file| file.kind != Kind::Other)
        .map(|file| OutgoingFile {
            path: album_dir.join(&file.name),
            name: file_part(&file.name).to_string(),
            mtime: file.mtime,
        });
    Ok(match files {
        Files::BestOnly => latest.into_iter().chain(own).take(1).collect(),
        Files::WithRaw => latest.into_iter().chain(own).collect(),
    })
}

/// Where photos go, and how.
struct Sending<'a> {
    service: &'a dyn Service,
    files: Files,
    /// Those to write on the copies, when they are to bear one.
    codes: Option<Codes>,
}

/// Sends the photos of an album named in `stems` to a service and records
/// where each went. Returns what the service calls those it holds.
fn publish_album(
    album_dir: &Path,
    stems: &[String],
    sending: &mut Sending,
    cancel: &AtomicBool,
    report: &mut Report,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Vec<String>> {
    let Sending {
        service,
        files,
        codes,
    } = sending;
    let folder = FolderDb::open_whatever_the_lock(album_dir)?;
    let photos = folder.files_by_photo()?;
    let exports = listed_exports(album_dir)?;
    let recorded = folder.published()?;
    let mut ids = Vec::new();
    let mut changed = false;
    let outcome = (|| {
        for photo in &photos {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let stem = &photo[0].stem;
            if !stems.iter().any(|wanted| wanted.eq_ignore_ascii_case(stem)) {
                continue;
            }
            // The latest one comes first. That of another address is better
            // than none: the service may have moved.
            let mut links = recorded
                .iter()
                .filter(|(photo, published)| photo == stem && published.service == service.name())
                .map(|(_, published)| &published.link);
            let latest = links.clone().next();
            let before = links.find(|link| service.shows(link)).or(latest).cloned();
            let outgoing = Outgoing {
                stem: stem.clone(),
                files: files_to_send(album_dir, photo, &exports, *files)?,
                said: folder.annotations_of(stem)?,
                before: before.clone(),
                code: codes.as_mut().map(Codes::another).transpose()?,
                author: author_of(album_dir, photo, &exports)?,
            };
            let sent = if outgoing.files.is_empty() {
                Err("it has no picture file".to_string())
            } else {
                service.send(&outgoing)?
            };
            match sent {
                Ok(sent) => {
                    // A photo the service held keeps the date it was
                    // recorded with; one rangée knew nothing of gets one.
                    if before.as_ref() != Some(&sent.link) {
                        folder.set_published(
                            stem,
                            &Published {
                                service: service.name().to_string(),
                                at: now_utc(),
                                link: sent.link,
                                code: outgoing.code,
                            },
                        )?;
                        changed = true;
                    }
                    if sent.new {
                        report.new += 1;
                    } else {
                        report.already += 1;
                    }
                    report.not_published.extend(sent.left_out);
                    ids.push(sent.id);
                }
                Err(reason) => report.not_published.push(NotPublished {
                    name: stem.clone(),
                    reason,
                }),
            }
            on_photo(report.new + report.already + report.not_published.len());
        }
        Ok(())
    })();
    // The album says more than it did, also when it stopped on an error:
    // the master is to read it again.
    if changed {
        folder.write_manifest_and_state()?;
    }
    outcome.map(|()| ids)
}

/// Sends photos to a service: for each folder the photos named. Those the service holds already are not
/// sent again. All are then put into the album `into` of the service,
/// when one is given. Each album records where its photos went. `on_photo`
/// is told, after each photo, how many were dealt with. Stopping early is
/// not an error; the service not answering is one, and what was sent
/// before stays recorded.
pub fn publish(
    photos: &[(Folder, Vec<String>)],
    service: &dyn Service,
    files: Files,
    into: Option<&Destination>,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Report> {
    let sends = service.sends();
    // A raw file beside a copy would be the photo without its marks.
    let files = match sends {
        Sends::Files => files,
        Sends::Copies | Sends::CodedCopies => Files::BestOnly,
    };
    let mut sending = Sending {
        service,
        files,
        codes: match sends {
            Sends::CodedCopies => Some(Codes::of(photos.iter().map(|(folder, _)| folder.drive()))?),
            Sends::Files | Sends::Copies => None,
        },
    };
    let mut report = Report::default();
    let mut ids = Vec::new();
    for (album, stems) in photos {
        let held = publish_album(
            &album.dir(),
            stems,
            &mut sending,
            cancel,
            &mut report,
            on_photo,
        )?;
        // Photos with the same picture are one photo there.
        for id in held {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    if let Some(into) = into
        && !ids.is_empty()
    {
        report.album = Some(service.gather(into, &ids)?);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_sent_under_its_own_name_and_not_its_folders() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("DSCF0001.JPG");
        fs::write(&path, "photo").unwrap();
        assert_eq!(outgoing_file(path).unwrap().name, "DSCF0001.JPG");
    }
}
