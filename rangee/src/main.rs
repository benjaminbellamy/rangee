// A program of the terminal would have one opened behind its window.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod about;
mod accent;
mod account_window;
mod accounts;
mod accounts_file;
mod accounts_file_window;
mod address;
mod album_order;
mod album_places;
mod albums_away;
mod albums_page;
mod asked_window;
mod away_page;
mod backup_browser;
mod backup_status;
mod backup_window;
mod bell;
mod best_pictures;
mod bring_window;
mod button_face;
mod command_line;
mod commons;
mod compare;
mod copies_setup;
mod copy_window;
mod cost;
mod costs_window;
mod darktable;
mod dashboard;
mod detailed_map;
mod edit_window;
mod empty_window;
mod face_fields;
mod faces_page;
mod film_frames;
mod filter_panel;
mod found_elsewhere;
mod getting_started;
mod heading;
mod health;
mod health_window;
mod hold_window;
mod immich_window;
mod kept;
mod keyring;
mod keyword_cloud;
mod keywords;
mod known_drives;
mod level_icons;
mod link_window;
mod local_copies;
mod manual;
mod map;
mod map_field;
mod memories;
mod merge_window;
mod message;
mod mosaic;
mod mosaic_window;
mod move_window;
mod moving;
mod music;
mod music_window;
mod navigation;
mod news;
mod ollama_steps;
mod online_backup;
mod opening;
mod page_info;
mod photo_text;
mod pixelfed;
mod place;
mod proposals;
mod rating;
mod read_ahead;
mod reminders;
mod remote_folder;
mod reset;
mod restore_window;
mod resume;
mod rights;
mod ruler;
mod safety;
mod script_editor;
mod script_help;
mod script_tree;
mod scripts;
mod setting_pages;
mod settings;
mod shared_albums;
mod shared_page;
mod shared_places;
mod slideshow;
mod takeaway;
mod tasks;
mod translations;
mod trash_window;
mod window;
mod world_map;
mod zoom;

use std::path::PathBuf;

use adw::prelude::*;
use gettextrs::gettext as tr;
use gtk::{gio, glib};

const APP_ID: &str = "fr.benjaminbellamy.rangee";

const USAGE: &str = "Usage: rangee [--card FOLDER]... [--library FOLDER]... [--go PLACE]
       rangee --run NAME --on SEARCH [--library FOLDER]
       rangee --mcp

  --card FOLDER      treat FOLDER (which must contain DCIM) as a memory card
  --library FOLDER   treat FOLDER as the library your imports go to
  --go PLACE         open on a place, written as in the bookmarks file:
                     import, verify, settings, help, \"year 2026\", \"month 2026 8\",
                     \"taken 2026 8\" or \"album 2026 8 Name of the album\"
  --run NAME         run a script, without a window: what it would change is
                     listed, then done if you agree
  --on SEARCH        the photos to run it on, written as in the location field,
                     such as \"place:Paris hearts:4+\"
  --mcp              answer an AI assistant, which starts rangée this way by
                     itself, if you let it in the settings";

/// What the command line asks for.
enum Asked {
    Window(window::Options),
    Run(command_line::Run),
    Assistant,
}

fn parse_arguments(arguments: impl Iterator<Item = String>) -> Result<Asked, String> {
    let mut options = window::Options::default();
    let (mut script, mut on) = (None, None);
    let mut arguments = arguments.peekable();
    if arguments.next_if(|first| first == "--mcp").is_some() {
        return match arguments.next() {
            None => Ok(Asked::Assistant),
            Some(_) => Err("--mcp goes alone".to_string()),
        };
    }
    while let Some(argument) = arguments.next() {
        let value = arguments
            .next()
            .ok_or_else(|| format!("{argument} needs a value"))?;
        let list = match argument.as_str() {
            "--run" => {
                script = Some(value);
                continue;
            }
            "--on" => {
                on = Some(value);
                continue;
            }
            "--card" => &mut options.extra.cards,
            "--library" => &mut options.extra.libraries,
            "--go" => {
                let place = place::Place::from_line(&value)
                    .ok_or_else(|| format!("{value:?} is not a place"))?;
                options.start = Some(place);
                continue;
            }
            other => return Err(format!("unknown argument {other:?}")),
        };
        let folder = PathBuf::from(&value)
            .canonicalize()
            .map_err(|error| format!("{value}: {error}"))?;
        list.push(folder);
    }
    match (script, on) {
        (None, None) => Ok(Asked::Window(options)),
        (Some(script), Some(on)) => {
            let mut libraries = options.extra.libraries.into_iter();
            let library = libraries.next();
            match libraries.next().is_some()
                || !options.extra.cards.is_empty()
                || options.start.is_some()
            {
                true => Err("--run only goes with --on and one --library".to_string()),
                false => Ok(Asked::Run(command_line::Run {
                    script,
                    on,
                    library,
                })),
            }
        }
        _ => Err("--run and --on go together".to_string()),
    }
}

