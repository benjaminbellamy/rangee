//! Where each keyword of a drive stands in a tree: a branch, and in it a
//! group when it has one. Kept once at the root of the drive, for it is said
//! of the words and not of the photos; the XMP files of the photos follow
//! (see [`crate::xmp::write_sidecar`]).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};
use crate::lock;
use crate::now_utc;

const FILE_NAME: &str = "KEYWORDS";
/// Where the words of [`crate::keyword_list`] stand, made once for all by
/// `packaging/keyword-places.py`.
const PLACES: &str = include_str!("../keywords/places.tsv");
const BY_HAND: &str = "hand";
const BY_MODEL: &str = "model";
/// What parts the levels in an XMP file.
const LEVELS: char = '|';

/// The branches keywords are sorted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Branch {
    /// Kinds of people and what they are, not their names.
    People,
    Activity,
    /// The kind of place, not which one.
    Setting,
    Nature,
    Object,
    Building,
    Brand,
    /// Colour, light, kind of shot.
    Look,
    Mood,
    Unsorted,
}

impl Branch {
    pub const ALL: [Branch; 10] = [
        Branch::People,
        Branch::Activity,
        Branch::Setting,
        Branch::Nature,
        Branch::Object,
        Branch::Building,
        Branch::Brand,
        Branch::Look,
        Branch::Mood,
        Branch::Unsorted,
    ];

    /// Its name on the drive and in the XMP files, the same in every
    /// language.
    pub fn as_str(self) -> &'static str {
        match self {
            Branch::People => "People",
            Branch::Activity => "Activity",
            Branch::Setting => "Setting",
            Branch::Nature => "Nature",
            Branch::Object => "Object",
            Branch::Building => "Building",
            Branch::Brand => "Brand",
            Branch::Look => "Look",
            Branch::Mood => "Mood",
            Branch::Unsorted => "Unsorted",
        }
    }

    /// The groups it has from the start, each with words that go there. A
    /// model chooses among them, which it does well, where it makes up poor
    /// ones. The last one is for what goes in no other: every keyword that is
    /// sorted has a group. Only the unsorted ones have none.
    pub fn first_groups(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Branch::Object => &[
                ("Furniture", "chair, table, cushion"),
                ("Clothing", "shirt, suit, shoe, hat"),
                ("Accessory", "glasses, ring, bag, watch"),
                ("Device", "laptop, screen, cable, microphone"),
                ("Instrument", "guitar, piano, drum"),
                ("Food", "bread, coffee, cake, meal"),
                ("Vehicle", "car, bicycle, boat, wheel"),
                ("Tool", "hammer, knife, rope, machine"),
                ("Household", "bottle, plate, candle, lamp, curtain"),
                ("Toy", "doll, ball, board game"),
                ("Other", "any other thing: paper, box, weapon, metal"),
            ],
            Branch::People => &[
                ("Age and gender", "man, woman, child, adult"),
                ("Job", "singer, chef, soldier, athlete"),
                ("Body", "hand, face, hair, beard"),
                ("Group", "crowd, audience, team, family"),
                ("Other", "person, friend, customer, bride"),
            ],
            Branch::Activity => &[
                ("Event", "concert, wedding, conference, christmas"),
                ("Sport", "football, judo, running"),
                ("Gesture", "sitting, speaking, pointing, smiling"),
                ("Work", "cooking, farming, teaching, construction"),
                ("Leisure", "travel, dance, music, reading, game"),
                ("Other", "any other thing people do"),
            ],
            Branch::Setting => &[
                ("Indoors", "room, kitchen, stage, office"),
                ("Outdoors", "street, garden, beach, park"),
                ("Kind of place", "city, village, border, background"),
            ],
            Branch::Nature => &[
                ("Animal", "dog, bird, insect"),
                ("Plant", "tree, flower, grass"),
                ("Landscape", "river, mountain, sea, forest"),
                ("Weather", "sky, snow, rain, cloud, sunset, winter"),
                ("Element", "water, fire, stone, sand"),
            ],
            Branch::Building => &[
                ("House", "house, cottage, apartment, castle"),
                ("Religious", "church, temple, mosque"),
                ("Public", "school, museum, station, shop"),
                ("Part", "wall, door, window, ceiling, stairs"),
                ("Art", "statue, painting, mural"),
                ("Other", "tower, bridge, factory, barn"),
            ],
            Branch::Brand => &[
                ("Sign", "poster, banner, logo, label, sign"),
                ("Name", "name of a brand or of a company"),
            ],
            Branch::Look => &[
                ("Colour", "red, dark blue, white"),
                ("Light", "bright, shadow, backlight"),
                ("Pattern", "striped, checkered, round"),
                ("Shot", "portrait, close-up, blurry"),
                ("Other", "vintage, elegant, colourful"),
            ],
            Branch::Mood => &[("Feeling", "happy, calm, tense")],
            Branch::Unsorted => &[(
                "",
                "not a useful word: in, with, them, front, or a misspelt word",
            )],
        }
    }

    /// The group of what goes in no other.
    fn last_group(self) -> &'static str {
        self.first_groups().last().map_or("", |(group, _)| group)
    }

    pub fn parse(text: &str) -> Option<Branch> {
        Branch::ALL
            .into_iter()
            .find(|branch| branch.as_str() == text)
    }
}

