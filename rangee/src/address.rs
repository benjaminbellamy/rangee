//! The address of an album shared by a link, as the user chooses it.

use adw::prelude::*;
use gettextrs::gettext as tr;
use rangee_core::link::is_free_for_albums;
use rangee_core::link_change::Address;

use crate::settings::SharedPlace;
use crate::tasks;
use crate::window::{left_label, setting_note, tell_why};

/// The words of an address, whether random letters follow, and what comes of
/// it.
#[derive(Clone)]
pub struct AddressFields {
    pub root: gtk::Box,
    pub words: gtk::Entry,
    letters: gtk::CheckButton,
    shown: gtk::Label,
    guessed: gtk::Label,
    place: SharedPlace,
}

impl AddressFields {
    pub fn new(place: &SharedPlace, words: &str, letters: bool) -> AddressFields {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let label = left_label(&tr("Address of the page"), None);
        root.append(&label);
        let entry = gtk::Entry::new();
        entry.set_text(words);
        entry.set_tooltip_text(Some(&tr(
            "People see these words in the link you send them: short and clear ones are easier to trust and to remember. Without spaces nor accents",
        )));
        tell_why(&label, &entry);
        root.append(&entry);
        let tick = gtk::CheckButton::with_label(&tr("Add random letters"));
        tick.set_active(letters);
        tick.set_tooltip_text(Some(&tr(
            "So that nobody finds the album by guessing its link. Untick it only for photos that anyone may see",
        )));
        root.append(&tick);
        let guessed = left_label(
            &tr("Without them, anybody can guess the link and see the photos."),
            Some("warning"),
        );
        guessed.set_wrap(true);
        guessed.set_margin_start(28);
        root.append(&guessed);
        let shown = setting_note("");
        shown.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        root.append(&shown);
        let fields = AddressFields {
            root,
            words: entry,
            letters: tick,
            shown,
            guessed,
            place: place.clone(),
        };
        fields.show();
        fields
    }

    /// What is asked for now; the addresses it had are not led anywhere.
    pub fn chosen(&self) -> Address {
        Address {
            words: self.words.text().trim().to_string(),
            letters: self.letters.is_active(),
            leads: false,
        }
    }

    /// What the link will look like; `None` when it lacks words.
    fn link(&self) -> Option<String> {
        let host = tasks::host_of(&self.place, String::new()).ok()?;
        self.chosen().shown(host.as_ref())
    }

    /// Shows what comes of what is typed. Tells why it cannot be used.
    pub fn show(&self) -> Option<String> {
        self.guessed.set_visible(!self.letters.is_active());
        let link = self.link();
        self.shown.set_text(link.as_deref().unwrap_or_default());
        let chosen = self.chosen().words.to_lowercase();
        link.is_none().then(|| match is_free_for_albums(&chosen) {
            true => tr("Type an address with a letter or a digit."),
            false => tr("The backup uses this name in a container: type another one."),
        })
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        let typed = changed.clone();
        self.words.connect_changed(move |_| typed());
        self.letters.connect_toggled(move |_| changed());
    }
}
