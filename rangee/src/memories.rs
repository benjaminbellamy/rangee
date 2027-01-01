//! The memories of the home page: a row of cards, each a photo with a title,
//! that open old photos as a page. Which were shown and when is kept on
//! this computer.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use async_channel::Sender;
use chrono::{Datelike, Local, Months, NaiveDate};
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use rangee_core::describe::Describer;
use rangee_core::library_db::Library;
use rangee_core::memories::{
    Alike, Eye, Kind, Memory, Photo, Refused, Subject, memories_of, memories_of_the_day, memory_of,
    photos_to_remember,
};
use rangee_core::thumbs::{ThumbStore, make_thumbnail};
use serde_json::{Value, json};

use crate::message::{Message, post};
use crate::place::Place;

/// How many cards the row holds at most, and the fewest it is divided for:
/// a card alone would show a thin slice of its photo.
const MOST: usize = 4;
const LEAST_COLUMNS: i32 = 3;
const WIDTH: i32 = 280;
const HEIGHT: i32 = 200;
const GAP: i32 = 20;
/// The fewest captions that tell a model enough.
const LEAST_SAID: usize = 3;
/// What was shown longer ago says nothing any more.
const REMEMBERED: Months = Months::new(12);

pub const STYLE: &str = "
button.memory { padding: 0; border-radius: 12px; background-color: alpha(currentColor, 0.06); }
button.memory-more { margin: 8px; min-width: 28px; min-height: 28px; padding: 0; color: white; background-color: rgba(0, 0, 0, 0.45); }
button.memory-more:hover, menubutton > button.memory-more:checked { background-color: rgba(0, 0, 0, 0.7); }
.memory-words { padding: 36px 14px 12px 14px; color: white; background-image: linear-gradient(to top, rgba(0, 0, 0, 0.75), rgba(0, 0, 0, 0)); }
button.memory:hover .memory-words { background-image: linear-gradient(to top, rgba(0, 0, 0, 0.9), rgba(0, 0, 0, 0.1)); }
";

/// A line that a model wrote about a memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub text: String,
    pub model: String,
    /// The code of the language it is in.
    pub language: String,
}

/// What a model is told of a memory to write its line.
#[derive(Debug, Clone, PartialEq)]
pub struct ToWrite {
    pub subject: Subject,
    pub title: String,
    pub when: String,
    /// The captions of its photos.
    pub said: Vec<String>,
}

/// A memory as the home page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Remembered {
    pub memory: Memory,
    /// The small picture of its cover, as a JPEG, when it has one.
    pub picture: Option<glib::Bytes>,
    /// What a model wrote about it, when the user wants that.
    pub written: Option<Written>,
    /// What a model needs to do so, when it did not yet.
    pub to_write: Option<ToWrite>,
}

/// The memories of a drive on a day.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Today {
    pub cards: Vec<Remembered>,
    /// What the user does not want to see again.
    pub hidden: Vec<Subject>,
    /// These were picked just now, for the first time that day.
    pub new: bool,
}

/// How the memories are picked, as the settings say.
#[derive(Debug, Clone)]
pub struct Choices {
    /// The language of the place names.
    pub language: String,
    /// How little two photos that look alike differ.
    pub difference: u32,
    /// The kinds not to show.
    pub refused: Vec<Kind>,
    /// Whether a model writes the small lines.
    pub written: bool,
}

/// Held while the file is read, then written: two threads could else each
/// undo what the other wrote.
static FILE: Mutex<()> = Mutex::new(());

/// Where what was shown is kept.
fn path() -> PathBuf {
    glib::user_data_dir().join("rangee").join("memories")
}

/// What was shown of one library.
#[derive(Debug, Default, PartialEq)]
struct Shown {
    /// The last day some were, and those, in the order of the row.
    day: Option<NaiveDate>,
    row: Vec<Subject>,
    /// When each was last.
    when: HashMap<Subject, NaiveDate>,
    /// Never to be shown again.
    hidden: Vec<Subject>,
    /// The lines of those of the row.
    written: HashMap<Subject, Written>,
}

