//! The two steps of “Getting started” about LLMs: Ollama, which runs them,
//! and the models to choose from.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::glib;
use rangee_core::describe::{Installed, installed};
use rangee_core::ollama::{self, Said};

use crate::button_face::dress_in_full;
use crate::health::sandboxed;
use crate::message::{Message, post};
use crate::music_window::IDENTITY;
use crate::window::left_label;

/// Where programs are looked for, by Ollama's installer too: a command run
/// as administrator does not get the folders of the user.
const PROGRAMS: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

/// How long Ollama may take to answer once it is started.
const STARTING: Duration = Duration::from_secs(15);

/// A model of our benchmark, docs/benchmark.md.
struct Model {
    name: &'static str,
    /// Of the download, in tenths of a gigabyte.
    size: u64,
    /// The most it took of the graphics card, in tenths of a gigabyte.
    memory: u64,
    /// For the titles, captions and keywords of 1,000 photos.
    minutes: u32,
    told: fn() -> String,
}

/// The one to begin with, then those with the fewest mistakes on photos.
const MODELS: [Model; 8] = [
    Model {
        name: "qwen3.5:4b",
        size: 33,
        memory: 45,
        minutes: 58,
        told: || tr("Few mistakes, and good at everything"),
    },
    Model {
        name: "qwen3.5:9b",
        size: 66,
        memory: 71,
        minutes: 78,
        told: || tr("The fewest mistakes on photos, but larger"),
    },
    Model {
        name: "qwen3-vl:4b-instruct",
        size: 33,
        memory: 66,
        minutes: 63,
        told: || tr("Finds the most things in photos"),
    },
    Model {
        name: "bonsai-2:9b",
        size: 32,
        memory: 43,
        minutes: 52,
        told: || tr("Good at scripts, bad at translations"),
    },
    Model {
        name: "lfm3-vl:2b",
        size: 15,
        memory: 24,
        minutes: 19,
        told: || tr("The smallest and the fastest. For English only"),
    },
    Model {
        name: "mimo-v2.6:9b",
        size: 66,
        memory: 71,
        minutes: 111,
        told: || tr("Good at answering questions. Slow, with more mistakes on photos"),
    },
    Model {
        name: "gemma4:e4b-it-qat",
        size: 61,
        memory: 46,
        minutes: 40,
        told: || tr("Writes well in all languages. More mistakes on photos"),
    },
    Model {
        name: "ministral-3:8b",
        size: 60,
        memory: 72,
        minutes: 108,
        told: || tr("The best translations. Slow, with more mistakes on photos"),
    },
];

/// What is known of Ollama.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    Running {
        version: String,
        held: Installed,
    },
    /// It is installed, and does not answer.
    Stopped,
    Absent,
    /// It does not answer, and nobody can tell why from here: it is on
    /// another computer, or rangée runs closed in a Flatpak.
    Silent,
}

fn is_here(address: &str) -> bool {
    let host = address.split("://").last().unwrap_or(address);
    ["localhost", "127.0.0.1", "[::1]"]
        .iter()
        .any(|here| host.starts_with(here))
}

fn is_installed() -> bool {
    // On Windows it is in a folder of the user, which the system knows.
    if cfg!(windows) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        return std::env::split_paths(&path).any(|folder| folder.join("ollama.exe").exists());
    }
    PROGRAMS
        .split(':')
        .any(|folder| Path::new(folder).join("ollama").exists())
}

/// Whether rangée can have the system run the installer.
fn can_install() -> bool {
    cfg!(target_os = "linux") && !sandboxed()
}

pub fn spawn_look(sender: Sender<Message>, address: String) {
    std::thread::spawn(move || {
        let running = ollama::version(&address).and_then(|version| {
            let held = installed(&address)?;
            Ok(Seen::Running { version, held })
        });
        let seen = running.unwrap_or_else(|_| match is_here(&address) && !sandboxed() {
            false => Seen::Silent,
            true if is_installed() => Seen::Stopped,
            true => Seen::Absent,
        });
        post(&sender, Message::OllamaSeen { address, seen });
    });
}

