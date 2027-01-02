//! The window that asks how an album is shared by a link, and the one that
//! shows the link.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::link::{Chosen, Map, SharedAlbum, towns_of, weight};

use crate::accounts::{Allowance, goes_to};
use crate::address::AddressFields;
use crate::map_field::MapField;
use crate::message::{Message, post};
use crate::rights::{self, Asked};
use crate::settings::SharedPlace;
use crate::shared_albums::link_buttons;
use crate::shared_places::{self, RoomLeft};
use crate::tasks;
use crate::window::{left_label, setting_note, tell_why};

/// How long the size must stay the same before the copies are weighed again.
const SETTLED: Duration = Duration::from_millis(300);

/// What is to be shared.
pub struct Wanted {
    pub root: PathBuf,
    pub photos: Vec<Chosen>,
    /// How many videos are left out.
    pub videos: usize,
    pub proposed_title: String,
    /// The album of the library this is, when it is one whole.
    pub whole: Option<String>,
    /// How it is shared already, to bring that up to date.
    pub before: Option<SharedAlbum>,
    /// The connection it goes to, and whether the backup goes there too.
    pub place: SharedPlace,
    pub for_backup: bool,
    /// What tells how much room is left there, once the user said it.
    pub allowance: Option<Allowance>,
}

/// How it is to be shared, as it was said.
pub struct ToShare {
    pub wanted: Wanted,
    pub title: String,
    pub text: String,
    pub download: bool,
    pub dates: bool,
    pub texts: bool,
    pub places: bool,
    pub map: Option<Map>,
    pub rights: Option<rangee_core::rights::Rights>,
    pub asked: Asked,
    pub marks: Option<rangee_core::marks::Marks>,
    pub largest: Option<u32>,
    pub quality: u8,
    /// The words of its address, and whether random letters follow, when it
    /// is first shared.
    pub address: (String, bool),
}

/// Works out what the copies weigh, and tells it: only the last asked for.
fn tell_weight(
    note: &gtk::Label,
    root: &Path,
    photos: &Arc<[Chosen]>,
    (largest, quality): (Option<u32>, u8),
    round: &Rc<Cell<u32>>,
    fits: &Rc<Fits>,
) {
    round.set(round.get() + 1);
    let asked = round.get();
    note.set_text(&tr("Working out how heavy the copies are…"));
    let (note, round) = (note.downgrade(), round.clone());
    let (root, photos, fits) = (root.to_path_buf(), photos.clone(), fits.clone());
    glib::spawn_future_local(async move {
        glib::timeout_future(SETTLED).await;
        if round.get() != asked {
            return;
        }
        let weighed = gio::spawn_blocking(move || weight(&root, &photos, largest, quality)).await;
        let Some(note) = note.upgrade().filter(|_| round.get() == asked) else {
            return;
        };
        fits.weighs.set(match &weighed {
            Ok(Ok(bytes)) => Some(*bytes),
            _ => None,
        });
        fits.show();
        note.set_text(&match weighed {
            Ok(Ok(bytes)) => tr("About {} of copies in all. Your own files are not sent.")
                .replace("{}", &glib::format_size(bytes)),
            Ok(Err(error)) => error.to_string(),
            Err(_) => tr("The photo could not be read"),
        });
    });
}

/// What decides whether an album fits on a server: what its copies weigh, and
/// what is left there. Each is worked out in its own time.
struct Fits {
    note: gtk::Label,
    too_much: gtk::Label,
    weighs: Cell<Option<u64>>,
    left: Cell<Option<RoomLeft>>,
}

impl Fits {
    fn new(allowance: Option<Allowance>, is_new: bool) -> Rc<Fits> {
        let note = setting_note("");
        note.set_visible(false);
        note.set_tooltip_text(Some(&shared_places::space_tooltip()));
        let too_much = left_label(
            &tr("That is more than what is left. The hosting company may refuse the last photos."),
            Some("warning"),
        );
        too_much.set_visible(false);
        let fits = Rc::new(Fits {
            note,
            too_much,
            weighs: Cell::default(),
            left: Cell::default(),
        });
        if let Some(allowance) = allowance {
            let shown = Rc::downgrade(&fits);
            glib::spawn_future_local(async move {
                let left = gio::spawn_blocking(move || tasks::room_left(&allowance)).await;
                // Sharing says why a server cannot be reached.
                if let (Some(fits), Ok(Ok(left))) = (shown.upgrade(), left) {
                    fits.note.set_text(&shared_places::space_said(left));
                    fits.note.set_visible(true);
                    // The photos of an album shared already are counted there.
                    fits.left.set(is_new.then_some(left));
                    fits.show();
                }
            });
        }
        fits
    }

    fn show(&self) {
        let known = self.weighs.get().zip(self.left.get());
        let is_too_much = known.is_some_and(|(weighs, room)| weighs > room.left);
        self.too_much.set_visible(is_too_much);
    }
}

