//! The button that filters the photos of a page, and its panel.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use rangee_core::filter::{Filter, Rated, toggle};
use rangee_core::xmp::{Label, MOST_STARS};

use crate::album_order::plain;
use crate::button_face;
use crate::message::{Message, post};
use crate::rating::label_class;

/// A line of a tree of keywords or people: a branch, a group, or one of
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branching {
    pub name: String,
    /// The keywords or people it stands for, as a filter writes them.
    pub words: BTreeSet<String>,
    pub under: Vec<Branching>,
}

/// What the photos of a page were taken with, what they show and who.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offered {
    /// `None` for photos that do not say.
    pub cameras: Vec<Option<String>>,
    pub lenses: Vec<Option<String>>,
    /// Whether some probably name the wrong lens.
    pub lens_doubted: bool,
    pub keywords: Vec<Branching>,
    pub people: Vec<String>,
}

pub struct FilterPanel {
    pub button: gtk::MenuButton,
    pub clear: gtk::Button,
    inside: gtk::Box,
    sender: Sender<Message>,
    offered: RefCell<Option<Offered>>,
    /// The filter the panel shows, changed by its controls.
    shown: Rc<RefCell<Filter>>,
}

/// What a control of the panel does to the filter.
type Change = Box<dyn Fn(&mut Filter)>;

/// The part of a filter that is a rating.
type RatingOf = fn(&mut Filter) -> &mut Option<Rated>;

/// The part of a filter that is some words: keywords, or people.
type WordsOf = fn(&mut Filter) -> &mut BTreeSet<String>;

/// The most people listed under one line.
const PEOPLE_TOGETHER: usize = 10;

/// The people by name, in groups when they are many. A group is named by the
/// first letters of its first person and of its last.
fn people_tree(people: &[String]) -> Vec<Branching> {
    let mut people = people.to_vec();
    people.sort_by_cached_key(|name| plain(name));
    let lines: Vec<Branching> = people
        .into_iter()
        .map(|name| Branching {
            words: BTreeSet::from([name.clone()]),
            name,
            under: Vec::new(),
        })
        .collect();
    if lines.len() <= PEOPLE_TOGETHER {
        return lines;
    }
    let letters = |line: &Branching| {
        let first: String = line.name.chars().take(3).collect();
        first.trim_end().to_uppercase()
    };
    // As even as can be: not one person alone in the last group.
    let groups = lines.len().div_ceil(PEOPLE_TOGETHER);
    (0..groups)
        .map(|group| {
            let ends = [group, group + 1].map(|at| at * lines.len() / groups);
            let under = &lines[ends[0]..ends[1]];
            let [first, last] = [&under[0], &under[under.len() - 1]].map(letters);
            Branching {
                name: match first == last {
                    true => first,
                    false => format!("{first}…{last}"),
                },
                words: under.iter().flat_map(|line| line.words.clone()).collect(),
                under: under.to_vec(),
            }
        })
        .collect()
}

/// A box of a tree, with the keywords or people it stands for.
type TreeBox = (gtk::CheckButton, BTreeSet<String>);

/// The boxes of a tree of keywords or people made so far.
/// Ticking one changes those above and under it.
#[derive(Clone)]
struct TreeBoxes {
    sender: Sender<Message>,
    shown: Rc<RefCell<Filter>>,
    part: WordsOf,
    tooltip: String,
    made: Rc<RefCell<Vec<TreeBox>>>,
    /// Set while the boxes follow the filter: they then change nothing.
    following: Rc<Cell<bool>>,
}

impl TreeBoxes {
    /// Has every box tell whether all, some or none of what it stands for is
    /// asked for.
    fn follow(&self) {
        self.following.set(true);
        let mut filter = self.shown.borrow().clone();
        let chosen = (self.part)(&mut filter);
        for (check, words) in self.made.borrow().iter() {
            let asked = words.intersection(chosen).count();
            check.set_inconsistent(asked > 0 && asked < words.len());
            check.set_active(asked == words.len());
        }
        self.following.set(false);
    }

    fn toggled(&self, words: &BTreeSet<String>) {
        if self.following.get() {
            return;
        }
        let mut filter = self.shown.borrow().clone();
        let chosen = (self.part)(&mut filter);
        if words.is_subset(chosen) {
            chosen.retain(|word| !words.contains(word));
        } else {
            chosen.extend(words.iter().cloned());
        }
        self.shown.replace(filter.clone());
        self.follow();
        post(&self.sender, Message::FilterChosen(filter));
    }

