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
/// The same for a line that may be wider than the title.
const READABLE: f64 = 0.5;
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
    centred: bool,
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

/// How large the letters of a line are that is wider than the title above
/// it: `size` would make it as wide, which is too small for a long one.
fn wider(size: f64, line: f64, large: f64, most: f64) -> f64 {
    let readable = (large * READABLE).min(large * most / line);
    size.max(readable)
}

impl Lines {
    /// Lays out the title with letters as `large` as that, or smaller when
    /// it would be wider than `most`.
    pub fn new(widget: &impl IsA<gtk::Widget>, title: &Title, large: f64, most: f64) -> Lines {
        Lines::laid(widget, title, large, most, false)
    }

    /// The same, with the small line in the middle below the title: a long
    /// one may then be wider than it.
    pub fn centred(widget: &impl IsA<gtk::Widget>, title: &Title, large: f64, most: f64) -> Lines {
        Lines::laid(widget, title, large, most, true)
    }

    fn laid(
        widget: &impl IsA<gtk::Widget>,
        title: &Title,
        large: f64,
        most: f64,
        centred: bool,
    ) -> Lines {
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
        let (size, room) = match centred {
            true => (wider(size, line, large, most), most),
            false => (size, wide(&name)),
        };
        let when = laid(&title.when, light, size, apart);
        if wide(&when) > room * 1.02 {
            when.set_width(room as i32 * pango::SCALE);
            when.set_wrap(pango::WrapMode::WordChar);
            if centred {
                when.set_alignment(pango::Alignment::Center);
            }
        }
        let lines = [name, when];
        // A line without a letter has a height all the same.
        let high = lines.each_ref().map(|line| match line.text().is_empty() {
            true => 0.0,
            false => f64::from(line.pixel_size().1),
        });
        Lines {
            size: [
                wide(&lines[0]).max(wide(&lines[1])),
                high.iter().sum::<f64>(),
            ],
            lines,
            centred,
        }
    }

    /// Draws them with their corner there, in the colour `letters`.
    pub fn draw(&self, snapshot: &gtk::Snapshot, at: [f64; 2], letters: &gdk::RGBA) {
        let mut y = at[1];
        for line in &self.lines {
            // By what is drawn of the letters, for both to start at the same
            // place, or to have the same middle.
            let drawn = line.pixel_extents().0;
            let aside = match self.centred {
                true => (self.size[0] - f64::from(drawn.width())) / 2.0,
                false => 0.0,
            };
            let x = at[0] + aside - f64::from(drawn.x());
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            snapshot.append_layout(line, letters);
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
            lines.draw(snapshot, [margin + inside; 2], &gdk::RGBA::WHITE);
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

    #[test]
    fn a_long_line_in_the_middle_is_wider_than_the_title_rather_than_too_small() {
        // As wide as the title, its letters would be a third of its size.
        assert_eq!(wider(20.0, 900.0, 60.0, 2000.0), 60.0 * READABLE);
        // There is not always the room for more.
        assert_eq!(wider(20.0, 900.0, 60.0, 375.0), 25.0);
        // One that is large enough stays.
        assert_eq!(wider(45.0, 400.0, 60.0, 2000.0), 45.0);
    }
}
