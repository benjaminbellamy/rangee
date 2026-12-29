//! The scripts of the user: their folder, their list in the settings, the
//! menu that runs them, and what one would change, shown before it is done.

use std::fs;
use std::path::{Path, PathBuf};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::script::{Agreed, Header, Wish};

use crate::message::{Message, post};

/// The tab of the settings that lists them.
pub const TAB: &str = "scripts";
/// The lines of the list of what a script would change: a longer list is
/// not read, and takes long to show.
const MOST_SHOWN: usize = 300;

/// What a new script says of what can be written in it.
const HELP: &str = r#"
-- This is run once for each selected photo, which is called "image".
-- The names are those of darktable wherever darktable has the same thing,
-- but a script made for darktable does not run here as it is.
-- Two hyphens begin a note, that does nothing: take them away to try a line.
--
-- What can be read and written:
--   image.rating = 4            your hearts, from 0 to 5
--   image.green = true          the label: red, yellow, green, blue, purple
--   image.title = "On stage"
--   image.description = "The band plays its last song"
--
-- What can be read:
--   image.filename              image.exif_datetime_taken
--   image.exif_model            image.exif_lens
--   image.latitude              image.longitude
--
-- Keywords:
--   image:attach_tag("concert")
--   image:detach_tag("concert")
--   for _, tag in ipairs(image:get_tags()) do print(tag) end
--
-- What darktable has not:
--   image.album                 image.people
--   image.country               image.city
--   if image:has_tag("concert") then image.rating = 3 end
--   image:move_to("Best photos")
--   image:mark()                marks it for the trash
--   image:unmark()              image.marked tells whether it is
--
-- To write in the Log:
--   print(image.filename)

"#;

pub fn folder() -> PathBuf {
    glib::user_config_dir().join("rangee").join("scripts")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    /// The name of its file, by which it is known.
    pub file: String,
    pub header: Header,
}

/// Those that come with rangée: their file, name, what they do, and text.
fn examples() -> [(&'static str, String, String, &'static str); 3] {
    [
        (
            "title-from-album.lua",
            tr("Title from the album"),
            tr("Gives the name of their album to the photos without a title"),
            "if image.title == \"\" and image.album then\n    image.title = image.album\nend\n",
        ),
        (
            "green-label.lua",
            tr("Green label for the best"),
            tr("Gives the green label to the photos you gave five hearts"),
            "if image.rating == 5 then\n    image.green = true\nend\n",
        ),
        (
            "best-photos.lua",
            tr("Best photos apart"),
            tr("Moves the photos you gave five hearts to the album “Best photos”"),
            "if image.rating == 5 then\n    image:move_to(\"Best photos\")\nend\n",
        ),
    ]
}

fn headed(name: &str, about: &str, text: &str) -> String {
    format!("-- name: {name}\n-- about: {about}\n{text}")
}

