//! Long jobs, each on its own thread, reporting to the window through messages.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::asked_window::{self, Reply};
use crate::copy_window::Copy;
use crate::costs_window;
use crate::hold_window::stays_told;
use crate::manual::Section;
use crate::memories;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib::{self, format_size};
use rangee_core::album_memory::{
    self, AlbumAway, DriveAlbums, Gathered, Holder, albums_away, files_to_show, pictures_among,
};
use rangee_core::asked::{self, Meaning};
use rangee_core::backup::look::{BroughtBack, Look};
use rangee_core::backup::{Albums, Backup, BackupEvent, Day, as_of, can_restore_in};
use rangee_core::billing::ovh::{self, Ovh};
use rangee_core::billing::{Company, Cost};
use rangee_core::card_cleanup::{
    KeepReason, delete_verified_from_card, delete_verified_from_device,
};
use rangee_core::choose::{
    ToHold, albums_to_hold, have_on_both, have_there_only, keep_all, say_by_default, say_of_album,
    sync_as_chosen,
};
use rangee_core::commons::{self, Commons, Site};
use rangee_core::commons_fields::{Filler, erase_fields};
use rangee_core::describe::{
    Describer, describe_photos, erase_described, installed, photos_never_described,
    photos_to_describe,
};
use rangee_core::device::{self, DeviceFile, Plugged, Usb, Who};
use rangee_core::disk::DiskKind;
use rangee_core::drives::{FaceKey, Folder, OpenDrives, PhotoKey};
use rangee_core::drives::{can_start_in, holds_nothing, was_a_drive};
use rangee_core::elsewhere::{self, FilesElsewhere};
use rangee_core::folder_db::{FolderDb, SaidOfFace};
use rangee_core::glance::{COVERS, card_glance, covers_among, drive_glance};
use rangee_core::groups::borrow_positions;
use rangee_core::identity::Identity;
use rangee_core::image_copy::{CopyAs, jpeg_of};
use rangee_core::immich::Immich;
use rangee_core::import::{
    Batch, ImportEvent, ImportedFile, Outcome, import_batches, import_batches_from, move_batches,
};
use rangee_core::kept_albums::KeptAlbums;
use rangee_core::keyword_tree;
use rangee_core::library_db::{AlbumTarget, DiscrepancyKind, Library, PhotoRow};
use rangee_core::link::{self, Host, SharedAlbum, With};
use rangee_core::link_change;
use rangee_core::lock;
use rangee_core::marks::Marks;
use rangee_core::memories::Subject;
use rangee_core::metadata::{Details, Thumbnail, read_thumbnail};
use rangee_core::other_library::{
    Brought, Fate, Stays, bring, count_brought, empty_brought, look_at, look_at_trashes, move_here,
    trash_brought,
};
use rangee_core::pixelfed::{self, Connecting, Pixelfed, Post};
use rangee_core::places::{Lookup, PlaceKey};
use rangee_core::publish::{Destination, Files, Service, publish};
use rangee_core::quality::{Looking, NotMeasured, erase, fill, fill_among};
use rangee_core::queue::Job;
use rangee_core::rights::Rights;
use rangee_core::s3::{Access, Bucket};
use rangee_core::scan::{
    Kind, is_xmp, scan_card, scan_card_watched, scan_folder, scan_folder_watched,
};
use rangee_core::script;
use rangee_core::search::Search;
use rangee_core::sign_in::Said;
use rangee_core::store::Place;
use rangee_core::tally::{AlbumSum, Drive, DriveSeen, Whereabouts, tally};
use rangee_core::thumbs::{ThumbStore, fill_thumbnails, missing_thumbnails};
use rangee_core::traced;
use rangee_core::verify::{Problem, verify_album};
use rangee_core::web_space::{Refusal, Way, WebAccess, WebSpace};
use rangee_core::written::{erase_text, fill_text};
use rangee_core::xmp::Annotations;

use crate::account_window::{Secret, Tested, Typed};
use crate::accounts::{self, Account, Allowance, Connected};
use crate::accounts_file::{Of, ToKeep};
use crate::album_places::{self, Reach, Reaches};
use crate::albums_page::{AlbumRow, Summed};
use crate::commons::{Known, Sought};
use crate::edit_window::Edited;
use crate::kept;
use crate::known_drives;
use crate::link_window::ToShare;
use crate::local_copies::{LocalCopy, Seen};
use crate::merge_window::{AfterMerge, Settled};
use crate::message::{Compared, Message, PostTexts, ToBackUp, Waiting, post};
use crate::online_backup::{self, Checked, trouble};
use crate::restore_window::{Looked, Restored, Room};
use crate::settings::{SharedPlace, Storage, WhyUnfinished};
use crate::shared_places::{self, RoomLeft};
use crate::window::folder_name;

pub fn finish(sender: &Sender<Message>, task: u64, summary: String, failed: bool) {
    post(sender, Message::Log(summary.clone()));
    post(
        sender,
        Message::Finished {
            task,
            summary,
            failed,
        },
    );
    post(sender, Message::LibraryChanged);
}

/// Brings the master database up to date with the albums on the drive.
pub fn spawn_sync(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    rebuild: bool,
    rule: rangee_core::albums::OtherSidecarRule,
) {
    thread::spawn(move || {
        if let Err(error) = rangee_core::speed::remove_leftover(&root) {
            let what = tr("The file of a speed test cut short could not be deleted");
            post(&sender, Message::Log(format!("{what}: {error}")));
        }
        let result = Library::open_or_create(&root).and_then(|mut library| {
            let report = if rebuild {
                library.rebuild()
            } else {
                library.sync()
            }?;
            // What other software wrote of photos since the last time.
            let (photos, unreadable) = library.take_from_other_sidecars(rule)?;
            if photos > 0 {
                post(
                    &sender,
                    Message::Log(format!(
                        "{photos} {}",
                        tr("photos took hearts, labels, texts or keywords from other software")
                    )),
                );
            }
            for file in unreadable {
                post(
                    &sender,
                    Message::Log(format!("{} {file}", tr("XMP file that cannot be read:"))),
                );
            }
            Ok(report)
        });
        // Files added by hand are no trouble; missing or changed ones are.
        let failed = match &result {
            Ok(report) => report
                .discrepancies
                .iter()
                .any(|found| !matches!(found.kind, DiscrepancyKind::Untracked)),
            Err(_) => true,
        };
        let summary = match result {
            Ok(report) => {
                for album in &report.refreshed {
                    post(
                        &sender,
                        Message::Log(format!("{} {album}", tr("read again:"))),
                    );
                }
                for album in &report.removed {
                    post(
                        &sender,
                        Message::Log(format!("{} {album}", tr("no longer in the library:"))),
                    );
                }
                for discrepancy in &report.discrepancies {
                    let what = match discrepancy.kind {
                        DiscrepancyKind::Untracked => tr("not imported by rangée:"),
                        DiscrepancyKind::Missing => tr("MISSING from the library:"),
                        DiscrepancyKind::Changed => tr("CHANGED since it was imported:"),
                        DiscrepancyKind::Unreadable => tr("XMP file that cannot be read:"),
                        DiscrepancyKind::Scattered => {
                            tr("album in several places, not brought together:")
                        }
                    };
                    post(
                        &sender,
                        Message::Log(format!("{what} {}/{}", discrepancy.album, discrepancy.name)),
                    );
                }
                format!(
                    "{}: {} {}, {} {}, {} {}",
                    tr("Master database up to date"),
                    report.refreshed.len(),
                    tr("albums read again"),
                    report.unchanged,
                    tr("unchanged"),
                    report.discrepancies.len(),
                    tr("files to look at (see the Log)"),
                )
            }
            Err(error) => format!("{}: {error}", tr("Could not update the master database")),
        };
        finish(&sender, task, summary, failed);
    });
}

/// Finds what differs between the active working drive and another copy
/// of its library. Nothing is written.
pub fn spawn_compare(sender: Sender<Message>, here: PathBuf, there: PathBuf, round: u64) {
    thread::spawn(move || {
        let compared = || {
            let last_synced = match Identity::read(&there)? {
                Some(other) => rangee_core::synced::with(&here, &other.copy)?,
                None => None,
            };
            Ok(Compared {
                differences: rangee_core::sync::compare(&here, &there)?,
                last_synced,
            })
        };
        let result = compared().map_err(|error: rangee_core::Error| error.to_string());
        post(
            &sender,
            Message::Compared {
                root: there,
                round,
                result,
            },
        );
    });
}

/// Reads what a copy of the active working drive can hold, to be made in the
/// empty folder at `there`.
pub fn spawn_albums_to_hold(sender: Sender<Message>, here: PathBuf, there: PathBuf) {
    thread::spawn(move || {
        let look = || {
            holds_nothing(&there).map_err(|error| error.to_string())?;
            albums_to_hold(&here, &there).map_err(|error| error.to_string())
        };
        let result = look();
        post(
            &sender,
            Message::AlbumsToHold {
                here,
                there,
                result,
            },
        );
    });
}

/// Makes the active working drive and another copy of its library the same,
/// but for the albums the copy is not to hold, which are deleted from it.
/// `then` is posted when it went to
/// the end with every file brought.
pub fn spawn_sync_copies(
    sender: Sender<Message>,
    task: u64,
    here: PathBuf,
    there: PathBuf,
    then: Option<Message>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let copy = there.clone();
        sync_copies(&sender, task, here, there, then, &cancel);
        post(&sender, Message::CopyAtRest(copy));
    });
}

fn sync_copies(
    sender: &Sender<Message>,
    task: u64,
    here: PathBuf,
    there: PathBuf,
    then: Option<Message>,
    cancel: &AtomicBool,
) {
    use rangee_core::sync::{SyncEvent, compare};
    if let Some(locked) = [&here, &there]
        .into_iter()
        .find(|root| lock::is_locked(root))
    {
        let told = album_places::locked_told(locked);
        return finish(
            sender,
            task,
            format!("{}: {told}", tr("Sync not started")),
            true,
        );
    }
    // Each file is written, then read back: twice its size in all. One
    // that leaves is read once.
    let work = compare(&here, &there).and_then(|differences| {
        let to_here: u64 = differences.to_here.iter().map(|file| file.size).sum();
        let to_hold = albums_to_hold(&here, &there)?;
        let held_here = albums_to_hold(&there, &here)?;
        // What leaves a drive makes room there for what comes.
        let leaving = |held: &ToHold| -> u64 {
            let left = held.albums.iter().filter(|album| !album.held);
            left.map(|album| album.there).sum()
        };
        let to_come = to_hold.albums.iter().filter(|album| album.held);
        let to_there: u64 = to_come.map(|album| album.to_copy).sum();
        let sides = [
            (&here, to_here, leaving(&held_here), held_here.free),
            (&there, to_there, leaving(&to_hold), to_hold.free),
        ];
        let work: u64 = (sides.iter())
            .map(|(_, comes, leaves, _)| 2 * comes + leaves)
            .sum();
        let too_small = sides.into_iter().find_map(|(root, comes, leaves, free)| {
            let needed = comes.saturating_sub(leaves);
            (needed > free).then(|| (folder_name(root), needed, free))
        });
        Ok((work, too_small, to_hold))
    });
    let total = match work {
        Ok((_, Some((drive, needed, free)), _)) => {
            let summary = format!(
                "{}: “{drive}”: {} {}, {} {}. {}",
                tr("Sync not started"),
                tr("To copy:"),
                format_size(needed),
                tr("Free on its disk:"),
                format_size(free),
                tr(
                    "There is not enough room: say “Do not copy” of some albums, or make room on the disk."
                ),
            );
            return finish(sender, task, summary, true);
        }
        Ok((total, _, to_hold)) => {
            // Kept before anything is done, should rangée not run until
            // the end.
            let unfinished = Some(Some(WhyUnfinished::Interrupted));
            if let Err(why) = remember_copy(&here, &there, to_hold, unfinished) {
                post(sender, Message::Log(why));
            }
            total
        }
        Err(error) => {
            let summary = format!(
                "{}: {}",
                tr("Sync not started"),
                album_places::refusal(&error)
            );
            return finish(sender, task, summary, true);
        }
    };
    let mut done = 0u64;
    let progress = |done: u64, text: String| {
        let fraction = if total == 0 {
            1.0
        } else {
            (done as f64 / total as f64).min(1.0)
        };
        let progress = Message::Progress {
            task,
            fraction,
            text,
        };
        post(sender, progress);
    };
    let mut on_event = |event: SyncEvent| match event {
        SyncEvent::Bytes(bytes) => done += bytes,
        SyncEvent::Brought(file) => progress(done, format!("{}/{}", file.folder, file.name)),
        SyncEvent::Checking(folder, stem) => {
            progress(done, format!("{} {folder}/{stem}", tr("Checking")))
        }
        SyncEvent::Failed(file, reason) => post(
            sender,
            Message::Log(format!(
                "{} {}/{}: {reason}",
                tr("NOT brought to the other copy:"),
                file.folder,
                file.name
            )),
        ),
    };
    let when = rangee_core::now_utc();
    let result = sync_as_chosen(&here, &there, &when, cancel, &mut on_event);
    let mut whole = false;
    let mut unfinished = Some(WhyUnfinished::Failed);
    let (summary, failed) = match result {
        Ok(freed) => {
            let mut still = false;
            let mut deleted = Vec::new();
            for drive in [&there, &here] {
                let left = || freed.left.iter().filter(|left| left.drive == **drive);
                let name = folder_name(drive);
                let stays = stays_told(left());
                for line in &stays {
                    let told = tr("Stays on “{}”:").replace("{}", &name);
                    post(sender, Message::Log(format!("{told} {line}")));
                }
                if !stays.is_empty() {
                    still = true;
                    let drive = drive.clone();
                    post(sender, Message::StaysOnDrive { drive, stays });
                }
                let photos: usize = left().map(|left| left.photos).sum();
                if photos > 0 {
                    let told = tr("photos deleted from “{}”").replace("{}", &name);
                    deleted.push(format!("{photos} {told}"));
                }
            }
            let synced = freed.synced;
            let failed = synced.to_here.failed.len() + synced.to_there.failed.len();
            let stopped = freed.stopped;
            whole = !stopped && failed == 0;
            if stopped {
                unfinished = Some(WhyUnfinished::Interrupted);
            } else if whole {
                unfinished = None;
            }
            let mut summary = format!(
                "{}: {} {}, {} {}, {} {}, {} {}, {} {}",
                if stopped {
                    tr("Sync stopped")
                } else {
                    tr("Sync done")
                },
                synced.albums_moved,
                tr("albums renamed or moved"),
                synced.to_here.files + synced.to_there.files,
                tr("files brought"),
                synced.trashed_here + synced.trashed_there,
                tr("photos moved to the trash"),
                synced.folders_merged,
                tr("folders updated"),
                failed,
                tr("files not brought (see the Log)"),
            );
            for told in deleted {
                summary = format!("{summary}, {told}");
            }
            (summary, failed > 0 || still)
        }
        Err(error) => (format!("{}: {error}", tr("Sync failed")), true),
    };
    let seen = look_at_copy(&here, &there, Some(unfinished));
    let copy_seen = |seen| Message::CopySeen {
        main: here.clone(),
        copy: there.clone(),
        seen,
    };
    match seen {
        Ok(seen) => post(sender, copy_seen(Ok(seen))),
        // It went away: what was known of it stays, but for the end.
        Err(why) => {
            if let Err(error) = remember_end(&there, unfinished) {
                post(sender, Message::Log(error.to_string()));
            }
            post(sender, copy_seen(Err(why)));
        }
    }
    finish(sender, task, summary, failed);
    if let Some(then) = then.filter(|_| whole) {
        post(sender, then);
    }
}

/// Looks at what the library at `there` holds that the one at `here` lacks.
pub fn spawn_look_at_other(sender: Sender<Message>, here: PathBuf, there: PathBuf) {
    thread::spawn(move || {
        let result = look_at(&here, &there).map_err(|error| error.to_string());
        post(
            &sender,
            Message::OtherLookedAt {
                here,
                there,
                result,
            },
        );
    });
}

/// Counts the photos of the library at `there` that the one at `here` knows
/// nothing of, then those it holds and lacks something of. Nothing is
/// written.
pub fn spawn_count_to_bring(sender: Sender<Message>, here: PathBuf, there: PathBuf, round: u64) {
    thread::spawn(move || {
        let result = look_at(&here, &there)
            .map(|albums| {
                let photos = || albums.iter().flat_map(|album| &album.photos);
                (
                    photos().filter(|photo| photo.fate == Fate::New).count(),
                    photos()
                        .filter(|photo| photo.fate != Fate::New && photo.brings_something())
                        .count(),
                )
            })
            .map_err(|error| error.to_string());
        post(
            &sender,
            Message::CountedToBring {
                root: there,
                round,
                result,
            },
        );
    });
}

/// Looks at what emptying the trashes of the library at `there` would
/// delete, and counts its photos that are not in a trash.
pub fn spawn_look_at_trashes(sender: Sender<Message>, here: PathBuf, there: PathBuf) {
    thread::spawn(move || {
        let look = || {
            let kept = look_at(&here, &there)?
                .iter()
                .map(|album| album.photos.len())
                .sum();
            Ok((look_at_trashes(&here, &there)?, kept))
        };
        let result = look().map_err(|error: rangee_core::Error| error.to_string());
        post(
            &sender,
            Message::TrashesLookedAt {
                here,
                there,
                result,
            },
        );
    });
}

/// Deletes from the trashes of the library at `there` the photos that are
/// on the one at `here`, `bytes` in all to read there, and those thrown away
/// when asked.
pub fn spawn_empty_brought(
    sender: Sender<Message>,
    task: u64,
    here: PathBuf,
    there: PathBuf,
    thrown_away: bool,
    bytes: u64,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        // Counted twice, as the pace expects of what is copied.
        let mut pace = Pace::new(2 * bytes);
        let reading = tr("Reading the photos of the import library");
        let done = empty_brought(
            &here,
            &there,
            thrown_away,
            &rangee_core::now_utc(),
            &cancel,
            &mut |bytes| {
                if let Some((fraction, text)) = pace.passed(2 * bytes, &reading) {
                    post(
                        &sender,
                        Message::Progress {
                            task,
                            fraction,
                            text,
                        },
                    );
                }
            },
        );
        // What the cards say of that drive is no longer true, also when it
        // failed on the way.
        post(&sender, Message::LibraryChanged);
        let done = match done {
            Ok(done) => done,
            Err(error) => {
                let summary = format!(
                    "{}: {}",
                    tr("The library was not emptied"),
                    album_places::refusal(&error)
                );
                return finish(&sender, task, summary, true);
            }
        };
        for photo in &done.staying {
            post(
                &sender,
                Message::Log(format!(
                    "{} {}/{}",
                    tr("NOT deleted:"),
                    photo.folder,
                    photo.stem
                )),
            );
        }
        let mut parts = Vec::new();
        if done.stopped {
            parts.push(tr("Stopped"));
        }
        parts.push(crate::window::emptied_summary(
            done.photos,
            &gtk::glib::format_size(done.bytes),
        ));
        parts.extend(crate::empty_window::staying(&done));
        let damaged = done
            .staying
            .iter()
            .any(|photo| photo.why == Stays::DamagedHere);
        finish(&sender, task, parts.join(" — "), damaged);
    });
}

/// Renames the albums of the library at `there` that are to be, before
/// photos are brought from it to the one at `here`.
pub fn spawn_rename_there(
    sender: Sender<Message>,
    here: PathBuf,
    there: PathBuf,
    settled: Settled,
) {
    thread::spawn(move || {
        let rename = || {
            if settled.renamed.is_empty() {
                return Ok(());
            }
            let mut library = Library::open_or_create(&there)?;
            for (name, new_name) in &settled.renamed {
                library.rename_album(name, new_name)?;
            }
            Ok(())
        };
        let message = match rename() {
            Ok(()) => Message::NamesSettled {
                here,
                there,
                settled,
            },
            Err(error) => Message::NotDone(album_places::refusal(&error)),
        };
        post(&sender, message);
    });
}

/// Brings to a library the photos of these albums of the one at `there`, and
/// tells how far it is.
fn bring_telling(
    sender: &Sender<Message>,
    task: u64,
    here: &Path,
    there: &Path,
    albums: &[Option<String>],
    cancel: &AtomicBool,
) -> rangee_core::Result<Brought> {
    // Each byte is written once and read back once.
    let total = look_at(here, there)?
        .iter()
        .filter(|album| albums.contains(&album.name))
        .map(|album| 2 * album.bytes())
        .sum();
    let mut library = Library::open_or_create(here)?;
    let mut told = telling_copies(sender, task, total);
    let brought = bring(&mut library, there, albums, cancel, &mut told)?;
    for (place, reason) in &brought.failed {
        post(
            sender,
            Message::Log(format!("{} {place}: {reason}", tr("NOT brought:"))),
        );
    }
    Ok(brought)
}

/// What bringing photos did, and whether something went wrong.
fn brought_summary(brought: &Brought) -> (String, bool) {
    let mut summary = ngettext(
        "{} new photo brought and verified",
        "{} new photos brought and verified",
        brought.photos as u32,
    )
    .replace("{}", &brought.photos.to_string());
    if !brought.failed.is_empty() {
        summary = format!(
            "{summary}, {} {}",
            brought.failed.len(),
            tr("files not brought (see the Log)")
        );
    }
    if let Some(error) = &brought.stopped_by {
        summary = format!("{}: {error} — {summary}", tr("Stopped"));
    } else if brought.stopped {
        summary = format!("{} — {summary}", tr("Stopped"));
    }
    let went_wrong = !brought.failed.is_empty() || brought.stopped_by.is_some();
    (summary, went_wrong)
}

/// Brings to the library at `here` the photos of these albums of the one at
/// `there`, then asks whether those proven to be here go to the trash there.
/// Of those `merged` with another album, it asks what becomes of them.
pub fn spawn_bring(
    sender: Sender<Message>,
    task: u64,
    here: PathBuf,
    there: PathBuf,
    albums: Vec<Option<String>>,
    merged: Vec<String>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut told = Vec::new();
        let mut went_wrong = false;
        let mut work = || -> rangee_core::Result<()> {
            let brought = bring_telling(&sender, task, &here, &there, &albums, &cancel)?;
            // The pages do not wait for the answers below.
            post(&sender, Message::LibraryChanged);
            let (summary, wrong) = brought_summary(&brought);
            told.push(summary);
            went_wrong = wrong;
            if brought.stopped || brought.stopped_by.is_some() {
                return Ok(());
            }
            let (merged, others): (Vec<_>, Vec<_>) = albums
                .iter()
                .cloned()
                .partition(|album| album.as_ref().is_some_and(|name| merged.contains(name)));
            if !others.is_empty() {
                told.push(trash_there(&sender, &here, &there, &others)?);
            }
            if merged.is_empty() {
                return Ok(());
            }
            let (answer, answered) = mpsc::channel();
            post(
                &sender,
                Message::AskAfterMerge {
                    here: here.clone(),
                    there: there.clone(),
                    albums: merged.iter().flatten().cloned().collect(),
                    answer,
                },
            );
            // No answer, the window being gone, changes nothing.
            match answered.recv().unwrap_or(AfterMerge::Leave) {
                AfterMerge::Leave => told.push(nothing_moved()),
                AfterMerge::Trash => told.push(moved_there(&here, &there, &merged)?),
                AfterMerge::Complete => {
                    let merged = names_here(&here, &merged)?;
                    let back = bring_telling(&sender, task, &there, &here, &merged, &cancel)?;
                    let (summary, wrong) = brought_summary(&back);
                    let drive = there.file_name().unwrap_or(there.as_os_str());
                    told.push(format!("{}: {summary}", drive.to_string_lossy()));
                    went_wrong |= wrong;
                }
            }
            Ok(())
        };
        if let Err(error) = work() {
            let error = album_places::refusal(&error);
            told.push(format!("{}: {error}", tr("The photos were not brought")));
            went_wrong = true;
        }
        finish(&sender, task, told.join(". "), went_wrong);
    });
}

/// How the library at `here` writes the names of these albums.
fn names_here(here: &Path, albums: &[Option<String>]) -> rangee_core::Result<Vec<Option<String>>> {
    let library = Library::open_or_create(here)?;
    let named = |name: &String| library.album_named(name);
    albums.iter().flatten().map(named).collect()
}

fn nothing_moved() -> String {
    tr("Nothing moved in the library they come from")
}

/// Moves to the trash at `there` the photos of these albums that are all at
/// `here`, and says how many.
fn moved_there(
    here: &Path,
    there: &Path,
    albums: &[Option<String>],
) -> rangee_core::Result<String> {
    let moved = trash_brought(here, there, albums, &rangee_core::now_utc())?;
    Ok(ngettext(
        "{} photo moved to the trash of the library it comes from",
        "{} photos moved to the trash of the library they come from",
        moved as u32,
    )
    .replace("{}", &moved.to_string()))
}

/// Asks whether the photos of these albums that are all at `here` go to the
/// trash at `there`, and does as told. Returns what to say of it.
fn trash_there(
    sender: &Sender<Message>,
    here: &Path,
    there: &Path,
    albums: &[Option<String>],
) -> rangee_core::Result<String> {
    let photos = count_brought(here, there, albums)?;
    let wanted = photos > 0 && {
        let (answer, answered) = mpsc::channel();
        post(
            sender,
            Message::AskTrashThere {
                photos,
                there: there.to_path_buf(),
                answer,
            },
        );
        // No answer, the window being gone, is a no.
        answered.recv().unwrap_or(false)
    };
    match wanted {
        false => Ok(nothing_moved()),
        true => moved_there(here, there, albums),
    }
}

/// Tells how photos are being copied, `total` being the bytes that will be
/// written and read back.
fn telling_copies(
    sender: &Sender<Message>,
    task: u64,
    total: u64,
) -> impl FnMut(ImportEvent<'_>) + '_ {
    let mut pace = Pace::new(total);
    let mut current = String::new();
    move |event| match event {
        ImportEvent::FileStarted { name, .. } => current = name.to_string(),
        ImportEvent::Bytes(bytes) => {
            if let Some((fraction, text)) = pace.passed(bytes, &current) {
                post(
                    sender,
                    Message::Progress {
                        task,
                        fraction,
                        text,
                    },
                );
            }
        }
        ImportEvent::FileFinished { file, .. } => {
            post(sender, Message::Log(describe(file)));
        }
        ImportEvent::NoThumbnail { name, reason } => post(
            sender,
            Message::Log(format!("{name}: {} ({reason})", tr("no small picture"))),
        ),
    }
}

/// How far a copy is and how fast it goes, told now and then.
struct Pace {
    /// Each byte passes twice: written, then read back.
    total: u64,
    done: u64,
    reported: u64,
    /// When the speed was last measured, and how much had passed.
    measured: (Instant, u64),
    /// Over the last second or so, in bytes of photos per second.
    speed: Option<u64>,
}

impl Pace {
    fn new(total: u64) -> Pace {
        Pace {
            total,
            done: 0,
            reported: 0,
            measured: (Instant::now(), 0),
            speed: None,
        }
    }

    /// Counts bytes that passed. Returns the fraction done and what to say
    /// of `current`, when it is time to tell.
    fn passed(&mut self, bytes: u64, current: &str) -> Option<(f64, String)> {
        self.done += bytes;
        let elapsed = self.measured.0.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let photos = (self.done - self.measured.1) / 2;
            self.speed = Some((photos as f64 / elapsed.as_secs_f64()) as u64);
            self.measured = (Instant::now(), self.done);
        }
        if self.done - self.reported < (self.total / 200).max(1) {
            return None;
        }
        self.reported = self.done;
        let text = match self.speed {
            Some(speed) => format!("{current} — {}/s", gtk::glib::format_size(speed)),
            None => current.to_string(),
        };
        Some((self.done as f64 / self.total.max(1) as f64, text))
    }
}

/// A camera preview as the picture of a tile, made here rather than in the
/// window, which would answer nothing meanwhile.
fn drawn(
    sender: &Sender<Message>,
    preview: &rangee_core::metadata::Thumbnail,
) -> Option<gtk::gdk::Texture> {
    crate::window::cover(preview)
        .inspect_err(|error| post(sender, Message::Log(error.to_string())))
        .ok()
}

