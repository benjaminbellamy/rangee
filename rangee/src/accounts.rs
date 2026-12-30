//! The accounts: how each place online is reached, whatever is done there.
//! The backup and the sharing say which of them they use.

use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use rangee_core::web_space::Way;

use crate::account_window::Then;
use crate::button_face::dress_in_full;
use crate::cost::ovh_region;
use crate::message::{Message, post};
use crate::setting_pages::{COMMONS, IMMICH, PIXELFED};
use crate::settings::Settings;
use crate::window::left_label;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    S3,
    Sftp,
    Ftps,
    Ftp,
    Immich,
    Pixelfed,
    Commons,
    /// Tells what the storages at OVH cost: no photo goes there.
    Ovh,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::S3,
        Kind::Sftp,
        Kind::Ftps,
        Kind::Ftp,
        Kind::Immich,
        Kind::Pixelfed,
        Kind::Commons,
        Kind::Ovh,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Kind::S3 => "s3",
            Kind::Sftp => "sftp",
            Kind::Ftps => "ftps",
            Kind::Ftp => "ftp",
            Kind::Immich => rangee_core::immich::NAME,
            Kind::Pixelfed => rangee_core::pixelfed::NAME,
            Kind::Commons => rangee_core::commons::NAME,
            Kind::Ovh => "ovh",
        }
    }

    pub fn parse(code: &str) -> Kind {
        let mut kinds = Kind::ALL.into_iter();
        kinds.find(|kind| kind.code() == code).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::S3 => "S3",
            Kind::Sftp => "SFTP",
            Kind::Ftps => "FTPS",
            Kind::Ftp => "FTP",
            Kind::Immich => "Immich",
            Kind::Pixelfed => "Pixelfed",
            Kind::Commons => "Wikimedia Commons",
            Kind::Ovh => "OVH API",
        }
    }

    pub fn about(self) -> String {
        match self {
            Kind::S3 => tr("Storage you rent, at OVH or elsewhere"),
            Kind::Sftp => tr("Files on a server, encrypted on the way, through SSH"),
            Kind::Ftps => tr("Files on a server, by FTP with encryption"),
            Kind::Ftp => tr(
                "Files on a server, without encryption: others on the way can read your password and your files",
            ),
            Kind::Immich => tr("Your own photo server"),
            Kind::Pixelfed => tr("A social network for photos"),
            Kind::Commons => tr("Free photos, for Wikipedia"),
            Kind::Ovh => tr("What your storages at OVH really cost, month by month"),
        }
    }

    /// How files go to a server; `None` for what is none.
    pub fn way(self) -> Option<Way> {
        match self {
            Kind::Sftp => Some(Way::Sftp),
            Kind::Ftps => Some(Way::Ftps),
            Kind::Ftp => Some(Way::Ftp),
            _ => None,
        }
    }

    /// Whether files can be put there, as shared albums are.
    pub fn holds_files(self) -> bool {
        self == Kind::S3 || self.way().is_some()
    }

    /// The page of the settings that tells how photos are shared there.
    fn page(self) -> Option<&'static str> {
        match self {
            Kind::S3 | Kind::Sftp | Kind::Ftps | Kind::Ftp | Kind::Ovh => None,
            Kind::Immich => Some(IMMICH),
            Kind::Pixelfed => Some(PIXELFED),
            Kind::Commons => Some(COMMONS),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// 0 until it is in the list.
    pub id: u32,
    pub kind: Kind,
    /// What the user calls it; empty to go by what it is.
    pub name: String,
    /// The endpoint of S3, the name of a server, or the address of a service.
    pub address: String,
    /// The container of S3.
    pub bucket: String,
    /// The user on a server, or the name of the account on a service.
    pub user: String,
    /// The folder of a server that shared albums go in.
    pub folder: String,
    /// The address of the website that shows them, seldom that of the server
    /// itself; and the folder that is there for the first one.
    pub site: String,
    pub site_folder: String,
    /// Where the private SSH key is that signs in on a server in place of a
    /// password; empty for a password. rangée keeps no copy of it.
    pub key_file: String,
    /// The key of the server the user accepted, for SFTP.
    pub server_key: Option<String>,
    /// Whether the keyring held its keys or its password when it was last
    /// asked, and under which name. With an SSH key, it is what opens it,
    /// if anything does.
    pub secret_saved: bool,
    pub kept_under: String,
}

