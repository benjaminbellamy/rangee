//! The window that adds an account, or changes one: first its kind, then only
//! what this kind needs. Nothing is kept before the account was tried.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gio, glib};
use rangee_core::billing::ovh::{self, Keys};
use rangee_core::commons::Site;
use rangee_core::web_space::Way;

use crate::accounts::{Account, Connected, Kind};
use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::online_backup::{DOTS, FIELD_WIDTH, GUIDE, note, say, secret_field};
use crate::setting_pages;
use crate::tasks;
use crate::window::{block_spinner, close_on_escape, left_label, setting_note, tell_why};

const WIDTH: i32 = 860;
const HEIGHT: i32 = 700;
const STEPS_WIDTH: i32 = 40;
const KINDS: &str = "kinds";
/// The page of OVH that makes the key of the costs, with what it may read
/// filled in.
const OVH_KEY_PAGE: &str =
    "https://auth.eu.ovhcloud.com/api/createToken?GET=/cloud/project&GET=/cloud/project/*/usage/*";

/// What is done with the account once it is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Nothing,
    BackUp,
    /// It has a backup like that of this storage, which fills it.
    Duplicate(u32),
}

impl Then {
    /// Whether an account of this kind can do it.
    fn takes(self, kind: Kind) -> bool {
        match self {
            Then::Nothing => true,
            Then::Duplicate(_) => kind == Kind::S3,
            Then::BackUp => kind.holds_files(),
        }
    }
}

/// The keys, or the password, of an account.
#[derive(Clone)]
pub enum Secret {
    Typed(String),
    /// Not typed again: the keyring has it under this name.
    KeptUnder(String),
}

/// An account as it was typed.
#[derive(Clone)]
pub struct Typed {
    pub account: Account,
    pub secret: Secret,
    pub then: Then,
}

/// What came of trying an account.
pub enum Tested {
    Works,
    /// It works too, and this tells how far: nothing is to be kept.
    Tells(String),
    /// Its server shows this key, to be accepted first; with a warning when
    /// it takes the place of another.
    Shows {
        key: String,
        warning: String,
    },
    Fails(String),
}

/// An address as it is typed, or copied from a page: `https://` may be left
/// out.
pub fn address_typed(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    if text.is_empty() || text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    }
}

pub fn field(example: &str, tooltip: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_width_chars(FIELD_WIDTH);
    entry.set_placeholder_text((!example.is_empty()).then_some(example));
    entry.set_tooltip_text(Some(tooltip));
    entry
}

fn named(of: &gtk::Box, name: &str, control: &impl IsA<gtk::Widget>) {
    let label = left_label(name, Some("caption"));
    label.add_css_class("dim-label");
    tell_why(&label, control);
    of.append(&label);
    of.append(control);
}

/// A field under its name, to stand beside others.
fn beside(name: &str, entry: &gtk::Entry) -> gtk::Box {
    let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
    named(&side, name, entry);
    side
}

/// How many bytes were typed, in megabytes when no unit is given. French
/// writes "Mo" and "Go".
fn room_typed(typed: &str) -> Option<u64> {
    let typed = typed.trim().replace(',', ".").to_lowercase();
    let end = typed.find(|c: char| !c.is_ascii_digit() && c != '.');
    let (number, unit) = typed.split_at(end.unwrap_or(typed.len()));
    let bytes = match unit.trim() {
        "" | "m" | "mb" | "mo" => 1e6,
        "g" | "gb" | "go" => 1e9,
        "t" | "tb" | "to" => 1e12,
        _ => return None,
    };
    let room = number.parse::<f64>().ok()? * bytes;
    (room >= 1.0).then_some(room as u64)
}

/// The same room, to be typed over.
fn room_written(bytes: u64) -> String {
    let (unit, in_unit) = match bytes {
        1_000_000_000_000.. => (tr("{} TB"), 1e12),
        1_000_000_000.. => (tr("{} GB"), 1e9),
        _ => (tr("{} MB"), 1e6),
    };
    unit.replace("{}", &(bytes as f64 / in_unit).to_string())
}

/// The name of a server and its port, when the address gives one.
fn server_and_port(address: &str) -> (&str, &str) {
    let parted = address.rsplit_once(':');
    parted
        .filter(|(_, port)| port.parse::<u16>().is_ok())
        .unwrap_or((address, ""))
}

/// The address of a server on this port, or on the usual one.
fn server_at(server: &str, port: &str, usual: Option<u16>) -> String {
    let (server, port) = (server.trim(), port.trim());
    let is_usual = |port: &str| port.parse().ok() == usual;
    match port.is_empty() || is_usual(port) {
        true => server.to_string(),
        false => format!("{}:{port}", server_and_port(server).0),
    }
}

/// How to get the key that reads the costs at OVH, and the fields for it.
fn ovh_fields(column: &gtk::Box, sender: &Sender<Message>) -> [gtk::PasswordEntry; 3] {
    for step in [
        tr(
            "The keys of a storage cannot read what it costs: OVH asks for another key. It can only read your projects and their use. It cannot order, change or delete anything.",
        ),
        tr("1. Open the page of OVH, and sign in with the account that holds your containers."),
        tr(
            "2. Give the key a name, and choose how long it is valid. Leave the two lines that begin with GET as they are.",
        ),
        tr(
            "3. If the Internet address of your home never changes, you can allow this address only: the key is then useless to anybody elsewhere. rangée cannot read the costs elsewhere either, for example on a trip.",
        ),
        tr("4. Press “Create keys”, and copy the three codes here. OVH shows them only once."),
    ] {
        column.append(&left_label(&step, None));
    }
    let page = gtk::Button::new();
    dress_in_full(&page, "web-browser-symbolic", &tr("Open the page of OVH"));
    page.set_tooltip_text(Some(&tr(
        "Open the page that makes the key, in your browser",
    )));
    page.set_halign(gtk::Align::Start);
    let sender = sender.clone();
    page.connect_clicked(move |_| post(&sender, Message::OpenLink(OVH_KEY_PAGE.to_string())));
    column.append(&page);
    let fields = [
        (
            tr("Application key"),
            tr("OVH wants three codes together, to be sure of who asks. This is the first it shows"),
        ),
        (
            tr("Application secret"),
            tr("OVH wants three codes together, to be sure of who asks. This is the second it shows"),
        ),
        (
            tr("Consumer key"),
            tr("OVH wants three codes together, to be sure of who asks. This is the third it shows"),
        ),
    ]
    .map(|(name, tooltip)| secret_field(column, &name, &tooltip));
    column.append(&setting_note(&tr(
        "The three codes are kept in the keyring of your computer, never in the library.",
    )));
    fields
}

