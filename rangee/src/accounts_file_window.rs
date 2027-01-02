//! The windows that write the accounts in a file for another computer, and
//! that read such a file.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};

use crate::accounts::Account;
use crate::accounts_file::{self, Carried, Compared};
use crate::button_face::dress_in_full;
use crate::keyring;
use crate::message::{Message, post};
use crate::online_backup::{note, say, secret_field};
use crate::settings::{Settings, Storage};
use crate::tasks::passphrase_if_any;
use crate::window::{block_spinner, close_on_escape, left_label};

/// Whoever has the file can try passwords for as long as they like.
const SHORTEST: usize = 8;
/// The height of the list of accounts, past which it scrolls.
const TALLEST: i32 = 560;

/// A window with a column, what waits and what went wrong, and its button.
struct Sheet {
    window: gtk::Window,
    column: gtk::Box,
    waiting: gtk::Box,
    trouble: gtk::Label,
    button: gtk::Button,
}

impl Sheet {
    fn new(parent: &impl IsA<gtk::Window>, title: &str, waits_for: &str) -> Sheet {
        let window = gtk::Window::new();
        window.set_title(Some(title));
        window.set_transient_for(Some(parent));
        window.set_modal(true);
        window.set_default_size(620, -1);
        close_on_escape(&window);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        waiting.append(&block_spinner(24));
        waiting.append(&left_label(waits_for, None));
        waiting.set_visible(false);
        let trouble = note();
        trouble.add_css_class("error");
        trouble.set_selectable(true);
        let button = gtk::Button::new();
        button.set_halign(gtk::Align::End);
        button.add_css_class("suggested-action");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        for side in [
            gtk::Widget::set_margin_top,
            gtk::Widget::set_margin_bottom,
            gtk::Widget::set_margin_start,
            gtk::Widget::set_margin_end,
        ] {
            side(content.upcast_ref(), 24);
        }
        content.append(&column);
        content.append(&waiting);
        content.append(&trouble);
        content.append(&button);
        window.set_child(Some(&content));
        Sheet {
            window,
            column,
            waiting,
            trouble,
            button,
        }
    }

    fn wait(&self, waits: bool) {
        self.waiting.set_visible(waits);
        self.button.set_sensitive(!waits);
        if waits {
            say(&self.trouble, "");
        }
    }
}

/// The accounts that are here with their secrets. It waits for the keyring.
fn here(accounts: Vec<Account>, storages: Vec<Storage>) -> Result<Vec<Carried>, String> {
    let told = accounts_file::gather(
        accounts,
        storages,
        |account| keyring::key_of(&account.kept_under),
        passphrase_if_any,
    );
    told.map_err(|error| format!("{}: {error}", tr("The keyring does not answer")))
}

/// Why this password cannot be used, if it cannot.
fn refused(password: &str, again: &str) -> Option<String> {
    if password.chars().count() < SHORTEST {
        let least = tr("The master password needs at least {} characters.");
        Some(least.replace("{}", &SHORTEST.to_string()))
    } else if password != again {
        Some(tr("The two passwords are not the same."))
    } else {
        None
    }
}

/// Opens the window that writes the accounts in a file.
pub fn export(parent: &impl IsA<gtk::Window>, sender: &Sender<Message>, settings: &Settings) {
    let accounts = settings.accounts();
    if accounts.is_empty() {
        return post(
            sender,
            Message::Notice(tr("There is no account to export yet.")),
        );
    }
    let sheet = Sheet::new(
        parent,
        &tr("Export the accounts"),
        &tr("Encrypting the accounts…"),
    );
    let column = &sheet.column;
    column.append(&left_label(&tr(
        "This makes one file with all your accounts: their keys, their passwords, and the passphrases of your backups. Import it on your other computer.",
    ), None));
    column.append(&left_label(&tr(
        "The master password you choose here encrypts it. If you forget it, nobody can open the file. Anyone who has both can use your accounts.",
    ), None));
    if accounts.iter().any(|account| !account.key_file.is_empty()) {
        column.append(&left_label(
            &tr("The files of your SSH keys are not in it: copy them yourself."),
            None,
        ));
    }
    let password = secret_field(
        column,
        &tr("Master password"),
        &tr(
            "Choose a long one, such as a few words: whoever finds the file can try as many passwords as they like",
        ),
    );
    let again = secret_field(
        column,
        &tr("The same password again"),
        &tr("A mistake in typing would lock the file for good"),
    );
    dress_in_full(
        &sheet.button,
        "document-save-symbolic",
        &tr("Save the file…"),
    );
    sheet.button.set_tooltip_text(Some(&tr(
        "Choose where the file goes, for example a USB stick for your new laptop",
    )));
    let text = settings.accounts_as_text();
    let storages = settings.storages();
    let sheet = Rc::new(sheet);
    let (shown, sender) = (sheet.clone(), sender.clone());
    sheet.button.connect_clicked(move |_| {
        let typed = password.text().to_string();
        if let Some(why) = refused(&typed, &again.text()) {
            return say(&shown.trouble, &why);
        }
        let text = match &text {
            Ok(text) => text.clone(),
            Err(error) => return say(&shown.trouble, &error.to_string()),
        };
        let (accounts, storages) = (accounts.clone(), storages.clone());
        let make = move || {
            let carried = here(accounts, storages)?;
            accounts_file::written(&text, &carried, &typed)
        };
        glib::spawn_future_local(save(shown.clone(), sender.clone(), make));
    });
    sheet.window.present();
}