/// Installs Ollama, as a task. The system asks for the password.
pub fn spawn_install(sender: Sender<Message>, task: u64, address: String) {
    std::thread::spawn(move || {
        let (mut doing, mut fraction) = (String::new(), 0.0);
        let mut on_said = |said: Said| {
            match said {
                Said::Doing(text) => doing = text,
                Said::Downloaded(part) => fraction = part,
            }
            let text = doing.clone();
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction,
                    text,
                },
            );
        };
        let mut shell = Command::new("pkexec");
        shell.args(["env", &format!("PATH={PROGRAMS}"), "sh", "-s"]);
        let done = ollama::installer(IDENTITY)
            .and_then(|script| ollama::install(shell, &script, &mut on_said));
        finish(
            &sender,
            task,
            &address,
            done,
            tr("Ollama is installed."),
            tr("Ollama was not installed:"),
        );
    });
}

/// Starts Ollama, as a task. The system asks for the password.
pub fn spawn_start(sender: Sender<Message>, task: u64, address: String) {
    std::thread::spawn(move || {
        let run = Command::new("systemctl").args(["start", "ollama"]).output();
        let done = match run {
            Ok(ended) if ended.status.success() => Ok(()),
            Ok(ended) => Err(String::from_utf8_lossy(&ended.stderr).trim().to_string()),
            Err(error) => Err(error.to_string()),
        };
        finish(
            &sender,
            task,
            &address,
            done,
            tr("Ollama is started."),
            tr("Ollama was not started:"),
        );
    });
}

fn finish<E: std::fmt::Display>(
    sender: &Sender<Message>,
    task: u64,
    address: &str,
    done: Result<(), E>,
    well: String,
    badly: String,
) {
    if done.is_ok() {
        // It answers a moment after it is started.
        let begun = Instant::now();
        while ollama::version(address).is_err() && begun.elapsed() < STARTING {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    let (summary, failed) = match done {
        Ok(()) => (well, false),
        Err(error) => (format!("{badly} {error}"), true),
    };
    post(sender, Message::OllamaReadied);
    crate::tasks::finish(sender, task, summary, failed);
}

/// Has Ollama download a model, as a task.
pub fn spawn_pull(
    sender: Sender<Message>,
    task: u64,
    address: String,
    model: String,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut on_progress = |came: ollama::Came| {
            let (bytes, of) = (glib::format_size(came.bytes), glib::format_size(came.of));
            let progress = Message::Progress {
                task,
                fraction: (came.bytes as f64 / came.of.max(1) as f64).min(1.0),
                text: format!("{bytes} / {of}"),
            };
            post(&sender, progress);
        };
        let got = ollama::pull(&address, &model, &cancel, &mut on_progress);
        let whole = matches!(got, Ok(true));
        let (summary, failed) = match got {
            Ok(true) => (tr("{} is there.").replacen("{}", &model, 1), false),
            Ok(false) => (
                tr("Download stopped. The next one goes on from there."),
                false,
            ),
            Err(error) => {
                let told = tr("{} did not come:").replacen("{}", &model, 1);
                (format!("{told} {error}"), true)
            }
        };
        post(&sender, Message::ModelDownloaded { model, whole });
        crate::tasks::finish(&sender, task, summary, failed);
    });
}

struct Row {
    button: gtk::Button,
    in_use: gtk::Label,
}

pub struct OllamaSteps {
    /// What the step of Ollama holds under its text.
    pub ollama: gtk::Box,
    state: gtk::Label,
    install: gtk::Button,
    /// What its button does.
    installing: gtk::Label,
    start: gtk::Button,
    /// The command to type, where rangée cannot install.
    by_hand: gtk::Box,
    /// The same for the step of the models.
    pub models: gtk::Box,
    note: gtk::Label,
    rows: Vec<Row>,
    seen: RefCell<Option<Seen>>,
    /// It is being installed or started.
    readying: Cell<bool>,
    downloading: RefCell<HashSet<String>>,
}

fn button(icon: &str, words: &str, why: &str) -> gtk::Button {
    let button = gtk::Button::new();
    dress_in_full(&button, icon, words);
    button.set_tooltip_text(Some(why));
    button
}

fn posting(button: &gtk::Button, sender: &Sender<Message>, message: fn() -> Message) {
    let sender = sender.clone();
    button.connect_clicked(move |_| post(&sender, message()));
}

fn gigabytes(tenths: u64) -> String {
    glib::format_size(tenths * 100_000_000).to_string()
}

