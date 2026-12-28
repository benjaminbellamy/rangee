//! The order of the albums in the left panel.

use std::cmp::Ordering;

use chrono::NaiveDate;
use gettextrs::gettext as tr;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;

/// What the albums are sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum By {
    /// The days their photos were taken, under their years.
    #[default]
    Date,
    Name,
    /// How many photos they hold.
    Photos,
}

impl By {
    pub const ALL: [By; 3] = [By::Date, By::Name, By::Photos];

    fn key(self) -> &'static str {
        match self {
            By::Date => "date",
            By::Name => "name",
            By::Photos => "photos",
        }
    }

    fn label(self) -> String {
        match self {
            By::Date => tr("Date"),
            By::Name => tr("Name"),
            By::Photos => tr("Number of photos"),
        }
    }

    /// What going up, then down, means.
    fn ways(self) -> [String; 2] {
        match self {
            By::Date => [tr("Oldest first"), tr("Latest first")],
            By::Name => [tr("From A to Z"), tr("From Z to A")],
            By::Photos => [tr("Fewest photos first"), tr("Most photos first")],
        }
    }

    /// The order this is first shown in: the one most looked for.
    fn usual(self) -> AlbumOrder {
        AlbumOrder {
            by: self,
            down: self != By::Name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlbumOrder {
    pub by: By,
    pub down: bool,
}

impl Default for AlbumOrder {
    fn default() -> AlbumOrder {
        By::default().usual()
    }
}

/// What is known of an album to put it in order.
#[derive(Debug, Clone, Copy, Default)]
pub struct Album<'a> {
    pub name: &'a str,
    pub photos: u64,
    /// The days its first and its last photos were taken.
    pub taken: Option<(NaiveDate, NaiveDate)>,
}

impl AlbumOrder {
    pub fn to_text(self) -> String {
        format!(
            "{} {}",
            self.by.key(),
            if self.down { "down" } else { "up" }
        )
    }

    pub fn from_text(text: &str) -> Option<AlbumOrder> {
        let (by, way) = text.split_once(' ')?;
        Some(AlbumOrder {
            by: By::ALL.into_iter().find(|one| one.key() == by)?,
            down: way == "down",
        })
    }

    /// The same order, the other way round when it goes down.
    pub fn turned(self, order: Ordering) -> Ordering {
        if self.down { order.reverse() } else { order }
    }

    /// Which of two albums comes first. Those that are equal go by name.
    pub fn compare(self, a: Album, b: Album) -> Ordering {
        let names = || plain(a.name).cmp(&plain(b.name));
        match self.by {
            By::Date => self.turned(a.taken.cmp(&b.taken)).then_with(names),
            By::Name => self.turned(names()),
            By::Photos => self.turned(a.photos.cmp(&b.photos)).then_with(names),
        }
    }
}

/// A name as it is put in order: capitals and accents do not count.
fn plain(name: &str) -> String {
    glib::normalize(name, glib::NormalizeMode::All)
        .chars()
        .filter(|c| c.is_ascii() || c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The button that sorts the albums, its menu marking the `order` in use.
/// `chosen` is told of another one.
pub fn button(order: AlbumOrder, chosen: impl Fn(AlbumOrder) + 'static) -> gtk::MenuButton {
    let menu = gio::Menu::new();
    let what = gio::Menu::new();
    for by in By::ALL {
        // The order in use keeps its way: only another one takes its own.
        let to = if by == order.by { order } else { by.usual() };
        what.append(Some(&by.label()), Some(&action(to)));
    }
    menu.append_section(None, &what);
    let way = gio::Menu::new();
    for (label, down) in order.by.ways().into_iter().zip([false, true]) {
        let to = AlbumOrder { down, ..order };
        way.append(Some(&label), Some(&action(to)));
    }
    menu.append_section(None, &way);

    let sort = gio::SimpleAction::new_stateful(
        "by",
        Some(glib::VariantTy::STRING),
        &order.to_text().to_variant(),
    );
    sort.connect_activate(move |_, to| {
        let to = to.and_then(|to| to.get::<String>());
        if let Some(to) = to.as_deref().and_then(AlbumOrder::from_text) {
            chosen(to);
        }
    });
    let actions = gio::SimpleActionGroup::new();
    actions.add_action(&sort);

    let button = gtk::MenuButton::new();
    button.set_icon_name(match order.down {
        true => "view-sort-descending-symbolic",
        false => "view-sort-ascending-symbolic",
    });
    button.set_tooltip_text(Some(&tr("Sort the albums")));
    button.add_css_class("flat");
    button.add_css_class("sort");
    button.set_valign(gtk::Align::Center);
    button.insert_action_group("sort", Some(&actions));
    button.set_menu_model(Some(&menu));
    button
}

fn action(order: AlbumOrder) -> String {
    format!("sort.by::{}", order.to_text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_is_kept_as_text() {
        for by in By::ALL {
            for down in [true, false] {
                let order = AlbumOrder { by, down };
                assert_eq!(AlbumOrder::from_text(&order.to_text()), Some(order));
            }
        }
        assert_eq!(AlbumOrder::from_text("shape up"), None);
        assert_eq!(AlbumOrder::default().to_text(), "date down");
    }

    #[test]
    fn names_go_by_their_letters_whatever_their_capitals_and_accents() {
        let album = |name| Album {
            name,
            ..Album::default()
        };
        let mut names = ["Zoo", "été", "Eva", "ecole", "Concert 2"];
        names.sort_by(|a, b| By::Name.usual().compare(album(a), album(b)));
        assert_eq!(names, ["Concert 2", "ecole", "été", "Eva", "Zoo"]);
    }

    #[test]
    fn albums_that_are_equal_go_by_name_both_ways() {
        let album = |name, photos| Album {
            name,
            photos,
            taken: None,
        };
        let mut albums = [album("b", 1), album("a", 1), album("c", 9)];
        let mut sorted = |down| {
            let order = AlbumOrder {
                by: By::Photos,
                down,
            };
            albums.sort_by(|a, b| order.compare(*a, *b));
            albums.map(|album| album.name)
        };
        assert_eq!(sorted(true), ["c", "a", "b"]);
        assert_eq!(sorted(false), ["a", "b", "c"]);
    }
}
