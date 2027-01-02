//! Names of the places photos were taken at: from the towns that come with
//! rangée, or, if the user prefers, asked from an OpenStreetMap Nominatim
//! service. Names are kept on the drive (see
//! [`crate::library_db::Library::place_name`]): a place is asked about once.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::{Error, Result, towns};

/// The public service of the OpenStreetMap Foundation. Its usage policy
/// asks that an application can be pointed elsewhere without an update, so
/// this is only a default.
pub const DEFAULT_SERVICE: &str = "https://nominatim.openstreetmap.org/reverse";

/// Whom the names come from, to show wherever they are, as the licence of
/// the data requires. An empty `service` is the towns of rangée.
pub fn attribution(service: &str) -> &'static str {
    match service.is_empty() {
        true => "© OpenStreetMap contributors, GeoNames",
        false => "© OpenStreetMap contributors",
    }
}

/// The public service accepts one request per second at most.
const PAUSE: Duration = Duration::from_millis(1100);
const TIMEOUT: Duration = Duration::from_secs(15);
/// How fine a place is named: 13 is a village or a suburb.
const ZOOM: &str = "13";

/// A position rounded to hundredths of a degree, about a kilometre: photos
/// taken that close to each other share a name, asked once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaceKey {
    pub latitude: i32,
    pub longitude: i32,
}

impl PlaceKey {
    pub fn of((latitude, longitude): (f64, f64)) -> PlaceKey {
        PlaceKey {
            latitude: (latitude * 100.0).round() as i32,
            longitude: (longitude * 100.0).round() as i32,
        }
    }

    fn degrees(self) -> (f64, f64) {
        (
            f64::from(self.latitude) / 100.0,
            f64::from(self.longitude) / 100.0,
        )
    }
}

/// The name of a place, in parts, from the widest to the most local. A part
/// the service does not tell is empty; all three empty is a place it has no
/// name for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaceName {
    pub country: String,
    /// The town, or failing that the region.
    pub city: String,
    /// The suburb or district of the town.
    pub district: String,
}

impl PlaceName {
    pub fn is_unknown(&self) -> bool {
        self.country.is_empty() && self.city.is_empty() && self.district.is_empty()
    }

    /// The name on one line: the district and the town when both are told,
    /// else the most local part.
    pub fn label(&self) -> String {
        match (self.district.is_empty(), self.city.is_empty()) {
            (false, false) => format!("{}, {}", self.district, self.city),
            (true, false) => self.city.clone(),
            _ => self.country.clone(),
        }
    }
}

/// Names places and finds them: among the towns that come with rangée, or
/// by a service, never asked faster than it accepts.
pub struct Lookup {
    agent: ureq::Agent,
    /// Empty: none is asked.
    service: String,
    language: String,
}

/// When the service was last asked, by any lookup of the program: the pace
/// it accepts is for all of them together.
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

impl Lookup {
    /// `identity` names the application to the service, which refuses the
    /// stock names of HTTP libraries. Names come in `language` when the
    /// service has them. Without a `service`, nothing goes over the network.
    pub fn new(service: &str, identity: &str, language: &str) -> Lookup {
        let agent = ureq::Agent::config_builder()
            .user_agent(identity)
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        Lookup {
            agent,
            service: service.to_string(),
            language: language.to_string(),
        }
    }

    /// The name of the place; an unknown one when the service knows none
    /// there. Only the rounded position is sent.
    pub fn name(&mut self, place: PlaceKey) -> Result<PlaceName> {
        if self.service.is_empty() {
            return Ok(towns::name(place.degrees(), &self.language));
        }
        wait_for_a_turn();
        let (latitude, longitude) = place.degrees();
        let failed = |error: ureq::Error| Error::PlaceService(error.to_string());
        let answer: Value = self
            .agent
            .get(&self.service)
            .query("format", "jsonv2")
            .query("zoom", ZOOM)
            .query("lat", format!("{latitude:.2}"))
            .query("lon", format!("{longitude:.2}"))
            .query("accept-language", &self.language)
            .call()
            .map_err(failed)?
            .body_mut()
            .read_json()
            .map_err(failed)?;
        Ok(name_in(&answer))
    }

    /// Where the place called `name` is, as latitude and longitude in
    /// degrees; `None` when the service knows no such place. The name is
    /// sent as typed.
    pub fn find(&mut self, name: &str) -> Result<Option<(f64, f64)>> {
        if self.service.is_empty() {
            return Ok(towns::find(name));
        }
        // The service is set by the address that names places; the one
        // that finds them is beside it.
        let Some(base) = self.service.strip_suffix("/reverse") else {
            return Err(Error::PlaceService(format!(
                "{}: no address to find places by name",
                self.service
            )));
        };
        wait_for_a_turn();
        let failed = |error: ureq::Error| Error::PlaceService(error.to_string());
        let answer: Value = self
            .agent
            .get(format!("{base}/search"))
            .query("format", "jsonv2")
            .query("limit", "1")
            .query("q", name)
            .query("accept-language", &self.language)
            .call()
            .map_err(failed)?
            .body_mut()
            .read_json()
            .map_err(failed)?;
        Ok(position_in(&answer))
    }
}

/// Waits until the service may be asked again.
fn wait_for_a_turn() {
    // Held while waiting, so that lookups running together queue.
    let mut asked = ASKED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(asked) = *asked {
        thread::sleep(PAUSE.saturating_sub(asked.elapsed()));
    }
    *asked = Some(Instant::now());
}

