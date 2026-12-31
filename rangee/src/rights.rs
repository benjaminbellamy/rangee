//! The licence and the name a shared photo says, and the marks written on
//! it, as they are chosen.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{cairo, gdk, gio, glib, graphene, pango};
use rangee_core::heif::Pixels;
use rangee_core::image_copy::LARGEST;
use rangee_core::marks::{CODE_LETTERS, Corner, Drawn, Marks, Names};
use rangee_core::rights::{Licence, Rights, authors_of};

use crate::heading;
use crate::message::{Message, post};
use crate::window::{left_label, setting_note, tell_why};

/// The code shown where none is given yet.
const EXAMPLE: &str = "R7K2";
/// How large the letters of the marks are drawn, larger than on any photo
/// but the largest, and what holds them.
const LETTER_SIZE: f64 = 120.0;
const LETTER_ROOM: u32 = 150;
const BASELINE: f64 = 114.0;
/// Of the photo the marks are tried on.
const TRIED_EDGE: u32 = 1200;
const TRIED_HEIGHT: i32 = 260;

/// The marks proposed on a place; none at first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asked {
    pub name: bool,
    pub code: bool,
    /// A code no one sees, hidden in the picture.
    pub hidden: bool,
    pub corner: Corner,
}

impl Asked {
    /// As the settings keep it.
    pub fn to_text(self) -> String {
        let mut said = vec![self.corner.code()];
        said.extend(self.name.then_some("name"));
        said.extend(self.code.then_some("code"));
        said.extend(self.hidden.then_some("hidden"));
        said.join(" ")
    }

    pub fn parse(text: &str) -> Asked {
        let has = |word: &str| text.split(' ').any(|one| one == word);
        Asked {
            name: has("name"),
            code: has("code"),
            hidden: has("hidden"),
            corner: text.split(' ').find_map(Corner::parse).unwrap_or_default(),
        }
    }

    pub fn any(self) -> bool {
        self.seen() || self.hidden
    }

    /// Whether something is written that everyone sees.
    pub fn seen(self) -> bool {
        self.name || self.code
    }
}

/// What is asked, drawn: `fonts` is any widget. The names are the one typed,
/// and those the photos hold.
fn drawn(
    fonts: &impl IsA<gtk::Widget>,
    asked: Asked,
    typed: &str,
    found: &[&str],
) -> Result<Option<Marks>, String> {
    if !asked.any() {
        return Ok(None);
    }
    heading::add_fonts(fonts)?;
    let name = |author: &str| match asked.code {
        true => letters(fonts, &format!("{author} · ")),
        false => letters(fonts, author),
    };
    let typed = Some(typed).filter(|typed| !typed.is_empty());
    // Nothing is typed yet: the window says that a name is needed.
    let names = match asked.name && (typed.is_some() || !found.is_empty()) {
        true => Some(Names {
            found: (found.iter())
                .map(|author| Ok((author.to_string(), name(author)?)))
                .collect::<Result<_, String>>()?,
            typed: typed.map(name).transpose()?,
        }),
        false => None,
    };
    let each = || {
        CODE_LETTERS
            .chars()
            .map(|letter| letters(fonts, &letter.to_string()))
            .collect()
    };
    Ok(Some(Marks {
        corner: asked.corner,
        names,
        letters: asked.code.then(each).transpose()?,
        hidden: asked.hidden,
    }))
}

/// Draws letters on a line, for how much of each pixel they cover.
fn letters(fonts: &impl IsA<gtk::Widget>, text: &str) -> Result<Drawn, String> {
    let line = fonts.create_pango_layout(Some(text));
    let mut font = pango::FontDescription::from_string(heading::FONT);
    font.set_weight(pango::Weight::Semibold);
    font.set_absolute_size(LETTER_SIZE * f64::from(pango::SCALE));
    line.set_font_description(Some(&font));
    line.set_single_paragraph_mode(true);
    let wide = line.pixel_size().0;
    let snapshot = gtk::Snapshot::new();
    let top = BASELINE - f64::from(line.baseline()) / f64::from(pango::SCALE);
    snapshot.translate(&graphene::Point::new(0.0, top as f32));
    snapshot.append_layout(&line, &gdk::RGBA::WHITE);
    let failed = |error: cairo::Error| error.to_string();
    let mut surface =
        cairo::ImageSurface::create(cairo::Format::A8, wide, LETTER_ROOM as i32).map_err(failed)?;
    if let Some(node) = snapshot.to_node() {
        node.draw(&cairo::Context::new(&surface).map_err(failed)?);
    }
    let stride = surface.stride() as usize;
    let bytes = surface.data().map_err(|error| error.to_string())?;
    Ok(Drawn {
        width: wide as u32,
        height: LETTER_ROOM,
        covered: bytes
            .chunks(stride)
            .flat_map(|row| &row[..wide as usize])
            .copied()
            .collect(),
    })
}

