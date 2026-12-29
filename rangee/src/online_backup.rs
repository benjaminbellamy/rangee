//! What is shown of the encrypted backup online: how to set it up, in the
//! settings, and what to do when the storage refuses.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib;
use rangee_core::Error;
use rangee_core::backup::{Albums, StorageClass, random_passphrase};

use crate::backup_status::{self, Standing, Underway};
use crate::cost;
use crate::message::{Message, post};
use crate::place::Place;
use crate::settings::{Settings, SharedPlace, Storage};
use crate::shared_places;

/// The tab of the settings it is set up in.
pub const TAB: &str = "backup";
/// How OVH explains what the steps below say shortly.
pub const GUIDE: &str = "https://docs.ovhcloud.com/en/guides/storage-and-backup/object-storage/s3-getting-started-with-object-storage";
/// Fewer characters than this can be guessed by trying them all.
const SHORTEST_PASSPHRASE: usize = 12;
/// Shown in place of what the keyring keeps.
pub const DOTS: &str = "••••••••";
pub const FIELD_WIDTH: i32 = 34;
const COPY_ICON: &str = "edit-copy-symbolic";
/// How long the button that copies says that it did.
const COPIED_SHOWN: Duration = Duration::from_secs(2);

/// How a storage is called: by the name of its container and by its endpoint,
/// as two containers often have the same name.
pub fn called(storage: &Storage) -> String {
    let endpoint = storage.address.trim_start_matches("https://");
    match (storage.bucket.as_str(), endpoint) {
        ("", "") => tr("New storage"),
        ("", endpoint) => endpoint.to_string(),
        (bucket, "") => format!("{bucket} ({})", tr("no endpoint yet")),
        (bucket, endpoint) => format!("{bucket} ({endpoint})"),
    }
}

/// Whether the backups go to a storage.
fn stands(storage: &Storage) -> String {
    if !storage.is_ready() {
        tr("This storage is not ready: fill in its form.")
    } else if storage.receives {
        tr("The backups go to this storage.")
    } else {
        tr("The backups do NOT go to this storage.")
    }
}

/// What a storage of the list lacks to be backed up to, or when it last was.
fn state_of(storage: &Storage, standing: Standing) -> String {
    if !storage.is_named() {
        tr("Its endpoint or its name is lacking")
    } else if !storage.keys_saved {
        tr("Its keys are lacking")
    } else if !storage.passphrase_saved {
        tr("Its passphrase is lacking")
    } else if let Standing::Ongoing | Standing::Interrupted | Standing::Failed = standing {
        standing.told()
    } else if let Some(lacking) = storage.lacking {
        Checked::AllBut(lacking).told()
    } else {
        let last = storage.last_backup.as_ref();
        match last.and_then(|(_, when)| crate::window::local_time(when)) {
            Some(when) => format!("{} {when}", tr("Last backup:")),
            None => tr("Ready, nothing sent yet"),
        }
    }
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
            Checked::Nothing => tr("This container works. No photo is there yet."),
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
pub fn empty() -> String {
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

/// The steps to follow at OVH, before anything is typed here. The words in
/// quotes are those of its pages.
pub fn steps() -> [String; 6] {
    [
        tr(
            "1. Open the OVH console and create a “Public Cloud” project. It asks for a way to pay: you pay each month for the room you use.",
        ),
        tr(
            "2. In the project, open “Storage”, then “Object Storage”. In the “Containers” tab, press “Create an object container”. OVH says container where others say bucket: the place your backup goes to.",
        ),
        tr(
            "3. Under “Container type”, choose “S3-compatible API”. Give it a name in small letters. Choose a region far from your home. Turn “Versioning” on: a file deleted by mistake can then be brought back.",
        ),
        tr(
            "4. Under “User”, press “Create a user”. OVH shows an “Access key” and a “Secret key”: copy both above at once.",
        ),
        tr(
            "5. Once the container is created, press its name. In the “Overview” tab, under “Connection details”, copy the “Endpoint” and type it above.",
        ),
        tr(
            "6. OVH can copy your container to another region by itself, which it calls replication. Once it is on, press “Duplicate” above, then type the endpoint and the name of that other container: everything else is the same. Should the first one fail, untick it in the list and tick the other.",
        ),
    ]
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
                "This container already holds a backup, made with another passphrase. Type that one.",
            ),
            Error::OtherBackup => tr(
                "This container holds the backup of another library. Create another container for this one.",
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
            "This region does not offer the kind of storage you chose. Choose another one in the settings, under S3/FTP connections.",
        ),
        "RequestTimeTooSkewed" => {
            tr("The clock of this computer is wrong. Set it right, then try again.")
        }
        "PermanentRedirect" | "AuthorizationHeaderMalformed" | "301" | "307" => {
            tr("This container is in another region. Copy its endpoint again.")
        }
        _ => error.to_string(),
    }
}

