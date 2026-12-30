//! The tabs of the settings that have pages of their own: a page for each
//! way to share, for each copy and for each online storage.

use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::prelude::*;

use crate::accounts::Kind;
use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::online_backup::button;
use crate::rights;
use crate::settings::Settings;
use crate::shared_places;

/// The tabs, each also the name of its first page.
pub const ACCOUNTS: &str = "accounts";
pub const SHARING: &str = "sharing";
pub const BACKUP: &str = "backup";
/// The pages of a tab begin with its name.
pub const LINK: &str = "sharing-link";
pub const PLACE: &str = "sharing-place";
pub const IMMICH: &str = "sharing-immich";
pub const PIXELFED: &str = "sharing-pixelfed";
pub const COMMONS: &str = "sharing-commons";
pub const COPY: &str = "backup-copy";
pub const STORAGE: &str = "backup-storage";

/// The tab a page is in.
pub fn tab_of(page: &str) -> &str {
    page.split_once('-').map_or(page, |(tab, _)| tab)
}

/// The title of a page.
pub fn title(text: &str) -> gtk::Label {
    let title = gtk::Label::new(Some(text));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.add_css_class("title-2");
    title
}

/// The top of a page: the way back to the one it was opened from, and what
/// it is about.
pub fn top(
    sender: &Sender<Message>,
    title: &gtk::Label,
    back: &str,
    back_to: &'static str,
) -> gtk::Box {
    let button = gtk::Button::new();
    dress_in_full(&button, "go-previous-symbolic", back);
    button.set_tooltip_text(Some(&tr("Back to “{}”").replace("{}", back)));
    button.set_halign(gtk::Align::Start);
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, Message::ShowSettings(back_to)));
    let top = gtk::Box::new(gtk::Orientation::Vertical, 12);
    top.set_margin_top(18);
    top.append(&button);
    top.append(title);
    top
}

/// How a way to share stands.
struct Stands {
    ready: bool,
    said: String,
}

impl Stands {
    fn not_set_up() -> Stands {
        Stands {
            ready: false,
            said: tr("Not set up"),
        }
    }
}

fn in_one_line(choices: impl Iterator<Item = String>) -> String {
    choices.collect::<Vec<_>>().join(" · ")
}

/// What was chosen for the photos shared on a service.
fn choices(settings: &Settings, service: &str) -> String {
    let largest = settings.largest_on(service).map_or_else(
        || tr("Full size"),
        |side| tr("{} pixels at most").replace("{}", &side.to_string()),
    );
    let licence = settings
        .licence_on(service)
        .map_or_else(|| tr("No licence"), rights::name_of);
    let marks = settings.marks_on(service);
    let mut told = vec![largest, licence];
    told.extend(marks.name.then(|| tr("Your name on the photo")));
    told.extend(marks.code.then(|| tr("A code on the photo")));
    told.extend(marks.hidden.then(|| tr("A hidden code in the photo")));
    if told.len() == 2 {
        told.push(tr("Nothing on the photo"));
    }
    in_one_line(told.into_iter())
}

fn by_a_link(settings: &Settings) -> Stands {
    let Some(place) = settings.shared_albums_go_to() else {
        return Stands::not_set_up();
    };
    match shared_places::lacks(&place) {
        Some(lacking) => Stands {
            ready: false,
            said: format!("{}: {lacking}", place.account.called()),
        },
        None => Stands {
            ready: true,
            said: format!(
                "{}\n{}",
                choices(settings, rangee_core::link::NAME),
                tr("New shared albums go to {}").replace("{}", &place.account.called())
            ),
        },
    }
}

/// How a service stands: ready as soon as one of its accounts is.
fn service(settings: &Settings, kind: Kind) -> Stands {
    let accounts = settings.accounts_of(kind);
    let ready = accounts.iter().filter(|account| account.lacks().is_none());
    match (ready.count(), accounts.first()) {
        (1.., _) => Stands {
            ready: true,
            said: choices(settings, kind.code()),
        },
        (0, Some(account)) => Stands {
            ready: false,
            said: account.lacks().unwrap_or_default(),
        },
        (0, None) => Stands::not_set_up(),
    }
}

fn commons(settings: &Settings) -> Stands {
    let mut stands = service(settings, Kind::Commons);
    if stands.ready {
        let hidden = settings
            .hidden_on_commons()
            .then(|| tr("A hidden code in the photo"));
        let licence = settings.commons_licence().name().to_string();
        stands.said = in_one_line([tr("Full size"), licence].into_iter().chain(hidden));
        if !settings.commons_live() {
            stands.said = format!("{}\n{}", stands.said, tr("Your photos go to the test site"));
        }
    }
    stands
}

