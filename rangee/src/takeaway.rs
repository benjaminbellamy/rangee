//! Two buttons that take a passphrase away from rangée: to the clipboard, or
//! to a text file.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::gettext as tr;
use gtk::gio;
use gtk::glib;

use crate::button_face::dress_in_full;
use crate::online_backup::{note, say};
use crate::tasks;

const COPY_ICON: &str = "edit-copy-symbolic";
/// How long the button that copies says that it did.
const COPIED_SHOWN: Duration = Duration::from_secs(2);

/// Where the passphrase is found.
#[derive(Clone)]
pub enum Source {
    /// On the screen.
    Shown(String),
    /// In the keyring, for the storage of this number.
    Kept(u32),
}

impl Source {
    async fn read(self) -> Result<String, String> {
        match self {
            Source::Shown(words) => Ok(words),
            Source::Kept(id) => gio::spawn_blocking(move || tasks::passphrase_kept(id))
                .await
                .unwrap_or_else(|_| Err(tr("The keyring does not answer"))),
        }
    }
}

/// What the text file says. The passphrase is alone on its line.
fn told_in_file(storage: &str, passphrase: &str) -> String {
    format!(
        "{}\n{storage}\n\n{passphrase}\n\n{}\n",
        tr("Passphrase of the online backup of rangée"),
        tr(
            "Whoever has these words and the keys of the storage can open the backup. Without these words nobody can. Keep them away from the computer.",
        )
    )
}

pub struct Takeaway {
    pub root: gtk::Box,
    said: gtk::Label,
    source: RefCell<Option<Source>>,
    /// The name of the storage the passphrase is for.
    storage: RefCell<String>,
    /// Set again by each copy: only the last one brings the icon back.
    copies: Cell<u32>,
}

impl Takeaway {
    pub fn new() -> Rc<Takeaway> {
        let copy = gtk::Button::new();
        dress_in_full(&copy, COPY_ICON, &tr("Copy"));
        copy.set_tooltip_text(Some(&tr(
            "Copy the passphrase, to paste it in a password manager for example",
        )));
        let save = gtk::Button::new();
        dress_in_full(&save, "document-save-symbolic", &tr("Save as text…"));
        save.set_tooltip_text(Some(&tr(
            "Save the passphrase in a text file, to print it or to keep it on a USB stick. Anybody can read this file: do not leave it on your computer",
        )));
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&copy);
        buttons.append(&save);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.set_visible(false);
        root.append(&buttons);
        let said = note();
        root.append(&said);
        let takeaway = Rc::new(Takeaway {
            root,
            said,
            source: RefCell::default(),
            storage: RefCell::default(),
            copies: Cell::new(0),
        });
        let of = Rc::downgrade(&takeaway);
        copy.connect_clicked(move |copy| {
            if let Some(takeaway) = of.upgrade() {
                glib::spawn_future_local(takeaway.copy(copy.clone()));
            }
        });
        let of = Rc::downgrade(&takeaway);
        save.connect_clicked(move |_| {
            if let Some(takeaway) = of.upgrade() {
                glib::spawn_future_local(takeaway.save());
            }
        });
        takeaway
    }

    /// Offers a passphrase, or hides the buttons when there is none.
    pub fn offer(&self, source: Option<Source>) {
        self.root.set_visible(source.is_some());
        self.source.replace(source);
        say(&self.said, "");
    }

    /// Says which storage the passphrase is for.
    pub fn is_for(&self, storage: &str) {
        self.storage.replace(storage.to_string());
    }

    async fn words(&self) -> Option<String> {
        let source = self.source.borrow().clone()?;
        match source.read().await {
            Ok(words) => Some(words),
            Err(error) => {
                say(&self.said, &error);
                None
            }
        }
    }

    async fn copy(self: Rc<Self>, button: gtk::Button) {
        let Some(words) = self.words().await else {
            return;
        };
        button.clipboard().set_text(&words);
        dress_in_full(&button, "object-select-symbolic", &tr("Copied"));
        let copy = self.copies.get() + 1;
        self.copies.set(copy);
        glib::timeout_future(COPIED_SHOWN).await;
        if self.copies.get() == copy {
            dress_in_full(&button, COPY_ICON, &tr("Copy"));
        }
    }

    async fn save(self: Rc<Self>) {
        let Some(words) = self.words().await else {
            return;
        };
        let storage = self.storage.borrow().clone();
        let dialog = gtk::FileDialog::builder()
            .title(tr("Save the passphrase"))
            .initial_name(format!("{}.txt", tr("rangée passphrase")))
            .modal(true)
            .build();
        let window = self.root.root().and_downcast::<gtk::Window>();
        // An error here is the user closing the dialog.
        let Ok(file) = dialog.save_future(window.as_ref()).await else {
            return;
        };
        let text = told_in_file(&storage, &words);
        // Private: the other users of this computer cannot read it.
        let saved = file
            .replace_contents_future(text, None, false, gio::FileCreateFlags::PRIVATE)
            .await;
        let name = file.parse_name();
        say(
            &self.said,
            &match saved {
                Ok(_) => tr("Saved in {}. Do not leave it on your computer.").replace("{}", &name),
                Err((_, error)) => format!("{name}: {error}"),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_has_the_passphrase_alone_on_a_line_and_its_storage() {
        let text = told_in_file("photos (s3.example)", "six words of my own choice");
        assert!(
            text.lines()
                .any(|line| line == "six words of my own choice")
        );
        assert!(text.lines().any(|line| line == "photos (s3.example)"));
    }
}
