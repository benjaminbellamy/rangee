//! Scripts the user writes in Lua. A script is run once for each photo and
//! writes nothing by itself: what it asks for is given back, to be shown,
//! then done or not.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mlua::{
    HookTriggers, Lua, LuaOptions, MetaMethod, StdLib, UserData, UserDataFields, UserDataMethods,
    Value, VmState,
};

use crate::albums::Change;
use crate::folder_db::FolderDb;
use crate::library_db::{AlbumTarget, Library};
use crate::xmp::{Annotations, Label, MOST_STARS};
use crate::{Error, Result};
use chrono::NaiveDate;

/// The bytes a script may take, so that a mistake in one does not fill the
/// memory of the computer.
const MEMORY: usize = 256 * 1024 * 1024;
/// How many steps a script does before it is looked whether to stop it.
const STEPS: u32 = 10_000;
/// The lines a script may print, for all the photos together.
const MOST_LINES: usize = 1000;

/// What a script says of itself in its first lines:
///
/// ```lua
/// -- name: Title from the album
/// -- about: Gives the name of the album to the photos that have no title
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The name of its file when it says none.
    pub name: String,
    pub about: String,
}

impl Header {
    pub fn of(text: &str, file: &str) -> Header {
        let said = |key: &str| {
            text.lines()
                .take_while(|line| line.starts_with("--"))
                .find_map(|line| {
                    let line = line.trim_start_matches('-').trim_start();
                    let (found, value) = line.split_once(':')?;
                    let value = value.trim();
                    (found.trim().eq_ignore_ascii_case(key) && !value.is_empty())
                        .then(|| value.to_string())
                })
        };
        Header {
            name: said("name")
                .unwrap_or_else(|| file.strip_suffix(".lua").unwrap_or(file).to_string()),
            about: said("about").unwrap_or_default(),
        }
    }
}

/// What a script can read of a photo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Photo {
    pub name: String,
    /// The file a viewer opens, of all those it has.
    pub filename: String,
    /// `None` for a photo in no album.
    pub album: Option<String>,
    /// As `2026-08-12T20:22:40`.
    pub taken_at: String,
    /// Latitude and longitude, in degrees.
    pub position: Option<(f64, f64)>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub said: Annotations,
    pub marked: bool,
}

/// What a script asks for a photo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wish {
    pub change: Change,
    /// The album the photo is to be moved to.
    pub album: Option<String>,
    /// Whether it is to be marked for the trash, or its mark taken away.
    pub marked: Option<bool>,
}

impl Wish {
    pub fn is_empty(&self) -> bool {
        *self == Wish::default()
    }

    fn between(before: &Photo, after: &Photo) -> Wish {
        Wish {
            change: Change::between(&before.said, &after.said),
            // The names of albums are the same whatever their case.
            album: after.album.clone().filter(|album| {
                let from = before.album.as_ref().map(|name| name.to_lowercase());
                from != Some(album.to_lowercase())
            }),
            marked: (before.marked != after.marked).then_some(after.marked),
        }
    }
}

/// What came of a script.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ran {
    /// One for each photo, in their order.
    pub wishes: Vec<Wish>,
    /// What it printed.
    pub printed: Vec<String>,
}

fn told(words: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(words.into())
}

/// One line without spaces around, as a name is.
fn one_line(text: &str) -> mlua::Result<String> {
    let text = text.trim();
    match text.is_empty() || text.contains(['\n', '\r', '/']) {
        true => Err(told(format!("\"{text}\" cannot be a name"))),
        false => Ok(text.to_string()),
    }
}

/// What a script calls the parts of a photo: as the scripts of darktable do
/// wherever darktable has the same thing, for who writes both.
impl UserData for Photo {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("filename", |_, photo| Ok(photo.filename.clone()));
        fields.add_field_method_get("exif_datetime_taken", |_, photo| {
            // The date as EXIF writes it.
            let (date, time) = photo.taken_at.split_once('T').unwrap_or_default();
            Ok(format!("{} {time}", date.replace('-', ":")))
        });
        fields.add_field_method_get("exif_model", |_, photo| Ok(photo.camera.clone()));
        fields.add_field_method_get("exif_lens", |_, photo| Ok(photo.lens.clone()));
        fields.add_field_method_get("latitude", |_, photo| Ok(photo.position.map(|at| at.0)));
        fields.add_field_method_get("longitude", |_, photo| Ok(photo.position.map(|at| at.1)));

