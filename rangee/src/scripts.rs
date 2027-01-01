//! The scripts of the user: their folder, their list in the settings, the
//! menu that runs them, and what one would change, shown before it is done.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::script::{Agreed, Header, Wish};

use crate::message::{Message, post};
use crate::settings::{Scripts, Settings};
use crate::tasks::Proposal;
use crate::window::tell_why;

/// The tab of the settings that lists them.
pub const TAB: &str = "scripts";
/// The lines of the list of what a script would change: a longer list is
/// not read, and takes long to show.
const MOST_SHOWN: usize = 300;

/// The keys that may run a script: those that do nothing else, neither here,
/// where F1 to F5 are the colour labels, nor in GTK, where F6 and F8 move
/// between the panels.
pub const KEYS: [&str; 9] = [
    "F7",
    "F9",
    "F12",
    "<Shift>F7",
    "<Shift>F9",
    "<Shift>F12",
    "<Control>F7",
    "<Control>F9",
    "<Control>F12",
];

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
--
-- To run another program, once you allowed it in the settings of rangée:
--   image:run("cp", image.copy, "/home/me/website/" .. image.filename)
-- "image.copy" is a copy of the photo, deleted when the program ends.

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

/// What the user chose for the scripts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    on: Vec<String>,
    after_import: Vec<String>,
    programs: Vec<String>,
    /// Each with the file of its script.
    keys: Vec<(String, String)>,
}

impl Chosen {
    pub fn read(settings: &Settings) -> Chosen {
        Chosen {
            on: settings.scripts(Scripts::On),
            after_import: settings.scripts(Scripts::AfterImport),
            programs: settings.scripts(Scripts::Programs),
            keys: settings.script_keys(),
        }
    }

    fn is_on(&self, file: &str) -> bool {
        self.on.iter().any(|known| known == file)
    }

    pub fn may_run_programs(&self, file: &str) -> bool {
        self.programs.iter().any(|known| known == file)
    }

    fn key(&self, file: &str) -> Option<&str> {
        let mut keys = self.keys.iter();
        keys.find(|(_, of)| of == file).map(|(key, _)| key.as_str())
    }

    /// The scripts in use to run after an import, in the order of the list.
    pub fn after_import(&self, scripts: &[Script]) -> Vec<String> {
        let files = scripts.iter().map(|script| &script.file);
        files
            .filter(|file| self.is_on(file) && self.after_import.contains(file))
            .cloned()
            .collect()
    }

    /// The keys to listen to, each with the script in use it runs.
    pub fn keys(&self, scripts: &[Script]) -> Vec<(String, String)> {
        let there = |file: &str| scripts.iter().any(|script| script.file == file);
        let keys = self.keys.iter();
        keys.filter(|(key, file)| KEYS.contains(&key.as_str()) && self.is_on(file) && there(file))
            .cloned()
            .collect()
    }
}

