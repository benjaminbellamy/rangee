//! The places the window can show, each with an entry in the history.

use chrono::NaiveDate;
use gettextrs::gettext as tr;
use rangee_core::keyword_tree::Branch;
use rangee_core::library_db::{AlbumTarget, FaceSet};
use rangee_core::memories::Subject;

const SEPARATOR: &str = " › ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Home,
    /// A year folder of the drive.
    Year(i32),
    /// A month folder of the drive.
    Month(i32, u32),
    /// The photos in no album, whatever the year.
    NoAlbum,
    Album(AlbumTarget),
    /// A folder of an album that keeps its photos in several folders, told
    /// by its path on the drive: the album itself, or one of its years or
    /// months. Its page shows the photos of all the folders under it.
    AlbumFolder(String),
    /// The photos taken during a month, whatever album holds them.
    TakenIn(i32, u32),
    /// The photos taken in a year, whatever folder they are in.
    TakenInYear(i32),
    /// The photos taken on a day, whatever folder they are in.
    TakenOn(NaiveDate),
    /// The photos taken in a country, or in one of its cities, or in one
    /// district of that city.
    TakenAt {
        country: String,
        city: Option<String>,
        district: Option<String>,
    },
    /// The photos taken at places that have no name.
    UnnamedPlaces,
    /// The photos that do not say where they were taken.
    NoPosition,
    /// The photos without a position that could take the one of a photo
    /// taken shortly before or after.
    CanBorrow,
    /// The photos the user refused such a position for.
    BorrowingRefused,
    /// The photos of the drive on a map.
    Map,
    /// Every photo of the drive, the latest first.
    Timeline,
    /// The albums of the drive, in a table.
    Albums,
    /// An album that is only on other drives: which copy of a library holds
    /// it, and its name there.
    Away {
        copy: String,
        album: String,
    },
    /// The albums shared by a link from a connection, by its number in the
    /// settings.
    Shared(u32),
    /// The keywords of the drive, in a cloud.
    Keywords,
    /// The photos that have a keyword.
    Keyword(String),
    /// The photos whose keywords stand in a branch of their tree, or in one
    /// group of it when it is named.
    KeywordGroup(Branch, String),
    /// The people of the drive, one face each.
    People,
    /// The faces of a person, or faces nobody named.
    Faces(FaceSet),
    /// The photos found by what was typed in the location field: stars, a
    /// colour label, words.
    Search(String),
    /// The memories of the day, and the photos of one.
    Memories,
    Memory(Subject),
    Import,
    Verify,
    GettingStarted,
    Settings,
    Help,
    /// A sentence typed in the location field, for a model to read. Like the
    /// documentation it has a window: it is not gone to.
    Asked(String),
}

impl Place {
    /// Whether it shows photos by when they were taken.
    pub fn is_of_dates(&self) -> bool {
        matches!(
            self,
            Place::Timeline | Place::TakenInYear(_) | Place::TakenIn(..) | Place::TakenOn(_)
        )
    }

    /// What an album is remembered by between two launches: its path on the
    /// drive, with a stroke at its end when it is shown with all the folders
    /// under it. `None` for what is not an album.
    pub fn album_key(&self) -> Option<String> {
        match self {
            Place::Album(album) => Some(album.relative_path()),
            Place::AlbumFolder(folder) => Some(format!("{folder}/")),
            _ => None,
        }
    }

    pub fn of_album_key(key: &str) -> Option<Place> {
        match key.strip_suffix('/') {
            Some(folder) => Some(Place::AlbumFolder(folder.to_string())),
            None => AlbumTarget::from_relative_path(key).map(Place::Album),
        }
    }
}

/// The categories of the left panel, each of which can be folded away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Albums,
    Dates,
    Memories,
    Places,
    Keywords,
    People,
    Cameras,
}

impl Section {
    const ALL: [Section; 7] = [
        Section::Albums,
        Section::Dates,
        Section::Memories,
        Section::Places,
        Section::Keywords,
        Section::People,
        Section::Cameras,
    ];

