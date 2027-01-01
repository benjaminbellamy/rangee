//! The accounts in a file, encrypted by a master password, to take them to
//! another computer with their keys, their passwords and the backups that go
//! to them.

use std::collections::BTreeMap;
use std::path::Path;

use gettextrs::gettext as tr;
use gtk::glib;
use rangee_core::Error;
use rangee_core::sealed::{seal, unseal};
use serde_json::{Value, json};

use crate::accounts::Account;
use crate::settings::{Settings, Storage};

/// What says that a file is one of these.
const WHAT: &str = "rangee-accounts";
const VERSION: u64 = 1;

/// An account with all that goes with it from a computer to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    pub account: Account,
    /// Its keys or its password; `None` when the keyring has none.
    pub secret: Option<String>,
    /// The backups that go there, each with its passphrase.
    pub backups: Vec<(Storage, Option<String>)>,
}

/// Whose secret it is.
#[derive(Debug, PartialEq, Eq)]
pub enum Of {
    Account { id: u32, kept_under: String },
    Backup(u32),
}

/// A secret for the keyring.
#[derive(Debug, PartialEq, Eq)]
pub struct ToKeep {
    pub of: Of,
    pub secret: String,
}

impl Carried {
    /// The same without what is only true of one computer.
    fn bare(&self) -> Carried {
        let mut backups: Vec<(Storage, Option<String>)> = self
            .backups
            .iter()
            .map(|(storage, passphrase)| {
                let storage = Storage {
                    id: 0,
                    account: Account::default(),
                    passphrase_saved: false,
                    last_backups: BTreeMap::new(),
                    lacking: None,
                    unfinished: None,
                    ..storage.clone()
                };
                (storage, passphrase.clone())
            })
            .collect();
        backups.sort_by(|(one, _), (other, _)| one.folder.cmp(&other.folder));
        Carried {
            account: Account {
                id: 0,
                secret_saved: false,
                kept_under: String::new(),
                ..self.account.clone()
            },
            secret: self.secret.clone(),
            backups,
        }
    }

    /// What is not the same in another one of the same place; empty when
    /// nothing is.
    pub fn differs_by(&self, other: &Carried) -> Vec<String> {
        let (one, other) = (self.bare(), other.bare());
        let (here, there) = (&one.account, &other.account);
        let passphrases = |of: &Carried| -> Vec<Option<String>> {
            let each = of.backups.iter();
            each.map(|(_, passphrase)| passphrase.clone()).collect()
        };
        let backups = |of: &Carried| -> Vec<Storage> {
            let each = of.backups.iter();
            each.map(|(storage, _)| storage.clone()).collect()
        };
        let by = [
            (here.name != there.name, tr("its name")),
            (
                one.secret != other.secret
                    || here.key_file != there.key_file
                    || here.server_key != there.server_key,
                tr("its keys or its password"),
            ),
            (
                (&here.folder, &here.site, &here.site_folder)
                    != (&there.folder, &there.site, &there.site_folder),
                tr("its web address or its folders"),
            ),
            (here.allowed != there.allowed, tr("the room it has")),
            (
                backups(&one) != backups(&other),
                tr("the settings of its backup"),
            ),
            (
                passphrases(&one) != passphrases(&other),
                tr("the passphrase of its backup"),
            ),
        ];
        by.into_iter()
            .filter_map(|(differs, what)| differs.then_some(what))
            .collect()
    }

    /// Whether it signs in with an SSH key whose file is not here: the file
    /// of the accounts only says where it was.
    pub fn lacks_its_key_file(&self) -> bool {
        !self.account.key_file.is_empty() && !Path::new(&self.account.key_file).is_file()
    }
}

/// Puts each account with its secrets, asked from `secret` and, for a backup,
/// from `passphrase`.
pub fn gather(
    accounts: Vec<Account>,
    storages: Vec<Storage>,
    secret: impl Fn(&Account) -> Result<Option<String>, String>,
    passphrase: impl Fn(u32) -> Result<Option<String>, String>,
) -> Result<Vec<Carried>, String> {
    let carried = accounts.into_iter().map(|account| {
        let on_it = storages.iter().filter(|one| one.account.id == account.id);
        Ok(Carried {
            secret: secret(&account)?,
            backups: on_it
                .map(|storage| Ok((storage.clone(), passphrase(storage.id)?)))
                .collect::<Result<_, String>>()?,
            account,
        })
    });
    carried.collect()
}

fn secret_name(account: u32) -> String {
    format!("account-{account}")
}

fn passphrase_name(storage: u32) -> String {
    format!("storage-{storage}")
}

/// The file of these accounts. `settings` is what [`Settings`] says of them.
pub fn written(settings: &str, accounts: &[Carried], password: &str) -> Result<Vec<u8>, String> {
    let mut secrets = BTreeMap::new();
    for one in accounts {
        if let Some(secret) = &one.secret {
            secrets.insert(secret_name(one.account.id), secret);
        }
        for (storage, passphrase) in &one.backups {
            if let Some(passphrase) = passphrase {
                secrets.insert(passphrase_name(storage.id), passphrase);
            }
        }
    }
    let text = json!({
        "what": WHAT,
        "version": VERSION,
        "settings": settings,
        "secrets": secrets,
    });
    seal(text.to_string().as_bytes(), password).map_err(|error| error.to_string())
}

