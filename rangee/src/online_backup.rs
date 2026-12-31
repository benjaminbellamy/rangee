//! What is shown of the encrypted backup online: how to set it up, in the
//! settings, and what to do when the storage refuses.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::Error;
use rangee_core::backup::{Albums, StorageClass, random_passphrase};

use crate::accounts::{self, Kind};
use crate::backup_blocks::{self, Action, Told, about_encrypted, not_used};
use crate::backup_status::{self, Standing, Underway};
use crate::cost;
use crate::message::{Message, post};
use crate::place::Place;
use crate::setting_pages;
use crate::settings::{Settings, Storage};
use crate::shared_places;
use crate::takeaway::{Source, Takeaway};
use crate::tasks;
use crate::window::tell_why;

/// How OVH explains what the steps below say shortly.
pub const GUIDE: &str = "https://docs.ovhcloud.com/en/guides/storage-and-backup/object-storage/s3-getting-started-with-object-storage";
/// Fewer characters than this can be guessed by trying them all.
const SHORTEST_PASSPHRASE: usize = 12;
/// Shown in place of what the keyring keeps.
pub const DOTS: &str = "••••••••";
pub const FIELD_WIDTH: i32 = 34;

/// How a storage is called: as its account.
pub fn called(storage: &Storage) -> String {
    storage.account.called()
}

/// Whether the backups go to a storage.
fn stands(storage: &Storage) -> String {
    if let Some(lacking) = storage.account.lacks() {
        format!("{} {lacking}", tr("This storage is not ready."))
    } else if !storage.passphrase_saved {
        tr("This storage is not ready. Choose its passphrase below.")
    } else if storage.receives {
        tr("The backups go to this storage.")
    } else {
        tr("The backups do NOT go to this storage.")
    }
}

/// What a storage of the list lacks to be backed up to, or how it stands.
fn state_of(storage: &Storage, standing: Standing) -> String {
    if let Some(lacking) = storage.account.lacks() {
        lacking
    } else if !storage.passphrase_saved {
        tr("Its passphrase is lacking")
    } else if let Standing::Ongoing | Standing::Interrupted | Standing::Failed = standing {
        standing.told()
    } else if let Some(lacking) = storage.lacking {
        Checked::AllBut(lacking).told()
    } else {
        match standing {
            Standing::Done => tr("Up to date"),
            _ if storage.last_backup.is_none() => tr("Ready, nothing sent yet"),
            _ => standing.told(),
        }
    }
}

/// When a storage was last backed up to.
fn last_backup(storage: &Storage) -> Option<String> {
    let (_, when) = storage.last_backup.as_ref()?;
    Some(format!(
        "{} {}",
        tr("Last backup:"),
        crate::window::when_told(when)?
    ))
}

/// What is wrong with two passphrases typed, if anything.
fn wrong_with(first: &str, second: &str) -> Option<String> {
    if first.chars().count() < SHORTEST_PASSPHRASE {
        Some(tr("Too short: type at least 12 characters."))
    } else if first != second {
        Some(tr("The two are not the same yet."))
    } else {
        None
    }
}

/// What was found in a storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// Its key, and no backup yet.
    Nothing,
    /// All the photos to send but this many.
    AllBut(usize),
    /// No album is to be backed up: there is nothing to look for.
    NoAlbum,
    /// Why it could not be looked at.
    Failed(String),
}

impl Checked {
    pub fn told(&self) -> String {
        match self {
            Checked::Nothing => tr("This storage works. No photo is there yet."),
            Checked::AllBut(0) => tr("All the photos to back up are there."),
            Checked::AllBut(count) => not_there(*count),
            Checked::NoAlbum => {
                tr("No album is to be backed up yet: there is nothing to look for.")
            }
            Checked::Failed(why) => why.clone(),
        }
    }
}

/// How many of the photos to send a storage does not hold.
fn not_there(count: usize) -> String {
    ngettext(
        "{} photo is not there yet",
        "{} photos are not there yet",
        count as u32,
    )
    .replace("{}", &count.to_string())
}