/// Reads the camera previews that stand for each line of the Import page.
pub fn spawn_previews(sender: Sender<Message>, round: u64, lines: Vec<Vec<PathBuf>>) {
    thread::spawn(move || {
        for (line, files) in lines.into_iter().enumerate() {
            let mut previews = Vec::new();
            for file in files {
                // A film has no preview to read: it gets a tile of its own.
                let film = file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(rangee_core::film::is_film);
                if film {
                    previews.push((file, None));
                    continue;
                }
                match read_thumbnail(&file) {
                    Ok(preview) => previews.extend(
                        preview
                            .and_then(|preview| drawn(&sender, &preview))
                            .map(|preview| (file.clone(), Some(preview))),
                    ),
                    Err(error) => post(
                        &sender,
                        Message::Notice(format!("{}: {error}", file.display())),
                    ),
                }
            }
            post(
                &sender,
                Message::Previews {
                    round,
                    line,
                    previews,
                },
            );
        }
    });
}

/// Reads the camera previews of the photos alone in their circle on the
/// map: each its index and its file. It stops when the circles were made
/// again, which `current` tells.
pub fn spawn_map_pictures(
    sender: Sender<Message>,
    current: Arc<AtomicU64>,
    round: u64,
    photos: Vec<(usize, PathBuf)>,
) {
    thread::spawn(move || {
        for (photo, file) in photos {
            if current.load(Ordering::Relaxed) != round {
                return;
            }
            match read_thumbnail(&file) {
                Ok(Some(preview)) => post(
                    &sender,
                    Message::MapPicture {
                        round,
                        photo,
                        preview,
                    },
                ),
                // A photo without a preview keeps its plain circle.
                Ok(None) => {}
                Err(error) => post(
                    &sender,
                    Message::Notice(format!("{}: {error}", file.display())),
                ),
            }
        }
    });
}

/// Finds the name of the place of each line of the Import page: on the drive
/// when it was asked before, else from the service, whose answer is kept.
pub fn spawn_place_names(
    sender: Sender<Message>,
    round: u64,
    root: PathBuf,
    service: String,
    language: String,
    lines: Vec<(usize, PlaceKey)>,
) {
    thread::spawn(move || {
        let identity = format!("Rangee/{}", env!("CARGO_PKG_VERSION"));
        let mut lookup = Lookup::new(&service, &identity, &language);
        let named = Library::open_or_create(&root).and_then(|library| {
            for (line, place) in lines {
                let name = match library.place_name(place, &language)? {
                    Some(name) => name,
                    None => {
                        let name = lookup.name(place)?;
                        library.remember_place(place, &language, &name)?;
                        name
                    }
                };
                if !name.is_unknown() {
                    let name = name.label();
                    post(&sender, Message::PlaceNamed { round, line, name });
                }
            }
            Ok(())
        });
        // Without the network, the first failure ends it: the lines keep
        // their coordinates.
        if let Err(error) = named {
            post(&sender, Message::Notice(error.to_string()));
        }
    });
}

/// The small pictures of an album are wanted for the `round`-th filling of
/// the photo grid.
pub struct PicturesWanted {
    pub round: u64,
    pub album: Folder,
}

/// Starts the one thread that reads the small pictures of albums as the
/// grid comes to show their photos. The album asked for last is read
/// first: it is the one on screen after a long scroll. What was asked for
/// an earlier filling of the grid is dropped.
pub fn spawn_small_pictures_worker(
    sender: Sender<Message>,
    current: Arc<AtomicU64>,
) -> mpsc::Sender<PicturesWanted> {
    let (wishes, asked) = mpsc::channel::<PicturesWanted>();
    thread::spawn(move || {
        let mut waiting: Vec<PicturesWanted> = Vec::new();
        loop {
            if waiting.is_empty() {
                match asked.recv() {
                    Ok(wish) => waiting.push(wish),
                    // The window is gone.
                    Err(_) => return,
                }
            }
            waiting.extend(asked.try_iter());
            let Some(PicturesWanted { round, album }) = waiting.pop() else {
                continue;
            };
            if current.load(Ordering::Relaxed) != round {
                continue;
            }
            let read = ThumbStore::open_or_create(&album.dir()).and_then(|store| store.all());
            match read {
                Ok(pictures) => post(
                    &sender,
                    Message::SmallPictures {
                        round,
                        album,
                        pictures,
                    },
                ),
                Err(error) => post(&sender, Message::Notice(error.to_string())),
            }
        }
    });
    wishes
}

/// Looks for the albums of a drive whose photos lack small pictures: those
/// imported before rangée made any, or whose lens has another ratio.
pub fn spawn_thumbnail_check(sender: Sender<Message>, root: PathBuf) {
    thread::spawn(move || {
        let check = || -> rangee_core::Result<(Vec<PathBuf>, usize)> {
            let library = Library::open_or_create(&root)?;
            // Those made before the ratio of their lens was known, or changed.
            rangee_core::lens_ratio::forget_outdated_thumbnails(&library)?;
            let (mut albums, mut photos) = (Vec::new(), 0);
            for path in library.album_paths()? {
                let album_dir = root.join(&path);
                let missing = missing_thumbnails(&album_dir)?;
                if missing > 0 {
                    albums.push(album_dir);
                    photos += missing;
                }
            }
            Ok((albums, photos))
        };
        // The same albums, for two other things they may lack.
        let lenses_unlooked = || -> rangee_core::Result<Vec<String>> {
            let mut albums = Vec::new();
            for path in Library::open_or_create(&root)?.album_paths()? {
                if FolderDb::open_or_create(&root.join(&path))?.only_lens_unlooked()? {
                    albums.push(path);
                }
            }
            Ok(albums)
        };
        // Both are written in the albums: that waits for the drive to be
        // unlocked.
        let locked = lock::is_locked(&root);
        match lenses_unlooked() {
            Ok(albums) if albums.is_empty() || locked => {}
            Ok(albums) => post(
                &sender,
                Message::LensLooksWanted {
                    root: root.clone(),
                    albums,
                },
            ),
            Err(error) => post(&sender, Message::Notice(error.to_string())),
        }
        let unasked = || -> rangee_core::Result<Vec<String>> {
            let mut albums = Vec::new();
            for path in Library::open_or_create(&root)?.album_paths()? {
                if !FolderDb::open_or_create(&root.join(&path))?.how_taken_was_read()? {
                    albums.push(path);
                }
            }
            Ok(albums)
        };
        match unasked() {
            Ok(albums) if albums.is_empty() || locked => {}
            Ok(albums) => post(
                &sender,
                Message::CamerasWanted {
                    root: root.clone(),
                    albums,
                },
            ),
            Err(error) => post(&sender, Message::Notice(error.to_string())),
        }
        match check() {
            Ok((albums, _)) if albums.is_empty() => {}
            Ok((albums, photos)) => post(
                &sender,
                Message::ThumbnailsWanted {
                    root,
                    albums,
                    photos,
                },
            ),
            Err(error) => post(&sender, Message::Notice(error.to_string())),
        }
    });
}

/// Reads what took the photos of the albums imported before that was
/// kept, once for each, and has the master read those albums again.
pub fn spawn_cameras(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    albums: Vec<String>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut found = 0;
        let read = albums.iter().enumerate().try_for_each(|(done, album)| {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let told = FolderDb::open_or_create(&root.join(album))?.catch_up_how_taken(&cancel)?;
            if told > 0 {
                Library::open_or_create(&root)?.refresh_album(&folder_named(album)?)?;
            }
            found += told;
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction: (done + 1) as f64 / albums.len() as f64,
                    text: album.clone(),
                },
            );
            Ok::<(), rangee_core::Error>(())
        });
        let failed = read.is_err();
        let summary = match read {
            Ok(()) if cancel.load(Ordering::Relaxed) => tr("Camera details: stopped"),
            Ok(()) => format!(
                "{}: {found} {}",
                tr("Camera details"),
                tr("photos now say what took them")
            ),
            Err(error) => format!("{}: {error}", tr("Camera details not read")),
        };
        finish(&sender, task, summary, failed);
    });
}

/// Makes the small pictures the given albums lack.
pub fn spawn_thumbnails(
    sender: Sender<Message>,
    task: u64,
    albums: Vec<PathBuf>,
    photos: usize,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut before = 0;
        let mut failed = 0;
        let made = albums.iter().try_for_each(|album_dir| {
            let mut looked_at = 0;
            let without = fill_thumbnails(album_dir, &cancel, &mut |done, _| {
                looked_at = done;
                post(
                    &sender,
                    Message::Progress {
                        task,
                        fraction: ((before + done) as f64 / photos as f64).min(1.0),
                        text: format!("{} / {photos}", before + done),
                    },
                );
            })?;
            before += looked_at;
            for file in &without {
                post(
                    &sender,
                    Message::Log(format!(
                        "{}: {} ({})",
                        file.name,
                        tr("no small picture"),
                        file.reason
                    )),
                );
            }
            failed += without.len();
            Ok::<(), rangee_core::Error>(())
        });
        let not_made = made.is_err();
        let summary = match made {
            Ok(()) if cancel.load(Ordering::Relaxed) => tr("Small pictures: stopped"),
            Ok(()) => format!(
                "{}: {before} {}, {failed} {}",
                tr("Small pictures"),
                tr("photos looked at"),
                tr("files without a readable picture (see the Log)")
            ),
            Err(error) => format!("{}: {error}", tr("Small pictures not made")),
        };
        finish(&sender, task, summary, not_made);
    });
}

/// Erases what a job worked out in folders of a drive, of the photos named
/// when some are, and has the master read each folder again.
pub fn spawn_erase(
    sender: Sender<Message>,
    wanted: Vec<(Folder, Option<Vec<String>>)>,
    jobs: Vec<Job>,
    redo: bool,
) {
    thread::spawn(move || {
        let run = || -> rangee_core::Result<()> {
            for (folder, stems) in &wanted {
                let album_dir = folder.dir();
                for job in &jobs {
                    match job {
                        Job::Measure => erase(&album_dir, MEASURES, stems.as_deref())?,
                        Job::People => erase(&album_dir, FACES, stems.as_deref())?,
                        Job::Text => erase_text(&album_dir, stems.as_deref())?,
                        Job::Describe => erase_described(&album_dir, stems.as_deref())?,
                        Job::Commons => erase_fields(&album_dir, stems.as_deref())?,
                    }
                }
                let mut library = Library::open_or_create(folder.drive())?;
                library.refresh_album(&folder_named(folder)?)?;
                if jobs.contains(&Job::People) {
                    // The faces gone leave their place among people.
                    library.group_people()?;
                }
            }
            Ok(())
        };
        let result = run().map_err(|error| error.to_string());
        post(
            &sender,
            Message::Erased {
                folders: wanted.into_iter().map(|(folder, _)| folder).collect(),
                jobs,
                redo,
                result,
            },
        );
    });
}

const MEASURES: Looking = Looking {
    measures: true,
    faces: false,
};
const FACES: Looking = Looking {
    measures: false,
    faces: true,
};

/// Tells of a file whose text could not be read.
fn not_read(file: &NotMeasured) -> String {
    format!("{}: {} ({})", file.name, tr("text not read"), file.reason)
}

/// Does one job of the queue on one album, on the photos that lack it,
/// and has the master read the album again. `describer` is needed to
/// describe, and `filler` to propose the fields of Commons, with the
/// language places are named in.
pub fn spawn_job(
    sender: Sender<Message>,
    album: Folder,
    job: Job,
    describer: Option<Describer>,
    filler: Option<(Filler, String)>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let album_dir = album.dir();
        let mut progress = |done: usize, total: usize| {
            post(&sender, Message::JobProgress { done, total });
        };
        let no_model = || rangee_core::Error::Describing(tr("no model was chosen"));
        let mut work = || -> rangee_core::Result<Vec<String>> {
            match (job, &describer) {
                (Job::Measure, _) => {
                    let failed = fill(&album_dir, MEASURES, &cancel, &mut progress)?;
                    Ok(failed
                        .into_iter()
                        .map(|file| {
                            format!("{}: {} ({})", file.name, tr("not measured"), file.reason)
                        })
                        .collect())
                }
                (Job::People, _) => {
                    fill(&album_dir, FACES, &cancel, &mut progress)?;
                    Ok(Vec::new())
                }
                (Job::Text, _) => Ok(fill_text(&album_dir, None, &cancel, &mut progress)?
                    .iter()
                    .map(not_read)
                    .collect()),
                (Job::Describe, Some(describer)) => {
                    let stems = photos_to_describe(&album_dir, None, describer.writes_texts())?;
                    let told =
                        describe_photos(&album_dir, &stems, describer, &cancel, &mut |done| {
                            progress(done, stems.len())
                        })?;
                    Ok(told
                        .into_iter()
                        .map(|photo| {
                            format!("{}: {} ({})", photo.name, tr("not described"), photo.reason)
                        })
                        .collect())
                }
                (Job::Commons, _) => {
                    let (filler, places_in) = filler.as_ref().ok_or_else(no_model)?;
                    let library = Library::open_or_create(album.drive())?;
                    let place_of = |stem: &str| {
                        let place = library.place_of(&album, stem, places_in)?;
                        Ok(place.map_or(String::new(), |place| {
                            let names = [place.district, place.city, place.country];
                            let known = names.into_iter().filter(|name| !name.is_empty());
                            known.collect::<Vec<_>>().join(", ")
                        }))
                    };
                    let target = folder_named(&album)?;
                    let told = filler.fill(
                        &album_dir,
                        target.name(),
                        &place_of,
                        &cancel,
                        &mut progress,
                    )?;
                    Ok(told
                        .into_iter()
                        .map(|photo| {
                            format!("{}: {} ({})", photo.name, tr("not filled in"), photo.reason)
                        })
                        .collect())
                }
                (Job::Describe, None) => Err(no_model()),
            }
        };
        let mut run = || -> rangee_core::Result<()> {
            let worked = work();
            // Also after a failure: what was written before it is on the
            // drive.
            let mut library = Library::open_or_create(album.drive())?;
            library.refresh_album(&folder_named(&album)?)?;
            if job == Job::Measure {
                library.compare_neighbours()?;
            }
            if job == Job::People {
                // The faces just found take their place among people.
                library.group_people()?;
            }
            for line in worked? {
                post(&sender, Message::Log(line));
            }
            Ok(())
        };
        let result = run()
            .map(|()| !cancel.load(Ordering::Relaxed))
            .map_err(|error| error.to_string());
        post(&sender, Message::JobEnded { album, job, result });
    });
}

/// Reads the small pictures of faces of a drive, album by album.
pub fn spawn_load_face_pictures(sender: Sender<Message>, round: Option<u64>, faces: Vec<FaceKey>) {
    thread::spawn(move || {
        let mut albums: Vec<&Folder> = faces.iter().map(|(album, ..)| album).collect();
        albums.dedup();
        for album in albums {
            let folder = FolderDb::open_or_create(&album.dir());
            let pictures = faces
                .iter()
                .filter(|(of, ..)| of == album)
                .map(|key| {
                    let picture = match &folder {
                        Ok(folder) => folder
                            .face_picture(&key.1, key.2)
                            .map_err(|error| error.to_string())
                            .and_then(|jpeg| jpeg.ok_or_else(|| tr("no such face")))
                            .and_then(|jpeg| {
                                gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_owned(jpeg))
                                    .map_err(|error| error.to_string())
                            }),
                        Err(error) => Err(error.to_string()),
                    };
                    (key.clone(), picture)
                })
                .collect();
            post(&sender, Message::FacePicturesLoaded { round, pictures });
        }
    });
}

/// Asks Ollama which models it holds.
pub fn spawn_list_models(sender: Sender<Message>, address: String) {
    thread::spawn(move || {
        let result = installed(&address).map_err(|error| error.to_string());
        post(&sender, Message::DescribeModelsListed { address, result });
    });
}

/// Works out all that is missing of the photos given, each folder with the
/// names of its photos: quality, look-alikes and people first, which take
/// little and are shown at once, then the text written on them, then
/// descriptions when there is a `describer`; people and text only when
/// `with` holds these jobs. Only what the user left empty is written.
pub fn spawn_process(
    sender: Sender<Message>,
    task: u64,
    wanted: Vec<(Folder, Vec<String>)>,
    with: Vec<Job>,
    describer: Option<Describer>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let photos: usize = wanted.iter().map(|(_, stems)| stems.len()).sum();
        let (with_faces, with_text) = (with.contains(&Job::People), with.contains(&Job::Text));
        let steps = photos * (1 + usize::from(with_text) + usize::from(describer.is_some()));
        // `earlier` is how many photos the steps before this one looked at.
        let tell = |step: &str, earlier: usize, done: usize| {
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction: ((earlier + done) as f64 / steps as f64).min(1.0),
                    text: format!("{step} — {done} / {photos}"),
                },
            );
        };
        let stopped = || cancel.load(Ordering::Relaxed);
        let log = |name: &str, what: String, reason: &str| {
            post(&sender, Message::Log(format!("{name}: {what} ({reason})")));
        };
        // What was written before a failure is on the drive: the master
        // reads the album again in any case.
        let refresh = |folder: &Folder| -> rangee_core::Result<Library> {
            let mut library = Library::open_or_create(folder.drive())?;
            library.refresh_album(&folder_named(folder)?)?;
            library.compare_neighbours()?;
            Ok(library)
        };
        let run = || -> rangee_core::Result<()> {
            let mut before = 0;
            for (folder, stems) in &wanted {
                let looked = fill_among(
                    &folder.dir(),
                    Looking {
                        measures: true,
                        faces: with_faces,
                    },
                    Some(stems),
                    &cancel,
                    &mut |done, _| {
                        let step = match with_faces {
                            true => tr("Quality, look-alikes and people"),
                            false => tr("Quality and look-alikes"),
                        };
                        tell(&step, 0, before + done);
                    },
                );
                refresh(folder)?.group_people()?;
                for file in looked? {
                    log(&file.name, tr("not measured"), &file.reason);
                }
                before += stems.len();
                if stopped() {
                    return Ok(());
                }
            }
            post(&sender, Message::LibraryChanged);
            if with_text {
                let mut before = 0;
                for (folder, stems) in &wanted {
                    let read = fill_text(&folder.dir(), Some(stems), &cancel, &mut |done, _| {
                        tell(&tr("Reading text"), photos, before + done);
                    });
                    refresh(folder)?;
                    for file in read? {
                        post(&sender, Message::Log(not_read(&file)));
                    }
                    before += stems.len();
                    if stopped() {
                        return Ok(());
                    }
                }
                post(&sender, Message::LibraryChanged);
            }
            let Some(describer) = &describer else {
                return Ok(());
            };
            let mut before = 0;
            for (folder, stems) in &wanted {
                let album_dir = folder.dir();
                let waiting = photos_never_described(&album_dir, stems, describer.writes_texts())?;
                let told = describe_photos(&album_dir, &waiting, describer, &cancel, &mut |done| {
                    tell(&tr("Describing"), steps - photos, before + done);
                });
                refresh(folder)?;
                for photo in told? {
                    log(&photo.name, tr("not described"), &photo.reason);
                }
                before += stems.len();
                if stopped() {
                    return Ok(());
                }
            }
            Ok(())
        };
        let ran = run();
        let failed = ran.is_err();
        let title = tr("Analysing photos");
        let summary = match ran {
            Err(error) => format!("{title}: {error}"),
            Ok(()) if stopped() => format!("{title}: {}", tr("stopped")),
            Ok(()) => format!("{title}: {photos} {}", tr("photos looked at")),
        };
        post(&sender, Message::LibraryChanged);
        post(&sender, Message::Processed { stopped: stopped() });
        finish(&sender, task, summary, failed);
    });
}

/// Sorts these keywords in the tree of the drive, which is shown as it
/// fills, then has the XMP files of their photos follow. The words of the
/// list have their place; the model, when there is one, is asked about the
/// others. The user did not ask for it: a model that does not answer is told
/// without the sound and the colour of an error.
pub fn spawn_sort_keywords(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    words: Vec<String>,
    describer: Option<Describer>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let count = words.len();
        let progress = |fraction: f64, text: String| {
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction,
                    text,
                },
            );
        };
        // Those placed here: a user may have placed others meanwhile.
        let mut moved = Vec::new();
        let mut run = || -> rangee_core::Result<()> {
            let (tree, asked) = keyword_tree::change(&root, |tree| {
                moved.extend(words.iter().filter(|word| tree.settle(word)).cloned());
                let unknown = words.iter().filter(|word| tree.position(word).is_none());
                (tree.clone(), unknown.cloned().collect::<Vec<_>>())
            })?;
            post(&sender, Message::KeywordTreeChanged);
            let settled = count - asked.len();
            let mut placing = |done: usize, placed: &[rangee_core::describe::Placed]| {
                keyword_tree::change(&root, |tree| {
                    for (word, branch, group) in placed {
                        if tree.put(word, *branch, group, false) {
                            moved.push(word.clone());
                        }
                    }
                })?;
                // Asking takes nearly all the time, writing the rest.
                progress(
                    0.9 * (settled + done) as f64 / count as f64,
                    format!("{} / {count}", settled + done),
                );
                post(&sender, Message::KeywordTreeChanged);
                Ok(())
            };
            let sorting = match &describer {
                Some(describer) => describer.sort_keywords(&asked, &tree, &cancel, &mut placing),
                None => Ok(true),
            };
            // Also after a failure, for those sorted before it.
            Library::open_or_create(&root)?.write_branches(
                &moved,
                &AtomicBool::new(false),
                &mut |done, of| {
                    progress(
                        0.9 + 0.1 * done as f64 / of as f64,
                        format!("{} — {done} / {of}", tr("Writing the XMP files")),
                    );
                },
            )?;
            sorting.map(|_| ())
        };
        let ran = run();
        let stopped = cancel.load(Ordering::Relaxed);
        let summary = match &ran {
            Ok(()) if stopped => tr("stopped"),
            Ok(()) => format!("{count} {}", tr("keywords")),
            Err(error) => error.to_string(),
        };
        post(
            &sender,
            Message::KeywordsSorted {
                again: ran.is_ok() && !stopped,
            },
        );
        finish(
            &sender,
            task,
            format!("{}: {summary}", tr("Sorting the keywords")),
            false,
        );
    });
}

/// Only what is wrong with a service: it is written beside its name.
fn reason(error: rangee_core::Error) -> String {
    match error {
        rangee_core::Error::Publishing(reason) => reason,
        error => album_places::refusal(&error),
    }
}

/// What the browser shows once the user answered there.
fn said_in_browser() -> Said {
    Said {
        connected: tr("Your account is connected. You can close this page and go back to rangée."),
        not_connected: tr("Your account is not connected. Go back to rangée to try again."),
    }
}

/// Connects an account on Wikimedia Commons: has its page opened, waits for
/// the user to say yes there, and tells the keys then given. Once stopped,
/// says nothing.
pub fn spawn_connect_commons(sender: Sender<Message>, site: Site, stop: Arc<AtomicBool>) {
    thread::spawn(move || {
        let connecting = match commons::Connecting::start(site.clone()) {
            Ok(connecting) => connecting,
            Err(error) => {
                post(&sender, Message::CommonsAsks(Err(reason(error))));
                return;
            }
        };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        post(&sender, Message::CommonsAsks(Ok(connecting.page())));
        let connected = connecting
            .keys(&said_in_browser(), &stop)
            .and_then(|keys| {
                keys.map(|keys| {
                    let (account, new) = Commons::open(site, &keys)?;
                    Ok(Connected {
                        address: String::new(),
                        user: account.name().to_string(),
                        key: new.unwrap_or(keys).to_text(),
                    })
                })
                .transpose()
            })
            .map_err(reason);
        if !stop.load(Ordering::Relaxed) {
            post(&sender, Message::CommonsConnected(connected));
        }
    });
}

/// An account on Commons, with the keys the keyring holds. Those given in
/// place of old ones are kept at once: the old ones open nothing any longer.
fn commons_account(site: Site, account: &Account) -> Result<Commons, String> {
    let kept = crate::keyring::key_of(&account.kept_under)
        .map_err(|error| format!("{}: {error}", tr("The keyring does not answer")))?;
    let keys = kept
        .and_then(|text| commons::Keys::parse(&text))
        .ok_or_else(|| {
            tr(
                "The key of your Wikimedia account is gone: in the settings, under Accounts, press Edit beside it, then Connect",
            )
        })?;
    let (opened, new) = Commons::open(site, &keys).map_err(reason)?;
    if let Some(new) = new {
        crate::keyring::keep_key(&account.kept_under, &new.to_text())
            .map_err(|error| format!("{}: {error}", tr("The key could not be saved")))?;
    }
    Ok(opened)
}

/// Reads when and where these photos were taken and who is on them, for the
/// window that asks what their pages are to say.
pub fn spawn_commons_taken(sender: Sender<Message>, account: u32, photos: Vec<PhotoKey>) {
    thread::spawn(move || {
        let known = photos
            .into_iter()
            .map(|(folder, stem)| {
                let album = folder.dir();
                let read = commons::Taken::of(&album, &stem).and_then(|taken| {
                    let folder = FolderDb::open_read_only(&album)?;
                    let fields = folder.commons_fields()?.into_iter();
                    let fields = fields
                        .into_iter()
                        .find(|(of, _)| of.eq_ignore_ascii_case(&stem));
                    Ok((
                        taken,
                        folder.people_of(&stem)?,
                        fields.map(|(_, fields)| fields),
                    ))
                });
                match read {
                    Ok((taken, people, fields)) => Ok(Known {
                        fields,
                        folder,
                        stem,
                        taken,
                        people,
                    }),
                    Err(error) => Err(format!("{stem}: {}", reason(error))),
                }
            })
            .collect();
        post(&sender, Message::CommonsTaken(account, known));
    });
}

/// Looks in these libraries for the shared photo a copy was made of. Nothing
/// is told once it is stopped.
pub fn spawn_trace(
    sender: Sender<Message>,
    drives: Vec<PathBuf>,
    copy: Copy,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut so_far = traced::Search {
            found: None,
            compared: 0,
            unread: 0,
        };
        let copy = match copy {
            Copy::File(file) => traced::read_copy(&file).map_err(reason),
            Copy::Picture(picture) => Ok(traced::FoundCopy::new(&picture)),
        };
        let last = drives.len().saturating_sub(1);
        for (nth, root) in drives.into_iter().enumerate() {
            let looked = match &copy {
                Ok(copy) => traced::photo_of(&root, copy, &stop).map_err(reason),
                Err(error) => Err(error.clone()),
            };
            let told = match looked {
                Ok(None) => return,
                Ok(Some(looked)) => {
                    so_far.compared += looked.compared;
                    so_far.unread += looked.unread;
                    so_far.found = looked.found;
                    if so_far.found.is_none() && nth < last {
                        continue;
                    }
                    Ok(so_far)
                }
                Err(error) => Err(error),
            };
            return post(&sender, Message::CopyTraced { root, told });
        }
    });
}

/// Searches for `text`, told in this language, for the window that asks what
/// the page of a photo is to say.
pub fn spawn_search_commons(
    sender: Sender<Message>,
    site: Site,
    sought: Sought,
    text: String,
    language: &'static str,
) {
    thread::spawn(move || {
        let found = match sought {
            Sought::Subjects => commons::search_subjects(site, &text, language),
            Sought::Categories => commons::search_categories(site, &text),
            Sought::Events => commons::search_events(site, &text),
        }
        .map_err(reason);
        post(
            &sender,
            Message::CommonsFound {
                sought,
                text,
                found,
            },
        );
    });
}

/// Asks whether the page of a subject on Wikidata shows a picture. Nobody
/// waits for it: when Wikidata does not say, no box offers to add one.
pub fn spawn_ask_pictured(sender: Sender<Message>, site: Site, id: String) {
    thread::spawn(move || match commons::is_pictured(site, &id) {
        Ok(pictured) => post(&sender, Message::Pictured { id, pictured }),
        Err(error) => {
            let what = tr("Wikidata did not say whether this subject has a picture");
            post(
                &sender,
                Message::Log(format!("{what}: {id} ({})", reason(error))),
            );
        }
    });
}