fn told(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

/// The scripts of `folder`, by name. The first time, the examples are put
/// there; one the user deletes stays deleted.
pub fn list(folder: &Path) -> Result<Vec<Script>, String> {
    if !folder.exists() {
        fs::create_dir_all(folder).map_err(|error| told(folder, error))?;
        for (file, name, about, text) in examples() {
            let path = folder.join(file);
            let text = headed(&name, &about, &format!("\n{text}"));
            fs::write(&path, text).map_err(|error| told(&path, error))?;
        }
    }
    let mut scripts = Vec::new();
    for entry in fs::read_dir(folder).map_err(|error| told(folder, error))? {
        let path = entry.map_err(|error| told(folder, error))?.path();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if file.starts_with('.') || !file.ends_with(".lua") || !path.is_file() {
            continue;
        }
        // One that is no text is listed all the same: running it tells why.
        let bytes = fs::read(&path).map_err(|error| told(&path, error))?;
        scripts.push(Script {
            header: Header::of(&String::from_utf8_lossy(&bytes), &file),
            file: file.into_owned(),
        });
    }
    scripts.sort_by_key(|script| (script.header.name.to_lowercase(), script.file.clone()));
    Ok(scripts)
}

/// Makes a script that does nothing yet, and gives its file.
pub fn make(folder: &Path) -> Result<PathBuf, String> {
    let path = (1..)
        .map(|nth| match nth {
            1 => folder.join("script.lua"),
            nth => folder.join(format!("script-{nth}.lua")),
        })
        .find(|path| !path.exists())
        .expect("one of them is free");
    let text = headed(&tr("New script"), &tr("Say here what it does"), HELP);
    fs::write(&path, text).map_err(|error| told(&path, error))?;
    Ok(path)
}

/// Fills the menu of the photos with the scripts that are on.
pub fn fill_menu(menu: &gio::Menu, scripts: &[Script], on: &[String]) {
    menu.remove_all();
    let runs = gio::Menu::new();
    for script in scripts.iter().filter(|script| on.contains(&script.file)) {
        let item = gio::MenuItem::new(Some(&script.header.name.replace('_', "__")), None);
        item.set_action_and_target_value(Some("photo.script"), Some(&script.file.to_variant()));
        runs.append_item(&item);
    }
    menu.append_section(None, &runs);
    let setting_up = gio::Menu::new();
    setting_up.append(Some(&tr("Choose the scripts…")), Some("photo.set-scripts"));
    menu.append_section(None, &setting_up);
}

/// The list of the settings.
pub struct Panel {
    pub list: gtk::ListBox,
    sender: Sender<Message>,
}

impl Panel {
    pub fn new(sender: &Sender<Message>) -> Panel {
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let panel = Panel {
            list,
            sender: sender.clone(),
        };
        // It is only filled again once some are found.
        panel.fill(&[], &[]);
        panel
    }

    pub fn fill(&self, scripts: &[Script], on: &[String]) {
        self.list.remove_all();
        if scripts.is_empty() {
            let row = adw::ActionRow::new();
            row.set_title(&tr("There is no script yet"));
            self.list.append(&row);
        }
        for script in scripts {
            let row = adw::ActionRow::new();
            row.set_use_markup(false);
            row.set_title(&script.header.name);
            row.set_subtitle(&script.header.about);
            let edit = gtk::Button::new();
            crate::button_face::dress(&edit, "document-edit-symbolic", &tr("Edit"));
            edit.set_tooltip_text(Some(&tr("Open this script in your text editor")));
            edit.set_valign(gtk::Align::Center);
            let (to, file) = (self.sender.clone(), script.file.clone());
            edit.connect_clicked(move |_| post(&to, Message::EditScript(file.clone())));
            row.add_suffix(&edit);
            let switch = gtk::Switch::new();
            switch.set_valign(gtk::Align::Center);
            switch.set_active(on.contains(&script.file));
            switch.set_tooltip_text(Some(&tr(
                "Show this script in the right-click menu of the photos",
            )));
            let (to, file) = (self.sender.clone(), script.file.clone());
            switch.connect_active_notify(move |switch| {
                post(
                    &to,
                    Message::ScriptSwitched {
                        file: file.clone(),
                        on: switch.is_active(),
                    },
                );
            });
            row.add_suffix(&switch);
            self.list.append(&row);
        }
    }
}

/// What a script would do to one photo, in words.
fn in_words(agreed: &Agreed) -> String {
    let Wish {
        change,
        album,
        marked,
    } = &agreed.wish;
    let mut words = Vec::new();
    if let Some(stars) = change.stars {
        let was = agreed.was.said.stars;
        words.push(format!("{}: {was} → {stars}", tr("Hearts")));
    }
    if let Some(label) = change.label {
        let label = label.map_or_else(|| tr("none"), crate::window::label_name);
        words.push(format!("{}: {label}", tr("Label")));
    }
    for (name, text) in [
        (tr("Title"), &change.title),
        (tr("Caption"), &change.caption),
    ] {
        if let Some(text) = text {
            let text = match text.is_empty() {
                true => tr("none"),
                false => format!("“{text}”"),
            };
            words.push(format!("{name}: {text}"));
        }
    }
    for (name, keywords) in [
        (tr("Keywords added"), &change.add_keywords),
        (tr("Keywords removed"), &change.remove_keywords),
    ] {
        if !keywords.is_empty() {
            words.push(format!("{name}: {}", keywords.join(", ")));
        }
    }
    if let Some(album) = album {
        words.push(tr("Moved to the album “{}”").replace("{}", album));
    }
    match marked {
        Some(true) => words.push(tr("Marked for the trash")),
        Some(false) => words.push(tr("No longer marked for the trash")),
        None => {}
    }
    words.join("\n")
}

/// Shows what the script called `name` would change, among `of` photos, and
/// has it done if the user agrees.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    name: &str,
    of: usize,
    changes: &[Agreed],
    agreed: impl Fn() + 'static,
) {
    let heading = ngettext(
        "“{name}” would change {} photo of {of}",
        "“{name}” would change {} photos of {of}",
        changes.len() as u32,
    )
    .replace("{}", &changes.len().to_string())
    .replace("{of}", &of.to_string())
    .replace("{name}", name);
    let dialog = adw::AlertDialog::new(
        Some(&heading),
        Some(&tr("Nothing is written yet. You can undo it afterwards.")),
    );
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for change in changes.iter().take(MOST_SHOWN) {
        let row = adw::ActionRow::new();
        row.set_use_markup(false);
        row.set_title(&change.stem);
        row.set_subtitle(&in_words(change));
        list.append(&row);
    }
    if changes.len() > MOST_SHOWN {
        let row = adw::ActionRow::new();
        let more = changes.len() - MOST_SHOWN;
        let words = ngettext("And {} more photo", "And {} more photos", more as u32);
        row.set_title(&words.replace("{}", &more.to_string()));
        list.append(&row);
    }
    // Room for the scrollbar, that is never over the words.
    list.set_margin_end(14);
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(380)
        .child(&list)
        .build();
    dialog.set_extra_child(Some(&scroller));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("change", &tr("Change the photos"));
    dialog.set_close_response("cancel");
    dialog.connect_response(Some("change"), move |_, _| agreed());
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::albums::Change;
    use rangee_core::script::{Photo, run};
    use rangee_core::xmp::{Annotations, Label};

    #[test]
    fn the_examples_come_once_and_work() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("scripts");
        let names = |scripts: &[Script]| -> Vec<String> {
            scripts.iter().map(|one| one.header.name.clone()).collect()
        };
        let scripts = list(&folder).unwrap();
        assert_eq!(
            names(&scripts),
            [
                "Best photos apart",
                "Green label for the best",
                "Title from the album"
            ]
        );
        let photo = Photo {
            album: Some("Tour".to_string()),
            said: Annotations {
                stars: 5,
                ..Annotations::default()
            },
            ..Photo::default()
        };
        for script in &scripts {
            let text = fs::read_to_string(folder.join(&script.file)).unwrap();
            let photos = std::slice::from_ref(&photo);
            let ran = run(
                &text,
                &script.file,
                photos,
                &Default::default(),
                &mut |_| {},
            );
            assert!(
                !ran.unwrap().unwrap().wishes[0].is_empty(),
                "{}",
                script.file
            );
            assert!(!script.header.about.is_empty());
        }
        // One that was deleted does not come back.
        fs::remove_file(folder.join("best-photos.lua")).unwrap();
        assert_eq!(list(&folder).unwrap().len(), 2);
    }

    #[test]
    fn a_new_script_does_nothing_and_takes_the_place_of_none() {
        let dir = tempfile::tempdir().unwrap();
        let first = make(dir.path()).unwrap();
        let second = make(dir.path()).unwrap();
        assert_ne!(first, second);
        let text = fs::read_to_string(&first).unwrap();
        let ran = run(
            &text,
            "a.lua",
            &[Photo::default()],
            &Default::default(),
            &mut |_| {},
        );
        assert!(ran.unwrap().unwrap().wishes[0].is_empty());
        assert_eq!(list(dir.path()).unwrap().len(), 2);
    }

    #[test]
    fn what_would_change_is_told_one_thing_a_line() {
        let agreed = Agreed {
            folder: "2026/08/Tour".to_string(),
            stem: "DSCF0001".to_string(),
            was: Photo::default(),
            wish: Wish {
                change: Change {
                    stars: Some(5),
                    label: Some(Some(Label::Green)),
                    title: Some(String::new()),
                    add_keywords: vec!["concert".to_string(), "music".to_string()],
                    ..Change::default()
                },
                album: Some("Best".to_string()),
                marked: Some(true),
            },
        };
        assert_eq!(
            in_words(&agreed),
            "Hearts: 0 → 5\nLabel: Green\nTitle: none\nKeywords added: concert, music\n\
             Moved to the album “Best”\nMarked for the trash"
        );
    }
}
