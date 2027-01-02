//! Names places without the internet: the towns of more than 1,000 people
//! and the countries come with rangée. `packaging/towns.py` writes them and
//! tells where they come from.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::GzDecoder;

use crate::places::PlaceName;
use crate::search::plain;

static TOWNS: &[u8] = include_bytes!("../places/towns.tsv.gz");
static COUNTRIES: &str = include_str!("../places/countries.tsv");
/// The languages of the names, in the order of their columns.
const LANGUAGES: [&str; 6] = ["en", "fr", "de", "es", "it", "nl"];

/// Farther than this from every town, a place only has a country.
const TOWN_KM: f64 = 50.0;
/// Farther than this, as on the high seas, it has none either.
const COUNTRY_KM: f64 = 200.0;
const KM_PER_DEGREE: f64 = 111.2;

struct Town {
    latitude: f32,
    longitude: f32,
    people: u32,
    country: &'static str,
    /// Its names, in columns.
    names: &'static str,
}

impl Town {
    fn km_from(&self, (latitude, longitude): (f64, f64)) -> f64 {
        let north = f64::from(self.latitude) - latitude;
        // The shorter way around the world.
        let east = (f64::from(self.longitude) - longitude + 540.0).rem_euclid(360.0) - 180.0;
        (north.hypot(east * latitude.to_radians().cos())) * KM_PER_DEGREE
    }

    /// How far its surroundings reach: a photo at the edge of a large town
    /// is often nearer to the middle of a small one.
    fn reach(&self) -> f64 {
        0.5 + 5.0 * (f64::from(self.people) / 100_000.0).sqrt()
    }
}

/// The name of a line in a language; an empty column is the same name as
/// the first.
fn in_language(names: &'static str, language: &str) -> &'static str {
    let column = LANGUAGES.iter().position(|one| *one == language);
    let first = names.split('\t').next().unwrap_or_default();
    names
        .split('\t')
        .nth(column.unwrap_or(0))
        .filter(|name| !name.is_empty())
        .unwrap_or(first)
}

/// From the south to the north. Read when the first place is named, then
/// kept: it takes a moment.
fn towns() -> &'static [Town] {
    static READ: OnceLock<Vec<Town>> = OnceLock::new();
    READ.get_or_init(|| {
        let mut text = String::new();
        GzDecoder::new(TOWNS)
            .read_to_string(&mut text)
            .expect("the towns that come with the program are whole");
        let text: &'static str = text.leak();
        text.lines()
            .map(|line| town(line).expect("a line of towns has five parts"))
            .collect()
    })
}

fn town(line: &'static str) -> Option<Town> {
    let mut parts = line.splitn(5, '\t');
    let mut number = || parts.next()?.parse::<i32>().ok();
    let (latitude, longitude, people) = (number()?, number()?, number()?);
    Some(Town {
        latitude: latitude as f32 / 10_000.0,
        longitude: longitude as f32 / 10_000.0,
        people: people.unsigned_abs(),
        country: parts.next()?,
        names: parts.next()?,
    })
}

fn countries() -> &'static HashMap<&'static str, &'static str> {
    static READ: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    READ.get_or_init(|| {
        COUNTRIES
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect()
    })
}

fn country(code: &str, language: &str) -> &'static str {
    countries()
        .get(code)
        .map_or("", |names| in_language(names, language))
}

/// The towns around a position, with how far each is.
fn around((latitude, longitude): (f64, f64)) -> impl Iterator<Item = (f64, &'static Town)> {
    let towns = towns();
    let edge = COUNTRY_KM / KM_PER_DEGREE;
    let from = towns.partition_point(|town| f64::from(town.latitude) < latitude - edge);
    let to = towns.partition_point(|town| f64::from(town.latitude) <= latitude + edge);
    towns[from..to]
        .iter()
        .map(move |town| (town.km_from((latitude, longitude)), town))
}

/// The town a position is in or near, and where the middle of that town is.
pub(crate) fn near(position: (f64, f64), language: &str) -> Option<(PlaceName, (f64, f64))> {
    let (_, town) = around(position)
        .filter(|(km, _)| *km <= TOWN_KM)
        .min_by(|(a, one), (b, other)| (a / one.reach()).total_cmp(&(b / other.reach())))?;
    let name = PlaceName {
        country: country(town.country, language).to_string(),
        city: in_language(town.names, language).to_string(),
        district: String::new(),
    };
    Some((name, (town.latitude.into(), town.longitude.into())))
}

