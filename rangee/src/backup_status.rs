//! How a backup stands, of an album or of all that goes to a storage, and
//! the icon that shows it.

use std::cell::RefCell;
use std::collections::HashMap;

use gettextrs::{gettext as tr, ngettext};
use gtk::glib::format_size;
use gtk::prelude::*;

use crate::cost;
use crate::online_backup::sends_told;
use crate::settings::{Storage, Unfinished, WhyUnfinished};
use crate::window::block_spinner;

const ICON_SIZE: i32 = 16;

pub const STYLE: &str = "
.backup-done { color: @success_color; }
.backup-pending { color: @blue_3; }
.backup-kind { font-size: 0.85em; padding: 1px 8px; border-radius: 6px; background-color: alpha(currentColor, 0.1); }
.backup-interrupted { color: @warning_color; }
.backup-failed { color: @error_color; }
";

/// A backup that runs: to which storage, and of which album when it is of
/// one only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub storage: u32,
    pub album: Option<String>,
}

/// What is known of the backups while the app runs.
#[derive(Default)]
pub struct Underway {
    /// One at a time.
    pub running: RefCell<Option<Running>>,
    /// How many photos of the active drive each storage lacks, by its
    /// number, as last counted.
    pub to_send: RefCell<HashMap<u32, usize>>,
    /// How many bytes are paid for on each storage, once all that is to go
    /// there is sent.
    pub weights: RefCell<HashMap<u32, u64>>,
    /// How many albums of the active drive each storage holds something of.
    pub albums_there: RefCell<HashMap<u32, usize>>,
}

impl Underway {
    /// What a storage costs in a month, in euros, if its price is known and
    /// something is to be there.
    pub fn cost(&self, storage: &Storage) -> Option<f64> {
        let weight = self.weights.borrow().get(&storage.id).copied()?;
        cost::a_month(storage, weight).filter(|_| weight > 0)
    }

    /// Which albums a storage is for. Nothing is chosen for one that another
    /// container fills: it tells those that arrived.
    pub fn albums_told(&self, storage: &Storage) -> String {
        if storage.receives {
            return sends_told(&storage.sends);
        }
        let there = self.albums_there.borrow().get(&storage.id).copied();
        match there.unwrap_or(0) {
            0 => tr("No album yet"),
            count => {
                ngettext("{} album", "{} albums", count as u32).replace("{}", &count.to_string())
            }
        }
    }

