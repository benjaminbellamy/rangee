//! The documentation of the application, in a window of its own. It is the
//! Markdown documents of the `docs` folder, compiled into the program with
//! their pictures, and read here: only the forms these documents use are
//! understood (headings, paragraphs, lists, code, bold, italic, links,
//! pictures).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, graphene, pango};

use sourceview5::prelude::BufferExt;

use crate::message::{Message, post};
use crate::settings::LANGUAGES;
use crate::window::{close_on_escape, language_names};

/// The documents and their pictures, by the name they give them.
struct Manual {
    /// What each of [`PAGES`] is called, a line each.
    names: &'static str,
    text: &'static str,
    pictures: [(&'static str, &'static [u8]); 16],
    /// All that a script can use: a document of its own.
    lua: &'static str,
    /// The AI programs made by others: how to install them and set them up.
    ai: &'static str,
}

impl Manual {
    /// The text of one of [`PAGES`].
    fn page(&self, page: &str) -> &'static str {
        match page {
            LUA => self.lua,
            AI => self.ai,
            _ => self.text,
        }
    }
}

macro_rules! manual {
    ($language:literal) => {
        Manual {
            names: include_str!(concat!("../../docs/", $language, "/titles.txt")),
            text: include_str!(concat!("../../docs/", $language, "/rangee.md")),
            pictures: [
                ("../../bowerbird.svg", include_bytes!("../../bowerbird.svg")),
                (
                    "workflow.svg",
                    include_bytes!(concat!("../../docs/", $language, "/workflow.svg")),
                ),
                (
                    "import.svg",
                    include_bytes!(concat!("../../docs/", $language, "/import.svg")),
                ),
                (
                    "drive.svg",
                    include_bytes!(concat!("../../docs/", $language, "/drive.svg")),
                ),
                (
                    "queue.svg",
                    include_bytes!(concat!("../../docs/", $language, "/queue.svg")),
                ),
                (
                    "copies.svg",
                    include_bytes!(concat!("../../docs/", $language, "/copies.svg")),
                ),
                (
                    "ai.svg",
                    include_bytes!(concat!("../../docs/", $language, "/ai.svg")),
                ),
                (
                    "models.svg",
                    include_bytes!(concat!("../../docs/", $language, "/models.svg")),
                ),
                (
                    "abilities.svg",
                    include_bytes!(concat!("../../docs/", $language, "/abilities.svg")),
                ),
                (
                    "results.svg",
                    include_bytes!(concat!("../../docs/", $language, "/results.svg")),
                ),
                (
                    "scripts.svg",
                    include_bytes!(concat!("../../docs/", $language, "/scripts.svg")),
                ),
                (
                    "mcp.svg",
                    include_bytes!(concat!("../../docs/", $language, "/mcp.svg")),
                ),
                (
                    "overview.svg",
                    include_bytes!(concat!("../../docs/", $language, "/overview.svg")),
                ),
                (
                    "places.svg",
                    include_bytes!(concat!("../../docs/", $language, "/places.svg")),
                ),
                (
                    "s3.svg",
                    include_bytes!(concat!("../../docs/", $language, "/s3.svg")),
                ),
                (
                    "features.svg",
                    include_bytes!(concat!("../../docs/", $language, "/features.svg")),
                ),
            ],
            lua: include_str!(concat!("../../docs/", $language, "/lua-reference.md")),
            ai: include_str!(concat!("../../docs/", $language, "/ai.md")),
        }
    };
}

/// The document in each language it is written in, English first.
const MANUALS: [(&str, Manual); 6] = [
    ("en", manual!("en")),
    ("de", manual!("de")),
    ("es", manual!("es")),
    ("fr", manual!("fr")),
    ("it", manual!("it")),
    ("nl", manual!("nl")),
];

/// The document in the first of `languages` it is written in, which are
/// given as the system names them (`fr_FR.UTF-8`, `fr`); in English
/// failing that.
fn manual_for(languages: &[String]) -> &'static Manual {
    languages
        .iter()
        .find_map(|language| {
            let code = language.split(['_', '.', '@']).next().unwrap_or_default();
            MANUALS.iter().find(|(written, _)| *written == code)
        })
        .map_or(&MANUALS[0].1, |(_, manual)| manual)
}

/// The languages the documentation is looked for in, the first it is written
/// in being shown; `language` is one of [`LANGUAGES`].
fn languages_for(language: &str) -> Vec<String> {
    match language == LANGUAGES[0] {
        // Those the interface was asked in, the choice of the settings first.
        true => glib::language_names()
            .iter()
            .map(|name| name.to_string())
            .collect(),
        false => vec![language.to_string()],
    }
}

/// A part of the documentation under one of its headings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Its heading after that of the chapter it is in.
    pub title: String,
    pub heading: String,
    pub text: String,
}

/// The parts of the documentation in one of [`LANGUAGES`], as it is written.
pub fn sections(language: &str) -> Vec<Section> {
    let manual = manual_for(&languages_for(language));
    [manual.text, manual.ai]
        .into_iter()
        .flat_map(sections_of)
        .collect()
}

fn sections_of(document: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut chapter = "";
    let mut in_code = false;
    for line in document.lines() {
        in_code ^= line.trim_start().starts_with("```");
        let under = line.strip_prefix("### ").filter(|_| !in_code);
        let over = line.strip_prefix("## ").filter(|_| !in_code);
        if let Some(heading) = over.or(under) {
            let title = match over {
                Some(_) => heading.to_string(),
                None => format!("{chapter} › {heading}"),
            };
            chapter = over.unwrap_or(chapter);
            sections.push(Section {
                title,
                heading: heading.to_string(),
                text: String::new(),
            });
        } else if let Some(section) = sections.last_mut() {
            section.text.push_str(line);
            section.text.push('\n');
        }
    }
    // The first is the list of contents.
    sections.drain(..sections.len().min(1));
    sections.retain(|section| !section.text.trim().is_empty());
    sections
}