/// The town and the country of a position; unknown far from any town.
pub fn name(position: (f64, f64), language: &str) -> PlaceName {
    if let Some((name, _)) = near(position, language) {
        return name;
    }
    let nearest = around(position)
        .filter(|(km, _)| *km <= COUNTRY_KM)
        .min_by(|(a, _), (b, _)| a.total_cmp(b));
    PlaceName {
        country: nearest.map_or_else(String::new, |(_, town)| {
            country(town.country, language).to_string()
        }),
        ..PlaceName::default()
    }
}

/// Where the town called `text` is, in any of the languages and with or
/// without its accents; the largest of those with that name. A country may
/// follow, as in "Rome, Italy".
pub fn find(text: &str) -> Option<(f64, f64)> {
    let (wanted, inside) = match text.split_once(',') {
        Some((town, country)) => (town, Some(plain(country.trim()))),
        None => (text, None),
    };
    let wanted = plain(wanted.trim());
    if wanted.is_empty() {
        return None;
    }
    let called = |names: &str, wanted: &str| names.split('\t').any(|name| plain(name) == wanted);
    towns()
        .iter()
        .filter(|town| called(town.names, &wanted))
        .filter(|town| match &inside {
            Some(inside) => called(countries()[town.country], inside),
            None => true,
        })
        .max_by_key(|town| town.people)
        .map(|town| (f64::from(town.latitude), f64::from(town.longitude)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTMARTRE: (f64, f64) = (48.8867, 2.3431);

    fn named(position: (f64, f64), language: &str) -> String {
        let name = name(position, language);
        assert_eq!(name.district, "");
        format!("{}, {}", name.city, name.country)
    }

    #[test]
    fn a_place_is_named_by_its_town_in_six_languages() {
        let munich = (48.14, 11.57);
        for (language, expected) in [
            ("en", "Munich, Germany"),
            ("fr", "Munich, Allemagne"),
            ("de", "München, Deutschland"),
            ("es", "Múnich, Alemania"),
            ("it", "Monaco di Baviera, Germania"),
            ("nl", "München, Duitsland"),
            // A language rangée does not speak.
            ("pt", "Munich, Germany"),
        ] {
            assert_eq!(named(munich, language), expected);
        }
        assert_eq!(named((-33.8568, 151.2153), "en"), "Sydney, Australia");
    }

    #[test]
    fn a_district_of_a_large_town_is_in_that_town() {
        assert_eq!(named(MONTMARTRE, "en"), "Paris, France");
        // The edge of Paris, nearer to the middle of a small town beside it.
        assert_eq!(named((48.8215, 2.3438), "en"), "Paris, France");
        // The town beside keeps its own.
        assert_eq!(named((48.8049, 2.1204), "en"), "Versailles, France");
    }

    #[test]
    fn far_from_any_town_there_is_only_a_country_then_nothing() {
        let sahara = name((26.0, 12.0), "en");
        assert_eq!(
            (sahara.city.as_str(), sahara.country.as_str()),
            ("", "Libya")
        );
        assert!(name((0.0, -30.0), "en").is_unknown());
        assert!(name((-89.99, 0.0), "en").is_unknown());
    }

    #[test]
    fn the_end_of_the_map_is_no_end_of_the_world() {
        // Taveuni, in Fiji, is on both sides of the line.
        let east = name((-16.85, 179.99), "en");
        assert_eq!(east.country, "Fiji");
        assert_eq!(name((-16.85, -179.99), "en").country, "Fiji");
    }

    #[test]
    fn a_town_is_found_by_any_of_its_names() {
        let near = |found: Option<(f64, f64)>, (latitude, longitude): (f64, f64)| {
            let found = found.expect("a town");
            (found.0 - latitude).abs() < 0.1 && (found.1 - longitude).abs() < 0.1
        };
        for written in ["Genève", "geneve", " Ginevra ", "Genf, Schweiz"] {
            assert!(near(find(written), (46.20, 6.15)), "{written}");
        }
        // The largest, unless a country tells which.
        assert!(near(find("Rome"), (41.89, 12.51)));
        assert!(near(find("Rome, United States"), (34.26, -85.16)));
        assert_eq!(find("Rome, Japan"), None);
        assert_eq!(find("Nowhere at all"), None);
        assert_eq!(find(" , France"), None);
    }

    #[test]
    fn every_town_has_a_country_and_a_name() {
        for town in towns() {
            assert!(!in_language(town.names, "en").is_empty());
            assert!(!country(town.country, "en").is_empty(), "{}", town.country);
        }
        assert!(towns().is_sorted_by(|a, b| a.latitude <= b.latitude));
    }
}