/// How to make a container at OVH, beside the fields it is for.
fn at_ovh(sender: &Sender<Message>) -> gtk::Box {
    let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
    side.append(&left_label(&tr("At OVH"), Some("heading")));
    for step in [
        tr(
            "1. Open the OVH console and create a “Public Cloud” project. It asks for a way to pay: you pay each month for the room you use.",
        ),
        tr(
            "2. In the project, open “Storage”, then “Object Storage”. In the “Containers” tab, press “Create an object container”.",
        ),
        tr(
            "3. Under “Container type”, choose “S3-compatible API”. Give it a name in small letters that says nothing private: it shows in the links of shared albums.",
        ),
        tr(
            "4. For a backup, choose a region far from your home and turn “Versioning” on: a file deleted by mistake can then be brought back. Only for shared albums, leave it off: what you stop sharing is then really deleted.",
        ),
        tr(
            "5. Under “User”, press “Create a user”. OVH shows an “Access key” and a “Secret key”: copy both at once.",
        ),
        tr(
            "6. Once the container is created, press its name. In the “Overview” tab, under “Connection details”, copy the “Endpoint”.",
        ),
    ] {
        let step = left_label(&step, None);
        step.set_width_chars(STEPS_WIDTH);
        step.set_max_width_chars(STEPS_WIDTH);
        side.append(&step);
    }
    let guide = gtk::Button::with_label(&tr("Open the guide of OVH"));
    guide.set_tooltip_text(Some(&tr(
        "Read these steps in the documentation of OVH, in your browser",
    )));
    guide.set_halign(gtk::Align::Start);
    let sender = sender.clone();
    guide.connect_clicked(move |_| post(&sender, Message::OpenLink(GUIDE.to_string())));
    side.append(&guide);
    side
}

/// The fields of the kinds that need some.
struct Fields {
    name: gtk::Entry,
    endpoint: gtk::Entry,
    bucket: gtk::Entry,
    key_id: gtk::PasswordEntry,
    secret: gtk::PasswordEntry,
    server: gtk::Entry,
    /// Empty for the usual one.
    port: gtk::Entry,
    folder: gtk::Entry,
    site: gtk::Entry,
    site_folder: gtk::Entry,
    /// As typed, with its unit.
    allowed: gtk::Entry,
    user: gtk::Entry,
    /// Which of the two signs in on an SFTP server, and what each needs.
    by: gtk::Box,
    by_key: gtk::CheckButton,
    of_password: gtk::Box,
    of_key: gtk::Box,
    password: gtk::PasswordEntry,
    key_file: gtk::Entry,
    choose_key: gtk::Button,
    passphrase: gtk::PasswordEntry,
    immich: gtk::Entry,
    immich_key: gtk::PasswordEntry,
    pixelfed: gtk::Entry,
    /// The three codes OVH gives.
    ovh: [gtk::PasswordEntry; 3],
}

pub struct AccountWindow {
    /// What is set of its backup, under its title.
    backup: gtk::Box,
    backup_title: gtk::Label,
    scrolled: gtk::ScrolledWindow,
    window: adw::Window,
    sender: Sender<Message>,
    /// The accounts there are.
    known: Vec<Account>,
    /// The one that is changed, or what the new one begins with.
    first: Account,
    then: Then,
    kind: Cell<Option<Kind>>,
    /// Whether the kind was asked, and can be gone back to.
    asks_kind: bool,
    pages: gtk::Stack,
    kinds: gtk::ListBox,
    /// The kinds of the lines.
    offered: Vec<Kind>,
    title: gtk::Label,
    about: gtk::Label,
    /// What the user calls it.
    naming: gtk::Box,
    fields: Fields,
    trouble: gtk::Label,
    said: gtk::Label,
    waiting: gtk::Box,
    accept: gtk::Button,
    key_shown: RefCell<String>,
    /// The key of a server the user accepted, for this server.
    server_key: RefCell<Option<(String, String)>>,
    cancel: gtk::Button,
    back: gtk::Button,
    next: gtk::Button,
    /// Tries the account as it is typed, and keeps nothing.
    test: gtk::Button,
    /// Whether what is waited for is only that.
    only_tests: Cell<bool>,
    /// The site of Wikimedia that photos are shared on.
    wikimedia: Site,
    /// Says yes in the browser once more, for an account that is there.
    again: gtk::Button,
    anyway: gtk::Button,
    /// Which test is waited for: the answer to an earlier one is not shown.
    round: Cell<u32>,
}