/// How wide the text may get, to stay easy to read.
const WIDTH: i32 = 860;
/// How wide the index is until it is dragged.
const INDEX_WIDTH: i32 = 290;

#[derive(Debug, PartialEq)]
enum Block {
    Heading {
        level: usize,
        text: String,
    },
    Paragraph(String),
    /// A line of a list: what stands before it, and how deep it is nested.
    Item {
        mark: String,
        depth: usize,
        text: String,
    },
    Code {
        text: String,
        /// Whether it is said to be Lua: its words have colours.
        lua: bool,
    },
    Picture {
        said: String,
        file: String,
    },
}

/// What stands before a line of a list, and the rest of the line.
fn item(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line.strip_prefix("- ") {
        return Some(("•".to_string(), rest));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(". ")?;
    (digits > 0).then(|| (format!("{}.", &line[..digits]), rest))
}

/// A picture alone on its line: what it says and its file.
fn picture(line: &str) -> Option<(&str, &str)> {
    let (said, file) = line
        .strip_prefix("![")?
        .strip_suffix(')')?
        .split_once("](")?;
    Some((said, file))
}

fn parse(document: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut code: Option<(String, bool)> = None;
    // Whether the next line of text goes on with the block before it.
    let mut open = false;
    for line in document.lines() {
        if let Some((lines, lua)) = &mut code {
            if line.trim_start().starts_with("```") {
                blocks.push(Block::Code {
                    text: std::mem::take(lines),
                    lua: *lua,
                });
                code = None;
            } else {
                if !lines.is_empty() {
                    lines.push('\n');
                }
                lines.push_str(line);
            }
            continue;
        }
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if text.starts_with("```") {
            code = Some((String::new(), text == "```lua"));
            open = false;
        } else if text.is_empty() {
            open = false;
        } else if let Some((level, title)) = text
            .split_once(' ')
            .filter(|(marks, _)| !marks.is_empty() && marks.chars().all(|c| c == '#'))
            .map(|(marks, title)| (marks.len(), title))
        {
            blocks.push(Block::Heading {
                level,
                text: title.to_string(),
            });
            open = false;
        } else if let Some((said, file)) = picture(text) {
            blocks.push(Block::Picture {
                said: said.to_string(),
                file: file.to_string(),
            });
            open = false;
        } else if let Some((mark, rest)) = item(text) {
            blocks.push(Block::Item {
                mark,
                depth: indent / 2,
                text: rest.to_string(),
            });
            open = true;
        } else {
            match blocks.last_mut().filter(|_| open) {
                Some(Block::Paragraph(before) | Block::Item { text: before, .. }) => {
                    before.push(' ');
                    before.push_str(text);
                }
                _ => blocks.push(Block::Paragraph(text.to_string())),
            }
            open = true;
        }
    }
    blocks
}

/// A line of the document as Pango markup: bold between `**`, italic between
/// `*`, code between backticks, and links.
fn markup(text: &str) -> String {
    let mut out = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix('`')
            && let Some((code, after)) = after.split_once('`')
        {
            out.push_str(&format!("<tt>{}</tt>", glib::markup_escape_text(code)));
            rest = after;
        } else if let Some(after) = rest.strip_prefix('*').filter(|_| italic) {
            // First: what opened last closes first.
            out.push_str("</i>");
            italic = false;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            out.push_str(if bold { "</b>" } else { "<b>" });
            bold = !bold;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('*')
            && after.contains('*')
        {
            out.push_str("<i>");
            italic = true;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('[')
            && let Some((said, after)) = after.split_once("](")
            && let Some((target, after)) = after.split_once(')')
        {
            out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                glib::markup_escape_text(target),
                markup(said)
            ));
            rest = after;
        } else {
            out.push_str(&glib::markup_escape_text(c.encode_utf8(&mut [0; 4])));
            rest = &rest[c.len_utf8()..];
        }
    }
    if bold {
        out.push_str("</b>");
    }
    out
}

/// The name a link gives to a heading: in small letters, its spaces as
/// hyphens, without its punctuation.
fn anchor(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

type Anchors = Rc<RefCell<HashMap<String, gtk::Label>>>;

/// The pages of the window, by the name of their file: links give it.
const PAGES: [&str; 3] = [MANUAL, LUA, AI];
const MANUAL: &str = "rangee.md";
const LUA: &str = "lua-reference.md";
const AI: &str = "ai.md";

/// The page a link leads to, and the heading there, if it is one of
/// [`PAGES`].
fn page_of(target: &str) -> Option<(&'static str, &str)> {
    let (file, heading) = target.split_once('#').unwrap_or((target, ""));
    let page = PAGES.iter().find(|page| **page == file)?;
    Some((page, heading))
}

/// A text of the document. A link to one of its headings scrolls to it, one
/// to another page shows it; any other is opened as usual.
fn text(markup: &str, anchors: &Anchors, scroller: &gtk::ScrolledWindow) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_markup(markup);
    label.set_xalign(0.0);
    label.set_wrap(true);
    let (anchors, scroller) = (anchors.clone(), scroller.downgrade());
    label.connect_activate_link(move |label, target| {
        if page_of(target).is_some() {
            // The page of this very text goes away: not while it is clicked.
            let (label, target) = (label.clone(), target.to_variant());
            glib::idle_add_local_once(move || {
                if let Err(error) = label.activate_action("manual.page", Some(&target)) {
                    eprintln!("the page is not shown: {error}");
                }
            });
            return glib::Propagation::Stop;
        }
        let Some(name) = target.strip_prefix('#') else {
            return glib::Propagation::Proceed;
        };
        if let Some(scroller) = scroller.upgrade()
            && let Some(heading) = anchors.borrow().get(name)
        {
            scroll_to(&scroller, heading, 0.0);
        }
        glib::Propagation::Stop
    });
    label
}