static PREPARED: LazyLock<HashMap<&str, (Branch, &str)>> = LazyLock::new(|| {
    PLACES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let (word, place) = line.split_once('\t').expect("a word and its place");
            let (branch, group) = place.split_once('/').unwrap_or((place, ""));
            (word, (Branch::parse(branch).expect("a branch"), group))
        })
        .collect()
});

/// Where a keyword stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub branch: Branch,
    /// Empty for the unsorted ones, and for those sorted when a keyword
    /// could stand right under its branch.
    pub group: String,
    /// Put there by the user: a model never moves it.
    pub by_hand: bool,
    /// When, as `now_utc` writes it.
    pub at: String,
}

/// The keywords of a drive that were sorted, each under its name in small
/// letters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeywordTree {
    words: BTreeMap<String, Position>,
}

/// A keyword is one whatever the case of its ASCII letters, as in the
/// databases.
fn key(word: &str) -> String {
    word.trim().to_ascii_lowercase()
}

/// A name that parts neither the levels of an XMP file nor the lines of the
/// file of the tree.
fn plain(name: &str) -> String {
    name.replace([LEVELS, '\t', '\n', '\r'], " ")
        .trim()
        .to_string()
}

impl KeywordTree {
    pub fn position(&self, word: &str) -> Option<&Position> {
        self.words.get(&key(word))
    }

    /// The branch and the group of a keyword; unsorted when nobody sorted
    /// it.
    pub fn place(&self, word: &str) -> (Branch, &str) {
        self.position(word)
            .map_or((Branch::Unsorted, ""), |position| {
                (position.branch, &position.group)
            })
    }

    /// The groups of a branch that hold a keyword, sorted.
    pub fn groups(&self, branch: Branch) -> Vec<&str> {
        let mut groups: Vec<&str> = self
            .words
            .values()
            .filter(|position| position.branch == branch && !position.group.is_empty())
            .map(|position| position.group.as_str())
            .collect();
        groups.sort_by_key(|group| group.to_lowercase());
        groups.dedup();
        groups
    }

    /// Puts a keyword in a branch and a group. A model leaves alone what the
    /// user placed. Tells whether the keyword stands elsewhere than before.
    pub fn put(&mut self, word: &str, branch: Branch, group: &str, by_hand: bool) -> bool {
        let key = key(word);
        let known = self.words.get(&key);
        if key.is_empty() || (!by_hand && known.is_some_and(|known| known.by_hand)) {
            return false;
        }
        let group = match (branch, plain(group)) {
            (Branch::Unsorted, _) => String::new(),
            (_, group) if group.is_empty() => branch.last_group().to_string(),
            (_, group) => group,
        };
        // A group is one whatever its case: the first spelling stays.
        let group = (branch.first_groups().iter().map(|(first, _)| *first))
            .chain(self.groups(branch))
            .find(|other| other.to_lowercase() == group.to_lowercase())
            .map_or(group.clone(), str::to_string);
        let before = known.map(|known| (known.branch, known.group.clone()));
        let moved = before != Some((branch, group.clone()));
        self.words.insert(
            key,
            Position {
                branch,
                group,
                by_hand,
                at: now_utc(),
            },
        );
        moved
    }

