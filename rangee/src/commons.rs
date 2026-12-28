//! What is shown of Wikimedia Commons: the account in the settings, and the
//! window that asks what the page of a photo is to say.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gdk, glib};
use rangee_core::commons::{
    CAPTION_LETTERS, Found, Licence, NAME, Page, Site, TEST_NAME, Taken, Told, WrongTitle,
    title_from, wrong_title,
};

use crate::message::{Message, post};
use crate::settings::TEXT_LANGUAGES;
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
        identity: format!(
            "rangee/{} (https://github.com/benjaminbellamy/rangee)",
            env!("CARGO_PKG_VERSION")
        ),
    }
}

fn goes_to(live: bool) -> String {
    match live {
        true => tr("This photo goes to Wikimedia Commons."),
        false => tr("This photo goes to the test site, not to Wikimedia Commons."),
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

/// What the window proposes.
pub struct Proposal {
    /// What was typed the last time the window was open for this photo.
    pub draft: Option<Page>,
    pub folder: String,
    pub stem: String,
    pub picture: Option<gdk::Texture>,
    pub taken: Taken,
    /// What is said of the photo, or the name of its album.
    pub caption: String,
    pub album: String,
    /// The code of the language of the caption.
    pub language: &'static str,
    pub licence: Licence,
    /// The name of the author, and that of the account.
    pub author: String,
    pub account: String,
    /// Who was named on the photo.
    pub people: Vec<String>,
    /// The day the photo was shared there, if it was.
    pub already: Option<String>,
    /// Whether it goes to Commons, and not to the test site.
    pub live: bool,
}

impl Proposal {
    /// The page as the window first shows it.
    fn page(&self) -> Page {
        self.draft.clone().unwrap_or_else(|| Page {
            folder: self.folder.clone(),
            stem: self.stem.clone(),
            title: title_from(
                match self.caption.is_empty() {
                    true => &self.album,
                    false => &self.caption,
                },
                self.taken.at,
            ),
            texts: vec![Told {
                language: self.language.to_string(),
                caption: self.caption.replace('\n', " "),
                description: String::new(),
            }],
            subjects: Vec::new(),
            categories: Vec::new(),
            taken: self.taken.at.map_or(String::new(), |at| {
                at.format("%Y-%m-%d %H:%M:%S").to_string()
            }),
            author: match self.author.is_empty() {
                true => self.account.clone(),
                false => self.author.clone(),
            },
            licence: self.licence,
            position: self.taken.position,
        })
    }
}

/// What is known of whether a title is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Title {
    /// Commons has not answered.
    Asked,
    Free,
    Used,
    /// Commons could not say: it will when the photo is sent.
    Unknown,
}

/// Why a page cannot go yet, in the words of the window.
fn missing(page: &Page, title: Title) -> Option<String> {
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
    if title == Title::Used {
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
        let names = text_language_names();
        let names: Vec<&str> = names[1..].iter().map(String::as_str).collect();
        let language = gtk::DropDown::from_strings(&names);
        language.set_tooltip_text(Some(&tr(
            "The language the caption and the description are written in",
        )));
        let at = TEXT_LANGUAGES[1..]
            .iter()
            .position(|code| *code == told.language);
        language.set_selected(at.unwrap_or_default() as u32);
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
            language: TEXT_LANGUAGES[1 + self.language.selected() as usize].to_string(),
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
}

/// A search, what it found, and what was chosen of it.
struct Picker {
    root: gtk::Box,
    search: gtk::SearchEntry,
    results: gtk::ListBox,
    found: RefCell<Vec<Found>>,
    note: gtk::Label,
    chips: adw::WrapBox,
    chosen: RefCell<Vec<Found>>,
}

impl Picker {
    fn new(
        sought: Sought,
        chosen: &[Found],
        people: &[String],
        sender: &Sender<Message>,
    ) -> Rc<Picker> {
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
        if !people.is_empty() {
            let named = adw::WrapBox::new();
            named.set_child_spacing(6);
            named.set_line_spacing(6);
            named.append(&label(&tr("Named on this photo:"), "dim-label"));
            for name in people {
                let button = gtk::Button::with_label(name);
                button.set_tooltip_text(Some(&tr("Search for this name in Wikidata")));
                let search = search.clone();
                button.connect_clicked(move |button| {
                    search.set_text(&button.label().unwrap_or_default());
                });
                named.append(&button);
            }
            root.append(&named);
        }
        let note = label("", "dim-label");
        note.set_visible(false);
        root.append(&note);
        root.append(&results);
        let picker = Rc::new(Picker {
            root,
            search,
            results,
            found: RefCell::new(Vec::new()),
            note,
            chips,
            chosen: RefCell::new(chosen.to_vec()),
        });
        picker.show_chosen();
        let typed = Rc::downgrade(&picker);
        let sender = sender.clone();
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
            post(&sender, Message::SearchCommons(sought, text));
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
        self.found.replace(found.to_vec());
    }

    fn choose(self: &Rc<Self>, at: usize) {
        let Some(found) = self.found.borrow().get(at).cloned() else {
            return;
        };
        if !self.chosen.borrow().iter().any(|one| one.id == found.id) {
            self.chosen.borrow_mut().push(found);
        }
        self.show_chosen();
        self.search.set_text("");
        self.search.grab_focus();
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
                }
            });
            self.chips.append(&chip);
        }
    }
}

