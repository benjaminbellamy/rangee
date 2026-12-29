mod album_order;
mod album_places;
mod albums_away;
mod albums_page;
mod asked_window;
mod away_page;
mod backup_status;
mod bell;
mod best_pictures;
mod bring_window;
mod button_face;
mod commons;
mod compare;
mod copies_setup;
mod cost;
mod darktable;
mod dashboard;
mod empty_window;
mod face_fields;
mod faces_page;
mod film_frames;
mod filter_panel;
mod heading;
mod health;
mod health_window;
mod hold_window;
mod immich_window;
mod kept;
mod keyring;
mod keyword_cloud;
mod keywords;
mod level_icons;
mod local_copies;
mod manual;
mod map;
mod memories;
mod message;
mod mosaic;
mod move_window;
mod moving;
mod navigation;
mod news;
mod online_backup;
mod opening;
mod page_info;
mod pixelfed;
mod place;
mod rating;
mod read_ahead;
mod reminders;
mod remote_folder;
mod reset;
mod restore_window;
mod resume;
mod ruler;
mod safety;
mod scripts;
mod settings;
mod slideshow;
mod tasks;
mod translations;
mod trash_window;
mod window;
mod zoom;

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

const APP_ID: &str = "fr.benjaminbellamy.rangee";

const USAGE: &str = "Usage: rangee [--card FOLDER]... [--library FOLDER]... [--go PLACE]

  --card FOLDER      treat FOLDER (which must contain DCIM) as a memory card
  --library FOLDER   treat FOLDER as a working drive
  --go PLACE         open on a place, written as in the bookmarks file:
                     import, verify, settings, help, \"year 2026\", \"month 2026 8\",
                     \"taken 2026 8\" or \"album 2026 8 Name of the album\"";

fn parse_arguments() -> Result<window::Options, String> {
    let mut options = window::Options::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let value = arguments
            .next()
            .ok_or_else(|| format!("{argument} needs a value"))?;
        let list = match argument.as_str() {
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
    Ok(options)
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

fn main() -> glib::ExitCode {
    set_film_decoder_aside();
    let options = match parse_arguments() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n\n{USAGE}");
            return glib::ExitCode::from(2);
        }
    };
    match settings::Settings::load() {
        Ok(settings) => choose_language(settings.language()),
        Err(error) => {
            eprintln!("{error}");
            return glib::ExitCode::FAILURE;
        }
    }
    if let Err(error) = gio::resources_register_include!("rangee.gresource") {
        eprintln!("{error}");
        return glib::ExitCode::FAILURE;
    }
    rangee_core::folder_db::list_folders_with(remote_folder::files_of);
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        if let Err(error) = window::build(app, options.clone()) {
            eprintln!("{error}");
            app.quit();
        }
    });
    // The arguments are rangée's own, not GTK's.
    app.run_with_args::<&str>(&[])
}