/// Creates a subject in Wikidata for a photo of the window. Its page is told
/// in the Log, that stays once the window is closed.
pub fn spawn_create_subject(
    sender: Sender<Message>,
    site: Site,
    account: Account,
    folder: Folder,
    stem: String,
    new: commons::NewSubject,
) {
    thread::spawn(move || {
        let wikidata = site.wikidata.clone();
        let created = commons_account(site, &account)
            .and_then(|account| account.create_subject(&new).map_err(reason));
        let said = match &created {
            Ok(found) => format!(
                "{}: {} — {wikidata}/wiki/{}",
                tr("Created in Wikidata"),
                found.name,
                found.id
            ),
            Err(why) => format!("{}: {} ({why})", tr("Not created in Wikidata"), new.name),
        };
        post(&sender, Message::Log(said));
        post(
            &sender,
            Message::SubjectCreated {
                folder,
                stem,
                created,
            },
        );
    });
}

/// Asks whether titles are free one after the other, as Wikimedia wants.
pub fn spawn_check_commons_titles(sender: Sender<Message>, site: Site, titles: Vec<String>) {
    thread::spawn(move || {
        for title in titles {
            let free = commons::is_free(site.clone(), &title).map_err(reason);
            post(&sender, Message::CommonsTitle { title, free });
        }
    });
}

/// How many of the photos that went wrong the line of the task tells; the
/// Log tells all.
const WRONG_TOLD: usize = 3;

/// What became of the photos sent to Commons.
#[derive(Default)]
struct OnCommons {
    links: Vec<String>,
    /// Those that went wrong, with why.
    wrong: Vec<String>,
    stopped: bool,
}

impl OnCommons {
    /// In one line, for `count` photos, and whether the user should look.
    fn summary(&self, shared_there: &str, count: usize) -> (String, bool) {
        let mut said = match self.links.as_slice() {
            [] => tr("Photos not shared"),
            [link] if count == 1 => format!("{shared_there}: {link}"),
            links => format!("{shared_there}: {} / {count}", links.len()),
        };
        if self.stopped {
            said = format!("{said} — {}", tr("stopped"));
        }
        if !self.wrong.is_empty() {
            let shown = &self.wrong[..self.wrong.len().min(WRONG_TOLD)];
            let more = if shown.len() < self.wrong.len() {
                "; …"
            } else {
                ""
            };
            said = format!("{said} — {}{more}", shown.join("; "));
        }
        (said, !self.wrong.is_empty())
    }
}

/// Shares photos on Commons as a task, one after the other. One that fails
/// does not hold the others back.
pub fn spawn_share_on_commons(
    sender: Sender<Message>,
    task: u64,
    site: Site,
    account: Account,
    pages: Vec<commons::Page>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let shared_there = match site.service == commons::NAME {
            true => tr("Shared on Wikimedia Commons"),
            false => tr("Shared on the test site of Wikimedia Commons"),
        };
        let count = pages.len();
        let mut account = match commons_account(site, &account) {
            Ok(account) => account,
            Err(reason) => {
                post(&sender, Message::Published);
                let summary = format!("{}: {reason}", tr("Photos not shared"));
                return finish(&sender, task, summary, true);
            }
        };
        let done = Rc::new(Cell::new(0));
        let tell = {
            let (sender, done) = (sender.clone(), done.clone());
            move |more: &str| {
                let progress = Message::Progress {
                    task,
                    fraction: done.get() as f64 / count as f64,
                    text: format!("{} / {count}{more}", done.get()),
                };
                post(&sender, progress);
            }
        };
        let waiting = tell.clone();
        account.tell_waits(move |wait| {
            let said = tr("Wikimedia asks rangée to slow down: it goes on in {} seconds")
                .replace("{}", &wait.as_secs().to_string());
            waiting(&format!(" — {said}"));
        });
        let mut became = OnCommons::default();
        for page in &pages {
            tell("");
            match commons::share(page, &account, &cancel).map_err(reason) {
                Ok(Some(shared)) => {
                    let (folder, stem) = (page.folder.clone(), page.stem.clone());
                    post(&sender, Message::OnCommons { folder, stem });
                    if count > 1 {
                        post(
                            &sender,
                            Message::Log(format!("{shared_there}: {}", shared.link)),
                        );
                    }
                    became.links.push(shared.link);
                    if let Some(why) = shared.without_data {
                        let what = tr("its captions and subjects were not taken");
                        became.wrong.push(format!("{}: {what} ({why})", page.stem));
                    }
                    for why in shared.not_shown_for {
                        let what = tr("Wikidata does not show it");
                        became.wrong.push(format!("{}: {what} ({why})", page.stem));
                    }
                }
                Ok(None) => {
                    became.stopped = true;
                    break;
                }
                Err(why) => {
                    let wrong = format!("{}: {why}", page.stem);
                    post(&sender, Message::Log(wrong.clone()));
                    became.wrong.push(wrong);
                }
            }
            done.set(done.get() + 1);
        }
        if let Err(error) = read_again(pages.iter().map(|page| &page.folder)) {
            became.wrong.push(error.to_string());
        }
        let (summary, failed) = became.summary(&shared_there, count);
        post(&sender, Message::Published);
        finish(&sender, task, summary, failed);
    });
}

/// Connects an account on the Pixelfed server at `address`: tells it of
/// rangée, has its page opened, waits for the user to say yes there, and
/// tells the key it then gives. Once stopped, says nothing.
pub fn spawn_connect_pixelfed(sender: Sender<Message>, address: String, stop: Arc<AtomicBool>) {
    thread::spawn(move || {
        let connecting = match Connecting::start(&address) {
            Ok(connecting) => connecting,
            Err(error) => {
                post(&sender, Message::PixelfedAsks(Err(reason(error))));
                return;
            }
        };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        post(&sender, Message::PixelfedAsks(Ok(connecting.page())));
        let connected = connecting
            .key(&said_in_browser(), &stop)
            .and_then(|key| {
                key.map(|key| {
                    let user = Pixelfed::new(connecting.address(), &key)?.check()?;
                    Ok(Connected {
                        address: connecting.address().to_string(),
                        user,
                        key,
                    })
                })
                .transpose()
            })
            .map_err(reason);
        if stop.load(Ordering::Relaxed) {
            return;
        }
        post(&sender, Message::PixelfedConnected(connected));
    });
}

/// An account of Pixelfed, with the key the keyring holds.
fn pixelfed_account(account: &Account) -> Result<Pixelfed, String> {
    match crate::keyring::key_of(&account.kept_under) {
        Ok(Some(key)) => Pixelfed::new(&account.address, &key).map_err(|error| error.to_string()),
        Ok(None) => Err(tr(
            "The key of your Pixelfed account is gone: in the settings, under Accounts, press Edit beside it, then Connect",
        )),
        Err(error) => Err(format!("{}: {error}", tr("The keyring does not answer"))),
    }
}

/// Asks the server what it takes in a post.
pub fn spawn_post_limits(sender: Sender<Message>, account: Account) {
    thread::spawn(move || {
        let limits = pixelfed_account(&account)
            .and_then(|account| account.limits().map_err(|error| error.to_string()));
        let account = account.id;
        post(&sender, Message::PostLimits { account, limits });
    });
}

/// Reads what took each of these photos, for the window that asks what to
/// post.
pub fn spawn_post_cameras(sender: Sender<Message>, photos: Vec<PhotoKey>) {
    thread::spawn(move || {
        for (folder, stem) in photos {
            match pixelfed::Camera::of(&folder.dir(), &stem) {
                Ok(camera) => post(
                    &sender,
                    Message::PostCamera {
                        folder: folder.clone(),
                        stem,
                        camera,
                    },
                ),
                Err(error) => post(&sender, Message::Log(format!("{stem}: {error}"))),
            }
        }
    });
}

/// Asks the server which places have this name. `taken_at` is where the
/// photos were taken, when it is not the user who asks.
pub fn spawn_find_post_places(
    sender: Sender<Message>,
    account: Account,
    name: String,
    taken_at: Option<rangee_core::places::PlaceName>,
) {
    thread::spawn(move || {
        let found = pixelfed_account(&account)
            .and_then(|account| account.places(&name).map_err(|error| error.to_string()));
        post(
            &sender,
            Message::PostPlaces {
                account: account.id,
                found,
                taken_at,
            },
        );
    });
}

/// Has the model write the text of a post out of what is `said` of its
/// photos, and translate their descriptions. Nothing is told once `stop` is
/// set: the window that waited is closed.
pub fn spawn_write_post(
    sender: Sender<Message>,
    model: rangee_core::describe::Describer,
    album: Option<String>,
    said: Vec<String>,
    temperature: f64,
    to_translate: Vec<String>,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let write = || -> rangee_core::Result<PostTexts> {
            let mut texts = PostTexts {
                text: model.text_of_post(album.as_deref(), &said, temperature)?,
                ..PostTexts::default()
            };
            for text in to_translate {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let translated = model.translate(&text)?;
                texts.translated.insert(text, translated);
            }
            Ok(texts)
        };
        let written = write().map_err(|error| error.to_string());
        if !stop.load(Ordering::Relaxed) {
            post(&sender, Message::PostWritten(written));
        }
    });
}

/// Has a model read a sentence typed in the address bar: the photos it asks
/// for are looked for in the library at `root`, its keywords being shown in
/// `language`, and a question about the program is answered out of the
/// `manual`. Nothing is told once `stop` is set.
pub fn spawn_ask(
    sender: Sender<Message>,
    model: Describer,
    sentence: String,
    root: Option<PathBuf>,
    language: &'static str,
    manual: Vec<Section>,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let stopped = || stop.load(Ordering::Relaxed);
        let ask = || -> Result<Reply, String> {
            let said = |error: rangee_core::Error| error.to_string();
            let today = chrono::Local::now().date_naive();
            let wanted = match model.understand(&sentence, today).map_err(said)? {
                Meaning::Photos(wanted) => wanted,
                Meaning::Help if stopped() => return Err(tr("stopped")),
                Meaning::Help => {
                    let titles: Vec<&str> = manual.iter().map(|part| part.title.as_str()).collect();
                    let chosen = model.parts_that_answer(&sentence, &titles).map_err(said)?;
                    let parts: Vec<&Section> = chosen.iter().map(|at| &manual[*at]).collect();
                    let first = parts.first().ok_or_else(|| tr("Not found"))?;
                    let told: Vec<(&str, &str)> = parts
                        .iter()
                        .map(|part| (part.title.as_str(), part.text.as_str()))
                        .collect();
                    if stopped() {
                        return Err(tr("stopped"));
                    }
                    let features = asked_window::features();
                    let named: Vec<(&str, &str)> = features
                        .iter()
                        .map(|feature| (feature.name.as_str(), feature.purpose))
                        .collect();
                    let answer = model.answer(&sentence, &told, &named).map_err(said)?;
                    return Ok(Reply::Answer {
                        text: answer.text,
                        feature: answer.feature,
                        part: first.heading.clone(),
                    });
                }
            };
            let root = root.ok_or_else(|| tr("Open a library first."))?;
            let library = Library::open_or_create(&root).map_err(said)?;
            let (search, left_out) =
                asked::search_for(&library, &wanted, language).map_err(said)?;
            Ok(Reply::Photos { search, left_out })
        };
        let told = ask();
        if !stopped() {
            post(&sender, Message::Asked(told));
        }
    });
}

/// Reads these folders again, each for the drive it is on.
fn read_again<'a>(folders: impl IntoIterator<Item = &'a Folder>) -> rangee_core::Result<()> {
    for folder in folders.into_iter().collect::<BTreeSet<_>>() {
        Library::open_or_create(folder.drive())?.refresh_album(&folder_named(folder)?)?;
    }
    Ok(())
}

/// Shares photos in a post on Pixelfed as a task.
pub fn spawn_post(
    sender: Sender<Message>,
    task: u64,
    account: Account,
    to_post: Post,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let photos = to_post.photos.len();
        let shared = pixelfed_account(&account).and_then(|account| {
            pixelfed::share(&to_post, &account, &cancel, &mut |sent| {
                post(
                    &sender,
                    Message::Progress {
                        task,
                        fraction: sent as f64 / photos as f64,
                        text: format!("{sent} / {photos}"),
                    },
                );
            })
            .map_err(|error| error.to_string())
        });
        let recorded = || read_again(to_post.photos.iter().map(|photo| &photo.folder));
        let (summary, failed) = match shared {
            Ok(Some(link)) => match recorded() {
                Ok(()) => (format!("{}: {link}", tr("Shared on Pixelfed")), false),
                Err(error) => (
                    format!("{}: {link} ({error})", tr("Shared on Pixelfed")),
                    true,
                ),
            },
            Ok(None) => (
                format!("{} — {}", tr("Photos not shared"), tr("stopped")),
                false,
            ),
            Err(reason) => (format!("{}: {reason}", tr("Photos not shared")), true),
        };
        post(&sender, Message::Published);
        finish(&sender, task, summary, failed);
    });
}

/// Forgets every key of the keyring that is rangée's.
pub fn spawn_forget_keys(sender: Sender<Message>) {
    thread::spawn(move || {
        let forgotten = crate::keyring::forget_all();
        post(&sender, Message::KeysForgotten(forgotten));
    });
}

/// Keeps the keys or the password of an account in the keyring, typed or
/// copied from those of another one.
pub fn spawn_keep_account_secret(sender: Sender<Message>, account: Account, secret: Secret) {
    thread::spawn(move || {
        let kept = secret_of(secret, &account).and_then(|secret| {
            crate::keyring::keep_key(&account.kept_under, &secret)
                .map(|()| !secret.is_empty())
                .map_err(|error| format!("{}: {error}", tr("The keyring does not answer")))
        });
        post(
            &sender,
            match kept {
                Ok(saved) => Message::AccountSecretSaved {
                    id: account.id,
                    saved,
                },
                Err(why) => Message::AccountNotKept(why),
            },
        );
    });
}

/// Keeps in the keyring the secrets that came from another computer with
/// their accounts.
pub fn spawn_keep_secrets(sender: Sender<Message>, secrets: Vec<ToKeep>) {
    thread::spawn(move || {
        for secret in secrets {
            let (kept_as, said) = match secret.of {
                Of::Account { id, kept_under } => {
                    (kept_under, Message::AccountSecretSaved { id, saved: true })
                }
                Of::Backup(id) => (
                    kept_under(BACKUP_PASSPHRASE, id),
                    Message::BackupPassphraseSaved(id, true),
                ),
            };
            let said = match crate::keyring::keep_key(&kept_as, &secret.secret) {
                Ok(()) => said,
                Err(error) => Message::AccountNotKept(format!(
                    "{}: {error}",
                    tr("The keyring does not answer")
                )),
            };
            post(&sender, said);
        }
    });
}

/// Removes the keys or the password of an account from the keyring, and the
/// passphrases of the storages reached with it: it is then to leave the list.
pub fn spawn_forget_account(sender: Sender<Message>, account: Account, storages: Vec<u32>) {
    thread::spawn(move || {
        let passphrases = storages.iter().map(|id| kept_under(BACKUP_PASSPHRASE, *id));
        let mut names = std::iter::once(account.kept_under).chain(passphrases);
        let forgotten = names.try_for_each(|name| crate::keyring::keep_key(&name, ""));
        post(
            &sender,
            match forgotten {
                Ok(()) => Message::AccountForgotten(account.id),
                Err(error) => Message::AccountNotKept(format!(
                    "{}: {error}",
                    tr("The keyring does not answer")
                )),
            },
        );
    });
}

/// What an account is opened with, typed or kept, or why there is none.
fn secret_of(secret: Secret, account: &Account) -> Result<String, String> {
    match secret {
        Secret::Typed(secret) => Ok(secret),
        Secret::KeptUnder(name) => secret_kept(&name, account),
    }
}

/// What the keyring has for an account; nothing for an SSH key that nothing
/// protects.
fn secret_kept(name: &str, account: &Account) -> Result<String, String> {
    match crate::keyring::key_of(name) {
        Ok(None) if !account.key_file.is_empty() => Ok(String::new()),
        kept => secret_found(kept, &secret_lacking(account.kind)),
    }
}

fn secret_lacking(kind: accounts::Kind) -> String {
    match kind {
        accounts::Kind::S3 => tr("Its keys are lacking"),
        accounts::Kind::Sftp | accounts::Kind::Ftps | accounts::Kind::Ftp => {
            tr("Its password is lacking")
        }
        accounts::Kind::Immich
        | accounts::Kind::Pixelfed
        | accounts::Kind::Commons
        | accounts::Kind::Ovh => tr("Its key is lacking"),
    }
}

/// Tries an account as it was typed. Nothing is written there.
pub fn try_account(typed: &Typed) -> Tested {
    let account = &typed.account;
    let secret = match secret_of(typed.secret.clone(), account) {
        Ok(secret) => secret,
        Err(why) => return Tested::Fails(why),
    };
    let Some(way) = account.kind.way() else {
        let tried = match account.kind {
            // Whatever there is: the answer tells that the keys may look.
            accounts::Kind::S3 => Bucket::new(&container_access(account, &secret))
                .list("lists/")
                .map(|_| ())
                .map_err(|error| trouble(&error)),
            accounts::Kind::Ovh => costs_told(account, &secret).map(|_| ()),
            _ => Immich::new(&account.address, &secret)
                .check()
                .map(|_| ())
                .map_err(|error| error.to_string()),
        };
        return tried.map_or_else(Tested::Fails, |()| Tested::Works);
    };
    let signed_in = WebSpace::server_only(&web_access(account, way, secret)).and_then(|server| {
        if account.server_key.is_none()
            && let Some(key) = server.server_key()?
        {
            return Ok(Some(key));
        }
        server.sign_in().map(|()| None)
    });
    match signed_in {
        Ok(None) => Tested::Works,
        Ok(Some(key)) => Tested::Shows {
            key,
            warning: String::new(),
        },
        Err(error) => {
            let warning = shared_places::trouble(&error, account);
            match error {
                rangee_core::Error::WebSpace(Refusal::OtherServer(key)) => {
                    Tested::Shows { key, warning }
                }
                _ => Tested::Fails(warning),
            }
        }
    }
}

/// Tries an account as it is typed, as far as it can be, and tells what
/// works. For a server with a website, a tiny page is sent, looked at and
/// taken away.
pub fn test_account(typed: &Typed, wikimedia: Site) -> Tested {
    let account = &typed.account;
    let connected = |name: &str| tr("It works: rangée is connected as {}.").replace("{}", name);
    let told = match account.kind {
        accounts::Kind::Commons => {
            commons_account(wikimedia, account).map(|opened| connected(opened.name()))
        }
        accounts::Kind::Pixelfed => pixelfed_account(account)
            .and_then(|opened| opened.check().map_err(|error| error.to_string()))
            .map(|name| connected(&name)),
        accounts::Kind::Ovh => secret_of(typed.secret.clone(), account)
            .and_then(|secret| costs_told(account, &secret))
            .map(|costs| match costs.last() {
                Some(last) => tr("It works: OVH tells what your storages cost. Latest month: {}.")
                    .replace("{}", &costs_window::in_letters(last.month)),
                None => tr("The key works, but OVH has counted nothing yet."),
            }),
        kind => match try_account(typed) {
            Tested::Works => match kind.way() {
                Some(way) if !account.site.is_empty() => test_website(typed, way),
                Some(_) => Ok(tr(
                    "It works: rangée can sign in. No web address is typed, so albums cannot be shared from there.",
                )),
                None if kind == accounts::Kind::S3 => {
                    Ok(tr("It works: these keys open this container."))
                }
                None => Ok(tr("It works: the server accepts this key.")),
            },
            other => return other,
        },
    };
    told.map_or_else(Tested::Fails, Tested::Tells)
}

/// What a company says its containers cost, with the key of this account.
fn costs_told(account: &Account, secret: &str) -> Result<Vec<Cost>, String> {
    let keys = ovh::Keys::parse(secret).ok_or_else(|| secret_lacking(account.kind))?;
    Ovh::connect(&account.address, keys, "rangee")
        .and_then(|ovh| ovh.costs())
        .map_err(|error| match error {
            rangee_core::Error::Billing(why) => why,
            other => other.to_string(),
        })
}

/// Reads what the storages cost, from all the accounts that tell it.
pub fn spawn_read_costs(sender: Sender<Message>, accounts: Vec<Account>) {
    thread::spawn(move || {
        let told = accounts.iter().map(|account| {
            secret_kept(&account.kept_under, account)
                .and_then(|secret| costs_told(account, &secret))
                .map_err(|why| format!("{}: {why}", account.called()))
        });
        let told: Result<Vec<Vec<Cost>>, String> = told.collect();
        let costs = told.map(|told| {
            let mut costs = told.concat();
            costs.sort_by_key(|cost| cost.month);
            costs
        });
        post(&sender, Message::CostsRead(costs));
    });
}

fn test_website(typed: &Typed, way: Way) -> Result<String, String> {
    let account = &typed.account;
    let secret = secret_of(typed.secret.clone(), account)?;
    WebSpace::new(&web_access(account, way, secret))
        .and_then(|space| space.check())
        .map_err(|error| shared_places::trouble(&error, account))?;
    Ok(
        tr("It works: rangée can sign in, and what it sends is seen at {}.")
            .replace("{}", &account.links()),
    )
}

/// How to reach a container, with its two keys, a line each.
fn container_access(account: &Account, keys: &str) -> Access {
    let (key_id, secret) = keys.split_once('\n').unwrap_or((keys, ""));
    Access {
        address: account.address.clone(),
        bucket: account.bucket.clone(),
        key_id: key_id.to_string(),
        secret: secret.to_string(),
    }
}

/// The name the keyring keeps the passphrase of the backup under. That of the
/// first storage comes from when there was only one.
const BACKUP_PASSPHRASE: &str = "online-backup-passphrase";

fn kept_under(secret: &str, storage: u32) -> String {
    match storage {
        1 => secret.to_string(),
        _ => format!("{secret}-{storage}"),
    }
}

/// The passphrase of a storage, if the keyring has it.
pub fn passphrase_if_any(storage: u32) -> Result<Option<String>, String> {
    crate::keyring::key_of(&kept_under(BACKUP_PASSPHRASE, storage))
}

/// The passphrase of a storage, or why there is none.
pub fn passphrase_kept(storage: u32) -> Result<String, String> {
    backup_secret(
        &kept_under(BACKUP_PASSPHRASE, storage),
        &tr("The passphrase is no longer in the keyring of your computer"),
    )
}

/// A secret of the backup, or why there is none.
fn backup_secret(service: &str, lacking: &str) -> Result<String, String> {
    secret_found(crate::keyring::key_of(service), lacking)
}

fn secret_found(kept: Result<Option<String>, String>, lacking: &str) -> Result<String, String> {
    match kept {
        Ok(Some(secret)) => Ok(secret),
        Ok(None) => Err(lacking.to_string()),
        Err(error) => Err(format!("{}: {error}", tr("The keyring does not answer"))),
    }
}

/// How to reach the storage, with what the keyring holds.
fn backup_place(storage: &Storage) -> Result<Box<dyn Place>, String> {
    if let Some(server) = backup_server(storage)? {
        return Ok(Box::new(server));
    }
    let lacking = tr("No key of the storage is saved: give both in the settings, under Accounts");
    let keys = backup_secret(&storage.account.kept_under, &lacking)?;
    Ok(Box::new(container_access(&storage.account, &keys)))
}

/// The server that holds a backup; `None` for a container.
fn backup_server(storage: &Storage) -> Result<Option<WebAccess>, String> {
    let account = &storage.account;
    let Some(way) = account.kind.way() else {
        return Ok(None);
    };
    let password = secret_kept(&account.kept_under, account)?;
    Ok(Some(access_of_backup(storage, way, password)))
}

/// The backup goes in a folder of its own, not in the one of the albums
/// shared from the same account.
fn access_of_backup(storage: &Storage, way: Way, password: String) -> WebAccess {
    WebAccess {
        folder: storage.folder.clone(),
        site: String::new(),
        ..web_access(&storage.account, way, password)
    }
}

/// What is left of the room an account has on its server, once what rangée
/// put there is taken off.
pub fn room_left(allowance: &Allowance) -> Result<RoomLeft, String> {
    let account = &allowance.account;
    let password = secret_kept(&account.kept_under, account)?;
    let taken = WebSpace::server_only(&web_access(account, allowance.way, password))
        .and_then(|server| server.taken(&allowance.backups))
        .map_err(|error| shared_places::trouble(&error, account))?;
    Ok(RoomLeft {
        left: allowance.allowed.saturating_sub(taken),
        allowed: allowance.allowed,
    })
}

/// How to reach a web space, with the password the keyring holds.
fn web_access(account: &Account, way: Way, password: String) -> WebAccess {
    WebAccess {
        way,
        server: account.address.clone(),
        user: account.user.clone(),
        password,
        key_file: (!account.key_file.is_empty()).then(|| PathBuf::from(&account.key_file)),
        folder: account.folder.clone(),
        site: account.links(),
        server_key: account.server_key.clone(),
    }
}

/// A place for shared albums, to be reached with this secret. Nothing is asked
/// of it.
pub fn host_of(place: &SharedPlace, secret: String) -> rangee_core::Result<Box<dyn Host>> {
    Ok(match place.way() {
        None => Box::new(Bucket::new(&container_access(&place.account, &secret))),
        Some(way) => Box::new(WebSpace::new(&web_access(&place.account, way, secret))?),
    })
}

/// The place of the settings an album was shared from, if it is still there.
/// Nothing is asked of it.
pub fn place_of(album: &SharedAlbum, places: &[SharedPlace]) -> Option<SharedPlace> {
    let has_it = |place: &SharedPlace| {
        place.is_named()
            && host_of(place, String::new()).is_ok_and(|host| album.is_at(host.as_ref()))
    };
    places.iter().find(|place| has_it(place)).cloned()
}

/// Reaches a place for shared albums, with what the keyring holds.
fn shared_host(place: &SharedPlace) -> Result<Box<dyn Host>, String> {
    let secret = secret_kept(&place.account.kept_under, &place.account)?;
    host_of(place, secret).map_err(|error| shared_places::trouble(&error, &place.account))
}

/// Shares an album by a link as a task, or brings it up to date.
pub fn spawn_share_by_link(
    sender: Sender<Message>,
    task: u64,
    place: SharedPlace,
    to_share: ToShare,
    language: String,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let wanted = to_share.wanted;
        let (root, count) = (wanted.root.as_path(), wanted.photos.len());
        let first = wanted.before.as_ref().is_none_or(|before| !before.complete);
        let trouble = |error| shared_places::trouble(&error, &place.account);
        let ran = shared_host(&place).and_then(|host| {
            let album = match wanted.before {
                Some(before) => before,
                None => {
                    let (words, letters) = &to_share.address;
                    SharedAlbum::at(host.as_ref(), &to_share.title, words, *letters)
                        .map_err(trouble)?
                }
            };
            let album = SharedAlbum {
                title: to_share.title,
                text: to_share.text,
                whole: wanted.whole,
                rights: to_share.rights,
                marks: to_share.asked.to_text(),
                largest: to_share.largest,
                quality: to_share.quality,
                download: to_share.download,
                dates: to_share.dates,
                texts: to_share.texts,
                places: to_share.places,
                language,
                ..album
            };
            let report = link::share(
                root,
                host.as_ref(),
                &album,
                &wanted.photos,
                With {
                    marks: to_share.marks.as_ref(),
                    map: to_share.map.as_ref(),
                },
                &cancel,
                &mut |done| {
                    let fraction = (done as f64 / count as f64).min(1.0);
                    let text = format!("{done} / {count}");
                    post(
                        &sender,
                        Message::Progress {
                            task,
                            fraction,
                            text,
                        },
                    );
                },
            );
            // Also after a failure: the photos that went keep the link.
            let refreshed = (|| -> rangee_core::Result<()> {
                if report.as_ref().is_ok_and(|report| report.stopped) {
                    return Ok(());
                }
                let mut library = Library::open_or_create(root)?;
                let folders: BTreeSet<&str> = wanted
                    .photos
                    .iter()
                    .map(|one| one.folder.as_str())
                    .collect();
                for folder in folders {
                    library.refresh_album(&folder_named(folder)?)?;
                }
                Ok(())
            })();
            let report = report.map_err(trouble)?;
            refreshed.map_err(|error| error.to_string())?;
            Ok((album, report))
        });
        let not_run = ran.is_err();
        let summary = match ran {
            Ok((album, report)) => {
                for photo in &report.left_out {
                    let told = format!("{}: {} ({})", photo.name, tr("not shared"), photo.reason);
                    post(&sender, Message::Log(told));
                }
                let title = album.title.clone();
                if report.stopped {
                    format!("{title}: {}", tr("stopped, nothing changed online"))
                } else {
                    if first {
                        post(&sender, Message::AlbumShared(album));
                    }
                    format!(
                        "{title}: {} {}, {} {}, {} {}",
                        report.sent,
                        tr("sent"),
                        report.kept,
                        tr("already there"),
                        report.left_out.len(),
                        tr("not taken (see the Log)"),
                    )
                }
            }
            Err(reason) => format!("{}: {reason}", tr("Album not shared")),
        };
        post(&sender, Message::Published);
        finish(&sender, task, summary, not_run);
    });
}

