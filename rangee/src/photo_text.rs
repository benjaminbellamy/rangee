//! The text written on the photos that are shared, as it is chosen, and how
//! it is drawn.

use adw::prelude::*;
use gettextrs::gettext as tr;
use gtk::{cairo, gdk, glib, graphene, pango};
use rangee_core::marks::{Drawn, Placement, Text};

use crate::heading;

/// No more letters than a photo can show on a line.
const MOST_LETTERS: i32 = 80;
/// How large the letters are drawn, larger than on any photo but the largest.
const LETTER_SIZE: f64 = 120.0;
/// Of the width of the photo, in percent.
const SIZES: std::ops::RangeInclusive<u8> = 2..=90;
const OPACITIES: std::ops::RangeInclusive<u8> = 10..=100;
/// What the colour first is once it is no longer automatic.
const FIRST_COLOUR: [u8; 3] = [255; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Empty for none.
    pub text: String,
    pub placement: Placement,
    /// As Pango names it.
    pub font: String,
    /// How wide the text is, in percent of the width of the photo.
    pub size: u8,
    /// `None` for light on dark, and dark on light.
    pub colour: Option<[u8; 3]>,
    /// In percent.
    pub opacity: u8,
}

impl Default for Written {
    fn default() -> Written {
        Written {
            text: String::new(),
            placement: Placement::default(),
            font: "Montserrat SemiBold".to_string(),
            size: 15,
            colour: None,
            opacity: 85,
        }
    }
}

/// What comes before the text where it is kept: it may hold anything.
const TEXT: &str = "\ttext=";

impl Written {
    /// As the settings keep it.
    pub fn to_kept(&self) -> String {
        let colour = self.colour.map_or(String::new(), |[red, green, blue]| {
            format!("\tcolour={red:02x}{green:02x}{blue:02x}")
        });
        format!(
            "{}\tfont={}\tsize={}{colour}\topacity={}{TEXT}{}",
            self.placement.code(),
            self.font,
            self.size,
            self.opacity,
            self.text
        )
    }

    /// `None` for what was kept before a text could be typed.
    pub fn parse(kept: &str) -> Option<Written> {
        let (before, text) = kept.split_once(TEXT)?;
        let usual = Written::default();
        let said = |name: &str| {
            let fields = before.split('\t').filter_map(|field| field.split_once('='));
            fields.into_iter().find(|(key, _)| *key == name)
        };
        let percent = |name: &str, among: std::ops::RangeInclusive<u8>| {
            let (_, value) = said(name)?;
            value.parse().ok().filter(|value| among.contains(value))
        };
        Some(Written {
            text: text.to_string(),
            placement: before
                .split('\t')
                .find_map(Placement::parse)
                .unwrap_or_default(),
            font: said("font").map_or(usual.font, |(_, font)| font.to_string()),
            size: percent("size", SIZES).unwrap_or(usual.size),
            colour: said("colour").and_then(|(_, colour)| {
                let [_, red, green, blue] = u32::from_str_radix(colour, 16).ok()?.to_be_bytes();
                Some([red, green, blue])
            }),
            opacity: percent("opacity", OPACITIES).unwrap_or(usual.opacity),
        })
    }

    /// The text drawn, when there is one: `fonts` is any widget.
    pub fn drawn(&self, fonts: &impl IsA<gtk::Widget>) -> Result<Option<Text>, String> {
        if self.text.is_empty() {
            return Ok(None);
        }
        heading::add_fonts(fonts)?;
        Ok(Some(Text {
            drawn: letters(fonts, &self.text, &self.font)?,
            placement: self.placement,
            size: self.size,
            colour: self.colour,
            opacity: self.opacity,
        }))
    }
}