        // Those darktable has not.
        fields.add_field_method_get("album", |_, photo| Ok(photo.album.clone()));
        fields.add_field_method_get("country", |_, photo| Ok(photo.country.clone()));
        fields.add_field_method_get("city", |_, photo| Ok(photo.city.clone()));
        fields.add_field_method_get("people", |_, photo| Ok(photo.said.people.clone()));
        fields.add_field_method_get("marked", |_, photo| Ok(photo.marked));

        fields.add_field_method_get("rating", |_, photo| Ok(photo.said.stars));
        fields.add_field_method_set("rating", |_, photo, rating: i64| {
            photo.said.stars = match u8::try_from(rating) {
                Ok(rating) if rating <= MOST_STARS => rating,
                // darktable rejects a photo that way.
                _ if rating == -1 => {
                    return Err(told(
                        "a rating goes from 0 to 5: use image:mark() to reject",
                    ));
                }
                _ => return Err(told(format!("a rating goes from 0 to 5, not {rating}"))),
            };
            Ok(())
        });
        for (name, label) in [
            ("red", Label::Red),
            ("yellow", Label::Yellow),
            ("green", Label::Green),
            ("blue", Label::Blue),
            ("purple", Label::Purple),
        ] {
            fields.add_field_method_get(name, move |_, photo| Ok(photo.said.label == Some(label)));
            // A photo has one label at most: the new one replaces it.
            fields.add_field_method_set(name, move |_, photo, on: bool| {
                if on {
                    photo.said.label = Some(label);
                } else if photo.said.label == Some(label) {
                    photo.said.label = None;
                }
                Ok(())
            });
        }
        fields.add_field_method_get("title", |_, photo| Ok(photo.said.title.clone()));
        fields.add_field_method_set("title", |_, photo, title: String| {
            photo.said.title = title.trim().to_string();
            Ok(())
        });
        fields.add_field_method_get("description", |_, photo| Ok(photo.said.caption.clone()));
        fields.add_field_method_set("description", |_, photo, caption: String| {
            photo.said.caption = caption.trim().to_string();
            Ok(())
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("get_tags", |_, photo, ()| Ok(photo.said.keywords.clone()));
        methods.add_method_mut("attach_tag", |_, photo, word: String| {
            let change = Change {
                add_keywords: vec![one_line(&word)?],
                ..Change::default()
            };
            photo.said = change.applied_to(&photo.said);
            Ok(())
        });
        methods.add_method_mut("detach_tag", |_, photo, word: String| {
            let change = Change {
                remove_keywords: vec![one_line(&word)?],
                ..Change::default()
            };
            photo.said = change.applied_to(&photo.said);
            Ok(())
        });

        // Those darktable has not.
        methods.add_method("has_tag", |_, photo, word: String| {
            let word = word.trim().to_lowercase();
            let mut keywords = photo.said.keywords.iter();
            Ok(keywords.any(|known| known.to_lowercase() == word))
        });
        methods.add_method_mut("move_to", |_, photo, album: String| {
            photo.album = Some(one_line(&album)?);
            Ok(())
        });
        methods.add_method_mut("mark", |_, photo, ()| {
            photo.marked = true;
            Ok(())
        });
        methods.add_method_mut("unmark", |_, photo, ()| {
            photo.marked = false;
            Ok(())
        });
        // A misspelt word would be read as nothing, or written nowhere.
        methods.add_meta_method(MetaMethod::Index, |_, _, word: String| {
            Err::<Value, _>(told(format!("an image has no \"{word}\"")))
        });
        methods.add_meta_method_mut(MetaMethod::NewIndex, |_, _, (word, _): (String, Value)| {
            Err::<(), _>(told(format!("\"{word}\" of an image cannot be written")))
        });
    }
}

/// Lua with what a script may use: words, lists and figures. It reaches no
/// file, no program and no network.
fn enclosed(cancel: Arc<AtomicBool>, printed: Rc<RefCell<Vec<String>>>) -> mlua::Result<Lua> {
    let parts = StdLib::STRING | StdLib::TABLE | StdLib::MATH | StdLib::UTF8;
    let lua = Lua::new_with(parts, LuaOptions::default())?;
    let globals = lua.globals();
    for reaching_out in ["dofile", "loadfile", "load", "require"] {
        globals.set(reaching_out, Value::Nil)?;
    }
    let print = lua.create_function(move |lua, words: mlua::Variadic<Value>| {
        let mut line = Vec::new();
        for word in words {
            let word = lua.coerce_string(word.clone())?.map_or_else(
                || format!("{word:?}"),
                |text| text.to_string_lossy().to_string(),
            );
            line.push(word);
        }
        let mut printed = printed.borrow_mut();
        if printed.len() < MOST_LINES {
            printed.push(line.join(" "));
        }
        Ok(())
    })?;
    globals.set("print", print)?;
    lua.set_memory_limit(MEMORY)?;
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(STEPS),
        move |_, _| match cancel.load(Ordering::Relaxed) {
            true => Err(told("stopped")),
            false => Ok(VmState::Continue),
        },
    )?;
    Ok(lua)
}

