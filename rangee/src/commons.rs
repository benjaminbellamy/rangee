//! What is shown of Wikimedia Commons: the account in the settings, and the
//! window that asks what the pages of photos are to say.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, glib};
use rangee_core::commons::{
    CAPTION_LETTERS, Found, Licence, NAME, NewSubject, Page, Site, TEST_NAME, Taken, Told,
    WrongTitle, file_name, title_from, wrong_title,
};
use rangee_core::commons_fields::Proposed;

use crate::message::{Message, post};
use crate::rights::{hidden_note, hidden_tooltip};
use crate::settings::{ON_COMMONS, TEXT_LANGUAGES};
use crate::window::{as_high_as_its_text, text_language_names};

const WIDTH: i32 = 700;
const PICTURE_WIDTH: i32 = 200;
const PICTURE_HEIGHT: i32 = 150;
/// How long nothing is typed before Commons is asked about a title.
const TYPED: Duration = Duration::from_millis(600);

/// Where photos go: Commons, or the site Wikimedia has to try on. The same
/// account serves both.
pub fn site(live: bool) -> Site {
    let (service, wiki) = match live {
        true => (NAME, "https://commons.wikimedia.org"),
        false => (TEST_NAME, "https://test-commons.wikimedia.org"),
    };
    Site {
        service,
        wiki: wiki.to_string(),
        wikidata: "https://www.wikidata.org".to_string(),
        categories: "https://commons.wikimedia.org".to_string(),
        accounts: "https://meta.wikimedia.org".to_string(),
        client: "07c8e97ad1a597284803198e345dd00b".to_string(),
        port: 47813,
        wait: Duration::from_secs(15),
        identity: format!(
            "rangee/{} (https://github.com/benjaminbellamy/rangee)",
            env!("CARGO_PKG_VERSION")
        ),
    }
}

fn goes_to(live: bool, photos: usize) -> String {
    let photos = photos as u32;
    match live {
        true => ngettext(
            "This photo goes to Wikimedia Commons.",
            "These photos go to Wikimedia Commons.",
            photos,
        ),
        false => ngettext(
            "This photo goes to the test site, not to Wikimedia Commons.",
            "These photos go to the test site, not to Wikimedia Commons.",
            photos,
        ),
    }
}

/// The list of the two sites, for the settings.
pub fn site_list(live: bool, sender: &Sender<Message>) -> gtk::DropDown {
    let list = gtk::DropDown::from_strings(&[&tr("The test site"), "Wikimedia Commons"]);
    list.set_selected(live.into());
    list.set_tooltip_text(Some(&tr(
        "Try on the test site first, then choose Wikimedia Commons",
    )));
    let changed = sender.clone();
    list.connect_selected_notify(move |list| {
        post(&changed, Message::CommonsLive(list.selected() == 1));
    });
    list
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class(class);
    label
}

fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

/// The account in the settings.
pub struct Account {
    pub root: gtk::Box,
    connect: gtk::Button,
    disconnect: gtk::Button,
    note: gtk::Label,
}

impl Account {
    pub fn new(sender: &Sender<Message>) -> Account {
        let connect = gtk::Button::with_label(&tr("Connect"));
        connect.set_tooltip_text(Some(&tr(
            "Open Wikimedia in the browser, where you say yes to rangée",
        )));
        let disconnect = gtk::Button::with_label(&tr("Disconnect"));
        disconnect.set_tooltip_text(Some(&tr(
            "Remove the key of this account from the keyring of the system",
        )));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&connect);
        line.append(&disconnect);
        let note = label("", "dim-label");
        note.set_max_width_chars(50);
        let root = column(6);
        root.set_valign(gtk::Align::Center);
        root.append(&line);
        root.append(&note);
        let asked = sender.clone();
        connect.connect_clicked(move |_| post(&asked, Message::ConnectCommons));
        let asked = sender.clone();
        disconnect.connect_clicked(move |_| post(&asked, Message::DisconnectCommons));
        Account {
            root,
            connect,
            disconnect,
            note,
        }
    }

    /// Shows the account connected, or that there is none when the name is
    /// empty.
    pub fn show(&self, name: &str) {
        let connected = !name.is_empty();
        self.connect.set_visible(!connected);
        self.disconnect.set_visible(connected);
        self.say(&match connected {
            true => tr("Connected as {}").replace("{}", name),
            false => String::new(),
        });
    }

    /// Has the account connected, there being none yet.
    pub fn ask(&self) {
        self.connect.grab_focus();
        self.say(&tr("Connect your account to share photos on it."));
    }

    pub fn say(&self, said: &str) {
        self.note.set_text(said);
        self.note.set_visible(!said.is_empty());
    }
}

/// What a licence lets others do.
fn licence_says(licence: Licence) -> String {
    match licence {
        Licence::BySa4 => tr(
            "Everyone may reuse the photo if they name you, and share what they make of it under the same licence.",
        ),
        Licence::By4 => tr("Everyone may reuse the photo if they name you."),
        Licence::Zero => tr("Everyone may reuse the photo in any way, without naming you."),
    }
}

/// A list of the licences, for the settings.
pub fn licence_list(chosen: Licence, sender: &Sender<Message>) -> gtk::DropDown {
    let list = gtk::DropDown::from_strings(&Licence::ALL.map(Licence::name));
    let at = Licence::ALL.iter().position(|licence| *licence == chosen);
    list.set_selected(at.unwrap_or_default() as u32);
    list.set_tooltip_text(Some(&licence_says(chosen)));
    let changed = sender.clone();
    list.connect_selected_notify(move |list| {
        let licence = Licence::ALL[list.selected() as usize];
        list.set_tooltip_text(Some(&licence_says(licence)));
        post(&changed, Message::CommonsLicence(licence));
    });
    list
}

/// The boxes that say which languages a model writes in, one at least.
pub fn languages(ticked: &[&str], sender: &Sender<Message>) -> adw::WrapBox {
    let boxes = adw::WrapBox::new();
    boxes.set_child_spacing(12);
    boxes.set_line_spacing(6);
    let names = text_language_names();
    let choices: Rc<Vec<gtk::CheckButton>> = Rc::new(
        ON_COMMONS
            .iter()
            .map(|code| {
                let at = TEXT_LANGUAGES.iter().position(|one| one == code);
                let choice = gtk::CheckButton::with_label(&names[at.unwrap_or_default()]);
                choice.set_active(ticked.contains(code));
                choice.set_tooltip_text(Some(&tr(
                    "AI writes a caption and a description in this language. Each language takes a few more seconds per photo.",
                )));
                boxes.append(&choice);
                choice
            })
            .collect(),
    );
    for choice in choices.iter() {
        let (all, to) = (Rc::downgrade(&choices), sender.clone());
        choice.connect_toggled(move |choice| {
            let Some(all) = all.upgrade() else {
                return;
            };
            let kept: Vec<&'static str> = ON_COMMONS
                .into_iter()
                .zip(all.iter())
                .filter(|(_, choice)| choice.is_active())
                .map(|(code, _)| code)
                .collect();
            match kept.is_empty() {
                // A page needs a text.
                true => choice.set_active(true),
                false => post(&to, Message::CommonsLanguages(kept)),
            }
        });
    }
    // The boxes hold their list, that only holds them back weakly.
    boxes.connect_destroy(move |_| {
        let _ = &choices;
    });
    boxes
}

/// What is known of a photo for its page: what its files say, and who was
/// named on it.
pub struct Known {
    pub folder: String,
    pub stem: String,
    pub taken: Taken,
    pub people: Vec<String>,
    /// What a model proposed.
    pub fields: Option<Proposed>,
}

/// What the window proposes for a photo.
pub struct Proposal {
    /// What was typed the last time the window was open for this photo.
    pub draft: Option<Page>,
    pub folder: String,
    pub stem: String,
    pub taken: Taken,
    /// What is said of the photo, or the name of its album.
    pub caption: String,
    pub album: String,
    /// The code of the language of the caption.
    pub language: &'static str,
    pub licence: Licence,
    /// Whether to hide a code in the photo.
    pub hidden_code: bool,
    /// The name of the author, and that of the account.
    pub author: String,
    pub account: String,
    /// Who was named on the photo.
    pub people: Vec<String>,
    /// What a model proposed.
    pub fields: Option<Proposed>,
    /// The day the photo was shared there, if it was.
    pub already: Option<String>,
    /// Whether it goes to Commons, and not to the test site.
    pub live: bool,
    /// Whether the user takes photos for WikiPortraits.
    pub wikiportraits: bool,
}

