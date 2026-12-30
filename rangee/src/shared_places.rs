//! Where albums shared by a link go: which accounts, and what a server is
//! asked beside. How that is set up in the settings.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use rangee_core::Error;
use rangee_core::web_space::Refusal;

use crate::account_window::{Then, address_typed, field};
use crate::accounts::{self, Account, Kind};
use crate::message::{Message, post};
use crate::online_backup::{self, button, column, note, say};
use crate::setting_pages;
use crate::settings::{Settings, SharedPlace};

/// What a place lacks for albums to go there, or `None`.
pub fn lacks(place: &SharedPlace) -> Option<String> {
    let site = || tr("The address of its website is lacking");
    (place.account.lacks()).or_else(|| (!place.is_named()).then(site))
}

/// How a place stands, `used` being the one new shared albums go to.
fn state_of(place: &SharedPlace, used: Option<u32>) -> String {
    lacks(place).unwrap_or_else(|| {
        if used == Some(place.id) {
            tr("Ready. New shared albums go there")
        } else {
            tr("Ready")
        }
    })
}

/// What is left on a server, said so.
pub fn space_said(left: u64) -> String {
    tr("{} left on the server").replace("{}", &gtk::glib::format_size(left))
}

pub fn space_tooltip() -> String {
    tr(
        "As the server says it. Some hosting companies tell what is left on a whole disk that you share with other customers",
    )
}

/// What a trouble with an account that holds files means, and what to do.
pub fn trouble(error: &Error, account: &Account) -> String {
    match error {
        Error::WebSpace(refusal) => match refusal {
            Refusal::NoSite(_) => {
                tr("The address of the website is not one: it begins with https://")
            }
            Refusal::NoServer(_) => tr("The name of the server is not one. Copy it again."),
            Refusal::NoFolder(_) => {
                tr("The folder is not one: type names with “/” between them, and no “..”.")
            }
            Refusal::NotAccepted => tr("You did not accept its server yet: edit its account, and press Save"),
            Refusal::OtherServer(_) => tr(
                "This server is not the one you accepted. Either your hosting company changed its key, or another server answers in its place. Ask the company before you accept it. Your password was not sent.",
            ),
            Refusal::WrongPassword => tr("The server refuses this user or this password."),
            Refusal::WrongKey => tr(
                "The server refuses this user or this key. The company that hosts it is to know the public half of the key: the file whose name ends with “.pub”.",
            ),
            Refusal::KeyLocked => tr(
                "A passphrase protects this key, and the one you gave does not open it.",
            ),
            Refusal::NoKey(file, why) => tr(
                "{} is not a private key that rangée can use. Choose the file whose name does not end with “.pub”.",
            )
            .replace("{}", file)
                + &format!(" ({why})"),
            Refusal::Full => tr("No room is left on the server."),
            Refusal::Closed => tr(
                "The files arrive, but nobody can open them. At OVH, let the user of these keys administer this container.",
            ),
            Refusal::NotShown(site) => tr(
                "The files arrive on the server, but {} does not show them. Check the folder and the address of the website: that address must show that folder.",
            )
            .replace("{}", site),
            Refusal::Other(why) => format!("{} {why}", tr("The server says:")),
        },
        Error::Unreachable(why) if account.kind != Kind::S3 => format!(
            "{} ({why})",
            tr("The server or the website does not answer. Check their names, and your Internet connection.")
        ),
        _ => online_backup::trouble(error),
    }
}

/// The fields and buttons of the settings.
pub struct Setup {
    /// The accounts that hold shared albums.
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    /// Which account new shared albums go to.
    pub choice: gtk::DropDown,
    offered: Rc<RefCell<Vec<Option<u32>>>>,
    /// What the page of a place is about, and how that place stands.
    pub title: gtk::Label,
    pub stands: gtk::Label,
    pub account: accounts::Shown,
    /// Hold what is asked of a server, and what is told of S3.
    pub fields_of_web: gtk::Box,
    pub told_of_s3: gtk::Label,
    pub folder: gtk::Entry,
    pub site: gtk::Entry,
    pub test: gtk::Button,
    pub said: gtk::Label,
    pub stop: gtk::Button,
    edited: Rc<Cell<Option<u32>>>,
    filling: Rc<Cell<bool>>,
    sender: Sender<Message>,
}