/// Takes away from its place an album that was shared by a link, as a task.
pub fn spawn_stop_sharing(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    place: SharedPlace,
    album: SharedAlbum,
) {
    thread::spawn(move || {
        let stopped = shared_host(&place).and_then(|host| {
            link::stop(&root, host.as_ref(), &album)
                .map_err(|error| shared_places::trouble(&error, &place.account))
        });
        let (summary, failed) = match stopped {
            Ok(()) => (tr("“{}” is no longer shared"), false),
            Err(why) => (format!("{}: {why}", tr("“{}” is still shared")), true),
        };
        post(&sender, Message::Published);
        finish(&sender, task, summary.replace("{}", &album.title), failed);
    });
}

/// Reads which albums were shared by a link: those of the drive at `root`, if
/// any is active, once this computer and the drive know the same, and those
/// of the other libraries, as this computer remembers them.
pub fn spawn_read_shared_albums(sender: Sender<Message>, open: Vec<PathBuf>) {
    thread::spawn(move || {
        let kept = kept::shares_folder();
        let mut here = HashSet::new();
        let mut albums = Vec::new();
        for root in &open {
            let read = link::keep_on_computer(root, &kept).and_then(|copy| {
                here.insert(copy);
                link::read(root)
            });
            match read {
                Ok(read) => albums.extend(read.into_iter().map(|album| (root.clone(), album))),
                Err(error) => post(&sender, Message::Notice(error.to_string())),
            }
        }
        let mut others = Vec::new();
        for library in kept::shares(&kept) {
            let read = library.map_err(|error| error.to_string()).and_then(|root| {
                if here.contains(&root) {
                    return Ok(());
                }
                let albums = link::read(&root).map_err(|error| error.to_string())?;
                others.extend(albums.into_iter().map(|album| (root.clone(), album)));
                Ok(())
            });
            if let Err(error) = read {
                post(&sender, Message::Log(error));
            }
        }
        let read = Message::SharedAlbumsRead {
            open,
            albums,
            others,
        };
        post(&sender, read);
    });
}

/// Fetches the pictures that stand for a connection, from the pages of its
/// albums.
pub fn spawn_shared_covers(
    sender: Sender<Message>,
    place: u32,
    photos: Vec<(SharedAlbum, link::OnPage)>,
) {
    thread::spawn(move || {
        let covers = photos.iter().map(|(album, photo)| {
            Ok(rangee_core::metadata::Thumbnail {
                jpeg: link_change::small_picture(album, photo)?,
                orientation: 1,
                photo_size: None,
            })
        });
        let covers: rangee_core::Result<Vec<_>> = covers.collect();
        let covers = covers.map_err(|error| error.to_string());
        post(&sender, Message::SharedCovers(place, covers));
    });
}

/// Changes an album shared by a link where it is, as a task.
pub fn spawn_change_shared_album(sender: Sender<Message>, task: u64, edited: Edited) {
    thread::spawn(move || {
        let Edited {
            root,
            place,
            wanted,
            out,
            address,
            map,
        } = edited;
        let title = wanted.title.clone();
        let trouble = |error| shared_places::trouble(&error, &place.account);
        let changed = shared_host(&place).and_then(|host| {
            let host = host.as_ref();
            let album =
                link_change::edit(&root, host, &wanted, &out, map.as_ref()).map_err(trouble)?;
            let Some(address) = address else {
                return Ok(());
            };
            let renamed = link_change::rename(&root, host, &album, &address);
            let (album, left) = renamed.map_err(trouble)?;
            if let Err(error) = left {
                let why = trouble(error);
                post(
                    &sender,
                    Message::Log(format!(
                        "{} {why}",
                        tr("What is at the old address could not be changed:")
                    )),
                );
            }
            post(&sender, Message::AlbumShared(album));
            Ok(())
        });
        let (summary, failed) = match changed {
            Ok(()) => (tr("“{}” is changed online"), false),
            Err(why) => (format!("{}: {why}", tr("“{}” could not be changed")), true),
        };
        post(&sender, Message::Published);
        finish(&sender, task, summary.replace("{}", &title), failed);
    });
}

fn keeps_versions(storage: &Storage) -> Option<bool> {
    let keys = secret_kept(&storage.account.kept_under, &storage.account).ok()?;
    let bucket = Bucket::new(&container_access(&storage.account, &keys));
    bucket.keeps_versions().ok()?
}

/// Opens the backup with this passphrase, or begins it, then keeps the
/// passphrase in the keyring: one that does not open it is not kept. When one
/// is kept already, this one takes its place on the storage too.
pub fn spawn_keep_passphrase(sender: Sender<Message>, storage: Storage, passphrase: String) {
    thread::spawn(move || {
        let is_container = storage.account.kind.way().is_none();
        let done = backup_place(&storage).and_then(|place| {
            let changed = if storage.passphrase_saved {
                let lacking = tr("The passphrase is no longer in the keyring of your computer");
                let old = backup_secret(&kept_under(BACKUP_PASSPHRASE, storage.id), &lacking)?;
                Backup::change_passphrase(place.as_ref(), &old, &passphrase)
            } else {
                Err(rangee_core::Error::WrongPassphrase)
            };
            // The one kept may be out of date, when it was changed from
            // another computer.
            match changed {
                Err(rangee_core::Error::WrongPassphrase) => {
                    Backup::open_or_start(place.as_ref(), &passphrase)
                }
                changed => changed,
            }
            .map_err(|error| shared_places::trouble(&error, &storage.account))?;
            crate::keyring::keep_key(&kept_under(BACKUP_PASSPHRASE, storage.id), &passphrase)
                .map_err(|error| format!("{}: {error}", tr("The passphrase could not be saved")))?;
            // Not every storage tells; the backup is there all the same.
            Ok(is_container.then(|| keeps_versions(&storage)).flatten())
        });
        let said = match done {
            Ok(versions) => {
                post(&sender, Message::BackupPassphraseSaved(storage.id, true));
                let mut opens = tr(
                    "The backup opens with this passphrase. Write it on paper now, if it is not done.",
                );
                if versions == Some(false) {
                    opens = format!(
                        "{opens} {}",
                        tr(
                            "But it does not keep versions: turn Versioning on for this container, so that a file deleted by mistake can be brought back.",
                        )
                    );
                }
                if storage.passphrase_saved && is_container {
                    format!(
                        "{opens} {}",
                        tr(
                            "The storage may keep the earlier version of its key, which the earlier passphrase opens: if somebody saw that passphrase, begin again in a new container.",
                        )
                    )
                } else {
                    opens
                }
            }
            Err(why) => why,
        };
        post(&sender, Message::BackupPassphraseSaid(storage.id, said));
    });
}

/// Removes the passphrase of a storage from the keyring; `remove` when it is
/// then to leave the list.
pub fn spawn_forget_backup(sender: Sender<Message>, storage: u32, remove: bool) {
    thread::spawn(move || {
        let said = match crate::keyring::keep_key(&kept_under(BACKUP_PASSPHRASE, storage), "") {
            Ok(()) if remove => return post(&sender, Message::StorageForgotten(storage)),
            Ok(()) => {
                post(&sender, Message::BackupPassphraseSaved(storage, false));
                tr("The passphrase is forgotten. The backup itself is still online.")
            }
            Err(error) => format!("{}: {error}", tr("The keyring does not answer")),
        };
        post(&sender, Message::BackupPassphraseSaid(storage, said));
    });
}

/// Sums up the albums of the open drives, and how many photos of
/// each every storage holds.
///
/// Tells too which of the drives at `others` are copies of this one, and what
/// each was last seen to hold. With `read_copies`, those that are connected
/// are then read again.
/// `hide` is a memory to hide, or to bring back, before.
pub fn spawn_remember(
    sender: Sender<Message>,
    root: PathBuf,
    choices: memories::Choices,
    hide: Option<(Subject, bool)>,
) {
    thread::spawn(move || {
        let result = memories::remember(&root, &choices, hide);
        post(&sender, Message::Remembered { root, result });
    });
}

/// Has the model write the lines of the memories of the day that have none.
/// `language` is the code of the one it writes in.
pub fn spawn_write_memories(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    model: Describer,
    language: String,
    memories: Vec<memories::ToWrite>,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let count = memories.len();
        let done = |done: usize| {
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction: done as f64 / count as f64,
                    text: format!("{done} / {count}"),
                },
            );
        };
        let ran = memories::write_lines(&root, &model, &language, &memories, &stop, &done);
        let said = match ran {
            Ok(()) if stop.load(Ordering::Relaxed) => tr("stopped"),
            Ok(()) => tr("done"),
            Err(error) => error,
        };
        let summary = format!("{}: {said}", tr("Writing the lines of the memories"));
        post(&sender, Message::Log(summary.clone()));
        post(
            &sender,
            Message::Finished {
                task,
                summary,
                // Without them the cards tell the dates: no harm is done.
                failed: false,
            },
        );
        post(&sender, Message::MemoriesWritten);
    });
}

/// Puts a mosaic in an album of the drive at `root`, and tells its window
/// how it went.
pub fn spawn_save_mosaic(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    root: PathBuf,
    mosaic: crate::mosaic_window::ToSave,
) {
    thread::spawn(move || {
        let said = rangee_core::albums::Change {
            title: Some(mosaic.title),
            caption: Some(mosaic.caption),
            ..Default::default()
        };
        let scratch = glib::user_cache_dir().join("rangee").join("mosaics");
        let saved = Library::open_or_create(&root).and_then(|mut library| {
            rangee_core::mosaic::save(
                &mut library,
                &mosaic.album,
                &mosaic.jpeg,
                mosaic.taken,
                said,
                &scratch,
                &cancel,
            )
        });
        let failed =
            || tr("The mosaic was not saved in the album “{}”").replace("{}", &mosaic.album);
        let (summary, wrong) = match saved {
            Err(error) => (
                format!("{}: {}", failed(), album_places::refusal(&error)),
                true,
            ),
            Ok(reports) if reports.iter().any(|report| report.cancelled) => (tr("Stopped"), false),
            Ok(reports) => {
                let stopped = reports.iter().find_map(|report| report.stopped_by.as_ref());
                let outcome = reports.iter().flat_map(|report| &report.files).next();
                match (stopped, outcome.map(|file| &file.outcome)) {
                    (None, Some(Outcome::Copied { .. })) => (
                        tr("The mosaic is in the album “{}”").replace("{}", &mosaic.album),
                        false,
                    ),
                    (None, Some(Outcome::AlreadyInLibrary { .. })) => {
                        (tr("This mosaic is already in the library"), false)
                    }
                    (Some(error), _) => (format!("{}: {error}", failed()), true),
                    (None, Some(Outcome::Failed { reason, .. })) => {
                        (format!("{}: {reason}", failed()), true)
                    }
                    (None, None) => (failed(), true),
                }
            }
        };
        // The window may be closed by now.
        let _ = mosaic.told.send_blocking(summary.clone());
        finish(&sender, task, summary, wrong);
    });
}

/// Has the model write the caption of a mosaic out of what is `said` of its
/// photos. The answer goes to nobody once the user stopped waiting.
pub fn spawn_write_caption(
    model: Describer,
    title: String,
    when: String,
    said: Vec<String>,
) -> async_channel::Receiver<Result<Option<String>, String>> {
    let (sender, receiver) = async_channel::bounded(1);
    thread::spawn(move || {
        let line = model
            .line_of_memory(&title, &when, &said)
            .map_err(|error| error.to_string());
        let _ = sender.send_blocking(line);
    });
    receiver
}

pub fn spawn_recall(
    sender: Sender<Message>,
    root: PathBuf,
    choices: memories::Choices,
    hidden: Vec<Subject>,
    subject: Subject,
) {
    thread::spawn(move || {
        let result = memories::recall(&root, &choices, hidden, &subject);
        post(
            &sender,
            Message::Recalled {
                root,
                subject,
                result,
            },
        );
    });
}

pub fn spawn_album_sums(
    sender: Sender<Message>,
    storages: Vec<Storage>,
    others: Vec<PathBuf>,
    open: Vec<PathBuf>,
    read_copies: bool,
) {
    thread::spawn(move || {
        let albums = || {
            let mut sums = Vec::new();
            for drive in &open {
                let of_drive = Library::open_or_create(drive)
                    .and_then(|library| library.album_sums())
                    .map_err(|error| error.to_string())?;
                sums.extend(of_drive.into_iter().map(|sum| (sum, drive.clone())));
            }
            let mut held = Vec::new();
            for storage in &storages {
                let seen = kept::drive(&kept::drives_folder(), &storage.name())
                    .map_err(|error| error.to_string())?;
                let photos = seen.map(|seen| seen.photos).unwrap_or_default();
                let photos: HashSet<u64> = photos.iter().map(|photo| photo.id).collect();
                held.push((storage.id, photos));
            }
            let (mut whole, mut copies) = (Vec::new(), Vec::new());
            for drive in &open {
                let choice = KeptAlbums::read(drive).map_err(|error| error.to_string())?;
                whole.push((drive.clone(), choice.is_whole()));
                copies.extend(copies_among(drive, &others)?);
            }
            let albums = sums
                .into_iter()
                .map(|(sum, drive)| {
                    let there = held
                        .iter()
                        .map(|(id, held)| {
                            let there = sum.seen.iter().filter(|photo| held.contains(&photo.id));
                            (*id, there.count())
                        })
                        .collect();
                    AlbumRow {
                        sum,
                        there,
                        drive: Some(drive),
                        away: None,
                    }
                })
                .collect();
            Ok(Summed {
                albums,
                copies,
                whole,
            })
        };
        let albums = albums();
        let mut to_read = Vec::new();
        if let Ok(summed) = &albums {
            let copies = summed.copies.iter().filter(|copy| copy.connected);
            // One never read has nothing to show until it is.
            let unread = copies.filter(|copy| read_copies || copy.seen.is_none());
            to_read.extend(unread.map(|copy| (copy.of.clone(), copy.root.clone())));
        }
        post(&sender, Message::AlbumsSummed { open, albums });
        for (main, copy) in to_read {
            tell_of_copy(&sender, &main, &copy);
        }
    });
}

/// Those of these drives that are copies of the one at `main`, connected or
/// known from the last time, in the same order.
fn copies_among(main: &Path, others: &[PathBuf]) -> Result<Vec<LocalCopy>, String> {
    let told = |error: rangee_core::Error| error.to_string();
    let Some(active) = Identity::read(main).map_err(told)? else {
        return Ok(Vec::new());
    };
    let mut copies = Vec::new();
    for root in others {
        let seen = kept::copy(&kept::copies_folder(), root).map_err(|error| error.to_string())?;
        let seen = seen.filter(|seen| seen.library == active.library);
        let connected = Library::exists(root);
        let is_copy = match connected {
            true => matches!(
                Identity::read(root).map_err(told)?,
                Some(other) if other.library == active.library && other.copy != active.copy
            ),
            false => seen.is_some(),
        };
        if is_copy {
            copies.push(LocalCopy {
                root: root.clone(),
                of: main.to_path_buf(),
                connected,
                seen,
            });
        }
    }
    Ok(copies)
}

/// One choice at a time is written on the copies, and nobody reads one half
/// way: each is read, changed, then written.
static COPIES_CHANGE: Mutex<()> = Mutex::new(());

/// Reads what the copy at `copy` holds of the albums of the drive at `main`,
/// and remembers it. `unfinished` is how its last sync ended, if it is to be
/// told otherwise than before.
fn look_at_copy(
    main: &Path,
    copy: &Path,
    unfinished: Option<Option<WhyUnfinished>>,
) -> Result<Seen, String> {
    let held = albums_to_hold(main, copy).map_err(|error| error.to_string())?;
    remember_copy(main, copy, held, unfinished)
}

fn remember_copy(
    main: &Path,
    copy: &Path,
    held: ToHold,
    unfinished: Option<Option<WhyUnfinished>>,
) -> Result<Seen, String> {
    let folder = kept::copies_folder();
    let identity = Identity::of(main).map_err(|error| error.to_string())?;
    let unfinished = match unfinished {
        Some(unfinished) => unfinished,
        None => kept::copy(&folder, copy)
            .map_err(|error| error.to_string())?
            .and_then(|before| before.unfinished),
    };
    let seen = Seen::now(&identity.library, held, unfinished);
    kept::keep_copy(&folder, copy, &seen).map_err(|error| error.to_string())?;
    Ok(seen)
}

/// Remembers how the last sync of a copy ended, when it cannot be read.
fn remember_end(copy: &Path, unfinished: Option<WhyUnfinished>) -> std::io::Result<()> {
    let folder = kept::copies_folder();
    match kept::copy(&folder, copy)? {
        Some(mut seen) => {
            seen.unfinished = unfinished;
            kept::keep_copy(&folder, copy, &seen)
        }
        None => Ok(()),
    }
}

/// Reads a copy again and says what it holds.
fn tell_of_copy(sender: &Sender<Message>, main: &Path, copy: &Path) {
    let seen = {
        let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
        look_at_copy(main, copy, None)
    };
    post(
        sender,
        Message::CopySeen {
            main: main.to_path_buf(),
            copy: copy.to_path_buf(),
            seen,
        },
    );
}

/// What can be said to a copy of what it is to hold.
pub enum SaidToCopy {
    /// Of an album, or of the photos filed by day; `None` for as the others
    /// there.
    Of(Option<String>, Option<bool>),
    /// Of those nothing is said of; whether those it holds are kept when they
    /// are no longer to be copied.
    ByDefault { copied: bool, keep: bool },
}

/// Says to the copy at `copy` what it is to hold of the drive at `main`.
pub fn spawn_say_to_copy(sender: Sender<Message>, main: PathBuf, copy: PathBuf, said: SaidToCopy) {
    thread::spawn(move || {
        let result = {
            let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
            match said {
                SaidToCopy::Of(album, said) => say_of_album(&main, &copy, album.as_deref(), said),
                SaidToCopy::ByDefault { copied, keep } => {
                    say_by_default(&main, &copy, copied, keep)
                }
            }
        };
        if let Err(error) = result {
            post(
                &sender,
                Message::CopySeen {
                    main: main.clone(),
                    copy: copy.clone(),
                    seen: Err(error.to_string()),
                },
            );
        }
        tell_of_copy(&sender, &main, &copy);
    });
}

/// Says that an album is to be on both drives, or on the one at `there` only,
/// then has them synced.
pub fn spawn_say_then_sync(
    sender: Sender<Message>,
    here: PathBuf,
    there: PathBuf,
    album: String,
    held: bool,
) {
    thread::spawn(move || {
        let said = {
            let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
            match held {
                true => have_on_both(&here, &there, &album),
                false => have_there_only(&here, &there, &album),
            }
        };
        match said {
            Ok(()) => post(&sender, Message::SyncCopy(there)),
            Err(error) => post(&sender, Message::NotDone(album_places::refusal(&error))),
        }
    });
}

/// Says whether the open drive at `root` is to keep all the albums.
pub fn spawn_keep_all(sender: Sender<Message>, root: PathBuf, all: bool) {
    thread::spawn(move || {
        let said = {
            let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
            keep_all(&root, all)
        };
        if let Err(error) = said {
            post(&sender, Message::NotDone(error.to_string()));
        }
        post(&sender, Message::KeepsAllSaid);
    });
}

/// Moves an album deleted from the active drive to the trash of these copies
/// of its library too.
pub fn spawn_trash_on_copies(sender: Sender<Message>, copies: Vec<PathBuf>, album: String) {
    thread::spawn(move || {
        let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
        for copy in copies {
            let place = copy.display();
            match trash_album_on(&copy, &album) {
                Ok(true) => post(
                    &sender,
                    Message::Log(format!("{} {album} ({place})", tr("Album deleted:"))),
                ),
                Ok(false) => {}
                Err(error) => post(
                    &sender,
                    Message::NotDone(format!("{place}: {}", album_places::refusal(&error))),
                ),
            }
            // Else it would be listed as an album that is on this drive only.
            if let Err(error) = remember_drive(&copy) {
                post(&sender, Message::Log(error));
            }
            for error in remember_albums(&copy).unwrap_or_else(|error| vec![error]) {
                post(&sender, Message::Log(error));
            }
        }
        post(&sender, Message::AlbumsRemembered);
    });
}

/// Tells whether the album was there.
fn trash_album_on(copy: &Path, album: &str) -> rangee_core::Result<bool> {
    let mut library = Library::open_or_create(copy)?;
    match library.trash_album(album, &rangee_core::now_utc()) {
        Err(rangee_core::Error::NoSuchAlbum(_)) => Ok(false),
        done => done.map(|_| true),
    }
}

/// Forgets that these drives hold an album, each by its name there.
pub fn spawn_forget_album(sender: Sender<Message>, holders: Vec<Holder>) {
    thread::spawn(move || {
        let _drives = DRIVES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let _albums = ALBUMS_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let (drives, albums) = (kept::drives_folder(), kept::albums_folder());
        let pictures = kept::pictures_folder();
        for Holder { copy, album, .. } in &holders {
            if let Err(error) = kept::forget_album(&drives, &albums, &pictures, copy, album) {
                post(&sender, Message::NotDone(error.to_string()));
            }
            if let Err(error) = known_drives::forget_album(copy, album) {
                post(&sender, Message::NotDone(error));
            }
        }
        post(&sender, Message::AlbumsRemembered);
    });
}

/// Follows on the copies an album that was given another name, so that what
/// was said of it is not lost.
pub fn spawn_rename_on_copies(
    sender: Sender<Message>,
    copies: Vec<PathBuf>,
    from: String,
    to: String,
) {
    thread::spawn(move || {
        let _one = COPIES_CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
        for copy in copies {
            if let Err(error) = KeptAlbums::follow_rename(&copy, &from, &to) {
                post(&sender, Message::Log(error.to_string()));
            }
        }
    });
}

/// Opens the backup a storage holds, with what the keyring keeps.
pub fn open_backup(storage: &Storage) -> Result<Backup, String> {
    let place = backup_place(storage)?;
    let lacking = tr(
        "No passphrase is saved: in the settings, under Accounts, press Edit beside the account, then type it",
    );
    let passphrase = backup_secret(&kept_under(BACKUP_PASSPHRASE, storage.id), &lacking)?;
    // Never begun here: were this container to be filled by another one, the
    // key begun would not be the one that comes later.
    Backup::open(place.as_ref(), &passphrase)
        .map_err(|error| shared_places::trouble(&error, &storage.account))?
        .map(|backup| backup.stored_as(storage.class))
        .ok_or_else(|| online_backup::empty(storage.account.kind))
}

/// Looks at which photos of the `open` drives a storage holds, and remembers
/// it for the 3-2-1 rule. Those of the `expected` albums should be there.
pub fn spawn_check_storage(
    sender: Sender<Message>,
    storage: Storage,
    expected: Vec<Albums>,
    open: Vec<PathBuf>,
    allowance: Option<Allowance>,
    again: u8,
) {
    thread::spawn(move || {
        let look = || {
            let backup = open_backup(&storage)?;
            let name = storage.name();
            let mut all: Option<DriveSeen> = None;
            let mut there: HashSet<u64> = HashSet::new();
            let mut wanted: HashSet<u64> = HashSet::new();
            for root in &open {
                let Some(held) = backup
                    .held_of(root)
                    .map_err(|error| shared_places::trouble(&error, &storage.account))?
                else {
                    return Ok(Checked::Nothing);
                };
                let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
                let mut seen = DriveSeen::online(&library, &name, &held.lacking, &held.photos)
                    .map_err(|error| error.to_string())?;
                seen.photos.retain(|photo| there.insert(photo.id));
                match &mut all {
                    Some(all) => all.photos.append(&mut seen.photos),
                    None => all = Some(seen),
                }
                for albums in &expected {
                    let photos = library.photos_seen_in(albums);
                    let photos = photos.map_err(|error| error.to_string())?;
                    wanted.extend(photos.iter().map(|photo| photo.id));
                }
            }
            let all = all.ok_or_else(|| tr("No library is open"))?;
            kept::keep_drive(&kept::drives_folder(), &name, &all)
                .map_err(|error| error.to_string())?;
            if wanted.is_empty() {
                return Ok(Checked::NoAlbum);
            }
            Ok(Checked::AllBut(wanted.difference(&there).count()))
        };
        let held = look().unwrap_or_else(Checked::Failed);
        // Why it is out of reach is in `held`.
        let left = allowance.and_then(|allowance| room_left(&allowance).ok());
        post(
            &sender,
            Message::StorageChecked {
                storage,
                held,
                left,
                again,
            },
        );
    });
}

/// Gives a storage the passphrase of the one it duplicates.
pub fn spawn_duplicate_passphrase(sender: Sender<Message>, from: u32, to: u32) {
    thread::spawn(move || {
        let kept = passphrase_kept(from).and_then(|kept| {
            crate::keyring::keep_key(&kept_under(BACKUP_PASSPHRASE, to), &kept)
                .map_err(|error| error.to_string())
        });
        post(
            &sender,
            match kept {
                Ok(()) => Message::BackupPassphraseSaved(to, true),
                Err(why) => Message::BackupPassphraseSaid(to, why),
            },
        );
    });
}

/// Sends to the backup what it lacks of a drive, as a task. `left_out` is told
/// at the end.
pub fn spawn_backup(
    sender: Sender<Message>,
    task: u64,
    storage: Storage,
    backup: ToBackUp,
    left_out: Option<String>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let name = storage.name();
        let root = backup.drive.clone();
        let one = backup.album.clone();
        let albums = match &one {
            Some(album) => Albums::only(album),
            None => storage.sends.clone(),
        };
        let mut stopped = false;
        let progress = |fraction: f64, text: String| {
            let progress = Message::Progress {
                task,
                fraction,
                text,
            };
            post(&sender, progress);
        };
        progress(0.0, tr("Looking for what is new…"));
        let when = rangee_core::now_utc();
        let (mut files, mut bytes) = (0, 0u64);
        let (mut sent, mut sent_bytes) = (0, 0u64);
        let mut album = String::new();
        let mut on_event = |event: BackupEvent| match event {
            BackupEvent::ToDo {
                files: all,
                bytes: size,
            } => {
                (files, bytes) = (all, size);
                (sent, sent_bytes) = (0, 0);
            }
            BackupEvent::Bytes(size) => {
                sent_bytes += size;
                // What rangée says of the photos goes first, before how much
                // there is to send is known.
                if files > 0 {
                    progress(
                        (sent_bytes as f64 / bytes.max(1) as f64).min(1.0),
                        format!(
                            "{album} — {} {sent} / {files}, {} / {}",
                            tr("Files sent:"),
                            glib::format_size(sent_bytes),
                            glib::format_size(bytes)
                        ),
                    );
                }
            }
            BackupEvent::Album(name) => {
                album = name.map_or_else(|| tr("Filed by day"), str::to_string);
            }
            BackupEvent::Done(_) => sent += 1,
            BackupEvent::Failed(place, why) => post(
                &sender,
                Message::Log(format!("{} {place}: {why}", tr("NOT backed up:"))),
            ),
        };
        let mut newer = Vec::new();
        let report = open_backup(&storage).and_then(|online| {
            if !backup.anyway {
                newer = (online.newer_there(&root, &albums))
                    .map_err(|error| shared_places::trouble(&error, &storage.account))?;
            }
            if !newer.is_empty() {
                return Ok(None);
            }
            online
                .send_library(&root, &albums, &when, &cancel, &mut on_event)
                .map(Some)
                .map_err(|error| shared_places::trouble(&error, &storage.account))
        });
        let mut whole = None;
        let (summary, failed) = match report {
            Ok(None) => {
                let waits = Message::BackupWaits {
                    storage,
                    backup,
                    newer,
                };
                post(&sender, waits);
                let summary = tr("Backup not started: another library sent newer changes");
                return finish(&sender, task, summary, false);
            }
            Ok(Some(report)) => {
                stopped = report.stopped;
                // Remembered for the 3-2-1 rule, until the next backup.
                if let Some(lacking) = &report.lacking {
                    let kept = Library::open_or_create(&root).and_then(|library| {
                        let seen = DriveSeen::online(&library, &name, lacking, &report.photos)?;
                        Ok((library.identity().library.clone(), seen))
                    });
                    let kept = kept.map_err(|error| error.to_string());
                    let kept = kept.and_then(|(library, seen)| {
                        kept::keep_drive(&kept::drives_folder(), &name, &seen)
                            .map_err(|error| error.to_string())?;
                        Ok(library)
                    });
                    match kept {
                        Ok(library) if !report.stopped && one.is_none() => {
                            whole = Some((library, when))
                        }
                        Ok(_) => {}
                        Err(error) => post(&sender, Message::Log(format!("{name}: {error}"))),
                    }
                }
                let mut summary = format!(
                    "{} {} {}",
                    if report.stopped {
                        tr("Backup stopped, the next one goes on from there.")
                    } else {
                        tr("Backup done.")
                    },
                    tr("Files sent:"),
                    report.files
                );
                if !report.failed.is_empty() {
                    summary = format!(
                        "{summary}. {} {}",
                        tr("Files NOT backed up (see the Log):"),
                        report.failed.len()
                    );
                }
                if let Some(left_out) = left_out {
                    summary = format!("{summary}. {left_out}");
                }
                (summary, !report.failed.is_empty())
            }
            Err(why) => (format!("{}: {why}", tr("Backup failed")), true),
        };
        post(
            &sender,
            Message::BackedUp {
                storage,
                whole,
                stopped,
                failed,
            },
        );
        finish(&sender, task, summary, failed);
    });
}

