//! The licence and the name a shared photo says, as they are chosen.

use adw::prelude::*;
use gettextrs::gettext as tr;
use rangee_core::rights::{Licence, Rights};

use crate::window::setting_note;

fn name_of(licence: Licence) -> String {
    licence
        .name()
        .map_or_else(|| tr("All rights reserved"), |(name, _)| name.to_string())
}

/// What a licence lets others do.
fn says(licence: Option<Licence>) -> String {
    let Some(licence) = licence else {
        return tr("rangée writes neither a licence nor your name in the shared photos.");
    };
    let lets = match licence {
        Licence::Reserved => return tr("Nobody may reuse the photos without asking you."),
        Licence::Zero => tr("Everyone may reuse the photos in any way, without naming you."),
        Licence::By => tr("Everyone may reuse the photos if they name you."),
        Licence::BySa => tr(
            "Everyone may reuse the photos if they name you, and share what they make of them under the same licence.",
        ),
        Licence::ByNc => {
            tr("Everyone may reuse the photos if they name you, but not to make money.")
        }
        Licence::ByNcSa => tr(
            "Everyone may reuse the photos if they name you, but not to make money, and share what they make of them under the same licence.",
        ),
        Licence::ByNd => tr("Everyone may reuse the photos if they name you, but not change them."),
        Licence::ByNcNd => tr(
            "Everyone may reuse the photos if they name you, but neither change them nor make money with them.",
        ),
    };
    format!(
        "{lets} {}",
        tr("You cannot take this licence back for the copies already shared.")
    )
}

/// The list of the licences, after none, with what the chosen one says.
pub fn licence_list(chosen: Option<Licence>) -> (gtk::DropDown, gtk::Label) {
    let names: Vec<String> = std::iter::once(tr("No licence"))
        .chain(Licence::ALL.map(name_of))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let list = gtk::DropDown::from_strings(&names);
    list.set_tooltip_text(Some(&tr("What others may do with the photos you share")));
    let at = Licence::ALL
        .iter()
        .position(|licence| Some(*licence) == chosen);
    list.set_selected(at.map_or(0, |at| at as u32 + 1));
    let note = setting_note(&says(chosen));
    let shown = note.clone();
    list.connect_selected_notify(move |list| shown.set_text(&says(licence_in(list))));
    (list, note)
}

/// The licence chosen in the list.
pub fn licence_in(list: &gtk::DropDown) -> Option<Licence> {
    let at = (list.selected() as usize).checked_sub(1)?;
    Licence::ALL.get(at).copied()
}

/// The licence and the name, in a window that shares.
pub struct Fields {
    pub root: gtk::Box,
    licence: gtk::DropDown,
    author: gtk::Entry,
}

impl Fields {
    pub fn new(chosen: Option<Licence>, author: &str) -> Fields {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let (licence, note) = licence_list(chosen);
        let line = |name: &str, control: &gtk::Widget| {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let title = gtk::Label::new(Some(name));
            title.set_xalign(0.0);
            title.set_hexpand(true);
            line.append(&title);
            line.append(control);
            line
        };
        let typed = gtk::Entry::new();
        typed.set_text(author);
        typed.set_tooltip_text(Some(&tr("The name the shared photos give as their author")));
        root.append(&line(&tr("Licence"), licence.upcast_ref()));
        root.append(&note);
        let named = line(&tr("Your name"), typed.upcast_ref());
        named.set_visible(chosen.is_some());
        root.append(&named);
        licence.connect_selected_notify(move |list| named.set_visible(licence_in(list).is_some()));
        Fields {
            root,
            licence,
            author: typed,
        }
    }

    /// What more there is to know of it where the photos go.
    pub fn licence_note(&self, words: &str) {
        let note = setting_note(words);
        self.licence
            .bind_property("selected", &note, "visible")
            .transform_to(|_, at: u32| Some(at > 0))
            .sync_create()
            .build();
        self.root.append(&note);
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        let typed = changed.clone();
        self.author.connect_changed(move |_| typed());
        self.licence.connect_selected_notify(move |_| changed());
    }

    pub fn chosen(&self) -> Option<Rights> {
        licence_in(&self.licence).map(|licence| Rights {
            author: self.author.text().trim().to_string(),
            licence,
        })
    }

    /// Why the photos cannot be shared as chosen.
    pub fn why_not(&self) -> Option<String> {
        let chosen = self.chosen()?;
        (chosen.licence.needs_author() && chosen.author.is_empty())
            .then(|| tr("Type your name: the licence needs it."))
    }
}
