//! Running a script from the command line, without a window: what it would
//! change is listed first, and done if the user agrees, as in the window.

use std::fs::{self, File, TryLockError};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use gettextrs::{LocaleCategory, gettext as tr, setlocale};
use gtk::glib;
use rangee_core::assistant::{Allowed, Conversation, Shown, Window};
use rangee_core::in_use;
use rangee_core::library_db::Library;
use rangee_core::script::carry_out;
use rangee_core::search::Search;

use crate::proposals::Desk;
use crate::scripts::{self, Chosen, Script};
use crate::settings::{Ai, Assistant, Settings};
use crate::tasks::{self, RunOn, ScriptToRun};
use crate::window::scripted_summary;
use crate::{keywords, window};

/// What the command line asks to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The name of the script, or that of its file.
    pub script: String,
    /// The photos, as in the location field.
    pub on: String,
    /// The working drive, instead of the one used last.
    pub library: Option<PathBuf>,
}

/// Takes the right to write on the drives from this computer, for as long as
/// the file given back stays open. `None` when a window or a command of
/// rangée has it: two at once would write over each other.
pub fn alone() -> Result<Option<File>, String> {
    let folder = glib::user_data_dir().join("rangee");
    let path = folder.join("running");
    let told = |error: std::io::Error| format!("{}: {error}", path.display());
    fs::create_dir_all(&folder).map_err(told)?;
    let file = File::create(&path).map_err(told)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(told(error)),
    }
}

/// Answers an AI assistant, which started rangée, until it leaves. It only
/// looks: a window of rangée may be open meanwhile.
pub fn answer_assistant() -> Result<(), String> {
    let mut talk = Conversation::new(env!("CARGO_PKG_VERSION"));
    let language = window::interface_language();
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|error| error.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        // Read again each time: what is switched off is off at once.
        let seen = seen_by_assistant();
        let window = seen.as_ref().ok().and_then(|seen| seen.window.as_ref());
        let shown = seen.as_ref().map(|seen| Shown {
            root: &seen.root,
            allowed: seen.allowed,
            language: &language,
            window: window.map(|window| window as &dyn Window),
        });
        if let Some(answer) = talk.answer(&line, shown.map_err(String::clone)) {
            writeln!(output, "{answer}")
                .and_then(|()| output.flush())
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// How long an assistant is kept waiting for the user: they often give up
/// after a minute.
const ANSWERED_WITHIN: Duration = Duration::from_secs(40);

/// The window open on this drive, as an assistant reaches it.
struct OpenWindow {
    root: PathBuf,
}

impl OpenWindow {
    fn came_of(&self, id: &str) -> Result<String, String> {
        let told = |error: std::io::Error| error.to_string();
        match Desk::new().outcome(id, ANSWERED_WITHIN).map_err(told)? {
            Some(words) => Ok(words),
            None if alone()?.is_some() => {
                Desk::new().withdraw(id).map_err(told)?;
                Err("rangée was closed before the user answered: nothing was changed".to_string())
            }
            None => Ok(format!(
                "The user has not answered yet. Ask proposal_outcome about {id} later."
            )),
        }
    }
}

impl Window for OpenWindow {
    fn propose(&self, changes: &serde_json::Value) -> Result<String, String> {
        if alone()?.is_some() {
            return Err(
                "rangée is not open. Ask the user to open it, then propose the changes again."
                    .to_string(),
            );
        }
        let id = Desk::new().propose(&self.root, changes);
        self.came_of(&id.map_err(|error| error.to_string())?)
    }

    fn outcome(&self, proposal: &str) -> Result<String, String> {
        self.came_of(proposal)
    }
}

/// What an assistant has before it.
struct Seen {
    root: PathBuf,
    allowed: Allowed,
    window: Option<OpenWindow>,
}

/// The drive an assistant looks at, and what it may do with it. Why it sees
/// nothing is told in English, as all that is meant for an assistant.
fn seen_by_assistant() -> Result<Seen, String> {
    let settings = Settings::load().map_err(|error| error.to_string())?;
    if settings.ai() == Ai::Off || !settings.assistant_may(Assistant::Look) {
        return Err("The user does not let an assistant look at their photos. \
             They can allow it in the settings of rangée, under AI."
            .to_string());
    }
    let root = settings.active_drive();
    let root = root.ok_or("No library is open in rangée")?;
    if !Library::exists(&root) {
        return Err(format!("The library is not connected: {}", root.display()));
    }
    let allowed = Allowed {
        people: settings.assistant_may(Assistant::SeePeople),
        places: settings.assistant_may(Assistant::SeePlaces),
        text: settings.assistant_may(Assistant::SeeText),
        pictures: settings.assistant_may(Assistant::SeePictures),
    };
    let window = settings.assistant_may(Assistant::Propose);
    let window = window.then(|| OpenWindow { root: root.clone() });
    Ok(Seen {
        root,
        allowed,
        window,
    })
}

/// What to add to the settings of an assistant for it to start this rangée,
/// as most of them write it.
pub fn for_the_assistant() -> Result<String, String> {
    let (command, arguments) = if crate::health::sandboxed() {
        ("flatpak".to_string(), vec!["run", crate::APP_ID, "--mcp"])
    } else {
        let me = std::env::current_exe().map_err(|error| error.to_string())?;
        (me.to_string_lossy().into_owned(), vec!["--mcp"])
    };
    let rangee = serde_json::json!({"command": command, "args": arguments});
    let whole = serde_json::json!({"mcpServers": {"rangee": rangee}});
    serde_json::to_string_pretty(&whole).map_err(|error| error.to_string())
}

/// The script called that way, by its name or by that of its file.
fn named<'a>(scripts: &'a [Script], name: &str) -> Result<&'a Script, String> {
    let wanted = name.to_lowercase();
    let is_it = |script: &&Script| {
        let file = script.file.to_lowercase();
        file == wanted
            || file.strip_suffix(".lua") == Some(&wanted)
            || script.header.name.to_lowercase() == wanted
    };
    let found: Vec<&Script> = scripts.iter().filter(is_it).collect();
    match found.as_slice() {
        [script] => Ok(script),
        [] => {
            let known: Vec<String> = scripts
                .iter()
                .map(|script| format!("  {}  ({})", script.header.name, script.file))
                .collect();
            let none = tr("There is no script called “{}”. There are:").replace("{}", name);
            Err(format!("{none}\n{}", known.join("\n")))
        }
        several => {
            let files: Vec<&str> = several.iter().map(|script| script.file.as_str()).collect();
            let many = tr("Several scripts are called “{}”. Give the name of the file:");
            Err(format!("{} {}", many.replace("{}", name), files.join(", ")))
        }
    }
}

