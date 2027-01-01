//! The licence and the name a shared photo says, and the marks written on
//! it, as they are chosen.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::heif::Pixels;
use rangee_core::image_copy::LARGEST;
use rangee_core::marks::{Marks, Placement};
use rangee_core::rights::{Licence, Rights, authors_of};

use crate::message::{Message, post};
use crate::photo_text::{TextFields, Written};
use crate::window::{left_label, setting_note, tell_why, texture_from};

/// Of the photo the text is tried on.
const TRIED_EDGE: u32 = 1200;
const TRIED_HEIGHT: i32 = 260;

/// Comes first where a watermark is asked, in the settings.
const HIDDEN: &str = "hidden\t";

/// The marks proposed on a place; none at first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// For everyone to see.
    pub written: Written,
    /// A watermark no one sees.
    pub hidden: bool,
}

impl Asked {
    /// As the settings keep it.
    pub fn to_text(&self) -> String {
        let hidden = if self.hidden { HIDDEN } else { "" };
        format!("{hidden}{}", self.written.to_kept())
    }

    /// What was kept before a text could be typed says whether the name of
    /// the `author` is written: it is then the text.
    pub fn parse(kept: &str, author: &str) -> Asked {
        let (hidden, rest) = match kept.strip_prefix(HIDDEN) {
            Some(rest) => (true, rest),
            None => (false, kept),
        };
        if let Some(written) = Written::parse(rest) {
            return Asked { written, hidden };
        }
        let has = |word: &str| kept.split(' ').any(|one| one == word);
        let named = has("name").then(|| author.to_string());
        Asked {
            written: Written {
                text: named.unwrap_or_default(),
                placement: kept
                    .split(' ')
                    .find_map(Placement::parse)
                    .unwrap_or_default(),
                ..Written::default()
            },
            hidden: has("hidden"),
        }
    }

    pub fn any(&self) -> bool {
        !self.written.text.is_empty() || self.hidden
    }

    /// The marks themselves: `fonts` is any widget.
    fn drawn(&self, fonts: &impl IsA<gtk::Widget>) -> Result<Option<Marks>, String> {
        if !self.any() {
            return Ok(None);
        }
        Ok(Some(Marks {
            text: self.written.drawn(fonts)?,
            hidden: self.hidden,
        }))
    }
}

/// The numbers of pixels that can be typed, and the one first proposed.
pub const TYPED_PIXELS: std::ops::RangeInclusive<u32> = 200..=20_000;
const FIRST_TYPED: u32 = 3000;

/// The size shared copies have at most: one of a list, or a number typed.
#[derive(Clone)]
pub struct LargestSize {
    pub root: gtk::Box,
    list: gtk::DropDown,
    typed: gtk::SpinButton,
}

impl LargestSize {
    /// `tooltip` says of which photos.
    pub fn new(chosen: Option<u32>, tooltip: &str) -> LargestSize {
        let pixels = tr("{} pixels");
        let names: Vec<String> = std::iter::once(tr("Full size"))
            .chain(LARGEST.map(|side| pixels.replace("{}", &side.to_string())))
            .chain([tr("Other")])
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = gtk::DropDown::from_strings(&names);
        list.set_tooltip_text(Some(tooltip));
        let (least, most) = (*TYPED_PIXELS.start(), *TYPED_PIXELS.end());
        let typed = gtk::SpinButton::with_range(f64::from(least), f64::from(most), 100.0);
        typed.set_tooltip_text(Some(tooltip));
        typed.set_value(f64::from(chosen.unwrap_or(FIRST_TYPED)));
        let other = LARGEST.len() as u32 + 1;
        list.set_selected(match chosen {
            None => 0,
            Some(chosen) => LARGEST
                .iter()
                .position(|side| *side == chosen)
                .map_or(other, |at| at as u32 + 1),
        });
        list.bind_property("selected", &typed, "visible")
            .transform_to(move |_, at: u32| Some(at == other))
            .sync_create()
            .build();
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        root.append(&typed);
        root.append(&list);
        LargestSize { root, list, typed }
    }

    /// `None` for all the pixels a photo has.
    pub fn chosen(&self) -> Option<u32> {
        let at = (self.list.selected() as usize).checked_sub(1)?;
        let typed = || self.typed.value_as_int().unsigned_abs();
        Some(LARGEST.get(at).copied().unwrap_or_else(typed))
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        let typed = changed.clone();
        self.typed.connect_value_changed(move |_| typed());
        self.list.connect_selected_notify(move |_| changed());
    }
}