/// Has the map show the towns of these photos, once they are read.
fn look_for_towns(map: &Rc<MapField>, wanted: &Wanted) {
    let (root, photos) = (wanted.root.clone(), wanted.photos.clone());
    let before = wanted.before.as_ref();
    let taken_out = before.map_or_else(Vec::new, |album| album.taken_out.clone());
    let map = Rc::downgrade(map);
    glib::spawn_future_local(async move {
        let language = crate::keywords::language();
        let found =
            gio::spawn_blocking(move || towns_of(&root, &photos, &taken_out, language)).await;
        let Some(map) = map.upgrade() else { return };
        match found {
            Ok(Ok(towns)) => map.show(towns),
            Ok(Err(error)) => map.refuse(&error.to_string()),
            Err(_) => map.refuse(&tr("The photo could not be read")),
        }
    });
}

/// Asks how these photos are shared by a link, then has it done.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    sender: &Sender<Message>,
    wanted: Wanted,
    proposed: rights::Proposed,
) {
    let again = wanted.before.is_some();
    let count = wanted.photos.len();
    let heading = match again {
        true => ngettext(
            "Update the shared album: {} photo",
            "Update the shared album: {} photos",
            count as u32,
        ),
        false => ngettext(
            "Share {} photo as a web page",
            "Share {} photos as a web page",
            count as u32,
        ),
    };
    let body = match again {
        true => tr("The link stays the same."),
        false => tr(
            "Whoever has the link sees these photos, with no account, until you stop sharing them. They can also pass the link on, and save the photos.",
        ),
    };
    let dialog = adw::AlertDialog::new(
        Some(&heading.replace("{}", &count.to_string())),
        Some(&body),
    );
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let named = |name: &str, entry: &gtk::Entry, tooltip: &str| {
        let label = gtk::Label::new(Some(name));
        label.set_xalign(0.0);
        entry.set_tooltip_text(Some(tooltip));
        tell_why(&label, entry);
        fields.append(&label);
        fields.append(entry);
    };
    let title = gtk::Entry::new();
    title.set_text(&wanted.proposed_title);
    named(
        &tr("Title"),
        &title,
        &tr("The first thing visitors read: it tells them what they are looking at"),
    );
    let text = gtk::Entry::new();
    named(
        &tr("A line of text, if you like"),
        &text,
        &tr("To say a word to the people you send the link to. It is under the title"),
    );
    let address = AddressFields::new(&wanted.place, &wanted.proposed_title, true);
    address.root.set_visible(!again);
    fields.append(&address.root);
    let shows = gtk::Label::new(Some(&tr("The page shows:")));
    shows.set_xalign(0.0);
    shows.set_margin_top(12);
    fields.append(&shows);
    let tick = |words: &str, on: bool, tooltip: &str| {
        let tick = gtk::CheckButton::with_label(words);
        tick.set_active(on);
        tick.set_tooltip_text(Some(tooltip));
        fields.append(&tick);
        tick
    };
    let before = wanted.before.as_ref();
    let said = |of: fn(&SharedAlbum) -> bool, usual| before.map_or(usual, of);
    let dates = tick(
        &tr("Dates"),
        said(|album| album.dates, true),
        &tr("So that visitors can follow the days of a trip or a party"),
    );
    let texts = tick(
        &tr("Titles and captions"),
        said(|album| album.texts, true),
        &tr(
            "So that visitors who were not there understand what they see. Untick it if something private is written there",
        ),
    );
    let places = tick(
        &tr("Places"),
        said(|album| album.places, true),
        &tr(
            "So that visitors see where you went. Untick it if some photos were taken at your home",
        ),
    );
    let warning = left_label(&tr("Places can show where you live."), Some("warning"));
    warning.set_margin_start(28);
    places
        .bind_property("active", &warning, "visible")
        .sync_create()
        .build();
    fields.append(&warning);
    let map = MapField::new(sender, before.is_some_and(|album| album.map.is_some()));
    fields.append(&map.tick);
    look_for_towns(&map, &wanted);
    let download = tick(
        &tr("A download button"),
        said(|album| album.download, false),
        &tr(
            "For family or friends who want to keep or print the photos: one click saves one, or all of them in a ZIP file",
        ),
    );
    if let Some(before) = before {
        text.set_text(&before.text);
    }
    if wanted.videos > 0 {
        let left_out = ngettext(
            "{} video is left out.",
            "{} videos are left out.",
            wanted.videos as u32,
        );
        fields.append(&setting_note(
            &left_out.replace("{}", &wanted.videos.to_string()),
        ));
    }
    fields.append(&goes_to(&wanted.place.account));
    if wanted.for_backup && wanted.place.way().is_none() {
        fields.append(&setting_note(&shared_places::versions_kept()));
    }
    let weighs = setting_note("");
    fields.append(&weighs);
    let fits = Fits::new(wanted.allowance.clone(), !again);
    fields.append(&fits.note);
    fields.append(&fits.too_much);

    let rights = rights::Fields::new(
        proposed,
        &tr("Written in the copies, and shown at the bottom of the page."),
        None,
    );
    map.shown.set_margin_top(12);
    rights.root.append(&map.shown);
    let weigh = {
        let root = wanted.root.clone();
        let photos: Arc<[Chosen]> = wanted.photos.as_slice().into();
        let round = Rc::default();
        move |made| tell_weight(&weighs, &root, &photos, made, &round, &fits)
    };
    weigh((rights.largest(), rights.quality()));
    let (whole, why_not) = rights::beside(&fields, &rights);
    dialog.set_extra_child(Some(&whole));
    dialog.set_prefer_wide_layout(true);
    dialog.set_focus(Some(&title));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("share", &if again { tr("Update") } else { tr("Share") });
    dialog.set_response_appearance("share", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("share"));
    dialog.set_close_response("cancel");

    let look = {
        let (asking, told) = (dialog.downgrade(), Rc::downgrade(&rights));
        // The title holds this, which must not hold the title.
        let title = title.downgrade();
        let (address, map) = (address.clone(), map.clone());
        let weighed = Cell::new((rights.largest(), rights.quality()));
        Rc::new(move || {
            let (Some(dialog), Some(rights), Some(title)) =
                (asking.upgrade(), told.upgrade(), title.upgrade())
            else {
                return;
            };
            let made = (rights.largest(), rights.quality());
            if weighed.replace(made) != made {
                weigh(made);
            }
            let wrong_address = address.show().filter(|_| !again);
            let why = match title.text().trim().is_empty() {
                true => Some(tr("Type a title.")),
                false => (wrong_address.or_else(|| rights.why_not())).or_else(|| map.why_not()),
            };
            dialog.set_response_enabled("share", why.is_none());
            why_not.set_visible(why.is_some());
            why_not.set_text(&why.unwrap_or_default());
        })
    };
    look();
    let changed = look.clone();
    rights.connect_changed(move || changed());
    // The address and the map are held by what looks at them.
    let changed = Rc::downgrade(&look);
    map.connect_changed(move || {
        if let Some(look) = changed.upgrade() {
            look();
        }
    });
    let changed = Rc::downgrade(&look);
    address.connect_changed(move || {
        if let Some(look) = changed.upgrade() {
            look();
        }
    });
    // The address follows the title until it is typed itself.
    let (words, follows) = (address.words.clone(), Rc::new(Cell::new(true)));
    let typed = follows.clone();
    title.connect_changed(move |title| {
        if follows.get() {
            words.set_text(&title.text());
            follows.set(true);
        }
        look();
    });
    let named = title.downgrade();
    address.words.connect_changed(move |words| {
        let title = named.upgrade().map(|title| title.text());
        typed.set(title.as_ref() == Some(&words.text()));
    });
    // Enter in a field shares, as it does elsewhere in the window.
    for entry in [&title, &text, &address.words] {
        let asking = dialog.downgrade();
        entry.connect_activate(move |_| {
            let dialog = asking.upgrade();
            if let Some(dialog) = dialog.filter(|dialog| dialog.is_response_enabled("share")) {
                dialog.set_close_response("share");
                dialog.close();
            }
        });
    }

    let sender = sender.clone();
    let wanted = RefCell::new(Some(wanted));
    dialog.connect_response(Some("share"), move |_, _| {
        let marks = match rights.marks(&sender) {
            Ok(marks) => marks,
            Err(error) => return post(&sender, Message::NotMarked(error)),
        };
        let map = match map.map() {
            Ok(map) => map,
            Err(error) => return post(&sender, Message::NotMarked(error)),
        };
        let Some(wanted) = wanted.take() else { return };
        post(
            &sender,
            Message::ShareByLinkConfirmed(Box::new(ToShare {
                wanted,
                title: title.text().trim().to_string(),
                text: text.text().trim().to_string(),
                download: download.is_active(),
                dates: dates.is_active(),
                texts: texts.is_active(),
                places: places.is_active(),
                map,
                rights: rights.rights(),
                asked: rights.asked(),
                marks,
                largest: rights.largest(),
                quality: rights.quality(),
                address: {
                    let chosen = address.chosen();
                    (chosen.words, chosen.letters)
                },
            })),
        );
    });
    dialog.present(Some(parent));
}

/// Shows the link of an album that was just shared.
pub fn show_link(parent: &impl IsA<gtk::Widget>, sender: &Sender<Message>, album: &SharedAlbum) {
    let dialog = adw::AlertDialog::new(
        Some(&tr("“{}” is shared").replace("{}", &album.title)),
        Some(&tr(
            "Send this link to whom you want. You find it again in Settings, under Sharing, where you can also stop sharing the album.",
        )),
    );
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let link = gtk::Label::new(Some(&album.link));
    link.set_selectable(true);
    link.set_wrap(true);
    link.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    link.add_css_class("heading");
    content.append(&link);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    buttons.set_halign(gtk::Align::Center);
    let [copy, open] = link_buttons(&album.link, sender);
    buttons.append(&copy);
    buttons.append(&open);
    content.append(&buttons);
    // Else the link would have it, and show all its text as selected.
    dialog.set_focus(Some(&copy));
    dialog.set_extra_child(Some(&content));
    dialog.set_prefer_wide_layout(true);
    dialog.add_response("close", &tr("Close"));
    dialog.set_close_response("close");
    dialog.present(Some(parent));
}
