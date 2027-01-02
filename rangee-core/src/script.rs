//! Scripts the user writes in Lua. A script is run once for each photo and
//! writes nothing by itself: what it asks for is given back, to be shown,
//! then done or not.

use std::cell::RefCell;
use std::fs;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use mlua::{
    AnyUserData, FromLua, FromLuaMulti, HookTriggers, IntoLua, IntoLuaMulti, Lua, LuaOptions,
    MetaMethod, StdLib, UserData, UserDataFields, UserDataMethods, Value, VmState,
};

use crate::albums::Change;
use crate::describe::{Describer, LONGEST_QUESTION, picture_in};
use crate::folder_db::FolderDb;
use crate::library_db::{AlbumTarget, Library};
use crate::platform::hidden;
use crate::script_help::code_of;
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
/// The programs a script may run for one photo: more is a mistake in it.
const MOST_PROGRAMS: usize = 20;
/// What a program writes on its way is kept there, beside the copy.
const SAID: &str = ".said";
/// How often it is looked whether a program ended, or is to be stopped.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// Why `image:ask()` is refused, for the window to say it in the language
/// of the user.
pub const NO_LLM: &str =
    "image:ask() needs the LLM: it is disabled in the settings of rangée, under AI";
pub const NO_TEXTS: &str = "the settings of rangée do not let the LLM write texts: give image:ask() a list of answers to choose from";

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
    /// Where the programs a script runs find a copy of its file. `None` when
    /// the script may not run any.
    pub copy: Option<String>,
    /// The programs the script asked for, each with its words.
    pub programs: Vec<Vec<String>>,
    /// Its file, to show it to a model.
    pub file: PathBuf,
}

/// What answers the questions a script asks about photos.
pub enum Asking {
    /// Nothing may: a script that asks is told so.
    Off,
    /// The first of the answers it gives to choose from, or a few words. To
    /// try a script on photos that do not exist.
    Pretended,
    /// A model of Ollama, that looks at the photo.
    Model {
        model: Arc<Describer>,
        /// Whether it may also answer in its own words.
        writes: bool,
    },
}

/// Whether a script asks a model about photos.
pub fn asks(text: &str) -> bool {
    let code = code_of(text);
    code.split(':').skip(1).any(|after| {
        let within = |one: char| one.is_alphanumeric() || one == '_';
        after.trim_start().split(|one| !within(one)).next() == Some("ask")
    })
}