/// The accounts of a file, or why they cannot be read.
pub fn read(file: &[u8], password: &str) -> Result<Vec<Carried>, String> {
    let another = || tr("This file does not hold accounts exported by rangée.");
    let text = unseal(file, password).map_err(|error| match error {
        Error::WrongPassphrase => tr("This password does not open the file."),
        _ => another(),
    })?;
    let told: Value = serde_json::from_slice(&text).map_err(|_| another())?;
    if told["what"] != WHAT {
        return Err(another());
    }
    if told["version"] != VERSION {
        return Err(tr(
            "This file was made by a newer version of rangée: update this one first.",
        ));
    }
    let settings = told["settings"].as_str().ok_or_else(another)?;
    let settings = Settings::of_accounts(settings).map_err(|error| error.to_string())?;
    let secret = |name: String| Ok(told["secrets"][name].as_str().map(str::to_string));
    gather(
        settings.accounts(),
        settings.storages(),
        |account| secret(secret_name(account.id)),
        |storage| secret(passphrase_name(storage)),
    )
}

/// The accounts of a file beside those that are here.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Compared {
    pub new: Vec<Carried>,
    /// Here already, all the same.
    pub same: Vec<Carried>,
    /// Here already with something else, and what that is.
    pub different: Vec<(Carried, Vec<String>)>,
}

pub fn compare(there: Vec<Carried>, here: &[Carried]) -> Compared {
    let mut compared = Compared::default();
    for one in there {
        let double = here
            .iter()
            .find(|known| known.account.is_same_place(&one.account));
        match double.map(|known| known.differs_by(&one)) {
            None => compared.new.push(one),
            Some(by) if by.is_empty() => compared.same.push(one),
            Some(by) => compared.different.push((one, by)),
        }
    }
    compared
}

