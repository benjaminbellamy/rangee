//! Old photos brought back: which memories there are on a day, which of
//! them to show, and the photos of each. No model is asked: only what the
//! index holds of the photos counts, and a bit of chance that is the same
//! all day long.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Bound;

use chrono::{Datelike, Months, NaiveDate, NaiveDateTime, TimeDelta};

use crate::Result;
use crate::alike::{SAME_SERIES, Sketch, likeness, look_alike};
use crate::film::is_film;
use crate::library_db::{AlbumTarget, Library, PhotoRow};
use crate::mosaic::is_mosaic;

/// How many photos a memory holds at most.
const MOST_PHOTOS: usize = 15;
/// A day long ago is told of with fewer photos than the rest.
const LEAST_PHOTOS_OF_A_DAY: usize = 3;
const LEAST_PHOTOS: usize = 8;
/// The fewest a memory shows, once only the good ones are left, and one of
/// those that look alike.
const LEAST_SHOWN: usize = 3;
/// What makes a photo a good one: that many hearts, or that many sparkles
/// when the user said nothing of it. One heart less needs both.
const GOOD_HEARTS: u8 = 4;
const GOOD_SPARKLES: u8 = 4;
/// How much two photos of a memory may differ and still look alike, in
/// percent: more than in an album, where nothing is to be hidden by mistake.
/// Found by eye, on portraits of the same person in the same chair.
const MUCH_ALIKE: u32 = 55;
/// How far from today's date a photo of a past year may be, in days.
const AROUND: i64 = 3;
/// An album, or some days at one place, is no memory before that.
const OLD_ENOUGH: Months = Months::new(6);
/// Days at one place go on over a pause of this many days.
const PAUSE_OF_A_STAY: i64 = 2;
/// On how many different days people are on one photo to be regularly
/// together.
const LEAST_DAYS_TOGETHER: usize = 3;
/// How long a memory rests once shown, while there are others.
const REST: Months = Months::new(3);
/// Around a date, the days before showed much the same photos.
const REST_OF_A_DAY: TimeDelta = TimeDelta::days(2 * AROUND + 1);

/// What a memory is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    /// The days around this one, of a past year.
    Day(NaiveDate),
    Person(String),
    /// Two people or more on the same photos, by name order.
    Together(Vec<String>),
    /// An album, by its name.
    Album(String),
    /// Some days in a city, of photos that are in no album.
    Stay {
        country: String,
        city: String,
        first: NaiveDate,
        last: NaiveDate,
    },
    Year(i32),
    /// Three months: 0 begins in December of the year, 1 in March, 2 in
    /// June, 3 in September.
    Season(i32, u32),
}

/// The kinds of memories, that take turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Day,
    People,
    /// People who are regularly together.
    Together,
    Event,
    Period,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Day,
        Kind::People,
        Kind::Together,
        Kind::Event,
        Kind::Period,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Day => "day",
            Kind::People => "people",
            Kind::Together => "together",
            Kind::Event => "event",
            Kind::Period => "period",
        }
    }
}

/// What the user does not want to see come back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refused {
    pub kinds: Vec<Kind>,
    pub subjects: Vec<Subject>,
}

impl Refused {
    /// Takes out the photos of the people refused: they are to come back
    /// under no other title either.
    pub fn leave(&self, mut photos: Vec<Photo>) -> Vec<Photo> {
        photos.retain(|photo| {
            !self
                .subjects
                .iter()
                .any(|refused| matches!(refused, Subject::Person(_)) && refused.holds(photo))
        });
        photos
    }

    pub fn holds(&self, subject: &Subject) -> bool {
        self.kinds.contains(&subject.kind())
            || self.subjects.iter().any(|refused| {
                refused.is_much_like(subject)
                    || matches!(refused, Subject::Person(name)
                        if subject.people().contains(&name.as_str()))
            })
    }
}

impl Subject {
    pub fn kind(&self) -> Kind {
        match self {
            Subject::Day(_) => Kind::Day,
            Subject::Person(_) => Kind::People,
            Subject::Together(_) => Kind::Together,
            Subject::Album(_) | Subject::Stay { .. } => Kind::Event,
            Subject::Year(_) | Subject::Season(..) => Kind::Period,
        }
    }

    /// The same, or around the same date: two days that are close show
    /// much the same photos.
    fn is_much_like(&self, other: &Subject) -> bool {
        match (self, other) {
            (Subject::Day(one), Subject::Day(other)) => (*one - *other).abs() < REST_OF_A_DAY,
            _ => self == other,
        }
    }

    /// One line, where names are set apart by tabs.
    pub fn to_line(&self) -> String {
        match self {
            Subject::Day(day) => format!("day\t{day}"),
            Subject::Person(name) => format!("person\t{name}"),
            Subject::Together(names) => format!("together\t{}", names.join("\t")),
            Subject::Album(name) => format!("album\t{name}"),
            Subject::Stay {
                country,
                city,
                first,
                last,
            } => format!("stay\t{country}\t{city}\t{first}\t{last}"),
            Subject::Year(year) => format!("year\t{year}"),
            Subject::Season(year, quarter) => format!("season\t{year}\t{quarter}"),
        }
    }

    pub fn from_line(line: &str) -> Option<Subject> {
        let parts: Vec<&str> = line.split('\t').collect();
        Some(match parts[..] {
            ["day", day] => Subject::Day(day.parse().ok()?),
            ["person", name] => Subject::Person(name.to_string()),
            ["together", ref names @ ..] if names.len() > 1 => {
                Subject::Together(names.iter().map(|name| name.to_string()).collect())
            }
            ["album", name] => Subject::Album(name.to_string()),
            ["stay", country, city, first, last] => Subject::Stay {
                country: country.to_string(),
                city: city.to_string(),
                first: first.parse().ok()?,
                last: last.parse().ok()?,
            },
            ["year", year] => Subject::Year(year.parse().ok()?),
            ["season", year, quarter] => {
                let quarter = quarter.parse().ok().filter(|quarter| *quarter < 4)?;
                Subject::Season(year.parse().ok()?, quarter)
            }
            _ => return None,
        })
    }