    /// The lines of a level of the tree. Those under one are made when it
    /// is first opened: a drive has thousands of keywords.
    fn level(&self, lines: &[Branching], inside: &gtk::Box) {
        let is_plain = lines.iter().all(|line| line.under.is_empty());
        for line in lines {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            let arrow = gtk::ToggleButton::new();
            arrow.set_icon_name("pan-end-symbolic");
            arrow.add_css_class("flat");
            arrow.add_css_class("tree-arrow");
            arrow.set_tooltip_text(Some(&tr("Show or hide what is under it")));
            // It keeps its room, for the names to be aligned, but in a plain
            // list.
            if line.under.is_empty() {
                arrow.set_opacity(0.0);
                arrow.set_sensitive(false);
                arrow.set_visible(!is_plain);
            }
            row.append(&arrow);
            let check = box_named(&line.name, &self.tooltip);
            let (boxes, words) = (self.clone(), line.words.clone());
            self.made
                .borrow_mut()
                .push((check.clone(), line.words.clone()));
            check.connect_toggled(move |_| boxes.toggled(&words));
            row.append(&check);
            inside.append(&row);
            let below = gtk::Box::new(gtk::Orientation::Vertical, 2);
            below.set_margin_start(18);
            below.set_visible(false);
            inside.append(&below);
            let (boxes, under) = (self.clone(), line.under.clone());
            arrow.connect_toggled(move |arrow| {
                if below.first_child().is_none() {
                    boxes.level(&under, &below);
                    boxes.follow();
                }
                below.set_visible(arrow.is_active());
                arrow.set_icon_name(match arrow.is_active() {
                    true => "pan-down-symbolic",
                    false => "pan-end-symbolic",
                });
            });
        }
    }
}

/// A box to tick, with its name.
fn box_named(name: &str, tooltip: &str) -> gtk::CheckButton {
    let label = gtk::Label::new(Some(name));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(36);
    label.set_xalign(0.0);
    let check = gtk::CheckButton::new();
    check.set_child(Some(&label));
    check.set_tooltip_text(Some(tooltip));
    check
}

/// What is written on the button of so many stars or more.
fn or_more(stars: u8) -> String {
    let more = if stars == MOST_STARS { "" } else { "+" };
    format!("{stars}{more}")
}

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    label
}

impl FilterPanel {
    pub fn new(sender: &Sender<Message>) -> FilterPanel {
        let button = gtk::MenuButton::new();
        button_face::dress_menu(&button, "rangee-filter-symbolic", &tr("Filter"));
        button.set_always_show_arrow(true);
        let only = tr(
            "Show only some photos of this page, by rating, label, camera, lens, keyword or person",
        );
        button.set_tooltip_text(Some(&button_face::tooltip_with_key(&only, "f")));
        let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inside.set_margin_top(6);
        inside.set_margin_bottom(6);
        inside.set_margin_start(6);
        inside.set_margin_end(6);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .propagate_natural_width(true)
            .max_content_height(640)
            .child(&inside)
            .build();
        let popover = gtk::Popover::new();
        popover.set_child(Some(&scroller));
        button.set_popover(Some(&popover));
        let clear = gtk::Button::new();
        button_face::dress(&clear, "edit-clear-symbolic", &tr("Clear the filter"));
        let every = tr("Show every photo of this page again");
        clear.set_tooltip_text(Some(&button_face::tooltip_with_key(&every, "<Shift>f")));
        clear.set_visible(false);
        let cleared = sender.clone();
        clear.connect_clicked(move |_| post(&cleared, Message::FilterChosen(Filter::default())));
        FilterPanel {
            button,
            clear,
            inside,
            sender: sender.clone(),
            offered: RefCell::default(),
            shown: Rc::default(),
        }
    }