impl Proposal {
    /// The page as the window first shows it.
    fn page(&self) -> Page {
        let proposed = self.fields.clone().unwrap_or_default();
        let mut page = self.draft.clone().unwrap_or_else(|| Page {
            folder: self.folder.clone(),
            stem: self.stem.clone(),
            title: title_from(
                [&proposed.title, &self.caption]
                    .into_iter()
                    .find(|text| !text.is_empty())
                    .unwrap_or(&self.album),
                self.taken.at,
            ),
            texts: match proposed.texts.is_empty() {
                true => vec![Told {
                    language: self.language.to_string(),
                    caption: self.caption.replace('\n', " "),
                    description: String::new(),
                }],
                false => proposed.texts,
            },
            // Those a model saw are to be confirmed first.
            subjects: Vec::new(),
            shown_for: Vec::new(),
            categories: proposed.categories,
            events: Vec::new(),
            taken: self.taken.at.map_or(String::new(), |at| {
                at.format("%Y-%m-%d %H:%M:%S").to_string()
            }),
            author: match self.author.is_empty() {
                true => self.account.clone(),
                false => self.author.clone(),
            },
            licence: self.licence,
            position: self.taken.position,
            hidden_code: self.hidden_code,
        });
        // Typed before that was switched off: the window no longer shows them.
        if !self.wikiportraits {
            page.events.clear();
        }
        page
    }
}

/// What is known of whether a title is free.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Title {
    /// It was just typed, and is to be asked.
    Typed,
    /// Commons has not answered.
    Asked,
    Free,
    Used,
    /// Commons could not say, and why: it will when the photo is sent.
    Unknown(String),
}

/// A photo of the window.
#[derive(Clone)]
struct Photo {
    page: Page,
    /// The page as it was proposed: nothing is kept of a photo left so.
    proposed: Page,
    title: Title,
    /// Where it was taken, whether or not that is to be shown.
    position: Option<(f64, f64)>,
    people: Vec<String>,
    fields: Option<Proposed>,
    already: Option<String>,
}

/// What can be made the same for all photos, a tab each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Title,
    Texts,
    Subjects,
    Categories,
    Licence,
    /// Whether the place is shown: when and where stay those of each photo.
    Place,
}

/// A title without the number [`number_titles`] gave it.
fn unnumbered(title: &str) -> &str {
    title
        .strip_suffix(')')
        .and_then(|title| title.rsplit_once(" ("))
        .filter(|(_, number)| {
            !number.is_empty() && number.chars().all(|sign| sign.is_ascii_digit())
        })
        .map_or(title, |(title, _)| title)
}

/// Gives a number to the titles that several photos have, for no two files
/// have one name on Commons. Those that were typed stay as they are.
fn number_titles(titles: &mut [(String, bool)]) {
    let mut times: HashMap<String, usize> = HashMap::new();
    for (title, _) in titles.iter() {
        *times.entry(file_name(title)).or_default() += 1;
    }
    let mut taken: HashSet<String> = titles
        .iter()
        .filter(|(title, typed)| *typed || times[&file_name(title)] == 1)
        .map(|(title, _)| file_name(title))
        .collect();
    let mut numbers: HashMap<String, usize> = HashMap::new();
    for (title, typed) in titles.iter_mut() {
        let name = file_name(title);
        if *typed || times[&name] == 1 {
            continue;
        }
        let number = numbers.entry(name).or_default();
        *title = loop {
            *number += 1;
            let numbered = format!("{title} ({number})");
            if taken.insert(file_name(&numbered)) {
                break numbered;
            }
        };
    }
}

/// Gives all photos what the page of the one at `from` says of this.
fn same_for_all(photos: &mut [Photo], from: usize, part: Part) {
    let model = photos[from].page.clone();
    if part == Part::Title {
        let mut titles = vec![(unnumbered(&model.title).to_string(), false); photos.len()];
        number_titles(&mut titles);
        for (photo, (title, _)) in photos.iter_mut().zip(titles) {
            if photo.page.title != title {
                photo.page.title = title;
                photo.title = Title::Typed;
            }
        }
        return;
    }
    for photo in photos {
        let page = &mut photo.page;
        match part {
            Part::Title => {}
            Part::Texts => page.texts = model.texts.clone(),
            Part::Subjects => {
                page.subjects = model.subjects.clone();
                only_of_subjects(page);
            }
            Part::Categories => {
                page.categories = model.categories.clone();
                page.events = model.events.clone();
            }
            Part::Licence => {
                page.licence = model.licence;
                page.author = model.author.clone();
                page.hidden_code = model.hidden_code;
            }
            Part::Place => page.position = photo.position.filter(|_| model.position.is_some()),
        }
    }
}

/// A subject taken out of a photo is not to show it either.
fn only_of_subjects(page: &mut Page) {
    let subjects = &page.subjects;
    page.shown_for
        .retain(|id| subjects.iter().any(|subject| subject.id == *id));
}

/// Has the page of a subject on Wikidata show the photo at `at`, or not: it
/// shows one photo only.
fn show_for(photos: &mut [Photo], at: usize, id: &str, shown: bool) {
    for photo in photos.iter_mut() {
        photo.page.shown_for.retain(|one| one != id);
    }
    if shown {
        photos[at].page.shown_for.push(id.to_string());
    }
}

/// Whether [`same_for_all`] would change a photo.
fn differs(photos: &[Photo], from: usize, part: Part) -> bool {
    let mut after = photos.to_vec();
    same_for_all(&mut after, from, part);
    after
        .iter()
        .zip(photos)
        .any(|(after, before)| after.page != before.page)
}

/// The names of the subjects whose page on Wikidata is to show a photo.
fn names_shown_for(photos: &[Photo]) -> Vec<&str> {
    photos
        .iter()
        .flat_map(|photo| {
            let shown = |subject: &&Found| photo.page.shown_for.contains(&subject.id);
            photo.page.subjects.iter().filter(shown)
        })
        .map(|subject| subject.name.as_str())
        .collect()
}

/// Why the photos cannot go yet, that of the one shown at `at` first.
fn holds_back(photos: &[Photo], at: usize) -> Option<String> {
    if let Some(why) = missing(&photos[at].page, &photos[at].title) {
        return Some(why);
    }
    let mut names: HashMap<String, usize> = HashMap::new();
    for photo in photos {
        *names.entry(file_name(&photo.page.title)).or_default() += 1;
    }
    let twice = |photo: &Photo| names[&file_name(&photo.page.title)] > 1;
    if twice(&photos[at]) {
        return Some(tr("Another of these photos has this title."));
    }
    photos.iter().enumerate().find_map(|(at, photo)| {
        let why = missing(&photo.page, &photo.title)
            .or_else(|| twice(photo).then(|| tr("Another of these photos has this title.")))?;
        Some(format!(
            "{}: {why}",
            tr("Photo {}").replace("{}", &(at + 1).to_string())
        ))
    })
}

/// Why a page cannot go yet, in the words of the window.
fn missing(page: &Page, title: &Title) -> Option<String> {
    match wrong_title(&page.title) {
        Some(WrongTitle::Empty) => return Some(tr("Write a title.")),
        Some(WrongTitle::TooLong) => return Some(tr("The title is too long.")),
        Some(WrongTitle::Sign(sign)) => {
            return Some(
                tr("A title on Commons cannot hold this sign: {}").replace("{}", &sign.to_string()),
            );
        }
        None => {}
    }
    if *title == Title::Used {
        return Some(tr(
            "Commons already has a file of this title: choose another one.",
        ));
    }
    for told in &page.texts {
        match told.caption.trim().chars().count() {
            0 => return Some(tr("Write a caption, under Description.")),
            letters if letters > CAPTION_LETTERS => {
                return Some(
                    tr("The caption is too long: Commons takes {} letters.")
                        .replace("{}", &CAPTION_LETTERS.to_string()),
                );
            }
            _ => {}
        }
    }
    let twice = page.texts.iter().enumerate().any(|(at, told)| {
        page.texts[..at]
            .iter()
            .any(|before| before.language == told.language)
    });
    twice.then(|| tr("Two texts are in the same language, under Description."))
}

/// The languages a text may be in, the one of this code chosen.
fn language_list(code: &str, tooltip: &str) -> gtk::DropDown {
    let names = text_language_names();
    let names: Vec<&str> = names[1..].iter().map(String::as_str).collect();
    let list = gtk::DropDown::from_strings(&names);
    list.set_tooltip_text(Some(tooltip));
    let at = TEXT_LANGUAGES[1..].iter().position(|one| *one == code);
    list.set_selected(at.unwrap_or_default() as u32);
    list
}

/// The code of the language chosen in that list.
fn language_of(list: &gtk::DropDown) -> &'static str {
    TEXT_LANGUAGES[1 + list.selected() as usize]
}

/// What is said of the photo in a language, as it is typed.
struct TextBlock {
    root: gtk::Box,
    language: gtk::DropDown,
    remove: gtk::Button,
    caption: gtk::Entry,
    letters: gtk::Label,
    description: gtk::TextView,
}