/// Opens the window on an account that has a number, to change it, or else to
/// add one. Its kind is asked, unless `kind` tells it.
pub fn open(
    parent: &impl IsA<gtk::Window>,
    sender: &Sender<Message>,
    known: Vec<Account>,
    first: Account,
    kind: Option<Kind>,
    then: Then,
    wikimedia: Site,
) -> Rc<AccountWindow> {
    let pages = gtk::Stack::new();
    pages.set_vhomogeneous(false);
    pages.set_hhomogeneous(false);

    // The kinds.
    let kinds = gtk::ListBox::new();
    kinds.set_selection_mode(gtk::SelectionMode::Browse);
    kinds.set_activate_on_single_click(false);
    kinds.add_css_class("boxed-list");
    let mut offered: Vec<Kind> = Vec::new();
    for kind in Kind::ALL.into_iter().filter(|kind| then.takes(*kind)) {
        kinds.append(&kind_row(kind, &kind.about()));
        offered.push(kind);
    }
    let asked = gtk::Box::new(gtk::Orientation::Vertical, 12);
    asked.append(&kinds);
    pages.add_named(&asked, Some(KINDS));

    let page = |name: &str| {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_hexpand(true);
        let sides = gtk::Box::new(gtk::Orientation::Horizontal, 36);
        sides.append(&column);
        pages.add_named(&sides, Some(name));
        (column, sides)
    };
    // S3.
    let (column, sides) = page(Kind::S3.code());
    let endpoint = field(
        "https://s3.gra.io.cloud.ovh.net",
        &tr("Tells rangée where your container is. The company that rents it gives this address"),
    );
    let bucket = field(
        "",
        &tr(
            "You can have several containers at the same address: this says which one your files go to",
        ),
    );
    named(&column, &tr("Endpoint"), &endpoint);
    named(&column, &tr("Name of the container"), &bucket);
    let key_id = secret_field(
        &column,
        &tr("Access key"),
        &tr(
            "Tells the company who is asking, as a user name does. It gives you two keys: this is the first",
        ),
    );
    let secret = secret_field(
        &column,
        &tr("Secret key"),
        &tr(
            "Proves that it is you, as a password does: never give it to anybody. It is the second of the two keys",
        ),
    );
    column.append(&setting_note(&tr(
        "A container is the place your files go to. Others say bucket. The keys are kept in the keyring of your computer, never in the library.",
    )));
    sides.append(&at_ovh(sender));

    // A server.
    let (column, _) = page(SERVER);
    let server = field(
        "ftp.example.org",
        &tr(
            "Tells rangée where to send your files. The company that hosts the server gives this name",
        ),
    );
    let port = field(
        "",
        &tr(
            "Some companies do not use the usual port: rangée then finds the server only with the number they give. Otherwise leave it empty",
        ),
    );
    port.set_width_chars(6);
    port.set_max_width_chars(6);
    port.set_input_purpose(gtk::InputPurpose::Digits);
    let user = field(
        "",
        &tr(
            "The server only lets in the users it knows. The company that hosts it gives this name",
        ),
    );
    let folder = field(
        "www/photos",
        &tr("Keeps your shared albums apart from the rest of your website"),
    );
    let site = field(
        "https://www.example.org",
        &tr("The links you send begin with it. It is often not the name of the server"),
    );
    let site_folder = field(
        "photos",
        &tr(
            "A folder often has a longer name on the server than on the website. Without the right one, the links show nothing",
        ),
    );
    let pair = |first: &gtk::Box, second: (String, &gtk::Entry)| {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.set_homogeneous(true);
        line.append(first);
        line.append(&beside(&second.0, second.1));
        column.append(&line);
    };
    let of_server = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let server_side = beside(&tr("Server, to send the files"), &server);
    server_side.set_hexpand(true);
    of_server.append(&server_side);
    of_server.append(&beside(&tr("Port"), &port));
    pair(&of_server, (tr("Folder on the server"), &folder));
    pair(
        &beside(&tr("Web address, to see them in a browser"), &site),
        (tr("Folder on the website"), &site_folder),
    );
    column.append(&setting_note(&tr(
        "The two folders are the same place: often, the folder “www/photos” of the server is seen at “https://www.example.org/photos”. Only albums shared as a web page need the web address and the folders: a backup does without.",
    )));
    let allowed = field(
        &tr("{} MB").replace("{}", "100"),
        &tr(
            "To be warned before your photos no longer fit. The server does not tell rangée what your subscription allows: the company that hosts it does. Leave it empty if you do not know",
        ),
    );
    pair(
        &beside(&tr("User"), &user),
        (tr("Room your subscription allows"), &allowed),
    );
    let by_password = gtk::CheckButton::with_label(&tr("Password"));
    by_password.set_tooltip_text(Some(&tr(
        "The simplest way: hosting companies usually give a password",
    )));
    let by_key = gtk::CheckButton::with_label(&tr("SSH key"));
    by_key.set_tooltip_text(Some(&tr(
        "Safer than a password, as nothing that can be stolen is sent. Only if the server knows your key",
    )));
    by_key.set_group(Some(&by_password));
    by_password.set_active(true);
    let ways = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    ways.append(&by_password);
    ways.append(&by_key);
    let by = gtk::Box::new(gtk::Orientation::Vertical, 8);
    named(&by, &tr("Sign in with"), &ways);
    column.append(&by);
    let of_password = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let password = secret_field(
        &of_password,
        &tr("Password"),
        &tr("The server asks for it to be sure that it is you"),
    );
    of_password.append(&setting_note(&format!(
        "{} {}",
        tr("The company that hosts your website gives the server, the user and the password, often under “FTP access”."),
        tr("The password is kept in the keyring of your computer, never in the library."),
    )));
    column.append(&of_password);
    let of_key = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let key_file = field(
        "~/.ssh/id_ed25519",
        &tr(
            "rangée signs in with it, in place of a password. Choose the file whose name does not end with “.pub”",
        ),
    );
    key_file.set_hexpand(true);
    let choose_key = gtk::Button::new();
    dress_in_full(&choose_key, "document-open-symbolic", &tr("Choose…"));
    choose_key.set_tooltip_text(Some(&tr("Choose the file of your private key")));
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.append(&key_file);
    line.append(&choose_key);
    named(&of_key, &tr("File of the private key"), &line);
    let passphrase = secret_field(
        &of_key,
        &tr("Passphrase of the key"),
        &tr(
            "Some keys are locked with a passphrase, in case somebody steals the file. Leave it empty if yours has none",
        ),
    );
    of_key.append(&setting_note(&tr(
        "rangée remembers where this file is, and never copies it. The passphrase is kept in the keyring of your computer, never in the library.",
    )));
    column.append(&of_key);

    // The services.
    let (column, _) = page(Kind::Immich.code());
    let immich = field(
        "https://immich.example.org",
        &tr(
            "Tells rangée where to send your photos: it is the address you type in your browser to open Immich",
        ),
    );
    named(&column, &tr("Address of Immich"), &immich);
    let immich_key = secret_field(
        &column,
        &tr("Key of Immich"),
        &tr(
            "Lets rangée send photos without knowing your password. You can delete it in Immich at any time, and rangée can no longer get in",
        ),
    );
    column.append(&setting_note(&format!(
        "{} {}",
        tr(
            "Make the key in Immich, in your account settings, with these permissions and no other: asset.upload, album.read, album.create, albumAsset.create, stack.create.",
        ),
        tr("It is kept in the keyring of your computer, never in the library."),
    )));
    let browser = tr(
        "Connect opens it in your browser: say yes there, and rangée is connected. rangée never sees your password. The key it is given is kept in the keyring of your computer, never in the library.",
    );
    let (column, _) = page(Kind::Pixelfed.code());
    let pixelfed = field(
        "https://pixelfed.social",
        &tr(
            "Pixelfed is many servers: this says which one holds your account, such as https://pixelfed.social",
        ),
    );
    named(&column, &tr("Address of your Pixelfed server"), &pixelfed);
    column.append(&setting_note(&browser));
    let (column, _) = page(Kind::Commons.code());
    column.append(&setting_note(&browser));

    let (column, _) = page(Kind::Ovh.code());
    let ovh = ovh_fields(&column, sender);

    let title = left_label("", Some("title-3"));
    let about = left_label("", None);
    let name = field(
        "",
        &tr(
            "To tell your accounts apart in the Share menu and in your backups. You can leave it empty",
        ),
    );
    let naming = gtk::Box::new(gtk::Orientation::Vertical, 8);
    named(&naming, &tr("Name, as you like it"), &name);
    let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    waiting.append(&block_spinner(24));
    waiting.append(&left_label(&tr("Trying this account…"), None));
    waiting.set_visible(false);
    let trouble = note();
    trouble.add_css_class("error");
    trouble.set_selectable(true);
    let said = note();
    said.set_selectable(true);

    let pressed = |icon: &str, words: &str, tooltip: &str| {
        let button = gtk::Button::new();
        dress_in_full(&button, icon, words);
        button.set_tooltip_text(Some(tooltip));
        button
    };
    let accept = pressed(
        "object-select-symbolic",
        &tr("Accept this server"),
        &tr("Send the password to this server from now on, and to no other"),
    );
    accept.set_halign(gtk::Align::Start);
    accept.set_visible(false);
    let cancel = pressed(
        "window-close-symbolic",
        &tr("Close"),
        &tr("Close this window. Nothing you typed is kept"),
    );
    let back = pressed(
        "go-previous-symbolic",
        &tr("Back"),
        &tr("Go back to the kinds of account"),
    );
    let next = gtk::Button::new();
    let again = pressed(
        "web-browser-symbolic",
        &tr("Connect again"),
        &tr("Open it in your browser once more, for example when it no longer lets rangée in"),
    );
    let test = pressed(
        "network-transmit-receive-symbolic",
        &tr("Test"),
        &tr("Try this account as it is typed here. Nothing is saved"),
    );
    let anyway = pressed(
        "object-select-symbolic",
        &tr("Keep it anyway"),
        &tr("Keep this account as it is, to correct it later"),
    );
    anyway.set_visible(false);
    let apart = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    apart.set_hexpand(true);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&cancel);
    buttons.append(&apart);
    buttons.append(&anyway);
    buttons.append(&back);
    buttons.append(&again);
    buttons.append(&test);
    buttons.append(&next);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.append(&title);
    content.append(&about);
    content.append(&naming);
    content.append(&pages);
    let backup_title = setting_pages::title(&tr("The backup on this account"));
    backup_title.set_margin_top(24);
    let backup = gtk::Box::new(gtk::Orientation::Vertical, 12);
    backup.append(&backup_title);
    backup.set_visible(false);
    content.append(&backup);
    // Beside the buttons, not among the fields: seen wherever these are
    // scrolled to.
    let below = gtk::Box::new(gtk::Orientation::Vertical, 12);
    below.append(&waiting);
    below.append(&trouble);
    below.append(&said);
    below.append(&accept);
    below.append(&buttons);
    for side in [&content, &below] {
        side.set_margin_top(12);
        side.set_margin_bottom(18);
        side.set_margin_start(24);
        side.set_margin_end(24);
    }
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
    scrolled.set_child(Some(&content));
    scrolled.set_vexpand(true);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scrolled));
    view.add_bottom_bar(&below);
    let window = adw::Window::builder()
        .title(match first.id {
            0 => tr("Add an account"),
            _ => tr("Change an account"),
        })
        .transient_for(parent)
        .modal(true)
        .default_width(WIDTH)
        .default_height(HEIGHT)
        .content(&view)
        .build();
    window.set_default_widget(Some(&next));
    close_on_escape(window.upcast_ref());

    let this = Rc::new(AccountWindow {
        backup,
        backup_title,
        scrolled,
        window,
        sender: sender.clone(),
        known,
        then,
        kind: Cell::new(None),
        asks_kind: kind.is_none(),
        pages,
        kinds,
        offered,
        title,
        about,
        naming,
        fields: Fields {
            name,
            endpoint,
            bucket,
            key_id,
            secret,
            server,
            port,
            folder,
            site,
            site_folder,
            allowed,
            user,
            by,
            by_key,
            of_password,
            of_key,
            password,
            key_file,
            choose_key,
            passphrase,
            immich,
            immich_key,
            pixelfed,
            ovh,
        },
        trouble,
        said,
        waiting,
        accept,
        key_shown: RefCell::default(),
        server_key: RefCell::new(
            first
                .server_key
                .clone()
                .map(|key| (first.address.clone(), key)),
        ),
        first,
        cancel,
        back,
        next,
        test,
        only_tests: Cell::new(false),
        wikimedia,
        again,
        anyway,
        round: Cell::new(0),
    });
    this.fill();
    this.listen();
    match kind {
        Some(kind) => this.ask_for(kind),
        None => this.ask_kind(),
    }
    this.window.present();
    this
}

