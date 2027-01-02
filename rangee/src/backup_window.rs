//! The window that adds a backup: first where it goes, then only what that
//! place needs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib;

use crate::account_window::Then;
use crate::accounts::{Account, Kind};
use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::online_backup::{PassphraseFields, folder_field, read_back};
use crate::window::{close_on_escape, left_label};

const WIDTH: i32 = 720;
const HEIGHT: i32 = 560;
const WHERE: &str = "where";
const PASSPHRASE: &str = "passphrase";
/// The folder of a server, until the user types another one.
const USUAL_FOLDER: &str = "rangee-backup";

/// What a disk or a network folder holds, and what goes to an account.
fn about_files() -> String {
    tr("Ordinary files: any program opens them")
}

fn about_encrypted() -> String {
    tr("Encrypted on your computer before it leaves")
}

/// Where a backup can go.
#[derive(Clone)]
enum Goes {
    /// A folder on another disk, or on the network.
    Folder,
    To(Box<Account>),
    ToNewAccount,
}

/// The places that are offered: the accounts of `used` have the backups
/// already.
fn offered(accounts: &[Account], used: &[u32]) -> Vec<Goes> {
    let accounts = accounts
        .iter()
        .filter(|account| account.kind.holds_files() && !used.contains(&account.id))
        .map(|account| Goes::To(Box::new(account.clone())));
    let mut all = vec![Goes::Folder];
    all.extend(accounts);
    all.push(Goes::ToNewAccount);
    all
}

/// Its name, and what is said of it.
fn words(goes: &Goes) -> (String, String) {
    match goes {
        Goes::Folder => (
            tr("A disk or a network folder"),
            format!(
                "{}. {}",
                tr("An empty folder on another disk or on a NAS"),
                about_files()
            ),
        ),
        Goes::To(account) => {
            let mut about = format!("{}. {}", account.kind.name(), about_encrypted());
            if account.kind == Kind::Ftp {
                about = format!(
                    "{about}. {}",
                    tr("Others on the way can read the password of the server, not your photos")
                );
            }
            (account.called(), about)
        }
        Goes::ToNewAccount => (
            tr("A new account"),
            format!(
                "{}. {}",
                tr("Your own S3 storage, or your server by SFTP, FTPS or FTP"),
                about_encrypted()
            ),
        ),
    }
}

fn row(goes: &Goes) -> gtk::ListBoxRow {
    let (name, about) = words(goes);
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 3);
    texts.set_margin_top(10);
    texts.set_margin_bottom(10);
    texts.set_margin_start(12);
    texts.set_margin_end(12);
    texts.append(&left_label(&name, Some("heading")));
    texts.append(&left_label(&about, None));
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&texts));
    row.update_property(&[gtk::accessible::Property::Label(&name)]);
    row
}

struct BackupWindow {
    window: adw::Window,
    sender: Sender<Message>,
    pages: gtk::Stack,
    list: gtk::ListBox,
    offered: Vec<Goes>,
    title: gtk::Label,
    about: gtk::Label,
    /// Asked of a server only.
    of_server: gtk::Box,
    folder: gtk::Entry,
    passphrase: PassphraseFields,
    back: gtk::Button,
    next: gtk::Button,
    /// The account whose passphrase is asked.
    account: Cell<Option<u32>>,
}

/// Opens the window; on the passphrase of the account `to`, when that one is
/// chosen already.
pub fn open(
    parent: &impl IsA<gtk::Window>,
    sender: &Sender<Message>,
    accounts: &[Account],
    used: &[u32],
    to: Option<&Account>,
) {
    let offered = offered(accounts, used);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Browse);
    list.set_activate_on_single_click(false);
    list.set_valign(gtk::Align::Start);
    list.add_css_class("boxed-list");
    for goes in &offered {
        list.append(&row(goes));
    }
    let passphrase = PassphraseFields::new();
    let warning = left_label(
        &tr(
            "Write it on paper and keep it away from your computer. Without it nobody can open the backup, not even you: nothing can replace it.",
        ),
        Some("warning"),
    );
    let folder = folder_field();
    folder.set_text(USUAL_FOLDER);
    let of_server = gtk::Box::new(gtk::Orientation::Vertical, 6);
    of_server.append(&left_label(&tr("Folder on the server"), Some("caption")));
    of_server.append(&folder);
    of_server.append(&left_label(&read_back(), None));
    let asked = gtk::Box::new(gtk::Orientation::Vertical, 12);
    asked.append(&of_server);
    asked.append(&passphrase.root);
    asked.append(&warning);
    let pages = gtk::Stack::new();
    pages.set_vhomogeneous(false);
    pages.add_named(&list, Some(WHERE));
    pages.add_named(&asked, Some(PASSPHRASE));

    let pressed = |icon: &str, words: &str, tooltip: &str| {
        let button = gtk::Button::new();
        dress_in_full(&button, icon, words);
        button.set_tooltip_text(Some(tooltip));
        button
    };
    let cancel = pressed(
        "window-close-symbolic",
        &tr("Cancel"),
        &tr("Close this window. No backup is added"),
    );
    let back = pressed(
        "go-previous-symbolic",
        &tr("Back"),
        &tr("Choose another place for the backup"),
    );
    let next = gtk::Button::new();
    let apart = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    apart.set_hexpand(true);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&cancel);
    buttons.append(&apart);
    buttons.append(&back);
    buttons.append(&next);

    let title = left_label("", Some("title-3"));
    let about = left_label("", None);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.append(&title);
    content.append(&about);
    content.append(&pages);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
    scrolled.set_child(Some(&content));
    scrolled.set_vexpand(true);
    let below = gtk::Box::new(gtk::Orientation::Vertical, 0);
    below.append(&buttons);
    for side in [&content, &below] {
        side.set_margin_top(12);
        side.set_margin_bottom(18);
        side.set_margin_start(24);
        side.set_margin_end(24);
    }
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scrolled));
    view.add_bottom_bar(&below);
    let window = adw::Window::builder()
        .title(tr("Add a backup"))
        .transient_for(parent)
        .modal(true)
        .default_width(WIDTH)
        .default_height(HEIGHT)
        .content(&view)
        .build();
    window.set_default_widget(Some(&next));
    close_on_escape(window.upcast_ref());
    let closed = window.clone();
    cancel.connect_clicked(move |_| closed.close());

    let this = Rc::new(BackupWindow {
        window,
        sender: sender.clone(),
        pages,
        list,
        offered,
        title,
        about,
        of_server,
        folder,
        passphrase,
        back,
        next,
        account: Cell::new(None),
    });
    this.listen();
    match to {
        Some(account) => this.ask_passphrase(account),
        None => this.ask_where(),
    }
    this.window.present();
}