/// What is told of a container no backup was begun in.
pub fn empty(kind: Kind) -> String {
    if kind.way().is_some() {
        return tr(
            "This folder of the server holds no backup. Type a passphrase in the settings to begin one.",
        );
    }
    tr(
        "This container holds no backup. If another container is to fill it by replication, turn that on at OVH, and ask OVH there to replicate the existing objects. Otherwise type a passphrase in the settings to begin one.",
    )
}

/// What a kind of storage is called, by OVH and by others.
fn class_name(class: StorageClass) -> &'static str {
    match class {
        StorageClass::Standard => "Standard",
        StorageClass::InfrequentAccess => "Infrequent Access",
        StorageClass::ActiveArchive => "Active Archive",
    }
}

/// Which albums go to a storage.
pub fn sends_told(sends: &Albums) -> String {
    let apart = sends
        .said
        .values()
        .filter(|send| **send != sends.by_default);
    let count = apart.count();
    match (sends.by_default, count) {
        (true, 0) => tr("All the albums, and those to come"),
        (true, _) => ngettext(
            "All the albums but {}",
            "All the albums but {}",
            count as u32,
        ),
        (false, 0) => tr("No album yet"),
        (false, _) => ngettext("{} album", "{} albums", count as u32),
    }
    .replace("{}", &count.to_string())
}

/// Why a backup on a server is slow.
pub fn read_back() -> String {
    tr(
        "A server does not check what it receives. So rangée reads each file back after sending it: this is slower than an S3 storage.",
    )
}

/// How to have OVH keep a second copy of a container.
pub fn replication() -> String {
    tr(
        "OVH can copy your container to another region by itself, which it calls replication. Once it is on, press “Duplicate”, under More in the block of this backup, then give the endpoint and the name of that other container: everything else is the same. Should the first one fail, untick it in the list and tick the other.",
    )
}

/// What a trouble with the backup means, and what to do about it.
pub fn trouble(error: &Error) -> String {
    let Error::Storage { code, .. } = error else {
        return match error {
            Error::Unreachable(why) => format!(
                "{} ({why})",
                tr(
                    "The storage does not answer. Check its endpoint, and your Internet connection."
                )
            ),
            Error::WrongPassphrase => tr(
                "This storage already holds a backup, made with another passphrase. Type that one.",
            ),
            Error::OtherBackup => tr(
                "This storage holds the backup of another library. Use another container, or another folder, for this one.",
            ),
            _ => error.to_string(),
        };
    };
    match code.as_str() {
        "InvalidAccessKeyId" => tr("The storage does not know this access key. Copy it again."),
        "SignatureDoesNotMatch" => tr("The secret key is not the right one. Copy it again."),
        "NoSuchBucket" => tr(
            "There is no container of this name at this endpoint. Check the name and the endpoint.",
        ),
        "AccessDenied" | "403" => tr(
            "These keys may not use this container. At OVH, let their user read and write in it.",
        ),
        "InvalidStorageClass" => tr(
            "This region does not offer the kind of storage you chose. Choose another one in the settings, under Backup.",
        ),
        "RequestTimeTooSkewed" => {
            tr("The clock of your computer is wrong. Set it right, then try again.")
        }
        "PermanentRedirect" | "AuthorizationHeaderMalformed" | "301" | "307" => {
            tr("This container is in another region. Copy its endpoint again.")
        }
        _ => error.to_string(),
    }
}

/// The field for the folder of a server.
pub fn folder_field() -> gtk::Entry {
    let folder = gtk::Entry::new();
    folder.set_width_chars(FIELD_WIDTH);
    folder.set_valign(gtk::Align::Center);
    folder.set_tooltip_text(Some(&tr(
        "Keeps the backup apart from your website and your other files. Best is a folder that no website shows. rangée makes it if it is not there",
    )));
    folder
}

