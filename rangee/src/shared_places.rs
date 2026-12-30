//! Where albums shared by a link go: an S3 container of their own, or the
//! web hosting of the user. How each is set up in the settings.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use rangee_core::Error;
use rangee_core::web_space::{Refusal, Way};

use crate::message::{Message, post};
use crate::online_backup::{self, DOTS, FIELD_WIDTH, button, column, note, say, secret_field};
use crate::setting_pages;
use crate::settings::{Settings, SharedPlace};

/// What a place is reached by, in the order of the list.
pub const WAYS: [Option<Way>; 3] = [None, Some(Way::Sftp), Some(Way::Ftps)];

pub fn way_name(way: Option<Way>) -> String {
    match way {
        None => "S3".to_string(),
        Some(Way::Sftp) => "SFTP".to_string(),
        Some(Way::Ftps) => tr("FTP with encryption"),
    }
}

/// How a place is called: by its container and endpoint, or by its website.
pub fn called(place: &SharedPlace) -> String {
    let bare = |address: &str| address.trim_start_matches("https://").to_string();
    let Some(way) = place.way else {
        return match (place.bucket.as_str(), bare(&place.address)) {
            ("", address) if address.is_empty() => tr("New place"),
            ("", address) => address,
            (bucket, address) if address.is_empty() => {
                format!("{bucket} ({})", tr("no endpoint yet"))
            }
            (bucket, address) => format!("{bucket} ({address})"),
        };
    };
    let name = [bare(&place.site), place.server.clone()]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or_else(|| tr("New place"));
    format!("{name} ({})", way_name(Some(way)))
}

/// What a place lacks for albums to go there, or `None`. `backups` are the
/// containers the backup has.
pub fn lacks(place: &SharedPlace, for_backup: bool) -> Option<String> {
    if for_backup {
        Some(tr(
            "This container is for the backup: shared albums need another one, only for them",
        ))
    } else if !place.is_named() {
        Some(match place.way {
            None => tr("Its endpoint or its name is lacking"),
            Some(_) => tr("Its server, its user or the address of its website is lacking"),
        })
    } else if !place.secret_saved {
        Some(match place.way {
            None => tr("Its keys are lacking"),
            Some(_) => tr("Its password is lacking"),
        })
    } else if place.way == Some(Way::Sftp) && place.server_key.is_none() {
        Some(tr("You did not accept its server yet: press Test"))
    } else {
        None
    }
}