/// Looks at the albums a storage holds, in one of its lists or in the last.
pub fn spawn_look_at_list(sender: Sender<Message>, storage: Storage, list: Option<Day>) {
    thread::spawn(move || {
        let look = || {
            let backup = open_backup(&storage)?;
            let looked = || -> rangee_core::Result<Option<Looked>> {
                let lists = backup.lists()?;
                let Some(last) = lists.last() else {
                    return Ok(None);
                };
                let mut drives = Vec::new();
                // The window has them once a list was looked at.
                if list.is_none() {
                    for day in as_of(&lists, &last.when).into_iter().rev() {
                        let told = backup.list(&day)?.drive;
                        let name = kept::drive_called(&day.library, told.as_deref());
                        drives.push((day.library, name));
                    }
                }
                let list = list.unwrap_or_else(|| last.clone());
                let albums = backup.restorable(&backup.list(&list)?)?;
                Ok(Some(Looked {
                    lists,
                    drives,
                    list,
                    albums,
                }))
            };
            looked()
                .map_err(|error| shared_places::trouble(&error, &storage.account))?
                .ok_or_else(|| Checked::Nothing.told())
        };
        post(&sender, Message::ListLookedAt(storage.id, look()));
    });
}

/// Why a folder can be neither a new drive nor what a backup is restored to.
fn not_there(error: rangee_core::Error) -> String {
    match error {
        rangee_core::Error::NotEmpty(_) => {
            tr("This folder is not empty. Choose an empty one, or make a new one.")
        }
        rangee_core::Error::InALibrary(_) => {
            tr("This folder is inside a library of rangée. Choose one that is outside.")
        }
        _ => error.to_string(),
    }
}

/// Looks whether the folder at `folder`, that is no drive yet, can be opened
/// as one: one that lost its list, or an empty folder.
pub fn spawn_look_at_drive(sender: Sender<Message>, folder: PathBuf) {
    thread::spawn(move || {
        let look = || match was_a_drive(&folder) {
            Ok(true) => Message::OpenLibrary(folder.clone()),
            Ok(false) => Message::NewDriveSeen(folder.clone(), room_for_a_drive(&folder, true)),
            Err(error) => Message::NewDriveSeen(folder.clone(), Err(error.to_string())),
        };
        post(&sender, look());
    });
}

/// The room in a folder where a new drive can be started, or why none can;
/// `to_open` when the user took the folder for a drive.
fn room_for_a_drive(folder: &Path, to_open: bool) -> Result<u64, String> {
    can_start_in(folder).map_err(|error| match error {
        rangee_core::Error::NotEmpty(_) if to_open => tr(
            "This folder is not a library of rangée, and it is not empty. If it holds your photos, start a new library in an empty folder, then import them from this one: on the Import page, press “Choose a folder…”.",
        ),
        error => not_there(error),
    })?;
    rangee_core::platform::available_space(folder).map_err(|error| error.to_string())
}

/// Looks whether a new drive can be started in a folder.
pub fn spawn_look_at_new_drive(sender: Sender<Message>, folder: PathBuf) {
    thread::spawn(move || {
        let look = || {
            if Library::exists(&folder) {
                return Err(tr(
                    "This folder is a library of rangée already. To put your new photos in it, press “Import here” on its card, on the home page.",
                ));
            }
            room_for_a_drive(&folder, false)
        };
        let seen = look();
        post(&sender, Message::NewDriveSeen(folder, seen));
    });
}

/// Looks whether photos can be restored in a folder.
pub fn spawn_look_at_room(sender: Sender<Message>, folder: PathBuf) {
    thread::spawn(move || {
        let room = can_restore_in(&folder)
            .map_err(not_there)
            .and_then(|begun| {
                let free = rangee_core::platform::available_space(&folder);
                Ok(Room {
                    folder: folder.clone(),
                    free: free.map_err(|error| error.to_string())?,
                    begun,
                })
            });
        post(&sender, Message::RestoreFolderSeen(folder, room));
    });
}

/// Brings back to the folder at `to` what a list of a storage tells, or only
/// some of its folders, as a task.
pub fn spawn_restore(
    sender: Sender<Message>,
    task: u64,
    storage: Storage,
    list: Day,
    folders: Option<BTreeSet<String>>,
    to: PathBuf,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let progress = |fraction: f64, text: String| {
            let progress = Message::Progress {
                task,
                fraction,
                text,
            };
            post(&sender, progress);
        };
        progress(0.0, tr("Asking the storage…"));
        let (mut files, mut bytes) = (0, 0u64);
        let (mut back, mut back_bytes) = (0, 0u64);
        let mut on_event = |event: BackupEvent| match event {
            BackupEvent::ToDo {
                files: all,
                bytes: size,
            } => (files, bytes) = (all, size),
            BackupEvent::Bytes(size) => {
                back_bytes += size;
                progress(
                    (back_bytes as f64 / bytes.max(1) as f64).min(1.0),
                    format!(
                        "{} {back} / {files}, {} / {}",
                        tr("Files restored:"),
                        glib::format_size(back_bytes),
                        glib::format_size(bytes)
                    ),
                );
            }
            BackupEvent::Album(_) => {}
            BackupEvent::Done(_) => back += 1,
            BackupEvent::Failed(place, why) => post(
                &sender,
                Message::Log(format!("{} {place}: {why}", tr("NOT restored:"))),
            ),
        };
        let restored = open_backup(&storage).and_then(|backup| {
            let mut restore = || {
                let list = backup.list(&list)?;
                let folders = folders.as_ref();
                let report = backup.restore(&list, folders, &to, &cancel, &mut on_event)?;
                let photos = match report.stopped {
                    true => 0,
                    false => {
                        let failed = report.failed.iter().map(|(place, _)| place.clone());
                        Library::open_or_create(&to)?
                            .photos_seen_but(&failed.collect())?
                            .len()
                    }
                };
                Ok((report, photos))
            };
            restore().map_err(|error| shared_places::trouble(&error, &storage.account))
        });
        let again = tr("To go on, restore into the same folder again.");
        let (summary, failed, end) = match restored {
            Ok((report, _)) if report.stopped => {
                (format!("{} {again}", tr("Restore stopped.")), false, None)
            }
            Ok((report, photos)) => {
                let mut summary = format!(
                    "{} {} {}",
                    tr("Restore done."),
                    tr("Files restored:"),
                    report.files
                );
                if !report.failed.is_empty() {
                    summary = format!(
                        "{summary}. {} {}",
                        tr("Files NOT restored (see the Log):"),
                        report.failed.len()
                    );
                }
                let failed = !report.failed.is_empty();
                let end = Restored {
                    to,
                    photos,
                    failed: report.failed,
                };
                (summary, failed, Some(end))
            }
            Err(why) => (
                format!("{}: {why} {again}", tr("Restore failed")),
                true,
                None,
            ),
        };
        finish(&sender, task, summary, failed);
        post(&sender, Message::Restored(end));
    });
}

/// Puts photos of a backup back in their albums, as a task: on the one of
/// these open `drives` they were sent from, else on the first.
pub fn spawn_bring_back(
    sender: Sender<Message>,
    task: u64,
    storage: Storage,
    look: Arc<Look>,
    photos: BTreeMap<String, Vec<String>>,
    drives: Vec<PathBuf>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let progress = |fraction: f64, text: String| {
            let progress = Message::Progress {
                task,
                fraction,
                text,
            };
            post(&sender, progress);
        };
        progress(0.0, tr("Asking the storage…"));
        let (mut bytes, mut came) = (0, 0u64);
        let mut on_event = |event: BackupEvent| match event {
            BackupEvent::ToDo { bytes: size, .. } => bytes = size,
            BackupEvent::Bytes(size) => {
                came += size;
                progress(
                    (came as f64 / bytes.max(1) as f64).min(1.0),
                    format!(
                        "{} {} / {}",
                        tr("Downloading…"),
                        glib::format_size(came.min(bytes)),
                        glib::format_size(bytes)
                    ),
                );
            }
            BackupEvent::Album(_) | BackupEvent::Done(_) => {}
            BackupEvent::Failed(place, why) => {
                let why = crate::restore_window::why_told(why);
                let told = format!("{} {place}: {why}", tr("NOT brought back:"));
                post(&sender, Message::Log(told));
            }
        };
        let back = open_backup(&storage).and_then(|backup| {
            let mut bring = || {
                let mut root = &drives[0];
                for drive in &drives {
                    if Identity::of(drive)?.library == look.library() {
                        root = drive;
                        break;
                    }
                }
                let mut library = Library::open_or_create(root)?;
                let back =
                    look.bring_back(&backup, &mut library, &photos, &cancel, &mut on_event)?;
                library.group_people()?;
                Ok(back)
            };
            bring().map_err(|error| shared_places::trouble(&error, &storage.account))
        });
        let (summary, failed) = match back {
            Ok(back) => (brought_back_summary(&back), !back.failed.is_empty()),
            Err(why) => (format!("{}: {why}", tr("Bringing back failed")), true),
        };
        finish(&sender, task, summary.clone(), failed);
        post(&sender, Message::BackInAlbums(storage.id, summary));
    });
}

/// What is said once photos were brought back; one fact after the other.
fn brought_back_summary(back: &BroughtBack) -> String {
    let count = |text: String, count: usize| text.replace("{}", &count.to_string());
    let mut told = Vec::new();
    if back.stopped {
        told.push(tr("Stopped."));
    }
    if back.photos > 0 || (back.already == 0 && back.failed.is_empty()) {
        let text = ngettext(
            "{} photo is back in its album.",
            "{} photos are back in their album.",
            back.photos as u32,
        );
        told.push(count(text, back.photos));
    }
    if back.already > 0 {
        let text = ngettext(
            "{} photo was in the library already.",
            "{} photos were in the library already.",
            back.already as u32,
        );
        told.push(count(text, back.already));
    }
    if !back.failed.is_empty() {
        let text = ngettext(
            "{} file did NOT come back: the Log says why.",
            "{} files did NOT come back: the Log says why.",
            back.failed.len() as u32,
        );
        told.push(count(text, back.failed.len()));
    }
    told.join(" ")
}

/// An account of Immich, with the key the keyring holds.
fn immich_account(account: &Account) -> Result<Immich, String> {
    account_with(
        &account.address,
        crate::keyring::key_of(&account.kept_under),
    )
}

/// The account of Immich at `address`, with what the keyring answered when
/// asked for its key.
fn account_with(address: &str, key: Result<Option<String>, String>) -> Result<Immich, String> {
    match key {
        Ok(Some(key)) => Ok(Immich::new(address, &key)),
        Ok(None) => Err(tr(
            "No key of Immich is saved: give one in the settings, under Accounts",
        )),
        Err(error) => Err(format!("{}: {error}", tr("The keyring does not answer"))),
    }
}

/// How many of its latest photos Immich is asked for the home page.
const IMMICH_PICTURES: usize = 4;

/// Asks Immich what it holds, with the key that is saved, for the home
/// page.
pub fn spawn_immich_glance(sender: Sender<Message>, account: Account) {
    thread::spawn(move || {
        let held = immich_account(&account).and_then(|account| {
            account
                .glance(IMMICH_PICTURES)
                .map_err(|error| error.to_string())
        });
        let account = account.id;
        post(&sender, Message::ImmichGlanced { account, held });
    });
}

/// Asks Immich for its albums.
pub fn spawn_immich_albums(sender: Sender<Message>, account: Account) {
    thread::spawn(move || {
        let albums = immich_account(&account)
            .and_then(|account| account.albums().map_err(|error| error.to_string()));
        let account = account.id;
        post(&sender, Message::ImmichAlbums { account, albums });
    });
}

/// What to publish to Immich and how: each folder with the
/// names of its photos, the account they go to, which files go, and the album
/// there they go into, if any.
pub struct ToPublish {
    pub wanted: Vec<(Folder, Vec<String>)>,
    pub account: Account,
    pub files: Files,
    pub into: Option<Destination>,
    pub rights: Option<Rights>,
    pub marks: Option<Marks>,
    pub largest: Option<u32>,
    pub quality: u8,
}

/// Publishes photos to Immich as a task.
pub fn spawn_publish(
    sender: Sender<Message>,
    task: u64,
    to_publish: ToPublish,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let ToPublish {
            wanted,
            account,
            files,
            into,
            rights,
            marks,
            largest,
            quality,
        } = to_publish;
        let photos: usize = wanted.iter().map(|(_, stems)| stems.len()).sum();
        let ran = immich_account(&account).and_then(|account| {
            let account = account
                .signed(rights)
                .marked(marks)
                .no_larger_than(largest)
                .of_quality(quality);
            let report = publish(
                &wanted,
                &account,
                files,
                into.as_ref(),
                &cancel,
                &mut |done| {
                    post(
                        &sender,
                        Message::Progress {
                            task,
                            fraction: (done as f64 / photos as f64).min(1.0),
                            text: format!("{done} / {photos}"),
                        },
                    );
                },
            );
            // Also after a failure: what was sent before it is recorded
            // in the albums.
            let refreshed = read_again(wanted.iter().map(|(folder, _)| folder));
            let report = report.map_err(|error| error.to_string())?;
            refreshed.map_err(|error| error.to_string())?;
            Ok(report)
        });
        let not_run = ran.is_err();
        let summary = match ran {
            Ok(report) => {
                for photo in &report.not_published {
                    post(
                        &sender,
                        Message::Log(format!(
                            "{}: {} ({})",
                            photo.name,
                            tr("not shared"),
                            photo.reason
                        )),
                    );
                }
                if let Some(album) = &report.album {
                    post(&sender, Message::Log(format!("{}: {album}", tr("Album"))));
                }
                format!(
                    "{}: {} {}, {} {}, {} {}{}",
                    tr("Sharing on Immich"),
                    report.new,
                    tr("sent"),
                    report.already,
                    tr("already there"),
                    report.not_published.len(),
                    tr("not taken (see the Log)"),
                    if cancel.load(Ordering::Relaxed) {
                        format!(" — {}", tr("stopped"))
                    } else {
                        String::new()
                    }
                )
            }
            Err(reason) => format!("{}: {reason}", tr("Photos not shared")),
        };
        post(&sender, Message::Published);
        finish(&sender, task, summary, not_run);
    });
}

/// Reads again, from its origin, what is left of an import stopped by
/// quitting: the files it named that the drive does not seem to hold yet.
pub fn spawn_resume_import(
    sender: Sender<Message>,
    root: PathBuf,
    source: PathBuf,
    card: bool,
    moving: bool,
    wanted: Vec<crate::resume::Part>,
    borrow: Option<chrono::TimeDelta>,
) {
    thread::spawn(move || {
        let read = || -> rangee_core::Result<Vec<Batch>> {
            let mut files = if card {
                scan_card(&source)?
            } else {
                scan_folder(&source)?
            };
            if let Some(longest) = borrow {
                borrow_positions(&mut files, longest);
            }
            let library = Library::open_or_create(&root)?;
            let mut batches = Vec::new();
            for (album, paths, said) in wanted {
                let mut left = Vec::new();
                for file in files.iter().filter(|file| paths.contains(&file.path)) {
                    if !library.looks_imported(file)? {
                        left.push(file.clone());
                    }
                }
                if !left.is_empty() {
                    batches.push(Batch {
                        album,
                        files: left,
                        said,
                    });
                }
            }
            Ok(batches)
        };
        let message = match read() {
            Ok(batches) => Message::ResumeImport {
                root,
                source,
                card,
                moving,
                batches,
            },
            Err(error) => Message::Notice(format!(
                "{}: {error}",
                tr("The import to resume could not be read again")
            )),
        };
        post(&sender, message);
    });
}

/// Asks the service where the place the user typed for a photo is.
pub fn spawn_find_place(
    sender: Sender<Message>,
    service: String,
    language: String,
    album: Folder,
    stem: String,
    text: String,
) {
    thread::spawn(move || {
        let identity = format!("Rangee/{}", env!("CARGO_PKG_VERSION"));
        let result = Lookup::new(&service, &identity, &language)
            .find(&text)
            .map_err(|error| error.to_string());
        post(
            &sender,
            Message::PlaceFound {
                album,
                stem,
                text,
                result,
            },
        );
    });
}

/// Reads the messages of the website. Nothing is told of the user, not even
/// the version they use.
pub fn spawn_news(sender: Sender<Message>, address: String) {
    thread::spawn(move || {
        post(
            &sender,
            Message::News(rangee_core::news::read(&address, "rangee")),
        );
    });
}

/// Reads the photo challenge of the month. Nothing is told of the user.
pub fn spawn_challenge(sender: Sender<Message>, address: String) {
    thread::spawn(move || {
        let read = rangee_core::photo_challenge::read(&address, "rangee");
        post(&sender, Message::Challenge(read));
    });
}

/// Asks the service for the names of the places the drive's photos were
/// taken at that were never asked, and keeps the answers on the drive.
pub fn spawn_name_places(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    service: String,
    language: String,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let identity = format!("Rangee/{}", env!("CARGO_PKG_VERSION"));
        let mut lookup = Lookup::new(&service, &identity, &language);
        let named = Library::open_or_create(&root).and_then(|library| {
            let places = library.places_to_name(&language)?;
            for (index, place) in places.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(index);
                }
                // The Import page may have asked about it meanwhile.
                let name = match library.place_name(*place, &language)? {
                    Some(name) => name,
                    None => {
                        let name = lookup.name(*place)?;
                        library.remember_place(*place, &language, &name)?;
                        name
                    }
                };
                post(
                    &sender,
                    Message::Progress {
                        task,
                        fraction: (index + 1) as f64 / places.len() as f64,
                        text: format!("{} / {} — {}", index + 1, places.len(), name.label()),
                    },
                );
            }
            Ok(places.len())
        });
        let (summary, gave_up) = match named {
            Ok(count) => (
                format!(
                    "{count} {}",
                    ngettext("place named", "places named", count as u32)
                ),
                false,
            ),
            Err(error) => (format!("{}: {error}", tr("Places not named")), true),
        };
        post(&sender, Message::Log(summary.clone()));
        post(
            &sender,
            Message::Finished {
                task,
                summary,
                failed: gave_up,
            },
        );
        post(&sender, Message::PlacesNamed { gave_up });
    });
}

/// Looks at the files dropped on an album, and at those inside the folders
/// dropped, to import them into the album of that name.
pub fn spawn_read_dropped(
    sender: Sender<Message>,
    root: PathBuf,
    album: String,
    dropped: Vec<PathBuf>,
) {
    thread::spawn(move || {
        let read = || -> rangee_core::Result<Vec<Batch>> {
            let mut files = Vec::new();
            for path in &dropped {
                if path.is_dir() {
                    files.extend(scan_folder(path)?);
                } else {
                    files.push(rangee_core::scan::describe(path)?);
                }
            }
            Ok(vec![Batch {
                album: Some(album),
                files,
                said: rangee_core::albums::Change::default(),
            }])
        };
        let result = read().map_err(|error| error.to_string());
        post(&sender, Message::DroppedRead { root, result });
    });
}

/// The details of a photo with the lens said beside it, if one is, in place of
/// the one the camera wrote, which is told after it.
fn with_said_lens(path: &Path, mut details: Details) -> Details {
    let Some(said) = rangee_core::lens_ratio::said_beside(path) else {
        return details;
    };
    details.focal_length = said.focal_length().map(|focal| format!("{focal} mm"));
    let name = if said.is_no_lens() {
        tr("No lens")
    } else {
        said.name.clone()
    };
    details.lens = Some(match details.lens {
        Some(written) if written != said.name => {
            format!("{name} ({} {written})", tr("the camera wrote"))
        }
        _ => name,
    });
    details
}

/// Reads what the camera wrote in a photo, for the panel about it.
pub fn spawn_photo_info(
    sender: Sender<Message>,
    current: Arc<AtomicU64>,
    round: u64,
    paths: Vec<PathBuf>,
) {
    thread::spawn(move || {
        let mut details = Vec::with_capacity(paths.len());
        for path in &paths {
            // The selection changed meanwhile: nobody waits for this.
            if current.load(Ordering::Relaxed) != round {
                return;
            }
            match rangee_core::metadata::read_details(path) {
                Ok(read) => details.push(with_said_lens(path, read)),
                Err(error) => {
                    let result = Err(format!("{}: {error}", path.display()));
                    let fields = Vec::new();
                    post(
                        &sender,
                        Message::PhotoInfo {
                            round,
                            result,
                            fields,
                        },
                    );
                    return;
                }
            }
        }
        let (result, fields) = match paths.as_slice() {
            [path] => match rangee_core::metadata::read_all_fields(path) {
                Ok(fields) => (Ok(details), fields),
                Err(error) => (Err(format!("{}: {error}", path.display())), Vec::new()),
            },
            _ => (Ok(details), Vec::new()),
        };
        post(
            &sender,
            Message::PhotoInfo {
                round,
                result,
                fields,
            },
        );
    });
}

/// Renders a file of an album with darktable, as its XMP file says, to
/// `place` in the album.
pub fn spawn_render(
    sender: Sender<Message>,
    command: Vec<String>,
    album_dir: PathBuf,
    photo: PhotoKey,
    file: String,
    place: String,
) {
    thread::spawn(move || {
        let source = album_dir.join(&file);
        let xmp = album_dir.join(rangee_core::xmp::sidecar_name(&file));
        let result = crate::darktable::render(&command, &source, &xmp, &album_dir.join(&place))
            .map(|()| place);
        post(&sender, Message::Rendered { photo, result });
    });
}

/// Decodes the photos to compare, one after the other, each no longer than
/// `edge` when one is given.
pub fn spawn_load_compared(
    sender: Sender<Message>,
    round: u64,
    paths: Vec<PathBuf>,
    edge: Option<i32>,
) {
    thread::spawn(move || {
        for path in paths {
            let result = decoded(&path, edge);
            post(
                &sender,
                Message::CompareLoaded {
                    round,
                    path,
                    result,
                },
            );
        }
    });
}

/// Makes the image of a photo that goes on the clipboard.
pub fn spawn_copy_image(sender: Sender<Message>, path: PathBuf, copy: CopyAs) {
    thread::spawn(move || {
        let result = jpeg_of(&path, &copy).map_err(|error| error.to_string());
        post(&sender, Message::ImageToCopy { path, result });
    });
}

/// How many photos are copied to tell what a copy weighs.
const WEIGHED: usize = 5;

/// Tells what images copied this way weigh, from some photos of the drive;
/// given up once `current` is no longer `round`.
pub fn spawn_weigh_copies(
    sender: Sender<Message>,
    root: PathBuf,
    copy: CopyAs,
    round: u64,
    current: Arc<AtomicU64>,
) {
    thread::spawn(move || {
        let photos = Library::open_or_create(&root)
            .and_then(|library| library.some_pictures(WEIGHED))
            .unwrap_or_default();
        let mut weights = Vec::new();
        for photo in photos {
            if current.load(Ordering::Relaxed) != round {
                return;
            }
            // One that cannot be read weighs nothing here.
            if let Ok(Some(jpeg)) = jpeg_of(&photo, &copy) {
                weights.push(jpeg.len() as u64);
            }
        }
        let count = weights.len();
        let mean = (count > 0).then(|| (weights.iter().sum::<u64>() / count as u64, count));
        post(&sender, Message::CopyWeighed { round, mean });
    });
}

/// The photo in `path`, upright, as something GTK draws; its longer side
/// is `edge` at most when one is given.
pub fn decoded(path: &Path, edge: Option<i32>) -> Result<gtk::gdk::Texture, String> {
    let kind = path
        .file_name()
        .and_then(|name| name.to_str())
        .map_or(Kind::Other, Kind::of);
    let ratio = rangee_core::lens_ratio::of_photo(path).map_err(|error| error.to_string())?;
    if kind == Kind::Heif {
        return rangee_core::heif::decode(path, edge.map(i32::unsigned_abs))
            .map_err(|error| error.to_string())
            .and_then(|photo| match ratio > rangee_core::lens_ratio::SMALLEST {
                true => rangee_core::thumbs::put_right(photo, ratio),
                false => Ok(photo),
            })
            .map(crate::window::texture_from);
    }
    // What reads the other formats knows nothing of raw files: it is given
    // the JPEG the camera put in them.
    let held = match kind {
        Kind::Raw => {
            rangee_core::metadata::read_picture(path).map_err(|error| error.to_string())?
        }
        _ => None,
    };
    let read = match (held, edge) {
        (Some((jpeg, _)), edge) => {
            let jpeg = gtk::glib::Bytes::from_owned(jpeg);
            let stream = gtk::gio::MemoryInputStream::from_bytes(&jpeg);
            let edge = edge.unwrap_or(-1);
            gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
                &stream,
                edge,
                edge,
                true,
                gtk::gio::Cancellable::NONE,
            )
        }
        (None, Some(edge)) => gtk::gdk_pixbuf::Pixbuf::from_file_at_size(path, edge, edge),
        (None, None) => gtk::gdk_pixbuf::Pixbuf::from_file(path),
    };
    read.map(|photo| {
        // Cameras store a portrait photo lying down, with a note that
        // says how to turn it.
        let upright = photo.apply_embedded_orientation().unwrap_or(photo);
        let (width, height) = (upright.width(), upright.height());
        let (right_width, right_height) =
            rangee_core::lens_ratio::corrected(width as u32, height as u32, ratio);
        let (right_width, right_height) = (right_width as i32, right_height as i32);
        let right = ((right_width, right_height) != (width, height)).then(|| {
            upright.scale_simple(
                right_width,
                right_height,
                gtk::gdk_pixbuf::InterpType::Bilinear,
            )
        });
        crate::window::texture_of(&right.flatten().unwrap_or(upright))
    })
    .map_err(|error| error.to_string())
}

/// A phone or a camera that answered, and what it says it is.
pub struct Opened {
    pub device: Arc<Usb>,
    pub who: Who,
}

/// Looks for the phones and cameras plugged by USB.
pub fn spawn_plugged(sender: Sender<Message>) {
    thread::spawn(move || {
        let found = device::plugged().map_err(|error| error.to_string());
        post(&sender, Message::Plugged(found));
    });
}

/// Opens a device seen on a port and asks what it is: the name it was seen
/// under comes from a catalogue, and may be that of another model.
pub fn spawn_open_device(sender: Sender<Message>, plugged: Plugged) {
    thread::spawn(move || {
        let result = Usb::open(&plugged)
            .and_then(|device| {
                let who = device::Device::who(&device)?;
                Ok(Opened {
                    device: Arc::new(device),
                    who,
                })
            })
            .map_err(|error| error.to_string());
        post(&sender, Message::DeviceOpened { plugged, result });
    });
}