/// Asks where the file goes, makes it and writes it there.
async fn save(
    sheet: Rc<Sheet>,
    sender: Sender<Message>,
    make: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
) {
    let day = chrono::Local::now().format("%Y%m%d");
    let dialog = gtk::FileDialog::builder()
        .title(tr("Export the accounts"))
        .initial_name(format!("rangee-accounts-{day}.age"))
        .modal(true)
        .build();
    // An error here is the user closing the dialog.
    let Ok(file) = dialog.save_future(Some(&sheet.window)).await else {
        return;
    };
    sheet.wait(true);
    let made = gio::spawn_blocking(make)
        .await
        .expect("encrypting does not panic");
    let to = file.parse_name();
    let done = match made {
        Ok(bytes) => {
            // Nobody else of this computer has to read it.
            let flags = gio::FileCreateFlags::PRIVATE;
            let written = file.replace_contents_future(bytes, None, false, flags);
            written
                .await
                .map(|_| ())
                .map_err(|(_, error)| format!("{to}: {error}"))
        }
        Err(why) => Err(why),
    };
    sheet.wait(false);
    match done {
        Ok(()) => {
            sheet.window.close();
            let saved = tr("Your accounts are saved in {}").replace("{}", &to);
            post(&sender, Message::Notice(saved));
        }
        Err(why) => say(&sheet.trouble, &why),
    }
}

/// Asks for a file of accounts, then opens the window that reads it.
pub fn import(
    parent: &(impl IsA<gtk::Window> + Clone),
    sender: &Sender<Message>,
    settings: &Settings,
) {
    let dialog = gtk::FileDialog::builder()
        .title(tr("Import accounts"))
        .modal(true)
        .build();
    let (parent, sender) = (parent.clone(), sender.clone());
    let known = (settings.accounts(), settings.storages());
    glib::spawn_future_local(async move {
        // An error here is the user closing the dialog.
        let Ok(file) = dialog.open_future(Some(&parent)).await else {
            return;
        };
        match file.load_contents_future().await {
            Ok((bytes, _)) => ask_password(&parent, &sender, bytes.to_vec(), known),
            Err(error) => {
                let said = format!("{}: {error}", file.parse_name());
                post(&sender, Message::Notice(said));
            }
        }
    });
}