    /// Where a keyword goes without a model being asked, when it stands
    /// elsewhere: the prepared place of a word of the list, unless the user
    /// placed it or the model put it in a group the user made; and a group
    /// for one that has none.
    fn settling(&self, word: &str) -> Option<(Branch, &'static str)> {
        let known = self.position(word);
        let first = |position: &Position| {
            let groups = position.branch.first_groups();
            position.group.is_empty() || groups.iter().any(|(group, _)| *group == position.group)
        };
        let to = match PREPARED.get(word.trim().to_lowercase().as_str()) {
            Some(place) if known.is_none_or(|known| !known.by_hand && first(known)) => *place,
            _ => known
                .filter(|known| known.group.is_empty())
                .map(|known| (known.branch, known.branch.last_group()))?,
        };
        (known.is_none() || self.place(word) != to).then_some(to)
    }

    /// Whether a keyword goes elsewhere without a model being asked.
    pub fn unsettled(&self, word: &str) -> bool {
        self.settling(word).is_some()
    }

    /// Puts a keyword where it goes without a model being asked. Tells
    /// whether it stands elsewhere than before.
    pub fn settle(&mut self, word: &str) -> bool {
        let by_hand = self.position(word).is_some_and(|known| known.by_hand);
        self.settling(word)
            .is_some_and(|(branch, group)| self.put(word, branch, group, by_hand))
    }

    /// A keyword with its parents, as XMP files write it; none for one that
    /// is not sorted.
    pub fn path_of(&self, word: &str) -> Option<String> {
        let (branch, group) = self.place(word);
        if branch == Branch::Unsorted {
            return None;
        }
        let mut path = branch.as_str().to_string();
        for level in [group, &plain(word)] {
            if !level.is_empty() {
                path.push(LEVELS);
                path.push_str(level);
            }
        }
        Some(path)
    }

    /// Whether a keyword with its parents, found in an XMP file, is one
    /// rangée wrote or would write: under a branch, for a word that is
    /// sorted.
    pub fn is_ours(&self, path: &str) -> bool {
        let mut levels = path.split(LEVELS);
        levels.next().and_then(Branch::parse).is_some()
            && levels
                .next_back()
                .is_some_and(|word| self.position(word).is_some())
    }