impl BackupWindow {
    fn listen(self: &Rc<Self>) {
        let this = Rc::downgrade(self);
        self.back.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.ask_where();
            }
        });
        let this = Rc::downgrade(self);
        self.next.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.go_on();
            }
        });
        let this = Rc::downgrade(self);
        self.list.connect_row_activated(move |_, _| {
            if let Some(this) = this.upgrade() {
                this.go_on();
            }
        });
        let this = Rc::downgrade(self);
        self.passphrase.connect_changed(move || {
            if let Some(this) = this.upgrade() {
                this.allow_next();
            }
        });
        let this = Rc::downgrade(self);
        self.folder.connect_changed(move |_| {
            if let Some(this) = this.upgrade() {
                this.allow_next();
            }
        });
        // The buttons only know the window weakly: this keeps it until it is
        // closed.
        let kept = RefCell::new(Some(self.clone()));
        self.window.connect_close_request(move |_| {
            kept.take();
            glib::Propagation::Proceed
        });
    }

    fn folder(&self) -> String {
        match self.of_server.get_visible() {
            true => self.folder.text().trim().to_string(),
            false => String::new(),
        }
    }

    fn is_filled(&self) -> bool {
        let has_folder = !self.of_server.get_visible() || !self.folder().is_empty();
        has_folder && self.passphrase.wrong().is_none()
    }

    fn allow_next(&self) {
        let waits = self.account.get().is_some() && !self.is_filled();
        self.next.set_sensitive(!waits);
    }

    fn dress_next(&self, icon: &str, words: &str, tooltip: &str) {
        dress_in_full(&self.next, icon, words);
        self.next.set_tooltip_text(Some(tooltip));
    }

    fn ask_where(&self) {
        self.account.set(None);
        self.title.set_text(&tr("Where does this backup go?"));
        self.about.set_text(&tr(
            "You can have several backups, each with its own albums.",
        ));
        self.back.set_visible(false);
        self.pages.set_visible_child_name(WHERE);
        self.dress_next(
            "go-next-symbolic",
            &tr("Next"),
            &tr("Go on to what this place needs"),
        );
        self.allow_next();
        let row = self
            .list
            .selected_row()
            .or_else(|| self.list.row_at_index(0));
        if let Some(row) = row {
            self.list.select_row(Some(&row));
            row.grab_focus();
        }
    }

    fn ask_passphrase(&self, account: &Account) {
        self.account.set(Some(account.id));
        self.title.set_text(&account.called());
        self.about.set_text(&tr(
            "Choose a passphrase and type it twice, or have it generated. It locks the backup. If this account already holds a backup of these photos, type the passphrase of that one.",
        ));
        self.of_server.set_visible(account.kind.way().is_some());
        self.passphrase.is_for(&account.called(), None);
        self.back.set_visible(true);
        self.pages.set_visible_child_name(PASSPHRASE);
        self.dress_next(
            "object-select-symbolic",
            &tr("Add this backup"),
            &tr("Begin the backup with this passphrase, or open the one that is there"),
        );
        self.allow_next();
        self.passphrase.first.grab_focus();
    }

    fn go_on(&self) {
        if let Some(account) = self.account.get() {
            if self.is_filled() {
                let folder = self.folder();
                let passphrase = self.passphrase.first.text().to_string();
                self.window.close();
                post(
                    &self.sender,
                    Message::AddStorage {
                        account,
                        folder,
                        passphrase,
                    },
                );
            }
            return;
        }
        let chosen = self.list.selected_row().map(|row| row.index() as usize);
        let Some(goes) = chosen.and_then(|at| self.offered.get(at)) else {
            return;
        };
        match goes {
            Goes::Folder => {
                self.window.close();
                post(&self.sender, Message::MakeCopy);
            }
            Goes::To(account) => self.ask_passphrase(account),
            Goes::ToNewAccount => {
                self.window.close();
                post(&self.sender, Message::AddAccount(Then::BackUp));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_goes_to_a_folder_or_to_an_account_that_has_none() {
        let account = |id, kind| Account {
            id,
            kind,
            address: format!("place-{id}"),
            ..Account::default()
        };
        let accounts = [
            account(1, Kind::S3),
            account(2, Kind::S3),
            account(3, Kind::Sftp),
            account(4, Kind::Immich),
        ];
        let told: Vec<String> = offered(&accounts, &[1])
            .iter()
            .map(|goes| words(goes).0)
            .collect();
        assert_eq!(
            told,
            [
                "A disk or a network folder",
                &accounts[1].called(),
                "place-3",
                "A new account",
            ]
        );
    }
}