fn ask_password(
    parent: &impl IsA<gtk::Window>,
    sender: &Sender<Message>,
    file: Vec<u8>,
    (accounts, storages): (Vec<Account>, Vec<Storage>),
) {
    let sheet = Rc::new(Sheet::new(
        parent,
        &tr("Import accounts"),
        &tr("Opening the file…"),
    ));
    let password = secret_field(
        &sheet.column,
        &tr("Master password"),
        &tr("The one you chose when you exported the accounts"),
    );
    dress_in_full(
        &sheet.button,
        "document-open-symbolic",
        &tr("Open the file"),
    );
    sheet.button.set_tooltip_text(Some(&tr(
        "See which accounts it holds. Nothing is imported yet",
    )));
    let button = sheet.button.clone();
    password.connect_activate(move |_| button.emit_clicked());
    let opened = Rc::new(RefCell::new(None));
    let (shown, sender, choices) = (sheet.clone(), sender.clone(), opened.clone());
    sheet.button.connect_clicked(move |_| {
        // The same button opens the file, then imports what was chosen.
        if let Some(choices) = choices.take() {
            let Choices { mut wanted, asked } = choices;
            let chosen = asked.into_iter().filter(|(takes, _)| takes.is_active());
            wanted.extend(chosen.map(|(_, one)| one));
            shown.window.close();
            if !wanted.is_empty() {
                post(&sender, Message::TakeAccounts(wanted));
            }
            return;
        }
        let (file, typed) = (file.clone(), password.text().to_string());
        let (accounts, storages) = (accounts.clone(), storages.clone());
        let (shown, choices) = (shown.clone(), choices.clone());
        shown.wait(true);
        glib::spawn_future_local(async move {
            let read = move || {
                let there = accounts_file::read(&file, &typed)?;
                Ok(accounts_file::compare(there, &here(accounts, storages)?))
            };
            let read: Result<Compared, String> = gio::spawn_blocking(read)
                .await
                .expect("reading the file does not panic");
            shown.wait(false);
            match read {
                Ok(compared) => {
                    choices.replace(Some(shown.show(compared)));
                }
                Err(why) => say(&shown.trouble, &why),
            }
        });
    });
    sheet.window.present();
}

/// What is to be imported, and what is if it is ticked.
struct Choices {
    wanted: Vec<Carried>,
    asked: Vec<(gtk::CheckButton, Carried)>,
}

impl Sheet {
    /// Shows what the file has in place of the field of the password.
    fn show(&self, compared: Compared) -> Choices {
        while let Some(child) = self.column.first_child() {
            self.column.remove(&child);
        }
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let Compared {
            new,
            same,
            different,
        } = compared;
        let heading = |words: &str| {
            let heading = left_label(words, Some("heading"));
            heading.set_margin_top(6);
            list.append(&heading);
        };
        let names = |of: &[Carried]| {
            for one in of {
                let account = &one.account;
                let said = format!("{} ({})", account.called(), account.kind.name());
                list.append(&left_label(&said, None));
            }
        };
        if !new.is_empty() {
            heading(&ngettext(
                "This account will be added",
                "These accounts will be added",
                new.len() as u32,
            ));
            names(&new);
        }
        if !same.is_empty() {
            heading(&tr("Already on your computer, the same"));
            names(&same);
        }
        let mut asked = Vec::new();
        if !different.is_empty() {
            heading(&tr(
                "Already on your computer, but different: which one do you keep?",
            ));
        }
        for (one, by) in different {
            names(std::slice::from_ref(&one));
            let differs = format!("{} {}", tr("What differs:"), by.join(", "));
            list.append(&left_label(&differs, None));
            let mine = gtk::CheckButton::with_label(&tr("The one on your computer"));
            mine.set_tooltip_text(Some(&tr(
                "When you changed this account here after you made the file",
            )));
            mine.set_active(true);
            let other = gtk::CheckButton::with_label(&tr("The one in the file"));
            other.set_tooltip_text(Some(&tr(
                "When the other computer has the latest key or password. It takes the place of the one here",
            )));
            other.set_group(Some(&mine));
            let choice = gtk::Box::new(gtk::Orientation::Horizontal, 18);
            choice.set_margin_bottom(6);
            choice.append(&mine);
            choice.append(&other);
            list.append(&choice);
            asked.push((other, one));
        }
        // With many accounts, the button must stay on the screen. A window
        // that is shown only grows by what its content cannot do without.
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_overlay_scrolling(false);
        scroll.set_child(Some(&list));
        self.column.append(&scroll);
        let (_, height, _, _) = list.measure(gtk::Orientation::Vertical, self.column.width());
        scroll.set_min_content_height(height.min(TALLEST));
        if new.is_empty() && asked.is_empty() {
            dress_in_full(&self.button, "window-close-symbolic", &tr("Close"));
            self.button
                .set_tooltip_text(Some(&tr("You already have all these accounts")));
        } else {
            dress_in_full(&self.button, "document-open-symbolic", &tr("Import"));
            self.button.set_tooltip_text(Some(&tr(
                "Add these accounts to yours. Those you already have stay, unless you choose the other one above",
            )));
        }
        Choices { wanted: new, asked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_master_password_is_long_enough_and_typed_twice() {
        assert!(refused("seven77", "seven77").unwrap().contains('8'));
        assert!(refused("long enough", "long enouhg").is_some());
        assert_eq!(refused("éééééééé", "éééééééé"), None);
    }
}