/// Whether an answer is a yes: in English, or in the language of the user.
fn is_yes(answer: &str, yes: &str) -> bool {
    let answer = answer.trim().to_lowercase();
    !answer.is_empty() && ["y", "yes", yes].contains(&answer.as_str())
}

/// The mark of this computer on a drive, taken away at the end.
struct Marked<'a> {
    root: &'a Path,
    computer: String,
}

impl Marked<'_> {
    fn new(root: &Path, computer: String) -> Result<Marked<'_>, String> {
        let told = |error: rangee_core::Error| error.to_string();
        if let Some(mark) = in_use::read(root).map_err(told)?
            && mark.computer != computer
        {
            let used = tr("“{}” is marked as in use by another computer: {name}");
            return Err(used
                .replace("{}", &root.display().to_string())
                .replace("{name}", &mark.name));
        }
        in_use::mark(root, &computer, &glib::host_name()).map_err(told)?;
        Ok(Marked { root, computer })
    }
}

impl Drop for Marked<'_> {
    fn drop(&mut self) {
        if let Err(error) = in_use::release(self.root, &self.computer) {
            eprintln!("{error}");
        }
    }
}

/// Runs the script. Tells whether all went well.
pub fn run(asked: &Run, settings: &Settings) -> Result<bool, String> {
    // SAFETY: no other thread exists yet. GTK does it for the window.
    unsafe { setlocale(LocaleCategory::LcAll, "") };
    keywords::show_in(window::interface_language());
    let Some(_alone) = alone()? else {
        return Err(tr(
            "rangée is open on your computer. Close it first, or run the script from its window.",
        ));
    };
    tasks::delete_copies_left().map_err(|error| error.to_string())?;
    let root = asked.library.clone().or_else(|| settings.active_drive());
    let root = root.ok_or_else(|| tr("There is no library: name one with --library"))?;
    if !Library::exists(&root) {
        let none = tr("“{}” is not a library of rangée, or it is not connected");
        return Err(none.replace("{}", &root.display().to_string()));
    }
    let scripts = scripts::list(&scripts::folder())?;
    let script = named(&scripts, &asked.script)?;
    let computer = settings.computer().map_err(|error| error.to_string())?;
    let _marked = Marked::new(&root, computer)?;

    let told = |error: rangee_core::Error| error.to_string();
    let search = Search::parse(&asked.on)
        .map_err(told)?
        .in_language(keywords::language());
    let photos = Library::open_or_create(&root)
        .and_then(|library| library.photos_matching(&search))
        .map_err(told)?;
    if photos.is_empty() {
        println!("{}", tr("No photo matches this search"));
        return Ok(true);
    }
    let to_run = ScriptToRun {
        file: scripts::folder().join(&script.file),
        programs: Chosen::read(settings).may_run_programs(&script.file),
        asked: tasks::AskedByScripts::read(settings),
    };
    // Ctrl+C ends the whole: nothing else stops it here.
    let cancel = Arc::new(AtomicBool::new(false));
    // Most scripts are done at once: only one that asks a model is waited for.
    let mut shown = false;
    let begun = Instant::now();
    let mut progress = |done: usize, of: usize| {
        if begun.elapsed() > Duration::from_secs(1) && std::io::stderr().is_terminal() {
            shown = true;
            eprint!("\r{done} / {of}");
        }
    };
    let proposed = tasks::propose(
        &root,
        &to_run,
        RunOn::Rows(photos),
        &window::interface_language(),
        &cancel,
        &mut progress,
    )?;
    if shown {
        eprint!("\r\x1b[K");
    }
    let (proposal, printed) = proposed.expect("nothing stops it");
    for line in printed {
        println!("{line}");
    }
    if proposal.changes.is_empty() {
        println!("{}", tr("The script changes nothing on these photos"));
        return Ok(true);
    }
    for change in &proposal.changes {
        println!("{}", change.stem);
        for line in scripts::in_words(change).lines() {
            println!("    {line}");
        }
    }
    let [heading, _] = scripts::asked_words(&proposal);
    println!("\n{heading}");
    println!(
        "{}",
        tr("Nothing is done yet. What is done from the command line cannot be undone in rangée.")
    );
    // The letter of yes in the language of the user.
    let yes = tr("y");
    print!("{} ", tr("Go on? [{yes}/N]").replace("{yes}", &yes));
    std::io::stdout()
        .flush()
        .map_err(|error| error.to_string())?;
    let mut answer = String::new();
    let mut input = std::io::stdin().lock();
    input
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    if !input.is_terminal() {
        println!();
    }
    if !is_yes(&answer, &yes) {
        println!("{}", tr("Nothing was changed"));
        return Ok(true);
    }

    let proposal = tasks::run_programs(proposal, &cancel, &mut |_, _| {});
    for line in &proposal.wrong {
        eprintln!("{line}");
    }
    let mut library = Library::open_or_create(&root).map_err(told)?;
    let (done, result) = carry_out(&mut library, &proposal.changes, &cancel, &mut |_, _| {});
    println!(
        "{}",
        scripted_summary(
            done.photos,
            proposal.photos_run(),
            &done.kept,
            &proposal.wrong
        )
    );
    result.map_err(told)?;
    Ok(proposal.wrong.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::script::Header;

    fn script(file: &str, name: &str) -> Script {
        Script {
            file: file.to_string(),
            header: Header::of(&format!("-- name: {name}"), file),
        }
    }

    #[test]
    fn a_script_is_found_by_its_name_or_its_file_and_never_guessed() {
        let scripts = [
            script("best.lua", "Best photos apart"),
            script("a.lua", "Same"),
            script("b.lua", "Same"),
        ];
        for name in ["best photos APART", "best", "best.lua"] {
            assert_eq!(named(&scripts, name).unwrap().file, "best.lua");
        }
        assert!(
            named(&scripts, "Same")
                .unwrap_err()
                .contains("a.lua, b.lua")
        );
        assert!(
            named(&scripts, "bes")
                .unwrap_err()
                .contains("Best photos apart")
        );
    }

    #[test]
    fn only_a_clear_yes_is_a_yes() {
        assert!(is_yes("y\n", "o") && is_yes("Yes", "o") && is_yes("O\n", "o"));
        for no in ["", "\n", "n\n", "ok", "o y"] {
            assert!(!is_yes(no, "o"), "{no:?}");
        }
    }
}