fn lines(subjects: &[Subject]) -> Vec<String> {
    subjects.iter().map(Subject::to_line).collect()
}

impl Shown {
    fn to_value(&self) -> Value {
        let when: BTreeMap<String, String> = self
            .when
            .iter()
            .map(|(subject, day)| (subject.to_line(), day.to_string()))
            .collect();
        let written: BTreeMap<String, Value> = self
            .written
            .iter()
            .map(|(subject, line)| {
                let line = json!({
                    "text": line.text,
                    "model": line.model,
                    "language": line.language,
                });
                (subject.to_line(), line)
            })
            .collect();
        json!({
            "written": written,
            "day": self.day.map(|day| day.to_string()),
            "row": lines(&self.row),
            "when": when,
            "hidden": lines(&self.hidden),
        })
    }

    fn from_value(value: &Value) -> Option<Shown> {
        let day = match value.get("day")? {
            Value::Null => None,
            day => Some(day.as_str()?.parse().ok()?),
        };
        let subjects = |value: &Value| -> Option<Vec<Subject>> {
            let lines = value.as_array()?.iter();
            lines
                .map(|line| Subject::from_line(line.as_str()?))
                .collect()
        };
        let when = value.get("when")?.as_object()?.iter();
        Some(Shown {
            day,
            row: subjects(value.get("row")?)?,
            when: when
                .map(|(line, day)| Some((Subject::from_line(line)?, day.as_str()?.parse().ok()?)))
                .collect::<Option<_>>()?,
            // Absent from a file written before memories could be hidden.
            hidden: value.get("hidden").map_or(Some(Vec::new()), subjects)?,
            // As well, for the lines.
            written: match value.get("written") {
                None => HashMap::new(),
                Some(written) => {
                    let read = |(subject, line): (&String, &Value)| {
                        let words = |key: &str| Some(line.get(key)?.as_str()?.to_string());
                        let line = Written {
                            text: words("text")?,
                            model: words("model")?,
                            language: words("language")?,
                        };
                        Some((Subject::from_line(subject)?, line))
                    };
                    let written = written.as_object()?.iter();
                    written.map(read).collect::<Option<_>>()?
                }
            },
        })
    }

    /// Keeps that these are shown that day.
    fn note(&mut self, memories: &[Memory], today: NaiveDate) {
        self.day = Some(today);
        self.row = memories.iter().map(|one| one.subject.clone()).collect();
        for subject in &self.row {
            self.when.insert(subject.clone(), today);
        }
        self.when.retain(|_, day| *day + REMEMBERED > today);
        let row = &self.row;
        self.written.retain(|subject, _| row.contains(subject));
    }
}

/// What the file holds: what was shown of each library, by its identity.
fn read(path: &Path) -> io::Result<serde_json::Map<String, Value>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(error) => return Err(error),
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(libraries)) => Ok(libraries),
        _ => Err(damaged(path)),
    }
}

fn damaged(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{} is damaged", path.display()),
    )
}

/// The memories of the day: those shown earlier that day when there still
/// are some, else others, which are then kept as shown.
fn of_the_day(
    photos: &[Photo],
    shown: &mut Shown,
    refused: &Refused,
    today: NaiveDate,
    eye: &mut impl Alike,
) -> rangee_core::Result<Vec<Memory>> {
    if shown.day == Some(today) {
        let mut row = shown.row.clone();
        row.retain(|subject| !refused.holds(subject));
        let still = memories_of(photos, &row, eye)?;
        if !still.is_empty() {
            return Ok(still);
        }
    }
    let memories = memories_of_the_day(photos, &shown.when, refused, today, MOST, eye)?;
    if !memories.is_empty() {
        shown.note(&memories, today);
    }
    Ok(memories)
}