    /// The tree of the drive that holds the folder of photos `album_dir`;
    /// empty for a folder of no drive.
    pub fn of_folder(album_dir: &Path) -> Result<KeywordTree> {
        for folder in album_dir.ancestors() {
            if file(folder).is_file() {
                return read(folder);
            }
        }
        Ok(KeywordTree::default())
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The tree of the drive; empty when nothing was sorted.
pub fn read(root: &Path) -> Result<KeywordTree> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(KeywordTree::default());
        }
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let words = text
        .lines()
        .map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            let [who, at, branch, group, word] = parts[..] else {
                return None;
            };
            let position = Position {
                branch: Branch::parse(branch)?,
                group: group.to_string(),
                by_hand: match who {
                    BY_HAND => true,
                    BY_MODEL => false,
                    _ => return None,
                },
                at: at.to_string(),
            };
            Some((word.to_string(), position))
        })
        .zip(text.lines())
        .map(|(read, line)| {
            read.ok_or_else(|| Error::BadValue {
                path: path.clone(),
                value: line.to_string(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(KeywordTree { words })
}

fn write(root: &Path, tree: &KeywordTree) -> Result<()> {
    let text: String = tree
        .words
        .iter()
        .map(|(word, position)| {
            format!(
                "{}\t{}\t{}\t{}\t{}\n",
                if position.by_hand { BY_HAND } else { BY_MODEL },
                position.at,
                position.branch.as_str(),
                position.group,
                plain(word)
            )
        })
        .collect();
    write_atomically(&file(root), &text)
}

/// Changes the tree of the drive. The window and a task may both do it: one
/// waits for the other, so that neither loses what the other changed.
pub fn change<T>(root: &Path, change: impl FnOnce(&mut KeywordTree) -> T) -> Result<T> {
    lock::refuse(root)?;
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    // The lock guards no value that a panic could have left half changed.
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut tree = read(root)?;
    let before = tree.clone();
    let done = change(&mut tree);
    if tree != before {
        write(root, &tree)?;
    }
    Ok(done)
}

/// The tree at `here` with what the one at `there` says besides: of a word
/// both have, what the user said wins over what a model did, then the
/// latest.
fn merged(here: &Path, there: &Path) -> Result<KeywordTree> {
    let mut merged = read(here)?;
    for (word, position) in read(there)?.words {
        let rank = |position: &Position| (position.by_hand, position.at.clone());
        match merged.words.get(&word) {
            Some(known) if rank(known) >= rank(&position) => {}
            _ => {
                merged.words.insert(word, position);
            }
        }
    }
    Ok(merged)
}

/// Replaces the tree of a drive, and returns the words that moved, whose
/// photos are to be told.
fn replace(root: &Path, by: &KeywordTree) -> Result<Vec<String>> {
    change(root, |tree| {
        let moved = by
            .words
            .keys()
            .filter(|word| tree.place(word) != by.place(word))
            .cloned()
            .collect();
        *tree = by.clone();
        moved
    })
}

/// Makes the trees of two copies of a drive the same. Returns the words
/// that moved on each copy.
pub(crate) fn merge(here: &Path, there: &Path) -> Result<[Vec<String>; 2]> {
    let merged = merged(here, there)?;
    Ok([replace(here, &merged)?, replace(there, &merged)?])
}

/// Takes into the tree of a drive what the one of another says, where
/// nothing is written. Returns the words that moved.
pub(crate) fn take(here: &Path, there: &Path) -> Result<Vec<String>> {
    replace(here, &merged(here, there)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_drive() -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        drive
    }

    #[test]
    fn a_tree_is_read_back_as_it_was_written() {
        let drive = a_drive();
        assert_eq!(read(drive.path()).unwrap(), KeywordTree::default());
        change(drive.path(), |tree| {
            assert!(tree.put("Chair", Branch::Object, "Furniture", false));
            assert!(tree.put("jardin des plantes", Branch::Setting, "", true));
        })
        .unwrap();
        let tree = read(drive.path()).unwrap();
        assert_eq!(tree.place("chair"), (Branch::Object, "Furniture"));
        assert_eq!(
            tree.place("Jardin des plantes"),
            (Branch::Setting, "Kind of place")
        );
        assert_eq!(tree.place("never seen"), (Branch::Unsorted, ""));
        let album = drive.path().join("2026/2026-08 Tour");
        assert_eq!(KeywordTree::of_folder(&album).unwrap(), tree);
    }

    #[test]
    fn a_model_never_moves_what_the_user_placed() {
        let mut tree = KeywordTree::default();
        assert!(tree.put("stage", Branch::Object, "", false));
        assert!(tree.put("stage", Branch::Setting, "", true));
        assert!(!tree.put("stage", Branch::Object, "", false));
        assert_eq!(tree.place("stage"), (Branch::Setting, "Kind of place"));
        // Left unsorted on purpose is a place too.
        assert!(tree.put("front", Branch::Unsorted, "ignored", true));
        assert!(!tree.put("front", Branch::Look, "", false));
        assert_eq!(tree.place("front"), (Branch::Unsorted, ""));
    }

    #[test]
    fn every_word_of_the_list_has_a_place_there_is() {
        let words = include_str!("../keywords/open-images.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| line.split('\t').next().unwrap());
        let mut count = 0;
        for word in words {
            let (branch, group) = PREPARED[word];
            assert!(
                branch
                    .first_groups()
                    .iter()
                    .any(|(first, _)| *first == group),
                "{word}: {branch:?} {group}"
            );
            count += 1;
        }
        assert_eq!(count, PREPARED.len());
    }

    #[test]
    fn a_word_of_the_list_takes_its_place_without_a_model() {
        let mut tree = KeywordTree::default();
        assert!(tree.unsettled("Church"));
        assert!(tree.settle("Church"));
        assert_eq!(
            tree.path_of("church").as_deref(),
            Some("Building|Religious|church")
        );
        assert!(!tree.unsettled("church") && !tree.settle("church"));
        // One the list does not know is for the model.
        assert!(!tree.unsettled("Sarah") && !tree.settle("Sarah"));
        assert!(tree.position("Sarah").is_none());
    }

    #[test]
    fn a_prepared_place_replaces_the_guess_of_a_model_only() {
        let mut tree = KeywordTree::default();
        tree.put("church", Branch::Setting, "Outdoors", false);
        tree.put("chair", Branch::Mood, "", true);
        tree.put("table", Branch::Object, "Grandmother's", false);
        assert!(tree.settle("church"));
        assert_eq!(tree.place("church"), (Branch::Building, "Religious"));
        assert!(!tree.settle("chair"));
        assert_eq!(tree.place("chair"), (Branch::Mood, "Feeling"));
        // In a group the user made.
        assert!(!tree.settle("table"));
        assert_eq!(tree.place("table"), (Branch::Object, "Grandmother's"));
    }

    #[test]
    fn a_keyword_of_before_without_a_group_gets_one_and_stays_the_users() {
        let drive = a_drive();
        let old = "hand\t2026-01-01\tNature\t\tchurch\nmodel\t2026-01-01\tObject\t\tthingy\n";
        fs::write(file(drive.path()), old).unwrap();
        let mut tree = read(drive.path()).unwrap();
        assert!(tree.settle("church") && tree.settle("thingy"));
        assert_eq!(tree.place("church"), (Branch::Nature, "Element"));
        assert!(tree.position("church").unwrap().by_hand);
        assert_eq!(tree.place("thingy"), (Branch::Object, "Other"));
    }

    #[test]
    fn a_group_keeps_its_first_spelling_and_parts_no_level() {
        let mut tree = KeywordTree::default();
        tree.put("chair", Branch::Object, "Furniture", false);
        tree.put("table", Branch::Object, "furniture", false);
        tree.put("rose", Branch::Nature, "Plants|flowers", false);
        assert_eq!(tree.groups(Branch::Object), ["Furniture"]);
        assert_eq!(
            tree.path_of("Table").as_deref(),
            Some("Object|Furniture|Table")
        );
        assert_eq!(
            tree.path_of("rose").as_deref(),
            Some("Nature|Plants flowers|rose")
        );
        assert_eq!(tree.path_of("unknown"), None);
    }

    #[test]
    fn two_copies_agree_on_what_the_user_said_last() {
        let (here, there) = (a_drive(), a_drive());
        let at = |root: &Path, word: &str, branch: Branch, by_hand: bool, at: &str| {
            change(root, |tree| {
                tree.put(word, branch, "", by_hand);
                tree.words.get_mut(word).unwrap().at = at.to_string();
            })
            .unwrap();
        };
        at(here.path(), "stage", Branch::Setting, true, "2026-01-01");
        at(there.path(), "stage", Branch::Object, false, "2026-02-01");
        at(here.path(), "red", Branch::Mood, true, "2026-01-01");
        at(there.path(), "red", Branch::Look, true, "2026-02-01");
        at(there.path(), "oak", Branch::Nature, false, "2026-01-01");

        let moved = merge(here.path(), there.path()).unwrap();

        assert_eq!(moved, [vec!["oak", "red"], vec!["stage"]]);
        let tree = read(here.path()).unwrap();
        assert_eq!(tree, read(there.path()).unwrap());
        assert_eq!(tree.place("stage"), (Branch::Setting, "Kind of place"));
        assert_eq!(tree.place("red"), (Branch::Look, "Other"));
    }
}