impl Account {
    /// Whether all that tells where it is was given.
    pub fn is_named(&self) -> bool {
        match self.kind {
            Kind::S3 => !self.address.is_empty() && !self.bucket.is_empty(),
            Kind::Sftp | Kind::Ftps | Kind::Ftp => {
                !self.address.is_empty() && !self.user.is_empty()
            }
            Kind::Immich => !self.address.is_empty(),
            Kind::Pixelfed | Kind::Commons => !self.user.is_empty(),
            Kind::Ovh => true,
        }
    }

    /// What the links of the albums shared from a server begin with.
    pub fn links(&self) -> String {
        let folder = self.site_folder.trim_matches('/');
        let folder = gtk::glib::Uri::escape_string(folder, Some("/"), false);
        match folder.as_str() {
            "" => self.site.clone(),
            folder => format!("{}/{folder}", self.site.trim_end_matches('/')),
        }
    }

    /// Whether another account leads to the same place. Immich and OVH do
    /// not say whose key it is: their accounts are told by their names.
    pub fn is_same_place(&self, other: &Account) -> bool {
        self.kind == other.kind
            && self.address.eq_ignore_ascii_case(&other.address)
            && (&self.bucket, &self.user) == (&other.bucket, &other.user)
            && (!matches!(self.kind, Kind::Immich | Kind::Ovh) || self.name == other.name)
    }

    pub fn called(&self) -> String {
        let address = bare(&self.address);
        match (self.name.as_str(), self.kind) {
            ("", Kind::S3) => match (self.bucket.as_str(), address) {
                ("", "") => tr("New account"),
                ("", address) => address.to_string(),
                (bucket, "") => format!("{bucket} ({})", tr("no endpoint yet")),
                (bucket, address) => format!("{bucket} ({address})"),
            },
            ("", Kind::Pixelfed) => format!("{} ({address})", self.user),
            ("", Kind::Commons) => self.user.clone(),
            ("", Kind::Ovh) => self.kind.name().to_string(),
            ("", _) => address.to_string(),
            (name, _) => name.to_string(),
        }
    }

    /// What it lacks to be used, or `None`.
    pub fn lacks(&self) -> Option<String> {
        if !self.is_named() {
            Some(match self.kind {
                Kind::S3 => tr("Its endpoint or its name is lacking"),
                _ => tr("Its server or its user is lacking"),
            })
        } else if !self.secret_saved && self.key_file.is_empty() {
            Some(match self.kind {
                Kind::S3 => tr("Its keys are lacking"),
                Kind::Sftp | Kind::Ftps | Kind::Ftp => tr("Its password is lacking"),
                _ => tr("Its key is lacking"),
            })
        } else if self.kind == Kind::Sftp && self.server_key.is_none() {
            Some(tr("You did not accept its server yet"))
        } else {
            None
        }
    }
}

/// What a service gives once the user said yes there.
pub struct Connected {
    pub address: String,
    pub user: String,
    pub key: String,
}

/// The list to choose which account photos are shared with. Nothing is shown
/// when there is only one.
#[derive(Clone)]
pub struct Chooser {
    pub root: gtk::Box,
    list: gtk::DropDown,
    accounts: Rc<[Account]>,
}