/// The same as [`scroll_to`], as soon as the page has its size.
fn scroll_once_laid_out(scroller: &gtk::ScrolledWindow, text: &gtk::Label, before: f64) {
    let ready = |scroller: &gtk::ScrolledWindow, text: &gtk::Label| {
        text.height() > 0 && scroller.vadjustment().upper() > 1.0
    };
    if ready(scroller, text) {
        return scroll_to(scroller, text, before);
    }
    let text = text.clone();
    scroller.add_tick_callback(move |scroller, _| {
        if !ready(scroller, &text) {
            return glib::ControlFlow::Continue;
        }
        scroll_to(scroller, &text, before);
        glib::ControlFlow::Break
    });
}

/// Brings a text of the page to its top, with this much of what is before.
fn scroll_to(scroller: &gtk::ScrolledWindow, text: &gtk::Label, before: f64) {
    // Measured from the start of the page, not from what is in view, which
    // only follows the last scroll when it is drawn again.
    let page = scroller
        .child()
        .and_downcast::<gtk::Viewport>()
        .and_then(|viewport| viewport.child());
    if let Some(page) = page
        && let Some(place) = text.compute_point(&page, &graphene::Point::new(0.0, 0.0))
    {
        scroller
            .vadjustment()
            .set_value(f64::from(place.y()) - before);
    }
}

/// The blocks without the list of contents: the first heading under the
/// title, and the links that follow it. The index stands for it.
fn without_contents(mut blocks: Vec<Block>) -> Vec<Block> {
    let is_heading = |block: &Block| matches!(block, Block::Heading { level, .. } if *level > 1);
    if let Some(start) = blocks.iter().position(is_heading) {
        let end = blocks[start + 1..]
            .iter()
            .position(is_heading)
            .map_or(blocks.len(), |after| start + 1 + after);
        blocks.drain(start..end);
    }
    blocks
}