/// The fields and buttons of the settings.
pub struct Setup {
    /// The storages, those the backups go to being ticked.
    pub list: gtk::Box,
    /// What the page of a storage is about.
    pub title: gtk::Label,
    /// Whether the backups go to that storage.
    pub stands: gtk::Label,
    pub about_forget: gtk::Label,
    sender: Sender<Message>,
    edited: Rc<Cell<Option<u32>>>,
    underway: Rc<Underway>,
    /// Set while the fields are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
    pub account: accounts::Shown,
    /// Hold what is asked of a server, what is asked of S3, and what is told
    /// of it.
    pub fields_of_server: gtk::Box,
    pub fields_of_s3: gtk::Box,
    pub told_of_ovh: gtk::Box,
    pub folder: gtk::Entry,
    /// What is left on the server.
    pub room: gtk::Label,
    /// What came of looking at what is in a storage, by its number.
    checked: RefCell<BTreeMap<u32, String>>,
    /// The passphrase, typed twice.
    pub passphrase: Rc<PassphraseFields>,
    pub by_default: gtk::Switch,
    pub choose: gtk::Button,
    /// Which albums are chosen.
    pub chosen: gtk::Label,
    pub class: gtk::DropDown,
    pub price: gtk::Entry,
    /// What all the storages cost together.
    pub total: gtk::Label,
    pub forget: gtk::Button,
    /// What the storage answered about the passphrase.
    pub said_of_passphrase: gtk::Label,
    save_passphrase: gtk::Button,
}

pub fn note() -> gtk::Label {
    let note = gtk::Label::new(None);
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_max_width_chars(80);
    note.set_visible(false);
    note
}

pub fn say(note: &gtk::Label, said: &str) {
    note.set_text(said);
    note.set_visible(!said.is_empty());
}

pub fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 6)
}

/// A field for a secret, under the words that say which.
pub fn secret_field(of: &gtk::Box, name: &str, tooltip: &str) -> gtk::PasswordEntry {
    let label = gtk::Label::new(Some(name));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label.add_css_class("dim-label");
    let field = gtk::PasswordEntry::new();
    field.set_width_chars(FIELD_WIDTH);
    field.set_show_peek_icon(true);
    field.set_tooltip_text(Some(tooltip));
    tell_why(&label, &field);
    of.append(&label);
    of.append(&field);
    field
}

pub fn button(label: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_tooltip_text(Some(tooltip));
    button.set_halign(gtk::Align::Start);
    button.set_valign(gtk::Align::Center);
    button
}

/// The passphrase, typed twice or drawn at random.
pub struct PassphraseFields {
    pub root: gtk::Box,
    pub first: gtk::PasswordEntry,
    second: gtk::PasswordEntry,
    drawn: gtk::Label,
    buttons: gtk::Box,
    takeaway: Rc<Takeaway>,
    /// The storage whose passphrase is in the keyring: it shows as dots.
    kept: Rc<Cell<Option<u32>>>,
}

/// The passphrase there is to take away: the one typed, else the one drawn,
/// else the one kept.
fn to_take_away(first: &str, second: &str, drawn: &str, kept: Option<u32>) -> Option<Source> {
    if !first.is_empty() || !second.is_empty() {
        let right = wrong_with(first, second).is_none();
        return right.then(|| Source::Shown(first.to_string()));
    }
    match drawn.is_empty() {
        true => kept.map(Source::Kept),
        false => Some(Source::Shown(drawn.to_string())),
    }
}