fn corner_names() -> [String; 4] {
    Corner::ALL.map(|corner| match corner {
        Corner::TopLeft => tr("Top left"),
        Corner::TopRight => tr("Top right"),
        Corner::BottomLeft => tr("Bottom left"),
        Corner::BottomRight => tr("Bottom right"),
    })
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

/// The list of the corners the marks go in.
pub fn corner_list(chosen: Corner) -> gtk::DropDown {
    let names = corner_names();
    let list = gtk::DropDown::from_strings(&names.each_ref().map(String::as_str));
    list.set_tooltip_text(Some(&tr(
        "Choose the corner where they hide nothing important",
    )));
    let at = Corner::ALL.iter().position(|corner| *corner == chosen);
    list.set_selected(at.unwrap_or_default() as u32);
    list
}

pub fn corner_in(list: &gtk::DropDown) -> Corner {
    Corner::ALL
        .get(list.selected() as usize)
        .copied()
        .unwrap_or_default()
}

pub fn name_tooltip() -> String {
    tr(
        "Copied from site to site, a photo often loses what is written in its file. A name on the picture itself stays: people still know who took it",
    )
}

pub fn code_tooltip() -> String {
    tr(
        "When you find a copy of your photo somewhere, its code tells which share it comes from. Useful when you share the same photo in several places, or with several people",
    )
}

pub fn hidden_tooltip() -> String {
    tr(
        "Also tells where a copy of your photo comes from. Choose it when you do not want letters on the picture, or when somebody could cut them off",
    )
}

/// What the hidden code is for.
pub fn hidden_note() -> String {
    tr(
        "The hidden code changes the photo too little to be seen. rangée finds it again in most copies, even smaller, cut or taken as a screenshot: in the menu, choose “Where does this copy come from?”.",
    )
}

/// What the code is for.
pub fn code_note() -> String {
    tr(
        "The code is a few letters, such as R7K2, never the same twice. It is kept with the photo, beside the place it was shared to: when you find a copy elsewhere, choose “Where does this copy come from?” in the menu and type its code.",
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
    name: gtk::CheckButton,
    code: gtk::CheckButton,
    hidden: gtk::CheckButton,
    corner: gtk::DropDown,
    largest: LargestSize,
    quality: gtk::SpinButton,
    /// What is said of the copies, when there is something to say.
    copies: Option<gtk::Label>,
    /// What is only there with marks.
    marked: gtk::Box,
    tried: gtk::Picture,
    problem: gtk::Label,
    photos: Vec<(PathBuf, String)>,
    /// Which of the photos the marks are tried on, and its picture.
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
        let tick = |words: &str, on: bool, tooltip: &str| {
            let tick = gtk::CheckButton::with_label(words);
            tick.set_active(on);
            tick.set_tooltip_text(Some(tooltip));
            root.append(&tick);
            tick
        };
        let asked = proposed.marks;
        let name = tick(&tr("Your name on the photo"), asked.name, &name_tooltip());
        let code = tick(&tr("A code on the photo"), asked.code, &code_tooltip());
        let hidden = tick(
            &tr("A hidden code in the photo"),
            asked.hidden,
            &hidden_tooltip(),
        );
        let hidden_said = setting_note(&hidden_note());
        hidden
            .bind_property("active", &hidden_said, "visible")
            .sync_create()
            .build();
        root.append(&hidden_said);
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

        let marked = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let corner = corner_list(asked.corner);
        marked.append(&line(&tr("Corner"), &corner));
        let tried = gtk::Picture::new();
        tried.set_content_fit(gtk::ContentFit::Contain);
        tried.set_size_request(-1, TRIED_HEIGHT);
        tried.set_hexpand(true);
        tried.set_tooltip_text(Some(&tr("The photo as it will be shared")));
        let room = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let before = small_button(
            "go-previous-symbolic",
            &tr("Show the marks on the photo before"),
        );
        let after = small_button("go-next-symbolic", &tr("Show the marks on the next photo"));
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
        let code_said = setting_note(&code_note());
        code.bind_property("active", &code_said, "visible")
            .sync_create()
            .build();
        marked.append(&code_said);
        root.append(&marked);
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
            name,
            code,
            hidden,
            corner,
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
        self.name.is_active() || licence_in(&self.licence).is_some()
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
            name: self.name.is_active(),
            code: self.code.is_active(),
            hidden: self.hidden.is_active(),
            corner: corner_in(&self.corner),
        }
    }

    fn typed(&self) -> String {
        self.author.text().trim().to_string()
    }

    /// Shows the fields there is a use for, and the photo with its marks.
    fn show(self: &Rc<Self>) {
        let asked = self.asked();
        self.show_names();
        self.marked.set_visible(asked.seen());
        if let Some(copies) = &self.copies {
            copies.set_visible(self.makes_copies());
            // The files themselves go as they are.
            self.quality.set_sensitive(self.makes_copies());
        }
        if !asked.seen() {
            return;
        }
        let Some(picture) = self.picture.borrow().clone() else {
            return self.read_picture();
        };
        let authors = self.authors.borrow();
        let known = authors.as_ref().and_then(|authors| authors.as_ref().ok());
        let author = known.and_then(|known| known.0.get(self.shown.get())?.as_deref());
        // No name is shown before it is known whose it is.
        let asked = Asked {
            name: asked.name && known.is_some(),
            ..asked
        };
        let found: Vec<&str> = author.into_iter().collect();
        let tried = drawn(&self.root, asked, &self.typed(), &found).and_then(|marks| match marks {
            Some(marks) => marks.tried_on(picture, EXAMPLE, author),
            None => Ok(picture),
        });
        self.say(tried.as_ref().err());
        let shown = tried.ok().map(|picture| {
            gdk::MemoryTexture::new(
                picture.width as i32,
                picture.height as i32,
                gdk::MemoryFormat::R8g8b8,
                &glib::Bytes::from_owned(picture.rgb),
                picture.width as usize * 3,
            )
        });
        self.tried.set_paintable(shown.as_ref());
    }

    fn say(&self, problem: Option<&String>) {
        self.problem.set_visible(problem.is_some());
        self.problem
            .set_text(problem.map_or("", |problem| problem.as_str()));
    }

    /// Reads the photo the marks are tried on, then shows it.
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
        for tick in [&self.name, &self.code, &self.hidden] {
            let ticked = changed.clone();
            tick.connect_toggled(move |_| ticked());
        }
        self.largest.connect_changed(changed.clone());
        let typed = changed.clone();
        self.quality.connect_value_changed(move |_| typed());
        for list in [&self.licence, &self.corner] {
            let chosen = changed.clone();
            list.connect_selected_notify(move |_| chosen());
        }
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

    /// The marks to write on the photos, once they are to be shared: the
    /// name is then kept for the next time.
    pub fn marks(&self, sender: &Sender<Message>) -> Result<Option<Marks>, String> {
        let author = self.typed();
        if self.named.get_visible() && !author.is_empty() {
            post(sender, Message::AuthorUsed(author.clone()));
        }
        match &*self.authors.borrow() {
            Some(Ok(authors)) => drawn(&self.root, self.asked(), &author, &authors.names()),
            // Only when no name is asked: see `why_not`.
            _ => drawn(&self.root, self.asked(), &author, &[]),
        }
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
        if self.name.is_active() {
            return Some(tr("Type your name, to write it on the photo."));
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
        assert!(!Asked::parse("").any());
        for corner in Corner::ALL {
            for ticked in 0..8 {
                let asked = Asked {
                    name: ticked & 1 > 0,
                    code: ticked & 2 > 0,
                    hidden: ticked & 4 > 0,
                    corner,
                };
                assert_eq!(Asked::parse(&asked.to_text()), asked);
            }
        }
    }
}