/// The page of the kinds that are a server.
const SERVER: &str = "server";

fn kind_row(kind: Kind, about: &str) -> gtk::ListBoxRow {
    let words = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    words.set_margin_top(10);
    words.set_margin_bottom(10);
    words.set_margin_start(12);
    words.set_margin_end(12);
    let label = left_label(&kind.name(), Some("heading"));
    label.set_width_chars(20);
    words.append(&label);
    let about = left_label(about, None);
    about.set_hexpand(true);
    words.append(&about);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&words));
    row.update_property(&[gtk::accessible::Property::Label(&kind.name())]);
    row
}

fn there_already(account: &Account) -> String {
    tr("You have this account already: it is “{}”.").replace("{}", &account.called())
}

/// Says that an account has no backup, and lets one begin.
fn no_backup(sender: &Sender<Message>, id: u32) -> gtk::Box {
    let start = gtk::Button::new();
    dress_in_full(
        &start,
        "rangee-online-backup-symbolic",
        &tr("Back up to this account…"),
    );
    start.set_tooltip_text(Some(&tr(
        "So that your photos survive a fire or a theft at home. You choose a passphrase, then which albums go there",
    )));
    start.set_halign(gtk::Align::Start);
    let sender = sender.clone();
    start.connect_clicked(move |button| {
        if let Some(window) = button.root().and_downcast::<gtk::Window>() {
            window.close();
        }
        post(&sender, Message::BackUpTo(id));
    });
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 8);
    whole.append(&left_label(&tr("No backup goes there yet."), None));
    whole.append(&start);
    whole
}

