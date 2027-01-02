//! The map of the world that comes with rangée: it is drawn without the
//! internet, so nobody learns which places are looked at.
//! `packaging/world-map.py` writes it and tells how the file is made.

use std::future::{Future, ready};
use std::io::Read;
use std::pin::Pin;

use flate2::read::GzDecoder;
use gtk::{gio, glib};
use serde_json::{Value, json};
use shumate::prelude::*;
use shumate::subclass::prelude::*;

static MAP: &[u8] = include_bytes!("../data/world.map");
/// The name the style gives to the tiles.
const TILES: &str = "world";

/// The closest level the map has tiles for. Closer, the same tiles are
/// drawn larger.
fn closest() -> u32 {
    u32::from(MAP[0])
}

/// How many tiles the levels before this one have.
fn before(level: u32) -> usize {
    (4_usize.pow(level) - 1) / 3
}

/// The tile of a level, by its column from the west and its row from the
/// north; `None` when the map has no such tile.
fn tile(x: u32, y: u32, level: u32) -> Option<Vec<u8>> {
    let side = 1_u32.checked_shl(level)?;
    if level > closest() || x >= side || y >= side {
        return None;
    }
    let number = |at: usize| u32::from_le_bytes(MAP[at..at + 4].try_into().expect("four bytes"));
    let table = 1;
    let place = table + 8 * (before(level) + (y * side + x) as usize);
    let start = table + 8 * before(closest() + 1) + number(place) as usize;
    let packed = &MAP[start..start + number(place + 4) as usize];
    let mut tile = Vec::new();
    GzDecoder::new(packed)
        .read_to_end(&mut tile)
        .expect("the map that comes with the program is whole");
    Some(tile)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct WorldTiles;

    #[glib::object_subclass]
    impl ObjectSubclass for WorldTiles {
        const NAME: &'static str = "RangeeWorldTiles";
        type Type = super::WorldTiles;
        type ParentType = shumate::DataSource;
    }

    impl ObjectImpl for WorldTiles {}

    impl DataSourceImpl for WorldTiles {
        /// The map is in memory: a tile is answered at once.
        fn start_request(
            &self,
            x: i32,
            y: i32,
            level: i32,
            _cancellable: Option<gio::Cancellable>,
        ) -> Option<shumate::DataSourceRequest> {
            let request = shumate::DataSourceRequest::new(x, y, level);
            match answer(x, y, level) {
                Ok(tile) => request.emit_data(&tile, true),
                Err(error) => request.emit_error(&error),
            }
            Some(request)
        }

        /// The bindings ask for it, but the map asks by `start_request`.
        fn tile_data_future(
            &self,
            x: i32,
            y: i32,
            level: i32,
        ) -> Pin<Box<dyn Future<Output = Result<glib::Bytes, glib::Error>> + 'static>> {
            Box::pin(ready(answer(x, y, level)))
        }
    }

    fn answer(x: i32, y: i32, level: i32) -> Result<glib::Bytes, glib::Error> {
        tile(x as u32, y as u32, level as u32)
            .map(glib::Bytes::from_owned)
            .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::NotFound, "no such tile"))
    }
}

glib::wrapper! {
    pub struct WorldTiles(ObjectSubclass<imp::WorldTiles>) @extends shumate::DataSource;
}

struct Colours {
    sea: &'static str,
    land: &'static str,
    green: &'static str,
    sand: &'static str,
    ice: &'static str,
    border: &'static str,
    highway: &'static str,
    road: &'static str,
    ink: &'static str,
    halo: &'static str,
    sea_ink: &'static str,
}

const LIGHT: Colours = Colours {
    sea: "#a9d3e6",
    land: "#f4f1ea",
    green: "#dbe8cc",
    sand: "#f3e8cf",
    ice: "#ffffff",
    border: "#9a7fa0",
    highway: "#e9a15b",
    road: "#f0c590",
    ink: "#2e3436",
    halo: "#ffffff",
    sea_ink: "#3f7f9f",
};

const DARK: Colours = Colours {
    sea: "#16303c",
    land: "#2b2b2e",
    green: "#2c3a2e",
    sand: "#3a362c",
    ice: "#4a4d52",
    border: "#8f7a98",
    highway: "#a8703a",
    road: "#7a5a38",
    ink: "#eeeeec",
    halo: "#1d1d20",
    sea_ink: "#7fb6d0",
};