pub fn largest_tooltip() -> String {
    tr(
        "Smaller photos load faster, and nobody can print them large. Keep the full size for people who will print or edit them",
    )
}

/// The quality of the JPEG copies, in percent.
pub fn quality_field(quality: u8) -> gtk::SpinButton {
    let field = gtk::SpinButton::with_range(10.0, 100.0, 5.0);
    field.set_value(f64::from(quality));
    field.set_halign(gtk::Align::Start);
    field.set_valign(gtk::Align::Center);
    field.set_tooltip_text(Some(&tr(
        "Lower it when the photos are too heavy to send or slow to load: they weigh less, but show more flaws",
    )));
    field
}

pub fn hidden_tooltip() -> String {
    tr(
        "When you find a copy of your photo somewhere, it tells where you shared it. Useful when you share the same photo in several places, or with several people",
    )
}

/// What the watermark is for.
pub fn hidden_note() -> String {
    tr(
        "Nobody sees it. If you find the photo somewhere later, even smaller, cut or as a screenshot, rangée tells where you shared it: in the menu, choose “Where does this copy come from?”.",
    )
}

pub fn name_of(licence: Licence) -> String {
    licence
        .name()
        .map_or_else(|| tr("All rights reserved"), |(name, _)| name.to_string())
}

/// What a licence lets others do.
fn says(licence: Option<Licence>) -> String {
    let Some(licence) = licence else {
        return tr("rangée writes neither a licence nor your name in the shared photos.");
    };
    let lets = match licence {
        Licence::Reserved => return tr("Nobody may reuse the photos without asking you."),
        Licence::Zero => tr("Everyone may reuse the photos in any way, without naming you."),
        Licence::By => tr("Everyone may reuse the photos if they name you."),
        Licence::BySa => tr(
            "Everyone may reuse the photos if they name you, and share what they make of them under the same licence.",
        ),
        Licence::ByNc => {
            tr("Everyone may reuse the photos if they name you, but not to make money.")
        }
        Licence::ByNcSa => tr(
            "Everyone may reuse the photos if they name you, but not to make money, and share what they make of them under the same licence.",
        ),
        Licence::ByNd => tr("Everyone may reuse the photos if they name you, but not change them."),
        Licence::ByNcNd => tr(
            "Everyone may reuse the photos if they name you, but neither change them nor make money with them.",
        ),
    };
    format!(
        "{lets} {}",
        tr("You cannot take this licence back for the copies already shared.")
    )
}

/// The list of the licences, after none, with what the chosen one says.
pub fn licence_list(chosen: Option<Licence>) -> (gtk::DropDown, gtk::Label) {
    let names: Vec<String> = std::iter::once(tr("No licence"))
        .chain(Licence::ALL.map(name_of))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let list = gtk::DropDown::from_strings(&names);
    list.set_tooltip_text(Some(&tr("People who like a photo wonder whether they may use it. A licence tells them; “All rights reserved” tells them to ask you first")));
    let at = Licence::ALL
        .iter()
        .position(|licence| Some(*licence) == chosen);
    list.set_selected(at.map_or(0, |at| at as u32 + 1));
    let note = setting_note(&says(chosen));
    let shown = note.clone();
    list.connect_selected_notify(move |list| shown.set_text(&says(licence_in(list))));
    (list, note)
}

/// The licence chosen in the list.
pub fn licence_in(list: &gtk::DropDown) -> Option<Licence> {
    let at = (list.selected() as usize).checked_sub(1)?;
    Licence::ALL.get(at).copied()
}

/// What is proposed to a window that shares.
pub struct Proposed {
    pub licence: Option<Licence>,
    pub marks: Asked,
    pub largest: Option<u32>,
    pub quality: u8,
    pub author: String,
    /// The photos to share, each by the folder that holds it and its name.
    pub photos: Vec<(PathBuf, String)>,
}

/// How wide each of the two columns of a window that shares is.
const COLUMN: i32 = 350;
/// Left empty beside what scrolls: the scrollbar lies over it.
const SCROLLBAR_ROOM: i32 = 16;

/// What a window that shares holds: its own fields, the licence and the marks
/// beside them, for it not to be too tall for some screens, and under both
/// the line that says why it cannot share.
pub fn beside(own: &gtk::Box, rights: &Fields) -> (gtk::Box, gtk::Label) {
    own.set_size_request(COLUMN, -1);
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(600)
        .child(&rights.root)
        .build();
    rights.root.set_margin_end(SCROLLBAR_ROOM);
    rights.root.set_size_request(COLUMN, -1);
    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    columns.append(own);
    columns.append(&scroller);
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 12);
    whole.append(&columns);
    let why_not = left_label("", Some("error"));
    whole.append(&why_not);
    (whole, why_not)
}

