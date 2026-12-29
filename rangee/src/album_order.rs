//! The order of the albums, and of the dates, in the left panel.

use std::cmp::Ordering;

use chrono::NaiveDate;
use gettextrs::gettext as tr;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use rangee_core::library_db::Stars;

/// What the albums are sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum By {
    /// The days their photos were taken, under their years.
    #[default]
    Date,
    Name,
    /// How many photos they hold.
    Photos,
    /// The average of what the user gave their photos. The stars rangée gives
    /// by itself cannot be used: they compare the photos of one album, whose
    /// average is then about the same as that of any other.
    Given,
}

impl By {
    pub const ALL: [By; 4] = [By::Date, By::Name, By::Photos, By::Given];

    fn key(self) -> &'static str {
        match self {
            By::Date => "date",
            By::Name => "name",
            By::Photos => "photos",
            By::Given => "given",
        }
    }

    fn label(self) -> String {
        match self {
            By::Date => tr("Date"),
            By::Name => tr("Name"),
            By::Photos => tr("Number of photos"),
            By::Given => tr("Your rating"),
        }
    }

    /// What going up, then down, means.
    fn ways(self) -> [String; 2] {
        match self {
            By::Date => [tr("Oldest first"), tr("Latest first")],
            By::Name => [tr("From A to Z"), tr("From Z to A")],
            By::Photos => [tr("Fewest photos first"), tr("Most photos first")],
            By::Given => [tr("Lowest rating first"), tr("Highest rating first")],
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
    pub given: Stars,
}

impl Album<'_> {
    /// What put the album at its place, when its line does not show it.
    pub fn told(self, by: By) -> Option<String> {
        if by != By::Given {
            return None;
        }
        let average = match self.given.average() {
            Some(average) => tr("{average} out of 5 on average")
                .replace("{average}", &crate::cost::number(average, 1)),
            None => tr("no photo has it yet"),
        };
        Some(format!(
            "{}: {average}\n{}: {} / {}",
            by.label(),
            tr("Photos that have it"),
            self.given.photos,
            self.photos
        ))
    }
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
            By::Given => {
                match (a.given.average(), b.given.average()) {
                    (Some(one), Some(other)) => self.turned(one.total_cmp(&other)),
                    // Those without that rating close the list both ways.
                    (one, other) => other.is_some().cmp(&one.is_some()),
                }
                .then_with(names)
            }
        }
    }
}

/// A name as it is put in order: capitals and accents do not count.
pub fn plain(name: &str) -> String {
    glib::normalize(name, glib::NormalizeMode::All)
        .chars()
        .filter(|c| c.is_ascii() || c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The button that sorts the albums, its menu marking the `order` in use.
/// `chosen` is told of another one.
pub fn button(order: AlbumOrder, chosen: impl Fn(AlbumOrder) + 'static) -> gtk::MenuButton {
    let what = By::ALL.map(|by| {
        // The order in use keeps its way: only another one takes its own.
        let to = if by == order.by { order } else { by.usual() };
        (by.label(), to.to_text())
    });
    let [up, down] = order.by.ways();
    let way = [(up, false), (down, true)].map(|(label, down)| {
        let to = AlbumOrder { down, ..order };
        (label, to.to_text())
    });
    sort_button(
        &tr("Sort the albums"),
        &[&what, &way],
        &order.to_text(),
        order.down,
        move |to| {
            if let Some(to) = AlbumOrder::from_text(to) {
                chosen(to);
            }
        },
    )
}

/// The button that sorts the dates, `latest_first` or the oldest.
pub fn dates_button(latest_first: bool, chosen: impl Fn(bool) + 'static) -> gtk::MenuButton {
    const LATEST: &str = "latest";
    const OLDEST: &str = "oldest";
    let [oldest, latest] = By::Date.ways();
    sort_button(
        &tr("Sort the dates"),
        &[&[(oldest, OLDEST.to_string()), (latest, LATEST.to_string())]],
        if latest_first { LATEST } else { OLDEST },
        latest_first,
        move |to| chosen(to == LATEST),
    )
}

/// A button with a menu of choices, each with the word that stands for it;
/// `current` is the one of the choice that is marked.
fn sort_button(
    tooltip: &str,
    sections: &[&[(String, String)]],
    current: &str,
    down: bool,
    chosen: impl Fn(&str) + 'static,
) -> gtk::MenuButton {
    let menu = gio::Menu::new();
    for section in sections {
        let choices = gio::Menu::new();
        for (label, word) in *section {
            choices.append(Some(label), Some(&format!("sort.by::{word}")));
        }
        menu.append_section(None, &choices);
    }
    let sort =
        gio::SimpleAction::new_stateful("by", Some(glib::VariantTy::STRING), &current.to_variant());
    sort.connect_activate(move |_, to| {
        if let Some(to) = to.and_then(|to| to.str()) {
            chosen(to);
        }
    });
    let actions = gio::SimpleActionGroup::new();
    actions.add_action(&sort);

    let button = gtk::MenuButton::new();
    button.set_icon_name(match down {
        true => "view-sort-descending-symbolic",
        false => "view-sort-ascending-symbolic",
    });
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("flat");
    button.add_css_class("sort");
    button.set_valign(gtk::Align::Center);
    button.insert_action_group("sort", Some(&actions));
    button.set_menu_model(Some(&menu));
    button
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
            ..Album::default()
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

    #[test]
    fn albums_without_the_rating_come_last_both_ways() {
        let album = |name, photos, sum| Album {
            name,
            given: Stars { photos, sum },
            ..Album::default()
        };
        // Many photos of four stars are not above one of five.
        let mut albums = [
            album("none", 0, 0),
            album("four", 9, 36),
            album("five", 1, 5),
            album("two", 2, 4),
        ];
        let mut sorted = |down| {
            let order = AlbumOrder {
                by: By::Given,
                down,
            };
            albums.sort_by(|a, b| order.compare(*a, *b));
            albums.map(|album| album.name)
        };
        assert_eq!(sorted(true), ["five", "four", "two", "none"]);
        assert_eq!(sorted(false), ["two", "four", "five", "none"]);
    }
}