    /// The same in words, with the room it takes.
    pub fn cost_told(&self, storage: &Storage) -> Option<String> {
        let weight = self.weights.borrow().get(&storage.id).copied()?;
        let cost = self.cost(storage)?;
        Some(format!("{} — {}", format_size(weight), cost::told(cost)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Nothing is there, nor is to be.
    Nothing,
    /// No longer sent, but some of it is still there.
    LeftThere,
    Pending,
    Ongoing,
    Interrupted,
    Failed,
    Done,
}

impl Standing {
    pub fn told(self) -> String {
        match self {
            Standing::Nothing => tr("Not backed up"),
            Standing::LeftThere => tr("No longer backed up, but still online"),
            Standing::Pending => tr("Waiting for the next backup"),
            Standing::Ongoing => tr("Being sent…"),
            Standing::Interrupted => tr("Interrupted: the next backup goes on from there"),
            Standing::Failed => tr("Failed: see the Log"),
            Standing::Done => tr("Backed up"),
        }
    }

    fn icon(self) -> (&'static str, &'static str) {
        match self {
            Standing::Nothing => ("rangee-backup-none-symbolic", "dim-label"),
            Standing::LeftThere => ("rangee-backup-left-symbolic", "dim-label"),
            Standing::Pending | Standing::Ongoing => {
                ("rangee-backup-pending-symbolic", "backup-pending")
            }
            Standing::Interrupted => ("rangee-backup-interrupted-symbolic", "backup-interrupted"),
            Standing::Failed => ("rangee-backup-failed-symbolic", "backup-failed"),
            Standing::Done => ("rangee-backup-done-symbolic", "backup-done"),
        }
    }

    /// The icon that shows it, and says `told` under the pointer.
    pub fn picture(self, told: &str) -> gtk::Widget {
        let picture: gtk::Widget = if self == Standing::Ongoing {
            block_spinner(ICON_SIZE).upcast()
        } else {
            let (name, class) = self.icon();
            let picture = gtk::Image::from_icon_name(name);
            picture.set_pixel_size(ICON_SIZE);
            picture.add_css_class(class);
            picture.upcast()
        };
        picture.set_valign(gtk::Align::Center);
        picture.set_tooltip_text(Some(told));
        picture
    }
}

fn why(unfinished: &Unfinished) -> Standing {
    match unfinished.why {
        WhyUnfinished::Interrupted => Standing::Interrupted,
        WhyUnfinished::Failed => Standing::Failed,
    }
}

/// How the backup of an album stands on a storage that holds `there` of its
/// `photos`.
pub fn of_album(
    storage: &Storage,
    running: Option<&Running>,
    album: Option<&str>,
    photos: usize,
    there: usize,
) -> Standing {
    // Whether a backup of one album, or of all, is of this one.
    let concerns = |one: &Option<String>| one.is_none() || one.as_deref() == album;
    if there >= photos {
        Standing::Done
    } else if !storage.sends.wants(album) {
        if there == 0 {
            Standing::Nothing
        } else {
            Standing::LeftThere
        }
    } else if running.is_some_and(|run| run.storage == storage.id && concerns(&run.album)) {
        Standing::Ongoing
    } else {
        match &storage.unfinished {
            Some(unfinished) if concerns(&unfinished.album) => why(unfinished),
            _ => Standing::Pending,
        }
    }
}

/// How the backup of all that goes to a storage stands.
pub fn of_storage(storage: &Storage, underway: &Underway) -> Standing {
    let running = underway.running.borrow();
    if !storage.is_ready() {
        return Standing::Nothing;
    }
    if running
        .as_ref()
        .is_some_and(|run| run.storage == storage.id)
    {
        return Standing::Ongoing;
    }
    let to_send = if storage.receives {
        if let Some(unfinished) = &storage.unfinished {
            return why(unfinished);
        }
        underway.to_send.borrow().get(&storage.id).copied()
    } else {
        storage.lacking
    };
    match to_send {
        Some(0) if !storage.receives || storage.sends.sends_any() => Standing::Done,
        Some(0) | None => Standing::Nothing,
        Some(_) => Standing::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;
    use rangee_core::backup::Albums;

    fn storage() -> Storage {
        Storage {
            id: 1,
            account: Account {
                address: "https://s3.example".to_string(),
                bucket: "photos".to_string(),
                secret_saved: true,
                ..Account::default()
            },
            passphrase_saved: true,
            receives: true,
            sends: Albums::only("Lunch"),
            ..Storage::default()
        }
    }

    fn unfinished(why: WhyUnfinished, album: Option<&str>) -> Option<Unfinished> {
        Some(Unfinished {
            why,
            album: album.map(str::to_string),
        })
    }

    #[test]
    fn an_album_shows_how_its_backup_stands() {
        let mut storage = storage();
        let lunch = |storage: &Storage, running: Option<&Running>, there| {
            of_album(storage, running, Some("Lunch"), 3, there)
        };
        assert_eq!(lunch(&storage, None, 1), Standing::Pending);
        assert_eq!(lunch(&storage, None, 3), Standing::Done);
        let shoot = |there| of_album(&storage, None, Some("Shoot"), 3, there);
        assert_eq!(shoot(0), Standing::Nothing);
        assert_eq!(shoot(2), Standing::LeftThere);

        let mut run = Running {
            storage: 1,
            album: None,
        };
        assert_eq!(lunch(&storage, Some(&run), 1), Standing::Ongoing);
        run.album = Some("Shoot".to_string());
        assert_eq!(lunch(&storage, Some(&run), 1), Standing::Pending);
        run = Running {
            storage: 2,
            album: None,
        };
        assert_eq!(lunch(&storage, Some(&run), 1), Standing::Pending);

        storage.unfinished = unfinished(WhyUnfinished::Failed, None);
        assert_eq!(lunch(&storage, None, 1), Standing::Failed);
        // What arrived is there, whatever failed beside it.
        assert_eq!(lunch(&storage, None, 3), Standing::Done);
        storage.unfinished = unfinished(WhyUnfinished::Interrupted, Some("Lunch"));
        assert_eq!(lunch(&storage, None, 1), Standing::Interrupted);
        storage.unfinished = unfinished(WhyUnfinished::Interrupted, Some("Shoot"));
        assert_eq!(lunch(&storage, None, 1), Standing::Pending);
    }

    #[test]
    fn a_storage_shows_how_its_backup_stands() {
        let mut storage = storage();
        let underway = Underway::default();
        assert_eq!(
            of_storage(&Storage::default(), &underway),
            Standing::Nothing
        );
        assert_eq!(of_storage(&storage, &underway), Standing::Nothing);
        underway.to_send.borrow_mut().insert(1, 4);
        assert_eq!(of_storage(&storage, &underway), Standing::Pending);
        storage.unfinished = unfinished(WhyUnfinished::Interrupted, None);
        assert_eq!(of_storage(&storage, &underway), Standing::Interrupted);
        underway.running.replace(Some(Running {
            storage: 1,
            album: None,
        }));
        assert_eq!(of_storage(&storage, &underway), Standing::Ongoing);
        underway.running.replace(None);
        storage.unfinished = None;
        underway.to_send.borrow_mut().insert(1, 0);
        assert_eq!(of_storage(&storage, &underway), Standing::Done);
        // Nothing lacks because nothing was chosen: that is no backup.
        storage.sends = Albums::default();
        assert_eq!(of_storage(&storage, &underway), Standing::Nothing);
        // One that another fills goes by what was last seen there.
        storage.receives = false;
        assert_eq!(of_storage(&storage, &underway), Standing::Nothing);
        storage.lacking = Some(0);
        assert_eq!(of_storage(&storage, &underway), Standing::Done);
    }

    #[test]
    fn a_storage_another_fills_tells_the_albums_that_arrived() {
        let underway = Underway::default();
        let mut storage = Storage {
            id: 2,
            receives: true,
            ..Storage::default()
        };
        underway.albums_there.borrow_mut().insert(2, 1);
        assert_eq!(underway.albums_told(&storage), "No album yet");
        storage.receives = false;
        assert_eq!(underway.albums_told(&storage), "1 album");
        underway.albums_there.borrow_mut().clear();
        assert_eq!(underway.albums_told(&storage), "No album yet");
    }
}