type Way = (&'static str, fn(&Settings) -> Stands);

/// The ways to share, in the order of the tab.
const WAYS: [Way; 4] = [
    (LINK, by_a_link),
    (IMMICH, |settings| service(settings, Kind::Immich)),
    (PIXELFED, |settings| service(settings, Kind::Pixelfed)),
    (COMMONS, commons),
];

/// The list of the ways to share: what is chosen for each, and its page.
pub struct Ways {
    pub list: gtk::ListBox,
    lines: Vec<(gtk::Label, gtk::Button)>,
}

impl Ways {
    pub fn new(sender: &Sender<Message>, settings: &Settings) -> Ways {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let names = [
            (
                tr("Web page"),
                tr("An album on a web page: whoever has the link sees it, without an account"),
            ),
            (
                tr("Immich"),
                tr("Photos on your own server, for those who have an account there"),
            ),
            (
                tr("Pixelfed"),
                tr("A few photos in a post, on a social network"),
            ),
            (
                tr("Wikimedia Commons"),
                tr("Photos that everyone can see and reuse, for Wikipedia"),
            ),
        ];
        let mut lines = Vec::new();
        for ((page, _), (name, about)) in WAYS.into_iter().zip(names) {
            let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
            texts.set_hexpand(true);
            let label = |text: &str, classes: &[&str]| {
                let label = gtk::Label::new(Some(text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_css_classes(classes);
                texts.append(&label);
                label
            };
            label(&name, &["heading"]);
            label(&about, &["caption", "dim-label"]);
            let said = label("", &["caption"]);
            let open = button("", &tr("Open the page of “{}”").replace("{}", &name));
            open.set_valign(gtk::Align::Center);
            let asked = sender.clone();
            open.connect_clicked(move |_| post(&asked, Message::ShowSettings(page)));
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            line.append(&texts);
            line.append(&open);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&line));
            list.append(&row);
            lines.push((said, open));
        }
        // What was changed on a page is told when the list is come back to.
        let asked = sender.clone();
        list.connect_map(move |_| post(&asked, Message::ReadWaysToShare));
        let ways = Ways { list, lines };
        ways.show(settings);
        ways
    }

    pub fn show(&self, settings: &Settings) {
        for ((said, open), (_, stands)) in self.lines.iter().zip(WAYS) {
            let stands = stands(settings);
            said.set_text(&stands.said);
            open.set_label(&match stands.ready {
                true => tr("Settings"),
                false => tr("Set up"),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use rangee_core::rights::Licence;

    use super::*;
    use crate::accounts::Account;
    use crate::settings::tests::settings_with;

    #[test]
    fn a_page_is_in_the_tab_its_name_begins_with() {
        for page in [LINK, PLACE, IMMICH, PIXELFED, COMMONS, SHARING] {
            assert_eq!(tab_of(page), SHARING);
        }
        for page in [COPY, STORAGE, BACKUP] {
            assert_eq!(tab_of(page), BACKUP);
        }
    }

    #[test]
    fn a_way_to_share_says_what_it_lacks() {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with("", dir.path());
        for (_, stands) in WAYS {
            let stands = stands(&settings);
            assert!(!stands.ready);
            assert_eq!(stands.said, "Not set up");
        }
        let mut account = Account {
            kind: Kind::Immich,
            address: "https://photos.example".to_string(),
            ..Account::default()
        };
        account = settings.keep_account(&account).unwrap();
        let immich = || service(&settings, Kind::Immich);
        assert_eq!(immich().said, "Its key is lacking");
        account.secret_saved = true;
        settings.keep_account(&account).unwrap();
        assert!(immich().ready);
        // One that lacks its key keeps no other from being used.
        let second = Account {
            id: 0,
            name: "Family".to_string(),
            secret_saved: false,
            ..account.clone()
        };
        let second = settings.keep_account(&second).unwrap();
        assert!(immich().ready);
        settings
            .keep_account(&Account {
                secret_saved: true,
                ..second
            })
            .unwrap();
        assert_eq!(
            immich().said,
            "Full size · No licence · Nothing on the photo"
        );
        settings
            .set_licence_on(Kind::Immich.code(), Some(Licence::By))
            .unwrap();
        settings
            .set_largest_on(Kind::Immich.code(), Some(2048))
            .unwrap();
        let marks = rights::Asked {
            name: true,
            ..rights::Asked::default()
        };
        settings.set_marks_on(Kind::Immich.code(), marks).unwrap();
        assert_eq!(
            immich().said,
            "2048 pixels at most · CC BY 4.0 · Your name on the photo"
        );
        let server = Account {
            kind: Kind::Ftps,
            address: "ftp.example.org".to_string(),
            user: "ada".to_string(),
            secret_saved: true,
            ..Account::default()
        };
        let server = settings.keep_account(&server).unwrap();
        settings.share_from(&server).unwrap();
        let link = by_a_link(&settings);
        assert!(!link.ready && link.said.contains("web address"));
        settings
            .keep_account(&Account {
                kind: Kind::Commons,
                user: "Someone".to_string(),
                secret_saved: true,
                ..Account::default()
            })
            .unwrap();
        settings.set_commons_live(false).unwrap();
        assert!(commons(&settings).said.contains("test site"));
    }
}