/// The small picture of a photo: the one its folder keeps, else made now.
fn picture(library: &Library, album: &str, stem: &str) -> rangee_core::Result<Option<Vec<u8>>> {
    let folder = library.root().join(album);
    if let Some(kept) = ThumbStore::open_or_create(&folder)?.get(stem)? {
        return Ok(Some(kept).filter(|jpeg| !jpeg.is_empty()));
    }
    let photos = library.photos_in_album(album)?;
    match photos.iter().find(|photo| photo.stem == stem) {
        Some(photo) => make_thumbnail(&folder.join(&photo.viewable_file)),
        None => Ok(None),
    }
}

/// What is to be shown today of the library at `root`, once the user hid a
/// memory or brought one back, when `hide` says so. Reads the whole index:
/// not for the thread of the window.
pub fn remember(
    root: &Path,
    choices: &Choices,
    hide: Option<(Subject, bool)>,
) -> Result<Today, String> {
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let path = path();
    let in_file = |error: io::Error| format!("{}: {error}", path.display());
    let _alone = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut libraries = read(&path).map_err(in_file)?;
    let identity = library.identity().library.clone();
    let mut shown = match libraries.get(&identity) {
        Some(value) => Shown::from_value(value).ok_or_else(|| in_file(damaged(&path)))?,
        None => Shown::default(),
    };
    if let Some((subject, hidden)) = hide {
        shown.hidden.retain(|known| *known != subject);
        if hidden {
            shown.hidden.push(subject);
        }
    }
    let refused = Refused {
        kinds: choices.refused.clone(),
        subjects: shown.hidden.clone(),
    };
    let today = Local::now().date_naive();
    let before = shown.day;
    let memories = if Kind::ALL.iter().all(|kind| refused.kinds.contains(kind)) {
        Vec::new()
    } else {
        let photos = photos_to_remember(&library, &choices.language, choices.difference)
            .map_err(|error| error.to_string())?;
        let mut eye = Eye::new(&library);
        of_the_day(
            &refused.leave(photos),
            &mut shown,
            &refused,
            today,
            &mut eye,
        )
        .map_err(|error| error.to_string())?
    };
    let value = shown.to_value();
    if shown != Shown::default() && libraries.get(&identity) != Some(&value) {
        libraries.insert(identity, value);
        keep(&path, libraries)?;
    }
    let captions = match choices.written && !memories.is_empty() {
        true => captions(&library).map_err(|error| error.to_string())?,
        false => HashMap::new(),
    };
    let cards = memories
        .into_iter()
        .map(|memory| {
            let (album, stem) = &memory.photos[memory.cover];
            let picture = picture(&library, album, stem).map_err(|error| error.to_string())?;
            let written = shown
                .written
                .get(&memory.subject)
                .filter(|line| choices.written && line.language == choices.language)
                .cloned();
            let to_write = match (choices.written, &written) {
                (true, None) => to_write(&memory, &captions),
                _ => None,
            };
            Ok(Remembered {
                picture: picture.map(glib::Bytes::from_owned),
                memory,
                written,
                to_write,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(Today {
        cards,
        new: shown.day != before,
        hidden: shown.hidden,
    })
}

fn keep(path: &Path, libraries: serde_json::Map<String, Value>) -> Result<(), String> {
    let failed = |error: String| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| failed(error.to_string()))?;
    }
    glib::file_set_contents(path, Value::Object(libraries).to_string().as_bytes())
        .map_err(|error| failed(error.to_string()))
}

/// The captions of the photos of a library, by folder and name.
fn captions(library: &Library) -> rangee_core::Result<HashMap<(String, String), String>> {
    let said = library.annotated()?.into_iter();
    Ok(said
        .map(|(album, stem, said)| ((album, stem.to_lowercase()), said.caption))
        .filter(|(_, caption)| !caption.is_empty())
        .collect())
}

/// What these captions say, each once, for a model to write out of it;
/// `None` when they are too few: it would make up the rest.
pub fn enough_said<'a>(captions: impl Iterator<Item = &'a str>) -> Option<Vec<String>> {
    let mut said: Vec<String> = Vec::new();
    for caption in captions.filter(|caption| !caption.is_empty()) {
        if !said.iter().any(|known| known == caption) {
            said.push(caption.to_string());
        }
    }
    (said.len() >= LEAST_SAID).then_some(said)
}

/// What a model is told of a memory, `None` when too few of its photos have
/// a caption.
fn to_write(memory: &Memory, captions: &HashMap<(String, String), String>) -> Option<ToWrite> {
    let said = enough_said(memory.photos.iter().filter_map(|(album, stem)| {
        let caption = captions.get(&(album.clone(), stem.to_lowercase()))?;
        Some(caption.as_str())
    }))?;
    Some(ToWrite {
        subject: memory.subject.clone(),
        title: title(&memory.subject, memory.south),
        when: format!("{} – {}", memory.first, memory.last),
        said,
    })
}

/// Has the model write the lines of some memories of the library at `root`,
/// and keeps each once it is written; `done` is told how many are. Stops
/// when `stop` is set.
pub fn write_lines(
    root: &Path,
    model: &Describer,
    language: &str,
    memories: &[ToWrite],
    stop: &AtomicBool,
    done: &dyn Fn(usize),
) -> Result<(), String> {
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let identity = &library.identity().library;
    let path = path();
    for (memory, count) in memories.iter().zip(1..) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let line = model
            .line_of_memory(&memory.title, &memory.when, &memory.said)
            .map_err(|error| error.to_string())?;
        done(count);
        let Some(text) = line else { continue };
        let _alone = FILE.lock().unwrap_or_else(PoisonError::into_inner);
        let mut libraries = read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut shown = libraries
            .get(identity)
            .and_then(Shown::from_value)
            .ok_or_else(|| damaged(&path).to_string())?;
        let line = Written {
            text,
            model: model.model().to_string(),
            language: language.to_string(),
        };
        shown.written.insert(memory.subject.clone(), line);
        libraries.insert(identity.clone(), shown.to_value());
        keep(&path, libraries)?;
    }
    Ok(())
}

