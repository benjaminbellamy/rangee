//! The guide that adds a place online, one question at a time: a storage for
//! the backup, or a place for shared albums. Nothing is kept of what is typed
//! until the place was tried.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::gio;
use gtk::glib;
use rangee_core::backup::Albums;
use rangee_core::web_space::Way;

use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::online_backup::{GUIDE, PassphraseFields, called, column, note, say, secret_field};
use crate::settings::{SharedPlace, Storage};
use crate::shared_places::{WAYS, field, way_name};
use crate::takeaway::{Source, Takeaway};
use crate::tasks;
use crate::window::{block_spinner, left_label, setting_note};

const WIDTH: i32 = 860;
const HEIGHT: i32 = 560;
const STEPS_WIDTH: i32 = 36;
const ALBUMS_HEIGHT: i32 = 260;

/// What the place is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Backup,
    SharedAlbums,
}

/// Who keeps what is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Company {
    Ovh,
    OtherS3,
    WebHosting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Company,
    Container,
    Keys,
    Passphrase,
    Albums,
    Server,
    Website,
    Password,
    Test,
}

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Company => "company",
            Step::Container => "container",
            Step::Keys => "keys",
            Step::Passphrase => "passphrase",
            Step::Albums => "albums",
            Step::Server => "server",
            Step::Website => "website",
            Step::Password => "password",
            Step::Test => "test",
        }
    }
}

fn steps(purpose: Purpose, company: Company) -> &'static [Step] {
    match (purpose, company) {
        (Purpose::Backup, _) => &[
            Step::Company,
            Step::Container,
            Step::Keys,
            Step::Passphrase,
            Step::Albums,
            Step::Test,
        ],
        (Purpose::SharedAlbums, Company::WebHosting) => &[
            Step::Company,
            Step::Server,
            Step::Password,
            Step::Website,
            Step::Test,
        ],
        (Purpose::SharedAlbums, _) => &[Step::Company, Step::Container, Step::Keys, Step::Test],
    }
}

/// An address as it is typed, or copied from a page: `https://` may be left
/// out.
fn address_typed(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    if text.is_empty() || text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    }
}

/// The places there are already.
pub struct Places {
    pub storages: Vec<Storage>,
    pub shared: Vec<SharedPlace>,
    /// The albums of the drive in use.
    pub albums: Vec<String>,
}

impl Places {
    /// Why a container cannot be added, if it cannot: others see what a
    /// container for shared albums holds, so a backup is never beside it.
    fn refuses(&self, purpose: Purpose, address: &str, bucket: &str) -> Option<String> {
        let same = |an_address: &str, a_bucket: &str| {
            an_address.eq_ignore_ascii_case(address) && a_bucket == bucket
        };
        let for_backup = self
            .storages
            .iter()
            .any(|storage| same(&storage.address, &storage.bucket));
        let for_shared = self
            .shared
            .iter()
            .any(|place| place.way.is_none() && same(&place.address, &place.bucket));
        match purpose {
            Purpose::Backup if for_shared => Some(tr(
                "This container is for the albums you share: others can see what is in it. The backup needs another container, only for it.",
            )),
            Purpose::SharedAlbums if for_backup => Some(tr(
                "This container is for your backup, which nobody else may see. Shared albums need another container, only for them.",
            )),
            Purpose::Backup if for_backup => {
                Some(tr("This container is in your list of storages already."))
            }
            Purpose::SharedAlbums if for_shared => {
                Some(tr("This container is in your list of places already."))
            }
            _ => None,
        }
    }
}

/// A place to add, with the secrets that go to the keyring.
#[derive(Clone)]
pub enum NewPlace {
    Backup {
        storage: Storage,
        key_id: String,
        secret: String,
        passphrase: String,
    },
    SharedAlbums {
        place: SharedPlace,
        secret: String,
    },
}

/// What came of trying a place.
pub enum Tested {
    /// With what is to be known of it.
    Works(String),
    /// Its server shows this key, to be accepted first.
    Shows {
        key: String,
        warning: String,
    },
    Fails(String),
}

