//! What the right-click menu of an album does with the other drives: copying
//! it to one, deleting it from this drive only or from all of them, and
//! forgetting where it is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::gio;
use rangee_core::album_memory::{AlbumAway, Clash, Holder};
use rangee_core::library_db::AlbumTarget;
use rangee_core::tally::Safety;

use crate::albums_away::holder_name;
use crate::message::{Message, post};
use crate::window::folder_name;

/// The other drives, as seen from the active one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// Whether the active drive keeps all the albums.
    pub whole: bool,
    /// The connected drives that are other copies of its library.
    pub copies: Vec<PathBuf>,
    /// How many albums of its library are known, on whatever drive.
    pub albums: usize,
    /// The other drives that hold each album of the active one, by its name
    /// there.
    pub elsewhere: HashMap<String, Vec<Holder>>,
    /// The albums that are not the same and have one name; `None` until they
    /// were looked for.
    pub clashes: Option<Vec<Clash>>,
}

/// Why something was not done to an album, in the language of the user when
/// it is the name of another one, or its drive is locked.
pub fn refusal(error: &rangee_core::Error) -> String {
    if let rangee_core::Error::DriveLocked(drive) = error {
        return locked_told(drive);
    }
    let rangee_core::Error::AlbumNamedElsewhere { name, drive } = error else {
        return error.to_string();
    };
    tr("“{album}” is already the name of another album, on the drive “{drive}”. Two albums cannot have the same name: choose another one, or rename the other album first.")
        .replace("{drive}", &folder_name(drive))
        .replace("{album}", name)
}

/// Why nothing was changed on a locked drive, and how to unlock it.
pub fn locked_told(drive: &Path) -> String {
    tr("The drive “{}” is locked: nothing on it can be changed. To unlock it, untick “Locked” in the More menu of its card, on the home page.")
        .replace("{}", &folder_name(drive))
}

/// What is told of two albums that have one name. `active` is what the drive
/// in use is called.
pub fn clash_told(clash: &Clash, active: &str) -> String {
    let [first, second] = clash.drives.each_ref().map(|drive| {
        let drive = drive.as_deref();
        drive.map_or_else(|| active.to_string(), folder_name)
    });
    tr("The drives “{first}” and “{second}” each have an album of this name, with other photos. Rename one of the two, so that you know which is which.")
        .replace("{first}", &first)
        .replace("{second}", &second)
}

impl Reach {
    /// The drive the photos of an album are read again on before they leave
    /// the active one, or why the album cannot leave it alone.
    fn kept_on(&self, album: &str) -> Result<PathBuf, String> {
        if self.whole {
            return Err(tr(
                "This drive only: not possible, because this drive keeps all the albums. You can change that in the settings, under General.",
            ));
        }
        let holders = self.elsewhere.get(album).map(Vec::as_slice);
        let there = self.reached_among(holders.unwrap_or_default());
        there.map(|holder| holder.root.clone()).ok_or_else(|| {
            tr(
                "This drive only: not possible now. First plug in another drive that holds this album.",
            )
        })
    }

    /// The first of these that is a connected copy of the library.
    fn reached_among<'a>(&self, holders: &'a [Holder]) -> Option<&'a Holder> {
        let mut connected = holders.iter().filter(|holder| holder.connected);
        connected.find(|holder| self.copies.contains(&holder.root))
    }
}

/// Those that can be forgotten: a connected drive is read again and again.
fn unplugged(holders: &[Holder]) -> Vec<Holder> {
    let away = holders.iter().filter(|holder| !holder.connected);
    away.cloned().collect()
}

fn add(
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    name: &str,
    message: Option<Message>,
) {
    let action = gio::SimpleAction::new(name, None);
    action.set_enabled(message.is_some());
    let (sender, message) = (sender.clone(), std::cell::RefCell::new(message));
    // The menu is filled again each time it opens.
    action.connect_activate(move |_, _| {
        if let Some(message) = message.take() {
            post(&sender, message);
        }
    });
    actions.add_action(&action);
}

/// Fills the menu of the drives an album of the active one can be copied to.
pub fn offer_drives(
    menu: &gio::Menu,
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    reach: &Reach,
    album: &str,
) {
    menu.remove_all();
    for (index, root) in reach.copies.iter().enumerate() {
        let name = format!("copy-to-{index}");
        let copy = Message::CopyAlbumWith {
            drive: root.clone(),
            album: album.to_string(),
        };
        add(actions, sender, &name, Some(copy));
        menu.append(Some(&folder_name(root)), Some(&format!("album.{name}")));
    }
    if menu.n_items() == 0 {
        add(actions, sender, "copy-to-none", None);
        menu.append(
            Some(&tr("No other copy of this library is connected")),
            Some("album.copy-to-none"),
        );
    }
}

