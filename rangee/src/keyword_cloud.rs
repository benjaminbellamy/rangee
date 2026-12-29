//! The page of the keywords: every level of their tree in one cloud, the
//! words of many photos written larger, each in the colour of its branch.

use std::cell::RefCell;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::pango;
use gtk::prelude::*;
use rangee_core::keyword_tree::Branch;

use crate::heading::{FONT, add_fonts};
use crate::message::{Message, post};
use crate::place::Place;
use crate::window::Line;

pub const STYLE: &str = "
.cloud button { padding: 0 6px; min-height: 0; line-height: 0.8; }
.cloud-people { color: oklab(from var(--accent-pink) var(--standalone-color-oklab)); }
.cloud-activity { color: oklab(from var(--accent-orange) var(--standalone-color-oklab)); }
.cloud-setting { color: oklab(from var(--accent-teal) var(--standalone-color-oklab)); }
.cloud-nature { color: oklab(from var(--accent-green) var(--standalone-color-oklab)); }
.cloud-object { color: oklab(from var(--accent-blue) var(--standalone-color-oklab)); }
.cloud-building { color: oklab(from var(--accent-slate) var(--standalone-color-oklab)); }
.cloud-brand { color: oklab(from var(--accent-red) var(--standalone-color-oklab)); }
.cloud-look { color: oklab(from var(--accent-yellow) var(--standalone-color-oklab)); }
.cloud-mood { color: oklab(from var(--accent-purple) var(--standalone-color-oklab)); }
";

/// The size of the words of one photo, and of the word of the most photos,
/// against that of the other texts.
const SMALLEST: f64 = 0.9;
const LARGEST: f64 = 2.8;

const MARGIN: i32 = 18;

/// A word of the cloud: a keyword, or a group or a branch of the tree.
#[derive(Debug, Clone, PartialEq)]
struct Word {
    name: String,
    /// The higher in the tree, the heavier.
    weight: pango::Weight,
    photos: u64,
    branch: Branch,
    scale: f64,
    place: Place,
}

/// All the levels of the tree of the keywords, by name, each with its size
/// and its weight. Sizes follow how many times more photos a word has, not how many
/// more: a few words of hundreds of photos would otherwise leave all the
/// others equally small.
fn words(tree: &[Line]) -> Vec<Word> {
    let most = tree.iter().filter_map(|line| line.photos).max();
    let most = (most.unwrap_or(1).max(2) as f64).ln();
    let mut under = Branch::Unsorted;
    let mut words: Vec<Word> = tree
        .iter()
        .filter_map(|line| {
            let place = line.place.clone()?;
            let mut weight = pango::Weight::Light;
            if let Place::KeywordGroup(branch, group) = &place {
                // The keywords of a branch come after it.
                under = *branch;
                weight = match group.as_str() {
                    "" => pango::Weight::Heavy,
                    _ => pango::Weight::Semibold,
                };
            }
            let photos = line.photos.unwrap_or(0);
            Some(Word {
                name: line.label.clone(),
                weight,
                photos,
                branch: under,
                scale: SMALLEST + (LARGEST - SMALLEST) * (photos.max(1) as f64).ln() / most,
                place,
            })
        })
        .collect();
    words.sort_by_key(|word| word.name.to_lowercase());
    words
}

fn colour(branch: Branch) -> &'static str {
    match branch {
        Branch::People => "cloud-people",
        Branch::Activity => "cloud-activity",
        Branch::Setting => "cloud-setting",
        Branch::Nature => "cloud-nature",
        Branch::Object => "cloud-object",
        Branch::Building => "cloud-building",
        Branch::Brand => "cloud-brand",
        Branch::Look => "cloud-look",
        Branch::Mood => "cloud-mood",
        Branch::Unsorted => "dim-label",
    }
}

pub struct KeywordCloud {
    pub root: gtk::ScrolledWindow,
    sender: Sender<Message>,
    note: gtk::Label,
    cloud: adw::WrapBox,
    shown: RefCell<Vec<Word>>,
}

impl KeywordCloud {
    pub fn new(sender: &Sender<Message>) -> KeywordCloud {
        let title = gtk::Label::new(Some(&tr("Keywords")));
        title.set_xalign(0.0);
        title.add_css_class("title-1");
        let note = gtk::Label::new(None);
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        let cloud = adw::WrapBox::new();
        cloud.set_child_spacing(6);
        cloud.set_line_spacing(0);
        cloud.add_css_class("cloud");
        cloud.set_align(0.5);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.set_margin_top(MARGIN);
        page.set_margin_bottom(MARGIN);
        page.set_margin_start(MARGIN);
        page.set_margin_end(MARGIN);
        page.append(&title);
        page.append(&note);
        page.append(&cloud);
        let root = gtk::ScrolledWindow::new();
        root.set_hscrollbar_policy(gtk::PolicyType::Never);
        root.set_vexpand(true);
        root.set_child(Some(&page));
        let page = KeywordCloud {
            root,
            sender: sender.clone(),
            note,
            cloud,
            shown: RefCell::default(),
        };
        if let Err(error) = add_fonts(&page.root) {
            post(sender, Message::Log(error));
        }
        page.tell();
        page
    }