/// The position of the first place in the service's answer to a search.
pub fn position_in(answer: &Value) -> Option<(f64, f64)> {
    let first = answer.get(0)?;
    let degrees = |key: &str| first.get(key)?.as_str()?.parse::<f64>().ok();
    valid_position(degrees("lat")?, degrees("lon")?)
}

/// A position typed as two numbers of degrees, latitude first, such as
/// `48.8822, 2.3372`; `None` for anything else.
pub fn parse_position(text: &str) -> Option<(f64, f64)> {
    let mut numbers = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok());
    let position = valid_position(numbers.next()??, numbers.next()??);
    match numbers.next() {
        None => position,
        Some(_) => None,
    }
}

fn valid_position(latitude: f64, longitude: f64) -> Option<(f64, f64)> {
    ((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude))
        .then_some((latitude, longitude))
}

/// The parts of the name in an answer of the service.
pub fn name_in(answer: &Value) -> PlaceName {
    let first = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| answer.get("address")?.get(key)?.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let town = first(&["city", "town", "village", "municipality"]);
    let local = first(&[
        "suburb",
        "city_district",
        "borough",
        "quarter",
        "neighbourhood",
        "hamlet",
    ]);
    // Far from any town, what is most local stands for it.
    let (city, district) = match (town.is_empty(), local.is_empty()) {
        (false, _) if local == town => (town, String::new()),
        (false, _) => (town, local),
        (true, false) => (local, String::new()),
        (true, true) => (first(&["county", "state"]), String::new()),
    };
    PlaceName {
        country: first(&["country"]),
        city,
        district,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn without_a_service_the_towns_of_rangee_answer() {
        let mut lookup = Lookup::new("", "test", "fr");
        let geneva = lookup.find("Geneva").unwrap().expect("a town");
        assert_eq!(
            lookup.name(PlaceKey::of(geneva)).unwrap(),
            name("Suisse", "Genève", "")
        );
    }

    fn name(country: &str, city: &str, district: &str) -> PlaceName {
        PlaceName {
            country: country.to_string(),
            city: city.to_string(),
            district: district.to_string(),
        }
    }

    #[test]
    fn nearby_positions_share_a_place_and_distant_ones_do_not() {
        let here = PlaceKey::of((48.8840, 2.3264));
        assert_eq!(here, PlaceKey::of((48.8812, 2.3301)));
        assert_ne!(here, PlaceKey::of((48.8708, 2.3491)));
        assert_eq!(
            PlaceKey::of((-34.4408, -58.7052)).degrees(),
            (-34.44, -58.71)
        );
    }

    #[test]
    fn a_place_is_named_by_its_country_town_and_district() {
        let answer = json!({"address": {
            "suburb": "Montmartre", "city": "Paris", "state": "Île-de-France", "country": "France"
        }});
        let found = name_in(&answer);
        assert_eq!(found, name("France", "Paris", "Montmartre"));
        assert_eq!(found.label(), "Montmartre, Paris");
    }

    #[test]
    fn a_place_without_a_district_is_named_by_its_town_alone() {
        let village = json!({"address": {
            "village": "Poudenas", "county": "Lot-et-Garonne", "country": "France"
        }});
        assert_eq!(name_in(&village), name("France", "Poudenas", ""));
        assert_eq!(name_in(&village).label(), "Poudenas");
        let same = json!({"address": {"suburb": "Lyon", "city": "Lyon"}});
        assert_eq!(name_in(&same), name("", "Lyon", ""));
    }

    #[test]
    fn far_from_any_town_the_most_local_part_stands_for_it() {
        let hamlet = json!({"address": {"hamlet": "Le Bout du Monde", "country": "France"}});
        assert_eq!(name_in(&hamlet), name("France", "Le Bout du Monde", ""));
        let region = json!({"address": {"state": "Bretagne", "country": "France"}});
        assert_eq!(name_in(&region), name("France", "Bretagne", ""));
        assert_eq!(name_in(&region).label(), "Bretagne");
        let sea = json!({"address": {"country": "France"}});
        assert_eq!(name_in(&sea).label(), "France");
    }

    #[test]
    fn a_typed_position_is_two_numbers_of_degrees() {
        assert_eq!(parse_position("48.8822, 2.3372"), Some((48.8822, 2.3372)));
        assert_eq!(parse_position(" -34.44 -58.71 "), Some((-34.44, -58.71)));
        assert_eq!(parse_position("48.8822,2.3372"), Some((48.8822, 2.3372)));
        for other in [
            "Pigalle, Paris",
            "48.8822",
            "48.8822, 2.3372, 35",
            "91, 2",
            "48, 181",
            "NaN, 2",
            "",
        ] {
            assert_eq!(parse_position(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_place_found_by_name_is_the_first_of_the_answer() {
        let answer = json!([
            {"lat": "48.8822", "lon": "2.3372", "name": "Pigalle"},
            {"lat": "43.9", "lon": "0.6", "name": "Pigalle"}
        ]);
        assert_eq!(position_in(&answer), Some((48.8822, 2.3372)));
        assert_eq!(position_in(&json!([])), None);
        assert_eq!(position_in(&json!({"error": "anything"})), None);
    }

    #[test]
    fn an_answer_without_an_address_names_nothing() {
        assert!(name_in(&json!({"error": "anything"})).is_unknown());
        assert!(name_in(&json!({"address": {}})).is_unknown());
        assert!(!name("France", "", "").is_unknown());
    }
}