impl PassphraseFields {
    pub fn new() -> PassphraseFields {
        let takeaway = Takeaway::new();
        let kept = Rc::new(Cell::new(None));
        let drawn = note();
        let root = column();
        let first = secret_field(
            &root,
            &tr("Passphrase"),
            &tr(
                "Locks your photos before they leave your computer: neither the company nor a thief can look at them. At least 12 characters; four words that do not go together are a good one",
            ),
        );
        let second = secret_field(
            &root,
            &tr("The same again"),
            &tr(
                "You do not see what you type, and with a wrong letter nobody could ever open the backup",
            ),
        );
        let hint = note();
        hint.add_css_class("dim-label");
        for field in [&first, &second] {
            field.set_property("activates-default", true);
            let (first, second) = (first.clone(), second.clone());
            let hint = hint.clone();
            let (takeaway, drawn, kept) = (takeaway.clone(), drawn.clone(), kept.clone());
            field.connect_changed(move |_| {
                let wrong = wrong_with(&first.text(), &second.text());
                let empty = first.text().is_empty() && second.text().is_empty();
                say(&hint, &wrong.filter(|_| !empty).unwrap_or_default());
                let typed = (first.text(), second.text());
                takeaway.offer(to_take_away(&typed.0, &typed.1, &drawn.text(), kept.get()));
            });
        }
        // Drawn words are shown: they are to be written on paper.
        drawn.add_css_class("heading");
        drawn.set_selectable(true);
        drawn.set_max_width_chars(FIELD_WIDTH);
        let generate = button(
            &tr("Generate"),
            &tr(
                "Draw six English words at random, and show them so that you can write them on paper",
            ),
        );
        let fields = (first.clone(), second.clone(), drawn.clone(), hint.clone());
        generate.connect_clicked(move |_| {
            let (first, second, drawn, hint) = &fields;
            match random_passphrase() {
                Ok(words) => {
                    first.set_text(&words);
                    second.set_text(&words);
                    say(drawn, &words);
                }
                Err(error) => say(hint, &error.to_string()),
            }
        });
        root.append(&drawn);
        root.append(&takeaway.root);
        root.append(&hint);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&generate);
        root.append(&buttons);
        PassphraseFields {
            root,
            first,
            second,
            drawn,
            buttons,
            takeaway,
            kept,
        }
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        for field in [&self.first, &self.second] {
            let changed = changed.clone();
            field.connect_changed(move |_| changed());
        }
    }

    /// What is wrong with what is typed, if anything.
    pub fn wrong(&self) -> Option<String> {
        wrong_with(&self.first.text(), &self.second.text())
    }

    /// Says which storage the passphrase is for, and whether the keyring has
    /// the one of the storage of number `kept`.
    pub fn is_for(&self, storage: &str, kept: Option<u32>) {
        self.takeaway.is_for(storage);
        if self.kept.replace(kept) != kept {
            self.offer();
        }
    }

    fn offer(&self) {
        let (first, second) = (self.first.text(), self.second.text());
        let drawn = self.drawn.text();
        let source = to_take_away(&first, &second, &drawn, self.kept.get());
        self.takeaway.offer(source);
    }

    fn clear(&self) {
        self.first.set_text("");
        self.second.set_text("");
        say(&self.drawn, "");
        self.offer();
    }
}