/// A file as it is typed: `~` is the folder of the user.
fn file_typed(text: &str) -> String {
    let text = text.trim();
    match text.strip_prefix("~/") {
        Some(rest) => glib::home_dir().join(rest).to_string_lossy().into_owned(),
        None => text.to_string(),
    }
}

impl AccountWindow {
    fn fill(&self) {
        let (first, fields) = (&self.first, &self.fields);
        fields.name.set_text(&first.name);
        let address = match first.kind {
            Kind::S3 => &fields.endpoint,
            Kind::Sftp | Kind::Ftps | Kind::Ftp => &fields.server,
            Kind::Immich => &fields.immich,
            Kind::Pixelfed | Kind::Commons | Kind::Ovh => &fields.pixelfed,
        };
        address.set_text(&first.address);
        if first.kind.way().is_some() {
            let (server, port) = server_and_port(&first.address);
            fields.server.set_text(server);
            fields.port.set_text(port);
        }
        fields.bucket.set_text(&first.bucket);
        fields.folder.set_text(&first.folder);
        fields.site.set_text(&first.site);
        fields.site_folder.set_text(&first.site_folder);
        fields
            .allowed
            .set_text(&first.allowed.map(room_written).unwrap_or_default());
        fields.user.set_text(&first.user);
        fields.key_file.set_text(&first.key_file);
        fields.by_key.set_active(!first.key_file.is_empty());
        if first.secret_saved {
            let of_server = match first.key_file.is_empty() {
                true => &fields.password,
                false => &fields.passphrase,
            };
            for secret in [
                &fields.key_id,
                &fields.secret,
                of_server,
                &fields.immich_key,
            ]
            .into_iter()
            .chain(&fields.ovh)
            {
                secret.set_placeholder_text(Some(DOTS));
            }
        }
    }