/// The memory of a subject, for a page come back to on another day. Of the
/// `hidden` ones, only the people count: the page was asked for.
pub fn recall(
    root: &Path,
    choices: &Choices,
    hidden: Vec<Subject>,
    subject: &Subject,
) -> Result<Option<Memory>, String> {
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let photos = photos_to_remember(&library, &choices.language, choices.difference)
        .map_err(|error| error.to_string())?;
    let refused = Refused {
        subjects: hidden,
        ..Refused::default()
    };
    let mut eye = Eye::new(&library);
    memory_of(&refused.leave(photos), subject, &mut eye).map_err(|error| error.to_string())
}

/// What a memory is called. `south` is whether its photos were taken where
/// the seasons are the other way.
pub fn title(subject: &Subject, south: bool) -> String {
    match subject {
        Subject::Day(day) => {
            let years = (Local::now().year() - day.year()).max(0) as u32;
            ngettext("{} year ago", "{} years ago", years).replace("{}", &years.to_string())
        }
        Subject::Person(name) | Subject::Album(name) => name.clone(),
        Subject::Together(names) => {
            let (last, others) = names.split_last().expect("they are two at least");
            tr("{1} and {2}")
                .replace("{1}", &others.join(", "))
                .replace("{2}", last)
        }
        Subject::Stay { city, .. } => city.clone(),
        Subject::Year(year) => tr("{} in pictures").replace("{}", &year.to_string()),
        Subject::Season(year, quarter) => {
            let name = match (quarter + if south { 2 } else { 0 }) % 4 {
                0 => tr("Winter {}"),
                1 => tr("Spring {}"),
                2 => tr("Summer {}"),
                _ => tr("Autumn {}"),
            };
            // The one that begins in December goes on the year after.
            let when = match quarter {
                0 => format!("{year}–{}", year + 1),
                _ => year.to_string(),
            };
            name.replace("{}", &when)
        }
    }
}