/// The window that asks what the page of a photo is to say.
pub struct PageWindow {
    dialog: adw::Dialog,
    folder: String,
    stem: String,
    title: gtk::Entry,
    title_note: gtk::Label,
    title_known: Cell<Title>,
    asking: RefCell<Option<glib::SourceId>>,
    blocks: gtk::Box,
    add: gtk::Button,
    texts: RefCell<Vec<Rc<TextBlock>>>,
    subjects: Rc<Picker>,
    categories: Rc<Picker>,
    licences: [gtk::CheckButton; 3],
    author: gtk::Entry,
    taken: gtk::Entry,
    place: gtk::CheckButton,
    position: Option<(f64, f64)>,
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
        proposal: &Proposal,
    ) -> Rc<PageWindow> {
        let page = proposal.page();
        let tabs = gtk::Stack::new();
        tabs.set_vhomogeneous(true);
        let tab_bar = gtk::StackSwitcher::new();
        tab_bar.set_stack(Some(&tabs));
        tab_bar.set_halign(gtk::Align::Center);

        let fields = Fields::new(&tabs, "title", &tr("Title"));
        let title = entry(&page.title, &tr("The title of the photo on Commons"));
        fields.put(
            &tr("Title"),
            &title,
            &tr(
                "It becomes the name of the file. It says what the photo shows, and no other file on Commons has it.",
            ),
        );
        let title_note = label("", "caption");
        fields.0.append(&title_note);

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

        let subjects = Picker::new(Sought::Subjects, &page.subjects, &proposal.people, sender);
        let fields = Fields::new(&tabs, "subjects", &tr("Subjects"));
        fields.put(
            &tr("Who or what is on the photo"),
            &subjects.root,
            &match proposal.live {
                true => tr(
                    "Searched for in Wikidata, that gets the words you type. Choose the right one: many people and places share a name.",
                ),
                false => tr(
                    "Searched for in Wikidata, that gets the words you type. The test site cannot keep subjects: they only go to Wikimedia Commons.",
                ),
            },
        );
        let categories = Picker::new(Sought::Categories, &page.categories, &[], sender);
        let fields = Fields::new(&tabs, "categories", &tr("Categories"));
        fields.put(
            &tr("Categories of Commons"),
            &categories.root,
            &tr(
                "People find photos on Commons by their categories. Most are in English; choose the most exact ones.",
            ),
        );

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
        for (choice, licence) in licences.iter().zip(Licence::ALL) {
            if choice != &licences[0] {
                choice.set_group(Some(&licences[0]));
            }
            choice.set_active(licence == page.licence);
        }
        fields.put(&tr("What others may do with the photo"), &choices, "");
        let author = entry(
            &page.author,
            &tr("The name shown as the author of the photo"),
        );
        fields.put(
            &tr("Author"),
            &author,
            &tr(
                "Only share photos you took yourself. The name links to your account, {}, that everyone sees.",
            )
            .replace("{}", &proposal.account),
        );

        let fields = Fields::new(&tabs, "date", &tr("Date and place"));
        let taken = entry(
            &page.taken,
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
        place.set_active(page.position.is_some());
        place.set_sensitive(proposal.taken.position.is_some());
        fields.put(
            &tr("Place"),
            &place,
            &match proposal.taken.position {
                Some((latitude, longitude)) => tr(
                    "{}: everyone can see it. When the box is not ticked, the place is also taken out of the file.",
                )
                .replace("{}", &format!("{latitude:.5}, {longitude:.5}")),
                None => tr("This photo does not say where it was taken."),
            },
        );

        let share = gtk::Button::with_label(&tr("Share…"));
        share.add_css_class("suggested-action");
        share.set_tooltip_text(Some(&tr("Share the photo, after a last question")));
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
        if let Some(picture) = &proposal.picture {
            let shown = gtk::Picture::for_paintable(picture);
            // Its size is asked for: a page too high for the window would make
            // it as small as can be.
            let scale = (f64::from(PICTURE_WIDTH) / f64::from(picture.width()))
                .min(f64::from(PICTURE_HEIGHT) / f64::from(picture.height()));
            let shown_as = |pixels: i32| (f64::from(pixels) * scale).round() as i32;
            let (width, height) = (shown_as(picture.width()), shown_as(picture.height()));
            shown.set_can_shrink(true);
            shown.set_size_request(width, height);
            let small = adw::Clamp::new();
            small.set_maximum_size(width);
            small.set_valign(gtk::Align::Center);
            small.set_child(Some(&shown));
            top.append(&small);
        }
        let says = column(6);
        says.set_valign(gtk::Align::Center);
        says.append(&label(&goes_to(proposal.live), "heading"));
        if let Some(day) = &proposal.already {
            says.append(&label(
                &tr("You shared this photo there on {} already.").replace("{}", day),
                "dim-label",
            ));
        }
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
            folder: page.folder,
            stem: page.stem,
            title,
            title_note,
            title_known: Cell::new(Title::Asked),
            asking: RefCell::new(None),
            blocks,
            add,
            texts: RefCell::new(Vec::new()),
            subjects,
            categories,
            licences,
            author,
            taken,
            place,
            position: proposal.taken.position,
            live: proposal.live,
            note,
            share,
            sender: sender.clone(),
        });
        window.connect(&cancel);
        for told in &page.texts {
            window.add_text(told);
        }
        window.ask_title(Duration::ZERO);
        window.tell();
        window.dialog.present(Some(parent));
        window
    }

    fn connect(self: &Rc<Self>, cancel: &gtk::Button) {
        let typed = Rc::downgrade(self);
        self.title.connect_changed(move |_| {
            if let Some(window) = typed.upgrade() {
                window.ask_title(TYPED);
                window.tell();
            }
        });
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
        for picker in [&self.subjects, &self.categories] {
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
                post(
                    &window.sender,
                    Message::CommonsClosed(Box::new(window.page())),
                );
            }
        });
    }

    /// The page as the fields say it.
    fn page(&self) -> Page {
        let text = |entry: &gtk::Entry| entry.text().trim().to_string();
        let licence = self
            .licences
            .iter()
            .position(gtk::CheckButton::is_active)
            .map_or(Licence::default(), |at| Licence::ALL[at]);
        Page {
            folder: self.folder.clone(),
            stem: self.stem.clone(),
            title: text(&self.title),
            texts: self.texts.borrow().iter().map(|text| text.told()).collect(),
            subjects: self.subjects.chosen.borrow().clone(),
            categories: self.categories.chosen.borrow().clone(),
            taken: text(&self.taken),
            author: text(&self.author),
            licence,
            position: self.position.filter(|_| self.place.is_active()),
        }
    }

    /// Has Commons asked whether the title is free, once nothing was typed
    /// for that long.
    fn ask_title(self: &Rc<Self>, after: Duration) {
        if let Some(asking) = self.asking.take() {
            asking.remove();
        }
        self.title_known.set(Title::Asked);
        let window = Rc::downgrade(self);
        self.asking
            .replace(Some(glib::timeout_add_local_once(after, move || {
                let Some(window) = window.upgrade() else {
                    return;
                };
                window.asking.replace(None);
                let title = window.page().title;
                if wrong_title(&title).is_none() {
                    post(&window.sender, Message::CheckCommonsTitle(title));
                }
            })));
    }

    /// What Commons says of a title; it may have been changed since.
    pub fn show_title(&self, title: &str, free: &Result<bool, String>) {
        if self.page().title != title {
            return;
        }
        self.title_known.set(match free {
            Ok(true) => Title::Free,
            Ok(false) => Title::Used,
            Err(_) => Title::Unknown,
        });
        self.tell();
        if let Err(error) = free {
            self.title_note.set_text(error);
        }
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
            }
            Err(error) => picker.say(error),
        }
    }

    fn tell(&self) {
        let page = self.page();
        let known = self.title_known.get();
        self.title_note.set_text(&match known {
            _ if wrong_title(&page.title).is_some() => String::new(),
            Title::Asked => tr("Asking Commons whether this title is free…"),
            Title::Free => tr("Nobody uses this title yet."),
            Title::Used | Title::Unknown => String::new(),
        });
        let why = missing(&page, known);
        self.note.set_text(why.as_deref().unwrap_or_default());
        self.share
            .set_sensitive(why.is_none() && known != Title::Asked);
    }

    /// The last question: what is shared there cannot be taken back.
    fn ask_last(self: &Rc<Self>) {
        let question = adw::AlertDialog::new(
            Some(&tr("Share this photo with everyone?")),
            Some(&format!(
                "{}\n\n{}\n\n{}",
                tr(
                    "Everyone can see and reuse the photo. You cannot delete it yourself: only the administrators of Commons can.",
                ),
                tr("People you can recognise, taken in a private place, must have agreed."),
                goes_to(self.live),
            )),
        );
        question.add_response("cancel", &tr("Cancel"));
        question.add_response("share", &tr("Share"));
        question.set_response_appearance("share", adw::ResponseAppearance::Suggested);
        question.set_default_response(Some("cancel"));
        question.set_close_response("cancel");
        let window = Rc::downgrade(self);
        question.connect_response(Some("share"), move |_, _| {
            if let Some(window) = window.upgrade() {
                post(
                    &window.sender,
                    Message::ShareOnCommons(Box::new(window.page())),
                );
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
            picture: None,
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
            author: String::new(),
            account: "Ada".to_string(),
            people: Vec::new(),
            already: None,
            live: false,
        }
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
        assert_eq!(missing(&page, Title::Free), None);
        assert_eq!(missing(&page, Title::Unknown), None);
        assert!(missing(&page, Title::Used).is_some());
        page.texts[0].caption = "x".repeat(CAPTION_LETTERS);
        assert_eq!(missing(&page, Title::Free), None);
        page.texts[0].caption.push('x');
        assert!(missing(&page, Title::Free).unwrap().contains("250"));
        page.texts[0].caption = " ".to_string();
        assert!(missing(&page, Title::Free).is_some());
        page.texts[0].caption = "Boat".to_string();
        page.texts.push(page.texts[0].clone());
        assert!(
            missing(&page, Title::Free)
                .unwrap()
                .contains("same language")
        );
        page.texts[1].language = "fr".to_string();
        assert_eq!(missing(&page, Title::Free), None);
        page.title = "a/b".to_string();
        assert!(missing(&page, Title::Free).unwrap().ends_with("/"));
    }
}