/// Has the menu of an album of the active drive forget its other places.
pub fn offer_to_forget(
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    reach: &Reach,
    album: &str,
) {
    let holders = reach.elsewhere.get(album).map(Vec::as_slice);
    let away = unplugged(holders.unwrap_or_default());
    let message = (!away.is_empty()).then(|| Message::ForgetAlbum {
        album: album.to_string(),
        holders: away,
        leaves: false,
    });
    add(actions, sender, "forget", message);
}

/// The menu of an album the active drive does not hold.
pub fn menu_of_away(
    actions: &gio::SimpleActionGroup,
    sender: &Sender<Message>,
    reach: &Reach,
    away: &AlbumAway,
) -> gio::Menu {
    let copy = reach
        .reached_among(&away.holders)
        .map(|holder| Message::CopyAlbumWith {
            drive: holder.root.clone(),
            album: holder.album.clone(),
        });
    add(actions, sender, "copy-here", copy);
    let holders = unplugged(&away.holders);
    let leaves = holders.len() == away.holders.len();
    let forget = (!holders.is_empty()).then(|| Message::ForgetAlbum {
        album: away.album.name.clone(),
        holders,
        leaves,
    });
    add(actions, sender, "forget", forget);
    let menu = gio::Menu::new();
    menu.append(Some(&tr("Copy to this drive")), Some("album.copy-here"));
    let forget = match leaves {
        true => tr("Forget this album…"),
        false => forget_places(),
    };
    menu.append(Some(&forget), Some("album.forget"));
    menu
}

/// What forgetting is called when the album stays in the list.
pub fn forget_places() -> String {
    tr("Forget the unplugged drives that hold it…")
}

/// Asks before an album is forgotten on these drives; `leaves` when it is
/// then no longer listed.
pub fn ask_to_forget(
    parent: &impl IsA<gtk::Widget>,
    sender: &Sender<Message>,
    album: &str,
    holders: Vec<Holder>,
    leaves: bool,
) {
    let heading = match leaves {
        true => tr("Forget the album “{}”?"),
        false => tr("Forget the unplugged drives that hold “{}”?"),
    }
    .replace("{}", album);
    let dialog = adw::AlertDialog::new(Some(&heading), Some(&forgetting_told(&holders, leaves)));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("forget", &tr("Forget"));
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    dialog.connect_response(Some("forget"), move |_, _| {
        post(&sender, Message::ForgetAgreed(holders.clone()));
    });
    dialog.present(Some(parent));
}

fn forgetting_told(holders: &[Holder], leaves: bool) -> String {
    let mut lines = vec![tr("No photo is deleted.")];
    if leaves {
        lines.push(tr("The album leaves the list of the albums."));
    }
    lines.push(tr(
        "rangée no longer counts the copies on these drives, until they are plugged in again:",
    ));
    let names = holders
        .iter()
        .map(|holder| format!("• {}", holder_name(holder)));
    lines.extend(names);
    lines.join("\n")
}

/// Asks whether an album of `photos` photos leaves its drive only, or all of
/// them. The other drives that hold it are known for those of the first drive
/// only: there is no `reach` for an album of another open one.
pub fn ask_to_delete(
    parent: &impl IsA<gtk::Widget>,
    sender: &Sender<Message>,
    album: AlbumTarget,
    photos: u64,
    reach: Option<&Reach>,
    safety: Option<Safety>,
) {
    let name = album.name().unwrap_or_default().to_string();
    let kept_on = reach.map_or_else(|| Err(work_on_it_first()), |reach| reach.kept_on(&name));
    let copies = reach.map_or(&[][..], |reach| &reach.copies);
    let dialog = adw::AlertDialog::new(
        Some(&format!("{} “{name}”?", tr("Delete the album"))),
        Some(&deleting_told(photos, copies, &kept_on, safety)),
    );
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("here", &tr("Delete from this drive only"));
    dialog.add_response("everywhere", &tr("Delete from everywhere"));
    dialog.set_response_enabled("here", kept_on.is_ok());
    for deleting in ["here", "everywhere"] {
        dialog.set_response_appearance(deleting, adw::ResponseAppearance::Destructive);
    }
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    dialog.connect_response(None, move |_, response| match (response, &kept_on) {
        ("here", Ok(drive)) => post(
            &sender,
            Message::DeleteAlbumHere {
                drive: drive.clone(),
                album: name.clone(),
            },
        ),
        ("everywhere", _) => post(&sender, Message::AlbumDeletionConfirmed(album.clone())),
        _ => {}
    });
    dialog.present(Some(parent));
}

/// Why an album cannot leave alone an open drive that is not the first one.
fn work_on_it_first() -> String {
    tr(
        "This drive only: not possible now. First press “Work on it” on the card of this drive, on the home page.",
    )
}