    /// Those it is about, if it is about people.
    pub fn people(&self) -> Vec<&str> {
        match self {
            Subject::Person(name) => vec![name],
            Subject::Together(names) => names.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        }
    }

    fn holds(&self, photo: &Photo) -> bool {
        match self {
            Subject::Day(day) => (photo.day - *day).num_days().abs() <= AROUND,
            Subject::Album(name) => photo.album_name.as_deref() == Some(name),
            Subject::Stay {
                country,
                city,
                first,
                last,
            } => {
                photo.is_in(country, city)
                    && photo.album_name.is_none()
                    && (*first..=*last).contains(&photo.day)
            }
            Subject::Year(year) => photo.day.year() == *year,
            Subject::Season(year, quarter) => season_of(photo.day) == (*year, *quarter),
            Subject::Person(_) | Subject::Together(_) => self
                .people()
                .iter()
                .all(|name| photo.people.iter().any(|one| one == name)),
        }
    }

    /// The parts its photos are taken from in turn, so that no day, no year
    /// of a person and no month of people together takes the whole room.
    fn part_of(&self, photo: &Photo) -> i32 {
        match self {
            Subject::Person(_) => photo.day.year(),
            Subject::Together(_) => photo.day.year() * 12 + photo.day.month0() as i32,
            _ => photo.day.num_days_from_ce(),
        }
    }

    fn least_photos(&self) -> usize {
        match self {
            Subject::Day(_) => LEAST_PHOTOS_OF_A_DAY,
            _ => LEAST_PHOTOS,
        }
    }
}

/// The year a season began in, and which it is: see [`Subject::Season`].
fn season_of(day: NaiveDate) -> (i32, u32) {
    let year = match day.month() {
        1 | 2 => day.year() - 1,
        _ => day.year(),
    };
    (year, day.month() % 12 / 3)
}

/// The first day after a season.
fn end_of_season(year: i32, quarter: u32) -> Option<NaiveDate> {
    match quarter {
        0 => NaiveDate::from_ymd_opt(year + 1, 3, 1),
        _ => NaiveDate::from_ymd_opt(year, 3 * quarter + 3, 1),
    }
}

/// What counts of a photo to remember it.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// Relative path of its folder, and its name there.
    pub album: String,
    pub stem: String,
    pub taken_at: String,
    pub day: NaiveDate,
    pub album_name: Option<String>,
    /// Given by the user, 0 for none.
    pub hearts: u8,
    /// Given by rangée; `None` when it was not measured.
    pub sparkles: Option<u8>,
    /// Those the user named on it.
    pub people: Vec<String>,
    /// The country and the city.
    pub city: Option<(String, String)>,
    /// Taken south of the equator, where the seasons are the other way.
    pub south: bool,
}

impl Photo {
    fn is_in(&self, country: &str, city: &str) -> bool {
        self.city
            .as_ref()
            .is_some_and(|(of, name)| of == country && name == city)
    }

    /// Whether it is one of the best; `None` when nothing is known of it.
    fn is_good(&self) -> Option<bool> {
        let sparkles = self.sparkles.map(|sparkles| sparkles >= GOOD_SPARKLES);
        match self.hearts {
            0 => sparkles,
            GOOD_HEARTS.. => Some(true),
            hearts => Some(hearts + 1 == GOOD_HEARTS && sparkles.unwrap_or(true)),
        }
    }

    /// How much it deserves to be seen again: what the user said of it
    /// first, then what rangée did, then chance.
    fn worth(&self, seed: &str) -> f64 {
        // More than all the sparkles together.
        const HEART: f64 = 6.0;
        // Not measured is neither good nor bad.
        let said = HEART * f64::from(self.hearts) + self.sparkles.map_or(2.5, f64::from);
        let drawn = chance(&[seed, &self.album, &self.stem]);
        said + drawn as f64 / u64::MAX as f64
    }
}

/// Tells the photos that show nearly the same thing, whenever they were
/// taken, by their small pictures.
pub struct Eye<'a> {
    library: &'a Library,
    /// Looked at already: each is compared with many others.
    sketches: HashMap<(String, String), Option<Sketch>>,
}

impl<'a> Eye<'a> {
    pub fn new(library: &'a Library) -> Eye<'a> {
        Eye {
            library,
            sketches: HashMap::new(),
        }
    }

    fn look_at(&mut self, photo: &Photo) -> Result<(String, String)> {
        let key = (photo.album.clone(), photo.stem.clone());
        if !self.sketches.contains_key(&key) {
            let sketch = self.library.sketch(&photo.album, &photo.stem)?;
            self.sketches.insert(key.clone(), sketch);
        }
        Ok(key)
    }
}

/// Whether two photos show nearly the same thing.
pub trait Alike {
    fn alike(&mut self, one: &Photo, other: &Photo) -> Result<bool>;
}

impl Alike for Eye<'_> {
    /// Those of one minute are, whatever they show. A photo without a small
    /// picture is like no other.
    fn alike(&mut self, one: &Photo, other: &Photo) -> Result<bool> {
        let at = |photo: &Photo| photo.taken_at.parse::<NaiveDateTime>().ok();
        if let (Some(one), Some(other)) = (at(one), at(other))
            && (one - other).num_seconds().abs() < SAME_SERIES
        {
            return Ok(true);
        }
        let (one, other) = (self.look_at(one)?, self.look_at(other)?);
        Ok(match (&self.sketches[&one], &self.sketches[&other]) {
            (Some(one), Some(other)) => look_alike(likeness(one, other), MUCH_ALIKE),
            _ => false,
        })
    }
}