/// What went wrong in one line, that begins with the file and the line of
/// the script whenever they are known.
fn in_plain_words(error: &mlua::Error, file: &str) -> String {
    let (error, traceback) = match error {
        // What a photo refused: only the traceback tells the line.
        mlua::Error::CallbackError { traceback, cause } => (cause.as_ref(), traceback.as_str()),
        error => (error, ""),
    };
    let words = error.to_string();
    let words = words.strip_prefix("runtime error: ").unwrap_or(&words);
    let words = words.strip_prefix("syntax error: ").unwrap_or(words);
    let words = words.lines().next().unwrap_or_default();
    let line = traceback.lines().find_map(|line| {
        let number = line.trim_start().strip_prefix(file)?.strip_prefix(':')?;
        number.split(':').next()
    });
    match line {
        Some(line) => format!("{file}:{line}: {words}"),
        None => words.to_string(),
    }
}

/// Runs the script `text`, in the file of that name, on each photo.
/// `progress` is told how many are done. `Ok(None)` once stopped; an error
/// is told with its line and the photo it came with.
pub fn run(
    text: &str,
    file: &str,
    photos: &[Photo],
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(usize),
) -> std::result::Result<Option<Ran>, String> {
    let printed: Rc<RefCell<Vec<String>>> = Rc::default();
    let mut wishes = Vec::with_capacity(photos.len());
    let plain = |error: mlua::Error| in_plain_words(&error, file);
    let lua = enclosed(cancel.clone(), printed.clone()).map_err(plain)?;
    let script = lua
        .load(text)
        .set_name(format!("={file}"))
        .set_mode(mlua::chunk::ChunkMode::Text)
        .into_function()
        .map_err(plain)?;
    for (done, photo) in photos.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let given = lua.create_userdata(photo.clone()).map_err(plain)?;
        let ran = lua
            .globals()
            .set("image", &given)
            .and_then(|()| script.call::<()>(()));
        if let Err(error) = ran {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            return Err(format!("{} ({})", plain(error), photo.name));
        }
        let after = given.borrow::<Photo>().map_err(plain)?;
        wishes.push(Wish::between(photo, &after));
        progress(done + 1);
    }
    drop(lua);
    Ok(Some(Ran {
        wishes,
        printed: printed.take(),
    }))
}

/// What a script asks for one photo, the user having agreed.
#[derive(Debug, Clone, PartialEq)]
pub struct Agreed {
    /// The relative path of its folder, and its name.
    pub folder: String,
    pub stem: String,
    /// As it was when the script read it.
    pub was: Photo,
    pub wish: Wish,
}

/// Photos of a folder that moved to an album.
#[derive(Debug, Clone, PartialEq)]
struct MovedTogether {
    album: String,
    /// Whether the album was made for them.
    made: bool,
    from: AlbumTarget,
    photos: Vec<(NaiveDate, String)>,
}

/// What was done of what a script asked, with what takes it back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Done {
    /// How many photos were changed, marked or moved.
    pub photos: usize,
    /// Those that stayed in their album: the other one holds a photo of the
    /// same name.
    pub kept: Vec<String>,
    /// What gives each photo back what was said of it.
    said: Vec<(String, String, Change)>,
    /// Whether each photo was marked.
    marked: Vec<(String, String, bool)>,
    moved: Vec<MovedTogether>,
}