/// How many of its latest photos stand for a device on the home page.
const DEVICE_COVERS: usize = 4;

/// What a device was found to hold.
pub struct Listed {
    pub folders: Vec<device::PictureFolder>,
    /// Previews of its latest photos.
    pub covers: Vec<rangee_core::metadata::Thumbnail>,
}

/// Lists the picture folders of a device, and reads the previews that
/// stand for it.
pub fn spawn_list_device(sender: Sender<Message>, plugged: Plugged, device: Arc<Usb>) {
    thread::spawn(move || {
        // The previews are read here, after the folders and before anything
        // else asks the device: one thing at a time.
        let result = device::picture_folders(&*device)
            .and_then(|folders| {
                let covers = device::covers(&*device, &folders, DEVICE_COVERS)?;
                Ok(Listed { folders, covers })
            })
            .map_err(|error| error.to_string());
        post(&sender, Message::DeviceListed { plugged, result });
    });
}

/// How many files of a source are read between two words of progress.
const SOURCE_READ_STEP: usize = 20;

/// Reads when and where `files` of a device were taken. It stops when
/// another reading was asked for, which `current` tells; what it read by
/// then is handed over all the same, not to be read twice.
pub fn spawn_read_device(
    sender: Sender<Message>,
    plugged: Plugged,
    device: Arc<Usb>,
    files: Vec<DeviceFile>,
    current: Arc<AtomicU64>,
    round: u64,
) {
    thread::spawn(move || {
        let total = files.len();
        let mut read = Vec::new();
        let mut error = None;
        for (done, file) in files.iter().enumerate() {
            if current.load(Ordering::Relaxed) != round {
                break;
            }
            match device::describe(&*device, file) {
                Ok(described) => read.push(described),
                Err(failed) => {
                    error = Some(failed.to_string());
                    break;
                }
            }
            if done % SOURCE_READ_STEP == 0 {
                post(&sender, Message::DeviceReading { round, done, total });
            }
        }
        post(
            &sender,
            Message::DeviceRead {
                plugged,
                round,
                read,
                error,
            },
        );
    });
}

/// The previews already read from the device shown on the Import page,
/// `None` for a photo that carries none.
pub type DevicePreviews = Arc<
    std::sync::Mutex<std::collections::HashMap<PathBuf, Option<rangee_core::metadata::Thumbnail>>>,
>;

/// Reads from a device the previews that stand for each line of the
/// Import page, until another reading was asked for. Those in `kept` are
/// not asked again: the lines are listed anew when an import ends, and a
/// device gives its previews one slow answer at a time.
pub fn spawn_device_previews(
    sender: Sender<Message>,
    device: Arc<Usb>,
    round: u64,
    lines: Vec<Vec<(PathBuf, DeviceFile)>>,
    kept: DevicePreviews,
    current: Arc<AtomicU64>,
    asked: u64,
) {
    thread::spawn(move || {
        // Once the device fails, the lines left are still answered, empty:
        // each one waits for its previews.
        let mut failed = false;
        for (line, files) in lines.into_iter().enumerate() {
            let mut previews = Vec::new();
            for (path, file) in files {
                if current.load(Ordering::Relaxed) != asked {
                    return;
                }
                if failed {
                    break;
                }
                let known = kept.lock().ok().and_then(|kept| kept.get(&path).cloned());
                let read = match known {
                    Some(preview) => Ok(preview),
                    None => device::preview(&*device, &file).inspect(|preview| {
                        if let Ok(mut kept) = kept.lock() {
                            kept.insert(path.clone(), preview.clone());
                        }
                    }),
                };
                match read {
                    Ok(preview) => previews.extend(
                        preview
                            .and_then(|preview| drawn(&sender, &preview))
                            .map(|preview| (path, Some(preview))),
                    ),
                    Err(error) => {
                        post(&sender, Message::Notice(format!("{}: {error}", file.name)));
                        failed = true;
                    }
                }
            }
            post(
                &sender,
                Message::Previews {
                    round,
                    line,
                    previews,
                },
            );
        }
    });
}

/// Lists what `source` holds: the `DCIM` folder of a card, or a whole folder.
pub fn spawn_scan(sender: Sender<Message>, source: PathBuf, card: bool) {
    thread::spawn(move || {
        let mut told = |done: usize, total: usize| {
            if done.is_multiple_of(SOURCE_READ_STEP) {
                let source = source.clone();
                post(
                    &sender,
                    Message::Scanning {
                        source,
                        done,
                        total,
                    },
                );
            }
        };
        let scanned = if card {
            scan_card_watched(&source, &mut told)
        } else {
            scan_folder_watched(&source, &mut told)
        };
        let result = scanned.map_err(|error| error.to_string());
        post(&sender, Message::Scanned { source, result });
    });
}

/// What is kept of the drives, and of their albums, is changed by one at a
/// time: two would undo each other's work. The first is taken before the
/// second.
static DRIVES_KEPT: Mutex<()> = Mutex::new(());
static ALBUMS_KEPT: Mutex<()> = Mutex::new(());

/// Remembers on this computer what a connected drive holds.
fn remember_drive(root: &Path) -> Result<(), String> {
    let _alone = DRIVES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let seen = DriveSeen::of(&library).map_err(|error| error.to_string())?;
    let copy = &library.identity().copy;
    kept::keep_drive_at(&kept::drives_folder(), root, copy, &seen)
        .map_err(|error| error.to_string())?;
    link::keep_on_computer(root, &kept::shares_folder()).map_err(|error| error.to_string())?;
    known_drives::remember(&library)
}

/// Forgets what the drives that were at `root` held.
pub fn forget_drives(root: &Path) -> Vec<String> {
    let _drives = DRIVES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let _albums = ALBUMS_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let (drives, albums) = (kept::drives_folder(), kept::albums_folder());
    let mut errors = Vec::new();
    // First, for it is told by the others which drives were there.
    match kept::last_seen_at(&drives, &albums, root) {
        Ok(copies) => {
            for copy in copies {
                errors.extend(known_drives::forget_drive(&copy).err());
            }
        }
        Err(error) => errors.push(error.to_string()),
    }
    let forgotten = [
        kept::forget(&kept::copies_folder(), &root.display().to_string()),
        kept::forget_drives_at(&drives, &albums, root),
        kept::forget_albums_at(&albums, &kept::pictures_folder(), root),
    ];
    errors.extend((forgotten.into_iter()).filter_map(|done| Some(done.err()?.to_string())));
    errors
}

/// Remembers on this computer the albums of a connected drive, with four
/// pictures of each. Tells why some pictures could not be read.
fn remember_albums(root: &Path) -> Result<Vec<String>, String> {
    let _alone = ALBUMS_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, shown) = (kept::albums_folder(), kept::pictures_folder());
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let copy = library.identity().copy.clone();
    let mut untold = Vec::new();
    let before = kept::albums(&folder, &copy).unwrap_or_else(|error| {
        untold.push(error.to_string());
        None
    });
    let mut drive = DriveAlbums::of(&library, before.as_ref(), chrono::Utc::now().timestamp())
        .map_err(|error| error.to_string())?;
    // Told at once: the pictures may take a while on a slow drive.
    kept::keep_albums(&folder, &drive).map_err(|error| error.to_string())?;
    let files = files_to_show(&library).map_err(|error| error.to_string())?;
    drop(library);
    for album in drive
        .albums
        .iter_mut()
        .filter(|one| one.pictures.is_empty())
    {
        let Some(files) = files.get(&album.name) else {
            continue;
        };
        let (pictures, errors) = pictures_among(files);
        if !root.is_dir() {
            return Err(tr("The disk of the library was unplugged"));
        }
        untold.extend(errors.iter().map(ToString::to_string));
        let (ids, pictures): (Vec<u64>, Vec<Thumbnail>) = pictures.into_iter().unzip();
        kept::keep_album_pictures(&shown, &copy, &album.name, &pictures)
            .map_err(|error| error.to_string())?;
        album.pictures = ids;
    }
    kept::keep_albums(&folder, &drive).map_err(|error| error.to_string())?;
    let names: HashSet<&String> = drive.albums.iter().map(|album| &album.name).collect();
    for album in before.iter().flat_map(|drive| &drive.albums) {
        if !names.contains(&album.name) {
            kept::forget_album_pictures(&shown, &copy, &album.name)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(untold)
}

/// The copy of a library a connected drive is.
fn copy_at(root: &Path) -> rangee_core::Result<Option<String>> {
    Ok(Identity::read(root)?.map(|identity| identity.copy))
}

/// Looks among all that is remembered for the albums that no `open` drive
/// holds, and for where the photos of every album are: on these `drives` and
/// these `storages`. The drive at `root`, if any, is the first open one.
pub fn spawn_albums_away(
    sender: Sender<Message>,
    root: Option<PathBuf>,
    open: Vec<PathBuf>,
    drives: Vec<ToCount>,
    storages: Vec<Storage>,
) {
    thread::spawn(move || {
        let tell = |error: String| post(&sender, Message::Log(error));
        // What was imported or thrown away since it was last read counts.
        for error in open.iter().filter_map(|root| remember_drive(root).err()) {
            tell(error);
        }
        for storage in &storages {
            if let Err(error) = known_drives::tell_backup(&storage.name()) {
                tell(error);
            }
        }
        let held = held_by(&drives, &storages, &|root, error| {
            tell(format!("{}: {error}", root.display()));
        });
        let holds_all = |root: &Path| match KeptAlbums::read(root) {
            Ok(choice) => choice.is_whole(),
            Err(error) => {
                tell(error.to_string());
                false
            }
        };
        let (known_albums, errors) = kept::all_albums(&kept::albums_folder());
        errors.iter().for_each(|error| tell(error.to_string()));
        let mut read: Vec<(PathBuf, Identity, Vec<AlbumSum>)> = Vec::new();
        for drive in &open {
            let albums = Library::open_or_create(drive)
                .and_then(|library| Ok((library.identity().clone(), library.album_sums()?)));
            match albums {
                Ok((identity, sums)) => read.push((drive.clone(), identity, sums)),
                Err(error) if Some(drive) == root.as_ref() => return tell(error.to_string()),
                Err(error) => tell(error.to_string()),
            }
        }
        if let Some((_, identity, _)) = read.first() {
            let (files, errors) = FilesElsewhere::read(&known_drives::folder(), &identity.copy);
            errors.iter().for_each(|error| tell(error.to_string()));
            post(&sender, Message::FilesElsewhere(files));
        }
        let mut connected = HashSet::new();
        for drive in (known_albums.iter()).filter(|drive| Library::exists(&drive.root)) {
            match copy_at(&drive.root) {
                Ok(there) if there.as_ref() == Some(&drive.copy) => {
                    connected.insert(drive.copy.clone());
                }
                Ok(_) => {}
                Err(error) => tell(error.to_string()),
            }
        }
        let known = album_memory::Known {
            drives: held.iter().map(Held::drive).collect(),
            connected,
        };
        let places = Whereabouts::of(&known.drives);
        let safety = (read.iter())
            .flat_map(|(_, _, albums)| albums)
            .filter_map(|sum| Some((sum.name.clone()?, places.safety(&sum.seen)?)))
            .collect();
        let mut reaches = Reaches::default();
        let mut first = None;
        for (drive, identity, sums) in &read {
            let (reach, gathered) =
                reach_of((identity, sums), &known_albums, &known, holds_all(drive));
            reaches.of.insert(drive.clone(), reach);
            first.get_or_insert(gathered);
        }
        let gathered = first.unwrap_or_else(|| albums_away(None, known_albums, &known));
        let mut away = gathered.away;
        // Those of the other open drives are in the list of the albums.
        away.retain(|album| {
            let mut holders = album.holders.iter();
            !holders.any(|holder| read.iter().any(|(_, open, _)| open.copy == holder.copy))
        });
        reaches.clashes = Some(gathered.clashes);
        post(
            &sender,
            Message::AlbumsAway {
                root,
                away,
                safety,
                reaches,
            },
        );
    });
}

/// The other drives as seen from an open one, with its albums, and what is
/// gathered of the albums it does not hold. `whole` when it keeps them all.
fn reach_of(
    (identity, sums): (&Identity, &[AlbumSum]),
    drives: &[DriveAlbums],
    known: &album_memory::Known,
    whole: bool,
) -> (Reach, Gathered) {
    let others = drives.iter().filter(|drive| drive.copy != identity.copy);
    let related: Vec<&DriveAlbums> = (others.clone())
        .filter(|drive| drive.library == identity.library)
        .collect();
    let mut gathered = albums_away(
        Some((&identity.library, sums)),
        others.cloned().collect(),
        known,
    );
    let of_library = |album: &&AlbumAway| {
        let mut holders = album.holders.iter();
        holders.any(|holder| related.iter().any(|drive| drive.copy == holder.copy))
    };
    let named = sums.iter().filter(|sum| sum.name.is_some()).count();
    let connected = related
        .iter()
        .filter(|drive| known.connected.contains(&drive.copy));
    let reach = Reach {
        whole,
        copies: connected.map(|drive| drive.root.clone()).collect(),
        albums: named + gathered.away.iter().filter(of_library).count(),
        elsewhere: std::mem::take(&mut gathered.elsewhere),
    };
    (reach, gathered)
}

/// A drive the home page shows, to be counted.
pub struct ToCount {
    pub root: PathBuf,
    pub active: bool,
    pub connected: bool,
    pub elsewhere: bool,
}

/// What a drive or an online backup holds, as it is remembered.
struct Held {
    seen: DriveSeen,
    active: bool,
    connected: bool,
    elsewhere: bool,
}

impl Held {
    fn drive(&self) -> Drive<'_> {
        Drive {
            seen: &self.seen,
            active: self.active,
            connected: self.connected,
            elsewhere: self.elsewhere,
        }
    }
}

/// What is remembered of these drives and storages, each once. A place where
/// several drives came, one after the other, stands for them all.
fn held_by(drives: &[ToCount], storages: &[Storage], tell: &dyn Fn(&Path, String)) -> Vec<Held> {
    let folder = kept::drives_folder();
    let mut held = Vec::new();
    // Those that are there come before the places they left.
    let mut places: Vec<&ToCount> = drives.iter().collect();
    places.sort_by_key(|drive| !drive.connected);
    let mut counted = HashSet::new();
    for drive in places {
        let there = match drive.connected.then(|| copy_at(&drive.root)).transpose() {
            Ok(there) => there.flatten(),
            Err(error) => {
                tell(&drive.root, error.to_string());
                None
            }
        };
        let known = kept::drives_at(&folder, &drive.root).unwrap_or_else(|error| {
            tell(&drive.root, error.to_string());
            Vec::new()
        });
        for (copy, seen) in known {
            let here = drive.connected && (copy.is_none() || copy == there);
            if copy.is_none_or(|copy| counted.insert(copy)) {
                held.push(Held {
                    seen,
                    active: drive.active && here,
                    connected: here,
                    elsewhere: drive.elsewhere,
                });
            }
        }
    }
    // One place counts once, were it to be twice in the list.
    let mut places: BTreeSet<String> = storages.iter().map(Storage::name).collect();
    // Those another computer sends to are known from the drives.
    match elsewhere::backups(&known_drives::folder()) {
        Ok(known) => places.extend(known),
        Err(error) => tell(&known_drives::folder(), error.to_string()),
    }
    for name in places {
        match kept::drive(&folder, &name) {
            Ok(seen) => held.extend(seen.map(|seen| Held {
                seen,
                active: false,
                // Its photos can be restored, not looked at.
                connected: false,
                elsewhere: true,
            })),
            Err(error) => tell(Path::new(&name), error.to_string()),
        }
    }
    held
}

/// Counts what the drives and the backup `online` hold together, from what is
/// remembered of them, and what the `open` drives hold.
pub fn spawn_tally(
    sender: Sender<Message>,
    drives: Vec<ToCount>,
    open: Vec<PathBuf>,
    storages: Vec<Storage>,
    language: String,
    question: u64,
) {
    thread::spawn(move || {
        let tell = |root: &Path, error: String| {
            post(
                &sender,
                Message::Log(format!("{}: {error}", root.display())),
            );
        };
        let folder = kept::drives_folder();
        let held = held_by(&drives, &storages, &tell);
        let counted: Vec<Drive> = held.iter().map(Held::drive).collect();
        let held_online = |name: String| {
            kept::drive(&folder, &name).unwrap_or_else(|error| {
                tell(Path::new(&name), error.to_string());
                None
            })
        };
        let lacks = |libraries: &[&Library]| {
            let mut to_back_up = HashMap::new();
            for storage in &storages {
                let Some(held) = held_online(storage.name()) else {
                    continue;
                };
                let held: HashSet<u64> = held.photos.iter().map(|photo| photo.id).collect();
                let mut lacking = 0;
                for library in libraries {
                    let photos = library.photos_seen_in(&storage.sends)?;
                    lacking += (photos.iter())
                        .filter(|photo| !held.contains(&photo.id))
                        .count();
                }
                to_back_up.insert(storage.id, lacking);
            }
            Ok(to_back_up)
        };
        let untold = |error: rangee_core::Error| {
            let first = open.first().map_or(Path::new(""), PathBuf::as_path);
            tell(first, error.to_string());
        };
        let library = OpenDrives::at(&open).unwrap_or_else(|error| {
            untold(error);
            None
        });
        let counts =
            (library.as_ref()).and_then(|library| library.counts(&language).map_err(untold).ok());
        let libraries: Vec<&Library> = (library.iter()).flat_map(OpenDrives::libraries).collect();
        let to_back_up = lacks(&libraries).unwrap_or_else(|error| {
            untold(error);
            HashMap::new()
        });
        let mut albums = Vec::new();
        for library in &libraries {
            match library.album_sums() {
                Ok(sums) => albums.extend(sums),
                Err(error) => untold(error),
            }
        }
        post(
            &sender,
            Message::Tallied {
                question,
                tally: tally(&counted, &albums),
                counts,
                to_back_up,
            },
        );
        // After the numbers, which do not wait for them.
        let waiting = library.as_ref().map(waiting).transpose();
        let waiting = waiting.unwrap_or_else(|error| {
            untold(error);
            None
        });
        post(&sender, Message::WaitingSeen { question, waiting });
        let online_covers = || {
            let mut covers = Vec::new();
            let online = |held: &&Held| held.seen.disk.kind == DiskKind::Online;
            for Held { seen: held, .. } in held.iter().filter(online) {
                let ids = held.photos.iter().map(|photo| photo.id).collect();
                let mut some = Vec::new();
                for library in &libraries {
                    some.extend(covers_among(library, &ids)?);
                }
                some.truncate(COVERS);
                // Of other drives, those seen before stay.
                if !some.is_empty() {
                    covers.push((held.disk.id.clone(), some));
                }
            }
            Ok(covers)
        };
        match online_covers() {
            Ok(covers) => post(&sender, Message::OnlineCovers(covers)),
            Err(error) => untold(error),
        }
    });
}

/// Reads what the home page shows of a drive, or of a card.
pub fn spawn_glance(sender: Sender<Message>, root: PathBuf, card: bool, round: u64) {
    thread::spawn(move || {
        let glanced = if card {
            card_glance(&root)
        } else {
            if let Err(error) = remember_drive(&root) {
                post(
                    &sender,
                    Message::Log(format!("{}: {error}", root.display())),
                );
            }
            drive_glance(&root)
        };
        let result = glanced.map_err(|error| error.to_string());
        let drive = (!card && result.is_ok()).then(|| root.clone());
        post(
            &sender,
            Message::Glanced {
                root,
                round,
                result,
            },
        );
        // After its card is shown, which does not wait for it.
        if let Some(drive) = drive {
            tell_albums(&sender, &drive);
        }
    });
}

/// Remembers the albums of a drive again, where they are shared included.
pub fn spawn_remember_albums(sender: Sender<Message>, root: PathBuf) {
    thread::spawn(move || tell_albums(&sender, &root));
}

fn tell_albums(sender: &Sender<Message>, drive: &Path) {
    for error in remember_albums(drive).unwrap_or_else(|error| vec![error]) {
        let error = format!("{}: {error}", drive.display());
        post(sender, Message::Log(error));
    }
    let learnt = copy_at(drive)
        .map_err(|error| error.to_string())
        .and_then(|copy| match copy {
            Some(copy) => known_drives::exchange(drive, &copy),
            None => Ok(Vec::new()),
        });
    match learnt {
        Ok(drives) if drives.is_empty() => {}
        Ok(drives) => post(sender, Message::DrivesLearnt(drives)),
        Err(error) => post(
            sender,
            Message::Log(format!("{}: {error}", drive.display())),
        ),
    }
    post(sender, Message::AlbumsRemembered);
}

/// Looks for photos on the drives that are not the one at `root`, which is in
/// use. `text` is the search as it was typed.
pub fn spawn_search_elsewhere(
    sender: Sender<Message>,
    open: Vec<PathBuf>,
    text: String,
    search: Search,
) {
    thread::spawn(move || {
        let open: rangee_core::Result<Vec<Library>> =
            (open.iter().map(|root| Library::open_or_create(root))).collect();
        let found = open.and_then(|open| {
            let open: Vec<&Library> = open.iter().collect();
            elsewhere::search(&known_drives::folder(), &open, &search)
        });
        match found {
            Ok((found, errors)) => {
                for error in errors {
                    post(&sender, Message::Log(error.to_string()));
                }
                post(&sender, Message::FoundElsewhere { text, found });
            }
            Err(error) => post(&sender, Message::Log(error.to_string())),
        }
    });
}

fn describe(file: &ImportedFile) -> String {
    let name = &file.source.name;
    match &file.outcome {
        Outcome::Copied {
            destination,
            renamed,
            moved,
        } => {
            let done = match (moved, renamed) {
                (false, false) => tr("copied and verified:"),
                (false, true) => tr("copied and verified UNDER ANOTHER NAME:"),
                (true, false) => tr("moved:"),
                (true, true) => tr("moved UNDER ANOTHER NAME:"),
            };
            format!("{done} {name} → {}", destination.display())
        }
        Outcome::AlreadyInLibrary { existing } => {
            format!(
                "{} {name} = {}",
                tr("already in the library:"),
                existing.display()
            )
        }
        Outcome::Failed { reason } => format!("{} {name}: {reason}", tr("FAILED:")),
    }
}

fn describe_keep(path: &Path, reason: &KeepReason) -> String {
    match reason {
        KeepReason::ImportIncomplete => tr("the import did not finish"),
        KeepReason::CopyFailed => tr("its copy failed"),
        KeepReason::Renamed => tr("it was stored under another name"),
        KeepReason::ChangedOnCard => tr("it changed after being read"),
        KeepReason::LibraryCopyDiffers if is_xmp(&path.to_string_lossy()) => {
            tr("its photo was already in the library, where something else may be said of it")
        }
        KeepReason::LibraryCopyDiffers => tr("the copy already in the library is damaged"),
        KeepReason::ReadOnlyCard => {
            tr("the origin is read-only (on a card, check the lock switch)")
        }
        KeepReason::Error(error) => error.clone(),
    }
}

/// Where photos dragged to a folder go: an album, told by its name, or
/// without one the folders of photos filed by day.
pub struct MoveTo {
    pub album: Option<String>,
    /// What to call it when telling what was done.
    pub label: String,
}

/// What the button "Undo" takes back.
pub enum Undo {
    Move(Vec<Moved>),
    Script {
        root: PathBuf,
        /// What the script is called.
        name: String,
        done: script::Done,
    },
}

/// What a script would change.
#[derive(Debug, Clone)]
pub struct Proposal {
    pub root: PathBuf,
    /// What the script is called.
    pub name: String,
    /// How many photos it was run on.
    pub of: usize,
    pub changes: Vec<script::Agreed>,
    /// What went wrong with the programs it had run.
    pub wrong: Vec<String>,
    /// The name of the proposal of an AI assistant, which waits for what
    /// comes of it.
    pub asked_by: Option<String>,
}

impl Proposal {
    /// For how many photos other programs are run.
    pub fn photos_run(&self) -> usize {
        let wishes = self.changes.iter().map(|change| &change.wish);
        wishes.filter(|wish| !wish.programs.is_empty()).count()
    }

    pub fn runs_programs(&self) -> bool {
        self.photos_run() > 0
    }
}

/// The photos a script is run on.
#[derive(Debug, Clone)]
pub enum RunOn {
    Rows(Vec<PhotoRow>),
    /// Each by its album and its name.
    Named(Vec<(String, String)>),
}

/// A script to run: its file, and whether it may ask for other programs.
#[derive(Debug, Clone)]
pub struct ScriptToRun {
    pub file: PathBuf,
    pub programs: bool,
    pub asked: Option<AskedByScripts>,
}

/// The model scripts ask about photos.
#[derive(Debug, Clone)]
pub struct AskedByScripts {
    pub address: String,
    pub model: String,
    /// Whether it may answer in its own words.
    pub writes: bool,
}

impl AskedByScripts {
    /// `None` when no LLM may be asked anything.
    pub fn read(settings: &crate::settings::Settings) -> Option<AskedByScripts> {
        settings.ai().asks_llm().then(|| AskedByScripts {
            address: settings.describe_address(),
            model: settings.describe_model(),
            writes: settings.ai().writes(),
        })
    }

    fn asking(asked: Option<&AskedByScripts>) -> script::Asking {
        match asked {
            None => script::Asking::Off,
            Some(asked) => script::Asking::Model {
                // It answers in the language it is asked in.
                model: Arc::new(Describer::new(&asked.address, &asked.model, "English")),
                writes: asked.writes,
            },
        }
    }
}

/// The folder of the copies given to the programs of one run of a script.
fn folder_of_copies() -> PathBuf {
    static RUNS: AtomicU64 = AtomicU64::new(0);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    all_copies().join(run.to_string())
}

fn all_copies() -> PathBuf {
    let cache = gtk::glib::user_cache_dir();
    cache.join("rangee").join("for-programs")
}