    /// Shows the tree of the keywords of the drive.
    pub fn show(&self, tree: &[Line]) {
        let words = words(tree);
        // Built again only for a change: it would lose the focus.
        if *self.shown.borrow() == words {
            return;
        }
        while let Some(child) = self.cloud.first_child() {
            self.cloud.remove(&child);
        }
        for word in &words {
            self.cloud.append(&self.leading_to(word));
        }
        self.shown.replace(words);
        self.tell();
    }

    fn tell(&self) {
        self.note.set_text(&match self.shown.borrow().is_empty() {
            true => tr("No keyword yet. Type some in the right panel, or let “Analyse” find them."),
            false => tr(
                "The more photos a word has, the larger it is. The heaviest letters are the branches, the lighter ones their groups, the thinnest the keywords. Click one to see its photos. The colours are those of the branches.",
            ),
        });
    }

    fn leading_to(&self, word: &Word) -> gtk::Button {
        let label = gtk::Label::new(Some(&word.name));
        let letters = pango::AttrList::new();
        letters.insert(pango::AttrString::new_family(FONT));
        letters.insert(pango::AttrInt::new_weight(word.weight));
        letters.insert(pango::AttrFloat::new_scale(word.scale));
        label.set_attributes(Some(&letters));
        // One typed very long must not widen the window.
        label.set_ellipsize(pango::EllipsizeMode::End);
        let button = gtk::Button::new();
        button.set_child(Some(&label));
        button.set_valign(gtk::Align::Center);
        button.add_css_class("flat");
        button.add_css_class(colour(word.branch));
        button.set_tooltip_text(Some(
            &ngettext("{} photo", "{} photos", word.photos as u32)
                .replace("{}", &word.photos.to_string()),
        ));
        let (sender, place) = (self.sender.clone(), word.place.clone());
        button.connect_clicked(move |_| post(&sender, Message::GoToKeyword(place.clone())));
        button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(lines: &[(&str, u64, Place)]) -> Vec<Line> {
        lines
            .iter()
            .map(|(name, photos, place)| Line::counted(name.to_string(), *photos, place.clone(), 0))
            .collect()
    }

    fn keyword(word: &str) -> Place {
        Place::Keyword(word.to_string())
    }

    #[test]
    fn every_level_is_there_by_name_and_says_which_it_is() {
        let group = |name: &str| Place::KeywordGroup(Branch::Object, name.to_string());
        let words = words(&tree(&[
            ("Object", 9, group("")),
            ("Furniture", 5, group("Furniture")),
            ("chair", 5, keyword("chair")),
            ("Mood", 2, Place::KeywordGroup(Branch::Mood, String::new())),
            ("joy", 2, keyword("joy")),
        ]));
        let shown: Vec<(&str, Branch, pango::Weight)> = words
            .iter()
            .map(|word| (word.name.as_str(), word.branch, word.weight))
            .collect();
        assert_eq!(
            shown,
            [
                ("chair", Branch::Object, pango::Weight::Light),
                ("Furniture", Branch::Object, pango::Weight::Semibold),
                ("joy", Branch::Mood, pango::Weight::Light),
                ("Mood", Branch::Mood, pango::Weight::Heavy),
                ("Object", Branch::Object, pango::Weight::Heavy),
            ]
        );
    }

    #[test]
    fn the_words_grow_with_their_photos() {
        let words = words(&tree(&[
            ("antler", 100, keyword("antler")),
            ("belt", 1, keyword("belt")),
            ("shirt", 10, keyword("shirt")),
        ]));
        let scales: Vec<f64> = words.iter().map(|word| word.scale).collect();
        assert!((scales[0] - LARGEST).abs() < 1e-9);
        assert_eq!(scales[1], SMALLEST);
        // Ten times more than one, ten times fewer than the other: halfway.
        assert!((scales[2] - (SMALLEST + LARGEST) / 2.0).abs() < 1e-9);
    }

    #[test]
    fn words_of_one_photo_each_are_all_small() {
        let words = words(&tree(&[
            ("belt", 1, keyword("belt")),
            ("shirt", 1, keyword("shirt")),
        ]));
        assert!(words.iter().all(|word| word.scale == SMALLEST));
    }
}