impl Done {
    pub fn can_be_taken_back(&self) -> bool {
        !(self.said.is_empty() && self.marked.is_empty() && self.moved.is_empty())
    }
}

/// Puts together the photos of one folder that have the same `T`, in the
/// order they come.
fn together<T: PartialEq>(
    photos: impl Iterator<Item = (String, String, T)>,
) -> Vec<(String, T, Vec<String>)> {
    let mut groups: Vec<(String, T, Vec<String>)> = Vec::new();
    for (folder, stem, what) in photos {
        match groups
            .iter_mut()
            .find(|(known, same, _)| *known == folder && *same == what)
        {
            Some((_, _, stems)) => stems.push(stem),
            None => groups.push((folder, what, vec![stem])),
        }
    }
    groups
}

fn folder_at(path: &str) -> Result<AlbumTarget> {
    AlbumTarget::from_relative_path(path).ok_or_else(|| Error::NoSuchAlbum(path.to_string()))
}

/// Does what was agreed: what is said of the photos, then their marks, then
/// the moves, as a photo that moved is no longer in its folder. What was
/// done before it was stopped, or before an error, is in what is given back.
pub fn carry_out(
    library: &mut Library,
    agreed: &[Agreed],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
) -> (Done, Result<()>) {
    let mut done = Done::default();
    let result = carry_out_into(library, agreed, cancel, progress, &mut done);
    let mut touched: Vec<(&String, &String)> = Vec::new();
    touched.extend(done.said.iter().map(|(folder, stem, _)| (folder, stem)));
    touched.extend(done.marked.iter().map(|(folder, stem, _)| (folder, stem)));
    let paths: Vec<String> = done
        .moved
        .iter()
        .map(|one| one.from.relative_path())
        .collect();
    for (moved, path) in done.moved.iter().zip(&paths) {
        touched.extend(moved.photos.iter().map(|(_, stem)| (path, stem)));
    }
    touched.sort();
    touched.dedup();
    done.photos = touched.len();
    (done, result)
}

fn carry_out_into(
    library: &mut Library,
    agreed: &[Agreed],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
    done: &mut Done,
) -> Result<()> {
    let of = |agreed: &Agreed| (agreed.folder.clone(), agreed.stem.clone());
    let changes = together(agreed.iter().filter_map(|one| {
        let (folder, stem) = of(one);
        (one.wish.change != Change::default()).then(|| (folder, stem, one.wish.change.clone()))
    }));
    let marks = together(agreed.iter().filter_map(|one| {
        let (folder, stem) = of(one);
        one.wish.marked.map(|marked| (folder, stem, marked))
    }));
    let mut moves = together(agreed.iter().filter_map(|one| {
        let (folder, stem) = of(one);
        one.wish.album.clone().map(|album| (folder, stem, album))
    }));
    // An album that photos join may have its folders renamed: those that
    // leave it go first.
    let joined: Vec<String> = moves
        .iter()
        .map(|(_, album, _)| album.to_lowercase())
        .collect();
    moves.sort_by_key(|(folder, _, _)| {
        let name = AlbumTarget::from_relative_path(folder)
            .and_then(|folder| folder.name().map(str::to_lowercase));
        !name.is_some_and(|name| joined.contains(&name))
    });

    let wishes = agreed.iter().map(|one| &one.wish);
    let total: usize = wishes
        .map(|wish| {
            usize::from(wish.change != Change::default())
                + usize::from(wish.marked.is_some())
                + usize::from(wish.album.is_some())
        })
        .sum();
    let mut past = 0;
    for (folder, change, stems) in changes {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        library.annotate_telling(&folder_at(&folder)?, &stems, &change, &mut |some| {
            progress(past + some, total)
        })?;
        past += stems.len();
        for stem in stems {
            let one = agreed
                .iter()
                .find(|one| one.folder == folder && one.stem == stem);
            let was = &one.expect("it comes from that list").was.said;
            let back = Change::between(&change.applied_to(was), was);
            done.said.push((folder.clone(), stem, back));
        }
    }
    for (folder, marked, stems) in marks {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        library.mark_photos(&folder_at(&folder)?, &stems, marked)?;
        past += stems.len();
        progress(past, total);
        let were = stems
            .into_iter()
            .map(|stem| (folder.clone(), stem, !marked));
        done.marked.extend(were);
    }
    for (folder, album, stems) in moves {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let from = folder_at(&folder)?;
        let known = library.album_named(&album)?;
        let made = known.is_none();
        let album = known.unwrap_or(album);
        let report = library.move_photos(&from, &stems, Some(&album))?;
        past += stems.len();
        progress(past, total);
        done.kept.extend(report.kept);
        if !report.photos.is_empty() {
            done.moved.push(MovedTogether {
                album,
                made,
                from,
                photos: report.photos,
            });
        }
    }
    // The faces are known by the folder of their photo.
    if !done.moved.is_empty() {
        library.group_people()?;
    }
    Ok(())
}