/// Choices of which one is ticked, each with a line that explains it.
fn choices<const N: usize>(of: &gtk::Box, texts: [(String, String); N]) -> [gtk::CheckButton; N] {
    let mut first: Option<gtk::CheckButton> = None;
    texts.map(|(name, about)| {
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.append(&left_label(&name, None));
        let about = left_label(&about, Some("caption"));
        about.add_css_class("dim-label");
        words.append(&about);
        let choice = gtk::CheckButton::new();
        choice.set_child(Some(&words));
        choice.update_property(&[gtk::accessible::Property::Label(&name)]);
        choice.set_group(first.as_ref());
        choice.set_active(first.is_none());
        first.get_or_insert_with(|| choice.clone());
        of.append(&choice);
        choice
    })
}

fn named(of: &gtk::Box, name: &str, control: &impl IsA<gtk::Widget>) {
    let label = left_label(name, Some("caption"));
    label.add_css_class("dim-label");
    of.append(&label);
    of.append(control);
}

/// What to do at OVH, beside the fields it is for.
fn at_ovh(sender: &Sender<Message>, steps: &[String]) -> gtk::Box {
    let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
    side.append(&left_label(&tr("At OVH"), Some("heading")));
    for step in steps {
        let step = left_label(step, None);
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

/// How to make the container at OVH.
fn container_at_ovh(purpose: Purpose) -> [String; 5] {
    [
        tr(
            "1. Open the OVH console and create a “Public Cloud” project. It asks for a way to pay: you pay each month for the room you use.",
        ),
        tr(
            "2. In the project, open “Storage”, then “Object Storage”. In the “Containers” tab, press “Create an object container”.",
        ),
        match purpose {
            Purpose::Backup => tr(
                "3. Under “Container type”, choose “S3-compatible API”. Give it a name in small letters. Choose a region far from your home. Turn “Versioning” on: a file deleted by mistake can then be brought back.",
            ),
            Purpose::SharedAlbums => tr(
                "3. Under “Container type”, choose “S3-compatible API”. Give it a name in small letters that says nothing private: it shows in the links. Leave “Versioning” off: what you stop sharing is then really deleted.",
            ),
        },
        tr(
            "4. Under “User”, press “Create a user”. OVH shows an “Access key” and a “Secret key”: copy both at once, the next question asks for them.",
        ),
        tr(
            "5. Once the container is created, press its name. In the “Overview” tab, under “Connection details”, copy the “Endpoint” and type it here.",
        ),
    ]
}

struct Guide {
    dialog: adw::Dialog,
    sender: Sender<Message>,
    purpose: Purpose,
    known: Places,
    pages: gtk::Stack,
    at: Cell<Step>,
    counted: gtk::Label,
    /// Why the next question is not shown yet.
    trouble: gtk::Label,
    cancel: gtk::Button,
    back: gtk::Button,
    next: gtk::Button,
    /// Adds the place although it did not work.
    anyway: gtk::Button,
    companies: Vec<(Company, gtk::CheckButton)>,
    /// Shown when the company is OVH.
    at_ovh: Vec<gtk::Box>,
    address: gtk::Entry,
    bucket: gtk::Entry,
    key_id: gtk::PasswordEntry,
    secret: gtk::PasswordEntry,
    passphrase: PassphraseFields,
    all_albums: gtk::CheckButton,
    albums: Vec<(String, gtk::CheckButton)>,
    way: gtk::DropDown,
    server: gtk::Entry,
    user: gtk::Entry,
    password: gtk::PasswordEntry,
    folder: gtk::Entry,
    site: gtk::Entry,
    /// The key of the server the user accepted, for this server.
    server_key: RefCell<Option<(String, String)>>,
    /// The passphrase once more, when the backup opens with it.
    takeaway: Rc<Takeaway>,
    waiting: gtk::Box,
    said: gtk::Label,
    accept: gtk::Button,
    key_shown: RefCell<String>,
    /// Which test is waited for: the answer to an earlier one is not shown.
    round: Cell<u32>,
    /// Set once the place is added.
    done: Cell<bool>,
}

/// Opens the guide.
pub fn open(
    parent: &impl IsA<gtk::Widget>,
    sender: &Sender<Message>,
    purpose: Purpose,
    known: Places,
) {
    let pages = gtk::Stack::new();
    pages.set_vhomogeneous(false);
    pages.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let page = |step: Step, question: &str, about: &str| {
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
        fields.set_hexpand(true);
        fields.append(&left_label(question, Some("title-3")));
        if !about.is_empty() {
            fields.append(&setting_note(about));
        }
        let sides = gtk::Box::new(gtk::Orientation::Horizontal, 36);
        sides.append(&fields);
        pages.add_named(&sides, Some(step.name()));
        (fields, sides)
    };

    // Who keeps it.
    let (company, _) = match purpose {
        Purpose::Backup => page(
            Step::Company,
            &tr("Which company keeps your backup?"),
            &tr(
                "You rent room online from a company, and rangée sends your photos there, encrypted: the company sees neither the photos nor their names.",
            ),
        ),
        Purpose::SharedAlbums => page(
            Step::Company,
            &tr("Where do your shared albums go?"),
            &tr(
                "A shared album is a web page: it needs a place online. Whoever has its link sees it.",
            ),
        ),
    };
    let ovh = (
        "OVH".to_string(),
        tr("The guide says what to do there, step by step"),
    );
    let other = (
        tr("Another company that offers S3"),
        tr("S3 is a common way to rent room online: many companies offer it"),
    );
    let companies: Vec<(Company, gtk::CheckButton)> = match purpose {
        Purpose::Backup => [Company::Ovh, Company::OtherS3]
            .into_iter()
            .zip(choices(&company, [ovh, other]))
            .collect(),
        Purpose::SharedAlbums => [Company::Ovh, Company::OtherS3, Company::WebHosting]
            .into_iter()
            .zip(choices(
                &company,
                [
                    ovh,
                    other,
                    (
                        tr("My web hosting"),
                        tr(
                            "You have a website already: the albums go beside it, and their links begin with its address",
                        ),
                    ),
                ],
            ))
            .collect(),
    };

    // An S3 container.
    let (container, sides) = page(
        Step::Container,
        &tr("Which container?"),
        &match purpose {
            Purpose::Backup => tr(
                "A container is the place your backup goes to. Others say bucket. Use one only for the backup.",
            ),
            Purpose::SharedAlbums => tr(
                "A container is the place your albums go to. Others say bucket. Use one only for shared albums.",
            ),
        },
    );
    let address = field(
        "https://s3.gra.io.cloud.ovh.net",
        &tr("The endpoint of the storage: the address its company gives for it"),
    );
    let bucket = field("", &tr("The name you gave to the container"));
    named(&container, &tr("Name of the container"), &bucket);
    named(&container, &tr("Endpoint"), &address);
    let making = at_ovh(sender, &container_at_ovh(purpose));
    sides.append(&making);

    let (keys, sides) = page(
        Step::Keys,
        &tr("Which keys open it?"),
        &tr("They are kept in the keyring of your computer, never on the drive."),
    );
    let key_id = secret_field(
        &keys,
        &tr("Access key"),
        &tr("The first of the two keys the company gives for this container"),
    );
    let secret = secret_field(
        &keys,
        &tr("Secret key"),
        &tr("The second of the two keys the company gives for this container"),
    );
    let user_made = at_ovh(
        sender,
        &[tr(
            "These are the two keys OVH showed when you created the user, at step 4.",
        )],
    );
    sides.append(&user_made);

    let (locks, _) = page(
        Step::Passphrase,
        &tr("Which passphrase locks the backup?"),
        &tr(
            "Choose one and type it twice, or have it generated. If this container holds a backup already, type the passphrase of that backup.",
        ),
    );
    let passphrase = PassphraseFields::new();
    locks.append(&passphrase.root);
    locks.append(&left_label(
        &tr(
            "Write it on paper and keep it away from your computer. Without it nobody can open the backup, not even you: nothing can replace it.",
        ),
        Some("warning"),
    ));

    let (which, _) = page(
        Step::Albums,
        &tr("Which albums are backed up?"),
        &tr("You can change this at any time, for each album."),
    );
    let [all_albums, some_albums] = choices(
        &which,
        [
            (
                tr("All the albums"),
                tr("Those you have, and those to come"),
            ),
            (
                tr("Only those I tick"),
                tr("An album to come is not backed up until you say so"),
            ),
        ],
    );
    let ticks = column();
    let albums: Vec<(String, gtk::CheckButton)> = known
        .albums
        .iter()
        .map(|album| {
            let tick = gtk::CheckButton::with_label(album);
            ticks.append(&tick);
            (album.clone(), tick)
        })
        .collect();
    let list = gtk::ScrolledWindow::new();
    list.set_hscrollbar_policy(gtk::PolicyType::Never);
    list.set_propagate_natural_height(true);
    list.set_max_content_height(ALBUMS_HEIGHT);
    list.set_margin_start(28);
    list.set_child(Some(&ticks));
    some_albums
        .bind_property("active", &list, "visible")
        .sync_create()
        .build();
    which.append(&list);

    // A web space.
    let (web, _) = page(
        Step::Server,
        &tr("Which server?"),
        &tr(
            "Your hosting company gives the server, the user and the password, often under “FTP access”. FTP without encryption would show your password to others: rangée does not use it.",
        ),
    );
    let names = [WAYS[1], WAYS[2]].map(way_name);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let way = gtk::DropDown::from_strings(&names);
    way.set_halign(gtk::Align::Start);
    way.set_tooltip_text(Some(&tr(
        "What your storage or your hosting company gives you. With both SFTP and FTP, choose SFTP",
    )));
    let server = field(
        "ftp.example.org",
        &tr("The name of the server, as your hosting company gives it"),
    );
    let user = field("", &tr("Your name on this server"));
    named(&web, &tr("Kind"), &way);
    named(&web, &tr("Server"), &server);
    named(&web, &tr("User"), &user);

    let (word, _) = page(
        Step::Password,
        &tr("Which password?"),
        &tr(
            "It is kept in the keyring of your computer, never on the drive. It is only sent to the server you gave.",
        ),
    );
    let password = secret_field(
        &word,
        &tr("Password"),
        &tr("The password of this user on the server"),
    );

    let (shows, _) = page(
        Step::Website,
        &tr("Where do others see the albums?"),
        &tr(
            "Example: when the files of www.example.org are in the folder “www”, type the folder “www/photos” and the address “https://www.example.org/photos”.",
        ),
    );
    let folder = field(
        "www/photos",
        &tr("The folder of the server the albums go to"),
    );
    let site = field(
        "https://www.example.org/photos",
        &tr("The address that shows this folder in a browser"),
    );
    named(&shows, &tr("Folder on the server"), &folder);
    named(
        &shows,
        &tr("Address of the website that shows this folder"),
        &site,
    );

    // The test.
    let (tries, _) = page(Step::Test, &tr("Does it work?"), "");
    let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    waiting.append(&block_spinner(24));
    waiting.append(&left_label(&tr("Trying this place…"), None));
    let said = note();
    let accept = gtk::Button::new();
    dress_in_full(&accept, "object-select-symbolic", &tr("Accept this server"));
    accept.set_tooltip_text(Some(&tr(
        "Send the password to this server from now on, and to no other",
    )));
    accept.set_halign(gtk::Align::Start);
    tries.append(&waiting);
    tries.append(&said);
    tries.append(&accept);
    let takeaway = Takeaway::new();
    let about = left_label(&tr("The passphrase"), Some("heading"));
    about.set_margin_top(12);
    takeaway
        .root
        .bind_property("visible", &about, "visible")
        .sync_create()
        .build();
    tries.append(&about);
    tries.append(&takeaway.root);

    let pressed = |icon: &str, words: &str, tooltip: &str| {
        let button = gtk::Button::new();
        dress_in_full(&button, icon, words);
        button.set_tooltip_text(Some(tooltip));
        button
    };
    let cancel = pressed(
        "window-close-symbolic",
        &tr("Cancel"),
        &tr("Close this guide. Nothing you typed is kept"),
    );
    let back = pressed(
        "go-previous-symbolic",
        &tr("Back"),
        &tr("Go back to the question before"),
    );
    let next = gtk::Button::new();
    let anyway = pressed(
        "list-add-symbolic",
        &tr("Add it anyway"),
        &tr("Put this place in the list as it is, to correct it later on its page"),
    );
    let counted = gtk::Label::new(None);
    counted.add_css_class("dim-label");
    counted.set_hexpand(true);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&cancel);
    buttons.append(&counted);
    buttons.append(&anyway);
    buttons.append(&back);
    buttons.append(&next);
    let trouble = note();
    trouble.add_css_class("error");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.append(&pages);
    content.append(&trouble);
    for side in [&content, &buttons] {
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
    view.add_bottom_bar(&buttons);
    let dialog = adw::Dialog::new();
    dialog.set_title(&match purpose {
        Purpose::Backup => tr("Add an online storage"),
        Purpose::SharedAlbums => tr("Add a place for shared albums"),
    });
    dialog.set_content_width(WIDTH);
    dialog.set_content_height(HEIGHT);
    dialog.set_child(Some(&view));
    dialog.set_default_widget(Some(&next));

    let guide = Rc::new(Guide {
        dialog,
        sender: sender.clone(),
        purpose,
        known,
        pages,
        at: Cell::new(Step::Company),
        counted,
        trouble,
        cancel,
        back,
        next,
        anyway,
        companies,
        at_ovh: vec![making, user_made],
        address,
        bucket,
        key_id,
        secret,
        passphrase,
        all_albums,
        albums,
        way,
        server,
        user,
        password,
        folder,
        site,
        server_key: RefCell::default(),
        takeaway,
        waiting,
        said,
        accept,
        key_shown: RefCell::default(),
        round: Cell::new(0),
        done: Cell::new(false),
    });
    guide.listen();
    guide.show(Step::Company);
    guide.dialog.present(Some(parent));
}

impl Guide {
    fn listen(self: &Rc<Self>) {
        for entry in [
            &self.address,
            &self.bucket,
            &self.server,
            &self.user,
            &self.folder,
            &self.site,
        ] {
            entry.set_activates_default(true);
        }
        for entry in [&self.key_id, &self.secret, &self.password] {
            entry.set_property("activates-default", true);
        }
        let when = |button: &gtk::Button, does: fn(&Rc<Guide>)| {
            let guide = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(guide) = guide.upgrade() {
                    does(&guide);
                }
            });
        };
        when(&self.cancel, |guide| {
            guide.dialog.close();
        });
        when(&self.back, |guide| guide.turn(-1));
        when(&self.next, Guide::go_on);
        when(&self.anyway, |guide| {
            guide.add(false);
            guide.dialog.close();
        });
        when(&self.accept, |guide| {
            let key = guide.key_shown.borrow().clone();
            let server = guide.server.text().trim().to_string();
            guide.server_key.replace(Some((server, key)));
            guide.test();
        });
        // Each company has its own number of questions.
        for (_, button) in &self.companies {
            let guide = Rc::downgrade(self);
            button.connect_toggled(move |_| {
                if let Some(guide) = guide.upgrade() {
                    guide.count();
                }
            });
        }
        // The buttons only know the guide weakly: it lives as long as its
        // window does.
        let kept = RefCell::new(Some(self.clone()));
        self.dialog.connect_closed(move |_| {
            if let Some(guide) = kept.take() {
                guide.round.set(guide.round.get() + 1);
            }
        });
    }

    fn company(&self) -> Company {
        let chosen = self.companies.iter().find(|(_, button)| button.is_active());
        chosen.map_or(Company::Ovh, |(company, _)| *company)
    }

    fn steps(&self) -> &'static [Step] {
        steps(self.purpose, self.company())
    }

    fn place(&self) -> usize {
        let at = self.steps().iter().position(|step| *step == self.at.get());
        at.unwrap_or_default()
    }

    fn turn(self: &Rc<Self>, by: isize) {
        let to = self.place().saturating_add_signed(by);
        if let Some(step) = self.steps().get(to) {
            self.show(*step);
        }
    }

    fn show(self: &Rc<Self>, step: Step) {
        self.at.set(step);
        // An answer still on its way is no longer waited for.
        self.round.set(self.round.get() + 1);
        for side in &self.at_ovh {
            side.set_visible(self.company() == Company::Ovh);
        }
        if let NewPlace::Backup { storage, .. } = self.typed() {
            self.passphrase.is_for(&called(&storage), None);
            self.takeaway.is_for(&called(&storage));
        }
        self.pages.set_visible_child_name(step.name());
        self.count();
        say(&self.trouble, "");
        self.back.set_visible(step != Step::Company);
        self.anyway.set_visible(false);
        self.next.set_visible(true);
        dress_in_full(&self.next, "go-next-symbolic", &tr("Next"));
        self.next
            .set_tooltip_text(Some(&tr("Go on to the next question")));
        let first: Option<&gtk::Widget> = match step {
            Step::Container => Some(self.bucket.upcast_ref()),
            Step::Keys => Some(self.key_id.upcast_ref()),
            Step::Server => Some(self.server.upcast_ref()),
            Step::Password => Some(self.password.upcast_ref()),
            Step::Website => Some(self.folder.upcast_ref()),
            Step::Passphrase => Some(self.passphrase.first.upcast_ref()),
            Step::Company | Step::Albums | Step::Test => None,
        };
        if let Some(field) = first {
            field.grab_focus();
        }
        if step == Step::Test {
            self.test();
        }
    }

    fn count(&self) {
        self.counted.set_text(
            &tr("Step {at} of {all}")
                .replace("{at}", &(self.place() + 1).to_string())
                .replace("{all}", &self.steps().len().to_string()),
        );
    }

    /// What the question shown still lacks.
    fn lacking(&self) -> Option<String> {
        let empty =
            |entries: &[&gtk::Entry]| entries.iter().any(|entry| entry.text().trim().is_empty());
        let hidden = |entries: &[&gtk::PasswordEntry]| {
            entries.iter().any(|entry| entry.text().trim().is_empty())
        };
        match self.at.get() {
            Step::Container if empty(&[&self.address, &self.bucket]) => {
                Some(tr("Type the endpoint and the name of the container first."))
            }
            Step::Container => self.known.refuses(
                self.purpose,
                &address_typed(&self.address.text()),
                self.bucket.text().trim(),
            ),
            Step::Keys if hidden(&[&self.key_id, &self.secret]) => {
                Some(tr("Type both keys first."))
            }
            Step::Passphrase => self.passphrase.wrong(),
            Step::Server if empty(&[&self.server, &self.user]) => {
                Some(tr("Type the server and the user first."))
            }
            Step::Password if hidden(&[&self.password]) => Some(tr("Type the password first.")),
            Step::Website if empty(&[&self.site]) => {
                Some(tr("Type the address of the website first."))
            }
            _ => None,
        }
    }

    fn go_on(self: &Rc<Self>) {
        if self.done.get() {
            self.dialog.close();
        } else if self.at.get() == Step::Test {
            self.test();
        } else {
            match self.lacking() {
                Some(why) => say(&self.trouble, &why),
                None => self.turn(1),
            }
        }
    }

    /// The albums that go to the storage.
    fn sends(&self) -> Albums {
        if self.all_albums.is_active() {
            return Albums::all();
        }
        let mut sends = Albums::default();
        for (album, tick) in &self.albums {
            if tick.is_active() {
                sends.say(Some(album), Some(true));
            }
        }
        sends
    }

    /// The place as it was typed.
    fn typed(&self) -> NewPlace {
        let text = |entry: &gtk::Entry| entry.text().trim().to_string();
        let key_id = self.key_id.text().trim().to_string();
        let secret = self.secret.text().trim().to_string();
        let (address, bucket) = (address_typed(&self.address.text()), text(&self.bucket));
        if self.purpose == Purpose::Backup {
            return NewPlace::Backup {
                storage: Storage {
                    address,
                    bucket,
                    receives: true,
                    sends: self.sends(),
                    ..Storage::default()
                },
                key_id,
                secret,
                passphrase: self.passphrase.first.text().to_string(),
            };
        }
        if self.company() != Company::WebHosting {
            return NewPlace::SharedAlbums {
                place: SharedPlace {
                    address,
                    bucket,
                    ..SharedPlace::default()
                },
                secret: format!("{key_id}\n{secret}"),
            };
        }
        let way = WAYS[1 + self.way.selected() as usize];
        let server = text(&self.server);
        let accepted = self.server_key.borrow().clone();
        let server_key = accepted
            .filter(|(accepted, _)| *accepted == server && way == Some(Way::Sftp))
            .map(|(_, key)| key);
        NewPlace::SharedAlbums {
            place: SharedPlace {
                way,
                server,
                user: text(&self.user),
                folder: text(&self.folder),
                site: address_typed(&self.site.text()),
                server_key,
                ..SharedPlace::default()
            },
            // It may begin or end with a space.
            secret: self.password.text().to_string(),
        }
    }

    /// Has the place added; `opened` when its backup opens with the
    /// passphrase.
    fn add(&self, opened: bool) {
        let mut new = self.typed();
        if let NewPlace::Backup { passphrase, .. } = &mut new
            && !opened
        {
            passphrase.clear();
        }
        post(&self.sender, Message::PlaceTyped(Box::new(new)));
    }

    /// Tries the place, away from the window, and adds it if it works.
    fn test(self: &Rc<Self>) {
        let round = self.round.get() + 1;
        self.round.set(round);
        self.waiting.set_visible(true);
        self.accept.set_visible(false);
        self.next.set_visible(false);
        self.anyway.set_visible(false);
        say(&self.said, "");
        say(&self.trouble, "");
        let (guide, new) = (Rc::downgrade(self), self.typed());
        glib::spawn_future_local(async move {
            let tested = gio::spawn_blocking(move || tasks::try_place(&new)).await;
            let guide = guide.upgrade().filter(|guide| guide.round.get() == round);
            if let (Some(guide), Ok(tested)) = (guide, tested) {
                guide.tell(tested);
            }
        });
    }

    fn tell(&self, tested: Tested) {
        self.waiting.set_visible(false);
        match tested {
            Tested::Works(told) => {
                self.add(true);
                if let NewPlace::Backup { passphrase, .. } = self.typed() {
                    self.takeaway.offer(Some(Source::Shown(passphrase)));
                }
                self.done.set(true);
                say(&self.said, &format!("{told}\n\n{}", self.what_now()));
                self.cancel.set_visible(false);
                self.back.set_visible(false);
                self.next.set_visible(true);
                dress_in_full(&self.next, "object-select-symbolic", &tr("Done"));
                self.next.set_tooltip_text(Some(&tr("Close this guide")));
                self.next.grab_focus();
            }
            Tested::Shows { key, warning } => {
                let compare = tr(
                    "This server shows the key below. If your hosting company gives the key of its server, compare them: they must be the same. No password is sent before you accept.",
                );
                say(&self.trouble, &warning);
                say(&self.said, &format!("{compare}\n{key}"));
                self.key_shown.replace(key);
                self.accept.set_visible(true);
            }
            Tested::Fails(why) => {
                let what_now = tr("Go back to correct what you typed, or try again.");
                say(&self.trouble, &format!("{why}\n{what_now}"));
                self.anyway.set_visible(true);
                self.next.set_visible(true);
                dress_in_full(&self.next, "view-refresh-symbolic", &tr("Try again"));
                self.next
                    .set_tooltip_text(Some(&tr("Ask this place again, as it was typed")));
            }
        }
    }

    /// What is to be done once the place is added.
    fn what_now(&self) -> String {
        if self.purpose == Purpose::SharedAlbums {
            return tr("To share an album: open it, then press Share, “By a link…”.");
        }
        if self.all_albums.is_active() {
            return tr("Nothing is sent yet: press “Back up now” when you are ready.");
        }
        let ticked = self.albums.iter().filter(|(_, tick)| tick.is_active());
        match ticked.count() {
            0 => tr("No album is ticked: say which ones to back up on the page of the albums."),
            count => ngettext(
                "{} album is ticked. Nothing is sent yet: press “Back up now” when you are ready.",
                "{} albums are ticked. Nothing is sent yet: press “Back up now” when you are ready.",
                count as u32,
            )
            .replace("{}", &count.to_string()),
        }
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
    fn a_container_is_for_the_backup_or_for_shared_albums_never_both() {
        let known = Places {
            storages: vec![Storage {
                address: "https://s3.example".to_string(),
                bucket: "backup".to_string(),
                ..Storage::default()
            }],
            shared: vec![SharedPlace {
                address: "https://s3.example".to_string(),
                bucket: "albums".to_string(),
                ..SharedPlace::default()
            }],
            albums: Vec::new(),
        };
        let refused = |purpose, bucket| known.refuses(purpose, "https://S3.example", bucket);
        let (backup, shared) = (Purpose::Backup, Purpose::SharedAlbums);
        assert!(
            refused(backup, "albums")
                .unwrap()
                .contains("others can see")
        );
        assert!(refused(shared, "backup").unwrap().contains("nobody else"));
        assert!(refused(backup, "backup").unwrap().contains("already"));
        assert!(refused(shared, "albums").unwrap().contains("already"));
        assert_eq!(refused(backup, "new"), None);
        assert_eq!(refused(shared, "new"), None);
        assert_eq!(
            known.refuses(backup, "https://other.example", "albums"),
            None
        );
    }

    #[test]
    fn each_place_is_asked_only_what_it_needs() {
        use Company::*;
        for company in [Ovh, OtherS3, WebHosting] {
            for purpose in [Purpose::Backup, Purpose::SharedAlbums] {
                let asked = steps(purpose, company);
                assert_eq!(asked.first(), Some(&Step::Company));
                assert_eq!(asked.last(), Some(&Step::Test));
                let locks = asked.contains(&Step::Passphrase);
                assert_eq!(locks, purpose == Purpose::Backup);
            }
        }
        let web = steps(Purpose::SharedAlbums, WebHosting);
        assert!(web.contains(&Step::Password) && !web.contains(&Step::Keys));
    }
}