    /// Shows the filter in use on a page, and what can be asked for there.
    /// The controls are made again only when they no longer tell the
    /// truth: not under the pointer that has just clicked one.
    pub fn show(&self, offered: Offered, filter: &Filter) {
        let on = !filter.is_empty();
        self.clear.set_visible(on);
        if on {
            self.button.add_css_class("suggested-action");
        } else {
            self.button.remove_css_class("suggested-action");
        }
        if *self.shown.borrow() == *filter && self.offered.borrow().as_ref() == Some(&offered) {
            return;
        }
        self.shown.replace(filter.clone());
        while let Some(child) = self.inside.first_child() {
            self.inside.remove(&child);
        }
        self.add_ratings(filter);
        self.add_ratings_by_rangee(filter);
        self.add_labels(filter);
        if !offered.cameras.is_empty() {
            self.inside.append(&heading(&tr("Camera")));
        }
        for camera in &offered.cameras {
            let name = camera.clone().unwrap_or_else(|| tr("Unknown camera"));
            let camera = camera.clone();
            self.add_box(
                &name,
                &tr("To see only the photos of one camera, when several people or devices took photos"),
                filter.cameras.contains(&camera),
                Box::new(move |filter| toggle(&mut filter.cameras, camera.clone())),
            );
        }
        if !offered.lenses.is_empty() {
            self.inside.append(&heading(&tr("Lens")));
        }
        for lens in &offered.lenses {
            let name = lens.clone().unwrap_or_else(|| tr("Unknown lens"));
            let lens = lens.clone();
            self.add_box(
                &name,
                &tr("To see what you do with a lens, or to find a photo when you remember which lens you used"),
                filter.lenses.contains(&lens),
                Box::new(move |filter| toggle(&mut filter.lenses, lens.clone())),
            );
        }
        // Still there to be unticked once no photo of the page is.
        if offered.lens_doubted || filter.lens_doubted {
            self.add_box(
                &tr("Probably wrong lens"),
                &tr("A manual lens does not tell its name: the camera then writes a wrong one. This shows the photos to correct"),
                filter.lens_doubted,
                Box::new(|filter| filter.lens_doubted = !filter.lens_doubted),
            );
        }
        if !offered.keywords.is_empty() {
            self.inside.append(&heading(&tr("Keywords")));
            let about = tr("To find photos by what they show");
            self.add_tree(&offered.keywords, &about, |filter| &mut filter.keywords);
        }
        if !offered.people.is_empty() {
            self.inside.append(&heading(&tr("Person")));
            let about = tr("To find the photos of somebody among all the others");
            self.add_tree(&people_tree(&offered.people), &about, |filter| {
                &mut filter.people
            });
        }
        self.offered.replace(Some(offered));
    }

    fn add_tree(&self, lines: &[Branching], tooltip: &str, part: WordsOf) {
        let tree = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let boxes = TreeBoxes {
            sender: self.sender.clone(),
            shown: self.shown.clone(),
            part,
            tooltip: tooltip.to_string(),
            made: Rc::default(),
            following: Rc::default(),
        };
        boxes.level(lines, &tree);
        boxes.follow();
        self.inside.append(&tree);
    }