impl Chooser {
    /// `first` is the one chosen until the user says otherwise.
    pub fn new(accounts: Vec<Account>, first: u32) -> Chooser {
        let names: Vec<String> = accounts.iter().map(Account::called).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = gtk::DropDown::from_strings(&names);
        list.set_tooltip_text(Some(&tr("The account the photos are shared with")));
        let at = accounts.iter().position(|account| account.id == first);
        list.set_selected(at.unwrap_or(0) as u32);
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let title = left_label(&tr("Account"), None);
        title.set_wrap(false);
        root.append(&title);
        root.append(&list);
        root.set_visible(accounts.len() > 1);
        Chooser {
            root,
            list,
            accounts: accounts.into(),
        }
    }

    pub fn chosen(&self) -> &Account {
        &self.accounts[self.list.selected() as usize]
    }

    pub fn connect_changed(&self, does: impl Fn() + 'static) {
        self.list.connect_selected_notify(move |_| does());
    }
}

/// An address without what stands before its name.
pub fn bare(address: &str) -> &str {
    address.trim_start_matches("https://")
}

fn link(
    sender: &Sender<Message>,
    words: &str,
    tooltip: &str,
    message: impl Fn() -> Message + 'static,
) -> gtk::Button {
    let link = gtk::Button::new();
    let label = gtk::Label::new(None);
    label.set_markup(&format!("<u>{}</u>", gtk::glib::markup_escape_text(words)));
    link.set_child(Some(&label));
    link.update_property(&[gtk::accessible::Property::Label(words)]);
    link.set_tooltip_text(Some(tooltip));
    link.add_css_class("flat");
    link.add_css_class("accent");
    link.set_valign(gtk::Align::Center);
    let sender = sender.clone();
    link.connect_clicked(move |_| post(&sender, message()));
    link
}

fn full_button(
    sender: &Sender<Message>,
    icon: &str,
    words: &str,
    tooltip: &str,
    message: impl Fn() -> Message + 'static,
) -> gtk::Button {
    let button = gtk::Button::new();
    dress_in_full(&button, icon, words);
    button.set_tooltip_text(Some(tooltip));
    button.set_halign(gtk::Align::Start);
    button.set_valign(gtk::Align::Center);
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
    button
}

/// The button that adds an account, for a use already known or for none.
pub fn add_button(sender: &Sender<Message>, kind: Option<Kind>, then: Then) -> gtk::Button {
    full_button(
        sender,
        "list-add-symbolic",
        &tr("Add an account"),
        &tr("Open the window that asks what kind of account it is, then what this kind needs"),
        move || Message::AddAccount { kind, then },
    )
}

/// What an account serves for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// The storage of this number.
    Backup(u32),
    /// The albums shared by a link, from the place of this number.
    Link(u32),
    /// The photos shared as this page of the settings tells.
    Service(&'static str),
    /// The window of what the storages cost.
    Costs,
}

impl Use {
    fn name(self) -> String {
        match self {
            Use::Backup(_) => tr("Backup"),
            Use::Costs => tr("Costs"),
            Use::Link(_) | Use::Service(_) => tr("Sharing"),
        }
    }

    fn settings(self) -> Message {
        match self {
            Use::Backup(id) => Message::ShowStorage(id),
            Use::Link(id) => Message::ShowSharedPlace(id),
            Use::Service(page) => Message::ShowSettings(page),
            Use::Costs => Message::ShowCosts,
        }
    }
}

/// Whether an account of the kind Ovh can tell what this one costs.
pub fn has_a_real_cost(account: &Account) -> bool {
    account.kind == Kind::S3 && ovh_region(&account.address).is_some()
}

fn uses(account: &Account, settings: &Settings) -> Vec<Use> {
    if account.kind == Kind::Ovh {
        return vec![Use::Costs];
    }
    if let Some(page) = account.kind.page() {
        return vec![Use::Service(page)];
    }
    let (storages, places) = settings.uses_of(account.id);
    let backup = storages.iter().map(|storage| Use::Backup(storage.id));
    let sharing = places.iter().map(|place| Use::Link(place.id));
    backup.chain(sharing).collect()
}

/// The list of the accounts, in their tab.
pub struct List {
    pub root: gtk::ListBox,
    sender: Sender<Message>,
}