impl OllamaSteps {
    pub fn new(sender: &Sender<Message>) -> OllamaSteps {
        let state = left_label("", Some("heading"));
        let install = button(
            "folder-download-symbolic",
            &tr("Install Ollama"),
            &tr("If you want titles, captions and keywords written for you"),
        );
        posting(&install, sender, || Message::InstallOllama);
        let installing = left_label(
            &tr(
                "Ollama is a download of about 2 GB. The button downloads its official installer and runs it: your system asks for your password. If your computer has an NVIDIA graphics card without its driver, the installer adds the driver too.",
            ),
            None,
        );
        let start = button(
            "media-playback-start-symbolic",
            &tr("Start Ollama"),
            &tr("It is on your computer, but it does not run: rangée cannot ask it anything"),
        );
        posting(&start, sender, || Message::StartOllama);
        let again = button(
            "view-refresh-symbolic",
            &tr("Look again"),
            &tr("If you have just installed or started Ollama yourself"),
        );
        posting(&again, sender, || Message::LookAtOllama);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        buttons.append(&install);
        buttons.append(&start);
        buttons.append(&again);

        let command = left_label(ollama::BY_HAND, Some("monospace"));
        command.set_selectable(true);
        let copy = button(
            "edit-copy-symbolic",
            &tr("Copy"),
            &tr("To paste it in a terminal without a mistake"),
        );
        copy.connect_clicked(|copy| copy.clipboard().set_text(ollama::BY_HAND));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.append(&command);
        line.append(&copy);
        let by_hand = gtk::Box::new(gtk::Orientation::Vertical, 6);
        by_hand.append(&left_label(
            &tr("To install Ollama, type this in a terminal:"),
            None,
        ));
        by_hand.append(&line);

        let ollama = gtk::Box::new(gtk::Orientation::Vertical, 12);
        ollama.append(&state);
        ollama.append(&installing);
        ollama.append(&by_hand);
        ollama.append(&buttons);

        let note = left_label("", Some("heading"));
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let rows = MODELS
            .iter()
            .enumerate()
            .map(|(rank, model)| {
                let (line, row) = row_of(model, rank == 0, sender);
                list.append(&line);
                row
            })
            .collect();
        let models = gtk::Box::new(gtk::Orientation::Vertical, 12);
        models.append(&note);
        models.append(&list);
        models.append(&left_label(
            &tr("Measured on a laptop with a small graphics card, of 8 GB. This is only to give an idea: other models of Ollama can be chosen in the settings, under AI."),
            Some("dim-label"),
        ));
        OllamaSteps {
            ollama,
            state,
            install,
            installing,
            start,
            by_hand,
            models,
            note,
            rows,
            seen: RefCell::default(),
            readying: Cell::new(false),
            downloading: RefCell::default(),
        }
    }

    pub fn set_readying(&self, readying: bool) {
        self.readying.set(readying);
    }

    /// Remembers that a model is downloading, or no longer. False when it
    /// already was.
    pub fn set_downloading(&self, model: &str, downloading: bool) -> bool {
        let mut all = self.downloading.borrow_mut();
        match downloading {
            true => all.insert(model.to_string()),
            false => all.remove(model),
        }
    }

    pub fn set_seen(&self, seen: Seen) {
        self.seen.replace(Some(seen));
    }

    /// Whether Ollama was seen with this model, one that sees photos.
    pub fn holds(&self, model: &str) -> bool {
        matches!(&*self.seen.borrow(), Some(Seen::Running { held, .. })
            if held.seeing.iter().any(|name| name == model))
    }