/// The names photos hold of their authors, one by one.
struct Authors(Vec<Option<String>>);

impl Authors {
    /// Each name once, the first met first.
    fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for name in self.0.iter().flatten() {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names
    }

    /// How many photos hold no name.
    fn nameless(&self) -> usize {
        self.0.iter().filter(|name| name.is_none()).count()
    }
}

/// The licence, the name and the marks, in a window that shares.
pub struct Fields {
    pub root: gtk::Box,
    licence: gtk::DropDown,
    /// The names found in the photos.
    found: gtk::Label,
    found_line: gtk::Box,
    /// The name typed, for the photos that hold none.
    author: gtk::Entry,
    named: gtk::Box,
    nameless: gtk::Label,
    /// What the photos say of who took them, or why it cannot be read;
    /// `None` until they were.
    authors: RefCell<Option<Result<Authors, String>>>,
    /// Those to tell when a choice changes, for what is no widget.
    listening: RefCell<Vec<Box<dyn Fn()>>>,
    text: TextFields,
    hidden: gtk::CheckButton,
    largest: LargestSize,
    quality: gtk::SpinButton,
    /// What is said of the copies, when there is something to say.
    copies: Option<gtk::Label>,
    /// What is only there with a text.
    marked: gtk::Box,
    tried: gtk::Picture,
    problem: gtk::Label,
    photos: Vec<(PathBuf, String)>,
    /// Which of the photos the text is tried on, and its picture.
    shown: Cell<usize>,
    picture: RefCell<Option<Pixels>>,
}

fn line(name: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title = gtk::Label::new(Some(name));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    line.append(&title);
    line.append(control);
    tell_why(&title, control);
    line
}

fn small_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some(tooltip));
    button
}

impl Fields {
    /// `where_said` is what more there is to know of the licence in the place
    /// the photos go to, and `of_copies` of the copies that are marked or
    /// made smaller.
    pub fn new(proposed: Proposed, where_said: &str, of_copies: Option<&str>) -> Rc<Fields> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let (licence, note) = licence_list(proposed.licence);
        root.append(&line(&tr("Licence"), &licence));
        root.append(&note);
        let said = setting_note(where_said);
        licence
            .bind_property("selected", &said, "visible")
            .transform_to(|_, at: u32| Some(at > 0))
            .sync_create()
            .build();
        root.append(&said);
        let found = left_label("", None);
        found.set_xalign(1.0);
        found.set_tooltip_text(Some(&tr(
            "So that whoever took a photo is named for it: the camera or another application wrote this name in the photos",
        )));
        let found_line = line(&tr("Author"), &found);
        root.append(&found_line);
        let author = gtk::Entry::new();
        author.set_text(&proposed.author);
        author.set_tooltip_text(Some(&tr(
            "So that people know whose photos they are, and whom to ask before they use them",
        )));
        let named = line(&tr("Your name"), &author);
        root.append(&named);
        let nameless = setting_note("");
        root.append(&nameless);

        let asked = proposed.marks;
        let text = TextFields::new(&asked.written);
        root.append(&line(&tr("Text on the photo"), &text.text));
        let marked = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let tried = gtk::Picture::new();
        tried.set_content_fit(gtk::ContentFit::Contain);
        tried.set_size_request(-1, TRIED_HEIGHT);
        tried.set_hexpand(true);
        tried.set_tooltip_text(Some(&tr("The photo as it will be shared")));
        let room = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let before = small_button(
            "go-previous-symbolic",
            &tr("Show the text on the photo before"),
        );
        let after = small_button("go-next-symbolic", &tr("Show the text on the next photo"));
        for button in [&before, &after] {
            button.set_visible(proposed.photos.len() > 1);
        }
        room.append(&before);
        room.append(&tried);
        room.append(&after);
        marked.append(&room);
        let problem = setting_note("");
        problem.set_visible(false);
        marked.append(&problem);
        // Under the photo, for it to be seen while they change.
        for (name, control) in text.look() {
            marked.append(&line(&name, &control));
        }
        root.append(&marked);
        let hidden = gtk::CheckButton::with_label(&tr("Invisible watermark"));
        hidden.set_active(asked.hidden);
        hidden.set_tooltip_text(Some(&hidden_tooltip()));
        root.append(&hidden);
        let hidden_said = setting_note(&hidden_note());
        hidden
            .bind_property("active", &hidden_said, "visible")
            .sync_create()
            .build();
        root.append(&hidden_said);
        let largest = LargestSize::new(proposed.largest, &largest_tooltip());
        root.append(&line(&tr("Largest size"), &largest.root));
        let quality = quality_field(proposed.quality);
        root.append(&line(&tr("JPEG quality (%)"), &quality));
        let copies = of_copies.map(setting_note);
        if let Some(copies) = &copies {
            root.append(copies);
        }

