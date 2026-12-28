//! The memories of the home page: a row of cards, each a photo with a title,
//! that open old photos as a page. Which were shown and when is kept on
//! this computer.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use async_channel::Sender;
use chrono::{Datelike, Local, Months, NaiveDate};
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use gtk::{gdk, glib};
use rangee_core::library_db::Library;
use rangee_core::memories::{
    Memory, Subject, memories_of, memories_of_the_day, memory_of, photos_to_remember,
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
/// What was shown longer ago says nothing any more.
const REMEMBERED: Months = Months::new(12);

pub const STYLE: &str = "
button.memory { padding: 0; border-radius: 12px; background-color: alpha(currentColor, 0.06); }
.memory-words { padding: 36px 14px 12px 14px; color: white; background-image: linear-gradient(to top, rgba(0, 0, 0, 0.75), rgba(0, 0, 0, 0)); }
button.memory:hover .memory-words { background-image: linear-gradient(to top, rgba(0, 0, 0, 0.9), rgba(0, 0, 0, 0.1)); }
";

/// A memory as the home page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Remembered {
    pub memory: Memory,
    /// The small picture of its cover, as a JPEG, when it has one.
    pub picture: Option<glib::Bytes>,
}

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
}

impl Shown {
    fn to_value(&self) -> Value {
        let when: BTreeMap<String, String> = self
            .when
            .iter()
            .map(|(subject, day)| (subject.to_line(), day.to_string()))
            .collect();
        json!({
            "day": self.day.map(|day| day.to_string()),
            "row": self.row.iter().map(Subject::to_line).collect::<Vec<_>>(),
            "when": when,
        })
    }

    fn from_value(value: &Value) -> Option<Shown> {
        let day = match value.get("day")? {
            Value::Null => None,
            day => Some(day.as_str()?.parse().ok()?),
        };
        let row = value.get("row")?.as_array()?.iter();
        let when = value.get("when")?.as_object()?.iter();
        Some(Shown {
            day,
            row: row
                .map(|line| Subject::from_line(line.as_str()?))
                .collect::<Option<_>>()?,
            when: when
                .map(|(line, day)| Some((Subject::from_line(line)?, day.as_str()?.parse().ok()?)))
                .collect::<Option<_>>()?,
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
    photos: &[rangee_core::memories::Photo],
    shown: &mut Shown,
    today: NaiveDate,
) -> Vec<Memory> {
    if shown.day == Some(today) {
        let still = memories_of(photos, &shown.row);
        if !still.is_empty() {
            return still;
        }
    }
    let memories = memories_of_the_day(photos, &shown.when, today, MOST);
    if !memories.is_empty() {
        shown.note(&memories, today);
    }
    memories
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

/// What the home page is to show today of the library at `root`. Reads the
/// whole index: not for the thread of the window.
pub fn remember(root: &Path, language: &str, difference: u32) -> Result<Vec<Remembered>, String> {
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let photos =
        photos_to_remember(&library, language, difference).map_err(|error| error.to_string())?;
    let path = path();
    let in_file = |error: io::Error| format!("{}: {error}", path.display());
    let mut libraries = read(&path).map_err(in_file)?;
    let identity = library.identity().library.clone();
    let mut shown = match libraries.get(&identity) {
        Some(value) => Shown::from_value(value).ok_or_else(|| in_file(damaged(&path)))?,
        None => Shown::default(),
    };
    let memories = of_the_day(&photos, &mut shown, Local::now().date_naive());
    let value = shown.to_value();
    if !memories.is_empty() && libraries.get(&identity) != Some(&value) {
        libraries.insert(identity, value);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(in_file)?;
        }
        glib::file_set_contents(&path, Value::Object(libraries).to_string().as_bytes())
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    memories
        .into_iter()
        .map(|memory| {
            let (album, stem) = &memory.photos[memory.cover];
            let picture = picture(&library, album, stem).map_err(|error| error.to_string())?;
            Ok(Remembered {
                picture: picture.map(glib::Bytes::from_owned),
                memory,
            })
        })
        .collect()
}

/// The memory of a subject, for a page come back to on another day.
pub fn recall(
    root: &Path,
    language: &str,
    difference: u32,
    subject: &Subject,
) -> Result<Option<Memory>, String> {
    let library = Library::open_or_create(root).map_err(|error| error.to_string())?;
    let photos =
        photos_to_remember(&library, language, difference).map_err(|error| error.to_string())?;
    Ok(memory_of(&photos, subject))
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
        Subject::Together(one, other) => {
            tr("{1} and {2}").replace("{1}", one).replace("{2}", other)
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
fn when(memory: &Memory) -> String {
    let (first, last) = (memory.first, memory.last);
    let format = match &memory.subject {
        Subject::Day(_) => "%Y-%m-%d",
        Subject::Person(_) | Subject::Together(..) => "%Y",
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

fn card(sender: &Sender<Message>, one: &Remembered) -> Result<gtk::Button, glib::Error> {
    let title = title(&one.memory.subject, one.memory.south);
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.add_css_class("memory-words");
    words.set_valign(gtk::Align::End);
    for (text, class) in [(&title, "title-3"), (&when(&one.memory), "caption")] {
        let label = gtk::Label::new(Some(text));
        label.add_css_class(class);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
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
    button.set_tooltip_text(Some(&tr("See the photos of this memory")));
    let (sender, subject) = (sender.clone(), one.memory.subject.clone());
    button.connect_clicked(move |_| {
        post(&sender, Message::Go(Place::Memory(subject.clone())));
    });
    Ok(button)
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
        shown.when.insert(Subject::Year(2020), day("2025-01-01"));
        shown.when.insert(Subject::Year(2021), day("2025-06-01"));
        shown.note(&[], day("2026-01-01"));
        let kept: Vec<_> = shown.when.keys().collect();
        assert_eq!(kept, [&Subject::Year(2021)]);
        assert_eq!(Shown::from_value(&json!({"day": 3})), None);
    }
}