impl List {
    pub fn new(sender: &Sender<Message>, settings: &Settings) -> List {
        let root = gtk::ListBox::new();
        root.set_selection_mode(gtk::SelectionMode::None);
        root.add_css_class("boxed-list");
        // What was changed elsewhere is told when the list is come back to.
        let asked = sender.clone();
        root.connect_map(move |_| post(&asked, Message::ReadAccounts));
        let list = List {
            root,
            sender: sender.clone(),
        };
        list.show(settings);
        list
    }

    pub fn show(&self, settings: &Settings) {
        self.root.remove_all();
        let accounts = settings.accounts();
        self.root.set_visible(!accounts.is_empty());
        for account in &accounts {
            self.root.append(&self.line(account, settings));
        }
    }

    /// Goes to the line of an account.
    pub fn point_at(&self, id: u32, settings: &Settings) {
        let at = settings.accounts().iter().position(|one| one.id == id);
        let row = at.and_then(|at| self.root.row_at_index(at as i32));
        if let Some(row) = row {
            row.child_focus(gtk::DirectionType::TabForward);
        }
    }

    fn line(&self, account: &Account, settings: &Settings) -> gtk::ListBoxRow {
        let id = account.id;
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
        texts.set_hexpand(true);
        texts.set_valign(gtk::Align::Center);
        let name = left_label(&account.called(), Some("heading"));
        name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        texts.append(&name);
        let mut told = account.kind.name().to_string();
        if let Some(lacking) = account.lacks() {
            told = format!("{told}. {lacking}");
        }
        let kind = left_label(&told, Some("caption"));
        kind.add_css_class("dim-label");
        texts.append(&kind);

        let used = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let uses = uses(account, settings);
        let said = match uses.is_empty() {
            true => tr("Not used yet"),
            false => tr("Used by:"),
        };
        let said = left_label(&said, Some("dim-label"));
        said.set_wrap(false);
        said.set_margin_end(6);
        used.append(&said);
        for one in uses {
            let what = one.name();
            let tooltip = tr("Open the settings of “{}” for this account").replace("{}", &what);
            used.append(&link(&self.sender, &what, &tooltip, move || one.settings()));
        }

        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.set_margin_top(8);
        line.set_margin_bottom(8);
        line.set_margin_start(12);
        line.set_margin_end(12);
        line.append(&texts);
        line.append(&used);
        line.append(&full_button(
            &self.sender,
            "document-edit-symbolic",
            &tr("Edit"),
            &tr("Change how this account is reached: its address, and its keys or its password"),
            move || Message::EditAccount(id),
        ));
        line.append(&full_button(
            &self.sender,
            "list-remove-symbolic",
            &tr("Remove"),
            &tr("Take this account off the list. You are first told what uses it"),
            move || Message::RemoveAccount(id),
        ));
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_child(Some(&line));
        row
    }
}

/// Which accounts a page of the backup or of the sharing uses, with the way
/// to each.
pub struct Shown {
    pub root: gtk::Box,
    sender: Sender<Message>,
    kind: Option<Kind>,
}

impl Shown {
    /// `kind` is that of the accounts to add, when there can be several.
    pub fn new(sender: &Sender<Message>, kind: Option<Kind>) -> Shown {
        Shown {
            root: gtk::Box::new(gtk::Orientation::Vertical, 6),
            sender: sender.clone(),
            kind,
        }
    }