    /// The icon beside the name of the category.
    pub fn icon(self) -> &'static str {
        match self {
            Section::Albums => "folder-pictures-symbolic",
            Section::Dates => "x-office-calendar-symbolic",
            Section::Memories => "rangee-memories-symbolic",
            Section::Places => "mark-location-symbolic",
            Section::Keywords => "rangee-keyword-symbolic",
            Section::People => "system-users-symbolic",
            Section::Cameras => "camera-photo-symbolic",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Section::Albums => "albums",
            Section::Dates => "dates",
            Section::Memories => "memories",
            Section::Places => "places",
            Section::Keywords => "keywords",
            Section::People => "people",
            Section::Cameras => "cameras",
        }
    }
}

/// What comes before the place of a [`Fold::Opened`] in the file.
const OPENED: &str = "open ";

/// What a click folds away in the left panel: a whole category, or the
/// lines under one of its lines (the months of a year, the cities of a
/// country).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fold {
    Category(Section),
    Under(Place),
    /// The lines under one that is folded at first: kept while they are
    /// shown.
    Opened(Place),
}

impl Fold {
    /// Unfolds, in the tree of the keywords, `group` of `branch` and what it
    /// hangs from. Unlike the others, those are folded until they are kept.
    pub fn open_keywords(folded: &mut Vec<Fold>, branch: Branch, group: &str) {
        folded.retain(|fold| *fold != Fold::Category(Section::Keywords));
        for group in ["", group] {
            let open = Fold::Under(Place::KeywordGroup(branch, group.to_string()));
            if !folded.contains(&open) {
                folded.push(open);
            }
        }
    }

    fn key(&self) -> String {
        match self {
            Fold::Category(section) => section.key().to_string(),
            Fold::Under(place) => place.to_line(),
            Fold::Opened(place) => format!("{OPENED}{}", place.to_line()),
        }
    }

    fn from_key(key: &str) -> Option<Fold> {
        Section::ALL
            .into_iter()
            .find(|section| section.key() == key)
            .map(Fold::Category)
            .or_else(|| match key.strip_prefix(OPENED) {
                Some(line) => Place::from_line(line).map(Fold::Opened),
                None => Place::from_line(key).map(Fold::Under),
            })
    }

    /// What is folded as the drive keeps it: one per line.
    pub fn to_text(folded: &[Fold]) -> String {
        folded
            .iter()
            .map(|fold| format!("{}\n", fold.key()))
            .collect()
    }

    /// What a drive keeps folded.
    pub fn folded_in(text: &str) -> Vec<Fold> {
        text.lines().filter_map(Fold::from_key).collect()
    }
}