impl TextBlock {
    fn new(told: &Told) -> Rc<TextBlock> {
        let language = language_list(
            &told.language,
            &tr("The language the caption and the description are written in"),
        );
        let remove = gtk::Button::with_label(&tr("Remove"));
        remove.set_tooltip_text(Some(&tr("Remove the texts in this language")));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&language);
        line.append(&remove);

        let caption = entry(&told.caption, &tr("What the photo shows, in one line"));
        let letters = label("", "caption");
        letters.add_css_class("dim-label");
        let description = gtk::TextView::new();
        description.set_wrap_mode(gtk::WrapMode::WordChar);
        description.set_accepts_tab(false);
        description.buffer().set_text(&told.description);
        description.set_tooltip_text(Some(&tr("A longer text, if you want one")));

        let root = column(0);
        let fields = Fields(root.clone());
        fields.put(&tr("Language"), &line, "");
        fields.put(
            &tr("Caption"),
            &caption,
            &tr(
                "What the photo shows, in one line. Everyone may reuse this text, whatever the licence of the photo.",
            ),
        );
        root.append(&letters);
        fields.put(
            &tr("Description"),
            &as_high_as_its_text(&description),
            &tr("A longer text, if you want one. Left empty, the caption takes its place."),
        );
        root.set_spacing(6);
        let block = Rc::new(TextBlock {
            root,
            language,
            remove,
            caption,
            letters,
            description,
        });
        block.count();
        block
    }

    fn told(&self) -> Told {
        let buffer = self.description.buffer();
        let (start, end) = buffer.bounds();
        Told {
            language: language_of(&self.language).to_string(),
            caption: self.caption.text().trim().to_string(),
            description: buffer.text(&start, &end, false).trim().to_string(),
        }
    }

    fn count(&self) {
        let letters = self.caption.text().trim().chars().count();
        self.letters.set_text(
            &tr("{} letters of {most}")
                .replace("{}", &letters.to_string())
                .replace("{most}", &CAPTION_LETTERS.to_string()),
        );
    }
}

/// What a search is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sought {
    Subjects,
    Categories,
    /// Those of WikiPortraits.
    Events,
}

/// A search, what it found, and what was chosen of it.
struct Picker {
    root: gtk::Box,
    search: gtk::SearchEntry,
    named: adw::WrapBox,
    /// What a model saw, to confirm.
    seen: adw::WrapBox,
    results: gtk::ListBox,
    /// Creates what the search did not find.
    create: gtk::Button,
    found: RefCell<Vec<Found>>,
    note: gtk::Label,
    chips: adw::WrapBox,
    chosen: RefCell<Vec<Found>>,
    sender: Sender<Message>,
    /// Called when something was chosen or taken out.
    changed: RefCell<Option<Box<dyn Fn()>>>,
}

impl Picker {
    fn new(sought: Sought, sender: &Sender<Message>) -> Rc<Picker> {
        let search = gtk::SearchEntry::new();
        search.set_search_delay(TYPED.as_millis() as u32);
        let (placeholder, tooltip) = match sought {
            Sought::Subjects => (
                tr("Search Wikidata"),
                tr("Type a name, then choose among what Wikidata knows; Enter takes the first"),
            ),
            Sought::Categories => (
                tr("Search the categories"),
                tr("Type how the category starts, then choose one; Enter takes the first"),
            ),
            Sought::Events => (
                tr("Search the events of WikiPortraits"),
                tr("Type words of the event or its year, then choose one; Enter takes the first"),
            ),
        };
        search.set_placeholder_text(Some(&placeholder));
        search.set_tooltip_text(Some(&tooltip));
        let results = gtk::ListBox::new();
        results.set_selection_mode(gtk::SelectionMode::None);
        results.add_css_class("boxed-list");
        results.set_visible(false);
        let chips = adw::WrapBox::new();
        chips.set_child_spacing(6);
        chips.set_line_spacing(6);
        let root = column(6);
        root.append(&chips);
        root.append(&search);
        let named = adw::WrapBox::new();
        named.set_child_spacing(6);
        named.set_line_spacing(6);
        named.set_visible(false);
        root.append(&named);
        let seen = adw::WrapBox::new();
        seen.set_child_spacing(6);
        seen.set_line_spacing(6);
        seen.set_visible(false);
        root.append(&seen);
        let note = label("", "dim-label");
        note.set_visible(false);
        root.append(&note);
        root.append(&results);
        let create = gtk::Button::with_label(&tr("Not found? Create it in Wikidata…"));
        create.set_tooltip_text(Some(&tr(
            "Create a page in Wikidata for this person or thing, after a question",
        )));
        create.set_halign(gtk::Align::Start);
        create.set_visible(false);
        root.append(&create);
        let picker = Rc::new(Picker {
            root,
            search,
            named,
            seen,
            results,
            create,
            found: RefCell::new(Vec::new()),
            note,
            chips,
            chosen: RefCell::new(Vec::new()),
            sender: sender.clone(),
            changed: RefCell::new(None),
        });
        let typed = Rc::downgrade(&picker);
        picker.search.connect_search_changed(move |search| {
            let Some(picker) = typed.upgrade() else {
                return;
            };
            let text = search.text().trim().to_string();
            picker.show(&[]);
            if text.is_empty() {
                picker.say("");
                return;
            }
            picker.say(&tr("Searching…"));
            post(&picker.sender, Message::SearchCommons(sought, text));
        });
        let entered = Rc::downgrade(&picker);
        picker.search.connect_activate(move |_| {
            if let Some(picker) = entered.upgrade() {
                picker.choose(0);
            }
        });
        let pressed = Rc::downgrade(&picker);
        picker.results.connect_row_activated(move |_, row| {
            if let Some(picker) = pressed.upgrade() {
                picker.choose(row.index() as usize);
            }
        });
        picker
    }

    /// Shows what is chosen for a photo, who is named on it, and what a model
    /// saw there.
    fn fill(self: &Rc<Self>, chosen: &[Found], people: &[String], fields: Option<&Proposed>) {
        while let Some(shown) = self.seen.first_child() {
            self.seen.remove(&shown);
        }
        let seen = fields.filter(|fields| !fields.subjects.is_empty());
        self.seen.set_visible(seen.is_some());
        if let Some(fields) = seen {
            let says = tr("Seen by {}, press what is right:").replace("{}", &fields.model);
            self.seen.append(&label(&says, "dim-label"));
            for one in &fields.subjects {
                let button = gtk::Button::with_label(&one.name);
                let add = tr("Add it to the photo");
                button.set_tooltip_text(Some(&match one.what.is_empty() {
                    true => add,
                    false => format!("{}\n{add}", one.what),
                }));
                let (pressed, one) = (Rc::downgrade(self), one.clone());
                button.connect_clicked(move |_| {
                    if let Some(picker) = pressed.upgrade() {
                        picker.add(one.clone());
                    }
                });
                self.seen.append(&button);
            }
        }
        self.search.set_text("");
        self.show(&[]);
        self.say("");
        self.chosen.replace(chosen.to_vec());
        self.show_chosen();
        while let Some(shown) = self.named.first_child() {
            self.named.remove(&shown);
        }
        self.named.set_visible(!people.is_empty());
        self.named
            .append(&label(&tr("Named on this photo:"), "dim-label"));
        for name in people {
            let button = gtk::Button::with_label(name);
            button.set_tooltip_text(Some(&tr("Search for this name in Wikidata")));
            let search = self.search.clone();
            button.connect_clicked(move |button| {
                search.set_text(&button.label().unwrap_or_default());
            });
            self.named.append(&button);
        }
    }

    fn say(&self, said: &str) {
        self.note.set_text(said);
        self.note.set_visible(!said.is_empty());
    }

    fn show(&self, found: &[Found]) {
        self.results.remove_all();
        for one in found {
            let row = adw::ActionRow::new();
            row.set_use_markup(false);
            row.set_title(&one.name);
            row.set_subtitle(&one.what);
            row.set_activatable(true);
            row.set_tooltip_text(Some(&tr("Add it to the photo")));
            self.results.append(&row);
        }
        self.results.set_visible(!found.is_empty());
        self.create.set_visible(false);
        self.found.replace(found.to_vec());
    }

    fn choose(self: &Rc<Self>, at: usize) {
        let Some(found) = self.found.borrow().get(at).cloned() else {
            return;
        };
        self.add(found);
        self.search.set_text("");
        self.search.grab_focus();
    }

    fn add(self: &Rc<Self>, found: Found) {
        if !self.chosen.borrow().iter().any(|one| one.id == found.id) {
            self.chosen.borrow_mut().push(found);
        }
        self.show_chosen();
        self.tell_changed();
    }

    fn tell_changed(&self) {
        if let Some(changed) = &*self.changed.borrow() {
            changed();
        }
    }