    /// Names these accounts. One of a kind can be added beside them.
    pub fn show(&self, accounts: &[Account]) {
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        for account in accounts {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            line.set_halign(gtk::Align::End);
            let name = left_label(&account.called(), None);
            name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            line.append(&name);
            let id = account.id;
            line.append(&link(
                &self.sender,
                &tr("See the account"),
                &tr(
                    "Go to this account, under Accounts: its address, and its keys or its password",
                ),
                move || Message::ShowAccount(id),
            ));
            self.root.append(&line);
        }
        if accounts.is_empty() || self.kind.is_some() {
            let add = add_button(&self.sender, self.kind, Then::Nothing);
            add.set_halign(gtk::Align::End);
            self.root.append(&add);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::settings_with;

    fn s3(address: &str, bucket: &str) -> Account {
        Account {
            address: address.to_string(),
            bucket: bucket.to_string(),
            ..Account::default()
        }
    }

    #[test]
    fn only_a_storage_at_ovh_has_its_cost_told_there() {
        let at = |kind: Kind, address: &str| {
            has_a_real_cost(&Account {
                kind,
                address: address.to_string(),
                ..Account::default()
            })
        };
        assert!(at(Kind::S3, "https://s3.gra.io.cloud.ovh.net"));
        assert!(!at(Kind::S3, "https://s3.example.org"));
        assert!(!at(Kind::Ftps, "https://s3.gra.io.cloud.ovh.net"));
    }

    #[test]
    fn an_account_goes_by_its_name_or_by_what_it_is() {
        assert_eq!(
            s3("https://s3.rbx.example", "photos").called(),
            "photos (s3.rbx.example)"
        );
        assert_eq!(s3("", "photos").called(), "photos (no endpoint yet)");
        assert_eq!(s3("", "").called(), "New account");
        let mut server = Account {
            kind: Kind::Sftp,
            address: "ftp.example.org".to_string(),
            user: "ada".to_string(),
            ..Account::default()
        };
        assert_eq!(server.called(), "ftp.example.org");
        server.name = "Family site".to_string();
        assert_eq!(server.called(), "Family site");
        let pixelfed = Account {
            kind: Kind::Pixelfed,
            address: "https://pixelfed.example".to_string(),
            user: "ada".to_string(),
            ..Account::default()
        };
        assert_eq!(pixelfed.called(), "ada (pixelfed.example)");
    }

    #[test]
    fn an_account_says_what_it_lacks_first() {
        let mut server = Account {
            kind: Kind::Sftp,
            ..Account::default()
        };
        assert!(server.lacks().unwrap().contains("server"));
        server.address = "ftp.example.org".to_string();
        server.user = "ada".to_string();
        assert!(server.lacks().unwrap().contains("password"));
        server.secret_saved = true;
        assert!(server.lacks().unwrap().contains("accept"));
        // The certificate of the server answers for it.
        server.kind = Kind::Ftps;
        assert_eq!(server.lacks(), None);
        // A key may need nothing to be opened.
        server.secret_saved = false;
        server.key_file = "/home/ada/.ssh/id_ed25519".to_string();
        assert_eq!(server.lacks(), None);
        assert!(
            s3("https://s3.example", "photos")
                .lacks()
                .unwrap()
                .contains("keys")
        );
    }

    #[test]
    fn an_account_tells_all_that_uses_it() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        let account = settings
            .keep_account(&s3("https://s3.example", "photos"))
            .unwrap();
        assert_eq!(uses(&account, &settings), []);
        let storage = settings.add_storage(&account).unwrap();
        let place = settings.share_from(&account).unwrap();
        assert_eq!(
            uses(&account, &settings),
            [Use::Backup(storage), Use::Link(place)]
        );
    }

    #[test]
    fn two_accounts_of_one_place_are_told() {
        let first = s3("https://s3.example", "photos");
        assert!(first.is_same_place(&s3("https://S3.example", "photos")));
        assert!(!first.is_same_place(&s3("https://s3.example", "albums")));
        // Two people may have an account on one server.
        let immich = |name: &str| Account {
            kind: Kind::Immich,
            address: "https://immich.example".to_string(),
            name: name.to_string(),
            ..Account::default()
        };
        assert!(immich("").is_same_place(&immich("")));
        assert!(!immich("").is_same_place(&immich("Family")));
    }

    #[test]
    fn a_kind_survives_the_settings_file() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.code()), kind);
        }
        assert_eq!(Kind::parse(""), Kind::S3);
    }
}