/// A key as it is written on a keyboard, such as "Shift+F7".
fn key_name(key: &str) -> String {
    match gtk::accelerator_parse(key) {
        Some((key, held)) => gtk::accelerator_get_label(key, held).to_string(),
        None => key.to_string(),
    }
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

pub fn told(path: &Path, error: std::io::Error) -> String {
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
pub fn fill_menu(menu: &gio::Menu, scripts: &[Script], chosen: &Chosen) {
    menu.remove_all();
    let runs = gio::Menu::new();
    for script in scripts.iter().filter(|script| chosen.is_on(&script.file)) {
        let item = gio::MenuItem::new(Some(&script.header.name.replace('_', "__")), None);
        item.set_action_and_target_value(Some("photo.script"), Some(&script.file.to_variant()));
        // Shown at the right of the name.
        let key = chosen.key(&script.file).map(ToVariant::to_variant);
        item.set_attribute_value("accel", key.as_ref());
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
    /// The files of the scripts whose choices are unfolded.
    unfolded: Rc<RefCell<HashSet<String>>>,
}

impl Panel {
    pub fn new(sender: &Sender<Message>) -> Panel {
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let panel = Panel {
            list,
            sender: sender.clone(),
            unfolded: Rc::default(),
        };
        // It is only filled again once some are found.
        panel.fill(&[], &Chosen::default());
        panel
    }

    /// A switch that says `that` of the script of this file.
    fn switch(&self, that: Scripts, file: &str, on: bool, about: &str) -> gtk::Switch {
        let switch = gtk::Switch::new();
        switch.set_valign(gtk::Align::Center);
        switch.set_active(on);
        switch.set_tooltip_text(Some(about));
        let (to, file) = (self.sender.clone(), file.to_string());
        switch.connect_active_notify(move |switch| {
            post(
                &to,
                Message::ScriptSwitched {
                    that,
                    file: file.clone(),
                    on: switch.is_active(),
                },
            );
        });
        switch
    }

    /// The list of keys, on the one of the script of this file.
    fn keys(&self, chosen: &Chosen, file: &str) -> gtk::DropDown {
        let mut names = vec![tr("None")];
        names.extend(KEYS.iter().map(|key| key_name(key)));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let keys = gtk::DropDown::from_strings(&names);
        keys.set_valign(gtk::Align::Center);
        keys.set_tooltip_text(Some(&tr(
            "For a script you use often: quicker than the menu. A key belongs to one script only: another one that has it loses it",
        )));
        let mine = chosen.key(file);
        let at = KEYS.iter().position(|key| Some(*key) == mine);
        keys.set_selected(at.map_or(0, |at| at as u32 + 1));
        let (to, file) = (self.sender.clone(), file.to_string());
        keys.connect_selected_notify(move |keys| {
            let at = (keys.selected() as usize).checked_sub(1);
            let key = at.and_then(|at| KEYS.get(at)).map(|key| key.to_string());
            let file = file.clone();
            post(&to, Message::ScriptKeyChosen { file, key });
        });
        keys
    }

    pub fn fill(&self, scripts: &[Script], chosen: &Chosen) {
        self.list.remove_all();
        if scripts.is_empty() {
            let row = adw::ActionRow::new();
            row.set_title(&tr("There is no script yet"));
            self.list.append(&row);
        }
        for script in scripts {
            let row = adw::ExpanderRow::new();
            row.set_use_markup(false);
            row.set_title(&script.header.name);
            row.set_subtitle(&script.header.about);
            let edit = gtk::Button::new();
            crate::button_face::dress(&edit, "document-edit-symbolic", &tr("Edit"));
            edit.set_tooltip_text(Some(&tr(
                "Write this script, and try it on the selected photos",
            )));
            edit.set_valign(gtk::Align::Center);
            let (to, file) = (self.sender.clone(), script.file.clone());
            edit.connect_clicked(move |_| post(&to, Message::EditScript(file.clone())));
            row.add_suffix(&edit);
            let file = &script.file;
            let used = self.switch(
                Scripts::On,
                file,
                chosen.is_on(file),
                &tr("On for the scripts you use: only those are in the right-click menu of the photos"),
            );
            row.add_suffix(&used);
            let after_import = self.switch(
                Scripts::AfterImport,
                file,
                chosen.after_import.contains(file),
                &tr("For work you would do after each import anyway, such as adding a keyword"),
            );
            let programs = self.switch(
                Scripts::Programs,
                file,
                chosen.may_run_programs(file),
                &tr("For a script that hands your photos to another program. Only switch it on for a script you trust"),
            );
            for (name, about, control) in [
                (
                    tr("After each import"),
                    tr(
                        "On the photos that were just imported. You are shown first what would change.",
                    ),
                    after_import.upcast::<gtk::Widget>(),
                ),
                (
                    tr("Key"),
                    tr("Runs it on the selected photos"),
                    self.keys(chosen, file).upcast(),
                ),
                (
                    tr("Let it run other programs"),
                    tr(
                        "Each program gets a copy of the photo, never the photo itself. rangée cannot prevent, nor undo, what a program does elsewhere on your computer.",
                    ),
                    programs.upcast(),
                ),
            ] {
                let line = adw::ActionRow::new();
                line.set_title(&name);
                line.set_subtitle(&about);
                tell_why(&line, &control);
                line.add_suffix(&control);
                // None of it counts for a script that is not in use.
                used.bind_property("active", &line, "sensitive")
                    .sync_create()
                    .build();
                row.add_row(&line);
            }
            row.set_expanded(self.unfolded.borrow().contains(file));
            let (unfolded, file) = (self.unfolded.clone(), file.clone());
            row.connect_expanded_notify(move |row| {
                let mut unfolded = unfolded.borrow_mut();
                match row.is_expanded() {
                    true => unfolded.insert(file.clone()),
                    false => unfolded.remove(&file),
                };
            });
            self.list.append(&row);
        }
    }
}

/// What a script would do to one photo, in words.
pub fn in_words(agreed: &Agreed) -> String {
    let Wish {
        programs,
        change,
        album,
        marked,
    } = &agreed.wish;
    let mut words = Vec::new();
    for program in programs {
        // Where the copy is says nothing to the user.
        let copy = agreed.was.copy.as_deref().unwrap_or_default();
        let program = program.join(" ").replace(copy, &agreed.was.filename);
        words.push(format!("{}: {program}", tr("Program run")));
    }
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

/// What a script would do as a whole, and whether it can be undone.
pub fn asked_words(proposal: &Proposal) -> [String; 2] {
    let photos = proposal.changes.len();
    let (heading, about) = match proposal.runs_programs() {
        false if proposal.asked_by.is_some() => (
            ngettext(
                "Your AI assistant would change {} photo",
                "Your AI assistant would change {} photos",
                photos as u32,
            ),
            tr("Nothing is written yet. You can undo it afterwards."),
        ),
        false => (
            ngettext(
                "“{name}” would change {} photo of {of}",
                "“{name}” would change {} photos of {of}",
                photos as u32,
            ),
            tr("Nothing is written yet. You can undo it afterwards."),
        ),
        true => (
            ngettext(
                "“{name}” would act on {} photo of {of}",
                "“{name}” would act on {} photos of {of}",
                photos as u32,
            ),
            tr(
                "Nothing is done yet. You can undo what changes in rangée afterwards, but not what the other programs do.",
            ),
        ),
    };
    let heading = heading
        .replace("{}", &photos.to_string())
        .replace("{of}", &proposal.of.to_string())
        .replace("{name}", &proposal.name);
    [heading, about]
}

/// What would change, one row for each photo.
pub fn changes_list(changes: &[Agreed]) -> gtk::ListBox {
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
    list
}

/// Shows what a script would change, and posts whether the user agrees.
pub fn ask(parent: &impl IsA<gtk::Widget>, sender: &Sender<Message>, proposal: Proposal) {
    let [heading, about] = asked_words(&proposal);
    let dialog = adw::AlertDialog::new(Some(&heading), Some(&about));
    let list = changes_list(&proposal.changes);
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
    let go = match proposal.runs_programs() {
        true => tr("Run the programs"),
        false => tr("Change the photos"),
    };
    dialog.add_response("change", &go);
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    dialog.connect_response(None, move |_, response| {
        let message = match response {
            "change" => Message::ScriptAgreed(proposal.clone()),
            _ => Message::ScriptDeclined(proposal.asked_by.clone()),
        };
        post(&sender, message);
    });
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::albums::Change;
    use rangee_core::script::{Asking, Photo, run};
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
                Asking::Off,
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
            Asking::Off,
            &Default::default(),
            &mut |_| {},
        );
        assert!(ran.unwrap().unwrap().wishes[0].is_empty());
        assert_eq!(list(dir.path()).unwrap().len(), 2);
    }

    #[test]
    fn a_script_out_of_use_or_deleted_runs_neither_by_a_key_nor_after_an_import() {
        let script = |file: &str| Script {
            file: file.to_string(),
            header: Header::of("", file),
        };
        let files =
            |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
        let key = |key: &str, file: &str| (key.to_string(), file.to_string());
        let chosen = Chosen {
            on: files(&["b.lua", "a.lua", "gone.lua"]),
            after_import: files(&["off.lua", "gone.lua", "b.lua", "a.lua"]),
            programs: files(&["a.lua"]),
            keys: vec![
                key("F7", "a.lua"),
                key("F12", "off.lua"),
                key("F9", "gone.lua"),
                // Not one of those offered.
                key("F6", "b.lua"),
            ],
        };
        let scripts = ["a.lua", "b.lua", "off.lua"].map(script);
        assert_eq!(chosen.after_import(&scripts), ["a.lua", "b.lua"]);
        assert_eq!(chosen.keys(&scripts), [key("F7", "a.lua")]);
        assert!(chosen.may_run_programs("a.lua") && !chosen.may_run_programs("b.lua"));
    }

    #[test]
    fn what_would_change_is_told_one_thing_a_line() {
        let agreed = Agreed {
            folder: "2026/08/Tour".to_string(),
            stem: "DSCF0001".to_string(),
            file: "2026/08/Tour/DSCF0001.JPG".to_string(),
            was: Photo {
                filename: "DSCF0001.JPG".to_string(),
                copy: Some("/cache/0/DSCF0001.JPG".to_string()),
                ..Photo::default()
            },
            wish: Wish {
                programs: vec![vec![
                    "cp".to_string(),
                    "/cache/0/DSCF0001.JPG".to_string(),
                    "/home/me".to_string(),
                ]],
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
            "Program run: cp DSCF0001.JPG /home/me\nHearts: 0 → 5\nLabel: Green\nTitle: none\nKeywords added: concert, music\n\
             Moved to the album “Best”\nMarked for the trash"
        );
    }
}