/// How a place stands, `used` being the one new shared albums go to.
fn state_of(place: &SharedPlace, settings: &Settings, used: Option<u32>) -> String {
    lacks(place, settings.is_backup(place)).unwrap_or_else(|| {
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

/// What a trouble with a place for shared albums means, and what to do.
pub fn trouble(error: &Error, place: &SharedPlace) -> String {
    match error {
        Error::WebSpace(refusal) => match refusal {
            Refusal::NoSite(_) => {
                tr("The address of the website is not one: it begins with https://")
            }
            Refusal::NoServer(_) => tr("The name of the server is not one. Copy it again."),
            Refusal::NoFolder(_) => {
                tr("The folder is not one: type names with “/” between them, and no “..”.")
            }
            Refusal::NotAccepted => tr("You did not accept its server yet: press Test"),
            Refusal::OtherServer(_) => tr(
                "This server is not the one you accepted. Either your hosting company changed its key, or another server answers in its place. Ask the company before you accept it. Your password was not sent.",
            ),
            Refusal::WrongPassword => tr("The server refuses this user or this password."),
            Refusal::Closed => tr(
                "The files arrive, but nobody can open them. At OVH, let the user of these keys administer this container.",
            ),
            Refusal::NotShown(site) => tr(
                "The files arrive on the server, but {} does not show them. Check the folder and the address of the website: that address must show that folder.",
            )
            .replace("{}", site),
            Refusal::Other(why) => format!("{} {why}", tr("The server says:")),
        },
        Error::Unreachable(why) if place.way.is_some() => format!(
            "{} ({why})",
            tr("The server or the website does not answer. Check their names, and your Internet connection.")
        ),
        _ => online_backup::trouble(error),
    }
}

/// The fields and buttons of the settings.
pub struct Setup {
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    /// Which place new shared albums go to.
    pub choice: gtk::DropDown,
    /// What the page of a place is about, and how that place stands.
    pub title: gtk::Label,
    pub stands: gtk::Label,
    /// Hold the fields of S3, and those of a web space.
    pub fields_of_s3: gtk::Box,
    pub fields_of_web: gtk::Box,
    pub way: gtk::DropDown,
    pub address: gtk::Entry,
    pub bucket: gtk::Entry,
    pub keys: gtk::Box,
    pub server: gtk::Entry,
    pub user: gtk::Entry,
    pub password: gtk::Box,
    pub folder: gtk::Entry,
    pub site: gtk::Entry,
    pub test: gtk::Button,
    pub said: gtk::Label,
    /// The key a server shows, to accept.
    pub key: gtk::Box,
    key_told: gtk::Label,
    key_shown: Rc<RefCell<String>>,
    secrets: [gtk::PasswordEntry; 3],
    edited: Rc<Cell<Option<u32>>>,
    filling: Rc<Cell<bool>>,
    sender: Sender<Message>,
}

pub fn field(example: &str, tooltip: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_width_chars(FIELD_WIDTH);
    entry.set_placeholder_text((!example.is_empty()).then_some(example));
    entry.set_tooltip_text(Some(tooltip));
    entry
}

/// A button that keeps what was typed in these fields, once all are filled.
fn save_button(
    of: &gtk::Box,
    fields: Vec<gtk::PasswordEntry>,
    tooltip: &str,
    edited: &Rc<Cell<Option<u32>>>,
    sender: &Sender<Message>,
) {
    let save = button(&tr("Save"), tooltip);
    save.set_sensitive(false);
    for field in &fields {
        let (save, fields) = (save.clone(), fields.clone());
        field.connect_changed(move |_| {
            save.set_sensitive(fields.iter().all(|field| !field.text().is_empty()));
        });
    }
    let (edited, sender) = (edited.clone(), sender.clone());
    save.connect_clicked(move |_| {
        let Some(id) = edited.get() else { return };
        // Keys are copied with spaces around them; a password may have some.
        let one = fields.len() == 1;
        let typed = fields.iter().map(|field| match one {
            true => field.text().to_string(),
            false => field.text().trim().to_string(),
        });
        let secret = typed.collect::<Vec<_>>().join("\n");
        post(&sender, Message::SharedPlaceSecret { id, secret });
        for field in &fields {
            field.set_text("");
        }
    });
    of.append(&save);
}

impl Setup {
    pub fn new(sender: &Sender<Message>) -> Setup {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let add = button(
            &tr("Add a place for shared albums"),
            &tr("Add an S3 container only for shared albums, or your web hosting"),
        );
        let asked = sender.clone();
        add.connect_clicked(move |_| post(&asked, Message::AddSharedPlace));
        let edited = Rc::new(Cell::new(None));
        let filling = Rc::new(Cell::new(false));

        let names = WAYS.map(way_name);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let way = gtk::DropDown::from_strings(&names);
        way.set_valign(gtk::Align::Center);
        way.set_tooltip_text(Some(&tr(
            "What your storage or your hosting company gives you. With both SFTP and FTP, choose SFTP",
        )));
        let address = field(
            "https://s3.gra.io.cloud.ovh.net",
            &tr("The endpoint of the storage: the address its company gives for it"),
        );
        let bucket = field("", &tr("The name you gave to the container"));
        let server = field(
            "ftp.example.org",
            &tr("The name of the server, as your hosting company gives it"),
        );
        let user = field(
            "",
            &tr("The name your hosting company gave you to send files"),
        );
        let folder = field(
            "www/photos",
            &tr("The folder of the server the shared albums go in"),
        );
        let site = field(
            "https://photos.example.org",
            &tr("The address that shows this folder in a browser: links begin with it"),
        );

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
        save_button(
            &keys,
            vec![key_id.clone(), secret.clone()],
            &tr("Keep both keys in the keyring of the system"),
            &edited,
            sender,
        );
        let password = column();
        let word = secret_field(
            &password,
            &tr("Password"),
            &tr("The password your hosting company gave you to send files"),
        );
        save_button(
            &password,
            vec![word.clone()],
            &tr("Keep the password in the keyring of the system"),
            &edited,
            sender,
        );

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

        let key = column();
        key.set_visible(false);
        let key_told = note();
        key_told.set_selectable(true);
        key_told.set_visible(true);
        let key_shown = Rc::new(RefCell::new(String::new()));
        let accept = button(
            &tr("Accept this server"),
            &tr("Send the password to this server from now on, and to no other"),
        );
        let (asked, about, shown) = (sender.clone(), edited.clone(), key_shown.clone());
        accept.connect_clicked(move |_| {
            if let Some(id) = about.get() {
                let key = shown.borrow().clone();
                post(&asked, Message::AcceptServer { id, key });
            }
        });
        key.append(&key_told);
        key.append(&accept);

        let choice = gtk::DropDown::from_strings(&[]);
        choice.set_valign(gtk::Align::Center);
        choice.set_tooltip_text(Some(&tr(
            "The place used for the albums you share by a link from now on",
        )));
        let (asked, being_filled) = (sender.clone(), filling.clone());
        choice.connect_selected_notify(move |choice| {
            if !being_filled.get() {
                post(
                    &asked,
                    Message::SharedAlbumsGoTo(choice.selected() as usize),
                );
            }
        });
        let stands = note();
        stands.set_visible(true);
        stands.add_css_class("heading");

        let entries = [&address, &bucket, &server, &user, &folder, &site].map(gtk::Entry::clone);
        let typed = {
            let (entries, way) = (entries.clone(), way.clone());
            let (edited, filling, sender) = (edited.clone(), filling.clone(), sender.clone());
            Rc::new(move || {
                let Some(id) = edited.get().filter(|_| !filling.get()) else {
                    return;
                };
                let text = |at: usize| entries[at].text().trim().to_string();
                let web = |at: usize| text(at).trim_end_matches('/').to_string();
                post(
                    &sender,
                    Message::SharedPlaceTyped(SharedPlace {
                        id,
                        way: WAYS[way.selected() as usize],
                        address: web(0),
                        bucket: text(1),
                        server: text(2),
                        user: text(3),
                        folder: text(4),
                        site: web(5),
                        ..SharedPlace::default()
                    }),
                );
            })
        };
        for entry in &entries {
            let typed = typed.clone();
            entry.connect_changed(move |_| typed());
        }
        way.connect_selected_notify(move |_| typed());

        Setup {
            list,
            add,
            choice,
            title: setting_pages::title(""),
            stands,
            fields_of_s3: column(),
            fields_of_web: column(),
            way,
            address,
            bucket,
            keys,
            server,
            user,
            password,
            folder,
            site,
            test,
            said: note(),
            key,
            key_told,
            key_shown,
            secrets: [key_id, secret, word],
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
        let way = WAYS.iter().position(|way| *way == place.way);
        self.way.set_selected(way.unwrap_or(0) as u32);
        for (entry, text) in [
            (&self.address, &place.address),
            (&self.bucket, &place.bucket),
            (&self.server, &place.server),
            (&self.user, &place.user),
            (&self.folder, &place.folder),
            (&self.site, &place.site),
        ] {
            entry.set_text(text);
        }
        for secret in &self.secrets {
            secret.set_text("");
        }
        self.filling.set(false);
        self.say("");
        self.show(settings);
        self.way.grab_focus();
    }

    pub fn say(&self, said: &str) {
        say(&self.said, said);
        self.key.set_visible(false);
    }

    /// Shows the key of the server for the user to accept.
    pub fn show_key(&self, key: &str, warning: &str) {
        self.say(warning);
        let compare = tr(
            "This server shows the key below. If your hosting company gives the key of its server, compare them: they must be the same. No password is sent before you accept.",
        );
        self.key_told.set_text(&format!("{compare}\n{key}"));
        self.key_shown.replace(key.to_string());
        self.key.set_visible(true);
    }

    /// Lists the places, and shows which secrets are kept.
    pub fn show(&self, settings: &Settings) {
        let places = settings.shared_places();
        let used = settings.shared_albums_go_to().map(|place| place.id);
        self.list.remove_all();
        self.list.set_visible(!places.is_empty());
        for place in &places {
            self.list.append(&self.line(place, settings, used));
        }
        self.filling.set(true);
        let names: Vec<String> = places.iter().map(called).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        self.choice.set_model(Some(&gtk::StringList::new(&names)));
        if let Some(at) = places.iter().position(|place| Some(place.id) == used) {
            self.choice.set_selected(at as u32);
        }
        self.filling.set(false);
        self.choice.set_visible(!places.is_empty());

        let edited = places.iter().find(|place| Some(place.id) == self.edited());
        let Some(place) = edited else { return };
        self.title.set_text(&called(place));
        self.stands.set_text(&state_of(place, settings, used));
        self.fields_of_s3.set_visible(place.way.is_none());
        self.fields_of_web.set_visible(place.way.is_some());
        for secret in &self.secrets {
            secret.set_placeholder_text(place.secret_saved.then_some(DOTS));
        }
        self.test
            .set_sensitive(place.is_named() && place.secret_saved && !settings.is_backup(place));
    }

    fn line(&self, place: &SharedPlace, settings: &Settings, used: Option<u32>) -> gtk::ListBoxRow {
        let id = place.id;
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.set_margin_top(8);
        line.set_margin_bottom(8);
        line.set_margin_start(12);
        line.set_margin_end(12);
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
        texts.set_hexpand(true);
        let state = state_of(place, settings, used);
        for (at, text) in [called(place), state].into_iter().enumerate() {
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
        let edit = button(
            &tr("Edit"),
            &tr("Open the page of this place: its address, and its keys or its password"),
        );
        let sender = self.sender.clone();
        edit.connect_clicked(move |_| post(&sender, Message::ShowSharedPlace(id)));
        line.append(&edit);
        let remove = button(
            &tr("Remove"),
            &tr("Take this place off the list. The albums shared there stay online"),
        );
        let sender = self.sender.clone();
        remove.connect_clicked(move |_| post(&sender, Message::RemoveSharedPlace(id)));
        line.append(&remove);
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_child(Some(&line));
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(way: Way) -> SharedPlace {
        SharedPlace {
            id: 1,
            way: Some(way),
            server: "ftp.example.org".to_string(),
            user: "me".to_string(),
            site: "https://photos.example.org".to_string(),
            secret_saved: true,
            ..SharedPlace::default()
        }
    }

    #[test]
    fn a_place_is_called_by_what_the_user_knows_it_by() {
        assert_eq!(called(&web(Way::Sftp)), "photos.example.org (SFTP)");
        let mut place = web(Way::Ftps);
        place.site.clear();
        assert_eq!(called(&place), "ftp.example.org (FTP with encryption)");
        let s3 = SharedPlace {
            address: "https://s3.example".to_string(),
            bucket: "shared".to_string(),
            ..SharedPlace::default()
        };
        assert_eq!(called(&s3), "shared (s3.example)");
        assert_eq!(called(&SharedPlace::default()), "New place");
    }

    #[test]
    fn a_place_says_what_it_lacks_first() {
        let mut place = web(Way::Sftp);
        assert!(lacks(&place, false).unwrap().contains("accept"));
        place.server_key = Some("SHA256:one".to_string());
        assert_eq!(lacks(&place, false), None);
        assert!(lacks(&place, true).unwrap().contains("backup"));
        place.secret_saved = false;
        assert!(lacks(&place, false).unwrap().contains("password"));
        place.server.clear();
        assert!(lacks(&place, false).unwrap().contains("server"));
        // The certificate of the server answers for it.
        assert_eq!(lacks(&web(Way::Ftps), false), None);
    }
}
