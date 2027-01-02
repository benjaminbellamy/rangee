//! The maps of the world drawn without the internet, so nobody learns which
//! places are looked at: the rough one that comes with rangée, and the
//! detailed one that can be downloaded. `packaging/world-map.py` writes both
//! and tells how the files are made.

use std::cell::RefCell;
use std::fs::File;
use std::future::{Future, ready};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::Path;
use std::pin::Pin;

use flate2::read::GzDecoder;
use gtk::{gio, glib};
use serde_json::{Value, json};
use shumate::prelude::*;
use shumate::subclass::prelude::*;

static MAP: &[u8] = include_bytes!("../data/world.map");
/// The name the style gives to the tiles.
const TILES: &str = "world";

/// How many tiles the levels before this one have.
fn before(level: u32) -> u64 {
    (4_u64.pow(level) - 1) / 3
}

trait Bytes: Read + Seek {}
impl<T: Read + Seek> Bytes for T {}

/// A map, read a tile at a time.
struct World {
    bytes: Box<dyn Bytes>,
    /// The closest level it has tiles for. Closer, the same tiles are drawn
    /// larger.
    closest: u32,
}

impl World {
    fn of(mut bytes: impl Bytes + 'static) -> io::Result<World> {
        let mut closest = [0];
        bytes.read_exact(&mut closest)?;
        let closest = u32::from(closest[0]);
        Ok(World {
            bytes: Box::new(bytes),
            closest,
        })
    }

    /// The map that comes with the program.
    fn rough() -> World {
        World::of(Cursor::new(MAP)).expect("the map that comes with the program is whole")
    }

    fn read(&mut self, start: u64, length: u64) -> io::Result<Vec<u8>> {
        self.bytes.seek(SeekFrom::Start(start))?;
        let mut read = Vec::new();
        self.bytes.by_ref().take(length).read_to_end(&mut read)?;
        match read.len() as u64 == length {
            true => Ok(read),
            false => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }

    /// The tile of a level, by its column from the west and its row from the
    /// north.
    fn tile(&mut self, x: u32, y: u32, level: u32) -> io::Result<Vec<u8>> {
        if level > self.closest || x >> level != 0 || y >> level != 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        let table = 1;
        let place = table + 8 * (before(level) + (u64::from(y) << level) + u64::from(x));
        let place = self.read(place, 8)?;
        let number = |at: usize| {
            let bytes = place[at..at + 4].try_into().expect("four bytes");
            u64::from(u32::from_le_bytes(bytes))
        };
        let start = table + 8 * before(self.closest + 1) + number(0);
        let packed = self.read(start, number(4))?;
        let mut tile = Vec::new();
        GzDecoder::new(&packed[..]).read_to_end(&mut tile)?;
        Ok(tile)
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct WorldTiles {
        pub(super) world: RefCell<Option<World>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WorldTiles {
        const NAME: &'static str = "RangeeWorldTiles";
        type Type = super::WorldTiles;
        type ParentType = shumate::DataSource;
    }

    impl ObjectImpl for WorldTiles {}

    impl DataSourceImpl for WorldTiles {
        /// The map is in memory or on the disk: a tile is answered at once.
        fn start_request(
            &self,
            x: i32,
            y: i32,
            level: i32,
            _cancellable: Option<gio::Cancellable>,
        ) -> Option<shumate::DataSourceRequest> {
            let request = shumate::DataSourceRequest::new(x, y, level);
            match self.answer(x, y, level) {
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
            Box::pin(ready(self.answer(x, y, level)))
        }
    }

    impl WorldTiles {
        fn answer(&self, x: i32, y: i32, level: i32) -> Result<glib::Bytes, glib::Error> {
            let mut world = self.world.borrow_mut();
            let world = world.as_mut().expect("`source` gives it its map");
            world
                .tile(x as u32, y as u32, level as u32)
                .map(glib::Bytes::from_owned)
                .map_err(|error| glib::Error::new(gio::IOErrorEnum::Failed, &error.to_string()))
        }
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

/// The map to draw, as light or as dark as the windows: the one in the file
/// `detailed`, or without it the rough one.
pub fn source(
    language: &str,
    dark: bool,
    detailed: Option<&Path>,
) -> Result<shumate::VectorRenderer, glib::Error> {
    let world = match detailed {
        Some(file) => File::open(file)
            .and_then(World::of)
            .map_err(|error| glib::Error::new(gio::IOErrorEnum::Failed, &error.to_string()))?,
        None => World::rough(),
    };
    let source = shumate::VectorRenderer::new("world", &style(language, dark))?;
    let tiles: WorldTiles = glib::Object::builder()
        .property("max-zoom-level", world.closest)
        .build();
    tiles.imp().world.replace(Some(world));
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
        let mut world = World::rough();
        for level in 0..=world.closest {
            for y in 0..1 << level {
                for x in 0..1 << level {
                    let tile = world.tile(x, y, level).expect("a tile");
                    assert!(!tile.is_empty(), "nothing at {level}/{x}/{y}");
                }
            }
        }
    }

    #[test]
    fn there_is_no_tile_outside_the_map() {
        let mut world = World::rough();
        let closer = world.closest + 1;
        for (x, y, level) in [(0, 1, 0), (32, 0, 5), (0, 0, closer), (0, 0, u32::MAX)] {
            assert!(world.tile(x, y, level).is_err(), "{level}/{x}/{y}");
        }
    }

    #[test]
    fn towns_are_where_they_should_be_and_named_in_six_languages() {
        let mut world = World::rough();
        // The tile of France.
        let paris = world.tile(16, 11, 5).expect("a tile");
        for name in ["Paris", "Parijs", "Parigi", "París"] {
            assert!(says(&paris, name), "{name}");
        }
        assert!(!says(&paris, "Sydney"));
        let sydney = world.tile(29, 19, 5).expect("a tile");
        assert!(says(&sydney, "Sydney") && !says(&sydney, "Paris"));
    }

    #[test]
    fn a_map_in_a_file_gives_the_same_tiles_and_a_cut_one_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("world.map");
        std::fs::write(&file, MAP).unwrap();
        let mut whole = World::of(File::open(&file).unwrap()).unwrap();
        let tile = World::rough().tile(16, 11, 5).unwrap();
        assert_eq!(whole.tile(16, 11, 5).unwrap(), tile);
        std::fs::write(&file, &MAP[..20_000]).unwrap();
        let mut cut = World::of(File::open(&file).unwrap()).unwrap();
        assert!(cut.tile(16, 11, 5).is_err());
    }
}
