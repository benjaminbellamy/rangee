//! Where each keyword of a drive stands in a tree: a branch, and in it a
//! group when it has one. Kept once at the root of the drive, for it is said
//! of the words and not of the photos; the XMP files of the photos follow
//! (see [`crate::xmp::write_sidecar`]).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};
use crate::now_utc;

const FILE_NAME: &str = "KEYWORDS";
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

    /// The groups it has from the start, each with words that go there; the
    /// one without a name is for what goes right under the branch. A model
    /// chooses among them, which it does well, where it makes up poor ones.
    pub fn first_groups(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Branch::Object => &[
                ("Furniture", "chair, table, cushion"),
                ("Clothing", "shirt, suit, hat"),
                ("Accessory", "glasses, ring, bag, watch"),
                ("Device", "laptop, screen, cable, microphone, lamp"),
                ("Instrument", "guitar, piano, drum"),
                ("Food", "bread, coffee, bottle, plate"),
                ("Vehicle", "car, bicycle, boat"),
                ("", "any other thing"),
            ],
            Branch::People => &[
                ("Body", "hand, face, hair, beard"),
                ("Group", "crowd, audience, team, family"),
                ("", "man, woman, child, singer"),
            ],
            Branch::Activity => &[
                ("Event", "concert, wedding, conference"),
                ("Sport", "football, judo, running"),
                ("Gesture", "sitting, speaking, pointing, smiling"),
                ("", "work, travel"),
            ],
            Branch::Setting => &[
                ("Indoors", "room, kitchen, stage, office"),
                ("Outdoors", "street, garden, beach"),
                ("", "background, place"),
            ],
            Branch::Nature => &[
                ("Animal", "dog, bird"),
                ("Plant", "tree, flower, grass"),
                ("Landscape", "river, mountain, sea, water"),
                ("Weather", "sky, snow, rain, cloud"),
                ("", "fire, stone"),
            ],
            Branch::Building => &[
                ("Part", "wall, door, window, ceiling, stairs"),
                ("Art", "statue, painting, mural"),
                ("", "house, tower, church"),
            ],
            Branch::Brand => &[
                ("Sign", "poster, banner, logo, label, sign"),
                ("", "name of a brand or of a company"),
            ],
            Branch::Look => &[
                ("Colour", "red, dark blue, white"),
                ("Light", "bright, shadow, backlight"),
                ("Pattern", "striped, checkered, round"),
                ("Shot", "portrait, close-up, blurry"),
            ],
            Branch::Mood => &[("", "happy, calm, tense")],
            Branch::Unsorted => &[(
                "",
                "not a useful word: in, with, them, front, or a misspelt word",
            )],
        }
    }

    pub fn parse(text: &str) -> Option<Branch> {
        Branch::ALL
            .into_iter()
            .find(|branch| branch.as_str() == text)
    }
}

/// Where a keyword stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub branch: Branch,
    /// Empty when the keyword stands right under its branch.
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
        let group = match branch {
            Branch::Unsorted => String::new(),
            _ => plain(group),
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
        assert_eq!(tree.place("Jardin des plantes"), (Branch::Setting, ""));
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
        assert_eq!(tree.place("stage"), (Branch::Setting, ""));
        // Left unsorted on purpose is a place too.
        assert!(tree.put("front", Branch::Unsorted, "ignored", true));
        assert!(!tree.put("front", Branch::Look, "", false));
        assert_eq!(tree.place("front"), (Branch::Unsorted, ""));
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
        assert_eq!(tree.place("stage"), (Branch::Setting, ""));
        assert_eq!(tree.place("red"), (Branch::Look, ""));
    }
}
