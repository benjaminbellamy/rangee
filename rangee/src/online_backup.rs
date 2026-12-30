//! What is shown of the encrypted backup online: how to set it up, in the
//! settings, and what to do when the storage refuses.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::Error;
use rangee_core::backup::{Albums, StorageClass, random_passphrase};

use crate::account_window::Then;
use crate::accounts::{self, Kind};
use crate::backup_status::{self, Standing, Underway};
use crate::button_face::side_by_side;
use crate::cost;
use crate::message::{Message, post};
use crate::place::Place;
use crate::setting_pages;
use crate::settings::{Settings, Storage};
use crate::shared_places;
use crate::takeaway::{Source, Takeaway};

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

/// What a storage of the list lacks to be backed up to, or when it last was.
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

/// How to have OVH keep a second copy of a container.
pub fn replication() -> String {
    tr(
        "OVH can copy your container to another region by itself, which it calls replication. Once it is on, press “Duplicate” beside this storage in the list, then give the endpoint and the name of that other container: everything else is the same. Should the first one fail, untick it in the list and tick the other.",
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

/// The fields and buttons of the settings.
pub struct Setup {
    /// The storages, those the backups go to being ticked.
    pub list: gtk::ListBox,
    /// Chooses one more account for the backups, or adds one.
    pub add: gtk::MenuButton,
    /// What the page of a storage is about.
    pub title: gtk::Label,
    /// The places for shared albums, and the page of one.
    pub shared: shared_places::Setup,
    /// Whether the backups go to that storage.
    pub stands: gtk::Label,
    pub about_forget: gtk::Label,
    sender: Sender<Message>,
    edited: Rc<Cell<Option<u32>>>,
    underway: Rc<Underway>,
    /// Set while the fields are filled by rangée, not by the user.
    filling: Rc<Cell<bool>>,
    pub account: accounts::Shown,
    /// Looks at what is in it.
    pub check: gtk::Button,
    pub said_of_check: gtk::Label,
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
    pub back_up: gtk::Button,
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
            &tr("At least 12 characters: four words that do not go together are a good one"),
        );
        let second = secret_field(
            &root,
            &tr("The same again"),
            &tr("Type it a second time, to be sure of it"),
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
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let add = gtk::MenuButton::new();
        add.set_child(Some(&side_by_side(
            &gtk::Image::from_icon_name("list-add-symbolic"),
            &gtk::Label::new(Some(&tr("Back up to an account"))),
        )));
        // Its words are bold otherwise, as those of no other button are.
        add.add_css_class("faced");
        add.set_tooltip_text(Some(&tr(
            "Choose one of your accounts to send the backups to, or add one",
        )));
        add.set_halign(gtk::Align::Start);
        let filling = Rc::new(Cell::new(false));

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

        let passphrase = Rc::new(PassphraseFields::new());
        let save = button("", "");
        save.set_sensitive(false);
        passphrase.buttons.prepend(&save);
        for field in [&passphrase.first, &passphrase.second] {
            let (save, typed) = (save.clone(), Rc::downgrade(&passphrase));
            field.connect_changed(move |_| {
                save.set_sensitive(typed.upgrade().is_some_and(|typed| typed.wrong().is_none()));
            });
        }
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
            &tr("Remove the passphrase from the keyring of your computer"),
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
            shared: shared_places::Setup::new(sender),
            stands,
            list,
            add,
            about_forget,
            sender: sender.clone(),
            edited,
            underway,
            filling,
            account: accounts::Shown::new(sender, Some(Kind::S3)),
            check,
            said_of_check: note(),
            passphrase,
            by_default,
            choose,
            chosen,
            class,
            price,
            total,
            back_up,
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
        self.fill(storage);
        self.show(settings);
    }

    fn fill(&self, storage: Storage) {
        self.filling.set(true);
        let class = StorageClass::ALL
            .iter()
            .position(|class| *class == storage.class);
        self.by_default.set_active(storage.sends.by_default);
        self.price.set_text(&storage.price);
        self.class.set_selected(class.unwrap_or(0) as u32);
        self.passphrase.clear();
        self.filling.set(false);
        self.say_of_check("");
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
            let state = state_of(storage, standing);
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
                &tr("Settings"),
                &tr("Open the page of this storage: its passphrase, its albums and its price"),
            );
            edit.connect_clicked(move |_| post(&sender, Message::ShowStorage(id)));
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
                &tr(
                    "Stop backing up there. What it holds stays online, and its account stays in your list",
                ),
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

    /// Offers the accounts the backups do not go to yet.
    fn fill_menu(&self, settings: &Settings, storages: &[Storage]) {
        let lines = column();
        let popover = gtk::Popover::new();
        let entry = |words: &str, message: Option<fn(u32) -> Message>, id: u32| {
            let line = gtk::Button::with_label(words);
            line.add_css_class("flat");
            line.set_sensitive(message.is_some());
            let (sender, popover) = (self.sender.clone(), popover.downgrade());
            line.connect_clicked(move |_| {
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
                if let Some(message) = message {
                    post(&sender, message(id));
                }
            });
            lines.append(&line);
        };
        let used = |id: u32| storages.iter().any(|storage| storage.account.id == id);
        for account in settings.accounts() {
            match account.kind {
                Kind::S3 if !used(account.id) => {
                    entry(&account.called(), Some(Message::BackUpTo), account.id);
                }
                Kind::Sftp | Kind::Ftps | Kind::Ftp => {
                    let later = format!("{} — {}", account.called(), tr("later"));
                    entry(&later, None, account.id);
                }
                _ => {}
            }
        }
        let add = |_| Message::AddAccount {
            kind: None,
            then: Then::BackUp,
        };
        entry(&tr("Add an account…"), Some(add), 0);
        popover.set_child(Some(&lines));
        self.add.set_popover(Some(&popover));
    }

    /// Shows the storages and which secrets are kept, never the secrets, and
    /// lets be done what can be.
    pub fn show(&self, settings: &Settings) {
        let storages = settings.storages();
        self.shared.show(settings);
        self.fill_list(&storages);
        self.fill_menu(settings, &storages);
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
        self.back_up
            .set_sensitive(storages.iter().any(|one| one.receives && one.is_ready()));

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
        self.account.show(Some(&storage.account));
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
        self.forget.set_sensitive(passphrase);
    }

    pub fn say_of_check(&self, said: &str) {
        say(&self.said_of_check, said);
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
        assert!(state_of(&storage, Standing::Pending).contains("2026-12-27"));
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