/// The tab of a place for shared albums, among those of the storages, is
/// named by its number after this.
const SHARED: &str = "shared-";

/// The fields and buttons of the settings.
pub struct Setup {
    /// The storages, those the backups go to being ticked.
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    /// The tabs above the fields, one for each connection. Its pages are
    /// empty: the fields are the same for all.
    tabs: gtk::Stack,
    /// Holds the fields, shown for one storage at a time.
    pub details: gtk::Box,
    /// The fields of a storage of the backup.
    pub fields: gtk::Box,
    /// The places for shared albums, and their fields.
    pub shared: shared_places::Setup,
    /// Whether the backups go to that storage.
    stands: gtk::Label,
    pub about_forget: gtk::Label,
    sender: Sender<Message>,
    edited: Rc<Cell<Option<u32>>>,
    underway: Rc<Underway>,
    /// Set while the fields are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
    pub address: gtk::Entry,
    pub bucket: gtk::Entry,
    /// Where the storage copies this container by itself.
    pub check: gtk::Button,
    pub said_of_check: gtk::Label,
    /// The two keys, and what is done with them.
    pub keys: gtk::Box,
    /// The passphrase, typed twice.
    pub passphrase: gtk::Box,
    pub by_default: gtk::Switch,
    pub choose: gtk::Button,
    /// Which albums are chosen.
    pub chosen: gtk::Label,
    pub class: gtk::DropDown,
    pub price: gtk::Entry,
    /// What all the storages cost together.
    pub total: gtk::Label,
    pub back_up: gtk::Button,
    pub forget: gtk::Button,
    /// What the storage answered about the keys, and about the passphrase.
    pub said_of_keys: gtk::Label,
    pub said_of_passphrase: gtk::Label,
    key_id: gtk::PasswordEntry,
    secret: gtk::PasswordEntry,
    test: gtk::Button,
    save_passphrase: gtk::Button,
    first: gtk::PasswordEntry,
    second: gtk::PasswordEntry,
    drawn: gtk::Label,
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

impl Setup {
    pub fn new(sender: &Sender<Message>, settings: &Settings, underway: Rc<Underway>) -> Setup {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let add = button(
            &tr("Add a connection for the backup"),
            &tr("Add another container to the list, at OVH or elsewhere"),
        );
        let asked = sender.clone();
        add.connect_clicked(move |_| post(&asked, Message::AddStorage));
        let filling = Rc::new(Cell::new(false));
        let address = gtk::Entry::new();
        address.set_width_chars(FIELD_WIDTH);
        address.set_placeholder_text(Some("https://s3.gra.io.cloud.ovh.net"));
        address.set_tooltip_text(Some(&tr(
            "The endpoint of the storage: the address its company gives for it",
        )));
        let bucket = gtk::Entry::new();
        bucket.set_width_chars(FIELD_WIDTH);
        bucket.set_tooltip_text(Some(&tr("The name you gave to the container")));
        for entry in [&address, &bucket] {
            let (sender, address, bucket) = (sender.clone(), address.clone(), bucket.clone());
            let filling = filling.clone();
            entry.connect_changed(move |_| {
                if filling.get() {
                    return;
                }
                post(
                    &sender,
                    Message::BackupPlaceChanged {
                        address: address.text().trim().trim_end_matches('/').to_string(),
                        bucket: bucket.text().trim().to_string(),
                    },
                );
            });
        }

        let edited = Rc::new(Cell::new(None));
        let check = button(
            &tr("Check"),
            &tr("Look at which photos this container holds, and count them in the 3-2-1 rule"),
        );
        let (asked, about) = (sender.clone(), edited.clone());
        check.connect_clicked(move |_| {
            if let Some(id) = about.get() {
                post(&asked, Message::CheckStorage { id, again: 0 });
            }
        });

        let keys = column();
        let key_id = secret_field(
            &keys,
            &tr("Access key"),
            &tr("The access key of the user you created at OVH"),
        );
        let secret = secret_field(
            &keys,
            &tr("Secret key"),
            &tr("The secret key of the user you created at OVH"),
        );
        let save = button(
            &tr("Save"),
            &tr(
                "Keep both keys in the keyring of the system, and ask the storage whether they work",
            ),
        );
        save.set_sensitive(false);
        for field in [&key_id, &secret] {
            let (save, key_id, secret) = (save.clone(), key_id.clone(), secret.clone());
            field.connect_changed(move |_| {
                let typed = |field: &gtk::PasswordEntry| !field.text().trim().is_empty();
                save.set_sensitive(typed(&key_id) && typed(&secret));
            });
        }
        let (typed, chosen) = ((key_id.clone(), secret.clone()), sender.clone());
        save.connect_clicked(move |_| {
            let (key_id, secret) = &typed;
            post(
                &chosen,
                Message::BackupKeysTyped {
                    key_id: key_id.text().trim().to_string(),
                    secret: secret.text().trim().to_string(),
                },
            );
            key_id.set_text("");
            secret.set_text("");
        });
        let test = button(
            &tr("Test"),
            &tr("Ask the storage whether the endpoint, the name and the keys work"),
        );
        let asked = sender.clone();
        test.connect_clicked(move |_| post(&asked, Message::TestBackup));
        let both = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        both.append(&save);
        both.append(&test);
        keys.append(&both);

        let passphrase = column();
        let first = secret_field(
            &passphrase,
            &tr("Passphrase"),
            &tr("At least 12 characters: four words that do not go together are a good one"),
        );
        let second = secret_field(
            &passphrase,
            &tr("The same again"),
            &tr("Type it a second time, to be sure of it"),
        );
        let save = button("", "");
        save.set_sensitive(false);
        let hint = note();
        hint.add_css_class("dim-label");
        for field in [&first, &second] {
            let (save, first, second) = (save.clone(), first.clone(), second.clone());
            let hint = hint.clone();
            field.connect_changed(move |_| {
                let wrong = wrong_with(&first.text(), &second.text());
                save.set_sensitive(wrong.is_none());
                let empty = first.text().is_empty() && second.text().is_empty();
                say(&hint, &wrong.filter(|_| !empty).unwrap_or_default());
            });
        }
        let (typed, chosen) = ((first.clone(), second.clone()), sender.clone());
        save.connect_clicked(move |_| {
            let (first, second) = &typed;
            post(
                &chosen,
                Message::BackupPassphraseTyped(first.text().to_string()),
            );
            first.set_text("");
            second.set_text("");
        });
        // Drawn words are shown: they are to be written on paper.
        let drawn = note();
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
        let fields = (first.clone(), second.clone(), drawn.clone());
        // Not left on the screen once this page is.
        passphrase.connect_unmap(move |_| {
            let (first, second, drawn) = &fields;
            first.set_text("");
            second.set_text("");
            say(drawn, "");
        });
        let copy = gtk::Button::from_icon_name(COPY_ICON);
        copy.add_css_class("flat");
        copy.set_valign(gtk::Align::Center);
        copy.set_tooltip_text(Some(&tr("Copy these words")));
        // Set again by each press: only the last one brings the icon back.
        let presses = Rc::new(Cell::new(0u32));
        let words = drawn.clone();
        copy.connect_clicked(move |copy| {
            copy.clipboard().set_text(&words.text());
            copy.set_icon_name("object-select-symbolic");
            let press = presses.get() + 1;
            presses.set(press);
            let (copy, presses) = (copy.clone(), presses.clone());
            glib::timeout_add_local_once(COPIED_SHOWN, move || {
                if presses.get() == press {
                    copy.set_icon_name(COPY_ICON);
                }
            });
        });
        drawn
            .bind_property("visible", &copy, "visible")
            .sync_create()
            .build();
        let words = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        words.append(&drawn);
        words.append(&copy);
        passphrase.append(&words);
        passphrase.append(&hint);
        let both = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        both.append(&save);
        both.append(&generate);
        passphrase.append(&both);

        let by_default = gtk::Switch::new();
        by_default.set_halign(gtk::Align::End);
        by_default.set_valign(gtk::Align::Center);
        by_default.set_tooltip_text(Some(&tr(
            "Whether an album goes to this storage when nothing else is said of it",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        by_default.connect_active_notify(move |switch| {
            if !being_filled.get() {
                post(&asked, Message::AlbumsByDefault(switch.is_active()));
            }
        });
        let choose = button(
            &tr("See the albums"),
            &tr("Show all the albums, and say of each whether it goes to this storage"),
        );
        let asked = sender.clone();
        choose.connect_clicked(move |_| post(&asked, Message::Go(Place::Albums)));
        let chosen = gtk::Label::new(None);
        chosen.set_xalign(0.0);
        chosen.set_wrap(true);
        let class = gtk::DropDown::from_strings(&StorageClass::ALL.map(class_name));
        class.set_valign(gtk::Align::Center);
        class.set_tooltip_text(Some(&tr(
            "How the storage keeps the photos sent from now on. The cheaper kinds charge for getting them back",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        class.connect_selected_notify(move |list| {
            if !being_filled.get()
                && let Some(class) = StorageClass::ALL.get(list.selected() as usize)
            {
                post(&asked, Message::StorageClassChosen(*class));
            }
        });

        let price = gtk::Entry::new();
        price.set_width_chars(8);
        price.set_max_width_chars(8);
        price.set_valign(gtk::Align::Center);
        price.set_tooltip_text(Some(&tr(
            "What the storage asks for keeping 1 GiB for a month. Empty for the price of OVH that rangée knows",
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

        let back_up = button(
            &tr("Back up now"),
            &tr("Send to every ticked storage what it does not hold yet, encrypted"),
        );
        let asked = sender.clone();
        back_up.connect_clicked(move |_| post(&asked, Message::BackUp(None)));
        let forget = button(
            &tr("Forget"),
            &tr("Remove the keys and the passphrase from the keyring of the system"),
        );
        let asked = sender.clone();
        forget.connect_clicked(move |_| post(&asked, Message::ForgetBackup));

        let about_forget = gtk::Label::new(None);
        about_forget.set_xalign(0.0);
        about_forget.set_wrap(true);

        let tabs = gtk::Stack::new();
        let (asked, being_filled) = (sender.clone(), filling.clone());
        tabs.connect_visible_child_name_notify(move |tabs| {
            let shown = tabs.visible_child_name();
            if !being_filled.get()
                && let Some(name) = shown
            {
                let shared = name.strip_prefix(SHARED);
                if let Some(id) = shared.and_then(|id| id.parse().ok()) {
                    post(&asked, Message::EditSharedPlace(id));
                } else if let Ok(id) = name.parse() {
                    post(&asked, Message::EditStorage(id));
                }
            }
        });
        let tab_bar = gtk::StackSwitcher::new();
        tab_bar.set_stack(Some(&tabs));
        tab_bar.set_halign(gtk::Align::Center);
        tab_bar.set_margin_top(18);
        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");
        stands.set_margin_top(12);
        let details = column();
        details.append(&tab_bar);
        details.append(&stands);
        let (fields, shared) = (column(), shared_places::Setup::new(sender));
        details.append(&fields);
        details.append(&shared.fields);

        let setup = Setup {
            details,
            fields,
            shared,
            stands,
            tabs,
            list,
            add,
            about_forget,
            sender: sender.clone(),
            edited,
            underway,
            filling,
            address,
            bucket,
            check,
            said_of_check: note(),
            keys,
            passphrase,
            by_default,
            choose,
            chosen,
            class,
            price,
            total,
            back_up,
            forget,
            said_of_keys: note(),
            said_of_passphrase: note(),
            key_id,
            secret,
            test,
            save_passphrase: save,
            first,
            second,
            drawn,
        };
        setup.show(settings);
        setup
    }

    /// The storage the fields are about; none when they are about a place for
    /// shared albums.
    pub fn edited(&self) -> Option<u32> {
        self.edited.get()
    }

    /// Shows the fields, about this storage.
    pub fn edit(&self, id: u32, settings: &Settings) {
        self.edited.set(Some(id));
        self.shared.fill(None);
        self.fill(settings.storage(id).unwrap_or_default());
        self.show(settings);
        self.address.grab_focus();
    }

    /// Shows the fields, about this place for shared albums.
    pub fn edit_shared(&self, id: u32, settings: &Settings) {
        self.edited.set(None);
        self.shared.fill(settings.shared_place(id).as_ref());
        self.show(settings);
        self.shared.way.grab_focus();
    }

    fn fill(&self, storage: Storage) {
        self.filling.set(true);
        self.address.set_text(&storage.address);
        self.bucket.set_text(&storage.bucket);
        let class = StorageClass::ALL
            .iter()
            .position(|class| *class == storage.class);
        self.by_default.set_active(storage.sends.by_default);
        self.price.set_text(&storage.price);
        self.class.set_selected(class.unwrap_or(0) as u32);
        for secret in [&self.key_id, &self.secret, &self.first, &self.second] {
            secret.set_text("");
        }
        say(&self.drawn, "");
        self.filling.set(false);
        self.say_of_check("");
        self.say_of_keys("");
        self.say_of_passphrase("");
    }

    /// Lists the storages, those the backups go to being ticked.
    fn fill_list(&self, storages: &[Storage]) {
        self.list.remove_all();
        self.list.set_visible(!storages.is_empty());
        for storage in storages {
            let id = storage.id;
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let standing = backup_status::of_storage(storage, &self.underway);
            let twin = |other: &Storage| other.id < id && other.name() == storage.name();
            let state = if storage.is_named() && storages.iter().any(twin) {
                tr("The same place as another one: change its endpoint and its name")
            } else {
                state_of(storage, standing)
            };
            let cost = self.underway.cost_told(storage).unwrap_or_default();
            let lines = [&called(storage), &state, &cost];
            for (at, text) in lines.into_iter().enumerate() {
                let label = gtk::Label::new(Some(text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_visible(!text.is_empty());
                if at > 0 {
                    label.add_css_class("caption");
                    label.add_css_class("dim-label");
                }
                if at == 2 {
                    label.set_tooltip_text(Some(&cost::how()));
                }
                texts.append(&label);
            }
            let check = gtk::CheckButton::new();
            check.set_child(Some(&texts));
            check.set_hexpand(true);
            check.set_tooltip_text(Some(&tr("Send the backups to this storage")));
            check.set_active(storage.receives);
            let sender = self.sender.clone();
            check.connect_toggled(move |check| {
                post(&sender, Message::ReceiveBackups(id, check.is_active()));
            });
            line.append(&check);
            line.append(&standing.picture(&standing.told()));
            let sender = self.sender.clone();
            let restore = button(
                &tr("Restore…"),
                &tr("Bring back photos from this storage to an empty folder"),
            );
            restore.set_sensitive(storage.is_ready());
            restore.connect_clicked(move |_| post(&sender, Message::Restore(id)));
            line.append(&restore);
            let sender = self.sender.clone();
            let edit = button(
                &tr("Edit"),
                &tr(
                    "Show the details of this storage below: its endpoint, keys, passphrase, albums and price",
                ),
            );
            edit.connect_clicked(move |_| post(&sender, Message::EditStorage(id)));
            line.append(&edit);
            let duplicate = button(
                &tr("Duplicate"),
                &tr(
                    "Add a storage that is the same but for its endpoint and its name, which you then type: for a container OVH copies this one to",
                ),
            );
            let sender = self.sender.clone();
            duplicate.connect_clicked(move |_| post(&sender, Message::DuplicateStorage(id)));
            line.append(&duplicate);
            let remove = button(
                &tr("Remove"),
                &tr("Take this storage off the list. What it holds stays online"),
            );
            let sender = self.sender.clone();
            remove.connect_clicked(move |_| post(&sender, Message::RemoveStorage(id)));
            line.append(&remove);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&line));
            self.list.append(&row);
        }
    }

    /// One tab for each connection, that of the fields being the one shown.
    fn fill_tabs(&self, storages: &[Storage], shared: &[SharedPlace]) {
        self.filling.set(true);
        while let Some(page) = self.tabs.first_child() {
            self.tabs.remove(&page);
        }
        let of_backup = storages.iter().map(|storage| {
            let shown = self.edited.get() == Some(storage.id);
            (storage.id.to_string(), called(storage), shown)
        });
        let of_shared = shared.iter().map(|place| {
            let shown = self.shared.edited() == Some(place.id);
            let name = format!("{SHARED}{}", place.id);
            (name, shared_places::called(place), shown)
        });
        for (name, called, shown) in of_backup.chain(of_shared) {
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            self.tabs.add_titled(&page, Some(&name), &called);
            if shown {
                self.tabs.set_visible_child_name(&name);
            }
        }
        self.filling.set(false);
    }

    /// Shows the storages and which secrets are kept, never the secrets, and
    /// lets be done what can be.
    pub fn show(&self, settings: &Settings) {
        let storages = settings.storages();
        let edited = |id| storages.iter().find(|storage| Some(storage.id) == id);
        let shared = settings.shared_places();
        let of_shared = |id| shared.iter().any(|place| Some(place.id) == id);
        if edited(self.edited.get()).is_none() && !of_shared(self.shared.edited()) {
            // None was asked for, or it was removed: the first one.
            let first = storages.first().cloned();
            self.edited.set(first.as_ref().map(|storage| storage.id));
            let first_shared = shared.first().filter(|_| first.is_none());
            self.shared.fill(first_shared);
            self.fill(first.unwrap_or_default());
        }
        self.shared.show(settings);
        self.fields.set_visible(self.edited.get().is_some());
        self.shared
            .fields
            .set_visible(self.shared.edited().is_some());
        let storage = edited(self.edited.get()).cloned().unwrap_or_default();
        self.fill_list(&storages);
        self.fill_tabs(&storages, &shared);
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
        let known = cost::known_price(&storage).map(|price| cost::number(price, 4));
        self.price.set_placeholder_text(known.as_deref());
        self.stands.set_text(&match self.shared.edited() {
            Some(_) => tr("This connection is only for shared albums."),
            None => stands(&storage),
        });
        self.details
            .set_visible(!storages.is_empty() || !shared.is_empty());
        self.back_up
            .set_sensitive(storages.iter().any(|one| one.receives && one.is_ready()));
        self.about_forget.set_text(
            &tr(
                "Forget the keys and the passphrase of “{}” on this computer. The backup stays online, but rangée cannot use it until you type them again",
            )
            .replace("{}", &called(&storage)),
        );
        let (keys, passphrase) = (storage.keys_saved, storage.passphrase_saved);
        let dots = |fields: [&gtk::PasswordEntry; 2], saved: bool| {
            for field in fields {
                field.set_placeholder_text(saved.then_some(DOTS));
            }
        };
        dots([&self.key_id, &self.secret], keys);
        dots([&self.first, &self.second], passphrase);
        self.test.set_sensitive(keys);
        self.chosen.set_text(&sends_told(&storage.sends));
        self.check.set_sensitive(storage.is_ready());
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
        self.forget.set_sensitive(keys || passphrase);
    }

    pub fn say_of_check(&self, said: &str) {
        say(&self.said_of_check, said);
    }

    pub fn say_of_keys(&self, said: &str) {
        say(&self.said_of_keys, said);
    }

    pub fn say_of_passphrase(&self, said: &str) {
        say(&self.said_of_passphrase, said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            address: "https://s3.example".to_string(),
            bucket: bucket.to_string(),
            keys_saved: true,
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
            address: address.to_string(),
            bucket: "photos".to_string(),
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
        assert_eq!(called(&Storage::default()), "New storage");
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
        storage.address = "https://s3.example".to_string();
        storage.bucket = "photos".to_string();
        assert!(state_of(&storage, Standing::Pending).contains("keys"));
        storage.keys_saved = true;
        assert!(state_of(&storage, Standing::Pending).contains("passphrase"));
        assert!(!storage.is_ready());
        storage.passphrase_saved = true;
        assert!(state_of(&storage, Standing::Pending).contains("nothing sent"));
        assert!(storage.is_ready());
        storage.last_backup = Some(("one".to_string(), "2026-12-27T10:00:00Z".to_string()));
        assert!(state_of(&storage, Standing::Pending).contains("2026-12-27"));
    }

    #[test]
    fn a_storage_looked_at_says_how_many_photos_it_lacks() {
        let mut storage = Storage {
            address: "https://s3.example".to_string(),
            bucket: "photos".to_string(),
            keys_saved: true,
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