/// The small line under the title: when it was, as closely as the title
/// does not say it.
pub fn when(memory: &Memory) -> String {
    let (first, last) = (memory.first, memory.last);
    let format = match &memory.subject {
        Subject::Day(_) => "%Y-%m-%d",
        Subject::Person(_) | Subject::Together(_) => "%Y",
        Subject::Album(_) | Subject::Stay { .. } => "%Y-%m",
        Subject::Year(_) | Subject::Season(..) => {
            let count = memory.photos.len() as u32;
            return format!("{count} {}", ngettext("photo", "photos", count));
        }
    };
    let (first, last) = (
        first.format(format).to_string(),
        last.format(format).to_string(),
    );
    match first == last {
        true => first,
        false => format!("{first} – {last}"),
    }
}

/// Says that a model wrote a line, and which.
pub fn written_by(line: &Written) -> String {
    tr("Line written by {}").replace("{}", &line.model)
}

/// How many cards fit side by side in `width`, and how wide each is.
fn columns(width: i32, count: i32) -> (i32, i32) {
    let fit = ((width + GAP) / (WIDTH + GAP)).max(1);
    let columns = fit.min(count.max(LEAST_COLUMNS));
    (columns, (width + GAP) / columns - GAP)
}

mod layout {
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;
    use gtk::{glib, graphene, gsk};

    use super::{GAP, HEIGHT, LEAST_COLUMNS, WIDTH, columns};

    #[derive(Default)]
    pub struct OneRow;

    #[glib::object_subclass]
    impl ObjectSubclass for OneRow {
        const NAME: &'static str = "RangeeOneRow";
        type Type = super::OneRow;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for OneRow {}

    fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
        std::iter::successors(widget.first_child(), |child| child.next_sibling())
    }

    impl LayoutManagerImpl for OneRow {
        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            _: i32,
        ) -> (i32, i32, i32, i32) {
            let count = children(widget).count() as i32;
            match orientation {
                gtk::Orientation::Horizontal => {
                    let whole = count.max(LEAST_COLUMNS) * (WIDTH + GAP) - GAP;
                    (WIDTH, whole, -1, -1)
                }
                _ => (HEIGHT, HEIGHT, -1, -1),
            }
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _: i32) {
            let (columns, wide) = columns(width, children(widget).count() as i32);
            for (place, card) in (0..).zip(children(widget)) {
                card.set_child_visible(place < columns);
                if place < columns {
                    // GTK wants a widget measured before it is given a size.
                    card.measure(gtk::Orientation::Horizontal, -1);
                    let across = graphene::Point::new((place * (wide + GAP)) as f32, 0.0);
                    let there = gsk::Transform::new().translate(&across);
                    card.allocate(wide, height, -1, Some(there));
                }
            }
        }
    }
}

glib::wrapper! {
    /// Lays out the cards side by side, as many as fit: the others are not
    /// shown, where a box that wraps would start a second row.
    pub struct OneRow(ObjectSubclass<layout::OneRow>) @extends gtk::LayoutManager;
}

/// The action of the menu of a card, given the line of what to hide.
const HIDE: &str = "hide";