impl Setup {
    pub fn new(sender: &Sender<Message>) -> Setup {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let edited = Rc::new(Cell::new(None));
        let filling = Rc::new(Cell::new(false));
        let folder = field(
            "www/photos",
            &tr("The folder of the server the shared albums go in"),
        );
        let site = field(
            "https://photos.example.org",
            &tr("The address that shows this folder in a browser: links begin with it"),
        );
        for entry in [&folder, &site] {
            let (folder, site) = (folder.clone(), site.clone());
            let (edited, filling, sender) = (edited.clone(), filling.clone(), sender.clone());
            entry.connect_changed(move |_| {
                let Some(id) = edited.get().filter(|_| !filling.get()) else {
                    return;
                };
                post(
                    &sender,
                    Message::SharedPlaceTyped(SharedPlace {
                        id,
                        folder: folder.text().trim().to_string(),
                        site: address_typed(&site.text()),
                        ..SharedPlace::default()
                    }),
                );
            });
        }

        let test = button(
            &tr("Test"),
            &tr("Send a tiny page, look at it as anyone would, then take it away"),
        );
        let (asked, about) = (sender.clone(), edited.clone());
        test.connect_clicked(move |_| {
            if let Some(id) = about.get() {
                post(&asked, Message::TestSharedPlace(id));
            }
        });
        let stop = button(
            &tr("Stop using this account"),
            &tr("New albums no longer go there. The albums shared there stay online"),
        );
        let (asked, about) = (sender.clone(), edited.clone());
        stop.connect_clicked(move |_| {
            if let Some(id) = about.get() {
                post(&asked, Message::RemoveSharedPlace(id));
            }
        });

        let choice = gtk::DropDown::from_strings(&[]);
        choice.set_valign(gtk::Align::Center);
        choice.set_tooltip_text(Some(&tr(
            "The account used for the albums you share by a link from now on",
        )));
        let offered: Rc<RefCell<Vec<Option<u32>>>> = Rc::default();
        let (asked, being_filled, of) = (sender.clone(), filling.clone(), offered.clone());
        choice.connect_selected_notify(move |choice| {
            let chosen = of.borrow().get(choice.selected() as usize).copied();
            if let Some(Some(account)) = chosen.filter(|_| !being_filled.get()) {
                post(&asked, Message::SharedAlbumsGoTo(account));
            }
        });
        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");

        Setup {
            list,
            add: accounts::add_button(sender, None, Then::Share),
            choice,
            offered,
            title: setting_pages::title(""),
            stands,
            account: accounts::Shown::new(sender, None),
            fields_of_web: column(),
            told_of_s3: note(),
            folder,
            site,
            test,
            said: note(),
            stop,
            edited,
            filling,
            sender: sender.clone(),
        }
    }

    /// The place the fields are about, when they are about one.
    pub fn edited(&self) -> Option<u32> {
        self.edited.get()
    }

    /// Fills the page with this place.
    pub fn edit(&self, id: u32, settings: &Settings) {
        let Some(place) = settings.shared_place(id) else {
            return;
        };
        self.edited.set(Some(id));
        self.filling.set(true);
        self.folder.set_text(&place.folder);
        self.site.set_text(&place.site);
        self.filling.set(false);
        self.say("");
        self.show(settings);
    }

    pub fn say(&self, said: &str) {
        say(&self.said, said);
    }

