//! The title of a slideshow, over the photos that play: heavy letters, and
//! under them a line of light ones made as wide.

use std::cell::{Cell, RefCell};
use std::fs;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango};

/// It comes with rangée; the usual one stands in should it be missing.
pub const FONT: &str = "Montserrat, sans-serif";
const FONT_FILES: [(&str, &[u8]); 3] = [
    (
        "Montserrat-Black.ttf",
        include_bytes!("../data/fonts/Montserrat-Black.ttf"),
    ),
    (
        "Montserrat-SemiBold.ttf",
        include_bytes!("../data/fonts/Montserrat-SemiBold.ttf"),
    ),
    (
        "Montserrat-Light.ttf",
        include_bytes!("../data/fonts/Montserrat-Light.ttf"),
    ),
];
/// How large the letters of the small line are at most, next to those of
/// the title. A short line is spread out rather than made larger.
const LARGEST: f64 = 0.6;
/// And at least: a longer line, as one a model wrote, goes on below.
const SMALLEST: f64 = 0.3;
/// How far apart its letters are at most, next to their size.
const FURTHEST: f64 = 1.2;

/// Has the letters of rangée known to what draws text, that only takes them
/// from files. Once is enough.
pub fn add_fonts(widget: &impl IsA<gtk::Widget>) -> Result<(), String> {
    thread_local! {
        static ADDED: Cell<bool> = const { Cell::new(false) };
    }
    let fonts = widget.pango_context().font_map();
    let Some(fonts) = fonts.filter(|_| !ADDED.get()) else {
        return Ok(());
    };
    let folder = glib::user_cache_dir().join("rangee").join("fonts");
    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for (name, bytes) in FONT_FILES {
        let path = folder.join(name);
        if !fs::read(&path).is_ok_and(|kept| kept == bytes) {
            fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        }
        fonts
            .add_font_file(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    ADDED.set(true);
    Ok(())
}

/// What a memory or a page is called, and when it was.
#[derive(Debug, Clone)]
pub struct Title {
    pub name: String,
    /// Or what a model wrote of it.
    pub when: String,
}

/// The two lines, ready to be drawn, in pixels.
pub struct Lines {
    lines: [pango::Layout; 2],
    pub size: [f64; 2],
}

/// How large the letters of the small line are, and how far apart, for it
/// to be as `wide` as the title. `line` is how wide it is with letters as
/// large as those of the title, that are `large`.
fn as_wide(wide: f64, line: f64, letters: usize, large: f64) -> (f64, f64) {
    let size = large * (wide / line).clamp(SMALLEST, LARGEST);
    let lacking = wide - line * size / large;
    let spaces = letters.saturating_sub(1).max(1) as f64;
    (size, (lacking / spaces).clamp(0.0, size * FURTHEST))
}

impl Lines {
    /// Lays out the title with letters as `large` as that, or smaller when
    /// it would be wider than `most`.
    pub fn new(widget: &impl IsA<gtk::Widget>, title: &Title, large: f64, most: f64) -> Lines {
        let laid = |text: &str, weight, size: f64, apart: f64| {
            let line = widget.create_pango_layout(Some(text));
            let mut font = pango::FontDescription::new();
            font.set_family(FONT);
            font.set_weight(weight);
            font.set_absolute_size(size * f64::from(pango::SCALE));
            line.set_font_description(Some(&font));
            let letters = pango::AttrList::new();
            let apart = (apart * f64::from(pango::SCALE)) as i32;
            letters.insert(pango::AttrInt::new_letter_spacing(apart));
            line.set_attributes(Some(&letters));
            line
        };
        let (heavy, light) = (pango::Weight::Heavy, pango::Weight::Light);
        let wide = |line: &pango::Layout| f64::from(line.pixel_extents().0.width().max(1));
        let whole = wide(&laid(&title.name, heavy, large, 0.0));
        let large = large * (most / whole).min(1.0);
        let name = laid(&title.name, heavy, large, 0.0);
        let line = wide(&laid(&title.when, light, large, 0.0));
        let (size, apart) = as_wide(wide(&name), line, title.when.chars().count(), large);
        let when = laid(&title.when, light, size, apart);
        if wide(&when) > wide(&name) * 1.02 {
            when.set_width(wide(&name) as i32 * pango::SCALE);
            when.set_wrap(pango::WrapMode::WordChar);
        }
        let lines = [name, when];
        let high = lines.each_ref().map(|line| f64::from(line.pixel_size().1));
        Lines {
            size: [
                wide(&lines[0]).max(wide(&lines[1])),
                high.iter().sum::<f64>(),
            ],
            lines,
        }
    }

    /// Draws them with their corner there.
    pub fn draw(&self, snapshot: &gtk::Snapshot, at: [f64; 2]) {
        let mut y = at[1];
        for line in &self.lines {
            // By what is drawn of the first letters: both start at the same
            // place.
            let x = at[0] - f64::from(line.pixel_extents().0.x());
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            snapshot.append_layout(line, &gdk::RGBA::WHITE);
            snapshot.restore();
            y += f64::from(line.pixel_size().1);
        }
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Heading {
        pub title: RefCell<Option<Title>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Heading {
        const NAME: &'static str = "RangeeHeading";
        type Type = super::Heading;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Heading {}

    impl WidgetImpl for Heading {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let title = self.title.borrow();
            let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
            let Some(title) = title.as_ref().filter(|_| width * height > 0.0) else {
                return;
            };
            let (margin, inside) = (0.04 * height, 0.03 * height);
            let lines = Lines::new(&*widget, title, 0.08 * height, width / 2.0);
            // Dark behind the letters: the photo may be white there.
            let [wide, high] = lines.size.map(|side| (side + 2.0 * inside) as f32);
            let behind = graphene::Rect::new(margin as f32, margin as f32, wide, high);
            let rounded = gsk::RoundedRect::from_rect(behind, 0.015 * height as f32);
            snapshot.push_rounded_clip(&rounded);
            snapshot.append_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.45), &behind);
            snapshot.pop();
            lines.draw(snapshot, [margin + inside; 2]);
        }
    }
}

glib::wrapper! {
    /// The title at the top left of the screen.
    pub struct Heading(ObjectSubclass<imp::Heading>) @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Heading {
    pub fn new(title: Title) -> Heading {
        let heading: Heading = glib::Object::new();
        heading.imp().title.replace(Some(title));
        heading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_line_is_as_wide_as_the_title() {
        // A long one is made smaller.
        let (size, apart) = as_wide(300.0, 720.0, 20, 60.0);
        assert!((size - 25.0).abs() < 1e-9 && apart.abs() < 1e-9);
        // Never so small that it cannot be read.
        assert_eq!(as_wide(300.0, 9000.0, 200, 60.0), (18.0, 0.0));
        // A short one is spread out.
        let (size, apart) = as_wide(300.0, 400.0, 11, 60.0);
        assert_eq!((size, apart), (36.0, 6.0));
        // A very short one stays readable, and narrower.
        let (size, apart) = as_wide(900.0, 100.0, 4, 60.0);
        assert!((size - 36.0).abs() < 1e-9 && (apart - 43.2).abs() < 1e-9);
    }
}