/// Deletes the copies left by a run that was cut short. To be called when
/// rangée starts, no script running then.
pub fn delete_copies_left() -> std::io::Result<()> {
    match std::fs::remove_dir_all(all_copies()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Runs a script on photos and gives what it asks for, with what it
/// printed. Nothing is changed. `Ok(None)` once stopped.
pub fn propose(
    root: &Path,
    script: &ScriptToRun,
    photos: RunOn,
    language: &str,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<(Proposal, Vec<String>)>, String> {
    let file = &script.file;
    let called = file.file_name().unwrap_or_default().to_string_lossy();
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let photos = match photos {
        RunOn::Rows(photos) => photos,
        RunOn::Named(names) => rows_named(&library, &names).map_err(|error| error.to_string())?,
    };
    let text = Text {
        called: &called,
        text: &text,
        programs: script.programs,
        asked: script.asked.as_ref(),
    };
    proposal_of(&library, root, &text, photos, language, cancel, progress)
}

/// What a script says, saved or not yet.
pub struct Text<'a> {
    /// The name of its file.
    pub called: &'a str,
    pub text: &'a str,
    /// Whether it may ask for other programs.
    pub programs: bool,
    pub asked: Option<&'a AskedByScripts>,
}

/// The same for a script being written, on a drive that is only looked at.
pub fn try_script(
    root: &Path,
    script: &Text,
    photos: Vec<PhotoRow>,
    language: &str,
    cancel: &Arc<AtomicBool>,
) -> Result<Option<(Proposal, Vec<String>)>, String> {
    let library = Library::open_to_look(root).map_err(|error| error.to_string())?;
    proposal_of(
        &library,
        root,
        script,
        photos,
        language,
        cancel,
        &mut |_, _| {},
    )
}

fn proposal_of(
    library: &Library,
    root: &Path,
    script: &Text,
    photos: Vec<PhotoRow>,
    language: &str,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<(Proposal, Vec<String>)>, String> {
    let of = photos.len();
    let mut read =
        read_for_script(library, root, &photos, language).map_err(|error| error.to_string())?;
    if script.programs {
        let copies = folder_of_copies();
        for (nth, photo) in read.iter_mut().enumerate() {
            // A folder for each: two photos may have the same name.
            let copy = copies.join(nth.to_string()).join(&photo.filename);
            photo.copy = Some(copy.to_string_lossy().into_owned());
        }
    }
    let asking = AskedByScripts::asking(script.asked);
    let ran = script::run(
        script.text,
        script.called,
        &read,
        asking,
        cancel,
        &mut |done| progress(done, of),
    )
    .map_err(|error| why_not_asked(&error))?;
    let Some(ran) = ran else {
        return Ok(None);
    };
    let changes = photos.iter().zip(read).zip(ran.wishes);
    let changes = changes
        .filter(|(_, wish)| !wish.is_empty())
        .map(|((photo, was), wish)| script::Agreed {
            folder: photo.album.clone(),
            stem: photo.stem.clone(),
            file: format!("{}/{}", photo.album, photo.viewable_file),
            was,
            wish,
        })
        .collect();
    let proposal = Proposal {
        root: root.to_path_buf(),
        name: script::Header::of(script.text, script.called).name,
        of,
        changes,
        wrong: Vec::new(),
        asked_by: None,
    };
    Ok(Some((proposal, ran.printed)))
}

/// What stopped a script, in the language of the user where their settings
/// did.
fn why_not_asked(error: &str) -> String {
    let no_llm =
        tr("image:ask() needs the LLM: it is disabled in the settings of rangée, under AI");
    let no_texts = tr(
        "the settings of rangée do not let the LLM write texts: give image:ask() a list of answers to choose from",
    );
    error
        .replace(script::NO_LLM, &no_llm)
        .replace(script::NO_TEXTS, &no_texts)
}

/// Reads what an AI assistant proposes.
pub fn spawn_proposed(sender: Sender<Message>, waiting: crate::proposals::Waiting) {
    thread::spawn(move || {
        let changes = Library::open_to_look(&waiting.root)
            .map_err(|error| error.to_string())
            .and_then(|library| rangee_core::assistant::proposed(&library, &waiting.changes));
        post(
            &sender,
            Message::AssistantProposes {
                id: waiting.id,
                root: waiting.root,
                changes,
            },
        );
    });
}

/// These photos, as the drive knows them now.
fn rows_named(library: &Library, names: &[(String, String)]) -> rangee_core::Result<Vec<PhotoRow>> {
    let mut wanted: BTreeMap<&str, HashSet<String>> = BTreeMap::new();
    for (album, stem) in names {
        wanted.entry(album).or_default().insert(stem.to_lowercase());
    }
    let mut rows = Vec::new();
    for (album, stems) in wanted {
        let here = library.photos_in_album(album)?.into_iter();
        rows.extend(here.filter(|row| stems.contains(&row.stem.to_lowercase())));
    }
    Ok(rows)
}

/// Runs the programs a script asked for. A photo one fails with is left as
/// it is.
pub fn run_programs(
    mut proposal: Proposal,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
) -> Proposal {
    let agreed = std::mem::take(&mut proposal.changes);
    // Each copy is in a folder of its own, in the one of this run.
    let copy = agreed.iter().find_map(|change| change.was.copy.clone());
    let copies = copy.and_then(|copy| Some(Path::new(&copy).parent()?.parent()?.to_path_buf()));
    let ran = script::run_programs(&proposal.root, agreed, cancel, progress);
    proposal.changes = ran.well;
    proposal.wrong = ran.wrong;
    if let Some(copies) = copies.filter(|copies| copies.exists())
        && let Err(error) = std::fs::remove_dir_all(&copies)
    {
        proposal
            .wrong
            .push(format!("{}: {error}", copies.display()));
    }
    proposal
}

/// The photos an import brought to the drive, each by its album and its
/// name there.
fn photos_that_came(root: &Path, reports: &[rangee_core::import::ImportReport]) -> Vec<PhotoKey> {
    let mut photos = BTreeSet::new();
    let drive: Arc<Path> = root.into();
    for report in reports {
        let album = report.album_dir.strip_prefix(root);
        let album = album.unwrap_or(&report.album_dir).to_string_lossy();
        for file in &report.files {
            if let Outcome::Copied { destination, .. } = &file.outcome
                && !is_xmp(&file.source.name)
                && let Some(stem) = destination.file_stem()
            {
                // Once for a photo that is a JPEG and a raw file.
                let folder = Folder::new(drive.clone(), album.clone());
                photos.insert((folder, stem.to_string_lossy().into_owned()));
            }
        }
    }
    photos.into_iter().collect()
}

/// The same, as a task: what is left to do is told, for the window to have
/// it done as the rest.
pub fn spawn_programs(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    proposal: Proposal,
) {
    thread::spawn(move || {
        let proposal = run_programs(proposal, &cancel, &mut |done, of| {
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction: done as f64 / of as f64,
                    text: format!("{done} / {of}"),
                },
            );
        });
        post(
            &sender,
            Message::ProgramsRan {
                task,
                cancel,
                proposal,
            },
        );
    });
}

/// Runs a script on photos, each with the relative path of its folder. It
/// changes nothing: what it asks for is told.
pub fn spawn_script(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    root: PathBuf,
    script: ScriptToRun,
    photos: RunOn,
    language: String,
) {
    thread::spawn(move || {
        // Only for who waits for a model is its name worth telling. That the
        // script cannot be read is told when it is run.
        let asks = std::fs::read_to_string(&script.file).is_ok_and(|text| script::asks(&text));
        let model = script.asked.as_ref().filter(|_| asks);
        let model = model.map(|asked| format!("{} — ", asked.model));
        let model = model.unwrap_or_default();
        let tell = |fraction: f64, text: String| {
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction,
                    text,
                },
            );
        };
        if !model.is_empty() {
            tell(0.0, model.trim_end_matches(" — ").to_string());
        }
        let mut told = Instant::now();
        let mut progress = |done: usize, of: usize| {
            // A script does thousands of photos a second.
            if told.elapsed() > Duration::from_millis(100) {
                told = Instant::now();
                tell(done as f64 / of as f64, format!("{model}{done} / {of}"));
            }
        };
        let proposed = propose(&root, &script, photos, &language, &cancel, &mut progress);
        // Not `finish`: the photos did not change.
        let (summary, failed, proposal) = match proposed {
            Ok(None) => (tr("Stopped"), false, None),
            Ok(Some((proposal, printed))) => {
                for line in printed {
                    post(&sender, Message::Log(line));
                }
                let summary = match proposal.changes.len() {
                    0 => tr("The script changes nothing on these photos"),
                    some => ngettext(
                        "{} photo to change, if you agree",
                        "{} photos to change, if you agree",
                        some as u32,
                    )
                    .replace("{}", &some.to_string()),
                };
                (summary, false, Some(proposal))
            }
            Err(error) => (error, true, None),
        };
        post(&sender, Message::Log(summary.clone()));
        // Before the end of the task, that the next script waits for.
        if let Some(proposal) = proposal.filter(|proposal| !proposal.changes.is_empty()) {
            post(&sender, Message::ScriptRan(proposal));
        }
        post(
            &sender,
            Message::Finished {
                task,
                summary,
                failed,
            },
        );
    });
}

/// What a script can read of these photos.
fn read_for_script(
    library: &Library,
    root: &Path,
    photos: &[PhotoRow],
    language: &str,
) -> rangee_core::Result<Vec<script::Photo>> {
    let key = |album: &str, stem: &str| (album.to_string(), stem.to_lowercase());
    let named = |list: Vec<(String, String, String)>| -> HashMap<(String, String), String> {
        let list = list.into_iter();
        list.map(|(album, stem, name)| (key(&album, &stem), name))
            .collect()
    };
    let (cameras, lenses) = (
        named(library.camera_of_photos()?),
        named(library.lens_of_photos()?),
    );
    let mut said: HashMap<(String, String), Annotations> = library
        .annotated()?
        .into_iter()
        .map(|(album, stem, said)| (key(&album, &stem), said))
        .collect();
    photos
        .iter()
        .map(|photo| {
            let known = key(&photo.album, &photo.stem);
            let place = library.place_of(&photo.album, &photo.stem, language)?;
            let told = |name: String| Some(name).filter(|name| !name.is_empty());
            Ok(script::Photo {
                name: photo.stem.clone(),
                album: folder_named(&photo.album)?.name().map(str::to_string),
                taken_at: photo.taken_at.clone(),
                filename: Path::new(&photo.viewable_file)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                position: photo.position,
                country: place.as_ref().and_then(|place| told(place.country.clone())),
                city: place.and_then(|place| told(place.city)),
                camera: cameras.get(&known).cloned(),
                lens: lenses.get(&known).cloned(),
                said: said.remove(&known).unwrap_or_default(),
                marked: photo.marked,
                file: root.join(&photo.album).join(&photo.viewable_file),
                ..script::Photo::default()
            })
        })
        .collect()
}

/// Photos of a drive that moved to an album, to put them back where they
/// were.
#[derive(Debug, Clone)]
pub struct Moved {
    pub root: PathBuf,
    /// Where they are now: an album, or none for the folders by day.
    pub album: Option<String>,
    /// Whether that album was made for them.
    pub made: bool,
    /// Those of each folder they came from, with the day of each.
    pub from: Vec<(AlbumTarget, Vec<(chrono::NaiveDate, String)>)>,
}

/// Moves photos to an album or to the folders by day. They stay on their
/// drive, unless the album is on another one, `to_drive`.
pub fn spawn_move_photos(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    to_drive: Option<PathBuf>,
    by_folder: Vec<(Folder, Vec<String>)>,
    to: MoveTo,
) {
    thread::spawn(move || {
        let mut told = MovedSoFar::default();
        let ran = move_all(&sender, task, &cancel, to_drive, by_folder, &to, &mut told);
        let mut summary = crate::window::moved_summary(told.moved, &told.kept, &to.label);
        if told.from_elsewhere > 0 {
            let what = tr(
                "Those of another library were copied and checked: the first ones are in the trash of the album they left",
            );
            summary = format!("{summary}. {what}");
        }
        if !told.not_brought.is_empty() {
            let what =
                tr("Left where they were, not copied or in another album of that library already:");
            summary = format!("{summary}. {what} {}", told.not_brought.join(", "));
        }
        if told.stopped {
            summary = format!("{} — {summary}", tr("Stopped"));
        }
        let wrong = ran.is_err() || told.wrong;
        if let Err(error) = ran {
            summary = album_places::refusal(&error);
        }
        post(&sender, Message::LibraryChanged);
        // Once it is finished: the end of a task takes the button away.
        finish(&sender, task, summary, wrong);
        // What came from another drive is put back from its trash, by hand.
        if told.from_elsewhere == 0 && !told.can_go_back.is_empty() {
            post(&sender, Message::PhotosMoved(told.can_go_back));
        }
    });
}

/// What was moved before the end or a failure: it moved all the same.
#[derive(Default)]
struct MovedSoFar {
    moved: usize,
    /// How many of them came from another drive.
    from_elsewhere: usize,
    /// Those another photo of that name kept from moving.
    kept: Vec<String>,
    /// Those that stay on their drive.
    not_brought: Vec<String>,
    can_go_back: Vec<Moved>,
    stopped: bool,
    wrong: bool,
}

fn move_all(
    sender: &Sender<Message>,
    task: u64,
    cancel: &AtomicBool,
    to_drive: Option<PathBuf>,
    by_folder: Vec<(Folder, Vec<String>)>,
    to: &MoveTo,
    told: &mut MovedSoFar,
) -> rangee_core::Result<()> {
    let count = by_folder.len();
    let mut elsewhere: BTreeMap<PathBuf, Vec<(String, Vec<String>)>> = BTreeMap::new();
    for (done, (folder, stems)) in by_folder.into_iter().enumerate() {
        if to_drive.as_deref().is_some_and(|to| to != folder.drive()) {
            let from = elsewhere.entry(folder.drive().to_path_buf()).or_default();
            from.push((folder.path().to_string(), stems));
            continue;
        }
        post(
            sender,
            Message::Progress {
                task,
                fraction: done as f64 / count as f64,
                text: folder.path().to_string(),
            },
        );
        let mut library = Library::open_or_create(folder.drive())?;
        let made = match &to.album {
            Some(name) => library.folders_of_album(name)?.is_empty(),
            None => false,
        };
        let from = folder_named(&folder)?;
        let report = library.move_photos(&from, &stems, to.album.as_deref())?;
        told.moved += report.moved;
        told.kept.extend(report.kept);
        if !report.photos.is_empty() {
            let drive = folder.drive();
            match told.can_go_back.iter_mut().find(|one| one.root == drive) {
                Some(moved) => moved.from.push((from, report.photos)),
                None => told.can_go_back.push(Moved {
                    root: drive.to_path_buf(),
                    album: to.album.clone(),
                    made,
                    from: vec![(from, report.photos)],
                }),
            }
        }
        // The faces are known by the folder of their photo.
        library.group_people()?;
    }
    let (Some(here), Some(album)) = (to_drive, &to.album) else {
        return Ok(());
    };
    for (there, photos) in elsewhere {
        if told.stopped {
            let stay = photos.into_iter().flat_map(|(_, stems)| stems);
            told.not_brought.extend(stay);
            continue;
        }
        let mut library = Library::open_or_create(&here)?;
        let mut telling = telling_copies(sender, task, 2 * bytes_of(&there, &photos)?);
        let done = move_here(&mut library, &there, &photos, album, cancel, &mut telling)?;
        library.group_people()?;
        Library::open_or_create(&there)?.group_people()?;
        told.moved += done.moved;
        told.from_elsewhere += done.moved;
        told.not_brought.extend(done.kept);
        told.stopped = done.brought.stopped;
        for (place, reason) in &done.brought.failed {
            post(sender, Message::Log(format!("{place}: {reason}")));
        }
        if let Some(error) = &done.brought.stopped_by {
            post(sender, Message::Log(error.to_string()));
        }
        told.wrong |= !done.brought.failed.is_empty() || done.brought.stopped_by.is_some();
    }
    Ok(())
}

/// How much the files of these photos of a drive weigh.
fn bytes_of(root: &Path, by_folder: &[(String, Vec<String>)]) -> rangee_core::Result<u64> {
    let mut bytes = 0;
    for (folder, stems) in by_folder {
        let files = FolderDb::open_read_only(&root.join(folder))?.files()?;
        let of_them = files.iter().filter(|file| stems.contains(&file.stem));
        bytes += of_them.map(|file| file.size).sum::<u64>();
    }
    Ok(bytes)
}

/// Puts photos back where they were before they moved.
pub fn spawn_move_back(sender: Sender<Message>, task: u64, by_drive: Vec<Moved>) {
    thread::spawn(move || {
        let putting_back = || -> rangee_core::Result<(usize, Vec<String>)> {
            let (mut back, mut kept) = (0, Vec::new());
            for moved in &by_drive {
                let mut library = Library::open_or_create(&moved.root)?;
                for (from, photos) in &moved.from {
                    let report = library.move_back(moved.album.as_deref(), from, photos)?;
                    back += report.moved;
                    kept.extend(report.kept);
                }
                if let Some(name) = moved.album.as_deref().filter(|_| moved.made) {
                    library.trash_empty_album(name, &rangee_core::now_utc())?;
                }
                library.group_people()?;
            }
            Ok((back, kept))
        };
        let put_back = putting_back();
        post(&sender, Message::LibraryChanged);
        match put_back {
            Ok((back, kept)) => finish(
                &sender,
                task,
                crate::window::put_back_summary(back, &kept),
                false,
            ),
            Err(error) => finish(&sender, task, album_places::refusal(&error), true),
        }
    });
}

/// Where a job of annotating stands in the task that shows it: the photos
/// of a page may be in several folders, each its own job.
pub struct AnnotateTask {
    pub task: u64,
    /// The photos of the folders before this one.
    pub before: usize,
    /// The photos of all the folders.
    pub of: usize,
}

/// Something to do about the trash of photo folders, each told by its path
/// on the drive `root`.
pub enum TrashJob {
    /// Mark photos of a folder, or take their mark away.
    Mark {
        folder: Folder,
        stems: Vec<String>,
        marked: bool,
    },
    /// Take the mark of these photos away, by folder.
    Unmark {
        by_folder: Vec<(Folder, Vec<String>)>,
    },
    /// Change what is said of photos of a folder.
    Annotate {
        folder: Folder,
        stems: Vec<String>,
        change: rangee_core::albums::Change,
        /// The task that shows it, when the photos are many.
        shown: Option<AnnotateTask>,
    },
    /// Do what a script asked and the user agreed to.
    Script {
        task: u64,
        cancel: Arc<AtomicBool>,
        proposal: Proposal,
    },
    /// Take back what a script did.
    TakeBack {
        task: u64,
        root: PathBuf,
        done: script::Done,
    },
    /// Move these photos, by folder, to its trash.
    Trash {
        task: u64,
        by_folder: Vec<(Folder, Vec<String>)>,
    },
    /// Put photos back from the trash of their folder.
    Restore {
        task: u64,
        by_folder: Vec<(Folder, Vec<String>)>,
    },
    /// Delete for good what the trash of folders holds.
    Empty { task: u64, folders: Vec<Folder> },
    /// Have the XMP files of the photos that have a keyword follow where it
    /// now is in the tree. `task` shows it, when they are many.
    KeywordMoved {
        task: Option<u64>,
        root: PathBuf,
        word: String,
    },
    /// Record what the user says of faces; `go` is where the window is
    /// to go once it is.
    People {
        task: u64,
        open: Vec<PathBuf>,
        said: SaidOfPeople,
        go: Option<crate::place::Place>,
    },
}

/// What the user says of faces of the open drives.
pub enum SaidOfPeople {
    Faces(Vec<FaceKey>, SaidOfFace),
    /// A person has another name.
    Renamed(String, String),
}

/// The pictures on the card of the trash, as on those of the drives.
const WAITING_PICTURES: usize = 4;

/// The photos of the drive that wait to be thrown away, with pictures of
/// as many as a card shows: those in the trash first.
fn waiting(library: &OpenDrives) -> rangee_core::Result<Waiting> {
    let marked = library.photos_marked()?;
    let trash = library.photos_in_trash()?;
    let in_trash = trash.photos.iter().map(|photo| (photo, true));
    let mut pictures = Vec::new();
    for ((folder, stem), trashed) in in_trash.chain(marked.iter().map(|photo| (photo, false))) {
        if pictures.len() == WAITING_PICTURES {
            break;
        }
        let jpeg = if trashed {
            library.trashed_thumbnail(folder, stem)?
        } else {
            ThumbStore::open_or_create(&folder.dir())?.get(stem)?
        };
        // Kept empty when the photo has none.
        if let Some(jpeg) = jpeg.filter(|jpeg| !jpeg.is_empty()) {
            pictures.push(Thumbnail {
                jpeg,
                orientation: 1,
                photo_size: None,
            });
        }
    }
    Ok(Waiting {
        marked: marked.len(),
        trashed: trash.photos.len(),
        albums: trash.albums(),
        bytes: trash.bytes,
        pictures,
    })
}

fn folder_named(path: &str) -> rangee_core::Result<AlbumTarget> {
    AlbumTarget::from_relative_path(path)
        .ok_or_else(|| rangee_core::Error::NoSuchAlbum(path.to_string()))
}

/// Those of the faces that are on this drive, as it knows them.
fn faces_there(drive: &Path, faces: &[FaceKey]) -> Vec<rangee_core::library_db::FaceKey> {
    let faces = faces.iter().filter(|(folder, ..)| folder.drive() == drive);
    faces
        .map(|(folder, stem, rank)| (folder.path().to_string(), stem.clone(), *rank))
        .collect()
}

/// Has the drive of each folder do something with its photos.
fn on_each_drive(
    by_folder: &[(Folder, Vec<String>)],
    mut ask: impl FnMut(&mut Library, &AlbumTarget, &[String]) -> rangee_core::Result<()>,
) -> rangee_core::Result<()> {
    for drive in drives_of(by_folder) {
        let mut library = Library::open_or_create(drive)?;
        for (folder, stems) in by_folder.iter().filter(|(on, _)| on.drive() == drive) {
            ask(&mut library, &folder_named(folder)?, stems)?;
        }
    }
    Ok(())
}

fn drives_of(by_folder: &[(Folder, Vec<String>)]) -> BTreeSet<&Path> {
    by_folder.iter().map(|(folder, _)| folder.drive()).collect()
}

/// The faces are known by the folder of their photo, which moved.
fn group_people_again(by_folder: &[(Folder, Vec<String>)]) -> rangee_core::Result<()> {
    drives_of(by_folder)
        .into_iter()
        .try_for_each(|drive| Library::open_or_create(drive)?.group_people())
}

/// Starts the one thread that does what is asked about the trash, in the
/// order it is asked: a mark is written before the photos it is on are
/// moved, and two marks never write to the same album at once.
pub fn spawn_trash_worker(sender: Sender<Message>) -> mpsc::Sender<TrashJob> {
    use crate::window::{emptied_summary, restored_summary, trashed_summary};
    let (jobs, asked) = mpsc::channel::<TrashJob>();
    thread::spawn(move || {
        for job in asked {
            match job {
                TrashJob::People {
                    task,
                    open,
                    said,
                    go,
                } => {
                    let faces_done = std::cell::Cell::new(0);
                    let mut on_face = |done: usize, of: usize| {
                        // Each drive begins at its first face again.
                        faces_done.set(faces_done.get() + 1);
                        post(
                            &sender,
                            Message::Progress {
                                task,
                                fraction: done as f64 / of as f64,
                                text: format!("{done} / {of}"),
                            },
                        );
                    };
                    let mut on_drive = |root: &Path| -> rangee_core::Result<()> {
                        match &said {
                            SaidOfPeople::Faces(faces, said) => {
                                let here = faces_there(root, faces);
                                if here.is_empty() {
                                    return Ok(());
                                }
                                Library::open_or_create(root)?.say_of_faces(
                                    &here,
                                    said,
                                    &mut on_face,
                                )
                            }
                            SaidOfPeople::Renamed(name, new_name) => Library::open_or_create(root)?
                                .rename_person(name, new_name, &mut on_face),
                        }
                    };
                    let written = open.iter().try_for_each(|root| on_drive(root));
                    let faces_done = faces_done.get();
                    // Not `finish`: the photos themselves did not change.
                    let (summary, failed, go) = match written {
                        Ok(()) => (
                            format!(
                                "{faces_done} {}",
                                ngettext("face", "faces", faces_done as u32)
                            ),
                            false,
                            go,
                        ),
                        Err(error) => (album_places::refusal(&error), true, None),
                    };
                    post(&sender, Message::Log(summary.clone()));
                    post(
                        &sender,
                        Message::Finished {
                            task,
                            summary,
                            failed,
                        },
                    );
                    post(&sender, Message::PeopleChanged { go });
                }
                TrashJob::KeywordMoved { task, root, word } => {
                    let mut files = 0;
                    let mut on_photo = |done: usize, of: usize| {
                        files = of;
                        if let Some(task) = task {
                            post(
                                &sender,
                                Message::Progress {
                                    task,
                                    fraction: done as f64 / of as f64,
                                    text: format!("{done} / {of}"),
                                },
                            );
                        }
                    };
                    let written = Library::open_or_create(&root).and_then(|mut library| {
                        library.write_branches(&[word], &AtomicBool::new(false), &mut on_photo)
                    });
                    if let Some(task) = task {
                        post(
                            &sender,
                            Message::Finished {
                                task,
                                summary: match &written {
                                    Ok(()) => format!("{files} {}", tr("photos")),
                                    Err(error) => album_places::refusal(error),
                                },
                                failed: written.is_err(),
                            },
                        );
                    } else if let Err(error) = written {
                        post(&sender, Message::Notice(album_places::refusal(&error)));
                    }
                }
                TrashJob::Mark {
                    folder,
                    stems,
                    marked,
                } => {
                    let written =
                        Library::open_or_create(folder.drive()).and_then(|mut library| {
                            library.mark_photos(&folder_named(&folder)?, &stems, marked)
                        });
                    // The window showed the mark at once: it is told when
                    // the mark could not be kept, and shows the drive as it
                    // is.
                    if let Err(error) = written {
                        post(&sender, Message::Notice(album_places::refusal(&error)));
                        post(&sender, Message::LibraryChanged);
                    }
                }
                TrashJob::Unmark { by_folder } => {
                    let written = on_each_drive(&by_folder, |library, folder, stems| {
                        library.mark_photos(folder, stems, false)
                    });
                    if let Err(error) = written {
                        post(&sender, Message::Notice(album_places::refusal(&error)));
                    }
                    post(&sender, Message::LibraryChanged);
                }
                TrashJob::Annotate {
                    folder,
                    stems,
                    change,
                    shown,
                } => {
                    let mut on_photo = |done: usize| {
                        if let Some(shown) = &shown {
                            let done = shown.before + done;
                            post(
                                &sender,
                                Message::Progress {
                                    task: shown.task,
                                    fraction: done as f64 / shown.of as f64,
                                    text: format!("{done} / {}", shown.of),
                                },
                            );
                        }
                    };
                    let written =
                        Library::open_or_create(folder.drive()).and_then(|mut library| {
                            library.annotate_telling(
                                &folder_named(&folder)?,
                                &stems,
                                &change,
                                &mut on_photo,
                            )
                        });
                    if let Some(shown) = &shown
                        && (written.is_err() || shown.before + stems.len() == shown.of)
                    {
                        post(
                            &sender,
                            Message::Finished {
                                task: shown.task,
                                summary: match &written {
                                    Ok(()) => format!("{} {}", shown.of, tr("photos")),
                                    Err(error) => error.to_string(),
                                },
                                failed: written.is_err(),
                            },
                        );
                    }
                    match written {
                        Ok(()) => {
                            if !change.add_keywords.is_empty() || !change.remove_keywords.is_empty()
                            {
                                post(&sender, Message::KeywordsWritten);
                            }
                            if change.lens.is_some() {
                                // Those it had were made with the ratio of the
                                // other lens. The grid reads them after this.
                                let made = fill_thumbnails(
                                    &folder.dir(),
                                    &AtomicBool::new(false),
                                    &mut |_, _| {},
                                );
                                if let Err(error) = made {
                                    post(&sender, Message::Notice(album_places::refusal(&error)));
                                }
                                post(&sender, Message::LensesSaid(folder));
                            }
                        }
                        // As for a mark: the window showed it at once.
                        Err(error) => {
                            post(&sender, Message::Notice(album_places::refusal(&error)));
                            post(&sender, Message::LibraryChanged);
                        }
                    }
                }
                TrashJob::Script {
                    task,
                    cancel,
                    proposal:
                        Proposal {
                            root,
                            name,
                            changes,
                            wrong,
                            asked_by,
                            ..
                        },
                } => {
                    for line in &wrong {
                        post(&sender, Message::Log(line.clone()));
                    }
                    let mut on_photo = |done: usize, of: usize| {
                        post(
                            &sender,
                            Message::Progress {
                                task,
                                fraction: done as f64 / of as f64,
                                text: format!("{done} / {of}"),
                            },
                        );
                    };
                    let (done, result) = match Library::open_or_create(&root) {
                        Ok(mut library) => {
                            script::carry_out(&mut library, &changes, &cancel, &mut on_photo)
                        }
                        Err(error) => (script::Done::default(), Err(error)),
                    };
                    if let Some(id) = &asked_by {
                        let words = match &result {
                            Ok(()) if done.kept.is_empty() => {
                                format!("The user agreed: {} photos changed", done.photos)
                            }
                            Ok(()) => format!(
                                "The user agreed: {} photos changed. Not moved, a photo of that \
                                 name being in the album already: {}",
                                done.photos,
                                done.kept.join(", ")
                            ),
                            Err(error) => format!(
                                "The user agreed, but it failed after {} photos: {error}",
                                done.photos
                            ),
                        };
                        if let Err(error) = crate::proposals::Desk::new().say(id, &words) {
                            post(&sender, Message::Log(error.to_string()));
                        }
                    }
                    match result {
                        Ok(()) => {
                            let ran = changes.iter().filter(|one| !one.wish.programs.is_empty());
                            let summary = crate::window::scripted_summary(
                                done.photos,
                                ran.count(),
                                &done.kept,
                                &wrong,
                            );
                            finish(&sender, task, summary, !wrong.is_empty())
                        }
                        Err(error) => finish(&sender, task, album_places::refusal(&error), true),
                    }
                    post(&sender, Message::KeywordsWritten);
                    if done.can_be_taken_back() {
                        post(&sender, Message::ScriptDone { root, name, done });
                    }
                }
                TrashJob::TakeBack { task, root, done } => {
                    let taken = Library::open_or_create(&root)
                        .and_then(|mut library| script::take_back(&mut library, &done));
                    match taken {
                        Ok(kept) => {
                            let back = done.photos.saturating_sub(kept.len());
                            let summary = crate::window::taken_back_summary(back, &kept);
                            finish(&sender, task, summary, false)
                        }
                        Err(error) => finish(&sender, task, album_places::refusal(&error), true),
                    }
                    post(&sender, Message::KeywordsWritten);
                }
                TrashJob::Trash { task, by_folder } => {
                    let trashing = || -> rangee_core::Result<(usize, Vec<String>)> {
                        let (mut moved, mut kept) = (0, Vec::new());
                        on_each_drive(&by_folder, |library, folder, stems| {
                            let report =
                                library.trash_photos(folder, stems, &rangee_core::now_utc())?;
                            moved += report.moved;
                            kept.extend(report.kept);
                            Ok(())
                        })?;
                        group_people_again(&by_folder)?;
                        Ok((moved, kept))
                    };
                    match trashing() {
                        Ok((moved, kept)) => {
                            finish(&sender, task, trashed_summary(moved, &kept), false)
                        }
                        Err(error) => finish(&sender, task, album_places::refusal(&error), true),
                    }
                }
                TrashJob::Restore { task, by_folder } => {
                    let restoring = || -> rangee_core::Result<(usize, Vec<String>)> {
                        let (mut moved, mut kept) = (0, Vec::new());
                        on_each_drive(&by_folder, |library, folder, stems| {
                            let report = library.restore_photos(folder, stems)?;
                            moved += report.moved;
                            kept.extend(report.kept);
                            Ok(())
                        })?;
                        group_people_again(&by_folder)?;
                        Ok((moved, kept))
                    };
                    match restoring() {
                        Ok((moved, kept)) => {
                            finish(&sender, task, restored_summary(moved, &kept), false)
                        }
                        Err(error) => finish(&sender, task, album_places::refusal(&error), true),
                    }
                }
                TrashJob::Empty { task, folders } => {
                    let emptying = || -> rangee_core::Result<(usize, u64)> {
                        let (mut photos, mut bytes) = (0, 0);
                        for folder in &folders {
                            let mut library = Library::open_or_create(folder.drive())?;
                            let emptied = library.empty_trash(&folder_named(folder)?)?;
                            photos += emptied.photos;
                            bytes += emptied.bytes;
                        }
                        Ok((photos, bytes))
                    };
                    match emptying() {
                        Ok((photos, bytes)) => finish(
                            &sender,
                            task,
                            emptied_summary(photos, &gtk::glib::format_size(bytes)),
                            false,
                        ),
                        Err(error) => finish(&sender, task, album_places::refusal(&error), true),
                    }
                }
            }
        }
    });
    jobs
}

