//! The documentation of the application, in a window of its own. It is the
//! Markdown document of the `docs` folder, compiled into the program with
//! its pictures, and read here: only the forms that document uses are
//! understood (headings, paragraphs, lists, code, bold, links, pictures).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gettextrs::gettext as tr;
use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use crate::message::{Message, post};
use crate::settings::LANGUAGES;
use crate::window::{close_on_escape, language_names};

/// A document and its pictures, by the name it gives them.
struct Manual {
    text: &'static str,
    pictures: [(&'static str, &'static [u8]); 6],
}

macro_rules! manual {
    ($language:literal) => {
        Manual {
            text: include_str!(concat!("../../docs/", $language, "/rangee.md")),
            pictures: [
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
                    "overview.svg",
                    include_bytes!(concat!("../../docs/", $language, "/overview.svg")),
                ),
            ],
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
    Code(String),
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
    let mut code: Option<String> = None;
    // Whether the next line of text goes on with the block before it.
    let mut open = false;
    for line in document.lines() {
        if let Some(lines) = &mut code {
            if line.trim_start().starts_with("```") {
                blocks.push(Block::Code(code.take().unwrap_or_default()));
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
            code = Some(String::new());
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

/// A line of the document as Pango markup: bold between `**`, code between
/// backticks, and links.
fn markup(text: &str) -> String {
    let mut out = String::new();
    let mut bold = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix('`')
            && let Some((code, after)) = after.split_once('`')
        {
            out.push_str(&format!("<tt>{}</tt>", glib::markup_escape_text(code)));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            out.push_str(if bold { "</b>" } else { "<b>" });
            bold = !bold;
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

/// A text of the document. A link to one of its headings scrolls to it;
/// any other is opened as usual.
fn text(markup: &str, anchors: &Anchors, scroller: &gtk::ScrolledWindow) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_markup(markup);
    label.set_xalign(0.0);
    label.set_wrap(true);
    let (anchors, scroller) = (anchors.clone(), scroller.downgrade());
    label.connect_activate_link(move |_, target| {
        let Some(name) = target.strip_prefix('#') else {
            return glib::Propagation::Proceed;
        };
        if let Some(scroller) = scroller.upgrade()
            && let Some(heading) = anchors.borrow().get(name)
        {
            scroll_to(&scroller, heading);
        }
        glib::Propagation::Stop
    });
    label
}

/// Brings a heading to the top of the text.
fn scroll_to(scroller: &gtk::ScrolledWindow, heading: &gtk::Label) {
    if let Some(content) = scroller.child()
        && let Some(place) = heading.compute_point(&content, &graphene::Point::new(0.0, 0.0))
    {
        let scroll = scroller.vadjustment();
        scroll.set_value(scroll.value() + f64::from(place.y()));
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

/// The window of the documentation: its index on the left, its text on the
/// right. Closed, it is only hidden: it opens again where it was left.
pub struct ManualWindow {
    window: gtk::Window,
    body: gtk::Paned,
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
            "The language of the documentation. Automatic: that of rangée",
        )));
        choice.append(&gtk::Image::from_icon_name("rangee-language-symbolic"));
        choice.append(&languages);
        header.pack_end(&choice);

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
        let manual = ManualWindow { window, body };
        manual.show(language);
        manual
    }

    pub fn present(&self) {
        self.window.present();
    }

    /// Shows the documentation in one of [`LANGUAGES`].
    pub fn show(&self, language: &str) {
        let languages: Vec<String> = if language == LANGUAGES[0] {
            // Those the interface was asked in, the choice of the settings
            // first.
            glib::language_names()
                .iter()
                .map(|name| name.to_string())
                .collect()
        } else {
            vec![language.to_string()]
        };
        let (index, text) = index_and_text(manual_for(&languages));
        self.body.set_start_child(Some(&index));
        self.body.set_end_child(Some(&text));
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

/// The headings of a document, each leading to its place in the text, and
/// that text.
fn index_and_text(manual: &'static Manual) -> (gtk::ScrolledWindow, gtk::ScrolledWindow) {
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
    for block in without_contents(parse(manual.text)) {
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
                index.append(&line);
                headings.push(label.clone());
                column.append(&label);
            }
            Block::Paragraph(said) => column.append(&text(&markup(&said), &anchors, &scroller)),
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
            }
            Block::Code(lines) => {
                let label = gtk::Label::new(Some(&lines));
                label.set_xalign(0.0);
                label.set_selectable(true);
                label.add_css_class("monospace");
                label.set_margin_start(12);
                // Its lines are not cut: a long one would widen all the text.
                let aside = gtk::ScrolledWindow::new();
                aside.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
                aside.set_child(Some(&label));
                column.append(&aside);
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
            scroll_to(&text, heading);
        }
    });
    let beside = gtk::ScrolledWindow::new();
    beside.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    beside.set_child(Some(&index));
    (beside, scroller)
}

#[cfg(test)]
mod tests {
    use super::*;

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
                Block::Code("cd \"x\"\n  two".to_string()),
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
    fn a_heading_is_named_as_links_name_it() {
        assert_eq!(
            anchor("Tasks, and quitting while they run"),
            "tasks-and-quitting-while-they-run"
        );
        assert_eq!(anchor("What rangée is for"), "what-rangée-is-for");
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
            let blocks = parse(manual.text);
            let headings: Vec<String> = blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Heading { text, .. } => Some(anchor(text)),
                    _ => None,
                })
                .collect();
            let (mut links, mut pictures) = (0, 0);
            for block in &blocks {
                match block {
                    Block::Picture { file, .. } => {
                        assert!(
                            manual.pictures.iter().any(|(name, _)| name == file),
                            "{language}: {file}"
                        );
                        pictures += 1;
                    }
                    Block::Paragraph(text) | Block::Item { text, .. } => {
                        for target in markup(text).split("<a href=\"#").skip(1) {
                            let name = target.split('"').next().unwrap_or_default();
                            assert!(
                                headings.iter().any(|heading| heading == name),
                                "{language}: {name}"
                            );
                            links += 1;
                        }
                    }
                    Block::Heading { .. } | Block::Code(_) => {}
                }
            }
            assert!(links > 20, "{language}: only {links} links to headings");
            assert_eq!(pictures, manual.pictures.len(), "{language}");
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
