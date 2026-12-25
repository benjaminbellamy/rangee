//! The button that filters the photos of a page, and its panel.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::prelude::*;
use rangee_core::filter::{Filter, Rated, toggle};
use rangee_core::xmp::{Label, MOST_STARS};

use crate::button_face;
use crate::message::{Message, post};
use crate::rating::label_class;

/// The cameras and the people of the photos of a page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offered {
    /// `None` for photos that do not say.
    pub cameras: Vec<Option<String>>,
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
        button.set_tooltip_text(Some(&tr(
            "Show only some photos of this page, by rating, label, camera or person",
        )));
        let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inside.set_margin_top(6);
        inside.set_margin_bottom(6);
        inside.set_margin_start(6);
        inside.set_margin_end(6);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .propagate_natural_width(true)
            .max_content_height(480)
            .child(&inside)
            .build();
        let popover = gtk::Popover::new();
        popover.set_child(Some(&scroller));
        button.set_popover(Some(&popover));
        let clear = gtk::Button::new();
        button_face::dress(&clear, "edit-clear-symbolic", &tr("Clear the filter"));
        clear.set_tooltip_text(Some(&tr("Show every photo of this page again")));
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
        self.add_labels(filter);
        if !offered.cameras.is_empty() {
            self.inside.append(&heading(&tr("Camera")));
        }
        for camera in &offered.cameras {
            let name = camera.clone().unwrap_or_else(|| tr("Unknown camera"));
            let camera = camera.clone();
            self.add_box(
                &name,
                &tr("Show the photos taken with this camera"),
                filter.cameras.contains(&camera),
                Box::new(move |filter| toggle(&mut filter.cameras, camera.clone())),
            );
        }
        if !offered.people.is_empty() {
            self.inside.append(&heading(&tr("Person")));
        }
        for person in &offered.people {
            let name = person.clone();
            self.add_box(
                person,
                &tr("Show the photos of this person"),
                filter.people.contains(person),
                Box::new(move |filter| toggle(&mut filter.people, name.clone())),
            );
        }
        self.offered.replace(Some(offered));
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
        self.inside.append(&heading(&tr("Your rating")));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("linked");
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
                tr("Photos you gave five cameras")
            } else {
                ngettext(
                    "Photos you gave {} camera or more",
                    "Photos you gave {} cameras or more",
                    u32::from(stars),
                )
                .replace("{}", &stars.to_string())
            };
            let more = if stars == MOST_STARS { "" } else { "+" };
            (
                Some(Rated::AtLeast(stars)),
                format!("{stars}{more}"),
                tooltip,
            )
        }));
        let mut first: Option<gtk::ToggleButton> = None;
        for (rated, text, tooltip) in choices {
            let button = gtk::ToggleButton::with_label(&text);
            button.set_tooltip_text(Some(&tooltip));
            button.set_group(first.as_ref());
            button.set_active(filter.rated == rated);
            first.get_or_insert_with(|| button.clone());
            let changed = self.changing(Box::new(move |filter| filter.rated = rated));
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
        let label = gtk::Label::new(Some(name));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_max_width_chars(36);
        label.set_xalign(0.0);
        let check = gtk::CheckButton::new();
        check.set_child(Some(&label));
        check.set_tooltip_text(Some(tooltip));
        check.set_active(ticked);
        let changed = self.changing(change);
        check.connect_toggled(move |_| changed());
        self.inside.append(&check);
    }
}