impl Place {
    /// What the location field shows: the whole path down to the page.
    pub fn trail(&self, drive: &str) -> String {
        let parts: Vec<String> = match self {
            Place::Home => vec![tr("Home")],
            Place::Year(year) => vec![drive.to_string(), format!("{year:04}")],
            Place::Month(year, month) => vec![
                drive.to_string(),
                format!("{year:04}"),
                format!("{year:04}-{month:02}"),
            ],
            Place::NoAlbum => vec![drive.to_string(), tr("No album")],
            Place::Album(album) => std::iter::once(drive.to_string())
                .chain(album.relative_path().split('/').map(str::to_string))
                .collect(),
            Place::AlbumFolder(path) => std::iter::once(drive.to_string())
                .chain(path.split('/').map(str::to_string))
                .collect(),
            Place::TakenInYear(year) => vec![drive.to_string(), tr("Dates"), format!("{year:04}")],
            Place::TakenIn(year, month) => vec![
                drive.to_string(),
                tr("Dates"),
                format!("{year:04}"),
                format!("{year:04}-{month:02}"),
            ],
            Place::TakenOn(day) => vec![
                drive.to_string(),
                tr("Dates"),
                day.format("%Y").to_string(),
                day.format("%Y-%m").to_string(),
                day.format("%Y-%m-%d").to_string(),
            ],
            Place::TakenAt {
                country,
                city,
                district,
            } => [drive.to_string(), tr("Places"), country_label(country)]
                .into_iter()
                .chain(city.clone())
                .chain(district.clone())
                .collect(),
            Place::UnnamedPlaces => vec![drive.to_string(), tr("Places"), tr("Not named yet")],
            Place::NoPosition => vec![drive.to_string(), tr("Places"), tr("No position")],
            Place::CanBorrow => vec![
                drive.to_string(),
                tr("Places"),
                tr("Position can be borrowed"),
            ],
            Place::BorrowingRefused => vec![
                drive.to_string(),
                tr("Places"),
                tr("Borrowed position refused"),
            ],
            Place::Map => vec![drive.to_string(), tr("Places"), tr("Map")],
            Place::Timeline => vec![drive.to_string(), tr("Timeline")],
            Place::Albums => vec![drive.to_string(), tr("Albums")],
            Place::Away { album, .. } => vec![tr("Albums"), album.clone()],
            Place::Shared(_) => vec![tr("Shared albums")],
            Place::Keywords => vec![drive.to_string(), tr("Keywords")],
            Place::Keyword(word) => vec![
                drive.to_string(),
                tr("Keywords"),
                crate::keywords::shown(word).to_string(),
            ],
            Place::KeywordGroup(branch, group) => [drive.to_string(), tr("Keywords")]
                .into_iter()
                .chain([branch_name(*branch)])
                .chain((!group.is_empty()).then(|| group_name(group)))
                .collect(),
            Place::People => vec![drive.to_string(), tr("People")],
            Place::Faces(set) => vec![drive.to_string(), tr("People"), face_set_label(set)],
            Place::Search(text) => vec![drive.to_string(), tr("Search"), text.clone()],
            Place::Memories => vec![drive.to_string(), tr("Memories")],
            Place::Memory(subject) => vec![
                drive.to_string(),
                tr("Memories"),
                // Which way the seasons go is not known from here.
                crate::memories::title(subject, false),
            ],
            Place::Import => vec![tr("Import")],
            Place::Verify => vec![tr("Verify")],
            Place::GettingStarted => vec![tr("Getting started")],
            Place::Settings => vec![tr("Settings")],
            Place::Help => vec![tr("Documentation")],
            Place::Asked(sentence) => vec![sentence.clone()],
        };
        parts.join(SEPARATOR)
    }

    /// One line of the bookmarks file.
    pub fn to_line(&self) -> String {
        match self {
            Place::Home => "home".to_string(),
            Place::Year(year) => format!("year {year}"),
            Place::Month(year, month) => format!("month {year} {month}"),
            Place::NoAlbum => "no-album".to_string(),
            Place::Album(album) => format!("album {}", album.relative_path()),
            Place::AlbumFolder(path) => format!("under {path}"),
            Place::TakenIn(year, month) => format!("taken {year} {month}"),
            Place::TakenInYear(year) => format!("takenyear {year}"),
            Place::TakenOn(day) => format!("takenon {}", day.format("%Y-%m-%d")),
            // Names hold spaces: the parts are set apart by tabs.
            Place::TakenAt {
                country,
                city,
                district,
            } => ["at", country.as_str()]
                .into_iter()
                .chain(city.as_deref())
                .chain(district.as_deref())
                .collect::<Vec<_>>()
                .join("\t"),
            Place::UnnamedPlaces => "unnamed".to_string(),
            Place::NoPosition => "noposition".to_string(),
            Place::CanBorrow => "canborrow".to_string(),
            Place::BorrowingRefused => "refused".to_string(),
            Place::Map => "map".to_string(),
            Place::Timeline => "timeline".to_string(),
            Place::Albums => "albums".to_string(),
            Place::Away { copy, album } => format!("away\t{copy}\t{album}"),
            Place::Shared(id) => format!("shared {id}"),
            Place::Keywords => "keywords".to_string(),
            // A keyword may hold spaces: a tab sets it apart.
            Place::Keyword(word) => format!("keyword\t{word}"),
            Place::KeywordGroup(branch, group) => {
                format!("keywords\t{}\t{group}", branch.as_str())
            }
            Place::People => "people".to_string(),
            Place::Faces(FaceSet::Person(name)) => format!("person\t{name}"),
            Place::Faces(FaceSet::Group(group)) => format!("facegroup {group}"),
            Place::Faces(FaceSet::Alone) => "facesalone".to_string(),
            Place::Faces(FaceSet::SetAside) => "facesaside".to_string(),
            Place::Search(text) | Place::Asked(text) => format!("search\t{text}"),
            Place::Memories => "memories".to_string(),
            Place::Memory(subject) => format!("memory\t{}", subject.to_line()),
            Place::Import => "import".to_string(),
            Place::Verify => "verify".to_string(),
            Place::GettingStarted => "start".to_string(),
            Place::Settings => "settings".to_string(),
            Place::Help => "help".to_string(),
        }
    }