    /// Shows what is chosen, each with a button that takes it out.
    fn show_chosen(self: &Rc<Self>) {
        while let Some(chip) = self.chips.first_child() {
            self.chips.remove(&chip);
        }
        let chosen = self.chosen.borrow();
        self.chips.set_visible(!chosen.is_empty());
        for one in chosen.iter() {
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            content.append(&gtk::Label::new(Some(&one.name)));
            content.append(&gtk::Image::from_icon_name("window-close-symbolic"));
            let chip = gtk::Button::new();
            chip.set_child(Some(&content));
            let remove = tr("Take it out of the photo");
            chip.set_tooltip_text(Some(&match one.what.is_empty() {
                true => remove,
                false => format!("{}\n{remove}", one.what),
            }));
            let pressed = Rc::downgrade(self);
            let id = one.id.clone();
            chip.connect_clicked(move |_| {
                if let Some(picker) = pressed.upgrade() {
                    picker.chosen.borrow_mut().retain(|one| one.id != id);
                    picker.show_chosen();
                    picker.tell_changed();
                }
            });
            self.chips.append(&chip);
        }
    }
}

/// Finds the small picture of a photo, by its folder and its name.
type PictureOf = Box<dyn Fn(&str, &str) -> Option<gdk::Texture>>;

/// The window that asks what the pages of photos are to say, one photo at a
/// time.
pub struct PageWindow {
    dialog: adw::Dialog,
    photos: RefCell<Vec<Photo>>,
    /// Which one is shown.
    at: Cell<usize>,
    /// While the fields are given what a page says: nobody typed it.
    filling: Cell<bool>,
    picture_of: PictureOf,
    picture: adw::Bin,
    counted: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
    already: gtk::Label,
    /// Which model filled in the fields.
    wrote: gtk::Label,
    /// The buttons that make a tab the same for all photos.
    same: Vec<(Part, gtk::Button)>,
    title: gtk::Entry,
    title_note: gtk::Label,
    asking: RefCell<Option<glib::SourceId>>,
    blocks: gtk::Box,
    add: gtk::Button,
    texts: RefCell<Vec<Rc<TextBlock>>>,
    subjects: Rc<Picker>,
    /// What Wikidata says of each subject asked about, by its number:
    /// whether its page shows no picture.
    unpictured: RefCell<HashMap<String, bool>>,
    /// The boxes that give these subjects the photo as their picture.
    shown_for: gtk::Box,
    categories: Rc<Picker>,
    events: Rc<Picker>,
    licences: [gtk::CheckButton; 3],
    author: gtk::Entry,
    hidden_code: gtk::CheckButton,
    taken: gtk::Entry,
    place: gtk::CheckButton,
    place_note: gtk::Label,
    live: bool,
    note: gtk::Label,
    share: gtk::Button,
    sender: Sender<Message>,
}

/// The fields of a tab, one under the other.
struct Fields(gtk::Box);

impl Fields {
    fn new(tabs: &gtk::Stack, name: &str, title: &str) -> Fields {
        let fields = column(6);
        fields.set_margin_top(12);
        tabs.add_titled(&fields, Some(name), title);
        Fields(fields)
    }

    fn put(&self, title: &str, control: &impl IsA<gtk::Widget>, note: &str) {
        let heading = label(title, "heading");
        if self.0.first_child().is_some() {
            heading.set_margin_top(12);
        }
        self.0.append(&heading);
        self.0.append(control);
        if !note.is_empty() {
            self.0.append(&label(note, "dim-label"));
        }
    }

    /// The button that makes this tab the same for all photos.
    fn same(&self, part: Part, tooltip: &str) -> (Part, gtk::Button) {
        let button = gtk::Button::with_label(&tr("Same for all photos"));
        button.set_tooltip_text(Some(tooltip));
        button.set_halign(gtk::Align::Start);
        button.set_margin_top(12);
        self.0.append(&button);
        (part, button)
    }
}

/// The pages of these photos as the window first shows them.
fn proposed(proposals: Vec<Proposal>) -> Vec<Photo> {
    let mut titles: Vec<(String, bool)> = proposals
        .iter()
        .map(|proposal| (proposal.page().title, proposal.draft.is_some()))
        .collect();
    number_titles(&mut titles);
    proposals
        .into_iter()
        .zip(titles)
        .map(|(proposal, (title, _))| {
            let page = Page {
                title,
                ..proposal.page()
            };
            Photo {
                proposed: page.clone(),
                page,
                title: Title::Typed,
                position: proposal.taken.position,
                people: proposal.people,
                fields: proposal.fields,
                already: proposal.already,
            }
        })
        .collect()
}

/// A photo as the window shows it. Its size is asked for: a page too high
/// for the window would make it as small as can be.
fn small(picture: &gdk::Texture) -> adw::Clamp {
    let scale = (f64::from(PICTURE_WIDTH) / f64::from(picture.width()))
        .min(f64::from(PICTURE_HEIGHT) / f64::from(picture.height()));
    let shown_as = |pixels: i32| (f64::from(pixels) * scale).round() as i32;
    let (width, height) = (shown_as(picture.width()), shown_as(picture.height()));
    let shown = gtk::Picture::for_paintable(picture);
    shown.set_can_shrink(true);
    shown.set_size_request(width, height);
    let small = adw::Clamp::new();
    small.set_maximum_size(width);
    small.set_valign(gtk::Align::Center);
    small.set_child(Some(&shown));
    small
}

fn entry(text: &str, tooltip: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_text(text);
    entry.set_tooltip_text(Some(tooltip));
    entry
}

impl PageWindow {
    pub fn open(
        parent: &impl IsA<gtk::Widget>,
        sender: &Sender<Message>,
        proposals: Vec<Proposal>,
        picture_of: PictureOf,
    ) -> Rc<PageWindow> {
        let (live, account) = (proposals[0].live, proposals[0].account.clone());
        let wikiportraits = proposals[0].wikiportraits;
        let photos = proposed(proposals);
        let tabs = gtk::Stack::new();
        tabs.set_vhomogeneous(true);
        let tab_bar = gtk::StackSwitcher::new();
        tab_bar.set_stack(Some(&tabs));
        tab_bar.set_halign(gtk::Align::Center);

        let fields = Fields::new(&tabs, "title", &tr("Title"));
        let title = entry("", &tr("The title of the photo on Commons"));
        fields.put(
            &tr("Title"),
            &title,
            &tr(
                "It becomes the name of the file. It says what the photo shows, and no other file on Commons has it.",
            ),
        );
        let title_note = label("", "caption");
        fields.0.append(&title_note);
        let mut same = vec![fields.same(
            Part::Title,
            &tr("Give this title to all the photos, each with a number"),
        )];

        let fields = Fields::new(&tabs, "description", &tr("Description"));
        let blocks = column(18);
        fields.0.append(&blocks);
        let add = gtk::Button::with_label(&tr("Add a language"));
        add.set_halign(gtk::Align::Start);
        add.set_margin_top(12);
        add.set_tooltip_text(Some(&tr(
            "Write the caption and the description in one more language",
        )));
        fields.0.append(&add);
        same.push(fields.same(
            Part::Texts,
            &tr("Give these captions and descriptions to all the photos"),
        ));

        let subjects = Picker::new(Sought::Subjects, sender);
        let fields = Fields::new(&tabs, "subjects", &tr("Subjects"));
        fields.put(
            &tr("Who or what is on the photo"),
            &subjects.root,
            &match live {
                true => tr(
                    "Searched for in Wikidata, that gets the words you type. Choose the right one: many people and places share a name.",
                ),
                false => tr(
                    "Searched for in Wikidata, that gets the words you type. The test site cannot keep subjects: they only go to Wikimedia Commons.",
                ),
            },
        );
        let shown_for = column(6);
        shown_for.set_margin_top(12);
        fields.0.append(&shown_for);
        same.push(fields.same(Part::Subjects, &tr("Give these subjects to all the photos")));
        let categories = Picker::new(Sought::Categories, sender);
        let fields = Fields::new(&tabs, "categories", &tr("Categories"));
        fields.put(
            &tr("Categories of Commons"),
            &categories.root,
            &tr(
                "People find photos on Commons by their categories. Most are in English; choose the most exact ones.",
            ),
        );
        let events = Picker::new(Sought::Events, sender);
        if wikiportraits {
            fields.put(
                &tr("Event of WikiPortraits"),
                &events.root,
                &tr(
                    "The page then shows the banner of this event, and the photo is in its category. Leave it empty for a photo that is not for WikiPortraits.",
                ),
            );
        }
        same.push(fields.same(
            Part::Categories,
            &tr("Give these categories to all the photos"),
        ));

        let fields = Fields::new(&tabs, "licence", &tr("Licence"));
        let choices = column(8);
        let licences = Licence::ALL.map(|licence| {
            let choice = gtk::CheckButton::new();
            let says = column(0);
            says.append(&label(licence.name(), "body"));
            says.append(&label(&licence_says(licence), "dim-label"));
            choice.set_child(Some(&says));
            choice.set_tooltip_text(Some(&licence_says(licence)));
            choices.append(&choice);
            choice
        });
        for choice in &licences[1..] {
            choice.set_group(Some(&licences[0]));
        }
        fields.put(&tr("What others may do with the photo"), &choices, "");
        let author = entry("", &tr("The name shown as the author of the photo"));
        fields.put(
            &tr("Author"),
            &author,
            &tr(
                "Only share photos you took yourself. The name links to your account, {}, that everyone sees.",
            )
            .replace("{}", &account),
        );
        let hidden_code = gtk::CheckButton::with_label(&tr("A hidden code in the photo"));
        hidden_code.set_tooltip_text(Some(&hidden_tooltip()));
        fields.put(
            &tr("Hidden code"),
            &hidden_code,
            &format!(
                "{} {}",
                hidden_note(),
                tr("Commons then gets a JPEG copy, in place of your file as it is.")
            ),
        );
        same.push(fields.same(
            Part::Licence,
            &tr(
                "Give this licence, this author and this choice of a hidden code to all the photos",
            ),
        ));

        let fields = Fields::new(&tabs, "date", &tr("Date and place"));
        let taken = entry(
            "",
            &tr("When the photo was taken: year, month, day, then the time if it is known"),
        );
        taken.set_placeholder_text(Some("2026-12-28"));
        fields.put(
            &tr("Date"),
            &taken,
            &tr("Left empty, the page says that the date is not known."),
        );
        let place = gtk::CheckButton::with_label(&tr("Show the place where it was taken"));
        place.set_tooltip_text(Some(&tr(
            "Whether the page and the file say where the photo was taken",
        )));
        fields.put(&tr("Place"), &place, "");
        let place_note = label("", "dim-label");
        fields.0.append(&place_note);
        same.push(fields.same(
            Part::Place,
            &tr("Show or hide the place of all the photos, as for this one. Each photo keeps its own date and its own place."),
        ));

        let share = gtk::Button::with_label(&tr("Share…"));
        share.add_css_class("suggested-action");
        share.set_tooltip_text(Some(&ngettext(
            "Share the photo, after a last question",
            "Share the photos, after a last question",
            photos.len() as u32,
        )));
        let cancel = gtk::Button::with_label(&tr("Cancel"));
        cancel.set_tooltip_text(Some(&tr(
            "Close this window; what you typed is kept until rangée is closed",
        )));
        let note = label("", "error");
        note.set_hexpand(true);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&note);
        buttons.append(&cancel);
        buttons.append(&share);