    /// Lists the accounts that hold shared albums, and all that could.
    pub fn show(&self, settings: &Settings) {
        let places = settings.shared_places();
        let used = settings.shared_albums_go_to();
        let used_id = used.as_ref().map(|place| place.id);
        self.list.remove_all();
        self.list.set_visible(!places.is_empty());
        for place in &places {
            self.list.append(&self.line(place, used_id));
        }
        let mut accounts = settings.accounts();
        accounts.retain(|account| account.kind.holds_files());
        let mut offered: Vec<(Option<u32>, String)> = accounts
            .iter()
            .map(|account| (Some(account.id), account.called()))
            .collect();
        let chosen = used.map(|place| place.account.id);
        if chosen.is_none() {
            offered.insert(0, (None, tr("Choose an account…")));
        }
        self.filling.set(true);
        let names: Vec<&str> = offered.iter().map(|(_, name)| name.as_str()).collect();
        self.choice.set_model(Some(&gtk::StringList::new(&names)));
        let at = offered.iter().position(|(id, _)| *id == chosen);
        self.choice.set_selected(at.unwrap_or(0) as u32);
        self.offered
            .replace(offered.into_iter().map(|(id, _)| id).collect());
        self.filling.set(false);
        self.choice.set_visible(!accounts.is_empty());

        let edited = places.iter().find(|place| Some(place.id) == self.edited());
        let Some(place) = edited else { return };
        self.title.set_text(&place.account.called());
        self.stands.set_text(&state_of(place, used_id));
        self.account.show(std::slice::from_ref(&place.account));
        self.fields_of_web.set_visible(place.way().is_some());
        let for_backup = !settings.uses_of(place.account.id).0.is_empty();
        let told = match (place.way(), for_backup) {
            (Some(_), _) => String::new(),
            (None, false) => tr(
                "Leave “Versioning” off for this container: what you stop sharing is then really deleted. The name of the container shows in the links.",
            ),
            (None, true) => tr(
                "Your backup is in this container too, and needs “Versioning” on: what you stop sharing can no longer be seen, but the container keeps it, and you go on paying for it. A second container only for shared albums avoids that.",
            ),
        };
        say(&self.told_of_s3, &told);
        self.test.set_sensitive(lacks(place).is_none());
    }

    fn line(&self, place: &SharedPlace, used: Option<u32>) -> gtk::ListBoxRow {
        let id = place.id;
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.set_margin_top(8);
        line.set_margin_bottom(8);
        line.set_margin_start(12);
        line.set_margin_end(12);
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
        texts.set_hexpand(true);
        let state = state_of(place, used);
        for (at, text) in [place.account.called(), state].into_iter().enumerate() {
            let label = gtk::Label::new(Some(&text));
            label.set_xalign(0.0);
            label.set_wrap(true);
            if at > 0 {
                label.add_css_class("caption");
                label.add_css_class("dim-label");
            }
            texts.append(&label);
        }
        line.append(&texts);
        let open = button(
            &tr("Settings"),
            &tr("Open the page of this account: where its shared albums go, and its test"),
        );
        let sender = self.sender.clone();
        open.connect_clicked(move |_| post(&sender, Message::ShowSharedPlace(id)));
        line.append(&open);
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_child(Some(&line));
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_says_what_its_account_lacks_then_its_website() {
        let mut place = SharedPlace {
            account: Account {
                kind: Kind::Ftps,
                address: "ftp.example.org".to_string(),
                user: "me".to_string(),
                ..Account::default()
            },
            ..SharedPlace::default()
        };
        assert!(lacks(&place).unwrap().contains("password"));
        place.account.secret_saved = true;
        assert!(lacks(&place).unwrap().contains("website"));
        place.site = "https://photos.example.org".to_string();
        assert_eq!(lacks(&place), None);
        // The links of a container are its own.
        place.account.kind = Kind::S3;
        place.account.bucket = "shared".to_string();
        place.site.clear();
        assert_eq!(lacks(&place), None);
    }
}