        let fields = Rc::new(Fields {
            root,
            licence,
            found,
            found_line,
            author,
            named,
            nameless,
            authors: RefCell::default(),
            listening: RefCell::default(),
            text,
            hidden,
            largest,
            quality,
            copies,
            marked,
            tried,
            problem,
            photos: proposed.photos,
            shown: Cell::new(0),
            picture: RefCell::default(),
        });
        for (button, by) in [(before, -1), (after, 1)] {
            let turned = Rc::downgrade(&fields);
            button.connect_clicked(move |_| {
                if let Some(fields) = turned.upgrade() {
                    let all = fields.photos.len() as isize;
                    let next = (fields.shown.get() as isize + by).rem_euclid(all);
                    fields.shown.set(next as usize);
                    fields.picture.replace(None);
                    fields.show();
                }
            });
        }
        let changed = Rc::downgrade(&fields);
        fields.connect_changed(move || {
            if let Some(fields) = changed.upgrade() {
                fields.show();
            }
        });
        fields.show();
        fields.read_authors();
        fields
    }

    /// Reads the names the photos hold, then has the window follow.
    fn read_authors(self: &Rc<Self>) {
        let photos = self.photos.clone();
        let asking = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || authors_of(&photos)).await;
            let Some(fields) = asking.upgrade() else {
                return;
            };
            fields.authors.replace(Some(match read {
                Ok(Ok(authors)) => Ok(Authors(authors)),
                Ok(Err(error)) => Err(error.to_string()),
                Err(_) => Err(tr("The photo could not be read")),
            }));
            for told in fields.listening.borrow().iter() {
                told();
            }
        });
    }

    /// Whether the copies are to say who took the photos.
    fn names_authors(&self) -> bool {
        licence_in(&self.licence).is_some()
    }

    /// Shows the names found in the photos, and asks for one when some hold
    /// none.
    fn show_names(&self) {
        let authors = self.authors.borrow();
        let known = authors.as_ref().and_then(|authors| authors.as_ref().ok());
        let known = known.filter(|_| self.names_authors());
        let names = known.map(Authors::names).unwrap_or_default();
        self.found.set_text(&names.join(", "));
        self.found_line.set_visible(!names.is_empty());
        let nameless = known.map_or(0, Authors::nameless);
        self.named.set_visible(nameless > 0);
        self.nameless.set_visible(nameless > 0 && !names.is_empty());
        self.nameless.set_text(
            &ngettext(
                "{} photo holds no name: it gets this one.",
                "{} photos hold no name: they get this one.",
                nameless as u32,
            )
            .replace("{}", &nameless.to_string()),
        );
    }

    pub fn asked(&self) -> Asked {
        Asked {
            written: self.text.chosen(),
            hidden: self.hidden.is_active(),
        }
    }

    fn typed(&self) -> String {
        self.author.text().trim().to_string()
    }

    /// Shows the fields there is a use for, and the photo with its text.
    fn show(self: &Rc<Self>) {
        let asked = self.asked();
        self.show_names();
        self.marked.set_visible(!asked.written.text.is_empty());
        if let Some(copies) = &self.copies {
            copies.set_visible(self.makes_copies());
            // The files themselves go as they are.
            self.quality.set_sensitive(self.makes_copies());
        }
        if asked.written.text.is_empty() {
            return;
        }
        let Some(picture) = self.picture.borrow().clone() else {
            return self.read_picture();
        };
        let tried = asked.drawn(&self.root).and_then(|marks| match marks {
            Some(marks) => marks.tried_on(picture),
            None => Ok(picture),
        });
        self.say(tried.as_ref().err());
        let shown = tried.ok().map(texture_from);
        self.tried.set_paintable(shown.as_ref());
    }

    fn say(&self, problem: Option<&String>) {
        self.problem.set_visible(problem.is_some());
        self.problem
            .set_text(problem.map_or("", |problem| problem.as_str()));
    }

    /// Reads the photo the text is tried on, then shows it.
    fn read_picture(self: &Rc<Self>) {
        let at = self.shown.get();
        let Some((folder, stem)) = self.photos.get(at).cloned() else {
            return;
        };
        let asking = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || {
                Marks::picture_to_try(&folder, &stem, TRIED_EDGE).map_err(|error| error.to_string())
            })
            .await;
            // Another photo may be asked for meanwhile, or the window closed.
            let Some(fields) = asking.upgrade().filter(|fields| fields.shown.get() == at) else {
                return;
            };
            match read {
                Ok(Ok(Some(picture))) => {
                    fields.picture.replace(Some(picture));
                    fields.show();
                }
                Ok(Ok(None)) => fields.say(Some(&tr("This photo holds no picture to show"))),
                Ok(Err(error)) => fields.say(Some(&error)),
                Err(_) => fields.say(Some(&tr("The photo could not be read"))),
            }
        });
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        self.listening.borrow_mut().push(Box::new(changed.clone()));
        let typed = changed.clone();
        self.author.connect_changed(move |_| typed());
        self.text.connect_changed(changed.clone());
        let ticked = changed.clone();
        self.hidden.connect_toggled(move |_| ticked());
        self.largest.connect_changed(changed.clone());
        let typed = changed.clone();
        self.quality.connect_value_changed(move |_| typed());
        self.licence.connect_selected_notify(move |_| changed());
    }

    pub fn largest(&self) -> Option<u32> {
        self.largest.chosen()
    }

    pub fn quality(&self) -> u8 {
        self.quality.value() as u8
    }

    /// Whether copies are to be made of the photos, whatever their file.
    pub fn makes_copies(&self) -> bool {
        self.asked().any() || self.largest().is_some()
    }

    pub fn rights(&self) -> Option<Rights> {
        licence_in(&self.licence).map(|licence| Rights {
            author: self.typed(),
            licence,
        })
    }

    /// What a text that goes with all the photos is to say of their authors.
    pub fn signed(&self) -> Option<Rights> {
        let rights = self.rights()?;
        Some(match &*self.authors.borrow() {
            Some(Ok(Authors(found))) => rights.naming(found.iter().map(Option::as_deref)),
            _ => rights,
        })
    }

    /// The marks the photos are to bear, once they are to be shared: the
    /// name of their author is then kept for the next time.
    pub fn marks(&self, sender: &Sender<Message>) -> Result<Option<Marks>, String> {
        let author = self.typed();
        if self.named.get_visible() && !author.is_empty() {
            post(sender, Message::AuthorUsed(author));
        }
        self.asked().drawn(&self.root)
    }

    /// Why the photos cannot be shared as chosen.
    pub fn why_not(&self) -> Option<String> {
        if !self.names_authors() {
            return None;
        }
        match &*self.authors.borrow() {
            None => return Some(tr("Looking for the names of the authors in the photos…")),
            Some(Err(error)) => return Some(error.clone()),
            Some(Ok(authors)) if authors.nameless() == 0 => return None,
            Some(Ok(_)) => {}
        }
        if !self.typed().is_empty() {
            return None;
        }
        licence_in(&self.licence)
            .filter(|licence| licence.needs_author())
            .map(|_| tr("Type your name: the licence needs it."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_author_is_named_once_and_photos_without_one_are_counted() {
        let found = [Some("Grace"), None, Some("Ada"), Some("Grace"), None];
        let authors = Authors(found.map(|name| name.map(str::to_string)).to_vec());
        assert_eq!(authors.names(), ["Grace", "Ada"]);
        assert_eq!(authors.nameless(), 2);
    }

    #[test]
    fn the_marks_asked_are_kept_as_they_were() {
        assert!(!Asked::parse("", "Ada").any());
        for text in ["", "For Anna", "hidden name"] {
            for hidden in [false, true] {
                let asked = Asked {
                    written: Written {
                        text: text.to_string(),
                        ..Written::default()
                    },
                    hidden,
                };
                assert_eq!(Asked::parse(&asked.to_text(), "Ada"), asked);
            }
        }
    }

    #[test]
    fn a_name_that_was_written_on_the_photos_becomes_the_text() {
        let before = Asked::parse("top-left name code hidden", "Ada");
        let now = Asked {
            written: Written {
                text: "Ada".to_string(),
                placement: Placement::TopLeft,
                ..Written::default()
            },
            hidden: true,
        };
        assert_eq!(before, now);
        assert!(!Asked::parse("top-left code", "Ada").any());
    }
}