/// How many photos are concerned, then a paragraph for each choice.
fn deleting_told(
    photos: u64,
    copies: &[PathBuf],
    kept_on: &Result<PathBuf, String>,
    safety: Option<Safety>,
) -> String {
    let mut told =
        vec![ngettext("{} photo", "{} photos", photos as u32).replace("{}", &photos.to_string())];
    if photos > 0 && safety.is_some_and(|safety| safety.copies < 2) {
        told.push(tr(
            "Warning: as far as rangée knows, all or some of these photos are on this disk only.",
        ));
    }
    told.push(match kept_on {
        Ok(drive) => tr(
            "This drive only: the album stays on “{}”. rangée syncs both drives, checks the photos there, then deletes them here for good.",
        )
        .replace("{}", &folder_name(drive)),
        Err(why) => why.clone(),
    });
    let copies: Vec<String> = (copies.iter())
        .map(|root| format!("“{}”", folder_name(root)))
        .collect();
    let mut everywhere = vec![match copies.is_empty() {
        true => tr("Everywhere: the album goes to the trash of this drive."),
        false => tr("Everywhere: the album goes to the trash of this drive and of {}.")
            .replace("{}", &copies.join(", ")),
    }];
    everywhere.push(tr(
        "It can then only be taken back by hand, from the hidden folder .rangee/trash.",
    ));
    everywhere.push(tr(
        "Unplugged drives follow at their next sync. Online backups keep it.",
    ));
    told.push(everywhere.join(" "));
    told.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::album_memory::AlbumSeen;
    use rangee_core::disk::DiskKind;
    use rangee_core::library_db::Stars;

    fn reach(whole: bool, copies: &[&str]) -> Reach {
        Reach {
            whole,
            copies: copies.iter().map(PathBuf::from).collect(),
            ..Reach::default()
        }
    }

    fn away(holders: &[(&str, bool)]) -> AlbumAway {
        let holders = holders.iter().map(|(root, connected)| Holder {
            copy: root.to_string(),
            album: "Rome".to_string(),
            connected: *connected,
            root: root.into(),
            kind: DiskKind::External,
            read_at: 1,
        });
        AlbumAway {
            album: AlbumSeen {
                name: "Rome".to_string(),
                folder: "2026/2026-08 Rome".to_string(),
                bytes: 1,
                given: Stars::default(),
                photos: vec![],
                pictures: vec![],
                shares: vec![],
            },
            holders: holders.collect(),
            online: vec![],
            safety: None,
        }
    }

    #[test]
    fn a_name_that_two_albums_have_is_told_with_their_drives() {
        let taken = rangee_core::Error::AlbumNamedElsewhere {
            name: "Rome {drive}".to_string(),
            drive: "/media/Photos 1979".into(),
        };
        assert_eq!(
            refusal(&taken),
            "“Rome {drive}” is already the name of another album, on the drive “Photos 1979”. Two albums cannot have the same name: choose another one, or rename the other album first."
        );
        let clash = |first: Option<&str>| Clash {
            name: "Rome".to_string(),
            drives: [first.map(PathBuf::from), Some("/media/Old".into())],
        };
        let told = clash_told(&clash(None), "Photos");
        assert!(
            told.starts_with("The drives “Photos” and “Old” each"),
            "{told}"
        );
        let told = clash_told(&clash(Some("/media/New")), "Photos");
        assert!(
            told.starts_with("The drives “New” and “Old” each"),
            "{told}"
        );
    }

    #[test]
    fn an_album_leaves_a_drive_alone_only_when_a_connected_copy_holds_it() {
        let kept_on = |whole, holders: &[(&str, bool)]| {
            let mut reach = reach(whole, &["/a", "/b"]);
            let holders = away(holders).holders;
            reach.elsewhere.insert("Rome".to_string(), holders);
            reach.kept_on("Rome").ok()
        };
        assert_eq!(kept_on(false, &[("/b", true)]), Some("/b".into()));
        assert_eq!(kept_on(false, &[]), None);
        assert_eq!(kept_on(false, &[("/a", false)]), None);
        // The drive of another library.
        assert_eq!(kept_on(false, &[("/other", true)]), None);
        assert_eq!(kept_on(true, &[("/b", true)]), None);
    }

    #[test]
    fn an_album_comes_from_a_connected_copy_of_this_library_only() {
        let reach = reach(true, &["/a"]);
        let source = |holders| {
            let holders = away(holders).holders;
            let source = reach.reached_among(&holders);
            source.map(|holder| holder.root.clone())
        };
        assert_eq!(source(&[("/other", true), ("/a", true)]), Some("/a".into()));
        assert_eq!(source(&[("/a", false)]), None);
        assert_eq!(source(&[("/other", true)]), None);
    }

    #[test]
    fn only_unplugged_drives_are_forgotten() {
        let holders = away(&[("/a", true), ("/b", false)]).holders;
        let forgotten = unplugged(&holders);
        assert_eq!(forgotten, holders[1..]);
    }

    #[test]
    fn deleting_what_is_on_one_disk_only_is_told() {
        let told = |copies| {
            let safety = Safety {
                copies,
                kinds: 1,
                elsewhere: false,
            };
            let reach = reach(true, &[]);
            deleting_told(3, &reach.copies, &reach.kept_on("Rome"), Some(safety))
        };
        assert!(told(1).contains("on this disk only"));
        assert!(!told(2).contains("on this disk only"));
    }
}