/// Takes back what a script did, the last first. Gives the photos that
/// could not go back to their album.
pub fn take_back(library: &mut Library, done: &Done) -> Result<Vec<String>> {
    let mut kept = Vec::new();
    for moved in done.moved.iter().rev() {
        let report = library.move_back(Some(&moved.album), &moved.from, &moved.photos)?;
        kept.extend(report.kept);
        if moved.made {
            library.trash_empty_album(&moved.album, &crate::now_utc())?;
        }
    }
    if !done.moved.is_empty() {
        library.group_people()?;
    }
    let marks = done.marked.iter().cloned();
    for (folder, marked, stems) in together(marks) {
        for (folder, stems) in where_they_are(library, &folder, stems)? {
            library.mark_photos(&folder, &stems, marked)?;
        }
    }
    let said = done.said.iter().cloned();
    for (folder, change, stems) in together(said) {
        for (folder, stems) in where_they_are(library, &folder, stems)? {
            library.annotate(&folder, &stems, &change)?;
        }
    }
    Ok(kept)
}

/// The folders these photos of `folder` are in: those of an album may have
/// other names once photos left it and came back.
fn where_they_are(
    library: &Library,
    folder: &str,
    stems: Vec<String>,
) -> Result<Vec<(AlbumTarget, Vec<String>)>> {
    let first = folder_at(folder)?;
    let mut folders = match first.name() {
        Some(name) => library.folders_of_album(name)?,
        None => Vec::new(),
    };
    folders.retain(|other| *other != first);
    folders.insert(0, first);
    let mut left = stems;
    let mut found = Vec::new();
    for folder in folders {
        let dir = library.album_dir(&folder);
        if !dir.exists() {
            continue;
        }
        let known = FolderDb::open_or_create(&dir)?;
        let (mut here, mut elsewhere) = (Vec::new(), Vec::new());
        for stem in left {
            match known.has_photo(&stem)? {
                true => here.push(stem),
                false => elsewhere.push(stem),
            }
        }
        left = elsewhere;
        if !here.is_empty() {
            found.push((folder, here));
        }
    }
    match left.first() {
        Some(stem) => Err(Error::NoSuchPhoto {
            album: library.album_dir(&folder_at(folder)?),
            stem: stem.clone(),
        }),
        None => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(name: &str) -> Photo {
        Photo {
            name: name.to_string(),
            album: Some("Tour".to_string()),
            taken_at: "2026-08-12T20:22:40".to_string(),
            filename: format!("{name}.JPG"),
            position: Some((48.8, 2.3)),
            city: Some("Paris".to_string()),
            said: Annotations {
                stars: 2,
                keywords: vec!["Concert".to_string()],
                ..Annotations::default()
            },
            ..Photo::default()
        }
    }

    fn ran(text: &str, photos: &[Photo]) -> std::result::Result<Ran, String> {
        run(text, "mine.lua", photos, &Arc::default(), &mut |_| {})
            .map(|ran| ran.expect("nothing stopped it"))
    }

    #[test]
    fn a_script_asks_for_what_it_changes_and_nothing_else() {
        let text = r#"
            image.rating = 5
            image.green = true
            image.red = false
            image.title = image.album .. ", " .. image.city .. " " .. image.exif_datetime_taken
            image:attach_tag("music")
            image:attach_tag("concert")
            image:move_to("Best")
            image:mark()
        "#;
        let wish = ran(text, &[photo("DSCF0001")]).unwrap().wishes.remove(0);
        let change = Change {
            stars: Some(5),
            label: Some(Some(Label::Green)),
            title: Some("Tour, Paris 2026:08:12 20:22:40".to_string()),
            // The photo has "Concert" already.
            add_keywords: vec!["music".to_string()],
            ..Change::default()
        };
        assert_eq!(
            wish,
            Wish {
                change,
                album: Some("Best".to_string()),
                marked: Some(true),
            }
        );
        // What is written as it was is no change.
        let same = "image.rating = 2 image:move_to(\"Tour\") image:unmark()";
        assert!(ran(same, &[photo("DSCF0001")]).unwrap().wishes[0].is_empty());
    }

    #[test]
    fn a_script_is_run_for_each_photo_and_can_count_them() {
        let text = r#"
            count = (count or 0) + 1
            if image.filename ~= "B.JPG" then image.description = "Photo " .. count end
            print(image.filename, count)
        "#;
        let ran = ran(text, &[photo("A"), photo("B"), photo("C")]).unwrap();
        let captions: Vec<Option<&str>> = ran
            .wishes
            .iter()
            .map(|wish| wish.change.caption.as_deref())
            .collect();
        assert_eq!(captions, [Some("Photo 1"), None, Some("Photo 3")]);
        assert_eq!(ran.printed, ["A.JPG 1", "B.JPG 2", "C.JPG 3"]);
    }

    #[test]
    fn a_mistake_is_told_with_its_line() {
        let told = |text: &str| ran(text, &[photo("DSCF0001")]).unwrap_err();
        assert_eq!(
            told("\nimage.rate = 5"),
            "mine.lua:2: \"rate\" of an image cannot be written (DSCF0001)"
        );
        assert!(told("local a = image.rate").contains("an image has no \"rate\""));
        assert!(told("image.rating = 6").contains("0 to 5, not 6"));
        assert!(told("image.rating = -1").contains("image:mark()"));
        assert!(told("image.filename = \"other\"").contains("\"filename\""));
        assert!(told("image:move_to(\"a/b\")").contains("cannot be a name"));
        assert!(told("if image then").starts_with("mine.lua:1:"));
    }

    #[test]
    fn a_script_reaches_nothing_outside() {
        for reached in [
            "io", "os", "require", "load", "loadfile", "dofile", "debug", "package",
        ] {
            let text = format!("image.title = type({reached})");
            let wish = ran(&text, &[photo("A")]).unwrap().wishes.remove(0);
            assert_eq!(wish.change.title.as_deref(), Some("nil"), "{reached}");
        }
        let greedy =
            "local all = {} while true do all[#all + 1] = string.rep(\"x\", 1000000) .. #all end";
        assert!(ran(greedy, &[photo("A")]).unwrap_err().contains("memory"));
    }

    #[test]
    fn a_script_that_never_ends_can_be_stopped() {
        let cancel: Arc<AtomicBool> = Arc::default();
        let stop = cancel.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            stop.store(true, Ordering::Relaxed);
        });
        let ran = run(
            "while true do end",
            "x.lua",
            &[photo("A")],
            &cancel,
            &mut |_| {},
        );
        assert_eq!(ran, Ok(None));
        stopper.join().unwrap();
    }

    #[test]
    fn a_script_says_its_name_and_what_it_does() {
        let text =
            "-- name: Best of\n--About:  Moves the best: five hearts\nimage:mark()\n-- name: no";
        let header = Header::of(text, "best.lua");
        assert_eq!(header.name, "Best of");
        assert_eq!(header.about, "Moves the best: five hearts");
        let silent = Header::of("image:mark()", "best.lua");
        assert_eq!((silent.name.as_str(), silent.about.as_str()), ("best", ""));
    }

    #[test]
    fn a_change_and_its_contrary_give_back_what_was_said() {
        let before = photo("A").said;
        let change = Change {
            stars: Some(4),
            title: Some("On stage".to_string()),
            add_keywords: vec!["music".to_string()],
            remove_keywords: vec!["Concert".to_string()],
            ..Change::default()
        };
        let after = change.applied_to(&before);
        assert_eq!(Change::between(&before, &after), change);
        assert_eq!(Change::between(&after, &before).applied_to(&after), before);
    }
}