    pub fn from_line(line: &str) -> Option<Place> {
        if let Some(path) = line.strip_prefix("album ") {
            return AlbumTarget::from_relative_path(path).map(Place::Album);
        }
        if let Some(path) = line.strip_prefix("under ") {
            return Some(Place::AlbumFolder(path.to_string()));
        }
        if let Some(parts) = line.strip_prefix("at\t") {
            let mut parts = parts.split('\t').map(str::to_string);
            return Some(Place::TakenAt {
                country: parts.next()?,
                city: parts.next(),
                district: parts.next(),
            });
        }
        if let Some(word) = line.strip_prefix("keyword\t") {
            return Some(Place::Keyword(word.to_string()));
        }
        if let Some(parts) = line.strip_prefix("keywords\t") {
            let (branch, group) = parts.split_once('\t')?;
            return Some(Place::KeywordGroup(
                Branch::parse(branch)?,
                group.to_string(),
            ));
        }
        if let Some(parts) = line.strip_prefix("away\t") {
            let (copy, album) = parts.split_once('\t')?;
            return Some(Place::Away {
                copy: copy.to_string(),
                album: album.to_string(),
            });
        }
        if let Some(name) = line.strip_prefix("person\t") {
            return Some(Place::Faces(FaceSet::Person(name.to_string())));
        }
        if let Some(text) = line.strip_prefix("search\t") {
            return Some(Place::Search(text.to_string()));
        }
        if let Some(subject) = line.strip_prefix("memory\t") {
            return Subject::from_line(subject).map(Place::Memory);
        }
        if let Some(day) = line.strip_prefix("takenon ") {
            return NaiveDate::parse_from_str(day, "%Y-%m-%d")
                .ok()
                .map(Place::TakenOn);
        }
        let mut words = line.split(' ');
        let kind = words.next()?;
        let mut number = || words.next()?.parse::<i64>().ok();
        Some(match kind {
            "home" => Place::Home,
            "import" => Place::Import,
            "verify" => Place::Verify,
            "start" => Place::GettingStarted,
            "settings" => Place::Settings,
            "help" => Place::Help,
            "unnamed" => Place::UnnamedPlaces,
            "noposition" => Place::NoPosition,
            "canborrow" => Place::CanBorrow,
            "refused" => Place::BorrowingRefused,
            "map" => Place::Map,
            "timeline" => Place::Timeline,
            "albums" => Place::Albums,
            "no-album" => Place::NoAlbum,
            "memories" => Place::Memories,
            "shared" => Place::Shared(number()? as u32),
            "keywords" => Place::Keywords,
            "people" => Place::People,
            "facegroup" => Place::Faces(FaceSet::Group(number()? as usize)),
            "facesalone" => Place::Faces(FaceSet::Alone),
            "facesaside" => Place::Faces(FaceSet::SetAside),
            "year" => Place::Year(number()? as i32),
            "month" => Place::Month(number()? as i32, number()? as u32),
            "taken" => Place::TakenIn(number()? as i32, number()? as u32),
            "takenyear" => Place::TakenInYear(number()? as i32),
            _ => return None,
        })
    }
}

/// What a set of faces is called in lists. Groups are numbered from 1.
pub fn face_set_label(set: &FaceSet) -> String {
    match set {
        FaceSet::Person(name) => name.clone(),
        FaceSet::Group(group) => format!("{} {}", tr("Not named"), group + 1),
        FaceSet::Alone => tr("Like no other"),
        FaceSet::SetAside => tr("Set aside"),
    }
}