    /// Changes the filter, and has the page follow.
    fn changing(&self, change: Change) -> impl Fn() + 'static {
        let (sender, shown) = (self.sender.clone(), self.shown.clone());
        move || {
            change(&mut shown.borrow_mut());
            let filter = shown.borrow().clone();
            post(&sender, Message::FilterChosen(filter));
        }
    }

    fn add_ratings(&self, filter: &Filter) {
        let mut choices = vec![
            (None, tr("Any"), tr("Whatever your rating")),
            (
                Some(Rated::Not),
                tr("None"),
                tr("Photos you have not rated"),
            ),
        ];
        choices.extend((1..=MOST_STARS).map(|stars| {
            let tooltip = if stars == MOST_STARS {
                tr("Photos you gave five hearts")
            } else {
                ngettext(
                    "Photos you gave {} heart or more",
                    "Photos you gave {} hearts or more",
                    u32::from(stars),
                )
                .replace("{}", &stars.to_string())
            };
            (Some(Rated::AtLeast(stars)), or_more(stars), tooltip)
        }));
        self.add_choices(&tr("Your rating"), choices, filter, |filter| {
            &mut filter.rated
        });
    }

    fn add_ratings_by_rangee(&self, filter: &Filter) {
        let mut choices = vec![
            (None, tr("Any"), tr("Whatever the automatic rating")),
            (
                Some(Rated::Not),
                tr("None"),
                tr("Photos rangée has not rated"),
            ),
        ];
        choices.extend((1..=MOST_STARS).map(|stars| {
            let tooltip = if stars == MOST_STARS {
                tr("Photos rangée gave five sparkles")
            } else {
                ngettext(
                    "Photos rangée gave {} sparkle or more",
                    "Photos rangée gave {} sparkles or more",
                    u32::from(stars),
                )
                .replace("{}", &stars.to_string())
            };
            (Some(Rated::AtLeast(stars)), or_more(stars), tooltip)
        }));
        self.add_choices(&tr("Automatic rating"), choices, filter, |filter| {
            &mut filter.rated_by_rangee
        });
    }

    /// Adds buttons of which one is pressed: each a rating, what is written
    /// on it and its tooltip.
    fn add_choices(
        &self,
        title: &str,
        choices: Vec<(Option<Rated>, String, String)>,
        filter: &Filter,
        rating: RatingOf,
    ) {
        self.inside.append(&heading(title));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("linked");
        let chosen = *rating(&mut filter.clone());
        let mut first: Option<gtk::ToggleButton> = None;
        for (rated, text, tooltip) in choices {
            let button = gtk::ToggleButton::with_label(&text);
            button.set_tooltip_text(Some(&tooltip));
            button.set_group(first.as_ref());
            button.set_active(chosen == rated);
            first.get_or_insert_with(|| button.clone());
            let changed = self.changing(Box::new(move |filter| *rating(filter) = rated));
            // The one that is let go says nothing: the one pressed does.
            button.connect_toggled(move |button| {
                if button.is_active() {
                    changed();
                }
            });
            row.append(&button);
        }
        self.inside.append(&row);
    }

    fn add_labels(&self, filter: &Filter) {
        self.inside.append(&heading(&tr("Colour label")));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("label-picker");
        for (label, name) in Label::ALL.into_iter().zip([
            tr("Red"),
            tr("Yellow"),
            tr("Green"),
            tr("Blue"),
            tr("Purple"),
        ]) {
            let colour = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            colour.add_css_class("label-colour");
            colour.add_css_class(label_class(label));
            colour.set_halign(gtk::Align::Center);
            colour.set_valign(gtk::Align::Center);
            let button = gtk::Button::new();
            button.set_child(Some(&colour));
            button.add_css_class("flat");
            button.set_tooltip_text(Some(&name));
            button.update_property(&[gtk::accessible::Property::Label(&name)]);
            let on = Rc::new(Cell::new(filter.labels.contains(&Some(label))));
            let mark = move |button: &gtk::Button, on: bool| match on {
                true => button.add_css_class("chosen"),
                false => button.remove_css_class("chosen"),
            };
            mark(&button, on.get());
            let changed = self.changing(Box::new(move |filter| {
                toggle(&mut filter.labels, Some(label))
            }));
            button.connect_clicked(move |button| {
                on.set(!on.get());
                mark(button, on.get());
                changed();
            });
            row.append(&button);
        }
        self.inside.append(&row);
        self.add_box(
            &tr("No label"),
            &tr("Show the photos without a colour label"),
            filter.labels.contains(&None),
            Box::new(|filter| toggle(&mut filter.labels, None)),
        );
    }

    fn add_box(&self, name: &str, tooltip: &str, ticked: bool, change: Change) {
        let check = box_named(name, tooltip);
        check.set_active(ticked);
        let changed = self.changing(change);
        check.connect_toggled(move |_| changed());
        self.inside.append(&check);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn few_people_are_listed_as_they_are() {
        let lines = people_tree(&people(&["Zoé", "Élodie", "Bob"]));
        let names: Vec<&str> = lines.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["Bob", "Élodie", "Zoé"]);
        assert!(lines.iter().all(|line| line.under.is_empty()));
    }

    #[test]
    fn many_people_are_in_groups_of_ten_at_most_named_by_their_first_letters() {
        let mut names = people(&[
            "Benoît", "Bo", "Chantal", "Carl", "Chloé", "Dan", "Eva", "Fred", "Gaëlle", "Hugo",
            "Manon",
        ]);
        let lines = people_tree(&names);
        let told: Vec<(&str, usize)> = lines
            .iter()
            .map(|line| (line.name.as_str(), line.under.len()))
            .collect();
        assert_eq!(told, [("BEN…CHL", 5), ("DAN…MAN", 6)]);
        assert!(lines[0].words.contains("Bo") && !lines[0].words.contains("Dan"));

        // Each is in one group, however many they are.
        names = (0..237).map(|at| format!("Ann {at:03}")).collect();
        let lines = people_tree(&names);
        assert_eq!(lines.len(), 24);
        assert!(lines.iter().all(|line| line.under.len() <= PEOPLE_TOGETHER));
        assert_eq!(
            lines.iter().map(|line| line.words.len()).sum::<usize>(),
            237
        );
        assert_eq!(lines[0].name, "ANN");
    }
}