/// The menu of a card: hides its memory, or one of the people it is about.
fn more(sender: &Sender<Message>, subject: &Subject) -> gtk::MenuButton {
    let menu = gio::Menu::new();
    let entry = |label: String, hidden: &Subject| {
        let entry = gio::MenuItem::new(Some(&label), None);
        let line = hidden.to_line().to_variant();
        entry.set_action_and_target_value(Some(&format!("memory.{HIDE}")), Some(&line));
        menu.append_item(&entry);
    };
    if !matches!(subject, Subject::Person(_)) {
        entry(tr("Do not show this memory again"), subject);
    }
    for name in subject.people() {
        let label = tr("Do not show {} again").replace("{}", name);
        entry(label, &Subject::Person(name.to_string()));
    }
    let hide = gio::SimpleAction::new(HIDE, Some(glib::VariantTy::STRING));
    let sender = sender.clone();
    hide.connect_activate(move |_, line| {
        if let Some(subject) = line.and_then(|line| Subject::from_line(line.str()?)) {
            post(&sender, Message::HideMemory(subject, true));
        }
    });
    let actions = gio::SimpleActionGroup::new();
    actions.add_action(&hide);
    let button = gtk::MenuButton::new();
    button.set_icon_name("view-more-symbolic");
    button.set_menu_model(Some(&menu));
    button.insert_action_group("memory", Some(&actions));
    button.set_tooltip_text(Some(&tr("More")));
    if let Some(inside) = button.first_child() {
        inside.add_css_class("memory-more");
        inside.add_css_class("circular");
    }
    button.set_halign(gtk::Align::End);
    button.set_valign(gtk::Align::Start);
    button
}

fn card(sender: &Sender<Message>, one: &Remembered) -> Result<gtk::Overlay, glib::Error> {
    let title = title(&one.memory.subject, one.memory.south);
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.add_css_class("memory-words");
    words.set_valign(gtk::Align::End);
    let line = match &one.written {
        Some(written) => written.text.clone(),
        None => when(&one.memory),
    };
    for (text, class) in [(&title, "title-3"), (&line, "caption")] {
        let label = gtk::Label::new(Some(text));
        label.add_css_class(class);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        // A written line may need two.
        label.set_wrap(true);
        label.set_lines(2);
        words.append(&label);
    }
    let whole = gtk::Overlay::new();
    whole.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
    if let Some(jpeg) = &one.picture {
        let picture = gtk::Picture::for_paintable(&gdk::Texture::from_bytes(jpeg)?);
        picture.set_content_fit(gtk::ContentFit::Cover);
        whole.add_overlay(&picture);
    }
    whole.add_overlay(&words);
    let button = gtk::Button::new();
    button.set_child(Some(&whole));
    button.add_css_class("memory");
    // The rounded corners clip the picture.
    button.set_overflow(gtk::Overflow::Hidden);
    let mut tooltip = tr("See the photos of this memory");
    if let Some(written) = &one.written {
        tooltip = format!("{tooltip}\n{}", written_by(written));
    }
    button.set_tooltip_text(Some(&tooltip));
    let (to, subject) = (sender.clone(), one.memory.subject.clone());
    button.connect_clicked(move |_| {
        post(&to, Message::Go(Place::Memory(subject.clone())));
    });
    // Beside the button of the card, not in it: each has its own click.
    let card = gtk::Overlay::new();
    card.set_child(Some(&button));
    card.add_overlay(&more(sender, &one.memory.subject));
    Ok(card)
}

/// The row of the home page: as many cards as fit, never a second row.
pub fn row(sender: &Sender<Message>, memories: &[Remembered]) -> Result<gtk::Box, glib::Error> {
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    cards.set_layout_manager(Some(glib::Object::new::<OneRow>()));
    for one in memories {
        cards.append(&card(sender, one)?);
    }
    let heading = gtk::Label::new(Some(&tr("Memories")));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    let row = gtk::Box::new(gtk::Orientation::Vertical, 8);
    row.append(&heading);
    row.append(&cards);
    Ok(row)
}

/// What a hidden memory is called in the settings, where no card shows
/// which one it is.
pub fn hidden_name(subject: &Subject) -> String {
    match subject {
        Subject::Day(day) => tr("Around {}").replace("{}", &day.to_string()),
        Subject::Stay { city, first, .. } => format!("{city}, {}", first.format("%Y-%m")),
        _ => title(subject, false),
    }
}

/// The page of the memories of the day: all their cards, on as many rows
/// as the window asks for.
pub struct MemoriesPage {
    pub root: gtk::ScrolledWindow,
    sender: Sender<Message>,
    cards: gtk::FlowBox,
}