/// A letter or digit as a search sees it: small, without its accent.
fn plain(letter: char) -> impl Iterator<Item = char> {
    // Most letters need no taking apart, which is slow.
    if letter.is_ascii() {
        let kept = letter.is_ascii_alphanumeric();
        return kept
            .then_some(letter.to_ascii_lowercase())
            .into_iter()
            .collect::<Vec<char>>()
            .into_iter();
    }
    let apart = glib::normalize(letter.to_string(), glib::NormalizeMode::All);
    let kept: Vec<char> = apart
        .chars()
        .filter(|part| part.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    kept.into_iter()
}

/// The words of a search, as [`plain`] letters.
fn wanted(search: &str) -> Vec<Vec<char>> {
    search
        .split(|letter: char| !letter.is_alphanumeric())
        .map(|word| word.chars().flat_map(plain).collect::<Vec<char>>())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Where these words are in a text, in bytes; nothing unless it holds them
/// all. The beginning of a word is enough.
fn found_in(text: &str, words: &[Vec<char>]) -> Vec<(u32, u32)> {
    // Each letter, where it is, and whether a word starts there.
    let mut letters: Vec<(char, usize, usize, bool)> = Vec::new();
    let mut inside = false;
    for (start, letter) in text.char_indices() {
        for part in plain(letter) {
            letters.push((part, start, start + letter.len_utf8(), !inside));
            inside = true;
        }
        inside = letter.is_alphanumeric();
    }
    let mut places = Vec::new();
    for word in words {
        let before = places.len();
        for (at, first) in letters.iter().enumerate() {
            let Some(here) = letters.get(at..at + word.len()).filter(|_| first.3) else {
                continue;
            };
            let goes_on = here.iter().skip(1).all(|letter| !letter.3);
            if goes_on && here.iter().map(|letter| letter.0).eq(word.iter().copied()) {
                places.push((here[0].1 as u32, here[here.len() - 1].2 as u32));
            }
        }
        if places.len() == before {
            return Vec::new();
        }
    }
    places
}

/// A text of the page a search looks in, and the lines of the index that
/// lead to it: that of its section, and that of the part it is in.
struct Part {
    label: gtk::Label,
    lines: Vec<gtk::ListBoxRow>,
}

/// The page as it is laid out.
struct Page {
    index: gtk::ScrolledWindow,
    text: gtk::ScrolledWindow,
    parts: Vec<Part>,
    /// Its headings, by the name links give them.
    anchors: Anchors,
}

/// The search field, and what it found in the page.
struct Finder {
    field: gtk::SearchEntry,
    told: gtk::Label,
    steps: [gtk::Button; 2],
    page: RefCell<Option<Page>>,
    hits: RefCell<Vec<usize>>,
    at: Cell<usize>,
}

/// How much of the page is left in view above a text found, in pixels.
const ABOVE_FOUND: f64 = 60.0;
/// Behind the words found, and behind those of the text it is at.
const FOUND: (u16, u16, u16) = (0xffff, 0xd400, 0x5a00);
const FOUND_HERE: (u16, u16, u16) = (0xffff, 0x8c00, 0x2e00);

impl Finder {
    /// Looks in the page for what is typed, and goes to the first text that
    /// holds it. The index keeps only the lines that lead to one.
    fn search(&self) {
        let words = wanted(&self.field.text());
        {
            let page = self.page.borrow();
            let Some(page) = &*page else {
                return;
            };
            let hits: Vec<usize> = (0..page.parts.len())
                .filter(|at| !found_in(&page.parts[*at].label.text(), &words).is_empty())
                .collect();
            for part in &page.parts {
                part.label.set_attributes(None);
                for line in &part.lines {
                    line.set_visible(words.is_empty());
                }
            }
            for hit in &hits {
                for line in &page.parts[*hit].lines {
                    line.set_visible(true);
                }
            }
            for step in &self.steps {
                step.set_sensitive(hits.len() > 1);
            }
            self.hits.replace(hits);
        }
        self.go_to(0);
    }

    /// Goes to one of the texts found, and marks the words in all of them.
    fn go_to(&self, at: usize) {
        self.at.set(at);
        let words = wanted(&self.field.text());
        let (page, hits) = (self.page.borrow(), self.hits.borrow());
        let Some(page) = &*page else {
            return;
        };
        for (place, hit) in hits.iter().enumerate() {
            let label = &page.parts[*hit].label;
            let (red, green, blue) = if place == at { FOUND_HERE } else { FOUND };
            let marks = pango::AttrList::new();
            for (start, end) in found_in(&label.text(), &words) {
                // Dark on these colours, on a dark theme too.
                for mut mark in [
                    pango::AttrColor::new_background(red, green, blue),
                    pango::AttrColor::new_foreground(0, 0, 0),
                ] {
                    mark.set_start_index(start);
                    mark.set_end_index(end);
                    marks.insert(mark);
                }
            }
            label.set_attributes(Some(&marks));
        }
        self.told.set_text(&match hits.len() {
            0 if words.is_empty() => String::new(),
            0 => tr("Not found"),
            all => format!("{} / {all}", at + 1),
        });
        if let Some(hit) = hits.get(at) {
            scroll_once_laid_out(&page.text, &page.parts[*hit].label, ABOVE_FOUND);
        }
    }

    /// Goes to the text found after this one, or to the one before; the
    /// first follows the last.
    fn step(&self, forward: bool) {
        let all = self.hits.borrow().len();
        if all > 0 {
            let by = if forward { 1 } else { all - 1 };
            self.go_to((self.at.get() + by) % all);
        }
    }
}

/// The window of the documentation: its index on the left, its text on the
/// right. Closed, it is only hidden: it opens again where it was left.
pub struct ManualWindow {
    window: gtk::Window,
    shown: Rc<Shown>,
}

/// What the window shows.
struct Shown {
    body: gtk::Paned,
    finder: Rc<Finder>,
    /// One of [`LANGUAGES`].
    language: RefCell<String>,
    /// Which of [`PAGES`], told by the choice at the top too.
    page: gio::SimpleAction,
    choices: [gtk::ToggleButton; PAGES.len()],
}

impl Shown {
    /// Lays out the page again, in its language.
    fn lay_out(&self) {
        let manual = manual_for(&languages_for(&self.language.borrow()));
        for (button, name) in self.choices.iter().zip(manual.names.lines()) {
            button.set_label(name);
        }
        let page = self.page.state().and_then(|state| state.get::<String>());
        let text = manual.page(page.as_deref().unwrap_or(MANUAL));
        let page = laid_out(manual, text);
        self.body.set_start_child(Some(&page.index));
        self.body.set_end_child(Some(&page.text));
        self.finder.page.replace(Some(page));
        self.finder.search();
    }

    fn is_page(&self, page: &str) -> bool {
        self.page
            .state()
            .is_some_and(|state| state.str() == Some(page))
    }

    /// Shows one of [`PAGES`], at this heading unless it is empty.
    fn turn_to(&self, page: &str, heading: &str) {
        if !self.is_page(page) {
            self.page.set_state(&page.to_variant());
            self.lay_out();
        }
        // A sign alone, as `#` in Lua, has an empty name too.
        if heading.is_empty() {
            return;
        }
        let page = self.finder.page.borrow();
        let Some(page) = &*page else {
            return;
        };
        let Some(label) = page.anchors.borrow().get(&anchor(heading)).cloned() else {
            return;
        };
        scroll_once_laid_out(&page.text, &label, 0.0);
    }
}

/// The choice of the page, at the top of the window. Each button is named in
/// the language of the documentation, which may not be that of rangée.
fn page_choice() -> [gtk::ToggleButton; PAGES.len()] {
    [
        (
            MANUAL,
            tr("When you want to know how to do something in rangée"),
        ),
        (
            LUA,
            tr("When you write a script: every word it can use, with an example"),
        ),
        (
            AI,
            tr("When you want to install Ollama and its models, or let an AI assistant in"),
        ),
    ]
    .map(|(page, tooltip)| {
        let button = gtk::ToggleButton::new();
        button.set_tooltip_text(Some(&tooltip));
        button.set_action_name(Some("manual.page"));
        button.set_action_target_value(Some(&page.to_variant()));
        button
    })
}

impl ManualWindow {
    /// `language` is one of [`LANGUAGES`].
    pub fn new(
        parent: &impl IsA<gtk::Window>,
        sender: &async_channel::Sender<Message>,
        language: &str,
    ) -> ManualWindow {
        let names = language_names();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let languages = gtk::DropDown::from_strings(&names);
        let chosen = LANGUAGES.iter().position(|known| *known == language);
        languages.set_selected(chosen.unwrap_or(0) as u32);
        let sender = sender.clone();
        languages.connect_selected_notify(move |languages| {
            post(&sender, Message::ManualLanguageChosen(languages.selected()));
        });
        let header = gtk::HeaderBar::new();
        let choice = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        choice.set_tooltip_text(Some(&tr(
            "For when you would rather read the documentation in another language. Automatic: that of rangée",
        )));
        choice.append(&gtk::Image::from_icon_name("rangee-language-symbolic"));
        choice.append(&languages);
        header.pack_end(&choice);

        let field = gtk::SearchEntry::new();
        field.set_placeholder_text(Some(&tr("Search the documentation")));
        field.set_tooltip_text(Some(&tr(
            "Finds the texts that hold all these words (Ctrl+F). Enter goes to the next one, Shift+Enter to the one before",
        )));
        field.set_width_request(INDEX_WIDTH - 20);
        let steps = [
            ("go-up-symbolic", tr("The one before (Shift+Enter)"), false),
            ("go-down-symbolic", tr("The next one (Enter)"), true),
        ];
        let told = gtk::Label::new(None);
        told.add_css_class("dim-label");
        let finder = Rc::new(Finder {
            field: field.clone(),
            told: told.clone(),
            steps: steps.clone().map(|(icon, tooltip, _)| {
                let button = gtk::Button::from_icon_name(icon);
                button.set_tooltip_text(Some(&tooltip));
                button.set_sensitive(false);
                button
            }),
            page: RefCell::default(),
            hits: RefCell::default(),
            at: Cell::default(),
        });
        header.pack_start(&field);
        for (button, (_, _, forward)) in finder.steps.iter().zip(steps) {
            header.pack_start(button);
            let finder = Rc::downgrade(&finder);
            button.connect_clicked(move |_| {
                if let Some(finder) = finder.upgrade() {
                    finder.step(forward);
                }
            });
        }
        header.pack_start(&told);
        let choices = page_choice();
        let choice = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        choice.add_css_class("linked");
        for button in &choices {
            choice.append(button);
        }
        header.set_title_widget(Some(&choice));
        let searched = Rc::downgrade(&finder);
        field.connect_search_changed(move |_| {
            if let Some(finder) = searched.upgrade() {
                finder.search();
            }
        });
        // Enter alone is the field's own; with Shift it is caught before.
        let next = Rc::downgrade(&finder);
        field.connect_activate(move |_| {
            if let Some(finder) = next.upgrade() {
                finder.step(true);
            }
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let before = Rc::downgrade(&finder);
        keys.connect_key_pressed(move |_, key, _, held| {
            let back = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter)
                && held.contains(gdk::ModifierType::SHIFT_MASK);
            match before.upgrade().filter(|_| back) {
                Some(finder) => {
                    finder.step(false);
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        field.add_controller(keys);

        let body = gtk::Paned::new(gtk::Orientation::Horizontal);
        body.set_position(INDEX_WIDTH);
        body.set_shrink_start_child(false);
        body.set_shrink_end_child(false);
        body.set_resize_start_child(false);
        // A window that belongs to another stays above it: the only way
        // there is under Wayland to keep one on top.
        let window = gtk::Window::builder()
            .transient_for(parent)
            .destroy_with_parent(true)
            .hide_on_close(true)
            .title(tr("Documentation"))
            .default_width(1200)
            .default_height(760)
            .titlebar(&header)
            .child(&body)
            .build();
        close_on_escape(&window);
        // Escape empties the field first, then closes the window.
        let closed = window.downgrade();
        field.connect_stop_search(move |field| {
            if !field.text().is_empty() {
                field.set_text("");
            } else if let Some(window) = closed.upgrade() {
                window.close();
            }
        });
        let shortcuts = gtk::ShortcutController::new();
        let focused = field.downgrade();
        shortcuts.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>f"),
            Some(gtk::CallbackAction::new(move |_, _| {
                if let Some(field) = focused.upgrade() {
                    field.grab_focus();
                }
                glib::Propagation::Stop
            })),
        ));
        window.add_controller(shortcuts);
        let page = gio::SimpleAction::new_stateful(
            "page",
            Some(glib::VariantTy::STRING),
            &MANUAL.to_variant(),
        );
        let shown = Rc::new(Shown {
            body,
            finder,
            language: RefCell::new(language.to_string()),
            page: page.clone(),
            choices,
        });
        let turned = Rc::downgrade(&shown);
        page.connect_activate(move |_, target| {
            if let Some(shown) = turned.upgrade()
                && let Some((page, heading)) = target.and_then(|to| to.str()).and_then(page_of)
            {
                shown.turn_to(page, heading);
            }
        });
        let actions = gio::SimpleActionGroup::new();
        actions.add_action(&page);
        window.insert_action_group("manual", Some(&actions));
        shown.lay_out();
        ManualWindow { window, shown }
    }

    pub fn present(&self) {
        self.window.present();
    }

    /// Goes to the part of the documentation under this heading, one of those
    /// of [`sections`], as soon as the page has its size.
    pub fn go_to(&self, heading: &str) {
        let manual = manual_for(&languages_for(&self.shown.language.borrow()));
        let is_there = sections_of(manual.ai)
            .iter()
            .any(|section| section.heading == heading);
        let page = if is_there { AI } else { MANUAL };
        self.shown.turn_to(page, heading);
    }

    /// Shows the documentation in one of [`LANGUAGES`].
    pub fn show(&self, language: &str) {
        self.shown.language.replace(language.to_string());
        self.shown.lay_out();
    }
}

/// A picture in the colours of the theme. Its dark ones are in a rule for the
/// dark pages of web browsers, which means nothing here: on a dark theme they
/// are taken out of it, to hold always.
fn coloured(svg: &'static [u8], dark: bool) -> glib::Bytes {
    match std::str::from_utf8(svg) {
        Ok(text) if dark => {
            let text = text
                .replace("@media (prefers-color-scheme: dark) {\n", "")
                .replace("\n}\n  </style>", "\n  </style>");
            glib::Bytes::from_owned(text.into_bytes())
        }
        _ => glib::Bytes::from_static(svg),
    }
}

/// Lua in the colours of the script editor, for the theme in use.
fn lua_markup(code: &str) -> String {
    let buffer = sourceview5::Buffer::new(None);
    let lua = sourceview5::LanguageManager::default().language("lua");
    buffer.set_language(lua.as_ref());
    let scheme = match adw::StyleManager::default().is_dark() {
        true => "Adwaita-dark",
        false => "Adwaita",
    };
    let schemes = sourceview5::StyleSchemeManager::default();
    buffer.set_style_scheme(schemes.scheme(scheme).as_ref());
    buffer.set_text(code);
    let (mut from, end) = buffer.bounds();
    buffer.ensure_highlight(&from, &end);
    let mut markup = String::new();
    while from < end {
        let mut to = from;
        to.forward_to_tag_toggle(None::<&gtk::TextTag>);
        let words = glib::markup_escape_text(&buffer.text(&from, &to, false)).to_string();
        // The last of them is drawn over the others.
        let mut tags = from.tags().into_iter().rev();
        let colour = tags.find(|tag| tag.is_foreground_set());
        match colour.and_then(|tag| tag.foreground_rgba()) {
            Some(colour) => {
                let [red, green, blue] = [colour.red(), colour.green(), colour.blue()]
                    .map(|part| (part * 255.0).round() as u8);
                markup.push_str(&format!(
                    "<span foreground=\"#{red:02x}{green:02x}{blue:02x}\">{words}</span>"
                ));
            }
            None => markup.push_str(&words),
        }
        from = to;
    }
    markup
}

/// The headings of a document, each leading to its place in the text, and
/// that text.
fn laid_out(manual: &'static Manual, document: &str) -> Page {
    let index = gtk::ListBox::new();
    index.set_selection_mode(gtk::SelectionMode::None);
    index.add_css_class("navigation-sidebar");
    let mut headings: Vec<gtk::Label> = Vec::new();
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
    column.set_margin_top(18);
    column.set_margin_bottom(18);
    column.set_margin_start(18);
    column.set_margin_end(18);
    let anchors: Anchors = Rc::default();
    let mut parts: Vec<Part> = Vec::new();
    // The lines of the index for the part and the section being laid out.
    let mut lines: Vec<gtk::ListBoxRow> = Vec::new();
    for block in without_contents(parse(document)) {
        match block {
            Block::Heading { level, text: title } => {
                let label = text(&markup(&title), &anchors, &scroller);
                label.add_css_class(match level {
                    1 => "title-1",
                    2 => "title-2",
                    _ => "title-4",
                });
                if level > 1 {
                    label.set_margin_top(12);
                }
                anchors.borrow_mut().insert(anchor(&title), label.clone());
                let line = gtk::Label::new(None);
                line.set_markup(&markup(&title));
                line.set_xalign(0.0);
                line.set_wrap(true);
                if level > 2 {
                    line.set_margin_start(16);
                    line.add_css_class("dim-label");
                }
                let row = gtk::ListBoxRow::new();
                row.set_child(Some(&line));
                index.append(&row);
                lines.truncate(level.saturating_sub(2));
                lines.push(row);
                parts.push(Part {
                    label: label.clone(),
                    lines: lines.clone(),
                });
                headings.push(label.clone());
                column.append(&label);
            }
            Block::Paragraph(said) => {
                let label = text(&markup(&said), &anchors, &scroller);
                column.append(&label);
                parts.push(Part {
                    label,
                    lines: lines.clone(),
                });
            }
            Block::Item {
                mark,
                depth,
                text: said,
            } => {
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                line.set_margin_start(12 + 20 * depth as i32);
                let mark = gtk::Label::new(Some(&mark));
                mark.set_valign(gtk::Align::Start);
                line.append(&mark);
                let said = text(&markup(&said), &anchors, &scroller);
                said.set_hexpand(true);
                line.append(&said);
                column.append(&line);
                parts.push(Part {
                    label: said,
                    lines: lines.clone(),
                });
            }
            Block::Code { text: code, lua } => {
                let label = gtk::Label::new(Some(&code));
                if lua {
                    label.set_markup(&lua_markup(&code));
                }
                label.set_xalign(0.0);
                label.set_selectable(true);
                label.add_css_class("monospace");
                label.set_margin_start(12);
                // Its lines are not cut: a long one would widen all the text.
                let aside = gtk::ScrolledWindow::new();
                aside.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
                aside.set_child(Some(&label));
                column.append(&aside);
                parts.push(Part {
                    label,
                    lines: lines.clone(),
                });
            }
            Block::Picture { said, file } => {
                let drawn = manual
                    .pictures
                    .iter()
                    .find(|(name, _)| *name == file)
                    .ok_or_else(|| format!("{file}: no such picture"))
                    .and_then(|(_, bytes)| {
                        let dark = adw::StyleManager::default().is_dark();
                        gdk::Texture::from_bytes(&coloured(bytes, dark))
                            .map_err(|error| format!("{file}: {error}"))
                    });
                match drawn {
                    Ok(texture) => {
                        let picture = gtk::Picture::for_paintable(&texture);
                        picture.set_halign(gtk::Align::Center);
                        picture.set_content_fit(gtk::ContentFit::ScaleDown);
                        picture.set_alternative_text(Some(&said));
                        column.append(&picture);
                    }
                    Err(error) => {
                        let label = gtk::Label::new(Some(&error));
                        label.set_xalign(0.0);
                        label.add_css_class("error");
                        column.append(&label);
                    }
                }
            }
        }
    }
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(WIDTH);
    clamp.set_child(Some(&column));
    // The least height of a picture that may shrink is nothing: as tall as
    // they want to be, they only follow the width.
    let viewport = gtk::Viewport::builder()
        .vscroll_policy(gtk::ScrollablePolicy::Natural)
        .child(&clamp)
        .build();
    scroller.set_child(Some(&viewport));
    let text = scroller.downgrade();
    index.connect_row_activated(move |_, row| {
        if let (Some(text), Some(heading)) = (text.upgrade(), headings.get(row.index() as usize)) {
            scroll_to(&text, heading, 0.0);
        }
    });
    let beside = gtk::ScrolledWindow::new();
    beside.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    beside.set_child(Some(&index));
    Page {
        index: beside,
        text: scroller,
        parts,
        anchors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_tree::{self, Entry, Word};

    #[test]
    fn every_page_has_a_name_in_every_language() {
        for (language, manual) in &MANUALS {
            let names: Vec<&str> = manual.names.lines().collect();
            assert_eq!(names.len(), PAGES.len(), "{language}");
            // The Lua reference opens with its name: the order is that of the
            // pages.
            let titled = manual.lua.lines().next();
            assert_eq!(titled, Some(format!("# {}", names[1]).as_str()));
            let of_ai = manual.ai.lines().next().unwrap_or_default();
            assert!(of_ai.starts_with(&format!("# {}", names[2])), "{language}");
        }
    }

    #[test]
    fn a_document_is_read_block_by_block() {
        let read = parse(
            "# Title\n\nOne line\nand its end.\n\n- first\n  goes on\n- second\n  - inner\n\n1. step\n\n![Said](a.svg)\n\n```\ncd \"x\"\n  two\n```\n",
        );
        let item = |mark: &str, depth, text: &str| Block::Item {
            mark: mark.to_string(),
            depth,
            text: text.to_string(),
        };
        assert_eq!(
            read,
            [
                Block::Heading {
                    level: 1,
                    text: "Title".to_string()
                },
                Block::Paragraph("One line and its end.".to_string()),
                item("•", 0, "first goes on"),
                item("•", 0, "second"),
                item("•", 1, "inner"),
                item("1.", 0, "step"),
                Block::Picture {
                    said: "Said".to_string(),
                    file: "a.svg".to_string()
                },
                Block::Code {
                    text: "cd \"x\"\n  two".to_string(),
                    lua: false,
                },
            ]
        );
    }

    #[test]
    fn bold_code_and_links_become_markup() {
        assert_eq!(
            markup("**Erase** keeps `a*b` & see [People](#people)."),
            "<b>Erase</b> keeps <tt>a*b</tt> &amp; see <a href=\"#people\">People</a>."
        );
    }

    #[test]
    fn italic_goes_with_bold_and_links() {
        assert_eq!(markup("*one*'s two"), "<i>one</i>&apos;s two");
        assert_eq!(
            markup("***one* two** and **three *four***"),
            "<b><i>one</i> two</b> and <b>three <i>four</i></b>"
        );
        assert_eq!(
            markup("[What *one* is](#what-one-is)"),
            "<a href=\"#what-one-is\">What <i>one</i> is</a>"
        );
        assert_eq!(markup("2 * 3"), "2 * 3");
    }

    #[test]
    fn a_search_finds_the_texts_that_hold_all_its_words() {
        let found = |text: &str, search: &str| -> Vec<String> {
            found_in(text, &wanted(search))
                .into_iter()
                .map(|(start, end)| text[start as usize..end as usize].to_string())
                .collect()
        };
        // Without accents or capitals, and by the beginning of a word.
        assert_eq!(found("Le résumé, RÉSUMÉS", "resume"), ["résumé", "RÉSUMÉ"]);
        assert_eq!(found("A backup of backups", "Backup"), ["backup", "backup"]);
        assert_eq!(found("one two", "TWO one"), ["two", "one"]);
        assert!(found("one two", "one three").is_empty());
        assert!(found("unlikely", "like").is_empty());
        assert!(found("table", "a b").is_empty());
        assert!(found("anything", " - ").is_empty());
        // Every document is found by its own title.
        for (language, manual) in &MANUALS {
            let title = manual.text.lines().next().unwrap_or_default();
            assert!(!found(manual.text, title).is_empty(), "{language}");
        }
    }

    #[test]
    fn the_parts_of_a_document_are_told_by_their_headings() {
        let parts = sections_of(
            "# Title\n\n## Contents\n\n- one\n\n## One\n\nText.\n\n```\n## not one\n```\n\n### Under\n\nMore.\n\n## Empty\n\n### Last\nEnd.\n",
        );
        let titles: Vec<&str> = parts.iter().map(|part| part.title.as_str()).collect();
        assert_eq!(titles, ["One", "One › Under", "Empty › Last"]);
        assert_eq!(parts[1].heading, "Under");
        assert!(parts[0].text.contains("## not one"));
        // Each leads to a heading of the page.
        for (language, manual) in &MANUALS {
            let headings: Vec<String> = parse(manual.text)
                .into_iter()
                .filter_map(|block| match block {
                    Block::Heading { text, .. } => Some(anchor(&text)),
                    _ => None,
                })
                .collect();
            let parts = sections_of(manual.text);
            assert!(parts.len() > 60, "{language}");
            for part in parts {
                assert!(headings.contains(&anchor(&part.heading)), "{language}");
            }
            // A heading tells which page it is on.
            let of_ai = sections_of(manual.ai);
            assert!(of_ai.len() > 10, "{language}");
            for part in of_ai {
                assert!(!headings.contains(&anchor(&part.heading)), "{language}");
            }
        }
    }

    #[test]
    fn a_link_leads_to_a_page_of_the_window_or_out() {
        assert_eq!(page_of("lua-reference.md"), Some(("lua-reference.md", "")));
        assert_eq!(page_of("rangee.md#scripts"), Some(("rangee.md", "scripts")));
        assert_eq!(page_of("ai.md#ollama"), Some(("ai.md", "ollama")));
        assert_eq!(page_of("#scripts"), None);
        assert_eq!(page_of("https://example.org/rangee.md"), None);
    }

    #[test]
    fn the_lua_reference_holds_all_that_the_editor_explains() {
        fn words_of(entries: Vec<Entry>, words: &mut Vec<Word>) {
            for entry in entries {
                match entry {
                    Entry::Group { under, .. } => words_of(under, words),
                    Entry::Word(word) => words.push(word),
                }
            }
        }
        let mut words = Vec::new();
        words_of(script_tree::tree(), &mut words);
        for (language, manual) in &MANUALS {
            let said = |word: &Word| {
                let told = format!("{}.\n\n", word.about);
                let start = format!("### `{}`\n\n", word.name);
                let end = format!("```lua\n{}\n```\n", word.example);
                let (_, after) = manual.lua.split_once(&start)?;
                let (about, _) = after.split_once(&end)?;
                (!about.contains("```") && (*language != "en" || about == told)).then_some(())
            };
            for word in &words {
                assert!(
                    said(word).is_some(),
                    "{language}: {} is not as the editor tells it: run docs/write-lua-reference.py",
                    word.name
                );
            }
            assert_eq!(manual.lua.matches("\n### ").count(), words.len());
        }
    }

    #[test]
    fn a_heading_is_named_as_links_name_it() {
        assert_eq!(
            anchor("Tasks, and quitting while they run"),
            "tasks-and-quitting-while-they-run"
        );
        assert_eq!(anchor("What *rangée* is for"), "what-rangée-is-for");
    }

    #[test]
    fn the_index_stands_for_the_contents_of_each_document() {
        for (language, manual) in &MANUALS {
            let all = parse(manual.text);
            let sections = |blocks: &[Block]| -> Vec<String> {
                blocks
                    .iter()
                    .filter_map(|block| match block {
                        Block::Heading { level: 2, text } => Some(anchor(text)),
                        _ => None,
                    })
                    .collect()
            };
            let before = sections(&all);
            let shown = without_contents(all);
            // Only the heading of the contents is gone, and its links.
            assert_eq!(sections(&shown), before[1..], "{language}");
            let left = shown.iter().any(|block| {
                matches!(block, Block::Item { text, .. }
                    if text.starts_with('[') && text.ends_with(&format!("(#{})", before[1])))
            });
            assert!(!left, "{language} still lists its contents");
        }
    }

    #[test]
    fn every_link_and_picture_of_each_document_leads_somewhere() {
        for (language, manual) in &MANUALS {
            let texts = PAGES.map(|page| parse(manual.page(page)));
            let headings = |page: usize| -> Vec<String> {
                let named = texts[page].iter().filter_map(|block| match block {
                    Block::Heading { text, .. } => Some(anchor(text)),
                    _ => None,
                });
                named.collect()
            };
            let headings = [0, 1, 2].map(headings);
            let (mut links, mut between, mut pictures) = (0, 0, Vec::new());
            for (at, block) in texts
                .iter()
                .enumerate()
                .flat_map(|(at, blocks)| blocks.iter().map(move |block| (at, block)))
            {
                match block {
                    Block::Picture { file, .. } => {
                        assert!(
                            manual.pictures.iter().any(|(name, _)| name == file),
                            "{language}: {file}"
                        );
                        pictures.push((at, file.as_str()));
                    }
                    Block::Paragraph(text) | Block::Item { text, .. } => {
                        for target in markup(text).split("<a href=\"").skip(1) {
                            let target = target.split('"').next().unwrap_or_default();
                            let (page, name) = match (target.strip_prefix('#'), page_of(target)) {
                                (Some(name), _) => (at, name),
                                (None, Some((page, name))) => {
                                    between += 1;
                                    let at = PAGES.iter().position(|known| *known == page);
                                    (at.unwrap(), name)
                                }
                                (None, None) => {
                                    assert!(target.starts_with("https://"), "{language}: {target}");
                                    continue;
                                }
                            };
                            assert!(
                                name.is_empty() || headings[page].iter().any(|there| there == name),
                                "{language}: {target}"
                            );
                            links += 1;
                        }
                    }
                    Block::Heading { .. } | Block::Code { .. } => {}
                }
            }
            assert!(between >= 2, "{language}: the pages lead to each other");
            assert!(links > 20, "{language}: only {links} links to headings");
            // The mascot opens every page; the others are shown once.
            let (mascot, _) = manual.pictures[0];
            let mut expected: Vec<&str> = vec![mascot; PAGES.len() - 1];
            expected.extend(manual.pictures.iter().map(|(name, _)| *name));
            for page in 0..PAGES.len() {
                let first = pictures.iter().find(|(at, _)| *at == page);
                assert_eq!(first, Some(&(page, mascot)), "{language}");
            }
            let mut shown: Vec<&str> = pictures.iter().map(|(_, file)| *file).collect();
            shown.sort_unstable();
            expected.sort_unstable();
            assert_eq!(shown, expected, "{language}");
        }
    }

    #[test]
    fn the_pictures_have_colours_of_their_own_on_a_dark_theme() {
        for (language, manual) in &MANUALS {
            for (name, svg) in manual.pictures {
                assert_eq!(&*coloured(svg, false), svg);
                let dark = coloured(svg, true);
                let dark = std::str::from_utf8(&dark).unwrap();
                let style = dark.split("</style>").next().unwrap();
                assert!(!style.contains("@media"), "{language}: {name}");
                assert!(style.contains("[fill=\"#1f2328\"] { fill: "));
                assert_eq!(style.matches('{').count(), style.matches('}').count());
            }
        }
    }

    #[test]
    fn the_document_is_the_one_of_the_first_language_it_is_written_in() {
        let asked = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
            manual_for(&names).text.lines().nth(2).unwrap_or_default()
        };
        let line_of = |language: &str| {
            let (_, manual) = MANUALS
                .iter()
                .find(|(written, _)| *written == language)
                .expect("the language has a document");
            manual.text.lines().nth(2).unwrap_or_default()
        };
        assert_eq!(asked(&["fr_FR.UTF-8", "fr", "C"]), line_of("fr"));
        assert_eq!(asked(&["pt_BR", "nl", "en"]), line_of("nl"));
        assert_eq!(asked(&["pt_BR", "C"]), line_of("en"));
        assert_ne!(line_of("fr"), line_of("en"));
    }
}