    /// Shows what was last seen; `used` is the model rangée asks.
    pub fn show(&self, used: &str) {
        let seen = self.seen.borrow();
        let here = match &*seen {
            None => tr("Looking for Ollama…"),
            Some(Seen::Running { version, .. }) => {
                let told = tr("Ollama is there, and it runs (version {}). You have nothing to do.");
                told.replacen("{}", version, 1)
            }
            Some(Seen::Stopped) => tr("Ollama is installed, but it does not run."),
            Some(Seen::Absent) => tr("Ollama is not installed."),
            Some(Seen::Silent) => tr("Ollama does not answer."),
        };
        self.state.set_text(&here);
        let ready = !self.readying.get();
        let absent = matches!(*seen, Some(Seen::Absent));
        self.install.set_visible(absent && can_install());
        self.installing.set_visible(absent && can_install());
        self.install.set_sensitive(ready);
        self.start.set_visible(matches!(*seen, Some(Seen::Stopped)));
        self.start.set_sensitive(ready);
        let silent = matches!(*seen, Some(Seen::Silent));
        self.by_hand
            .set_visible(silent || (absent && !can_install()));

        let runs = matches!(*seen, Some(Seen::Running { .. }));
        self.note.set_text(&match runs {
            false => tr("Ollama comes first: see the step before."),
            true if self.holds(used) => tr("rangée uses {}.").replacen("{}", used, 1),
            true => tr("rangée uses none of them yet."),
        });
        for (model, row) in MODELS.iter().zip(&self.rows) {
            let (held, is_used) = (self.holds(model.name), model.name == used);
            let (icon, words, why) = match held {
                true => (
                    "object-select-symbolic",
                    tr("Use this model"),
                    tr("To have it write your titles, captions, keywords and posts from now on"),
                ),
                false => (
                    "folder-download-symbolic",
                    tr("Download"),
                    tr("Ollama keeps it on your computer: it then works without the internet"),
                ),
            };
            dress_in_full(&row.button, icon, &words);
            row.button.set_tooltip_text(Some(&why));
            row.button.set_visible(!(held && is_used));
            let waits = self.downloading.borrow().contains(model.name);
            row.button.set_sensitive(runs && !waits);
            row.in_use.set_visible(held && is_used);
        }
    }
}

fn row_of(model: &'static Model, first: bool, sender: &Sender<Message>) -> (gtk::ListBoxRow, Row) {
    let name = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    name.append(&left_label(model.name, Some("heading")));
    if first {
        name.append(&left_label(&tr("Recommended"), Some("accent")));
    }
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.append(&name);
    words.append(&left_label(&(model.told)(), None));
    let numbers = tr("{} to download, {} on the graphics card, {} min for 100 photos")
        .replacen("{}", &gigabytes(model.size), 1)
        .replacen("{}", &gigabytes(model.memory), 1)
        .replacen("{}", &((model.minutes + 5) / 10).to_string(), 1);
    words.append(&left_label(&numbers, Some("dim-label")));
    let button = gtk::Button::new();
    button.set_valign(gtk::Align::Center);
    let sender = sender.clone();
    button.connect_clicked(move |_| {
        post(&sender, Message::ModelPressed(model.name.to_string()));
    });
    let in_use = left_label(&tr("In use"), Some("accent"));
    in_use.set_wrap(false);
    in_use.set_valign(gtk::Align::Center);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line.set_margin_start(12);
    line.set_margin_end(12);
    line.append(&words);
    line.append(&in_use);
    line.append(&button);
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_child(Some(&line));
    (row, Row { button, in_use })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line of a table of the benchmark, a cell per model, without the
    /// marks of the best ones.
    fn cells(line: &str) -> Vec<String> {
        let told = include_str!("../../docs/benchmark.md");
        let start = format!("| {line} |");
        let found = told.lines().find(|one| one.starts_with(&start));
        let cells = found.unwrap_or_else(|| panic!("no line {line}"));
        let cells = cells[start.len()..].trim_end_matches('|').split('|');
        cells.map(|cell| cell.trim().replace("**", "")).collect()
    }

    #[test]
    fn the_models_are_told_as_the_benchmark_measured_them() {
        let names = cells("Seconds per photo").len();
        assert_eq!(names, MODELS.len());
        let told = include_str!("../../docs/benchmark.md");
        let head = told.lines().find(|line| line.starts_with("| | `")).unwrap();
        let (sizes, memories, minutes) = (
            cells("Size of the download"),
            cells("Most in use on the card"),
            cells("Minutes for 1,000 photos"),
        );
        let in_gb = |tenths: u64| format!("{}.{} GB", tenths / 10, tenths % 10);
        for model in &MODELS {
            let name = format!("`{}`", model.name);
            let at = head.split('|').skip(2).position(|cell| cell.trim() == name);
            let at = at.unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(sizes[at], in_gb(model.size), "{name}");
            assert_eq!(memories[at], in_gb(model.memory), "{name}");
            assert_eq!(minutes[at], model.minutes.to_string(), "{name}");
        }
        assert_eq!(MODELS[0].name, crate::settings::USUAL_DESCRIBE_MODEL);
    }

    #[test]
    fn only_an_address_of_this_computer_is_here() {
        for here in [
            "http://127.0.0.1:11434",
            "http://localhost:11434",
            "http://[::1]:1",
        ] {
            assert!(is_here(here), "{here}");
        }
        assert!(!is_here("http://192.168.1.4:11434"));
        assert!(!is_here("https://ollama.example.org"));
    }
}