        let content = column(12);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_bottom(18);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let picture = adw::Bin::new();
        top.append(&picture);
        let says = column(6);
        says.set_valign(gtk::Align::Center);
        says.append(&label(&goes_to(live, photos.len()), "heading"));
        let [previous, next] = [
            ("go-previous-symbolic", tr("Previous photo (Page Up)")),
            ("go-next-symbolic", tr("Next photo (Page Down)")),
        ]
        .map(|(icon, tooltip)| {
            let button = gtk::Button::from_icon_name(icon);
            button.set_tooltip_text(Some(&tooltip));
            button
        });
        let counted = label("", "body");
        let turn = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        turn.append(&previous);
        turn.append(&counted);
        turn.append(&next);
        turn.set_visible(photos.len() > 1);
        says.append(&turn);
        let already = label("", "dim-label");
        says.append(&already);
        let wrote = label("", "dim-label");
        says.append(&wrote);
        top.append(&says);
        content.append(&top);
        content.append(&tab_bar);
        content.append(&tabs);
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
        scrolled.set_propagate_natural_height(true);
        scrolled.set_child(Some(&content));
        let bottom = column(0);
        buttons.set_margin_start(24);
        buttons.set_margin_end(24);
        buttons.set_margin_top(12);
        buttons.set_margin_bottom(18);
        bottom.append(&buttons);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&scrolled));
        view.add_bottom_bar(&bottom);
        let dialog = adw::Dialog::new();
        dialog.set_title(&tr("Share on Wikimedia Commons"));
        dialog.set_content_width(WIDTH);
        dialog.set_child(Some(&view));

        let window = Rc::new(PageWindow {
            dialog,
            photos: RefCell::new(photos),
            at: Cell::new(0),
            filling: Cell::new(false),
            picture_of,
            picture,
            counted,
            previous,
            next,
            already,
            wrote,
            same,
            title,
            title_note,
            asking: RefCell::new(None),
            blocks,
            add,
            texts: RefCell::new(Vec::new()),
            subjects,
            unpictured: RefCell::new(HashMap::new()),
            shown_for,
            categories,
            events,
            licences,
            author,
            hidden_code,
            taken,
            place,
            place_note,
            live,
            note,
            share,
            sender: sender.clone(),
        });
        window.connect(&cancel);
        window.fill();
        window.ask_titles(Duration::ZERO);
        window.dialog.present(Some(parent));
        window
    }

    fn connect(self: &Rc<Self>, cancel: &gtk::Button) {
        let typed = Rc::downgrade(self);
        self.title.connect_changed(move |_| {
            if let Some(window) = typed.upgrade().filter(|window| !window.filling.get()) {
                window.photos.borrow_mut()[window.at.get()].title = Title::Typed;
                window.ask_titles(TYPED);
                window.tell();
            }
        });
        for (part, button) in &self.same {
            let pressed = Rc::downgrade(self);
            let part = *part;
            button.connect_clicked(move |_| {
                if let Some(window) = pressed.upgrade() {
                    window.keep();
                    same_for_all(&mut window.photos.borrow_mut(), window.at.get(), part);
                    window.fill();
                    window.keep_focus();
                    window.ask_titles(Duration::ZERO);
                }
            });
        }
        // What is not looked at when it is typed makes tabs differ too.
        for field in [&self.author, &self.taken] {
            let typed = Rc::downgrade(self);
            field.connect_changed(move |_| {
                if let Some(window) = typed.upgrade() {
                    window.tell();
                }
            });
        }
        for choice in self.licences.iter().chain([&self.place, &self.hidden_code]) {
            let ticked = Rc::downgrade(self);
            choice.connect_toggled(move |_| {
                if let Some(window) = ticked.upgrade() {
                    window.tell();
                }
            });
        }
        for picker in [&self.subjects, &self.categories, &self.events] {
            let chosen = Rc::downgrade(self);
            picker.changed.replace(Some(Box::new(move || {
                if let Some(window) = chosen.upgrade() {
                    window.tell();
                    window.show_shown_for();
                }
            })));
        }
        let pressed = Rc::downgrade(self);
        self.subjects.create.connect_clicked(move |_| {
            if let Some(window) = pressed.upgrade() {
                window.ask_new();
            }
        });
        for (button, by) in [(&self.previous, -1), (&self.next, 1)] {
            let pressed = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(window) = pressed.upgrade() {
                    window.turn(by);
                }
            });
        }
        let keys = gtk::EventControllerKey::new();
        // Before the fields: the long text would turn its own pages.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let pressed = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            let by = match key {
                gdk::Key::Page_Up | gdk::Key::KP_Page_Up => -1,
                gdk::Key::Page_Down | gdk::Key::KP_Page_Down => 1,
                _ => return glib::Propagation::Proceed,
            };
            if let Some(window) = pressed.upgrade() {
                window.turn(by);
            }
            glib::Propagation::Stop
        });
        self.dialog.add_controller(keys);
        let pressed = Rc::downgrade(self);
        self.add.connect_clicked(move |_| {
            if let Some(window) = pressed.upgrade() {
                let language = window.unused_language();
                window.add_text(&Told {
                    language: language.to_string(),
                    caption: String::new(),
                    description: String::new(),
                });
                window.tell();
            }
        });
        for picker in [&self.subjects, &self.categories, &self.events] {
            // The field keeps Escape for itself otherwise.
            let closed = self.dialog.downgrade();
            picker.search.connect_stop_search(move |_| {
                if let Some(dialog) = closed.upgrade() {
                    dialog.close();
                }
            });
        }
        let closed = self.dialog.downgrade();
        cancel.connect_clicked(move |_| {
            if let Some(dialog) = closed.upgrade() {
                dialog.close();
            }
        });
        let pressed = Rc::downgrade(self);
        self.share.connect_clicked(move |_| {
            if let Some(window) = pressed.upgrade() {
                window.ask_last();
            }
        });
        let closed = Rc::downgrade(self);
        self.dialog.connect_closed(move |_| {
            if let Some(window) = closed.upgrade() {
                if let Some(asking) = window.asking.take() {
                    asking.remove();
                }
                window.keep();
                let photos = window.photos.borrow();
                let changed = photos.iter().filter(|photo| photo.page != photo.proposed);
                post(
                    &window.sender,
                    Message::CommonsClosed(changed.map(|photo| photo.page.clone()).collect()),
                );
            }
        });
    }

    /// Goes to the photo before or after.
    fn turn(self: &Rc<Self>, by: isize) {
        let to = self.at.get().checked_add_signed(by);
        let Some(to) = to.filter(|to| *to < self.photos.borrow().len()) else {
            return;
        };
        self.keep();
        self.at.set(to);
        self.fill();
        self.keep_focus();
    }

    /// A button that greys out, or a text built again, loses the focus, and
    /// the window its keys.
    fn keep_focus(&self) {
        let focus = self.dialog.root().and_then(|root| root.focus());
        if focus.is_some_and(|focus| focus.is_sensitive()) {
            return;
        }
        match self.next.is_sensitive() {
            true => self.next.grab_focus(),
            false => self.previous.grab_focus(),
        };
    }

    /// Keeps what the fields say as the page of the photo shown.
    fn keep(&self) {
        if self.filling.get() {
            return;
        }
        let text = |entry: &gtk::Entry| entry.text().trim().to_string();
        let licence = self
            .licences
            .iter()
            .position(gtk::CheckButton::is_active)
            .map_or(Licence::default(), |at| Licence::ALL[at]);
        let photo = &mut self.photos.borrow_mut()[self.at.get()];
        photo.page = Page {
            folder: photo.page.folder.clone(),
            stem: photo.page.stem.clone(),
            title: text(&self.title),
            texts: self.texts.borrow().iter().map(|text| text.told()).collect(),
            subjects: self.subjects.chosen.borrow().clone(),
            shown_for: photo.page.shown_for.clone(),
            categories: self.categories.chosen.borrow().clone(),
            events: self.events.chosen.borrow().clone(),
            taken: text(&self.taken),
            author: text(&self.author),
            licence,
            position: photo.position.filter(|_| self.place.is_active()),
            hidden_code: self.hidden_code.is_active(),
        };
        only_of_subjects(&mut photo.page);
    }

    /// Gives the fields what the page of the photo to show says.
    fn fill(self: &Rc<Self>) {
        self.filling.set(true);
        let at = self.at.get();
        let photo = self.photos.borrow()[at].clone();
        let count = self.photos.borrow().len();
        let page = &photo.page;
        let picture = (self.picture_of)(&page.folder, &page.stem);
        self.picture.set_child(picture.as_ref().map(small).as_ref());
        self.counted.set_text(
            &tr("Photo {} of {count}")
                .replace("{}", &(at + 1).to_string())
                .replace("{count}", &count.to_string()),
        );
        self.previous.set_sensitive(at > 0);
        self.next.set_sensitive(at + 1 < count);
        self.already.set_visible(photo.already.is_some());
        self.already.set_text(
            &tr("You shared this photo there on {} already.")
                .replace("{}", photo.already.as_deref().unwrap_or_default()),
        );
        self.title.set_text(&page.title);
        for text in self.texts.take() {
            self.blocks.remove(&text.root);
        }
        for told in &page.texts {
            self.add_text(told);
        }
        self.subjects
            .fill(&page.subjects, &photo.people, photo.fields.as_ref());
        self.categories.fill(&page.categories, &[], None);
        self.events.fill(&page.events, &[], None);
        let model = photo.fields.as_ref().map(|fields| fields.model.as_str());
        self.wrote.set_visible(model.is_some());
        self.wrote.set_text(
            &tr("{} wrote the title, the texts and the categories. Read them: it makes mistakes.")
                .replace("{}", model.unwrap_or_default()),
        );
        for (choice, licence) in self.licences.iter().zip(Licence::ALL) {
            choice.set_active(licence == page.licence);
        }
        self.author.set_text(&page.author);
        self.hidden_code.set_active(page.hidden_code);
        self.taken.set_text(&page.taken);
        self.place.set_active(page.position.is_some());
        self.place.set_sensitive(photo.position.is_some());
        self.place_note.set_text(&match photo.position {
            Some((latitude, longitude)) => tr(
                "{}: everyone can see it. When the box is not ticked, the place is also taken out of the file.",
            )
            .replace("{}", &format!("{latitude:.5}, {longitude:.5}")),
            None => tr("This photo does not say where it was taken."),
        });
        self.filling.set(false);
        self.tell();
        self.show_shown_for();
    }

    /// Has Commons asked whether the titles just typed are free, once
    /// nothing was typed for that long.
    fn ask_titles(self: &Rc<Self>, after: Duration) {
        if let Some(asking) = self.asking.take() {
            asking.remove();
        }
        let window = Rc::downgrade(self);
        self.asking
            .replace(Some(glib::timeout_add_local_once(after, move || {
                let Some(window) = window.upgrade() else {
                    return;
                };
                window.asking.replace(None);
                window.keep();
                let mut titles = Vec::new();
                for photo in window.photos.borrow_mut().iter_mut() {
                    if photo.title == Title::Typed && wrong_title(&photo.page.title).is_none() {
                        photo.title = Title::Asked;
                        titles.push(photo.page.title.clone());
                    }
                }
                if !titles.is_empty() {
                    post(&window.sender, Message::CheckCommonsTitles(titles));
                }
            })));
    }

    /// What Commons says of a title; it may have been changed since.
    pub fn show_title(&self, title: &str, free: &Result<bool, String>) {
        self.keep();
        for photo in self.photos.borrow_mut().iter_mut() {
            if photo.page.title == title {
                photo.title = match free {
                    Ok(true) => Title::Free,
                    Ok(false) => Title::Used,
                    Err(error) => Title::Unknown(error.clone()),
                };
            }
        }
        self.tell();
    }

    /// The first language no text is in yet.
    fn unused_language(&self) -> &'static str {
        let texts = self.texts.borrow();
        let used: Vec<String> = texts.iter().map(|text| text.told().language).collect();
        TEXT_LANGUAGES[1..]
            .iter()
            .find(|code| !used.iter().any(|used| used == *code))
            .unwrap_or(&"en")
    }

    fn add_text(self: &Rc<Self>, told: &Told) {
        let block = TextBlock::new(told);
        let typed = Rc::downgrade(self);
        let counted = Rc::downgrade(&block);
        block.caption.connect_changed(move |_| {
            if let (Some(window), Some(block)) = (typed.upgrade(), counted.upgrade()) {
                block.count();
                window.tell();
            }
        });
        let chosen = Rc::downgrade(self);
        block.language.connect_selected_notify(move |_| {
            if let Some(window) = chosen.upgrade() {
                window.tell();
            }
        });
        let pressed = Rc::downgrade(self);
        let removed = Rc::downgrade(&block);
        block.remove.connect_clicked(move |_| {
            if let (Some(window), Some(block)) = (pressed.upgrade(), removed.upgrade()) {
                window.blocks.remove(&block.root);
                window
                    .texts
                    .borrow_mut()
                    .retain(|text| !Rc::ptr_eq(text, &block));
                window.show_texts();
                window.tell();
            }
        });
        self.blocks.append(&block.root);
        self.texts.borrow_mut().push(block);
        self.show_texts();
    }

    /// The last text cannot be removed: a photo has at least one caption.
    fn show_texts(&self) {
        let texts = self.texts.borrow();
        for text in texts.iter() {
            text.remove.set_visible(texts.len() > 1);
        }
        self.add.set_visible(texts.len() < TEXT_LANGUAGES.len() - 1);
    }

    /// Shows what a search found; what is typed may have changed since.
    pub fn show_found(&self, sought: Sought, text: &str, found: &Result<Vec<Found>, String>) {
        let picker = match sought {
            Sought::Subjects => &self.subjects,
            Sought::Categories => &self.categories,
            Sought::Events => &self.events,
        };
        if picker.search.text().trim() != text {
            return;
        }
        match found {
            Ok(found) => {
                picker.show(found);
                picker.say(&match found.is_empty() {
                    true => tr("Nothing found."),
                    false => String::new(),
                });
                // The test site has no subjects of its own to add to.
                picker
                    .create
                    .set_visible(self.live && sought == Sought::Subjects);
            }
            Err(error) => picker.say(error),
        }
    }

    /// Shows a box for each subject of the photo that has no picture on
    /// Wikidata, and has Wikidata asked about those it was not asked about.
    fn show_shown_for(self: &Rc<Self>) {
        // Wikidata only shows files of Commons itself.
        if !self.live {
            return;
        }
        while let Some(shown) = self.shown_for.first_child() {
            self.shown_for.remove(&shown);
        }
        let page = self.photos.borrow()[self.at.get()].page.clone();
        for subject in &page.subjects {
            let unpictured = self.unpictured.borrow().get(&subject.id).copied();
            if unpictured.is_none() {
                self.unpictured
                    .borrow_mut()
                    .insert(subject.id.clone(), false);
                post(&self.sender, Message::AskPictured(subject.id.clone()));
            }
            if unpictured != Some(true) {
                continue;
            }
            let shown = gtk::CheckButton::with_label(
                &tr("Show this photo on the page of {} in Wikidata").replace("{}", &subject.name),
            );
            shown.set_tooltip_text(Some(&tr(
                "Put this photo there once it is on Commons. Only one photo can be chosen.",
            )));
            shown.set_active(page.shown_for.contains(&subject.id));
            let (ticked, id) = (Rc::downgrade(self), subject.id.clone());
            shown.connect_toggled(move |shown| {
                if let Some(window) = ticked.upgrade() {
                    let at = window.at.get();
                    show_for(&mut window.photos.borrow_mut(), at, &id, shown.is_active());
                }
            });
            self.shown_for.append(&shown);
        }
        if self.shown_for.first_child().is_some() {
            self.shown_for.append(&label(
                &tr("That page has no picture yet. Wikipedia articles often show the picture of Wikidata: choose a good one."),
                "dim-label",
            ));
        }
        self.shown_for
            .set_visible(self.shown_for.first_child().is_some());
    }

    /// Wikidata says whether the page of this subject shows a picture.
    pub fn show_pictured(self: &Rc<Self>, id: &str, pictured: bool) {
        self.unpictured
            .borrow_mut()
            .insert(id.to_string(), !pictured);
        self.show_shown_for();
    }

    /// Asks what is to be said of the subject typed, that Wikidata lacks.
    fn ask_new(self: &Rc<Self>) {
        let typed = self.subjects.search.text().trim().to_string();
        let name = entry(&typed, &tr("The name, as it is usually written"));
        let what = entry(
            "",
            &tr("What this person or thing is, to tell it from others of the same name"),
        );
        what.set_placeholder_text(Some(&tr("French film director")));
        let language = self
            .texts
            .borrow()
            .first()
            .map_or("en", |text| language_of(&text.language));
        let language = language_list(language, &tr("The language of the two fields above"));
        let person = gtk::CheckButton::with_label(&tr("It is a person"));
        person.set_tooltip_text(Some(&tr(
            "Whether Wikidata is told that this is a human being",
        )));
        let is_named = self.photos.borrow()[self.at.get()].people.contains(&typed);
        person.set_active(is_named);
        let form = Fields(column(6));
        form.put(&tr("Name"), &name, "");
        form.put(&tr("What it is, in a few words"), &what, "");
        form.put(&tr("Language"), &language, "");
        person.set_margin_top(12);
        form.0.append(&person);

        let question = adw::AlertDialog::new(
            Some(&tr("Create this subject in Wikidata?")),
            Some(&tr(
                "Everyone sees it at once, and you cannot delete it yourself. Wikidata deletes people and things that are not known enough: books, newspapers or museums must already speak of them.",
            )),
        );
        question.set_extra_child(Some(&form.0));
        question.add_response("cancel", &tr("Cancel"));
        question.add_response("create", &tr("Create"));
        question.set_response_appearance("create", adw::ResponseAppearance::Suggested);
        question.set_close_response("cancel");
        question.set_response_enabled("create", false);
        for field in [&name, &what] {
            let (question, fields) = (question.downgrade(), [name.clone(), what.clone()]);
            field.connect_changed(move |_| {
                if let Some(question) = question.upgrade() {
                    let filled = fields.iter().all(|field| !field.text().trim().is_empty());
                    question.set_response_enabled("create", filled);
                }
            });
        }
        let window = Rc::downgrade(self);
        question.connect_response(Some("create"), move |_, _| {
            let Some(window) = window.upgrade() else {
                return;
            };
            let page = window.photos.borrow()[window.at.get()].page.clone();
            window.subjects.show(&[]);
            window.subjects.say(&tr("Creating it in Wikidata…"));
            post(
                &window.sender,
                Message::CreateSubject {
                    folder: page.folder,
                    stem: page.stem,
                    new: NewSubject {
                        name: name.text().trim().to_string(),
                        what: what.text().trim().to_string(),
                        language: language_of(&language).to_string(),
                        is_person: person.is_active(),
                    },
                },
            );
        });
        question.present(Some(&self.dialog));
    }

    /// Adds a subject just created to the photo it was created for, that may
    /// not be the one shown any more.
    pub fn show_created(
        self: &Rc<Self>,
        folder: &str,
        stem: &str,
        created: &Result<Found, String>,
    ) {
        let found = match created {
            Ok(found) => found,
            Err(error) => {
                self.subjects
                    .say(&format!("{}: {error}", tr("Not created in Wikidata")));
                return;
            }
        };
        let of = |photo: &Photo| photo.page.folder == folder && photo.page.stem == stem;
        let Some(at) = self.photos.borrow().iter().position(of) else {
            return;
        };
        if at == self.at.get() {
            self.subjects.search.set_text("");
            self.subjects.add(found.clone());
        } else {
            let page = &mut self.photos.borrow_mut()[at].page;
            page.subjects.push(found.clone());
        }
        self.subjects.say(
            &tr("{} is now in Wikidata, as {number}. The address of its page is in the Log.")
                .replace("{}", &found.name)
                .replace("{number}", &found.id),
        );
    }

    fn tell(&self) {
        if self.filling.get() {
            return;
        }
        self.keep();
        let photos = self.photos.borrow();
        let at = self.at.get();
        let shown = &photos[at];
        self.title_note.set_text(&match &shown.title {
            _ if wrong_title(&shown.page.title).is_some() => String::new(),
            Title::Typed | Title::Asked => tr("Asking Commons whether this title is free…"),
            Title::Free => tr("Nobody uses this title yet."),
            Title::Used => String::new(),
            Title::Unknown(error) => error.clone(),
        });
        for (part, button) in &self.same {
            button.set_visible(photos.len() > 1);
            // The place of a photo that says none is no example to follow.
            let example = *part != Part::Place || shown.position.is_some();
            button.set_sensitive(example && differs(&photos, at, *part));
        }
        let why = holds_back(&photos, at);
        let asked = photos
            .iter()
            .filter(|photo| matches!(photo.title, Title::Typed | Title::Asked))
            .count();
        self.share.set_sensitive(why.is_none() && asked == 0);
        let (said, class) = match why {
            Some(why) => (why, "error"),
            None if asked > 0 && photos.len() > 1 => (
                tr("Asking Commons whether the titles are free: {} left")
                    .replace("{}", &asked.to_string()),
                "dim-label",
            ),
            None => (String::new(), "dim-label"),
        };
        self.note.set_text(&said);
        self.note.set_css_classes(&[class]);
    }

    /// The last question: what is shared there cannot be taken back.
    fn ask_last(self: &Rc<Self>) {
        let count = self.photos.borrow().len();
        let mut says = vec![
            ngettext(
                "Everyone can see and reuse the photo. You cannot delete it yourself: only the administrators of Commons can.",
                "Everyone can see and reuse the photos. You cannot delete them yourself: only the administrators of Commons can.",
                count as u32,
            ),
            tr("People you can recognise, taken in a private place, must have agreed."),
        ];
        let photos = self.photos.borrow();
        let shown_for = names_shown_for(&photos);
        if !shown_for.is_empty() {
            says.push(
                tr("Wikidata then shows the photo you chose on the page of: {}")
                    .replace("{}", &shown_for.join(", ")),
            );
        }
        says.push(goes_to(self.live, count));
        let question = adw::AlertDialog::new(
            Some(
                &ngettext(
                    "Share this photo with everyone?",
                    "Share these {} photos with everyone?",
                    count as u32,
                )
                .replace("{}", &count.to_string()),
            ),
            Some(&says.join("\n\n")),
        );
        question.add_response("cancel", &tr("Cancel"));
        question.add_response("share", &tr("Share"));
        question.set_response_appearance("share", adw::ResponseAppearance::Suggested);
        question.set_default_response(Some("cancel"));
        question.set_close_response("cancel");
        let window = Rc::downgrade(self);
        question.connect_response(Some("share"), move |_, _| {
            if let Some(window) = window.upgrade() {
                window.keep();
                let photos = window.photos.borrow();
                let pages = photos.iter().map(|photo| photo.page.clone()).collect();
                post(&window.sender, Message::ShareOnCommons(pages));
                drop(photos);
                window.dialog.close();
            }
        });
        question.present(Some(&self.dialog));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proposal() -> Proposal {
        Proposal {
            draft: None,
            folder: "2026/2026-08 Lake".to_string(),
            stem: "DSCF1".to_string(),
            taken: Taken {
                at: chrono::NaiveDate::from_ymd_opt(2026, 8, 12)
                    .unwrap()
                    .and_hms_opt(20, 22, 40),
                position: Some((43.5, 5.25)),
            },
            caption: "A boat\non a lake.".to_string(),
            album: "Lake".to_string(),
            language: "en",
            licence: Licence::By4,
            hidden_code: false,
            author: String::new(),
            account: "Ada".to_string(),
            people: Vec::new(),
            fields: None,
            already: None,
            live: false,
            wikiportraits: false,
        }
    }

    #[test]
    fn what_a_model_proposed_fills_the_page_and_its_subjects_wait_to_be_confirmed() {
        let texts = ["en", "fr"].map(|language| Told {
            language: language.to_string(),
            caption: format!("Boat, {language}"),
            description: "Longer".to_string(),
        });
        let mut proposal = Proposal {
            fields: Some(Proposed {
                model: "seer".to_string(),
                title: "Sailing boat on a lake".to_string(),
                texts: texts.to_vec(),
                categories: vec![one("Sailing boats")],
                subjects: vec![one("boat")],
            }),
            ..proposal()
        };
        let page = proposal.page();
        assert_eq!(page.title, "Sailing boat on a lake, 2026-08-12");
        assert_eq!(page.texts, texts);
        assert_eq!(page.categories, [one("Sailing boats")]);
        assert!(page.subjects.is_empty());
        // A photo no model could be shown.
        proposal.fields = Some(Proposed::default());
        assert_eq!(proposal.page().texts[0].caption, "A boat on a lake.");
    }

    #[test]
    fn a_page_is_proposed_from_what_is_known_of_the_photo() {
        let mut proposal = proposal();
        let page = proposal.page();
        assert_eq!(page.title, "A boat, 2026-08-12");
        assert_eq!(page.texts[0].caption, "A boat on a lake.");
        assert_eq!(page.taken, "2026-08-12 20:22:40");
        assert_eq!(page.author, "Ada");
        assert_eq!(page.position, Some((43.5, 5.25)));
        proposal.caption.clear();
        proposal.author = "Ada L.".to_string();
        assert_eq!(proposal.page().title, "Lake, 2026-08-12");
        assert_eq!(proposal.page().author, "Ada L.");
        // What was typed before wins over all that.
        let mut typed = page;
        typed.title = "Mine".to_string();
        proposal.draft = Some(typed.clone());
        assert_eq!(proposal.page(), typed);
    }

    fn one(name: &str) -> Found {
        Found {
            id: name.to_string(),
            name: name.to_string(),
            what: String::new(),
        }
    }

    #[test]
    fn events_go_with_a_photo_only_while_wikiportraits_is_on() {
        let mut typed = proposal().page();
        typed.events = vec![one("WikiPortraits CES 2026")];
        let mut proposal = Proposal {
            draft: Some(typed.clone()),
            wikiportraits: true,
            ..proposal()
        };
        assert_eq!(proposal.page().events, typed.events);
        proposal.wikiportraits = false;
        assert!(proposal.page().events.is_empty());
    }

    #[test]
    fn a_subject_shows_one_photo_and_none_once_taken_out() {
        let mut photos = photos(2);
        for photo in &mut photos {
            photo.page.subjects = vec![one("Q1"), one("Q2")];
        }
        show_for(&mut photos, 0, "Q1", true);
        show_for(&mut photos, 0, "Q2", true);
        show_for(&mut photos, 1, "Q1", true);
        assert_eq!(photos[0].page.shown_for, ["Q2"]);
        assert_eq!(photos[1].page.shown_for, ["Q1"]);
        assert_eq!(names_shown_for(&photos), ["Q2", "Q1"]);
        show_for(&mut photos, 1, "Q1", false);
        assert!(photos[1].page.shown_for.is_empty());
        // The subjects of the second given to all no longer hold the other.
        photos[1].page.subjects = vec![one("Q1")];
        same_for_all(&mut photos, 1, Part::Subjects);
        assert!(names_shown_for(&photos).is_empty());
        assert!(photos[0].page.shown_for.is_empty());
    }

    #[test]
    fn photos_go_to_commons_only_when_it_is_chosen() {
        assert_eq!(site(true).wiki, "https://commons.wikimedia.org");
        assert_eq!(site(false).wiki, "https://test-commons.wikimedia.org");
        // The same account opens both.
        assert_eq!(site(true).accounts, site(false).accounts);
    }

    #[test]
    fn what_a_page_misses_is_told() {
        let mut page = proposal().page();
        assert_eq!(missing(&page, &Title::Free), None);
        assert_eq!(missing(&page, &Title::Unknown(String::new())), None);
        assert!(missing(&page, &Title::Used).is_some());
        page.texts[0].caption = "x".repeat(CAPTION_LETTERS);
        assert_eq!(missing(&page, &Title::Free), None);
        page.texts[0].caption.push('x');
        assert!(missing(&page, &Title::Free).unwrap().contains("250"));
        page.texts[0].caption = " ".to_string();
        assert!(missing(&page, &Title::Free).is_some());
        page.texts[0].caption = "Boat".to_string();
        page.texts.push(page.texts[0].clone());
        assert!(
            missing(&page, &Title::Free)
                .unwrap()
                .contains("same language")
        );
        page.texts[1].language = "fr".to_string();
        assert_eq!(missing(&page, &Title::Free), None);
        page.title = "a/b".to_string();
        assert!(missing(&page, &Title::Free).unwrap().ends_with("/"));
    }
    fn photos(count: usize) -> Vec<Photo> {
        let proposals = (0..count).map(|at| Proposal {
            stem: format!("DSCF{at}"),
            ..proposal()
        });
        let mut photos = proposed(proposals.collect());
        for photo in &mut photos {
            photo.title = Title::Free;
        }
        photos
    }

    fn titles(photos: &[Photo]) -> Vec<&str> {
        photos
            .iter()
            .map(|photo| photo.page.title.as_str())
            .collect()
    }

    #[test]
    fn photos_of_one_title_get_a_number() {
        assert_eq!(titles(&photos(1)), ["A boat, 2026-08-12"]);
        assert_eq!(
            titles(&photos(2)),
            ["A boat, 2026-08-12 (1)", "A boat, 2026-08-12 (2)"]
        );
        // What was typed stays, and its number is not given again.
        let mut given = [
            ("Lake".to_string(), false),
            ("lake (1)".to_string(), true),
            ("lake".to_string(), false),
            ("Boat".to_string(), false),
        ];
        number_titles(&mut given);
        let given: Vec<&str> = given.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(given, ["Lake (2)", "lake (1)", "lake (3)", "Boat"]);
        assert_eq!(unnumbered("Lake (12)"), "Lake");
        assert_eq!(unnumbered("Lake (big)"), "Lake (big)");
    }

    #[test]
    fn what_one_page_says_is_given_to_all_but_when_and_where() {
        let mut photos = photos(3);
        photos[1].page.title = "Regatta".to_string();
        photos[1].page.taken = "2026".to_string();
        photos[1].page.licence = Licence::Zero;
        photos[1].page.author = "Grace".to_string();
        photos[1].page.position = None;
        photos[2].position = Some((1.0, 2.0));
        let parts = [Part::Title, Part::Licence, Part::Place];
        for part in parts {
            assert!(differs(&photos, 1, part), "{part:?}");
            same_for_all(&mut photos, 1, part);
            assert!(!differs(&photos, 1, part), "{part:?}");
        }
        assert_eq!(
            titles(&photos),
            ["Regatta (1)", "Regatta (2)", "Regatta (3)"]
        );
        assert!(photos.iter().all(|photo| photo.title == Title::Typed));
        assert!(photos.iter().all(|photo| photo.page.author == "Grace"));
        assert!(photos.iter().all(|photo| photo.page.position.is_none()));
        assert_eq!(photos[0].page.taken, "2026-08-12 20:22:40");
        // Shown again, each has its own place.
        photos[0].page.position = photos[0].position;
        same_for_all(&mut photos, 0, Part::Place);
        assert_eq!(photos[0].page.position, Some((43.5, 5.25)));
        assert_eq!(photos[2].page.position, Some((1.0, 2.0)));
        assert!(!differs(&photos, 0, Part::Texts));
    }

    #[test]
    fn a_photo_that_is_not_shown_can_hold_the_others_back() {
        let mut photos = photos(3);
        assert_eq!(holds_back(&photos, 0), None);
        photos[2].page.texts[0].caption.clear();
        assert!(holds_back(&photos, 0).unwrap().starts_with("Photo 3: "));
        assert!(!holds_back(&photos, 2).unwrap().starts_with("Photo"));
        photos[2] = photos[1].clone();
        photos[2].page.title = photos[2].page.title.to_lowercase();
        photos[1].page.title = photos[2].page.title.replacen('a', "A", 1);
        assert!(holds_back(&photos, 0).unwrap().starts_with("Photo 2: "));
        assert!(holds_back(&photos, 1).unwrap().starts_with("Another"));
    }
}