impl MemoriesPage {
    pub fn new(sender: &Sender<Message>) -> MemoriesPage {
        let title = gtk::Label::new(Some(&tr("Memories")));
        title.set_xalign(0.0);
        title.add_css_class("title-1");
        let note = gtk::Label::new(Some(&tr(
            "Each day, a few of your old photos come back here.",
        )));
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        let cards = gtk::FlowBox::new();
        cards.set_selection_mode(gtk::SelectionMode::None);
        cards.set_homogeneous(true);
        cards.set_valign(gtk::Align::Start);
        cards.set_max_children_per_line(MOST as u32);
        cards.set_column_spacing(GAP as u32);
        cards.set_row_spacing(GAP as u32);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.set_margin_top(GAP);
        page.set_margin_bottom(GAP);
        page.set_margin_start(GAP);
        page.set_margin_end(GAP);
        page.append(&title);
        page.append(&note);
        page.append(&cards);
        let root = gtk::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk::PolicyType::Never);
        root.set_vexpand(true);
        root.set_child(Some(&page));
        MemoriesPage {
            root,
            sender: sender.clone(),
            cards,
        }
    }

    pub fn show(&self, memories: &[Remembered]) -> Result<(), glib::Error> {
        self.cards.remove_all();
        for one in memories {
            let card = card(&self.sender, one)?;
            card.set_size_request(WIDTH, HEIGHT);
            // The place of a card takes no focus: the card itself does.
            let place = gtk::FlowBoxChild::new();
            place.set_focusable(false);
            place.set_child(Some(&card));
            self.cards.append(&place);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finds no photo like another.
    struct Blind;

    impl Alike for Blind {
        fn alike(&mut self, _: &Photo, _: &Photo) -> rangee_core::Result<bool> {
            Ok(false)
        }
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn memory(subject: Subject, first: &str, last: &str) -> Memory {
        Memory {
            subject,
            photos: vec![("a".to_string(), "b".to_string()); 12],
            cover: 0,
            first: day(first),
            last: day(last),
            south: false,
        }
    }

    #[test]
    fn a_title_says_the_season_of_the_place() {
        assert_eq!(title(&Subject::Season(2025, 0), false), "Winter 2025–2026");
        assert_eq!(title(&Subject::Season(2025, 0), true), "Summer 2025–2026");
        let names = ["Ann", "Bob", "Zoe"].map(str::to_string);
        assert_eq!(
            title(&Subject::Together(names[..2].to_vec()), false),
            "Ann and Bob"
        );
        assert_eq!(
            title(&Subject::Together(names.to_vec()), false),
            "Ann, Bob and Zoe"
        );
        assert_eq!(title(&Subject::Season(2025, 2), false), "Summer 2025");
        assert_eq!(title(&Subject::Season(2025, 3), true), "Spring 2025");
        let ago = Local::now().date_naive() - Months::new(24);
        assert_eq!(title(&Subject::Day(ago), false), "2 years ago");
    }

    #[test]
    fn the_small_line_says_what_the_title_does_not() {
        let person = Subject::Person("Ann".to_string());
        let album = Subject::Album("Concert".to_string());
        for (subject, last, said) in [
            (person, "2025-06-01", "2023 – 2025"),
            (album.clone(), "2023-05-09", "2023-05"),
            (album, "2023-06-01", "2023-05 – 2023-06"),
            (Subject::Year(2023), "2023-06-01", "12 photos"),
        ] {
            assert_eq!(when(&memory(subject, "2023-05-01", last)), said);
        }
    }

    #[test]
    fn what_was_hidden_leaves_the_row_and_nothing_takes_its_place_that_day() {
        let today = day("2026-12-28");
        let mut photos = Vec::new();
        for (album, person) in [("Lake", "Ann"), ("Hills", "Bob"), ("Sea", "Bob")] {
            photos.extend((0..9).map(|index| Photo {
                album: album.to_string(),
                stem: format!("P{index}"),
                taken_at: "2026-05-01T12:00:00".to_string(),
                day: day("2026-05-01"),
                album_name: Some(album.to_string()),
                hearts: 0,
                sparkles: None,
                people: vec![person.to_string()],
                city: None,
                south: false,
            }));
        }
        let of = |shown: &mut Shown, refused: &Refused| -> Vec<Subject> {
            let memories = of_the_day(&photos, shown, refused, today, &mut Blind).unwrap();
            memories.into_iter().map(|memory| memory.subject).collect()
        };
        let mut shown = Shown::default();
        // A year would hold the photos of all three.
        let mut refused = Refused {
            kinds: vec![Kind::Period],
            ..Refused::default()
        };
        let first = of(&mut shown, &refused);
        assert_eq!(first.len(), 3);
        assert_eq!(of(&mut shown, &refused), first);
        refused.subjects.push(first[0].clone());
        assert_eq!(of(&mut shown, &refused), first[1..]);
        // Brought back the same day, it is there again.
        refused.subjects.clear();
        assert_eq!(of(&mut shown, &refused), first);
    }

    #[test]
    fn a_model_is_asked_only_when_enough_is_said_of_the_photos() {
        let album = Subject::Album("Lake".to_string());
        let mut memory = memory(album, "2025-07-14", "2025-07-15");
        memory.photos = (0..4)
            .map(|index| ("a".to_string(), format!("P{index}")))
            .collect();
        let mut captions = HashMap::new();
        for (stem, caption) in [("p0", "A pier"), ("p1", "A tent"), ("p2", "A tent")] {
            captions.insert(("a".to_string(), stem.to_string()), caption.to_string());
        }
        assert_eq!(to_write(&memory, &captions), None);
        captions.insert(("a".to_string(), "p3".to_string()), "A lake".to_string());
        let told = to_write(&memory, &captions).unwrap();
        assert_eq!(told.said, ["A pier", "A tent", "A lake"]);
        assert_eq!(told.title, "Lake");
    }

    #[test]
    fn as_many_cards_as_fit_share_the_room() {
        assert_eq!(columns(1372, 4), (4, 328));
        assert_eq!(columns(1000, 4), (3, 320));
        assert_eq!(columns(200, 4), (1, 200));
        // One card alone does not take the whole row.
        assert_eq!(columns(1372, 1), (3, 444));
    }

    #[test]
    fn what_was_shown_is_kept_for_a_year() {
        let mut shown = Shown::default();
        let album = memory(Subject::Album("A".to_string()), "2023-05-01", "2023-05-02");
        shown.note(&[album], day("2026-01-01"));
        assert_eq!(Shown::from_value(&shown.to_value()), Some(shown));

        let mut shown = Shown::default();
        shown.hidden.push(Subject::Person("Ann".to_string()));
        assert_eq!(Shown::from_value(&shown.to_value()), Some(shown));
        let mut shown = Shown::default();
        let line = Written {
            text: "A pier".to_string(),
            model: "m:1".to_string(),
            language: "en".to_string(),
        };
        for year in [2020, 2021] {
            shown.written.insert(Subject::Year(year), line.clone());
        }
        // Only the lines of what is shown stay.
        let year = memory(Subject::Year(2021), "2021-05-01", "2021-05-02");
        shown.note(&[year], day("2026-01-01"));
        assert_eq!(shown.written.len(), 1);
        assert_eq!(Shown::from_value(&shown.to_value()), Some(shown));
        let before = json!({"day": null, "row": [], "when": {}});
        assert_eq!(Shown::from_value(&before), Some(Shown::default()));

        let mut shown = Shown::default();
        shown.when.insert(Subject::Year(2020), day("2025-01-01"));
        shown.when.insert(Subject::Year(2021), day("2025-06-01"));
        shown.note(&[], day("2026-01-01"));
        let kept: Vec<_> = shown.when.keys().collect();
        assert_eq!(kept, [&Subject::Year(2021)]);
        assert_eq!(Shown::from_value(&json!({"day": 3})), None);
    }
}
