//! What is shown of the encrypted backup online: how to set it up, in the
//! settings, and what to do when the storage refuses.

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use rangee_core::Error;
use rangee_core::backup::random_passphrase;

use crate::message::{Message, post};
use crate::settings::Settings;

/// The tab of the settings it is set up in.
pub const TAB: &str = "backup";
/// How OVH explains what the steps below say shortly.
pub const GUIDE: &str = "https://docs.ovhcloud.com/en/guides/storage-and-backup/object-storage/s3-getting-started-with-object-storage";
/// Fewer characters than this can be guessed by trying them all.
const SHORTEST_PASSPHRASE: usize = 12;
/// Shown in place of what the keyring keeps.
const DOTS: &str = "••••••••";
const FIELD_WIDTH: i32 = 34;

/// Whether everything needed to back up was given, as far as is known
/// without asking the keyring.
pub fn is_ready(settings: &Settings) -> bool {
    let (address, bucket) = settings.backup_place();
    let (keys, passphrase) = settings.backup_secrets_saved();
    !address.is_empty() && !bucket.is_empty() && keys && passphrase
}

/// What tells a backup from the others, for what is remembered of it.
pub fn name_of(address: &str, bucket: &str) -> String {
    format!("{address}/{bucket}")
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

/// The steps to follow at OVH, before anything is typed here. The words in
/// quotes are those of its pages.
pub fn steps() -> [String; 5] {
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
            "5. Once the container is created, press its name. In the “Overview” tab, under “Connection details”, copy the “Endpoint”: it is the address to type above.",
        ),
    ]
}

/// What a trouble with the backup means, and what to do about it.
pub fn trouble(error: &Error) -> String {
    let Error::Storage { code, .. } = error else {
        return match error {
            Error::Unreachable(why) => format!(
                "{} ({why})",
                tr("The storage does not answer. Check its address, and your Internet connection.")
            ),
            Error::WrongPassphrase => tr(
                "This container already holds a backup, made with another passphrase. Type that one.",
            ),
            Error::OtherBackup => tr(
                "This container holds the backup of another library. Create another container for this one.",
            ),
            Error::PartialCopy => tr(
                "The active working drive holds only some of the albums. Back up from the drive that holds them all.",
            ),
            _ => error.to_string(),
        };
    };
    match code.as_str() {
        "InvalidAccessKeyId" => tr("The storage does not know this access key. Copy it again."),
        "SignatureDoesNotMatch" => tr("The secret key is not the right one. Copy it again."),
        "NoSuchBucket" => tr(
            "There is no container of this name at this address. Check the name and the address.",
        ),
        "AccessDenied" | "403" => tr(
            "These keys may not use this container. At OVH, let their user read and write in it.",
        ),
        "RequestTimeTooSkewed" => {
            tr("The clock of this computer is wrong. Set it right, then try again.")
        }
        "PermanentRedirect" | "AuthorizationHeaderMalformed" | "301" | "307" => {
            tr("This container is in another region. Copy its address again.")
        }
        _ => error.to_string(),
    }
}

/// The fields and buttons of the settings.
pub struct Setup {
    pub address: gtk::Entry,
    pub bucket: gtk::Entry,
    /// The two keys, and what is done with them.
    pub keys: gtk::Box,
    /// The passphrase, typed twice.
    pub passphrase: gtk::Box,
    pub back_up: gtk::Button,
    pub forget: gtk::Button,
    /// What the storage answered about the keys, and about the passphrase.
    pub said_of_keys: gtk::Label,
    pub said_of_passphrase: gtk::Label,
    key_id: gtk::PasswordEntry,
    secret: gtk::PasswordEntry,
    test: gtk::Button,
    generate: gtk::Button,
    first: gtk::PasswordEntry,
    second: gtk::PasswordEntry,
}

fn note() -> gtk::Label {
    let note = gtk::Label::new(None);
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_max_width_chars(80);
    note.set_visible(false);
    note
}

fn say(note: &gtk::Label, said: &str) {
    note.set_text(said);
    note.set_visible(!said.is_empty());
}

fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 6)
}

/// A field for a secret, under the words that say which.
fn secret_field(of: &gtk::Box, name: &str, tooltip: &str) -> gtk::PasswordEntry {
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

fn button(label: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_tooltip_text(Some(tooltip));
    button.set_halign(gtk::Align::Start);
    button.set_valign(gtk::Align::Center);
    button
}

impl Setup {
    pub fn new(sender: &Sender<Message>, settings: &Settings) -> Setup {
        let (at, named) = settings.backup_place();
        let address = gtk::Entry::new();
        address.set_text(&at);
        address.set_width_chars(FIELD_WIDTH);
        address.set_placeholder_text(Some("https://s3.gra.io.cloud.ovh.net"));
        address.set_tooltip_text(Some(&tr(
            "The address of the storage, which OVH calls Endpoint",
        )));
        let bucket = gtk::Entry::new();
        bucket.set_text(&named);
        bucket.set_width_chars(FIELD_WIDTH);
        bucket.set_tooltip_text(Some(&tr("The name you gave to the container")));
        for entry in [&address, &bucket] {
            let (sender, address, bucket) = (sender.clone(), address.clone(), bucket.clone());
            entry.connect_changed(move |_| {
                post(
                    &sender,
                    Message::BackupPlaceChanged {
                        address: address.text().trim().trim_end_matches('/').to_string(),
                        bucket: bucket.text().trim().to_string(),
                    },
                );
            });
        }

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
            &tr("Ask the storage whether the address, the name and the keys work"),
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
        let save = button(
            &tr("Save"),
            &tr("Begin the backup with this passphrase, or open the one that is there"),
        );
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
        passphrase.append(&drawn);
        passphrase.append(&hint);
        let both = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        both.append(&save);
        both.append(&generate);
        passphrase.append(&both);

        let back_up = button(
            &tr("Back up now"),
            &tr("Send online what the backup does not hold yet, encrypted"),
        );
        let asked = sender.clone();
        back_up.connect_clicked(move |_| post(&asked, Message::BackUp));
        let forget = button(
            &tr("Forget"),
            &tr("Remove the keys and the passphrase from the keyring of the system"),
        );
        let asked = sender.clone();
        forget.connect_clicked(move |_| post(&asked, Message::ForgetBackup));

        let setup = Setup {
            address,
            bucket,
            keys,
            passphrase,
            back_up,
            forget,
            said_of_keys: note(),
            said_of_passphrase: note(),
            key_id,
            secret,
            test,
            generate,
            first,
            second,
        };
        setup.show(settings);
        setup
    }

    /// Shows which secrets are kept, never the secrets, and lets be done what
    /// can be.
    pub fn show(&self, settings: &Settings) {
        let (keys, passphrase) = settings.backup_secrets_saved();
        let dots = |fields: [&gtk::PasswordEntry; 2], saved: bool| {
            for field in fields {
                field.set_placeholder_text(saved.then_some(DOTS));
            }
        };
        dots([&self.key_id, &self.secret], keys);
        dots([&self.first, &self.second], passphrase);
        self.test.set_sensitive(keys);
        // Another one would not open the backup.
        self.generate.set_sensitive(!passphrase);
        self.forget.set_sensitive(keys || passphrase);
        self.back_up.set_sensitive(is_ready(settings));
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