/// Draws letters on a line, for how much of each pixel they cover.
fn letters(fonts: &impl IsA<gtk::Widget>, text: &str, font: &str) -> Result<Drawn, String> {
    let line = fonts.create_pango_layout(Some(text));
    let mut font = pango::FontDescription::from_string(font);
    font.set_absolute_size(LETTER_SIZE * f64::from(pango::SCALE));
    line.set_font_description(Some(&font));
    line.set_single_paragraph_mode(true);
    // Only what is drawn: the size and the edges are those that are seen.
    let (ink, _) = line.pixel_extents();
    let (wide, tall) = (ink.width(), ink.height());
    if wide <= 0 || tall <= 0 {
        return Ok(Drawn::default());
    }
    let snapshot = gtk::Snapshot::new();
    snapshot.translate(&graphene::Point::new(-ink.x() as f32, -ink.y() as f32));
    snapshot.append_layout(&line, &gdk::RGBA::WHITE);
    let failed = |error: cairo::Error| error.to_string();
    let mut surface = cairo::ImageSurface::create(cairo::Format::A8, wide, tall).map_err(failed)?;
    if let Some(node) = snapshot.to_node() {
        node.draw(&cairo::Context::new(&surface).map_err(failed)?);
    }
    let stride = surface.stride() as usize;
    let bytes = surface.data().map_err(|error| error.to_string())?;
    Ok(Drawn {
        width: wide as u32,
        height: tall as u32,
        covered: bytes
            .chunks(stride)
            .flat_map(|row| &row[..wide as usize])
            .copied()
            .collect(),
    })
}

fn placement_name(placement: Placement) -> String {
    match placement {
        Placement::TopLeft => tr("Top left"),
        Placement::TopCentre => tr("Top centre"),
        Placement::TopRight => tr("Top right"),
        Placement::BottomLeft => tr("Bottom left"),
        Placement::BottomCentre => tr("Bottom centre"),
        Placement::BottomRight => tr("Bottom right"),
    }
}

fn to_rgba([red, green, blue]: [u8; 3]) -> gdk::RGBA {
    let part = |value: u8| f32::from(value) / 255.0;
    gdk::RGBA::new(part(red), part(green), part(blue), 1.0)
}

fn from_rgba(colour: &gdk::RGBA) -> [u8; 3] {
    [colour.red(), colour.green(), colour.blue()].map(|part| (part * 255.0).round() as u8)
}

fn percent_field(value: u8, among: std::ops::RangeInclusive<u8>, tooltip: &str) -> gtk::SpinButton {
    let (least, most) = (f64::from(*among.start()), f64::from(*among.end()));
    let field = gtk::SpinButton::with_range(least, most, 1.0);
    field.set_value(f64::from(value));
    field.set_valign(gtk::Align::Center);
    field.set_tooltip_text(Some(tooltip));
    field
}

/// The fields of the text, and of how it looks.
#[derive(Clone)]
pub struct TextFields {
    pub text: gtk::Entry,
    placement: gtk::DropDown,
    font: gtk::FontDialogButton,
    size: gtk::SpinButton,
    /// Whether the colour is automatic, or chosen.
    colouring: gtk::DropDown,
    colour: gtk::ColorDialogButton,
    opacity: gtk::SpinButton,
    colours: gtk::Box,
}