/// Measures how fast the drive or card at `root` is, and keeps the result in
/// `reports`. A card is written to only with `writes`; a drive always is.
pub fn spawn_speed_test(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    root: PathBuf,
    reports: PathBuf,
    tested: crate::health_window::Tested,
    writes: bool,
) {
    use crate::health_window::{Tested, speed_report};
    use rangee_core::reports::{Kind, save};
    use rangee_core::speed::{Limits, ON_A_CARD, keep, measure, measure_card, read_card};
    thread::spawn(move || {
        let mut told: Option<Instant> = None;
        let mut tell = |fraction: f64, text: &dyn Fn() -> String| {
            // Telling of every piece read would flood the window.
            if told.is_none_or(|told| told.elapsed() >= Duration::from_millis(250)) {
                told = Some(Instant::now());
                let text = text();
                post(
                    &sender,
                    Message::Progress {
                        task,
                        fraction,
                        text,
                    },
                );
            }
        };
        let mut written = |done: f64, reads: bool| {
            tell(done, &|| match reads {
                false => tr("Writing a temporary file"),
                true => tr("Reading it back from the library"),
            })
        };
        let measured = match tested {
            Tested::Card if writes => measure_card(&root, ON_A_CARD, &cancel, &mut written),
            Tested::Card => read_card(&root, Limits::default().time, &cancel, &mut |done| {
                tell(done, &|| tr("Reading photos of the card"))
            }),
            _ => measure(&root, Limits::default(), &cancel, &mut written),
        };
        let kept = measured.and_then(|speed| {
            let Some(speed) = speed else {
                return Ok(None);
            };
            let now = rangee_core::now_utc();
            let firsts = keep(&reports, &now, &speed)?;
            let text = speed_report(&speed, &firsts, tested, crate::window::local_time);
            let text = with_whose(text, &reports);
            let path = save(&reports, &now, Kind::Speed, &text)?;
            Ok(Some((path, text)))
        });
        match kept {
            Ok(Some((path, text))) => {
                post(&sender, Message::HealthReportSaved { of: root, path });
                // The speeds follow the title, up to an empty line.
                let speeds = text.lines().skip(1).take_while(|line| !line.is_empty());
                let speeds: Vec<&str> = speeds.collect();
                finish(&sender, task, speeds.join(" — "), false);
            }
            Ok(None) => {
                let said = tr("Speed test stopped");
                post(&sender, Message::SpeedNotTested(root, said.clone()));
                finish(&sender, task, said, false);
            }
            Err(error) => {
                let said = format!("{}: {}", tr("Speed not measured"), reason(error));
                post(&sender, Message::SpeedNotTested(root, said.clone()));
                finish(&sender, task, said, true);
            }
        }
    });
}

/// A report of a card, that says so when it may be mistaken for another.
fn with_whose(text: String, reports: &Path) -> String {
    if !crate::health::shares_its_name(reports) {
        return text;
    }
    let shared = tr(
        "This card has no number of its own: its reports are kept together with those of other such cards of the same size.",
    );
    format!("{text}\n{shared}")
}

/// Reads a memory card to tell what of it cannot be read: every file, or
/// with `whole` the card from end to end, for which the system asks for the
/// administrator password. The report is kept in `reports`.
pub fn spawn_card_check(
    sender: Sender<Message>,
    task: u64,
    cancel: Arc<AtomicBool>,
    card: PathBuf,
    reports: PathBuf,
    whole: bool,
) {
    use crate::health_window::{check_summary, files_report, whole_report};
    use rangee_core::reports::{Kind, read_all_files, save};
    thread::spawn(move || {
        let identity = crate::health::card_identity(&card);
        // Telling of every piece read would flood the window.
        let mut told = Instant::now();
        let mut tell = |done: u64, total: u64, text: String| {
            if told.elapsed() >= Duration::from_millis(250) {
                told = Instant::now();
                let fraction = if total == 0 {
                    0.0
                } else {
                    done as f64 / total as f64
                };
                post(
                    &sender,
                    Message::Progress {
                        task,
                        fraction,
                        text,
                    },
                );
            }
        };
        let (text, kind, unreadable, stopped) = if whole {
            let read = crate::health::read_whole_card(&card, &cancel, &mut |done, total| {
                tell(done, total, card.display().to_string())
            });
            match read {
                Ok(read) => (
                    whole_report(&read, identity.as_ref()),
                    Kind::Whole,
                    read.errors.lines().count(),
                    read.stopped,
                ),
                Err(reason) => {
                    let why = crate::window::no_report_text(&reason);
                    finish(
                        &sender,
                        task,
                        format!("{}: {why}", tr("Card not checked")),
                        true,
                    );
                    return;
                }
            }
        } else {
            let read = read_all_files(&card, &cancel, &mut |done, total, path| {
                tell(done, total, path.display().to_string())
            });
            (
                files_report(&read, identity.as_ref()),
                Kind::Files,
                read.unreadable.len(),
                read.stopped,
            )
        };
        let text = with_whose(text, &reports);
        match save(&reports, &rangee_core::now_utc(), kind, &text) {
            Ok(path) => {
                post(&sender, Message::HealthReportSaved { of: card, path });
                let (summary, bad) = check_summary(unreadable, stopped);
                finish(&sender, task, summary, bad);
            }
            Err(error) => finish(&sender, task, error.to_string(), true),
        }
    });
}

/// Has the full health report of the drive that holds `root` written, which
/// makes the system ask for the administrator password.
pub fn spawn_health_report(sender: Sender<Message>, root: PathBuf) {
    thread::spawn(move || {
        let result = crate::health::full_report(&root);
        post(&sender, Message::HealthReportRead { root, result });
    });
}

/// Asks the drive that holds `root` how it is, compares with what was
/// recorded on it last time, and records what changed.
pub fn spawn_health(sender: Sender<Message>, root: PathBuf) {
    thread::spawn(move || {
        let check = || {
            let Some(health) = crate::health::read(&root)? else {
                return Ok(None);
            };
            let worries = rangee_core::health::check(&root, &rangee_core::now_utc(), &health)
                .map_err(|error| error.to_string())?;
            Ok(Some((health, worries)))
        };
        let result = check();
        post(&sender, Message::Health { root, result });
    });
}

/// The least an import must copy for its speed to be remembered: 100 MB.
const WORTH_MEASURING: u64 = 100_000_000;

/// Imports the files of `batches`. With `moving` they do not stay at the
/// origin: those that could only be copied are deleted from it once all are
/// verified. The files are those of `device` when there is one, and what was
/// taken from it is then kept on the drive.
pub fn spawn_import(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    device: Option<(Arc<Usb>, Who)>,
    batches: Vec<Batch>,
    cancel: Arc<AtomicBool>,
    moving: bool,
) {
    thread::spawn(move || {
        // Each byte is written once and read back once.
        let files = || batches.iter().flat_map(|batch| &batch.files);
        let total = 2 * files().map(|file| file.size).sum::<u64>();
        let count = files().count();
        let mut pace = Pace::new(total);
        let mut current = String::new();
        let begun = Instant::now();

        let result = Library::open_or_create(&root).and_then(|mut library| {
            let on_event = &mut |event: ImportEvent<'_>| match event {
                ImportEvent::FileStarted { index, name } => {
                    current = format!("{} / {count} — {name}", index + 1);
                }
                ImportEvent::Bytes(bytes) => {
                    if let Some((fraction, text)) = pace.passed(bytes, &current) {
                        post(
                            &sender,
                            Message::Progress {
                                task,
                                fraction,
                                text,
                            },
                        );
                    }
                }
                ImportEvent::FileFinished { file, .. } => {
                    post(&sender, Message::Log(describe(file)));
                }
                ImportEvent::NoThumbnail { name, reason } => post(
                    &sender,
                    Message::Log(format!("{name}: {} ({reason})", tr("no small picture"))),
                ),
            };
            match &device {
                Some((device, who)) => {
                    let reports =
                        import_batches_from(&mut library, &**device, batches, &cancel, on_event)?;
                    // Also when the import stopped: what was copied was taken.
                    rangee_core::taken::add_imported(&root, who, &reports)?;
                    Ok(reports)
                }
                None if moving => move_batches(&mut library, batches, &cancel, on_event),
                None => import_batches(&mut library, batches, &cancel, on_event),
            }
        });

        let went_wrong = match &result {
            Err(_) => true,
            Ok(reports) => reports.iter().any(|report| {
                report.stopped_by.is_some()
                    || report
                        .files
                        .iter()
                        .any(|file| matches!(file.outcome, Outcome::Failed { .. }))
            }),
        };
        // Stopped by the user, it is neither done nor wrong.
        let all_there = !went_wrong
            && matches!(&result, Ok(reports) if !reports.iter().any(|report| report.cancelled));
        let mut albums: Vec<String> = result
            .iter()
            .flatten()
            .filter_map(|report| report.album_dir.strip_prefix(&root).ok())
            .map(|album| {
                let parts: Vec<_> = album.iter().map(|part| part.to_string_lossy()).collect();
                parts.join("/")
            })
            .collect();
        albums.dedup();
        // Before deleting: what follows an import, and the photos on the
        // pages, do not wait for it.
        post(&sender, Message::LibraryChanged);
        if all_there {
            let photos = photos_that_came(&root, result.as_deref().unwrap_or_default());
            post(
                &sender,
                Message::ImportDone {
                    task,
                    albums,
                    photos,
                },
            );
            // Each byte passed twice. A few files say little about speed:
            // only a real amount of copying is worth remembering.
            let copied = match moved_of(result.as_deref().unwrap_or_default()) {
                0 => pace.done / 2,
                // Moving writes nothing: it says nothing of the speed.
                _ => 0,
            };
            let seconds = begun.elapsed().as_secs_f64();
            if copied >= WORTH_MEASURING
                && let Err(error) =
                    rangee_core::import::remember_speed(&root, (copied as f64 / seconds) as u64)
            {
                post(&sender, Message::Notice(error.to_string()));
            }
        }
        let mut deleted = false;
        let summary = match result {
            Err(error) => format!(
                "{}: {}",
                tr("Import not started"),
                album_places::refusal(&error)
            ),
            Ok(reports) => {
                let handled = || reports.iter().flat_map(|report| &report.files);
                let count_where =
                    |wanted: fn(&Outcome) -> bool| handled().filter(|f| wanted(&f.outcome)).count();
                let moved = moved_of(&reports);
                let copied = count_where(|o| matches!(o, Outcome::Copied { moved: false, .. }));
                let renamed = count_where(|o| matches!(o, Outcome::Copied { renamed: true, .. }));
                let known = count_where(|o| matches!(o, Outcome::AlreadyInLibrary { .. }));
                let failed = count_where(|o| matches!(o, Outcome::Failed { .. }));
                let undated = handled().filter(|f| !f.source.dated).count();
                let mut summary = format!(
                    "{copied} {}, {known} {}, {renamed} {}, {failed} {}, {undated} {}",
                    tr("copied and verified"),
                    tr("already in the library"),
                    tr("renamed"),
                    tr("failed"),
                    tr("without a shooting date"),
                );
                if moved > 0 {
                    summary = format!("{moved} {}, {summary}", tr("moved"));
                }
                // Only the last folder reached can have been cut short.
                let last = reports.last();
                if last.is_some_and(|report| report.cancelled) {
                    summary = format!("{} — {summary}", tr("Import cancelled"));
                } else if let Some(error) = last.and_then(|report| report.stopped_by.as_ref()) {
                    summary = format!("{}: {error} — {summary}", tr("Import STOPPED"));
                } else {
                    summary = format!("{} — {summary}", tr("Import finished"));
                }

                if moving {
                    let cleanup = match &device {
                        Some((device, _)) => delete_verified_from_device(&**device, &reports),
                        None => delete_verified_from_card(&reports),
                    };
                    deleted = !cleanup.deleted.is_empty();
                    for path in &cleanup.deleted {
                        post(
                            &sender,
                            Message::Log(format!(
                                "{} {}",
                                tr("deleted from the origin:"),
                                path.display()
                            )),
                        );
                    }
                    for (path, reason) in &cleanup.kept {
                        post(
                            &sender,
                            Message::Log(format!(
                                "{} {} ({})",
                                tr("kept at the origin:"),
                                path.display(),
                                describe_keep(path, reason)
                            )),
                        );
                    }
                    summary = format!(
                        "{summary}. {} {}, {} {}",
                        cleanup.deleted.len() - moved,
                        tr("deleted from the origin"),
                        cleanup.kept.len(),
                        tr("kept at the origin"),
                    );
                } else {
                    summary = format!("{summary}. {}", tr("Nothing deleted from the origin"));
                }
                summary
            }
        };
        finish(&sender, task, summary, went_wrong);
        post(
            &sender,
            if deleted {
                Message::SourceChanged
            } else {
                Message::SourceImported
            },
        );
    });
}

/// How many files of an import were moved rather than copied.
fn moved_of(reports: &[rangee_core::import::ImportReport]) -> usize {
    let files = reports.iter().flat_map(|report| &report.files);
    files
        .filter(|file| matches!(file.outcome, Outcome::Copied { moved: true, .. }))
        .count()
}

/// Re-reads every file of the given albums and compares it with its hash.
pub fn spawn_verify(
    sender: Sender<Message>,
    task: u64,
    root: PathBuf,
    albums: Vec<AlbumTarget>,
    skip_verified_since: Option<String>,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        verify(
            &sender,
            task,
            &root,
            Some(albums),
            skip_verified_since,
            &cancel,
        );
    });
}

/// Re-reads every file of a copy of the active drive.
pub fn spawn_check_copy(
    sender: Sender<Message>,
    task: u64,
    copy: PathBuf,
    cancel: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        verify(&sender, task, &copy, None, None, &cancel);
        post(&sender, Message::CopyChecked(copy));
    });
}

/// Without `albums`, every album of the drive is verified.
fn verify(
    sender: &Sender<Message>,
    task: u64,
    root: &Path,
    albums: Option<Vec<AlbumTarget>>,
    skip_verified_since: Option<String>,
    cancel: &AtomicBool,
) {
    let opened = Library::open_or_create(root).and_then(|library| {
        let albums = match albums {
            Some(albums) => albums,
            None => library
                .album_paths()?
                .iter()
                .filter_map(|path| AlbumTarget::from_relative_path(path))
                .collect(),
        };
        Ok((library, albums))
    });
    let (mut library, albums) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            finish(
                sender,
                task,
                format!("{}: {error}", tr("Verification not started")),
                true,
            );
            return;
        }
    };
    let (mut intact, mut skipped, mut problems, mut untracked) = (0, 0, 0, 0);
    let mut cancelled = false;
    for (index, album) in albums.iter().enumerate() {
        let album_dir = library.album_dir(album);
        let fraction = index as f64 / albums.len() as f64;
        let result = verify_album(
            &album_dir,
            skip_verified_since.as_deref(),
            cancel,
            &mut |path| {
                post(
                    sender,
                    Message::Progress {
                        task,
                        fraction,
                        text: path.display().to_string(),
                    },
                );
            },
        );
        match result {
            Ok(report) => {
                intact += report.intact;
                skipped += report.skipped;
                problems += report.problems.len();
                untracked += report.untracked.len();
                for (path, problem) in &report.problems {
                    let what = match problem {
                        Problem::Missing => tr("MISSING:"),
                        Problem::ChecksumMismatch => tr("CORRUPTED (content changed):"),
                        Problem::DeviceReadError(_) => {
                            tr("CORRUPTED (the disk or the file system refused to read it):")
                        }
                        Problem::Unreadable(_) => tr("UNREADABLE:"),
                    };
                    post(sender, Message::Log(format!("{what} {}", path.display())));
                }
                for path in &report.untracked {
                    post(
                        sender,
                        Message::Log(format!(
                            "{} {}",
                            tr("not imported by rangée:"),
                            path.display()
                        )),
                    );
                }
                // The master copies when each file was last verified.
                if let Err(error) = library.refresh_album(album) {
                    post(sender, Message::Log(error.to_string()));
                }
                if report.cancelled {
                    cancelled = true;
                    break;
                }
            }
            Err(error) => {
                problems += 1;
                post(
                    sender,
                    Message::Log(format!(
                        "{} {}: {error}",
                        tr("ALBUM NOT CHECKED:"),
                        album_dir.display()
                    )),
                );
            }
        }
    }
    let state = if cancelled {
        tr("Verification stopped")
    } else {
        tr("Verification finished")
    };
    finish(
        sender,
        task,
        format!(
            "{state} — {intact} {}, {problems} {}, {skipped} {}, {untracked} {}",
            tr("intact"),
            tr("PROBLEMS (see the Log)"),
            tr("already checked"),
            tr("files not imported by rangée"),
        ),
        problems > 0,
    );
}

#[cfg(test)]
mod tests {
    use gtk::prelude::TextureExt;

    use super::*;

    #[test]
    fn what_came_back_is_told_one_fact_after_the_other() {
        let back = |photos, already, failed: usize, stopped| BroughtBack {
            photos,
            already,
            failed: vec![(String::new(), String::new()); failed],
            stopped,
        };
        assert_eq!(
            brought_back_summary(&back(2, 1, 0, false)),
            "2 photos are back in their album. 1 photo was in the library already."
        );
        assert_eq!(
            brought_back_summary(&back(0, 0, 1, false)),
            "1 file did NOT come back: the Log says why."
        );
        assert_eq!(
            brought_back_summary(&back(0, 0, 0, true)),
            "Stopped. 0 photos are back in their album."
        );
    }

    #[test]
    fn each_open_drive_knows_its_own_copies_and_no_others() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let (home, laptop, old) = (at("home"), at("laptop"), at("old"));
        for drive in [&home, &laptop, &old] {
            Library::open_or_create(drive).unwrap();
        }
        let (of_home, of_laptop) = (at("copy of home"), at("copy of laptop"));
        for (drive, copy) in [(&home, &of_home), (&laptop, &of_laptop)] {
            std::fs::create_dir(copy).unwrap();
            rangee_core::sync::start_copy(drive, copy).unwrap();
        }

        let others = [old, of_laptop.clone(), of_home.clone()];
        let copies = |drive: &PathBuf| -> Vec<(PathBuf, PathBuf)> {
            let copies = copies_among(drive, &others).unwrap();
            copies
                .into_iter()
                .map(|copy| (copy.root, copy.of))
                .collect()
        };
        assert_eq!(copies(&home), [(of_home.clone(), home.clone())]);
        assert_eq!(copies(&laptop), [(of_laptop, laptop.clone())]);
        // Were one asked for all the same, the drives themselves refuse it.
        assert!(rangee_core::sync::compare(&laptop, &of_home).is_err());
    }

    #[test]
    fn each_open_drive_reaches_the_drives_that_hold_its_albums() {
        use rangee_core::album_memory::AlbumSeen;
        use rangee_core::library_db::Stars;

        let album = |name: &str, photos: std::ops::Range<u64>| AlbumSeen {
            name: name.to_string(),
            folder: format!("2026/2026-08 {name}"),
            bytes: 1,
            given: Stars::default(),
            photos: photos
                .map(|id| rangee_core::tally::Seen { id, day: 1 })
                .collect(),
            pictures: vec![],
            shares: vec![],
        };
        let drive = |copy: &str, library: &str, albums: Vec<AlbumSeen>| DriveAlbums {
            library: library.to_string(),
            copy: copy.to_string(),
            root: Path::new("/media").join(copy),
            kind: DiskKind::External,
            read_at: 1,
            albums,
        };
        let drives = [
            drive("home", "one", vec![album("Rome", 0..4)]),
            drive("laptop", "two", vec![album("Tour", 10..14)]),
            drive("of home", "one", vec![album("Rome", 0..4)]),
            drive(
                "of laptop",
                "two",
                vec![album("Tour", 10..14), album("Lunch", 20..22)],
            ),
        ];
        let known = album_memory::Known {
            drives: Vec::new(),
            connected: drives.iter().map(|drive| drive.copy.clone()).collect(),
        };
        let seen_from = |at: usize| {
            let open = &drives[at];
            let identity = Identity {
                library: open.library.clone(),
                copy: open.copy.clone(),
            };
            let sums: Vec<AlbumSum> = (open.albums.iter())
                .map(|album| AlbumSum {
                    name: Some(album.name.clone()),
                    seen: album.photos.clone(),
                    ..AlbumSum::default()
                })
                .collect();
            let (reach, _) = reach_of((&identity, &sums), &drives, &known, false);
            let mut elsewhere: Vec<(String, Vec<PathBuf>)> = (reach.elsewhere.into_iter())
                .map(|(name, holders)| (name, holders.into_iter().map(|one| one.root).collect()))
                .collect();
            elsewhere.sort();
            (reach.copies, reach.albums, elsewhere)
        };
        let place = |copy: &str| vec![Path::new("/media").join(copy)];
        assert_eq!(
            seen_from(0),
            (
                place("of home"),
                1,
                vec![("Rome".to_string(), place("of home"))]
            )
        );
        // Its copy holds an album more.
        assert_eq!(
            seen_from(1),
            (
                place("of laptop"),
                2,
                vec![("Tour".to_string(), place("of laptop"))]
            )
        );
    }

    #[test]
    fn a_backup_does_not_go_among_the_albums_shared_from_the_same_account() {
        let account = Account {
            kind: accounts::Kind::Sftp,
            address: "ftp.example.org".to_string(),
            folder: "www/photos".to_string(),
            site: "https://www.example.org".to_string(),
            site_folder: "photos".to_string(),
            ..Account::default()
        };
        let shared = web_access(&account, Way::Sftp, String::new());
        assert_eq!(shared.folder, "www/photos");
        assert_eq!(shared.site, "https://www.example.org/photos");
        let storage = Storage {
            account,
            folder: "backup".to_string(),
            ..Storage::default()
        };
        let backup = access_of_backup(&storage, Way::Sftp, String::new());
        assert_eq!(
            (backup.server, backup.folder),
            (shared.server, storage.folder)
        );
    }

    #[test]
    fn a_script_run_after_an_import_sees_the_photos_that_came_and_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let (card, drive) = (dir.path().join("card"), dir.path().join("drive"));
        std::fs::create_dir(&card).unwrap();
        let mut library = Library::open_or_create(&drive).unwrap();
        let mut bring = |name: &str| {
            std::fs::write(card.join(name), name).unwrap();
            let files = rangee_core::scan::scan_folder(&card).unwrap();
            let stop = AtomicBool::new(false);
            let reports = rangee_core::import::import_sorted(
                &mut library,
                files,
                Some("Tour"),
                &stop,
                &mut |_| {},
            );
            photos_that_came(&drive, &reports.unwrap())
        };
        bring("FIRST.JPG");
        let came = bring("SECOND.JPG");
        assert_eq!(came.len(), 1);

        let file = dir.path().join("a.lua");
        let text = r#"print(image.filename) image:run("true", image.copy)"#;
        std::fs::write(&file, text).unwrap();
        let run = |programs: bool| {
            let script = ScriptToRun {
                file: file.clone(),
                programs,
                asked: None,
            };
            let named = came.iter();
            let named = named.map(|(folder, stem)| (folder.path().to_string(), stem.clone()));
            let photos = RunOn::Named(named.collect());
            propose(
                &drive,
                &script,
                photos,
                "en",
                &Arc::default(),
                &mut |_, _| {},
            )
        };
        let (proposal, printed) = run(true).unwrap().unwrap();
        assert_eq!(printed, ["SECOND.JPG"]);
        assert_eq!((proposal.of, proposal.photos_run()), (1, 1));
        assert!(run(false).is_err());
    }

    #[test]
    fn what_became_of_photos_on_commons_is_told_in_one_line() {
        let became = |links: usize, wrong: usize, stopped: bool| OnCommons {
            links: (0..links).map(|at| format!("link{at}")).collect(),
            wrong: (0..wrong).map(|at| format!("P{at}: no")).collect(),
            stopped,
        };
        let told = |links, wrong, stopped, count| {
            became(links, wrong, stopped).summary("Shared there", count)
        };
        assert_eq!(told(1, 0, false, 1), ("Shared there: link0".into(), false));
        assert_eq!(told(3, 0, false, 3), ("Shared there: 3 / 3".into(), false));
        assert_eq!(
            told(1, 1, false, 2),
            ("Shared there: 1 / 2 — P0: no".into(), true)
        );
        assert_eq!(
            told(1, 0, true, 4),
            ("Shared there: 1 / 4 — stopped".into(), false)
        );
        assert_eq!(
            told(0, 5, false, 5),
            ("Photos not shared — P0: no; P1: no; P2: no; …".into(), true)
        );
    }

    #[test]
    fn a_raw_file_is_looked_at_through_the_jpeg_it_holds() {
        let rgb = gtk::gdk_pixbuf::Colorspace::Rgb;
        let photo = gtk::gdk_pixbuf::Pixbuf::new(rgb, false, 8, 60, 40).unwrap();
        let jpeg = photo.save_to_bufferv("jpeg", &[]).unwrap();
        let mut raf = b"FUJIFILMCCD-RAW ".to_vec();
        raf.resize(84, 0);
        raf.extend_from_slice(&92u32.to_be_bytes());
        raf.extend_from_slice(&(jpeg.len() as u32).to_be_bytes());
        raf.extend_from_slice(&jpeg);
        raf.extend_from_slice(b"what the sensor saw");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("DSCF0001.RAF");
        std::fs::write(&path, raf).unwrap();

        let whole = decoded(&path, None).unwrap();
        assert_eq!((whole.width(), whole.height()), (60, 40));
        let small = decoded(&path, Some(30)).unwrap();
        assert_eq!((small.width(), small.height()), (30, 20));
    }
}