/// How the map is drawn, in the style language of MapLibre, with the names
/// in `language` where OpenStreetMap has them.
fn style(language: &str, dark: bool) -> String {
    let colours = if dark { DARK } else { LIGHT };
    let layer = |id: &str, kind: &str, from: &str, kinds: &[&str], more: Value| {
        let mut layer = json!({
            "id": id, "type": kind, "source": TILES, "source-layer": from,
        });
        if !kinds.is_empty() {
            layer["filter"] = json!(["in", ["get", "kind"], ["literal", kinds]]);
        }
        for (key, value) in more.as_object().expect("an object") {
            layer[key] = value.clone();
        }
        layer
    };
    let fill = |colour: &str| json!({"paint": {"fill-color": colour}});
    // A line as thin as can be where it begins to show, and wider closer.
    let line = |colour: &str, from: u32, width: f64| {
        json!({"minzoom": from, "paint": {
            "line-color": colour,
            "line-width": ["interpolate", ["linear"], ["zoom"], from, 0.6, 10, width],
        }})
    };
    let name = json!([
        "coalesce",
        ["get", format!("name:{language}")],
        ["get", "name:en"],
        ["get", "name"]
    ]);
    let text = |font: &str, size: Value, colour: &str| {
        json!({
            "layout": {"text-field": name, "text-font": [font], "text-size": size, "text-padding": 4},
            "paint": {"text-color": colour, "text-halo-color": colours.halo, "text-halo-width": 1.2},
        })
    };
    let mut towns = text(
        "Sans",
        json!([
            "interpolate",
            ["linear"],
            ["get", "population_rank"],
            8,
            11,
            14,
            15
        ]),
        colours.ink,
    );
    towns["minzoom"] = json!(4);
    // The larger town keeps its name where there is no room for two.
    towns["layout"]["symbol-sort-key"] = json!(["-", 0, ["get", "population_rank"]]);
    let mut countries = text("Sans Bold", json!(14), colours.border);
    countries["maxzoom"] = json!(7);
    let greens = ["forest", "grassland", "farmland", "scrub"];
    let mut water = layer("water", "fill", "water", &[], fill(colours.sea));
    water["filter"] = json!(["==", ["geometry-type"], "Polygon"]);
    json!({
        "version": 8,
        // The library wants an address; `source` puts our tiles in its place
        // before anything is asked of it.
        "sources": {TILES: {"type": "vector", "tiles": ["none"]}},
        "layers": [
            {"id": "sea", "type": "background", "paint": {"background-color": colours.sea}},
            layer("land", "fill", "earth", &[], fill(colours.land)),
            layer("green", "fill", "landcover", &greens, fill(colours.green)),
            layer("sand", "fill", "landcover", &["barren"], fill(colours.sand)),
            layer("ice", "fill", "landcover", &["glacier"], fill(colours.ice)),
            water,
            layer("rivers", "line", "water", &["river"], line(colours.sea, 5, 3.0)),
            layer("roads", "line", "roads", &["major_road"], line(colours.road, 6, 3.0)),
            layer("highways", "line", "roads", &["highway"], line(colours.highway, 5, 4.0)),
            layer("regions", "line", "boundaries", &["region"], line(colours.border, 5, 0.6)),
            layer("countries", "line", "boundaries", &["country"], line(colours.border, 0, 1.5)),
            layer("seas", "symbol", "water", &["ocean", "sea"],
                text("Sans Italic", json!(12), colours.sea_ink)),
            layer("towns", "symbol", "places", &["locality"], towns),
            layer("names", "symbol", "places", &["country"], countries),
        ],
    })
    .to_string()
}

/// The map to draw, as light or as dark as the windows.
pub fn source(language: &str, dark: bool) -> Result<shumate::VectorRenderer, glib::Error> {
    let source = shumate::VectorRenderer::new("world", &style(language, dark))?;
    let tiles: WorldTiles = glib::Object::builder()
        .property("max-zoom-level", closest())
        .build();
    source.set_data_source(TILES, &tiles);
    source.set_license("© OpenStreetMap");
    source.set_license_uri("https://www.openstreetmap.org/copyright");
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(tile: &[u8], name: &str) -> bool {
        tile.windows(name.len()).any(|part| part == name.as_bytes())
    }

    #[test]
    fn every_place_of_the_world_has_its_tile() {
        for level in 0..=closest() {
            for y in 0..1 << level {
                for x in 0..1 << level {
                    let tile = tile(x, y, level).expect("a tile");
                    assert!(!tile.is_empty(), "nothing at {level}/{x}/{y}");
                }
            }
        }
    }

    #[test]
    fn there_is_no_tile_outside_the_map() {
        assert_eq!(tile(0, 1, 0), None);
        assert_eq!(tile(32, 0, 5), None);
        assert_eq!(tile(0, 0, closest() + 1), None);
        assert_eq!(tile(0, 0, u32::MAX), None);
    }

    #[test]
    fn towns_are_where_they_should_be_and_named_in_six_languages() {
        // The tile of France.
        let paris = tile(16, 11, 5).expect("a tile");
        for name in ["Paris", "Parijs", "Parigi", "París"] {
            assert!(says(&paris, name), "{name}");
        }
        assert!(!says(&paris, "Sydney"));
        let sydney = tile(29, 19, 5).expect("a tile");
        assert!(says(&sydney, "Sydney") && !says(&sydney, "Paris"));
    }
}