/// Adds accounts, each in place of the one of the same place if there is one,
/// and returns what the keyring is then to keep: until it does, they are said
/// to lack it. A backup that only this computer has stays.
pub fn take_in(settings: &Settings, accounts: Vec<Carried>) -> Result<Vec<ToKeep>, glib::Error> {
    let mut to_keep = Vec::new();
    for one in accounts {
        let mut known = settings.accounts().into_iter();
        let known = known.find(|known| known.is_same_place(&one.account));
        let known = known.unwrap_or_default();
        let account = settings.keep_account(&Account {
            id: known.id,
            kept_under: known.kept_under,
            secret_saved: known.secret_saved && one.secret.is_none(),
            ..one.account
        })?;
        if let Some(secret) = one.secret {
            to_keep.push(ToKeep {
                of: Of::Account {
                    id: account.id,
                    kept_under: account.kept_under.clone(),
                },
                secret,
            });
        }
        for (storage, passphrase) in one.backups {
            let mut known = settings.backups_on(account.id).into_iter();
            let known = known.find(|known| known.folder == storage.folder);
            let (id, had_one) = match known {
                Some(known) => (known.id, known.passphrase_saved),
                None => (settings.add_storage(&account)?, false),
            };
            settings.keep_storage(&Storage {
                id,
                account: account.clone(),
                passphrase_saved: had_one && passphrase.is_none(),
                lacking: None,
                unfinished: None,
                ..storage
            })?;
            if let Some(secret) = passphrase {
                let of = Of::Backup(id);
                to_keep.push(ToKeep { of, secret });
            }
        }
    }
    Ok(to_keep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Kind;
    use crate::settings::tests::settings_with;

    const PASSWORD: &str = "four plain words here";

    fn account(kind: Kind, address: &str, user: &str) -> Account {
        Account {
            kind,
            address: address.to_string(),
            user: user.to_string(),
            secret_saved: true,
            ..Account::default()
        }
    }

    /// A computer with an account of a server that a backup goes to, and one
    /// of a service.
    fn filled(dir: &Path) -> Settings {
        let settings = settings_with("[rangee]\ntheme=dark\n", dir);
        let server = account(Kind::Sftp, "ftp.example.org", "me");
        let server = settings.keep_account(&server).unwrap();
        let id = settings.add_storage(&server).unwrap();
        settings
            .keep_storage(&Storage {
                folder: "backup; of = mine".to_string(),
                price: "0.5".to_string(),
                passphrase_saved: true,
                lacking: Some(3),
                ..settings.storage(id).unwrap()
            })
            .unwrap();
        settings
            .keep_account(&account(Kind::Pixelfed, "https://pix.example", "me"))
            .unwrap();
        settings
    }

    /// What the keyring would say: each secret names what it opens.
    fn of(settings: &Settings) -> Vec<Carried> {
        gather(
            settings.accounts(),
            settings.storages(),
            |account| Ok(Some(format!("key\nof {}", account.address))),
            |id| Ok(Some(format!("words of {id}"))),
        )
        .unwrap()
    }

    fn file_of(settings: &Settings) -> Vec<u8> {
        let text = settings.accounts_as_text().unwrap();
        assert!(!text.contains("theme"), "only the accounts are told");
        written(&text, &of(settings), PASSWORD).unwrap()
    }

    #[test]
    fn accounts_go_to_another_computer_with_their_secrets_and_their_backups() {
        let (one, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let first = filled(one.path());
        let file = file_of(&first);
        let there = read(&file, PASSWORD).unwrap();
        assert_eq!(there, of(&first));

        // The numbers are already taken there.
        let second = settings_with("", other.path());
        let mine = account(Kind::S3, "s3.example", "");
        second.keep_account(&mine).unwrap();
        let compared = compare(there, &of(&second));
        assert_eq!((compared.same.len(), compared.different.len()), (0, 0));
        let to_keep = take_in(&second, compared.new).unwrap();
        let accounts = second.accounts();
        let called: Vec<&str> = accounts.iter().map(|one| one.address.as_str()).collect();
        assert_eq!(
            called,
            ["s3.example", "ftp.example.org", "https://pix.example"]
        );
        // Nothing is said to be in the keyring before it is.
        assert!(!accounts[1].secret_saved && !accounts[2].secret_saved);
        let [storage] = &second.storages()[..] else {
            panic!("one backup came");
        };
        assert_eq!(storage.account.id, accounts[1].id);
        assert_eq!(storage.folder, "backup; of = mine");
        assert_eq!((storage.price.as_str(), storage.lacking), ("0.5", None));
        assert!(!storage.passphrase_saved);
        let told: Vec<(&Of, &str)> = to_keep
            .iter()
            .map(|one| (&one.of, one.secret.as_str()))
            .collect();
        let account_of = |at: usize| Of::Account {
            id: accounts[at].id,
            kept_under: format!("account-{}", accounts[at].id),
        };
        assert_eq!(
            told,
            [
                (&account_of(1), "key\nof ftp.example.org"),
                (&Of::Backup(storage.id), "words of 1"),
                (&account_of(2), "key\nof https://pix.example"),
            ]
        );
    }

    #[test]
    fn the_same_accounts_change_nothing_and_others_say_what_differs() {
        let dir = tempfile::tempdir().unwrap();
        let settings = filled(dir.path());
        let here = of(&settings);
        let mut there = read(&file_of(&settings), PASSWORD).unwrap();
        let compared = compare(there.clone(), &here);
        assert_eq!(compared.same.len(), 2);
        assert!(compared.new.is_empty() && compared.different.is_empty());

        there[0].backups[0].1 = Some("other words".to_string());
        there[1].secret = Some("another key".to_string());
        let compared = compare(there, &here);
        let by: Vec<&[String]> = compared.different.iter().map(|(_, by)| &by[..]).collect();
        assert_eq!(
            by,
            [
                ["the passphrase of its backup".to_string()],
                ["its keys or its password".to_string()]
            ]
        );

        // Taken, it is put in place of the one here.
        let (ids, before) = (settings.accounts(), settings.storages());
        let taken = compared.different.into_iter().map(|(one, _)| one).collect();
        let to_keep = take_in(&settings, taken).unwrap();
        assert_eq!(to_keep.len(), 3);
        let now = settings.accounts();
        assert_eq!(now.len(), 2);
        assert!(
            now.iter()
                .zip(&ids)
                .all(|(now, was)| { (now.id, &now.kept_under) == (was.id, &was.kept_under) })
        );
        assert_eq!(settings.storages().len(), 1);
        assert_eq!(settings.storages()[0].id, before[0].id);
    }

    #[test]
    fn what_has_no_secret_in_the_file_keeps_the_one_here() {
        let dir = tempfile::tempdir().unwrap();
        let settings = filled(dir.path());
        let mut there = of(&settings);
        for one in &mut there {
            one.secret = None;
            one.backups.iter_mut().for_each(|backup| backup.1 = None);
        }
        assert_eq!(take_in(&settings, there).unwrap(), []);
        assert!(settings.accounts().iter().all(|one| one.secret_saved));
        assert!(settings.storages()[0].passphrase_saved);
    }

    #[test]
    fn another_password_or_another_file_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let file = file_of(&filled(dir.path()));
        assert!(!String::from_utf8_lossy(&file).contains("example.org"));
        let why = |file: &[u8], password| read(file, password).unwrap_err();
        assert!(why(&file, "four plain words").contains("password"));
        assert!(why(b"[rangee]", PASSWORD).contains("does not hold accounts"));
        let other = seal(b"{}", PASSWORD).unwrap();
        assert!(why(&other, PASSWORD).contains("does not hold accounts"));
        let newer = seal(br#"{"what":"rangee-accounts","version":2}"#, PASSWORD).unwrap();
        assert!(why(&newer, PASSWORD).contains("newer version"));
    }

    #[test]
    fn a_keyring_that_does_not_answer_stops_the_export() {
        let dir = tempfile::tempdir().unwrap();
        let settings = filled(dir.path());
        let gathered = gather(
            settings.accounts(),
            settings.storages(),
            |_| Ok(None),
            |_| Err("locked".to_string()),
        );
        assert_eq!(gathered, Err("locked".to_string()));
    }
}
