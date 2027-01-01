//! The questions asked when photos are brought from a drive that has an album
//! of the same name as another one of the active drive.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::mpsc;

use adw::prelude::*;
use gettextrs::gettext as tr;
use rangee_core::names::validate_album_name;

/// What to bring, once the names are settled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    /// `None` is the photos filed by day. Those renamed have their new name.
    pub albums: Vec<Option<String>>,
    /// The albums to rename first on the drive they come from.
    pub renamed: Vec<(String, String)>,
    /// Those merged with the one of the active drive.
    pub merged: Vec<String>,
}

/// What becomes of an album whose photos were all copied to the one of the
/// active drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterMerge {
    Leave,
    /// To the trash of its drive.
    Trash,
    /// It gets the photos it lacks.
    Complete,
}

/// What the two drives are called.
#[derive(Debug, Clone)]
pub struct Drives {
    pub from: String,
    pub to: String,
}

fn between(text: &str, drives: &Drives, album: &str) -> String {
    text.replace("{from}", &drives.from)
        .replace("{to}", &drives.to)
        .replace("{album}", album)
}

/// Why an album cannot take the name typed, if it is worth telling. `taken`
/// are the names of albums, in lower case.
fn refused(typed: &str, taken: &HashSet<String>) -> Result<(), String> {
    if taken.contains(&typed.to_lowercase()) {
        return Err(tr("An album already has this name."));
    }
    validate_album_name(typed).map_err(|error| error.to_string())
}

/// Asks of each of these albums, which have the name of another one, whether
/// to rename it or to merge the two; hands over what was settled. Nothing is
/// handed over when one is cancelled.
pub fn settle(
    window: &adw::ApplicationWindow,
    drives: Drives,
    mut waiting: Vec<String>,
    taken: HashSet<String>,
    settled: Settled,
    done: impl FnOnce(Settled) + 'static,
) {
    let Some(album) = waiting.pop() else {
        return done(settled);
    };
    let dialog = adw::AlertDialog::new(
        Some(&tr("Two albums are called “{}”").replace("{}", &album)),
        Some(&between(
            &tr(
                "“{from}” and “{to}” each have an album “{album}”, with other photos. Give the one of “{from}” another name to keep two albums, or merge them to have only one.",
            ),
            &drives,
            &album,
        )),
    );
    let entry = gtk::Entry::new();
    entry.set_text(&album);
    entry.set_tooltip_text(Some(&tr(
        "To tell the two albums apart later: add a year or a place, for example",
    )));
    let why = gtk::Label::new(None);
    why.set_xalign(0.0);
    why.set_wrap(true);
    why.add_css_class("dim-label");
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
    fields.append(&entry);
    fields.append(&why);
    dialog.set_extra_child(Some(&fields));
    dialog.set_focus(Some(&entry));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("merge", &tr("Merge"));
    dialog.add_response("rename", &tr("Rename"));
    dialog.set_close_response("cancel");
    // Return renames, once another name was typed.
    entry.set_activates_default(true);
    dialog.set_default_response(Some("rename"));
    let look = {
        let (dialog, taken) = (dialog.downgrade(), taken.clone());
        move |entry: &gtk::Entry| {
            let checked = refused(entry.text().trim(), &taken);
            if let Some(dialog) = dialog.upgrade() {
                dialog.set_response_enabled("rename", checked.is_ok());
            }
            why.set_text(&checked.err().unwrap_or_default());
        }
    };
    look(&entry);
    entry.connect_changed(look);
    let parent = window.clone();
    let rest = Cell::new(Some((waiting, taken, settled, done)));
    dialog.connect_response(None, move |_, answer| {
        let Some((waiting, mut taken, mut settled, done)) = rest.take() else {
            return;
        };
        match answer {
            "merge" => settled.merge(&album),
            "rename" => {
                let name = entry.text().trim().to_string();
                taken.insert(name.to_lowercase());
                settled.rename(&album, &name);
            }
            _ => return,
        }
        settle(&parent, drives.clone(), waiting, taken, settled, done);
    });
    dialog.present(Some(window));
}

impl Settled {
    fn merge(&mut self, album: &str) {
        self.merged.push(album.to_string());
    }

    fn rename(&mut self, album: &str, name: &str) {
        for one in self.albums.iter_mut().flatten() {
            if one == album {
                *one = name.to_string();
            }
        }
        self.renamed.push((album.to_string(), name.to_string()));
    }
}

/// Asks what becomes of the `albums` that were merged, on the drive they come
/// from. The task that merged them waits for the answer.
pub fn ask_after(
    window: &adw::ApplicationWindow,
    drives: &Drives,
    albums: &[String],
    answer: mpsc::Sender<AfterMerge>,
) {
    let names: Vec<String> = albums.iter().map(|name| format!("“{name}”")).collect();
    let dialog = adw::AlertDialog::new(
        Some(&between(
            &tr("Merged on “{to}”: {album}"),
            drives,
            &names.join(", "),
        )),
        Some(&between(
            &tr(
                "“{to}” now has the photos of both libraries. “{from}” still has only its own. What do you want to do in “{from}”?",
            ),
            drives,
            "",
        )),
    );
    let choices = [
        ("leave", tr("Change nothing"), AfterMerge::Leave),
        (
            "trash",
            tr("Move its photos to its trash"),
            AfterMerge::Trash,
        ),
        (
            "complete",
            tr("Copy the missing photos to it"),
            AfterMerge::Complete,
        ),
    ];
    for (id, words, _) in &choices {
        dialog.add_response(id, words);
    }
    dialog.set_default_response(Some("leave"));
    dialog.set_close_response("leave");
    let choices = Rc::new(choices);
    dialog.connect_response(None, move |_, chosen| {
        let chosen = choices.iter().find(|(id, _, _)| *id == chosen);
        // The task that asked may be gone: nothing to tell then.
        let _ = answer.send(chosen.map_or(AfterMerge::Leave, |(_, _, what)| *what));
    });
    dialog.present(Some(window));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_album_takes_only_a_name_that_is_free() {
        let taken = HashSet::from(["family".to_string()]);
        assert!(refused("Family", &taken).is_err());
        assert!(refused("", &taken).is_err());
        assert!(refused("a/b", &taken).is_err());
        assert_eq!(refused("Family 2026", &taken), Ok(()));
    }

    #[test]
    fn an_album_renamed_is_brought_under_its_new_name() {
        let mut settled = Settled {
            albums: vec![None, Some("Family".to_string()), Some("Lake".to_string())],
            ..Settled::default()
        };
        settled.rename("Family", "Family 2026");
        settled.merge("Lake");
        let named = |name: &str| Some(name.to_string());
        assert_eq!(settled.albums, [None, named("Family 2026"), named("Lake")]);
        let renamed = [("Family".to_string(), "Family 2026".to_string())];
        assert_eq!(settled.renamed, renamed);
        assert_eq!(settled.merged, ["Lake"]);
    }
}