/// What a country is called in lists: its name, or a word for the places
/// whose country the service does not tell.
pub fn country_label(country: &str) -> String {
    if country.is_empty() {
        tr("Elsewhere")
    } else {
        country.to_string()
    }
}

/// The name of a branch of the tree of keywords.
pub fn branch_name(branch: Branch) -> String {
    match branch {
        Branch::People => tr("People"),
        Branch::Activity => tr("Activity and event"),
        Branch::Setting => tr("Place and setting"),
        Branch::Nature => tr("Nature"),
        Branch::Object => tr("Object"),
        Branch::Building => tr("Building and art"),
        Branch::Brand => tr("Brand and text"),
        Branch::Look => tr("Look"),
        Branch::Mood => tr("Mood"),
        Branch::Unsorted => tr("Unsorted"),
    }
}

/// The name of a group of keywords: one of those there are from the start,
/// or one the user made, which is as it was typed.
pub fn group_name(group: &str) -> String {
    match group {
        "Furniture" => tr("Furniture"),
        "Clothing" => tr("Clothing"),
        "Accessory" => tr("Accessory"),
        "Device" => tr("Device"),
        "Instrument" => tr("Instrument"),
        "Food" => tr("Food"),
        "Vehicle" => tr("Vehicle"),
        "Tool" => tr("Tool"),
        "Household" => tr("Household"),
        "Toy" => tr("Toy"),
        "Age and gender" => tr("Age and gender"),
        "Job" => tr("Job"),
        "Body" => tr("Body"),
        "Group" => tr("Group"),
        "Event" => tr("Event"),
        "Sport" => tr("Sport"),
        "Gesture" => tr("Gesture"),
        "Work" => tr("Work"),
        "Leisure" => tr("Leisure"),
        "Indoors" => tr("Indoors"),
        "Outdoors" => tr("Outdoors"),
        "Kind of place" => tr("Kind of place"),
        "Animal" => tr("Animal"),
        "Plant" => tr("Plant"),
        "Landscape" => tr("Landscape"),
        "Weather" => tr("Weather"),
        "Element" => tr("Element"),
        "House" => tr("House"),
        "Religious" => tr("Religious"),
        "Public" => tr("Public"),
        "Part" => tr("Part"),
        "Art" => tr("Art"),
        "Sign" => tr("Sign"),
        "Name" => tr("Name"),
        "Colour" => tr("Colour"),
        "Light" => tr("Lighting"),
        "Pattern" => tr("Pattern"),
        "Shot" => tr("Shot"),
        "Feeling" => tr("Feeling"),
        "Other" => tr("Other"),
        made => made.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyword_is_shown_with_what_it_hangs_from_unfolded() {
        let open = |group: &str| Fold::Under(Place::KeywordGroup(Branch::Nature, group.into()));
        let mut folded = vec![Fold::Category(Section::Keywords), open("")];
        Fold::open_keywords(&mut folded, Branch::Nature, "Animals");
        assert_eq!(folded, [open(""), open("Animals")]);
        // One right under its branch, or what is open already, adds nothing.
        Fold::open_keywords(&mut folded, Branch::Nature, "");
        assert_eq!(folded, [open(""), open("Animals")]);
    }

    #[test]
    fn an_album_is_found_again_by_what_is_remembered_of_it() {
        let album = AlbumTarget::from_relative_path("2026/2026-08 Shoot").unwrap();
        for place in [
            Place::Album(album),
            Place::AlbumFolder("2026/2026-08 Shoot".to_string()),
        ] {
            let key = place.album_key().unwrap();
            assert_eq!(Place::of_album_key(&key), Some(place));
        }
        assert_eq!(Place::Timeline.album_key(), None);
        assert_eq!(Place::of_album_key(""), None);
    }

    #[test]
    fn sets_of_faces_survive_the_bookmarks_file() {
        assert_eq!(
            Place::from_line(&Place::People.to_line()),
            Some(Place::People)
        );
        for set in [
            FaceSet::Person("Sarah B.".to_string()),
            FaceSet::Group(3),
            FaceSet::Alone,
            FaceSet::SetAside,
        ] {
            let place = Place::Faces(set);
            assert_eq!(Place::from_line(&place.to_line()), Some(place.clone()));
        }
        assert_eq!(
            Place::Faces(FaceSet::Group(0)).trail("Photos2026"),
            "Photos2026 › People › Not named 1"
        );
    }

    #[test]
    fn a_keyword_of_several_words_survives_the_bookmarks_file() {
        let place = Place::Keyword("jardin des plantes".to_string());
        assert_eq!(Place::from_line(&place.to_line()), Some(place.clone()));
        assert_eq!(
            place.trail("Photos2026"),
            "Photos2026 › Keywords › jardin des plantes"
        );
    }

    #[test]
    fn every_place_survives_the_bookmarks_file() {
        let album = Place::Album(AlbumTarget::Album {
            year: 2026,
            month: 8,
            name: "Concert à Paris 2".to_string(),
        });
        for place in [
            Place::Home,
            Place::Year(2026),
            Place::Month(2026, 12),
            Place::NoAlbum,
            album,
            Place::AlbumFolder("Concert à Paris 2/2026/2026-08".to_string()),
            Place::Search("stars:4+ label:red \"jardin des plantes\"".to_string()),
            Place::Memory(Subject::Album("Concert à Paris".to_string())),
            Place::KeywordGroup(Branch::Object, "Furniture".to_string()),
            Place::KeywordGroup(Branch::Mood, String::new()),
            Place::TakenIn(2026, 8),
            Place::TakenInYear(2026),
            Place::TakenOn(NaiveDate::from_ymd_opt(2026, 8, 3).unwrap()),
            Place::TakenAt {
                country: "France".to_string(),
                city: None,
                district: None,
            },
            Place::TakenAt {
                country: "United States".to_string(),
                city: Some("New York".to_string()),
                district: Some("Upper West Side".to_string()),
            },
            Place::UnnamedPlaces,
            Place::NoPosition,
            Place::CanBorrow,
            Place::BorrowingRefused,
            Place::Map,
            Place::Timeline,
            Place::Albums,
            Place::Away {
                copy: "0a1b".to_string(),
                album: "A week in Rome".to_string(),
            },
            Place::Shared(3),
            Place::Memories,
            Place::Keywords,
            Place::Import,
            Place::Verify,
            Place::GettingStarted,
            Place::Settings,
            Place::Help,
        ] {
            assert_eq!(Place::from_line(&place.to_line()), Some(place));
        }
        assert_eq!(Place::from_line("nonsense"), None);
        assert_eq!(Place::from_line("month 2026"), None);
    }

    #[test]
    fn the_trail_of_a_place_goes_from_the_country_to_the_district() {
        let pigalle = Place::TakenAt {
            country: "France".to_string(),
            city: Some("Paris".to_string()),
            district: Some("Pigalle".to_string()),
        };
        assert_eq!(
            pigalle.trail("Photos2026"),
            "Photos2026 › Places › France › Paris › Pigalle"
        );
    }

    #[test]
    fn folded_categories_survive_their_file() {
        assert_eq!(Fold::folded_in(&Fold::to_text(&[])), []);
        let folded = [
            Fold::Category(Section::Albums),
            Fold::Under(Place::Year(2026)),
            Fold::Opened(Place::Year(2025)),
            Fold::Under(Place::TakenAt {
                country: "Costa Rica".to_string(),
                city: Some("San José".to_string()),
                district: None,
            }),
            Fold::Category(Section::Places),
        ];
        assert_eq!(Fold::folded_in(&Fold::to_text(&folded)), folded);
        assert_eq!(
            // The folders had a heading of their own once.
            Fold::folded_in("nonsense\nfolders\ndates\n"),
            [Fold::Category(Section::Dates)]
        );
    }

    #[test]
    fn the_trail_is_the_path_down_to_the_album() {
        let album = Place::Album(AlbumTarget::Album {
            year: 2026,
            month: 8,
            name: "Poudenas".to_string(),
        });
        assert_eq!(
            album.trail("Photos2026"),
            "Photos2026 › 2026 › 2026-08 Poudenas"
        );
    }
}