impl TextFields {
    pub fn new(written: &Written) -> TextFields {
        let text = gtk::Entry::new();
        text.set_text(&written.text);
        text.set_max_length(MOST_LETTERS);
        text.set_valign(gtk::Align::Center);
        text.set_tooltip_text(Some(&tr(
            "For what everybody must read, such as “For Anna”, “Draft” or your name: it stays on the picture when it is copied from site to site. Leave it empty to write nothing",
        )));
        let names = Placement::ALL.map(placement_name);
        let placement = gtk::DropDown::from_strings(&names.each_ref().map(String::as_str));
        placement.set_valign(gtk::Align::Center);
        placement.set_tooltip_text(Some(&tr(
            "Choose the place where the text hides nothing important",
        )));
        let at = Placement::ALL
            .iter()
            .position(|one| *one == written.placement);
        placement.set_selected(at.unwrap_or_default() as u32);

        let font = gtk::FontDialogButton::new(Some(gtk::FontDialog::new()));
        font.set_level(gtk::FontLevel::Face);
        font.set_font_desc(&pango::FontDescription::from_string(&written.font));
        font.set_valign(gtk::Align::Center);
        font.set_tooltip_text(Some(&tr(
            "To give all your photos the same look, such as the one of your website",
        )));
        let size = percent_field(
            written.size,
            SIZES,
            &tr("Larger is easier to read, and harder to cut off. Smaller hides less of the photo"),
        );
        let opacity = percent_field(
            written.opacity,
            OPACITIES,
            &tr("Lower it to let the photo show through the letters"),
        );
        let why = tr(
            "Automatic is light on a dark photo and dark on a light one: it can always be read. Choose a colour to always have the same",
        );
        let colouring = gtk::DropDown::from_strings(&[&tr("Automatic"), &tr("Chosen")]);
        colouring.set_valign(gtk::Align::Center);
        colouring.set_tooltip_text(Some(&why));
        colouring.set_selected(u32::from(written.colour.is_some()));
        let colour = gtk::ColorDialogButton::new(Some(
            gtk::ColorDialog::builder().with_alpha(false).build(),
        ));
        colour.set_rgba(&to_rgba(written.colour.unwrap_or(FIRST_COLOUR)));
        colour.set_valign(gtk::Align::Center);
        colour.set_tooltip_text(Some(&why));
        colouring
            .bind_property("selected", &colour, "visible")
            .transform_to(|_, at: u32| Some(at == 1))
            .sync_create()
            .build();
        let colours = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        colours.append(&colour);
        colours.append(&colouring);
        let fields = TextFields {
            text,
            placement,
            font,
            size,
            colouring,
            colour,
            opacity,
            colours,
        };
        for (_, control) in fields.look() {
            fields
                .text
                .bind_property("text", &control, "sensitive")
                .transform_to(|_, text: glib::GString| Some(!text.trim().is_empty()))
                .sync_create()
                .build();
        }
        fields
    }

    /// The fields of how the text looks, with their names.
    pub fn look(&self) -> [(String, gtk::Widget); 5] {
        [
            (tr("Position"), self.placement.clone().upcast()),
            (tr("Font"), self.font.clone().upcast()),
            (tr("Size (% of the width)"), self.size.clone().upcast()),
            (tr("Colour"), self.colours.clone().upcast()),
            (tr("Opacity (%)"), self.opacity.clone().upcast()),
        ]
    }

    pub fn chosen(&self) -> Written {
        let font = self.font.font_desc().map(|mut font| {
            font.unset_fields(pango::FontMask::SIZE);
            font.to_string()
        });
        Written {
            text: self.text.text().trim().to_string(),
            placement: Placement::ALL
                .get(self.placement.selected() as usize)
                .copied()
                .unwrap_or_default(),
            font: font.unwrap_or_else(|| Written::default().font),
            size: self.size.value() as u8,
            colour: (self.colouring.selected() == 1).then(|| from_rgba(&self.colour.rgba())),
            opacity: self.opacity.value() as u8,
        }
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        let typed = changed.clone();
        self.text.connect_changed(move |_| typed());
        for list in [&self.placement, &self.colouring] {
            let chosen = changed.clone();
            list.connect_selected_notify(move |_| chosen());
        }
        for number in [&self.size, &self.opacity] {
            let set = changed.clone();
            number.connect_value_changed(move |_| set());
        }
        let chosen = changed.clone();
        self.font.connect_font_desc_notify(move |_| chosen());
        self.colour.connect_rgba_notify(move |_| changed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_kept_with_how_it_looks_whatever_it_says() {
        for placement in Placement::ALL {
            for text in ["", "For Anna", "size=3\ttext= top-left"] {
                for colour in [None, Some([0, 127, 255])] {
                    let written = Written {
                        text: text.to_string(),
                        placement,
                        font: "DejaVu Sans Bold Italic".to_string(),
                        size: 40,
                        colour,
                        opacity: 30,
                    };
                    assert_eq!(Written::parse(&written.to_kept()), Some(written));
                }
            }
        }
        assert_eq!(Written::parse("bottom-right name"), None);
        let odd = Written::parse("size=0\topacity=900\tcolour=x\ttext=A").unwrap();
        let usual = Written {
            text: "A".to_string(),
            ..Written::default()
        };
        assert_eq!(odd, usual);
    }

    #[test]
    fn a_colour_is_the_same_once_shown() {
        for colour in [[0, 1, 2], [127, 128, 129], [253, 254, 255]] {
            assert_eq!(from_rgba(&to_rgba(colour)), colour);
        }
    }
}