impl Setup {
    pub fn new(sender: &Sender<Message>, settings: &Settings, underway: Rc<Underway>) -> Setup {
        let filling = Rc::new(Cell::new(false));

        let edited = Rc::new(Cell::new(None));
        let passphrase = Rc::new(PassphraseFields::new());
        let save = button("", "");
        save.set_sensitive(false);
        passphrase.buttons.prepend(&save);
        let (allowed, typed) = (save.clone(), Rc::downgrade(&passphrase));
        passphrase.connect_changed(move || {
            allowed.set_sensitive(typed.upgrade().is_some_and(|typed| typed.wrong().is_none()));
        });
        let (typed, chosen) = (Rc::downgrade(&passphrase), sender.clone());
        save.connect_clicked(move |_| {
            if let Some(typed) = typed.upgrade() {
                let words = typed.first.text().to_string();
                post(&chosen, Message::BackupPassphraseTyped(words));
                typed.first.set_text("");
                typed.second.set_text("");
            }
        });
        // Not left on the screen once this page is.
        let left = Rc::downgrade(&passphrase);
        passphrase.root.connect_unmap(move |_| {
            if let Some(left) = left.upgrade() {
                left.clear();
            }
        });

        let by_default = gtk::Switch::new();
        by_default.set_halign(gtk::Align::End);
        by_default.set_valign(gtk::Align::Center);
        by_default.set_tooltip_text(Some(&tr(
            "On so that no new album is ever forgotten. Off to pay only for the albums that matter most: you then choose album by album",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        by_default.connect_active_notify(move |switch| {
            if !being_filled.get() {
                post(&asked, Message::AlbumsByDefault(switch.is_active()));
            }
        });
        let choose = button(
            &tr("See the albums"),
            &tr(
                "For the albums that are not to follow the choice above, such as one not worth paying for",
            ),
        );
        let asked = sender.clone();
        choose.connect_clicked(move |_| post(&asked, Message::Go(Place::Albums)));
        let chosen = gtk::Label::new(None);
        chosen.set_xalign(0.0);
        chosen.set_wrap(true);
        let class = gtk::DropDown::from_strings(&StorageClass::ALL.map(class_name));
        class.set_valign(gtk::Align::Center);
        class.set_tooltip_text(Some(&tr(
            "To pay less each month for a backup you hope never to need. The cheaper kinds charge you when you get photos back",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        class.connect_selected_notify(move |list| {
            if !being_filled.get()
                && let Some(class) = StorageClass::ALL.get(list.selected() as usize)
            {
                post(&asked, Message::StorageClassChosen(*class));
            }
        });

        let folder = folder_field();
        let (asked, being_filled) = (sender.clone(), filling.clone());
        folder.connect_changed(move |entry| {
            if !being_filled.get() {
                let typed = entry.text().trim().to_string();
                post(&asked, Message::StorageFolder(typed));
            }
        });
        let room = note();
        room.set_tooltip_text(Some(&shared_places::space_tooltip()));

        let price = gtk::Entry::new();
        price.set_width_chars(8);
        price.set_max_width_chars(8);
        price.set_valign(gtk::Align::Center);
        price.set_tooltip_text(Some(&tr(
            "So that rangée can tell what your backup costs each month. Leave it empty at OVH: rangée knows its price",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        price.connect_changed(move |entry| {
            let typed = entry.text().trim().to_string();
            if typed.is_empty() || cost::read_price(&typed).is_some() {
                entry.remove_css_class("error");
                if !being_filled.get() {
                    post(&asked, Message::StoragePrice(typed));
                }
            } else {
                entry.add_css_class("error");
            }
        });
        let total = gtk::Label::new(None);
        total.set_xalign(0.0);
        total.set_wrap(true);
        total.set_tooltip_text(Some(&cost::how()));

        let forget = button(
            &tr("Forget"),
            &tr(
                "For a computer you lend or give away: nobody can then open the backup from it. Write the passphrase down first",
            ),
        );
        let asked = sender.clone();
        forget.connect_clicked(move |_| post(&asked, Message::ForgetBackup));

        let about_forget = gtk::Label::new(None);
        about_forget.set_xalign(0.0);
        about_forget.set_wrap(true);

        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");

        let setup = Setup {
            title: setting_pages::title(""),
            stands,
            list: backup_blocks::blocks(),
            about_forget,
            sender: sender.clone(),
            edited,
            underway,
            filling,
            account: accounts::Shown::new(sender),
            fields_of_server: column(),
            fields_of_s3: column(),
            told_of_ovh: column(),
            folder,
            room,
            checked: RefCell::default(),
            passphrase,
            by_default,
            choose,
            chosen,
            class,
            price,
            total,
            forget,
            said_of_passphrase: note(),
            save_passphrase: save,
        };
        setup.show(settings);
        setup
    }

    /// The storage its page is about.
    pub fn edited(&self) -> Option<u32> {
        self.edited.get()
    }

    /// Fills the page with this storage.
    pub fn edit(&self, id: u32, settings: &Settings) {
        let Some(storage) = settings.storage(id) else {
            return;
        };
        self.edited.set(Some(id));
        self.show_room(&storage);
        self.fill(storage);
        self.show(settings);
    }

    /// Asks the server what is left there, and shows it when it says so. The
    /// passphrase and the backups say why it cannot be reached.
    fn show_room(&self, storage: &Storage) {
        say(&self.room, "");
        let (room, edited) = (self.room.downgrade(), self.edited.clone());
        let storage = storage.clone();
        glib::spawn_future_local(async move {
            let id = storage.id;
            let left = gio::spawn_blocking(move || tasks::room_left(&storage)).await;
            if let (Some(room), Ok(Ok(Some(left)))) = (room.upgrade(), left)
                && edited.get() == Some(id)
            {
                say(&room, &shared_places::space_said(left));
            }
        });
    }

    fn fill(&self, storage: Storage) {
        self.filling.set(true);
        let class = StorageClass::ALL
            .iter()
            .position(|class| *class == storage.class);
        self.by_default.set_active(storage.sends.by_default);
        self.price.set_text(&storage.price);
        self.folder.set_text(&storage.folder);
        self.class.set_selected(class.unwrap_or(0) as u32);
        self.passphrase.clear();
        self.filling.set(false);
        self.say_of_passphrase("");
    }

    /// Shows a block for each storage, those the backups go to being ticked.
    fn fill_list(&self, storages: &[Storage]) {
        let checked = self.checked.borrow();
        let blocks = storages.iter().map(|storage| {
            let id = storage.id;
            let standing = backup_status::of_storage(storage, &self.underway);
            let used = storage.receives;
            let is_container = storage.account.kind.way().is_none();
            let mut lines = vec![
                (about_encrypted(), None),
                (sends_told(&storage.sends), None),
            ];
            lines.extend(self.underway.cost_told(storage).map(|cost| (cost, Some(cost::how()))));
            lines.extend(last_backup(storage).map(|when| (when, None)));
            lines.extend(checked.get(&id).map(|said| (said.clone(), None)));
            let told = Told {
                name: called(storage),
                kind: storage.account.kind.name().to_string(),
                ticked: used,
                about_tick: tr("Untick it to stop sending to this account for a while, without losing what you set here"),
                standing: used.then_some(standing),
                stands: match used {
                    true => state_of(storage, standing),
                    false => not_used(),
                },
                lines,
                buttons: vec![
                    Action {
                        icon: "document-send-symbolic",
                        words: tr("Back up now"),
                        tooltip: tr("Send online what the backup does not hold yet, encrypted"),
                        ready: used && storage.is_ready(),
                        message: Box::new(move || Message::BackUp(Some(id))),
                    },
                    Action {
                        icon: "object-select-symbolic",
                        words: tr("Check"),
                        tooltip: tr(
                            "Look at which photos this storage holds, and count them in the 3-2-1 rule",
                        ),
                        ready: storage.is_ready(),
                        message: Box::new(move || Message::CheckStorage { id, again: 0 }),
                    },
                    Action {
                        icon: "document-save-symbolic",
                        words: tr("Restore…"),
                        tooltip: tr("Bring back photos from this storage to an empty folder"),
                        ready: storage.is_ready(),
                        message: Box::new(move || Message::Restore(id)),
                    },
                    Action {
                        icon: "rangee-settings-symbolic",
                        words: tr("Settings"),
                        tooltip: tr(
                            "Open the page of this storage: its passphrase, its albums and its price",
                        ),
                        ready: true,
                        message: Box::new(move || Message::ShowStorage(id)),
                    },
                ],
                more: Vec::from_iter(is_container.then(|| Action {
                        icon: "edit-copy-symbolic",
                        words: tr("Duplicate"),
                        tooltip: tr(
                            "Add a storage that is the same but for its endpoint and its name, which you then type: for a container OVH copies this one to",
                        ),
                        ready: true,
                        message: Box::new(move || Message::DuplicateStorage(id)),
                    })).into_iter().chain([Action {
                        icon: "list-remove-symbolic",
                        words: tr("Remove"),
                        tooltip: tr(
                            "Stop backing up there. What it holds stays online, and its account stays in your list",
                        ),
                        ready: true,
                        message: Box::new(move || Message::RemoveStorage(id)),
                    }])
                    .collect(),
            };
            backup_blocks::block(&self.sender, told, move |receives| {
                Message::ReceiveBackups(id, receives)
            })
        });
        backup_blocks::replace(&self.list, blocks.collect());
    }

    /// Shows the storages and which secrets are kept, never the secrets, and
    /// lets be done what can be.
    pub fn show(&self, settings: &Settings) {
        let storages = settings.storages();
        self.fill_list(&storages);
        let costs: Vec<f64> = storages
            .iter()
            .filter_map(|storage| self.underway.cost(storage))
            .collect();
        self.total.set_text(&format!(
            "{} {}",
            tr("All your storages together:"),
            cost::told(costs.iter().sum())
        ));
        self.total.set_visible(costs.len() > 1);

        let edited = storages
            .iter()
            .find(|storage| Some(storage.id) == self.edited());
        let Some(storage) = edited else { return };
        let known = cost::known_price(storage).map(|price| cost::number(price, 4));
        self.price.set_placeholder_text(known.as_deref());
        self.title.set_text(&called(storage));
        self.stands.set_text(&stands(storage));
        self.about_forget.set_text(
            &tr(
                "Forget the passphrase of “{}” on your computer. The backup stays online, but rangée cannot use it until you type the passphrase again",
            )
            .replace("{}", &called(storage)),
        );
        self.account.show(std::slice::from_ref(&storage.account));
        let is_server = storage.account.kind.way().is_some();
        self.fields_of_server.set_visible(is_server);
        self.fields_of_s3.set_visible(!is_server);
        self.told_of_ovh.set_visible(!is_server);
        // The backup that is there would not follow.
        self.folder.set_sensitive(!storage.passphrase_saved);
        let passphrase = storage.passphrase_saved;
        let dots = |fields: [&gtk::PasswordEntry; 2], saved: bool| {
            for field in fields {
                field.set_placeholder_text(saved.then_some(DOTS));
            }
        };
        dots(
            [&self.passphrase.first, &self.passphrase.second],
            passphrase,
        );
        self.passphrase
            .is_for(&called(storage), passphrase.then_some(storage.id));
        self.chosen.set_text(&sends_told(&storage.sends));
        let (label, tooltip) = if passphrase {
            (
                tr("Change the passphrase"),
                tr(
                    "Lock the backup with this passphrase in place of the one it has. The photos are not sent again",
                ),
            )
        } else {
            (
                tr("Save"),
                tr("Begin the backup with this passphrase, or open the one that is there"),
            )
        };
        self.save_passphrase.set_label(&label);
        self.save_passphrase.set_tooltip_text(Some(&tooltip));
        self.forget.set_sensitive(passphrase);
    }

    /// Says in the block of a storage what came of looking at it, once it is
    /// shown again; nothing when `said` is empty.
    pub fn say_of_check(&self, id: u32, said: &str) {
        let mut checked = self.checked.borrow_mut();
        match said.is_empty() {
            true => checked.remove(&id),
            false => checked.insert(id, said.to_string()),
        };
    }

    pub fn say_of_passphrase(&self, said: &str) {
        say(&self.said_of_passphrase, said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;

    fn account(address: &str, bucket: &str, secret_saved: bool) -> Account {
        Account {
            address: address.to_string(),
            bucket: bucket.to_string(),
            secret_saved,
            ..Account::default()
        }
    }

    #[test]
    fn the_passphrase_to_take_away_is_the_one_seen() {
        let shown = |source: Option<Source>| match source {
            Some(Source::Shown(words)) => words,
            Some(Source::Kept(id)) => format!("kept {id}"),
            None => "none".to_string(),
        };
        let (long, drawn) = ("long enough words", "drawn words");
        assert_eq!(shown(to_take_away(long, long, drawn, Some(1))), long);
        assert_eq!(shown(to_take_away(long, "other", drawn, Some(1))), "none");
        assert_eq!(shown(to_take_away("", "", drawn, Some(1))), drawn);
        assert_eq!(shown(to_take_away("", "", "", Some(1))), "kept 1");
        assert_eq!(shown(to_take_away("", "", "", None)), "none");
    }

    #[test]
    fn a_passphrase_is_long_enough_and_typed_twice_the_same() {
        let long = "four plain words";
        assert!(wrong_with("short", "short").is_some());
        assert!(wrong_with(long, "four plain word").is_some());
        assert_eq!(wrong_with(long, long), None);
        // Letters are counted, not the bytes they take.
        assert!(wrong_with("éééééé", "éééééé").is_some());
    }

    #[test]
    fn a_storage_says_whether_the_backups_go_there() {
        let ready = |id, bucket: &str| Storage {
            id,
            account: account("https://s3.example", bucket, true),
            passphrase_saved: true,
            receives: true,
            ..Storage::default()
        };
        let first = ready(1, "first");
        assert_eq!(stands(&first), "The backups go to this storage.");
        let filled = Storage {
            receives: false,
            ..first
        };
        assert!(stands(&filled).contains("do NOT go"));
        assert!(stands(&Storage::default()).contains("not ready"));
    }

    #[test]
    fn two_containers_of_the_same_name_are_told_apart() {
        let at = |address: &str| Storage {
            account: account(address, "photos", false),
            ..Storage::default()
        };
        assert_eq!(
            called(&at("https://s3.rbx.example")),
            "photos (s3.rbx.example)"
        );
        assert_eq!(
            called(&at("https://s3.de.example")),
            "photos (s3.de.example)"
        );
        assert_eq!(called(&at("")), "photos (no endpoint yet)");
        assert_eq!(called(&Storage::default()), "New account");
    }

    #[test]
    fn the_albums_that_go_to_a_storage_are_told() {
        let mut sends = Albums::default();
        assert_eq!(sends_told(&sends), "No album yet");
        sends.say(Some("Lunch"), Some(true));
        sends.say(Some("Shoot"), Some(false));
        assert_eq!(sends_told(&sends), "1 album");
        sends.by_default = true;
        assert_eq!(sends_told(&sends), "All the albums but 1");
        assert!(sends_told(&Albums::all()).starts_with("All the albums, and"));
    }

    #[test]
    fn a_storage_says_what_it_lacks_first() {
        let mut storage = Storage::default();
        assert!(state_of(&storage, Standing::Pending).contains("endpoint"));
        storage.account = account("https://s3.example", "photos", false);
        assert!(state_of(&storage, Standing::Pending).contains("keys"));
        storage.account.secret_saved = true;
        assert!(state_of(&storage, Standing::Pending).contains("passphrase"));
        assert!(!storage.is_ready());
        storage.passphrase_saved = true;
        assert!(state_of(&storage, Standing::Pending).contains("nothing sent"));
        assert!(storage.is_ready());
        storage.last_backup = Some(("one".to_string(), "2026-12-27T10:00:00Z".to_string()));
        assert_eq!(
            state_of(&storage, Standing::Pending),
            "Waiting for the next backup"
        );
        assert_eq!(state_of(&storage, Standing::Done), "Up to date");
        assert!(last_backup(&storage).unwrap().contains("2026"));
    }

    #[test]
    fn a_storage_looked_at_says_how_many_photos_it_lacks() {
        let mut storage = Storage {
            account: account("https://s3.example", "photos", true),
            passphrase_saved: true,
            lacking: Some(1),
            ..Storage::default()
        };
        assert!(state_of(&storage, Standing::Pending).contains("1 photo is not"));
        storage.lacking = Some(12);
        assert!(state_of(&storage, Standing::Pending).contains("12 photos are not"));
        storage.lacking = Some(0);
        assert!(state_of(&storage, Standing::Pending).contains("All the photos"));
        assert!(state_of(&storage, Standing::Interrupted).contains("goes on from there"));
    }

    #[test]
    fn a_refusal_says_what_to_do() {
        let refused = |code: &str| {
            trouble(&Error::Storage {
                code: code.to_string(),
                message: "as the server says".to_string(),
            })
        };
        assert!(refused("InvalidAccessKeyId").contains("access key"));
        assert!(refused("SignatureDoesNotMatch").contains("secret key"));
        assert!(refused("NoSuchBucket").contains("no container"));
        // One nobody thought of is told as it came.
        assert!(refused("Strange").contains("as the server says"));
        assert!(trouble(&Error::WrongPassphrase).contains("another passphrase"));
    }
}