/// A memory with its photos.
#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    pub subject: Subject,
    /// The folder and the name of each, in the order they were taken.
    pub photos: Vec<(String, String)>,
    /// The one that stands for it, among them.
    pub cover: usize,
    /// The days of the first and of the last one.
    pub first: NaiveDate,
    pub last: NaiveDate,
    /// Most were taken south of the equator.
    pub south: bool,
}

/// A number that looks drawn by chance, and is the same for the same words
/// on every computer: FNV-1a, then mixed, since it barely changes the high
/// bits for the last letters.
fn chance(words: &[&str]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for word in words {
        for byte in word.bytes().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash = (hash ^ (hash >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash = (hash ^ (hash >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    hash ^ (hash >> 33)
}

/// The photos that may come back: neither the videos, nor those marked for
/// the trash, nor those that do not say when they were taken; of each group
/// that look alike, only the one the user likes best, else the best one.
/// `language` is that of the place names, `difference` as for
/// [`Library::alike_photos`].
pub fn photos_to_remember(
    library: &Library,
    language: &str,
    difference: u32,
) -> Result<Vec<Photo>> {
    let key = |album: &str, stem: &str| (album.to_string(), stem.to_lowercase());
    let hearts: HashMap<_, u8> = library
        .annotated()?
        .into_iter()
        .map(|(album, stem, said)| (key(&album, &stem), said.stars))
        .collect();
    let sparkles: HashMap<_, u8> = library
        .automatic_stars()?
        .into_iter()
        .map(|(album, stem, stars)| (key(&album, &stem), stars))
        .collect();
    let mut people: HashMap<_, Vec<String>> = HashMap::new();
    for (album, stem, person) in library.people_of_photos()? {
        people.entry(key(&album, &stem)).or_default().push(person);
    }
    let mut places = HashMap::new();
    for photo in library.photos_on_map(language)? {
        let path = photo.picture.with_extension("");
        // Raw files stand in a folder of their own beside the others.
        let Some(stem) = path.file_name().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let folder = photo
            .picture
            .ancestors()
            .skip(1)
            .find(|folder| !folder.ends_with(crate::names::RAW_DIR))
            .map(|folder| folder.to_string_lossy().into_owned())
            .unwrap_or_default();
        let city = photo
            .place
            .filter(|place| !place.city.is_empty())
            .map(|place| (place.country, place.city));
        places.insert(key(&folder, stem), (city, photo.latitude < 0.0));
    }
    let mut left_out = HashSet::new();
    for group in library.ranked_groups(difference)? {
        // The best comes first: it stays when the user likes none better.
        let kept = group
            .iter()
            .enumerate()
            .max_by_key(|(place, one)| {
                let liked = hearts.get(&key(&one.album, &one.stem)).copied();
                (liked.unwrap_or(0), Reverse(*place))
            })
            .map(|(place, _)| place);
        for (place, one) in group.iter().enumerate() {
            if Some(place) != kept {
                left_out.insert(key(&one.album, &one.stem));
            }
        }
    }
    let to_photo = |photo: PhotoRow| {
        let known = key(&photo.album, &photo.stem);
        if photo.marked
            || !photo.dated
            || is_film(&photo.viewable_file)
            || is_mosaic(&photo.viewable_file)
            || left_out.contains(&known)
        {
            return None;
        }
        // Dates are stored as `2026-08-12T20:22:40`.
        let day = photo.taken_at.get(..10)?.parse().ok()?;
        let (city, south) = places.get(&known).cloned().unwrap_or_default();
        Some(Photo {
            day,
            album_name: AlbumTarget::from_relative_path(&photo.album)
                .and_then(|album| album.name().map(str::to_string)),
            hearts: hearts.get(&known).copied().unwrap_or(0),
            sparkles: sparkles.get(&known).copied(),
            people: people.get(&known).cloned().unwrap_or_default(),
            city,
            south,
            album: photo.album,
            stem: photo.stem,
            taken_at: photo.taken_at,
        })
    };
    Ok(library
        .photos_newest_first()?
        .into_iter()
        .rev()
        .filter_map(to_photo)
        .collect())
}

/// The photos of a memory as they are now, without those that left.
pub fn photos_of(library: &Library, memory: &Memory) -> Result<Vec<PhotoRow>> {
    let mut wanted: BTreeMap<&str, HashSet<&str>> = BTreeMap::new();
    for (album, stem) in &memory.photos {
        wanted.entry(album).or_default().insert(stem);
    }
    let mut photos = Vec::new();
    for (album, stems) in wanted {
        let held = library.photos_in_album(album)?;
        photos.extend(
            held.into_iter()
                .filter(|photo| stems.contains(photo.stem.as_str())),
        );
    }
    photos.sort_by(|a, b| (&a.taken_at, &a.stem).cmp(&(&b.taken_at, &b.stem)));
    Ok(photos)
}

/// The memory of a subject, or `None` when too few photos are left for it.
pub fn memory_of(
    photos: &[Photo],
    subject: &Subject,
    eye: &mut impl Alike,
) -> Result<Option<Memory>> {
    beside(photos, subject, &[], eye)
}

/// The memories of these subjects, to be shown side by side.
pub fn memories_of(
    photos: &[Photo],
    subjects: &[Subject],
    eye: &mut impl Alike,
) -> Result<Vec<Memory>> {
    let mut memories = Vec::new();
    for subject in subjects {
        memories.extend(beside(photos, subject, &memories, eye)?);
    }
    Ok(memories)
}

/// The memory of a subject, that another photo stands for than those of
/// `others` when it can: its best photos only, and no two that look alike.
fn beside(
    photos: &[Photo],
    subject: &Subject,
    others: &[Memory],
    eye: &mut impl Alike,
) -> Result<Option<Memory>> {
    let seed = subject.to_line();
    let mut parts: BTreeMap<i32, Vec<(f64, &Photo)>> = BTreeMap::new();
    let mut south = 0_usize;
    let held: Vec<&Photo> = photos.iter().filter(|photo| subject.holds(photo)).collect();
    if held.len() < subject.least_photos() {
        return Ok(None);
    }
    let good = held.iter().filter(|photo| photo.is_good() == Some(true));
    // Too few are known to be good: those nobody judged may be as well.
    let with_unknown = good.count() < LEAST_SHOWN;
    for photo in &held {
        south += usize::from(photo.south);
        if !photo.is_good().unwrap_or(with_unknown) {
            continue;
        }
        parts
            .entry(subject.part_of(photo))
            .or_default()
            .push((photo.worth(&seed), photo));
    }
    // The best of each part, then the second of each, and so on.
    let mut turns: Vec<(usize, f64, &Photo)> = Vec::new();
    for part in parts.values_mut() {
        part.sort_by(|a, b| b.0.total_cmp(&a.0));
        turns.extend(
            part.iter()
                .enumerate()
                .map(|(turn, (worth, photo))| (turn, *worth, *photo)),
        );
    }
    turns.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut shown: Vec<(usize, f64, &Photo)> = Vec::new();
    for turn in turns {
        if shown.len() == MOST_PHOTOS {
            break;
        }
        let mut seen = false;
        for (.., photo) in &shown {
            seen = seen || eye.alike(photo, turn.2)?;
        }
        if !seen {
            shown.push(turn);
        }
    }
    if shown.len() < LEAST_SHOWN {
        return Ok(None);
    }
    let mut turns = shown;
    turns.sort_by(|a, b| (&a.2.taken_at, &a.2.stem).cmp(&(&b.2.taken_at, &b.2.stem)));
    let is_new = |photo: &Photo| {
        others.iter().all(|other| {
            let (album, stem) = &other.photos[other.cover];
            (album, stem) != (&photo.album, &photo.stem)
        })
    };
    let cover = (0..turns.len()).max_by(|a, b| {
        let ((_, a, one), (_, b, other)) = (&turns[*a], &turns[*b]);
        (is_new(one).cmp(&is_new(other))).then(a.total_cmp(b))
    });
    let (Some(cover), Some(first), Some(last)) = (cover, turns.first(), turns.last()) else {
        return Ok(None);
    };
    Ok(Some(Memory {
        subject: subject.clone(),
        cover,
        first: first.2.day,
        last: last.2.day,
        south: 2 * south > held.len(),
        photos: turns
            .into_iter()
            .map(|(_, _, photo)| (photo.album.clone(), photo.stem.clone()))
            .collect(),
    }))
}

/// The people who are regularly together, two or more, by name order, each
/// with the days they were on one photo. Those who only are with someone
/// else each time are told with that one.
fn together(photos: &[Photo]) -> HashMap<Vec<String>, BTreeSet<NaiveDate>> {
    let mut on_photos: HashMap<BTreeSet<&str>, BTreeSet<NaiveDate>> = HashMap::new();
    for photo in photos.iter().filter(|photo| photo.people.len() > 1) {
        let people = photo.people.iter().map(String::as_str).collect();
        on_photos.entry(people).or_default().insert(photo.day);
    }
    // All those of one photo, and any two of them.
    let mut asked: HashSet<BTreeSet<&str>> = on_photos.keys().cloned().collect();
    for people in on_photos.keys() {
        for one in people {
            let others = people.range::<str, _>((Bound::Excluded(*one), Bound::Unbounded));
            asked.extend(others.map(|other| BTreeSet::from([*one, *other])));
        }
    }
    let mut days_of: Vec<(BTreeSet<&str>, BTreeSet<NaiveDate>)> = asked
        .into_iter()
        .map(|people| {
            let with_them = on_photos.iter().filter(|(on, _)| people.is_subset(on));
            let days = with_them.flat_map(|(_, days)| days).copied().collect();
            (people, days)
        })
        .filter(|(_, days): &(_, BTreeSet<_>)| days.len() >= LEAST_DAYS_TOGETHER)
        .collect();
    // The larger groups first: what they tell of is not told again.
    days_of.sort_by_key(|(people, _)| Reverse(people.len()));
    let mut kept: Vec<(BTreeSet<&str>, BTreeSet<NaiveDate>)> = Vec::new();
    for (people, days) in days_of {
        let told = kept
            .iter()
            .any(|(more, same)| people.is_subset(more) && *same == days);
        if !told {
            kept.push((people, days));
        }
    }
    kept.into_iter()
        .map(|(people, days)| (people.into_iter().map(str::to_string).collect(), days))
        .collect()
}

/// All that could be remembered on a day, however few photos there are.
fn subjects(photos: &[Photo], today: NaiveDate) -> BTreeSet<Subject> {
    let mut found = BTreeSet::new();
    let years: BTreeSet<i32> = photos.iter().map(|photo| photo.day.year()).collect();
    for year in &years {
        if *year < today.year() {
            // The 29th of February is the 28th of most years.
            let day = today.with_year(*year).or_else(|| {
                today
                    .pred_opt()
                    .and_then(|yesterday| yesterday.with_year(*year))
            });
            found.extend(day.map(Subject::Day));
        }
        // The one that ends is over in its last days.
        if *year < today.year()
            || (*year == today.year() && today.month() == 12 && today.day() >= 26)
        {
            found.insert(Subject::Year(*year));
        }
    }
    let mut years_of: HashMap<Subject, BTreeSet<i32>> = HashMap::new();
    let mut last_of: HashMap<&str, NaiveDate> = HashMap::new();
    let mut days_in: BTreeMap<&(String, String), BTreeSet<NaiveDate>> = BTreeMap::new();
    for photo in photos {
        let (year, quarter) = season_of(photo.day);
        if end_of_season(year, quarter).is_some_and(|end| end <= today) {
            found.insert(Subject::Season(year, quarter));
        }
        for one in &photo.people {
            let years = years_of.entry(Subject::Person(one.clone())).or_default();
            years.insert(photo.day.year());
        }
        match (&photo.album_name, &photo.city) {
            (Some(name), _) => {
                let last = last_of.entry(name).or_insert(photo.day);
                *last = photo.day.max(*last);
            }
            (None, Some(city)) => {
                days_in.entry(city).or_default().insert(photo.day);
            }
            (None, None) => {}
        }
    }
    found.extend(
        years_of
            .into_iter()
            .filter(|(_, years)| years.len() > 1)
            .map(|(subject, _)| subject),
    );
    found.extend(together(photos).into_keys().map(Subject::Together));
    let old = |last: NaiveDate| last + OLD_ENOUGH <= today;
    found.extend(
        last_of
            .into_iter()
            .filter(|(_, last)| old(*last))
            .map(|(name, _)| Subject::Album(name.to_string())),
    );
    for ((country, city), days) in days_in {
        let mut stays: Vec<(NaiveDate, NaiveDate)> = Vec::new();
        for day in days {
            match stays.last_mut() {
                Some((_, last)) if (day - *last).num_days() <= PAUSE_OF_A_STAY => *last = day,
                _ => stays.push((day, day)),
            }
        }
        found.extend(
            stays
                .into_iter()
                .filter(|(_, last)| old(*last))
                .map(|(first, last)| Subject::Stay {
                    country: country.clone(),
                    city: city.clone(),
                    first,
                    last,
                }),
        );
    }
    found
}

/// When a subject was last shown, those around the same date counting as
/// one; `None` when that is long enough ago.
fn resting(
    subject: &Subject,
    shown: &HashMap<Subject, NaiveDate>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let near = shown
        .iter()
        .filter(|(other, _)| subject.is_much_like(other))
        .map(|(_, when)| *when);
    near.max().filter(|when| *when + REST > today)
}

/// The memories of a day, `most` at most. `shown` tells when each was last:
/// one shown lately comes back only when there are not enough others. The
/// photos are those that [`Refused::leave`] leaves.
pub fn memories_of_the_day(
    photos: &[Photo],
    shown: &HashMap<Subject, NaiveDate>,
    refused: &Refused,
    today: NaiveDate,
    most: usize,
    eye: &mut impl Alike,
) -> Result<Vec<Memory>> {
    let seed = today.to_string();
    // "2026 in pictures" is for the turn of the year.
    let turning = match (today.month(), today.day()) {
        (12, 26..) => Some(today.year()),
        (1, _) => Some(today.year() - 1),
        _ => None,
    };
    let mut kinds: BTreeMap<Kind, Vec<(Subject, Option<NaiveDate>)>> = BTreeMap::new();
    for subject in subjects(photos, today) {
        if refused.holds(&subject) {
            continue;
        }
        let rested = resting(&subject, shown, today);
        kinds
            .entry(subject.kind())
            .or_default()
            .push((subject, rested));
    }
    // Over how many years people were together: the more, the sooner.
    let years_together: HashMap<Vec<String>, i64> = together(photos)
        .into_iter()
        .map(|(people, days)| {
            let ends = days.first().zip(days.last());
            let years = ends.map_or(0, |(first, last)| (*last - *first).num_days() / 365);
            (people, years)
        })
        .collect();
    let years_of = |subject: &Subject| match subject {
        Subject::Together(people) => years_together.get(people).copied().unwrap_or(0),
        _ => 0,
    };
    // Each kind in turn, what it has not shown lately first.
    let mut turns: Vec<(bool, Option<NaiveDate>, usize, bool, u64, Subject)> = Vec::new();
    for (kind, mut subjects) in kinds {
        subjects.sort_by_cached_key(|(subject, rested)| {
            let now = turning.is_some_and(|year| *subject == Subject::Year(year));
            let draw = chance(&[&seed, &subject.to_line()]);
            (*rested, !now, Reverse(years_of(subject)), draw)
        });
        for (turn, (subject, rested)) in subjects.into_iter().enumerate() {
            let draw = chance(&[&seed, kind.name()]);
            turns.push((
                rested.is_some(),
                rested,
                turn,
                kind != Kind::Day,
                draw,
                subject,
            ));
        }
    }
    turns.sort();
    let mut chosen: Vec<Memory> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut met: HashSet<String> = HashSet::new();
    for (.., subject) in turns {
        if chosen.len() == most {
            break;
        }
        if subject.people().iter().any(|name| met.contains(*name)) {
            continue;
        }
        let Some(memory) = beside(photos, &subject, &chosen, eye)? else {
            continue;
        };
        // The same photos under another title are no other memory.
        let known = memory
            .photos
            .iter()
            .filter(|one| seen.contains(*one))
            .count();
        if 2 * known > memory.photos.len() {
            continue;
        }
        met.extend(subject.people().into_iter().map(str::to_string));
        seen.extend(memory.photos.iter().cloned());
        chosen.push(memory);
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes for alike the photos of one minute.
    struct ByTheClock;

    impl Alike for ByTheClock {
        fn alike(&mut self, one: &Photo, other: &Photo) -> Result<bool> {
            Ok(one.taken_at == other.taken_at)
        }
    }

    /// Finds no photo like another.
    struct Blind;

    impl Alike for Blind {
        fn alike(&mut self, _: &Photo, _: &Photo) -> Result<bool> {
            Ok(false)
        }
    }

    fn memory_of(photos: &[Photo], subject: &Subject) -> Option<Memory> {
        super::memory_of(photos, subject, &mut Blind).unwrap()
    }

    fn memories_of(photos: &[Photo], subjects: &[Subject]) -> Vec<Memory> {
        super::memories_of(photos, subjects, &mut Blind).unwrap()
    }

    fn memories_of_the_day(
        photos: &[Photo],
        shown: &HashMap<Subject, NaiveDate>,
        refused: &Refused,
        today: NaiveDate,
        most: usize,
    ) -> Vec<Memory> {
        super::memories_of_the_day(photos, shown, refused, today, most, &mut Blind).unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn photo(taken: &str, stem: &str) -> Photo {
        Photo {
            album: taken.to_string(),
            stem: stem.to_string(),
            taken_at: format!("{taken}T12:00:00"),
            day: day(taken),
            album_name: None,
            hearts: 0,
            sparkles: None,
            people: Vec::new(),
            city: None,
            south: false,
        }
    }

    /// As many photos of a day as asked for.
    fn some(taken: &str, count: usize) -> Vec<Photo> {
        (0..count)
            .map(|index| photo(taken, &format!("P{index:03}")))
            .collect()
    }

    fn subjects_on(photos: &[Photo], today: &str) -> Vec<Subject> {
        memories_of_the_day(
            photos,
            &HashMap::new(),
            &Refused::default(),
            day(today),
            100,
        )
        .into_iter()
        .map(|memory| memory.subject)
        .collect()
    }

    #[test]
    fn a_day_comes_back_the_years_after_with_the_days_around_it() {
        let mut photos = some("2024-12-26", 2);
        photos.extend(some("2024-12-31", 1));
        photos.extend(some("2025-01-02", 5));
        let around = Subject::Day(day("2024-12-28"));
        let memory = memory_of(&photos, &around).unwrap();
        assert_eq!(memory.photos.len(), 3);
        assert_eq!(
            (memory.first, memory.last),
            (day("2024-12-26"), day("2024-12-31"))
        );
        assert!(subjects_on(&photos, "2026-12-28").contains(&around));
        // Not the same year, and not with too few photos.
        assert!(!subjects_on(&photos, "2024-12-28").contains(&around));
        assert_eq!(memory_of(&photos[1..], &around), None);
        // A day only leap years have.
        assert!(
            subjects_on(&some("2027-02-27", 3), "2028-02-29")
                .contains(&Subject::Day(day("2027-02-28")))
        );
    }

    fn with(names: &[&str]) -> Subject {
        Subject::Together(names.iter().map(|name| name.to_string()).collect())
    }

    /// Four photos a day of these people.
    fn seen_together(names: &[&str], days: &[&str]) -> Vec<Photo> {
        let mut photos: Vec<Photo> = days.iter().flat_map(|day| some(day, 4)).collect();
        for photo in &mut photos {
            photo.people = names.iter().map(|name| name.to_string()).collect();
        }
        photos
    }

    #[test]
    fn people_together_on_three_days_come_back_as_a_group() {
        let days = ["2026-05-01", "2026-05-02", "2026-05-03"];
        let mut photos = seen_together(&["Zoe", "Bob", "Ann"], &days);
        let of_groups = |photos: &[Photo]| -> Vec<Subject> {
            let all = subjects(photos, day("2026-08-01")).into_iter();
            all.filter(|one| one.kind() == Kind::Together).collect()
        };
        assert_eq!(of_groups(&photos[..8]), []);
        // Any two of them are never without the third.
        assert_eq!(of_groups(&photos), [with(&["Ann", "Bob", "Zoe"])]);
        // On one more day, two of them are.
        photos.extend(seen_together(&["Ann", "Zoe"], &["2026-05-09"]));
        assert_eq!(
            of_groups(&photos),
            [with(&["Ann", "Bob", "Zoe"]), with(&["Ann", "Zoe"])]
        );
        let memory = memory_of(&photos, &with(&["Ann", "Bob", "Zoe"])).unwrap();
        assert_eq!(memory.last, day("2026-05-03"));
    }

    #[test]
    fn those_together_for_the_longest_come_back_first() {
        let mut photos = Vec::new();
        for (name, days) in [
            ("Bob", ["2026-01-01", "2026-01-02", "2026-01-03"]),
            ("Cleo", ["2016-01-01", "2020-01-02", "2026-01-03"]),
            ("Dan", ["2023-01-01", "2024-01-02", "2025-01-03"]),
        ] {
            photos.extend(seen_together(&["Ann", name], &days));
        }
        // Ann alone would otherwise take the place of all that shows her.
        let refused = Refused {
            kinds: vec![Kind::People],
            ..Refused::default()
        };
        for today in ["2026-08-01", "2026-08-02", "2026-08-03"] {
            let shown = HashMap::new();
            let memories =
                memories_of_the_day(&photos, &shown, &refused, day(today), 100).into_iter();
            let groups: Vec<Subject> = memories
                .map(|memory| memory.subject)
                .filter(|one| one.kind() == Kind::Together)
                .collect();
            assert_eq!(groups, [with(&["Ann", "Cleo"])]);
        }
    }

    #[test]
    fn a_person_comes_back_once_seen_over_several_years_and_with_another() {
        let mut photos = some("2023-05-01", 5);
        photos.extend(some("2025-05-01", 5));
        for photo in &mut photos {
            photo.people = vec!["Zoe".to_string(), "Ann".to_string()];
        }
        photos[0].people.push("Bob".to_string());
        let found = subjects(&photos, day("2026-08-01"));
        assert!(found.contains(&Subject::Person("Ann".to_string())));
        // On two days only: not regularly.
        assert!(!found.contains(&with(&["Ann", "Zoe"])));
        // Seen a single year.
        assert!(!found.contains(&Subject::Person("Bob".to_string())));
        // The same person is not shown twice on a day.
        let people = subjects_on(&photos, "2026-08-01")
            .iter()
            .filter(|subject| !subject.people().is_empty())
            .count();
        // Ann and Zoe are on the same photos.
        assert_eq!(people, 1);
    }

    #[test]
    fn an_album_waits_six_months_and_days_at_one_place_need_no_album() {
        let mut album = some("2026-02-10", 8);
        for photo in &mut album {
            photo.album_name = Some("Concert".to_string());
        }
        let concert = Subject::Album("Concert".to_string());
        assert!(!subjects(&album, day("2026-08-09")).contains(&concert));
        assert!(subjects(&album, day("2026-08-10")).contains(&concert));

        let mut stay = some("2024-05-01", 4);
        stay.extend(some("2024-05-03", 4));
        stay.extend(some("2024-05-09", 8));
        for photo in &mut stay {
            photo.city = Some(("Portugal".to_string(), "Lisbon".to_string()));
        }
        let lisbon = |first, last| Subject::Stay {
            country: "Portugal".to_string(),
            city: "Lisbon".to_string(),
            first: day(first),
            last: day(last),
        };
        let found = subjects(&stay, day("2026-08-10"));
        assert!(found.contains(&lisbon("2024-05-01", "2024-05-03")));
        assert!(found.contains(&lisbon("2024-05-09", "2024-05-09")));
        let first = memory_of(&stay, &lisbon("2024-05-01", "2024-05-03")).unwrap();
        assert_eq!(first.photos.len(), 8);
    }

    #[test]
    fn a_year_and_a_season_come_back_once_over() {
        let photos = some("2026-01-15", 10);
        let year = Subject::Year(2026);
        assert!(!subjects(&photos, day("2026-12-25")).contains(&year));
        assert!(subjects(&photos, day("2026-12-26")).contains(&year));
        // January belongs to the winter that began the year before.
        let winter = Subject::Season(2025, 0);
        assert!(!subjects(&photos, day("2026-02-28")).contains(&winter));
        assert!(subjects(&photos, day("2026-03-01")).contains(&winter));
        assert_eq!(season_of(day("2026-12-01")), (2026, 0));
        assert_eq!(season_of(day("2026-08-31")), (2026, 2));
        assert_eq!(end_of_season(2026, 3), Some(day("2026-12-01")));
    }

    #[test]
    fn at_the_turn_of_the_year_the_one_that_ends_comes_first_of_its_kind() {
        let photos: Vec<Photo> = (2015..=2026)
            .flat_map(|year| some(&format!("{year}-06-15"), 8))
            .collect();
        for today in ["2026-12-28", "2027-01-10"] {
            let shown =
                memories_of_the_day(&photos, &HashMap::new(), &Refused::default(), day(today), 1);
            assert_eq!(shown[0].subject, Subject::Year(2026), "{today}");
        }
    }

    #[test]
    fn hearts_come_first_and_each_day_has_its_turn() {
        let mut photos = some("2024-05-01", 60);
        photos.extend(some("2024-05-02", 1));
        photos[7].hearts = 5;
        photos[8].sparkles = Some(5);
        photos[9].sparkles = Some(0);
        let memory = memory_of(&photos, &Subject::Year(2024)).unwrap();
        assert_eq!(memory.photos.len(), MOST_PHOTOS);
        assert_eq!(memory.photos[memory.cover].1, "P007");
        let holds = |stem: &str| memory.photos.iter().any(|(_, one)| one == stem);
        assert!(holds("P008"));
        assert!(!holds("P009"));
        assert_eq!(memory.last, day("2024-05-02"));
        // In the order they were taken, and the same each time.
        assert!(memory.photos.is_sorted());
        assert_eq!(memory_of(&photos, &Subject::Year(2024)), Some(memory));
    }

    #[test]
    fn only_the_best_photos_come_back() {
        let year = Subject::Year(2024);
        let mut photos = some("2024-05-01", 12);
        for (photo, (hearts, sparkles)) in photos.iter_mut().zip([
            (5, Some(0)),
            (4, None),
            (3, Some(4)),
            (3, None),
            (0, Some(5)),
            (0, Some(4)),
            // Not good enough for the user, for rangée, or for either.
            (3, Some(3)),
            (2, Some(5)),
            (0, Some(3)),
        ]) {
            (photo.hearts, photo.sparkles) = (hearts, sparkles);
        }
        let memory = memory_of(&photos, &year).unwrap();
        let stems: Vec<&str> = memory
            .photos
            .iter()
            .map(|(_, stem)| stem.as_str())
            .collect();
        assert_eq!(stems, ["P000", "P001", "P002", "P003", "P004", "P005"]);

        // All judged, and too few of them good: no memory at all.
        for photo in &mut photos {
            photo.hearts = 2;
        }
        photos[0].hearts = 5;
        photos[1].hearts = 5;
        assert_eq!(memory_of(&photos, &year), None);
        photos[2].hearts = 5;
        assert_eq!(memory_of(&photos, &year).unwrap().photos.len(), 3);
    }

    #[test]
    fn no_two_photos_of_a_memory_look_alike() {
        let year = Subject::Year(2024);
        let mut photos = some("2024-05-01", 12);
        for (index, photo) in photos.iter_mut().enumerate() {
            photo.taken_at = format!("2024-05-01T12:{:02}:00", index / 4);
        }
        photos[6].hearts = 5;
        let of = |photos: &[Photo]| super::memory_of(photos, &year, &mut ByTheClock).unwrap();
        let memory = of(&photos).unwrap();
        // One of each four, and the best of them.
        assert_eq!(memory.photos.len(), 3);
        assert_eq!(memory.photos[1].1, "P006");
        // Twice almost the same does not make up for too few.
        for photo in &mut photos[8..] {
            photo.taken_at = "2024-05-01T12:01:00".to_string();
        }
        assert_eq!(of(&photos), None);
    }

    #[test]
    fn a_memory_rests_while_there_are_others() {
        let photos: Vec<Photo> = (2015..2025)
            .flat_map(|year| some(&format!("{year}-06-15"), 8))
            .collect();
        let today = day("2026-08-01");
        let first = memories_of_the_day(&photos, &HashMap::new(), &Refused::default(), today, 4);
        assert_eq!(first.len(), 4);
        let mut shown: HashMap<Subject, NaiveDate> = first
            .iter()
            .map(|memory| (memory.subject.clone(), today))
            .collect();
        let tomorrow =
            memories_of_the_day(&photos, &shown, &Refused::default(), day("2026-08-02"), 4);
        assert_eq!(tomorrow.len(), 4);
        for memory in &tomorrow {
            assert!(!shown.contains_key(&memory.subject));
        }
        // All were shown: the one shown first comes back before the others.
        for subject in subjects(&photos, today) {
            shown.entry(subject).or_insert(day("2026-08-05"));
        }
        let again = memories_of_the_day(&photos, &shown, &Refused::default(), day("2026-08-06"), 1);
        assert!(first.iter().any(|one| one.subject == again[0].subject));
    }

    #[test]
    fn the_same_photos_are_not_shown_under_two_titles() {
        let mut photos = some("2024-07-10", 9);
        for photo in &mut photos {
            photo.album_name = Some("Concert".to_string());
        }
        // An album, a summer and a year of the same photos.
        assert_eq!(subjects_on(&photos, "2026-01-20").len(), 1);
    }

    #[test]
    fn what_is_refused_does_not_come_back() {
        let mut photos = some("2025-12-28", 9);
        photos.extend(some("2024-12-28", 9).into_iter().map(|photo| Photo {
            people: vec!["Ann".to_string()],
            ..photo
        }));
        let on = |refused: &Refused| -> Vec<Subject> {
            let photos = refused.leave(photos.clone());
            memories_of_the_day(&photos, &HashMap::new(), refused, day("2026-12-28"), 100)
                .into_iter()
                .map(|memory| memory.subject)
                .collect()
        };
        let days = [
            Subject::Day(day("2024-12-28")),
            Subject::Day(day("2025-12-28")),
        ];
        let all = on(&Refused::default());
        assert!(days.iter().all(|day| all.contains(day)), "{all:?}");

        // The day after shows much the same photos: refused as well.
        let around = Refused {
            subjects: vec![Subject::Day(day("2025-12-26"))],
            ..Refused::default()
        };
        assert!(!on(&around).contains(&days[1]));
        assert!(on(&around).contains(&days[0]));

        let kinds = Refused {
            kinds: vec![Kind::Day],
            ..Refused::default()
        };
        let others = on(&kinds);
        assert!(!others.is_empty());
        assert!(others.iter().all(|other| other.kind() == Kind::Period));

        // Of 2024 all photos show Ann.
        let ann = Refused {
            subjects: vec![Subject::Person("Ann".to_string())],
            ..Refused::default()
        };
        assert!(ann.holds(&with(&["Ann", "Bob"])));
        let left = on(&ann);
        assert!(
            left.contains(&days[1]) && !left.contains(&days[0]),
            "{left:?}"
        );
    }

    #[test]
    fn two_memories_side_by_side_show_two_photos() {
        let mut photos = some("2024-07-10", 9);
        photos[4].hearts = 5;
        let subjects = [Subject::Year(2024), Subject::Season(2024, 2)];
        let covers: Vec<String> = memories_of(&photos, &subjects)
            .into_iter()
            .map(|memory| memory.photos[memory.cover].1.clone())
            .collect();
        assert_eq!(covers[0], "P004");
        assert_ne!(covers[1], "P004");
    }

    #[test]
    fn a_date_shown_yesterday_is_the_same_memory_today() {
        let mut shown = HashMap::new();
        shown.insert(Subject::Day(day("2024-12-27")), day("2026-12-27"));
        let today = day("2026-12-28");
        assert!(resting(&Subject::Day(day("2024-12-28")), &shown, today).is_some());
        assert!(resting(&Subject::Day(day("2023-12-28")), &shown, today).is_none());
        let next_week = Subject::Day(day("2025-01-03"));
        assert!(resting(&next_week, &shown, day("2027-01-03")).is_none());
    }

    #[test]
    fn a_subject_survives_being_written() {
        for subject in [
            Subject::Day(day("2024-02-29")),
            Subject::Person("Ann Lee".to_string()),
            with(&["Ann Lee", "Zoe"]),
            with(&["Ann Lee", "Bob", "Zoe"]),
            Subject::Album("Concert à Paris".to_string()),
            Subject::Stay {
                country: "Portugal".to_string(),
                city: "Vila Nova".to_string(),
                first: day("2024-05-01"),
                last: day("2024-05-03"),
            },
            Subject::Year(2026),
            Subject::Season(2025, 0),
        ] {
            assert_eq!(Subject::from_line(&subject.to_line()), Some(subject));
        }
        assert_eq!(Subject::from_line("season\t2025\t4"), None);
        assert_eq!(Subject::from_line("nonsense"), None);
    }
}