    fn listen(self: &Rc<Self>) {
        let fields = &self.fields;
        for entry in [
            &fields.name,
            &fields.endpoint,
            &fields.bucket,
            &fields.server,
            &fields.port,
            &fields.folder,
            &fields.site,
            &fields.site_folder,
            &fields.allowed,
            &fields.user,
            &fields.key_file,
            &fields.immich,
            &fields.pixelfed,
        ] {
            entry.set_activates_default(true);
        }
        for entry in [
            &fields.key_id,
            &fields.secret,
            &fields.password,
            &fields.passphrase,
            &fields.immich_key,
        ]
        .into_iter()
        .chain(&fields.ovh)
        {
            entry.set_property("activates-default", true);
        }
        let when = |button: &gtk::Button, does: fn(&Rc<AccountWindow>)| {
            let this = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(this) = this.upgrade() {
                    does(&this);
                }
            });
        };
        when(&self.cancel, |this| this.window.close());
        when(&self.back, |this| this.ask_kind());
        when(&self.next, |this| {
            this.only_tests.set(false);
            this.go_on();
        });
        when(&self.test, |this| {
            this.only_tests.set(true);
            this.go_on();
        });
        when(&self.fields.choose_key, AccountWindow::choose_key);
        let this = Rc::downgrade(self);
        self.fields.by_key.connect_toggled(move |_| {
            if let Some(this) = this.upgrade() {
                this.show_way_in();
            }
        });
        when(&self.again, |this| {
            if let Some(kind) = this.kind.get() {
                this.connect(kind);
            }
        });
        when(&self.anyway, |this| {
            if let Some(kind) = this.kind.get() {
                this.keep(this.typed(kind));
            }
        });
        when(&self.accept, |this| {
            let key = this.key_shown.borrow().clone();
            let server = this.server();
            this.server_key.replace(Some((server, key)));
            this.go_on();
        });
        let this = Rc::downgrade(self);
        self.kinds.connect_row_activated(move |_, _| {
            if let Some(this) = this.upgrade() {
                this.only_tests.set(false);
                this.go_on();
            }
        });
        // The buttons only know the window weakly: this keeps it until it is
        // closed.
        let kept = RefCell::new(Some(self.clone()));
        self.window.connect_close_request(move |_| {
            if let Some(this) = kept.take() {
                this.round.set(this.round.get() + 1);
                if this.connects() {
                    post(&this.sender, Message::StopConnecting);
                }
            }
            glib::Propagation::Proceed
        });
    }

    /// Whether the account is made by saying yes in the browser.
    fn connects(&self) -> bool {
        matches!(self.kind.get(), Some(Kind::Pixelfed | Kind::Commons))
    }

    /// Whether an SSH key signs in, and not a password.
    fn has_key(&self, kind: Kind) -> bool {
        kind == Kind::Sftp && self.fields.by_key.is_active()
    }

    /// Shows what signs in on the server, for the kind that is typed.
    fn show_way_in(&self) {
        let Some(kind) = self.kind.get() else {
            return;
        };
        let has_key = self.has_key(kind);
        self.fields.by.set_visible(kind == Kind::Sftp);
        self.fields.of_password.set_visible(!has_key);
        self.fields.of_key.set_visible(has_key);
    }

    /// Asks for the file of the key, first where these are: that folder is
    /// hidden.
    fn choose_key(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder()
            .title(tr("Choose your private key"))
            .modal(true)
            .build();
        let usual = glib::home_dir().join(".ssh");
        if usual.is_dir() {
            dialog.set_initial_folder(Some(&gio::File::for_path(usual)));
        }
        let this = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Some(asks) = this.upgrade().map(|this| this.window.clone()) else {
                return;
            };
            let chosen = dialog.open_future(Some(&asks)).await;
            let Some(this) = this.upgrade() else {
                return;
            };
            match chosen.map(|file| (file.path(), file)) {
                Ok((Some(path), _)) => this.fields.key_file.set_text(&path.to_string_lossy()),
                Ok((None, file)) => say(
                    &this.trouble,
                    &format!(
                        "{}: {}",
                        file.uri(),
                        tr("this file is not on your computer")
                    ),
                ),
                // Closing the dialog without choosing is not a failure.
                Err(error) if error.kind::<gtk::DialogError>().is_some() => {}
                Err(error) => say(&this.trouble, &error.to_string()),
            }
        });
    }

    fn dress_next(&self, icon: &str, words: &str, tooltip: &str) {
        dress_in_full(&self.next, icon, words);
        self.next.set_tooltip_text(Some(tooltip));
    }

    fn ask_kind(&self) {
        self.kind.set(None);
        self.quiet();
        self.title.set_text(&tr("What kind of account?"));
        self.about
            .set_text(&tr("You can add several, also of the same kind."));
        self.naming.set_visible(false);
        self.again.set_visible(false);
        self.test.set_visible(false);
        self.back.set_visible(false);
        self.pages.set_visible_child_name(KINDS);
        self.dress_next(
            "go-next-symbolic",
            &tr("Next"),
            &tr("Go on to what this kind of account needs"),
        );
        let row = self.kinds.selected_row();
        let row = row.or_else(|| self.kinds.row_at_index(0));
        if let Some(row) = row {
            self.kinds.select_row(Some(&row));
            row.grab_focus();
        }
    }

    fn ask_for(&self, kind: Kind) {
        self.kind.set(Some(kind));
        self.quiet();
        self.title.set_text(&kind.name());
        self.about.set_text(&kind.about());
        let usual = kind.way().map(|way| way.port().to_string());
        self.fields.port.set_placeholder_text(usual.as_deref());
        self.show_way_in();
        self.naming.set_visible(true);
        self.again
            .set_visible(self.connects() && self.first.id != 0);
        self.test.set_visible(true);
        self.back.set_visible(self.asks_kind);
        self.pages.set_visible_child_name(match kind {
            Kind::Sftp | Kind::Ftps | Kind::Ftp => SERVER,
            kind => kind.code(),
        });
        match (self.connects(), self.first.id) {
            (true, 0) => self.dress_next(
                "web-browser-symbolic",
                &tr("Connect"),
                &tr("Open it in your browser, where you say yes to rangée"),
            ),
            (false, 0) => self.dress_next(
                "list-add-symbolic",
                &tr("Add"),
                &tr("Try this account, and add it if it works"),
            ),
            (true, _) => self.dress_next(
                "object-select-symbolic",
                &tr("Save"),
                &tr("Keep what you changed"),
            ),
            (false, _) => self.dress_next(
                "object-select-symbolic",
                &tr("Save"),
                &tr("Try this account, and keep what you changed if it works"),
            ),
        }
        match kind {
            Kind::Pixelfed if self.first.id == 0 => self.fields.pixelfed.grab_focus(),
            Kind::Commons if self.first.id == 0 => self.next.grab_focus(),
            _ => self.fields.name.grab_focus(),
        };
    }

    /// Takes away what was said of the last try.
    fn quiet(&self) {
        self.round.set(self.round.get() + 1);
        self.waiting.set_visible(false);
        self.next.set_sensitive(true);
        // There is no key to try before the user said yes in the browser.
        self.test
            .set_sensitive(!self.connects() || self.first.id != 0);
        self.accept.set_visible(false);
        self.anyway.set_visible(false);
        say(&self.trouble, "");
        say(&self.said, "");
    }

    /// Another account that leads to the same place.
    fn same_as(&self, account: &Account) -> Option<&Account> {
        let mut known = self.known.iter();
        known.find(|known| known.id != account.id && known.is_same_place(account))
    }

    /// What is still to be typed.
    fn lacking(&self, kind: Kind) -> Option<String> {
        let fields = &self.fields;
        let empty =
            |entries: &[&gtk::Entry]| entries.iter().any(|entry| entry.text().trim().is_empty());
        // Those the keyring has are not typed again, or both are.
        let hidden = |entries: &[&gtk::PasswordEntry]| {
            let typed = entries.iter().filter(|entry| !entry.text().is_empty());
            let typed = typed.count();
            typed != entries.len() && !(typed == 0 && self.first.secret_saved)
        };
        match kind {
            Kind::S3 if empty(&[&fields.endpoint, &fields.bucket]) => {
                Some(tr("Type the endpoint and the name of the container first."))
            }
            Kind::S3 if hidden(&[&fields.key_id, &fields.secret]) => {
                Some(tr("Type both keys first."))
            }
            Kind::Sftp | Kind::Ftps | Kind::Ftp if empty(&[&fields.server, &fields.user]) => {
                Some(tr("Type the server and the user first."))
            }
            Kind::Sftp | Kind::Ftps | Kind::Ftp
                if !empty(&[&fields.port])
                    && !(fields.port.text().trim().parse::<u16>()).is_ok_and(|port| port > 0) =>
            {
                Some(tr("The port is a number, from 1 to 65535."))
            }
            Kind::Sftp | Kind::Ftps | Kind::Ftp
                if !empty(&[&fields.allowed]) && room_typed(&fields.allowed.text()).is_none() =>
            {
                Some(tr("The room is a number, as 100 MB or 10 GB."))
            }
            kind if self.has_key(kind) && empty(&[&fields.key_file]) => {
                Some(tr("Choose the file of your key first."))
            }
            Kind::Sftp | Kind::Ftps | Kind::Ftp
                if !self.has_key(kind)
                    && fields.password.text().is_empty()
                    && !(self.first.secret_saved && self.first.key_file.is_empty()) =>
            {
                Some(tr("Type the password first."))
            }
            Kind::Immich if empty(&[&fields.immich]) => {
                Some(tr("Give the address of Immich first"))
            }
            Kind::Immich if hidden(&[&fields.immich_key]) => Some(tr("Type the key first.")),
            Kind::Ovh if hidden(&fields.ovh.each_ref()) => Some(tr("Type the three codes first.")),
            Kind::Pixelfed if empty(&[&fields.pixelfed]) => {
                Some(tr("Type the address of your server first."))
            }
            kind => {
                let there = self.same_as(&self.typed(kind).account)?;
                Some(match kind {
                    Kind::Immich => tr(
                        "You have an account on this server already: give this one another name.",
                    ),
                    Kind::Ovh => {
                        tr("You have such an account already: give this one another name.")
                    }
                    _ => there_already(there),
                })
            }
        }
    }

    fn go_on(self: &Rc<Self>) {
        let Some(kind) = self.kind.get() else {
            let row = self.kinds.selected_row();
            let at = row.and_then(|row| usize::try_from(row.index()).ok());
            if let Some(kind) = at.and_then(|at| self.offered.get(at)) {
                self.ask_for(*kind);
            }
            return;
        };
        self.quiet();
        if let Some(why) = self.lacking(kind) {
            say(&self.trouble, &why);
            return;
        }
        let typed = self.typed(kind);
        let is_elsewhere = typed.account.address != self.first.address;
        if self.connects() && self.only_tests.get() && is_elsewhere {
            // The key of one server is not to be shown to another.
            say(
                &self.trouble,
                &tr("You changed the address: press Save first, to connect there."),
            );
        } else if !self.connects() || self.only_tests.get() {
            self.test(typed);
        } else if self.first.id != 0 && typed.account.address == self.first.address {
            self.keep(typed);
        } else {
            self.connect(kind);
        }
    }

    /// Has the user say yes in the browser.
    fn connect(&self, kind: Kind) {
        self.quiet();
        if let Some(why) = self.lacking(kind) {
            say(&self.trouble, &why);
            return;
        }
        post(
            &self.sender,
            match kind {
                Kind::Pixelfed => {
                    Message::ConnectPixelfed(address_typed(&self.fields.pixelfed.text()))
                }
                _ => Message::ConnectCommons,
            },
        );
    }

    /// The user said yes in the browser: the account is kept, unless it is
    /// one of the others. The browser may still be signed in there.
    pub fn connected(&self, connected: Connected) {
        let Some(kind) = self.kind.get() else {
            return;
        };
        self.quiet();
        let Connected { address, user, key } = connected;
        let typed = self.typed(kind);
        let account = Account {
            address,
            user,
            ..typed.account
        };
        if let Some(there) = self.same_as(&account) {
            let sign_out = tr(
                "To add another one, sign out of this one in your browser first, then connect again.",
            );
            say(
                &self.trouble,
                &format!("{} {sign_out}", there_already(there)),
            );
            return;
        }
        self.keep(Typed {
            account,
            secret: Secret::Typed(key),
            ..typed
        });
    }

    /// The server as it is typed, with its port when it is not the usual one.
    fn server(&self) -> String {
        let way = self.kind.get().and_then(Kind::way);
        let (server, port) = (self.fields.server.text(), self.fields.port.text());
        server_at(&server, &port, way.map(Way::port))
    }

    fn name(&self) -> String {
        self.fields.name.text().trim().to_string()
    }

    /// The account as it is typed.
    fn typed(&self, kind: Kind) -> Typed {
        let fields = &self.fields;
        let text = |entry: &gtk::Entry| entry.text().trim().to_string();
        let (address, bucket, user, secret) = match kind {
            Kind::S3 => {
                // Keys are copied with spaces around them.
                let key = |entry: &gtk::PasswordEntry| entry.text().trim().to_string();
                let (key_id, secret) = (key(&fields.key_id), key(&fields.secret));
                let both = match key_id.is_empty() && secret.is_empty() {
                    true => String::new(),
                    false => format!("{key_id}\n{secret}"),
                };
                let endpoint = address_typed(&fields.endpoint.text());
                (endpoint, text(&fields.bucket), String::new(), both)
            }
            // A password may begin or end with a space.
            Kind::Sftp | Kind::Ftps | Kind::Ftp => (
                self.server(),
                String::new(),
                text(&fields.user),
                match self.has_key(kind) {
                    true => fields.passphrase.text().to_string(),
                    false => fields.password.text().to_string(),
                },
            ),
            // The browser gives the rest.
            Kind::Pixelfed | Kind::Commons => (
                match kind {
                    Kind::Pixelfed => address_typed(&fields.pixelfed.text()),
                    _ => self.first.address.clone(),
                },
                String::new(),
                self.first.user.clone(),
                String::new(),
            ),
            Kind::Ovh => {
                let codes = fields.ovh.each_ref();
                let [application, secret, consumer] =
                    codes.map(|code| code.text().trim().to_string());
                let keys = Keys {
                    application,
                    secret,
                    consumer,
                };
                (
                    match self.first.address.is_empty() {
                        true => ovh::ADDRESS.to_string(),
                        false => self.first.address.clone(),
                    },
                    String::new(),
                    String::new(),
                    match keys.application.is_empty() {
                        true => String::new(),
                        false => keys.to_text(),
                    },
                )
            }
            Kind::Immich => (
                address_typed(&fields.immich.text()),
                String::new(),
                String::new(),
                fields.immich_key.text().trim().to_string(),
            ),
        };
        let (folder, site, site_folder) = match kind.way() {
            Some(_) => (
                text(&fields.folder),
                address_typed(&fields.site.text()),
                text(&fields.site_folder),
            ),
            None => Default::default(),
        };
        let allowed = (kind.way()).and_then(|_| room_typed(&fields.allowed.text()));
        let key_file = match self.has_key(kind) {
            true => file_typed(&fields.key_file.text()),
            false => String::new(),
        };
        // What the keyring has opens that key and no other, or is the
        // password.
        let is_kept =
            secret.is_empty() && self.first.secret_saved && self.first.key_file == key_file;
        let accepted = self.server_key.borrow().clone();
        let server_key = accepted
            .filter(|(server, _)| *server == address && kind == Kind::Sftp)
            .map(|(_, key)| key);
        Typed {
            account: Account {
                kind,
                name: self.name(),
                address,
                bucket,
                user,
                folder,
                site,
                site_folder,
                allowed,
                key_file,
                server_key,
                ..self.first.clone()
            },
            secret: match is_kept {
                true => Secret::KeptUnder(self.first.kept_under.clone()),
                false => Secret::Typed(secret),
            },
            then: self.then,
        }
    }

    fn keep(&self, typed: Typed) {
        post(&self.sender, Message::AccountTyped(Box::new(typed)));
        self.window.close();
    }

    /// Tries the account, away from the window, and keeps it if it works.
    fn test(self: &Rc<Self>, typed: Typed) {
        let round = self.round.get();
        self.waiting.set_visible(true);
        self.next.set_sensitive(false);
        self.test.set_sensitive(false);
        let this = Rc::downgrade(self);
        let (only_tests, wikimedia) = (self.only_tests.get(), self.wikimedia.clone());
        glib::spawn_future_local(async move {
            let tried = typed.clone();
            let tested = gio::spawn_blocking(move || match only_tests {
                true => tasks::test_account(&tried, wikimedia),
                false => tasks::try_account(&tried),
            })
            .await;
            let this = this.upgrade().filter(|this| this.round.get() == round);
            if let (Some(this), Ok(tested)) = (this, tested) {
                this.tell(tested, typed);
            }
        });
    }

    fn tell(&self, tested: Tested, typed: Typed) {
        self.quiet();
        match tested {
            Tested::Works => self.keep(typed),
            Tested::Tells(what) => say(&self.said, &what),
            Tested::Shows { key, warning } => {
                let compare = tr(
                    "This server shows the key below. If the company that hosts it gives the key of its server, compare them: they must be the same. No password is sent before you accept.",
                );
                say(&self.trouble, &warning);
                say(&self.said, &format!("{compare}\n{key}"));
                self.key_shown.replace(key);
                self.accept.set_visible(true);
            }
            Tested::Fails(why) => {
                say(&self.trouble, &why);
                self.anyway.set_visible(!self.only_tests.get());
            }
        }
    }

    /// Shows, under what the account needs, what is set of its backup; or how
    /// to begin one.
    pub fn add_backup(&self, panel: Option<&gtk::Box>) {
        match panel {
            Some(panel) => {
                if let Some(before) = panel.parent().and_downcast::<gtk::Box>() {
                    before.remove(panel);
                }
                self.backup.append(panel);
            }
            None => self.backup.append(&no_backup(&self.sender, self.first.id)),
        }
        self.backup.set_visible(true);
    }

    /// Goes to what is set of its backup.
    pub fn go_to_backup(&self) {
        setting_pages::scroll_to(&self.backup_title, &self.scrolled);
    }

    /// Has this done once the window is closed, whatever was done there.
    pub fn when_closed(&self, then: impl Fn() + 'static) {
        self.window.connect_close_request(move |_| {
            then();
            glib::Propagation::Proceed
        });
    }

    /// Says how the connection of an account goes, or why it failed.
    pub fn say(&self, said: &str) {
        self.waiting.set_visible(false);
        say(&self.said, said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_may_be_typed_without_its_beginning() {
        assert_eq!(address_typed(" s3.example/ "), "https://s3.example");
        assert_eq!(address_typed("https://s3.example"), "https://s3.example");
        assert_eq!(address_typed("http://127.0.0.1:9"), "http://127.0.0.1:9");
        assert_eq!(address_typed(" "), "");
    }

    #[test]
    fn a_port_is_kept_with_its_server_only_when_it_is_not_the_usual_one() {
        assert_eq!(server_at(" ftp.example ", "", Some(21)), "ftp.example");
        assert_eq!(server_at("ftp.example", "21", Some(21)), "ftp.example");
        assert_eq!(
            server_at("ftp.example", " 2121 ", Some(21)),
            "ftp.example:2121"
        );
        // It may also be typed with the server.
        assert_eq!(server_at("ftp.example:22", "", Some(21)), "ftp.example:22");
        assert_eq!(
            server_at("ftp.example:22", "2222", Some(21)),
            "ftp.example:2222"
        );
        assert_eq!(server_and_port("ftp.example:2121"), ("ftp.example", "2121"));
        assert_eq!(server_and_port("ftp.example"), ("ftp.example", ""));
    }

    #[test]
    fn the_folder_of_the_user_may_be_typed_short() {
        let home = glib::home_dir().join(".ssh/key");
        assert_eq!(file_typed(" ~/.ssh/key "), home.to_string_lossy());
        assert_eq!(file_typed("/keys/~/one"), "/keys/~/one");
    }

    #[test]
    fn the_room_of_a_subscription_is_read_with_or_without_its_unit() {
        for (typed, bytes) in [
            ("100", 100_000_000),
            ("100 MB", 100_000_000),
            ("100Mo", 100_000_000),
            ("1,5 Go", 1_500_000_000),
            (" 2 TB ", 2_000_000_000_000),
        ] {
            assert_eq!(room_typed(typed), Some(bytes), "{typed}");
            assert_eq!(room_typed(&room_written(bytes)), Some(bytes), "{typed}");
        }
        for wrong in ["", "0", "a lot", "10 photos", "1.2.3 GB", "-5"] {
            assert_eq!(room_typed(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn only_the_kinds_that_can_do_it_are_offered() {
        let kinds = |then: Then| Kind::ALL.into_iter().filter(move |kind| then.takes(*kind));
        assert_eq!(kinds(Then::Nothing).count(), Kind::ALL.len());
        assert!(kinds(Then::Duplicate(1)).eq([Kind::S3]));
        assert!(kinds(Then::BackUp).eq([Kind::S3, Kind::Sftp, Kind::Ftps, Kind::Ftp]));
    }
}