/// What a script asks for a photo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wish {
    /// The programs to run, before anything else.
    pub programs: Vec<Vec<String>>,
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

    pub(crate) fn between(before: &Photo, after: &Photo) -> Wish {
        Wish {
            programs: after.programs.clone(),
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
pub(crate) fn a_name(text: &str) -> std::result::Result<String, String> {
    let text = text.trim();
    match text.is_empty() || text.contains(['\n', '\r', '/']) {
        true => Err(format!("\"{text}\" cannot be a name")),
        false => Ok(text.to_string()),
    }
}

fn one_line(text: &str) -> mlua::Result<String> {
    a_name(text).map_err(told)
}

fn no_programs() -> mlua::Error {
    told("this script may not run other programs: the settings of rangée allow it, under Scripts")
}

/// What `image:ask()` needs besides the photo.
struct Answering {
    asking: Asking,
    cancel: Arc<AtomicBool>,
}

impl Answering {
    /// `None` for what holds no picture, as a video.
    fn answer(
        &self,
        photo: &Photo,
        question: &str,
        answers: Option<Vec<String>>,
    ) -> mlua::Result<Option<String>> {
        let question = question.trim();
        if question.is_empty() {
            return Err(told("image:ask() needs a question"));
        }
        let answers = match answers {
            Some(answers) if answers.len() < 2 => {
                return Err(told(
                    "image:ask() needs two answers at least to choose from",
                ));
            }
            answers => answers.unwrap_or_default(),
        };
        let long = answers.iter().map(|answer| answer.chars().count());
        if question.chars().count() + long.sum::<usize>() > LONGEST_QUESTION {
            return Err(told(format!(
                "a question and its answers hold {LONGEST_QUESTION} letters at most"
            )));
        }
        match &self.asking {
            Asking::Off => Err(told(NO_LLM)),
            Asking::Model { writes: false, .. } if answers.is_empty() => Err(told(NO_TEXTS)),
            Asking::Pretended => Ok(Some(
                answers
                    .into_iter()
                    .next()
                    .unwrap_or("an answer".to_string()),
            )),
            Asking::Model { model, .. } => {
                // Before the picture is read: a script that catches the stop
                // asks again at once.
                if self.cancel.load(Ordering::Relaxed) {
                    return Err(told("stopped"));
                }
                let failed = |error: Error| told(error.to_string());
                let Some(jpeg) = picture_in(&photo.file).map_err(failed)? else {
                    return Ok(None);
                };
                self.wait_for(model.clone(), jpeg, question.to_string(), answers)
            }
        }
    }

    /// Ollama says nothing while it loads the model and looks at the photo:
    /// it is waited for elsewhere, so that the script can be stopped at once.
    fn wait_for(
        &self,
        model: Arc<Describer>,
        jpeg: Vec<u8>,
        question: String,
        answers: Vec<String>,
    ) -> mlua::Result<Option<String>> {
        let (answered, waits) = channel();
        let cancel = self.cancel.clone();
        thread::spawn(move || {
            // Nobody listens any more once the script was stopped.
            let _ = answered.send(model.ask_about(&jpeg, &question, &answers, &cancel));
        });
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(told("stopped"));
            }
            match waits.recv_timeout(LOOK_AGAIN) {
                Ok(Ok(Some(answer))) => return Ok(Some(answer)),
                Ok(Ok(None)) => return Err(told("stopped")),
                Ok(Err(error)) => return Err(told(error.to_string())),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(told("the model could not be asked"));
                }
            }
        }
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
        fields.add_field_method_get("copy", |_, photo| {
            photo.copy.clone().ok_or_else(no_programs)
        });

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
        methods.add_method(
            "ask",
            |lua, photo, (question, answers): (String, Option<Vec<String>>)| {
                let answering = lua.app_data_ref::<Answering>();
                let answering = answering.expect("it is there before the script runs");
                answering.answer(photo, &question, answers)
            },
        );
        // Asked for only, as all the rest: it is run once agreed to.
        methods.add_method_mut("run", |_, photo, words: mlua::Variadic<String>| {
            if photo.copy.is_none() {
                return Err(no_programs());
            }
            if words
                .first()
                .is_none_or(|program| program.trim().is_empty())
            {
                return Err(told("image:run() needs the name of a program"));
            }
            if photo.programs.len() == MOST_PROGRAMS {
                return Err(told(format!(
                    "a script runs {MOST_PROGRAMS} programs at most for one image"
                )));
            }
            photo.programs.push(words.into_iter().collect());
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

/// The names of what a photo gives to a script, as they are declared.
#[derive(Default)]
struct Names(Vec<String>);

impl<T> UserDataFields<T> for Names {
    fn add_field<V: IntoLua + 'static>(&mut self, name: impl Into<String>, _: V) {
        self.0.push(format!("image.{}", name.into()));
    }

    fn add_field_method_get<M, R>(&mut self, name: impl Into<String>, _: M)
    where
        M: Fn(&Lua, &T) -> mlua::Result<R> + 'static,
        R: IntoLua,
    {
        self.0.push(format!("image.{}", name.into()));
    }

    fn add_field_method_set<M, A>(&mut self, name: impl Into<String>, _: M)
    where
        M: FnMut(&Lua, &mut T, A) -> mlua::Result<()> + 'static,
        A: FromLua,
    {
        self.0.push(format!("image.{} =", name.into()));
    }

    fn add_field_function_get<F, R>(&mut self, name: impl Into<String>, _: F)
    where
        F: Fn(&Lua, AnyUserData) -> mlua::Result<R> + 'static,
        R: IntoLua,
    {
        self.0.push(format!("image.{}", name.into()));
    }

    fn add_field_function_set<F, A>(&mut self, name: impl Into<String>, _: F)
    where
        F: FnMut(&Lua, AnyUserData, A) -> mlua::Result<()> + 'static,
        A: FromLua,
    {
        self.0.push(format!("image.{} =", name.into()));
    }

    // Lua's own, which a script does not write.
    fn add_meta_field<V: IntoLua + 'static>(&mut self, _: impl Into<String>, _: V) {}

    fn add_meta_field_with<F, R>(&mut self, _: impl Into<String>, _: F)
    where
        F: FnOnce(&Lua) -> mlua::Result<R> + 'static,
        R: IntoLua,
    {
    }
}

impl<T> UserDataMethods<T> for Names {
    fn add_method<M, A, R>(&mut self, name: impl Into<String>, _: M)
    where
        M: Fn(&Lua, &T, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.push(format!("image:{}", name.into()));
    }

    fn add_method_mut<M, A, R>(&mut self, name: impl Into<String>, _: M)
    where
        M: FnMut(&Lua, &mut T, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.push(format!("image:{}", name.into()));
    }

    fn add_function<F, A, R>(&mut self, name: impl Into<String>, _: F)
    where
        F: Fn(&Lua, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.push(format!("image.{}", name.into()));
    }

    fn add_function_mut<F, A, R>(&mut self, name: impl Into<String>, _: F)
    where
        F: FnMut(&Lua, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.push(format!("image.{}", name.into()));
    }

    fn add_meta_method<M, A, R>(&mut self, _: impl Into<String>, _: M)
    where
        M: Fn(&Lua, &T, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
    }

    fn add_meta_method_mut<M, A, R>(&mut self, _: impl Into<String>, _: M)
    where
        M: FnMut(&Lua, &mut T, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
    }

    fn add_meta_function<F, A, R>(&mut self, _: impl Into<String>, _: F)
    where
        F: Fn(&Lua, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
    }

    fn add_meta_function_mut<F, A, R>(&mut self, _: impl Into<String>, _: F)
    where
        F: FnMut(&Lua, A) -> mlua::Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
    }
}

/// All that a script may ask of a photo, as it writes it: `image.album` can
/// be read, `image.rating =` can be written, `image:mark` can be called.
pub fn names_of_an_image() -> Vec<String> {
    let mut names = Names::default();
    <Photo as UserData>::add_fields(&mut names);
    <Photo as UserData>::add_methods(&mut names);
    names.0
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
            // Numbers and texts first: Lua writes 8.0 where Rust writes 8.
            line.push(match lua.coerce_string(word.clone())? {
                Some(text) => text.to_string_lossy().to_string(),
                None => word.to_string()?,
            });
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
        move |lua, _| {
            if !cancel.load(Ordering::Relaxed) {
                return Ok(VmState::Continue);
            }
            // At each step from now on: a script that catches its mistakes
            // would catch this one too, and go on.
            lua.set_hook(HookTriggers::new().every_nth_instruction(1), |_, _| {
                Err(told("stopped"))
            })?;
            Err(told("stopped"))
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

/// The line of the script `file` an error of [`run`] is about, from 1, and
/// the error without it.
pub fn line_of<'a>(error: &'a str, file: &str) -> Option<(u32, &'a str)> {
    let rest = error.strip_prefix(file)?.strip_prefix(':')?;
    let (line, words) = rest.split_once(':')?;
    Some((line.parse().ok()?, words.trim_start()))
}

/// Runs the script `text`, in the file of that name, on each photo.
/// `asking` answers what it asks about them.
/// `progress` is told how many are done. `Ok(None)` once stopped; an error
/// is told with its line and the photo it came with.
pub fn run(
    text: &str,
    file: &str,
    photos: &[Photo],
    asking: Asking,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(usize),
) -> std::result::Result<Option<Ran>, String> {
    let printed: Rc<RefCell<Vec<String>>> = Rc::default();
    let mut wishes = Vec::with_capacity(photos.len());
    let plain = |error: mlua::Error| in_plain_words(&error, file);
    let lua = enclosed(cancel.clone(), printed.clone()).map_err(plain)?;
    lua.set_app_data(Answering {
        asking,
        cancel: cancel.clone(),
    });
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
    /// The file the programs get a copy of, from the root of the drive.
    pub file: String,
    /// As it was when the script read it.
    pub was: Photo,
    pub wish: Wish,
}

/// What came of the programs a script asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Programs {
    /// The photos nothing went wrong with, for which the rest may be done.
    pub well: Vec<Agreed>,
    /// What went wrong, one line for each photo.
    pub wrong: Vec<String>,
}

/// Runs the programs asked for each photo, one after the other, each photo
/// with a copy of its own that is deleted afterwards. A photo a program
/// fails with is told, and the programs that were to follow are not run for
/// it. Those not reached when it is stopped are in neither list.
pub fn run_programs(
    root: &Path,
    agreed: Vec<Agreed>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
) -> Programs {
    let mut ran = Programs::default();
    let of = agreed.len();
    for (at, one) in agreed.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match programs_of(root, &one, cancel) {
            Ok(true) => ran.well.push(one),
            Ok(false) => break,
            Err(why) => ran.wrong.push(format!("{}: {why}", one.stem)),
        }
        progress(at + 1, of);
    }
    ran
}