/// Says that a script runs in a terminal: rangée is not to be opened yet.
fn say_a_script_runs(app: &adw::Application) {
    let page = adw::StatusPage::new();
    page.set_icon_name(Some("utilities-terminal-symbolic"));
    page.set_title(&tr("A script runs in a terminal"));
    page.set_description(Some(&tr("Open rangée again once it has ended.")));
    let inside = adw::ToolbarView::new();
    inside.add_top_bar(&adw::HeaderBar::new());
    inside.set_content(Some(&page));
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("rangée")
        .default_width(460)
        .default_height(360)
        .content(&inside)
        .build();
    window.present();
}

/// Makes the interface use `language`, or the system's when it is "auto".
fn choose_language(language: &str) {
    if language != settings::LANGUAGES[0] {
        // SAFETY: no other thread exists yet to read the environment.
        unsafe { std::env::set_var("LANGUAGE", language) };
    }
    // GTK sets the locale from the environment when the application starts.
    // Without a catalogue for the language, the English source text shows.
    let folder = glib::user_cache_dir().join("rangee").join("locale");
    let bound = translations::write(&folder)
        .and_then(|()| gettextrs::bindtextdomain(translations::DOMAIN, folder).map(|_| ()))
        .and_then(|()| {
            gettextrs::bind_textdomain_codeset(translations::DOMAIN, "UTF-8").map(|_| ())
        })
        .and_then(|()| gettextrs::textdomain(translations::DOMAIN).map(|_| ()));
    if let Err(error) = bound {
        eprintln!("translations are not available: {error}");
    }
}

/// Keeps GStreamer from decoding HEVC films with the NVIDIA decoder, which
/// gives GTK's player no frame: films from phones then had no small picture.
/// The other decoders do the work. A rank already set by the user is kept.
fn set_film_decoder_aside() {
    const RANK: &str = "GST_PLUGIN_FEATURE_RANK";
    if std::env::var_os(RANK).is_none() {
        // SAFETY: no other thread exists yet to read the environment.
        unsafe { std::env::set_var(RANK, "nvh265dec:NONE") };
    }
}

/// Lets rangée write in the terminal it was started from, if any: Windows
/// gives none to a program with a window. What was given by whoever started
/// it, as an assistant does, is kept.
#[cfg(windows)]
fn join_terminal() {
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    // SAFETY: neither takes anything to read nor to write. Started from
    // elsewhere than a terminal, there is none to join.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn main() -> glib::ExitCode {
    #[cfg(windows)]
    join_terminal();
    set_film_decoder_aside();
    let asked = match parse_arguments(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(error) => {
            eprintln!("{error}\n\n{USAGE}");
            return glib::ExitCode::from(2);
        }
    };
    let settings = match settings::Settings::load() {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("{error}");
            return glib::ExitCode::FAILURE;
        }
    };
    choose_language(settings.language());
    if let Err(error) = gio::resources_register_include!("rangee.gresource") {
        eprintln!("{error}");
        return glib::ExitCode::FAILURE;
    }
    rangee_core::folder_db::list_folders_with(remote_folder::files_of);
    let options = match asked {
        Asked::Window(options) => options,
        Asked::Assistant => {
            return match command_line::answer_assistant() {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        Asked::Run(asked) => {
            return match command_line::run(&asked, &settings) {
                Ok(true) => glib::ExitCode::SUCCESS,
                Ok(false) => glib::ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("{error}");
                    glib::ExitCode::FAILURE
                }
            };
        }
    };
    let app = adw::Application::builder().application_id(APP_ID).build();
    // Held until rangée ends.
    let alone = std::cell::OnceCell::new();
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match command_line::alone() {
            Ok(Some(file)) => {
                alone.set(file).expect("it is only taken once");
            }
            Ok(None) => return say_a_script_runs(app),
            Err(error) => {
                eprintln!("{error}");
                return app.quit();
            }
        }
        if let Err(error) =
            tasks::delete_copies_left().and_then(|()| proposals::Desk::new().clear())
        {
            eprintln!("{error}");
        }
        if let Err(error) = window::build(app, options.clone()) {
            eprintln!("{error}");
            app.quit();
        }
    });
    // The arguments are rangée's own, not GTK's.
    app.run_with_args::<&str>(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Asked, String> {
        parse_arguments(words.iter().map(|word| word.to_string()))
    }

    #[test]
    fn a_script_to_run_needs_its_photos_and_nothing_of_the_window() {
        let Ok(Asked::Run(run)) = parsed(&["--run", "Best", "--on", "stars:5"]) else {
            panic!("a script was asked for");
        };
        assert_eq!((run.script.as_str(), run.on.as_str()), ("Best", "stars:5"));
        assert_eq!(run.library, None);
        assert!(matches!(parsed(&[]), Ok(Asked::Window(_))));
        assert!(matches!(parsed(&["--mcp"]), Ok(Asked::Assistant)));
        for wrong in [
            &["--run", "Best"][..],
            &["--on", "stars:5"],
            &["--run", "Best", "--on", "stars:5", "--go", "import"],
            &["--run"],
            &["--mcp", "--go", "import"],
            &["--go", "import", "--mcp"],
        ] {
            assert!(parsed(wrong).is_err(), "{wrong:?}");
        }
    }
}