/// Runs the programs asked for one photo. `Ok(false)` once stopped.
fn programs_of(
    root: &Path,
    agreed: &Agreed,
    cancel: &AtomicBool,
) -> std::result::Result<bool, String> {
    let (programs, copy) = match &agreed.was.copy {
        Some(copy) if !agreed.wish.programs.is_empty() => (&agreed.wish.programs, Path::new(copy)),
        _ => return Ok(true),
    };
    let told = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let folder = copy.parent().expect("a copy is in a folder of its own");
    fs::create_dir_all(folder).map_err(|error| told(folder, error))?;
    let run = || {
        let original = root.join(&agreed.file);
        fs::copy(&original, copy).map_err(|error| told(&original, error))?;
        for words in programs {
            if !run_one(words, folder, cancel)? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    let ran = run();
    let cleaned = fs::remove_dir_all(folder).map_err(|error| told(folder, error));
    ran.and_then(|ran| cleaned.map(|()| ran))
}

/// Runs a program in `folder` and waits for its end. `Ok(false)` once
/// stopped; an error tells its last words when it failed.
fn run_one(
    words: &[String],
    folder: &Path,
    cancel: &AtomicBool,
) -> std::result::Result<bool, String> {
    let program = &words[0];
    let told = |error: std::io::Error| format!("{program}: {error}");
    let mut said = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(folder.join(SAID))
        .map_err(told)?;
    let mut running = hidden(program)
        .args(&words[1..])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(said.try_clone().map_err(told)?)
        .stderr(said.try_clone().map_err(told)?)
        .spawn()
        .map_err(told)?;
    let ended = loop {
        if let Some(ended) = running.try_wait().map_err(told)? {
            break ended;
        }
        if cancel.load(Ordering::Relaxed) {
            running.kill().map_err(told)?;
            running.wait().map_err(told)?;
            return Ok(false);
        }
        std::thread::sleep(LOOK_AGAIN);
    };
    if ended.success() {
        return Ok(true);
    }
    let mut text = Vec::new();
    said.rewind().map_err(told)?;
    said.read_to_end(&mut text).map_err(told)?;
    let text = String::from_utf8_lossy(&text);
    let last = text.lines().map(str::trim).rfind(|line| !line.is_empty());
    Err(match last {
        Some(last) => format!("{program}: {last}"),
        None => format!("{program}: {ended}"),
    })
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
    use std::io::Write;
    use std::net::TcpListener;

    use super::*;
    use crate::heif::Pixels;
    use crate::thumbs::encoded_small;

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
        run(
            text,
            "mine.lua",
            photos,
            Asking::Off,
            &Arc::default(),
            &mut |_| {},
        )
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
                programs: Vec::new(),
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
    fn what_is_no_text_is_printed_as_lua_writes_it() {
        let ran = ran("print(true, nil, 1.5, \"a\")", &[photo("A")]).unwrap();
        assert_eq!(ran.printed, ["true nil 1.5 a"]);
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
    fn the_line_of_a_mistake_is_found_in_what_is_told() {
        let error = ran("\nimage.rate = 5", &[photo("DSCF0001")]).unwrap_err();
        assert_eq!(
            line_of(&error, "mine.lua"),
            Some((2, "\"rate\" of an image cannot be written (DSCF0001)"))
        );
        assert_eq!(line_of(&error, "other.lua"), None);
        assert_eq!(line_of("not enough memory", "mine.lua"), None);
    }

    #[test]
    fn what_a_photo_gives_is_known_by_its_name() {
        let names = names_of_an_image();
        for name in [
            "image.album",
            "image.rating",
            "image.rating =",
            "image:mark",
        ] {
            assert!(names.iter().any(|known| known == name), "{name}");
        }
        assert!(!names.iter().any(|known| known == "image.album ="));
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

    /// A path as a script writes it: `\` has a meaning of its own there.
    fn in_lua(path: &Path) -> String {
        path.display().to_string().replace('\\', "/")
    }

    /// A photo of a script that may run programs, whose file is `file` of the
    /// drive at `root`.
    fn to_run(root: &Path, file: &str, text: &str) -> Agreed {
        fs::write(root.join(file), "picture").unwrap();
        let stem = file.strip_suffix(".JPG").unwrap();
        let copy = root.join("copies").join(stem).join(file);
        let was = Photo {
            copy: Some(copy.to_string_lossy().into_owned()),
            ..photo(stem)
        };
        Agreed {
            folder: String::new(),
            stem: stem.to_string(),
            file: file.to_string(),
            wish: ran(text, std::slice::from_ref(&was))
                .unwrap()
                .wishes
                .remove(0),
            was,
        }
    }

    #[test]
    fn a_program_is_only_asked_for_and_only_when_allowed() {
        for text in ["image:run(\"touch\", \"a\")", "print(image.copy)"] {
            let refused = ran(text, &[photo("A")]).unwrap_err();
            assert!(refused.contains("may not run other programs"), "{refused}");
        }
        let dir = tempfile::tempdir().unwrap();
        let made = dir.path().join("made");
        let named = in_lua(&made);
        let text = format!("image:run(\"touch\", \"{named}\")");
        let asked = to_run(dir.path(), "A.JPG", &text);
        assert_eq!(asked.wish.programs, [["touch", &named]]);
        assert!(!made.exists());
        let nothing = to_run(dir.path(), "B.JPG", "local seen = image.copy");
        assert!(nothing.wish.is_empty());

        let allowed = Photo {
            copy: Some("/copies/A.JPG".to_string()),
            ..photo("A")
        };
        for (text, why) in [
            ("image:run()", "needs the name"),
            ("while true do image:run(\"true\") end", "20 programs"),
        ] {
            let refused = ran(text, std::slice::from_ref(&allowed)).unwrap_err();
            assert!(refused.contains(why), "{refused}");
        }
    }

    #[test]
    fn a_program_gets_a_copy_that_is_deleted_and_the_photo_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // It writes over the copy, then puts it elsewhere.
        let text = format!(
            r#"image:run("sh", "-c", 'printf changed >> "$1"', "sh", image.copy)
               image:run("cp", image.copy, "{}/" .. image.filename .. ".out")"#,
            in_lua(root)
        );
        let agreed = ["A.JPG", "B.JPG"].map(|file| to_run(root, file, &text));
        let mut told = Vec::new();
        let ran = run_programs(
            root,
            agreed.to_vec(),
            &AtomicBool::new(false),
            &mut |done, of| told.push((done, of)),
        );
        assert_eq!((ran.well.len(), ran.wrong), (2, Vec::new()));
        assert_eq!(told, [(1, 2), (2, 2)]);
        for file in ["A.JPG", "B.JPG"] {
            let read = |name: String| fs::read_to_string(root.join(name)).unwrap();
            assert_eq!(read(file.to_string()), "picture");
            assert_eq!(read(format!("{file}.out")), "picturechanged");
        }
        assert_eq!(fs::read_dir(root.join("copies")).unwrap().count(), 0);
    }

    #[test]
    fn a_program_that_fails_is_told_and_keeps_only_its_photo_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let agreed = vec![
            to_run(
                root,
                "A.JPG",
                r#"image:run("sh", "-c", "echo no room; exit 3") image:run("touch", image.copy .. "/../../never")"#,
            ),
            to_run(root, "B.JPG", r#"image:run("no-such-program-at-all")"#),
            to_run(root, "C.JPG", "image.rating = 5"),
        ];
        let ran = run_programs(root, agreed, &AtomicBool::new(false), &mut |_, _| {});
        let well: Vec<&str> = ran.well.iter().map(|one| one.stem.as_str()).collect();
        assert_eq!(well, ["C"]);
        assert_eq!(ran.wrong[0], "A: sh: no room");
        assert!(ran.wrong[1].starts_with("B: no-such-program-at-all: "));
        assert_eq!(fs::read_dir(root.join("copies")).unwrap().count(), 0);
    }

    #[test]
    fn a_program_that_never_ends_is_stopped_and_the_next_photos_are_left() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let agreed = ["A.JPG", "B.JPG"]
            .map(|file| to_run(root, file, r#"image:run("sleep", "60")"#))
            .to_vec();
        let begun = std::time::Instant::now();
        let cancel = AtomicBool::new(false);
        let ran = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::Relaxed);
            });
            run_programs(root, agreed, &cancel, &mut |_, _| {})
        });
        assert_eq!(ran, Programs::default());
        assert!(begun.elapsed() < Duration::from_secs(30));
    }

    /// A stand-in for Ollama that gives these answers, one each time it is
    /// asked, and then what it was asked.
    fn stand_in(
        answers: &'static [&'static str],
    ) -> (Arc<Describer>, thread::JoinHandle<Vec<serde_json::Value>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut got = Vec::new();
                let mut part = [0; 4096];
                asked.push(loop {
                    let read = stream.read(&mut part).unwrap();
                    got.extend_from_slice(&part[..read]);
                    let text = String::from_utf8_lossy(&got).into_owned();
                    if let Some((_, body)) = text.split_once("\r\n\r\n")
                        && let Ok(whole) = serde_json::from_str(body)
                    {
                        break whole;
                    }
                });
                let body = serde_json::json!({ "response": answer, "done": true });
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}\n"
                )
                .unwrap();
            }
            asked
        });
        (
            Arc::new(Describer::new(&address, "a-model", "English")),
            served,
        )
    }

    /// Two photos with their files, and one whose file is a video.
    fn with_files(dir: &Path) -> Vec<Photo> {
        let photos = ["A.JPG", "B.JPG", "C.MOV"].map(|name| {
            let file = dir.join(name);
            let picture = Pixels {
                width: 64,
                height: 48,
                rgb: vec![0; 64 * 48 * 3],
            };
            let written = match name.ends_with("JPG") {
                true => encoded_small(&picture).unwrap(),
                false => b"a video".to_vec(),
            };
            fs::write(&file, written).unwrap();
            Photo {
                file,
                ..photo(name)
            }
        });
        photos.to_vec()
    }

    fn asked(
        text: &str,
        photos: &[Photo],
        model: &Arc<Describer>,
        writes: bool,
    ) -> std::result::Result<Option<Ran>, String> {
        let asking = Asking::Model {
            model: model.clone(),
            writes,
        };
        run(
            text,
            "mine.lua",
            photos,
            asking,
            &Arc::default(),
            &mut |_| {},
        )
    }

    #[test]
    fn a_script_asks_a_model_about_each_photo() {
        let dir = tempfile::tempdir().unwrap();
        let (model, served) = stand_in(&[r#"{"answer": "yes"}"#, r#"{"answer": "no"}"#]);
        let text = r#"
            local dog = image:ask("Is there a dog?", {"yes", "no"})
            print(dog)
            if dog == "yes" then image:attach_tag("dog") end
        "#;
        // Short answers are allowed without the texts.
        let ran = asked(text, &with_files(dir.path()), &model, false);
        let ran = ran.unwrap().unwrap();
        // A video is not shown to the model.
        assert_eq!(ran.printed, ["yes", "no", "nil"]);
        assert_eq!(ran.wishes[0].change.add_keywords, ["dog"]);
        assert!(ran.wishes[1].is_empty() && ran.wishes[2].is_empty());
        for question in served.join().unwrap() {
            assert_eq!(question["model"], "a-model");
            let prompt = question["prompt"].as_str().unwrap();
            assert!(prompt.contains("Is there a dog?"));
            let answers = &question["format"]["properties"]["answer"]["enum"];
            assert_eq!(*answers, serde_json::json!(["yes", "no"]));
            assert!(!question["images"][0].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn a_model_answers_in_its_own_words_where_it_may_write_texts() {
        let dir = tempfile::tempdir().unwrap();
        let [first, _, video] = with_files(dir.path()).try_into().unwrap();
        let photos = &[first, video];
        // As the manual writes it: a video keeps its caption.
        let text = r#"image.description = image:ask("Describe it.") or image.description"#;
        let (model, served) = stand_in(&[" A black square.\n"]);
        let refused = asked(text, photos, &model, false).unwrap_err();
        assert!(refused.contains("a list"), "{refused}");
        let ran = asked(text, photos, &model, true).unwrap().unwrap();
        let caption = ran.wishes[0].change.caption.as_deref();
        assert_eq!(caption, Some("A black square."));
        assert!(ran.wishes[1].is_empty());
        assert!(served.join().unwrap()[0].get("format").is_none());
    }

    #[test]
    fn a_script_ends_when_its_question_cannot_be_answered() {
        let dir = tempfile::tempdir().unwrap();
        let photos = with_files(dir.path());
        let question = r#"image:ask("Is there a dog?", {"yes", "no"})"#;
        let disabled = ran(question, &photos).unwrap_err();
        assert!(disabled.contains("disabled"), "{disabled}");

        // Ollama answers for the first photo and is gone for the second.
        let (model, served) = stand_in(&[r#"{"answer": "yes"}"#]);
        assert!(asked(question, &photos, &model, true).is_err());
        served.join().unwrap();

        let (model, served) = stand_in(&[r#"{"answer": "perhaps"}"#]);
        let other = asked(question, &photos, &model, true).unwrap_err();
        assert!(other.contains("none of the answers"), "{other}");
        served.join().unwrap();

        for (wrong, told) in [
            (r#"image:ask(" ")"#, "a question"),
            (r#"image:ask("A dog?", {"yes"})"#, "two answers"),
            (r#"image:ask(string.rep("a", 2000))"#, "letters at most"),
        ] {
            let error = ran(wrong, &photos).unwrap_err();
            assert!(error.contains(told), "{error}");
        }
    }

    #[test]
    fn a_script_is_stopped_while_the_model_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // It takes the question and never answers.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let cancel: Arc<AtomicBool> = Arc::default();
        let stop = cancel.clone();
        let silent = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stop.store(true, Ordering::Relaxed);
            stream
        });
        let asking = Asking::Model {
            model: Arc::new(Describer::new(&address, "a-model", "English")),
            writes: true,
        };
        let ran = run(
            // Nor can the script go on after it.
            r#"while true do pcall(function() image:ask("A dog?") end) end"#,
            "x.lua",
            &with_files(dir.path()),
            asking,
            &cancel,
            &mut |_| {},
        );
        assert_eq!(ran, Ok(None));
        drop(silent.join().unwrap());
    }

    #[test]
    fn a_script_that_asks_a_model_is_told_from_the_others() {
        for asking in [
            r#"image:ask("A dog?")"#,
            "local photo = image\nphoto:ask ('A dog?')",
            r#"image : ask "A dog?""#,
        ] {
            assert!(asks(asking), "{asking}");
        }
        for not in [
            r#"-- image:ask("A dog?")"#,
            r#"print("image:ask()")"#,
            "image:mark()",
            "image:asked()",
        ] {
            assert!(!asks(not), "{not}");
        }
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
            // Nor does it help to catch the stop.
            "while true do pcall(function() while true do end end) end",
            "x.lua",
            &[photo("A")],
            Asking::Off,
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
