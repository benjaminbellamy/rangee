//! The window that changes an album shared by a link, where it is: what its
//! page says, its address and its photos. The drive is not needed.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, gio, glib};
use rangee_core::link::{Map, OnPage, SharedAlbum, towns_on};
use rangee_core::link_change::{Address, small_picture};

use crate::address::AddressFields;
use crate::map_field::MapField;
use crate::message::{Message, post};
use crate::settings::SharedPlace;
use crate::window::{left_label, setting_note, tell_why};

/// The size of the small pictures, and how many a line holds.
const PICTURE: (i32, i32) = (132, 100);
const PER_LINE: u32 = 3;
const PHOTOS_HEIGHT: i32 = 430;
/// The same with the map under them.
const PHOTOS_OVER_MAP: i32 = 230;
const COLUMN: i32 = 350;
/// Left empty beside what scrolls: the scrollbar lies over it.
const SCROLLBAR_ROOM: i32 = 16;

/// What an album is to become.
pub struct Edited {
    /// Where it is remembered.
    pub root: PathBuf,
    pub place: SharedPlace,
    pub wanted: SharedAlbum,
    /// The photos to take out, by the names of their files.
    pub out: Vec<String>,
    /// Its new address, if it changes.
    pub address: Option<Address>,
    /// The map it is to have, if any.
    pub map: Option<Map>,
}

/// A small picture made from a JPEG, twice as large as shown for sharp
/// screens.
fn picture_of(jpeg: Vec<u8>) -> Result<(glib::Bytes, [i32; 3]), String> {
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(jpeg));
    let picture = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        2 * PICTURE.0,
        2 * PICTURE.0,
        true,
        gio::Cancellable::NONE,
    )
    .map_err(|error| error.to_string())?;
    let sides = [picture.width(), picture.height(), picture.rowstride()];
    Ok((picture.read_pixel_bytes(), sides))
}

/// Fetches the pictures of the page one after the other, as long as the
/// window is there.
fn show_pictures(album: &SharedAlbum, pictures: Vec<gtk::Picture>, trouble: &gtk::Label) {
    let shown: Vec<glib::WeakRef<gtk::Picture>> =
        pictures.iter().map(ObjectExt::downgrade).collect();
    let (album, trouble) = (album.clone(), trouble.downgrade());
    glib::spawn_future_local(async move {
        for (photo, picture) in album.on_page.clone().into_iter().zip(shown) {
            let of = album.clone();
            let read = gio::spawn_blocking(move || {
                let jpeg = small_picture(&of, &photo).map_err(|error| error.to_string())?;
                picture_of(jpeg)
            });
            let read = read.await;
            let Some(picture) = picture.upgrade() else {
                return;
            };
            match read {
                Ok(Ok((bytes, [width, height, stride]))) => {
                    let format = gdk::MemoryFormat::R8g8b8;
                    let texture =
                        gdk::MemoryTexture::new(width, height, format, &bytes, stride as usize);
                    picture.set_paintable(Some(&texture));
                }
                Ok(Err(error)) => {
                    // The others would fail alike: each would be waited for.
                    if let Some(trouble) = trouble.upgrade() {
                        trouble
                            .set_text(&format!("{} {error}", tr("The pictures cannot be shown:")));
                        trouble.set_visible(true);
                    }
                    return;
                }
                Err(_) => return,
            }
        }
    });
}

/// A photo of the page, with the button that takes it out.
fn tile(photo: &OnPage) -> (gtk::Overlay, gtk::Picture, gtk::ToggleButton) {
    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture.set_can_shrink(true);
    picture.set_size_request(PICTURE.0, PICTURE.1);
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    holder.add_css_class("home-tile");
    holder.add_css_class("missing");
    holder.set_overflow(gtk::Overflow::Hidden);
    holder.append(&picture);
    let said = [&photo.said.title, &photo.said.caption];
    let said: Vec<&str> = (said.iter().map(|said| said.trim()))
        .filter(|said| !said.is_empty())
        .collect();
    if !said.is_empty() {
        picture.set_tooltip_text(Some(&said.join("\n")));
    }
    let out = gtk::ToggleButton::new();
    out.add_css_class("osd");
    out.add_css_class("circular");
    out.set_halign(gtk::Align::End);
    out.set_valign(gtk::Align::Start);
    out.set_margin_top(4);
    out.set_margin_end(4);
    let dressed = |out: &gtk::ToggleButton| {
        let (icon, tooltip) = match out.is_active() {
            true => ("edit-undo-symbolic", tr("Keep this photo in the page")),
            false => (
                "list-remove-symbolic",
                tr("Take this photo out of the page"),
            ),
        };
        out.set_icon_name(icon);
        out.set_tooltip_text(Some(&tooltip));
    };
    dressed(&out);
    let faded = picture.clone();
    out.connect_toggled(move |out| {
        faded.set_opacity(if out.is_active() { 0.25 } else { 1.0 });
        dressed(out);
    });
    let whole = gtk::Overlay::new();
    whole.set_child(Some(&holder));
    whole.add_overlay(&out);
    (whole, picture, out)
}

/// Asks what is to change of an album, then has it done.
pub fn ask(
    parent: &impl IsA<gtk::Widget>,
    sender: &Sender<Message>,
    root: PathBuf,
    place: SharedPlace,
    album: SharedAlbum,
) {
    let dialog = adw::AlertDialog::new(
        Some(&tr("Edit “{}”").replace("{}", &album.title)),
        Some(&tr(
            "This changes the page online. Your own photos are not touched, and their library is not needed.",
        )),
    );
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
    fields.set_size_request(COLUMN, -1);
    let typed = |name: &str, held: &str, tooltip: &str| {
        let entry = gtk::Entry::new();
        entry.set_text(held);
        entry.set_tooltip_text(Some(tooltip));
        let label = left_label(name, None);
        tell_why(&label, &entry);
        fields.append(&label);
        fields.append(&entry);
        entry
    };
    let title = typed(
        &tr("Title"),
        &album.title,
        &tr("The first thing visitors read: it tells them what they are looking at"),
    );
    let text = typed(
        &tr("A line of text, if you like"),
        &album.text,
        &tr("To say a word to the people you send the link to. It is under the title"),
    );
    let shows = left_label(&tr("The page shows:"), None);
    shows.set_margin_top(12);
    fields.append(&shows);
    let tick = |words: &str, on: bool, tooltip: &str| {
        let tick = gtk::CheckButton::with_label(words);
        tick.set_active(on);
        tick.set_tooltip_text(Some(tooltip));
        fields.append(&tick);
        tick
    };
    let dates = tick(
        &tr("Dates"),
        album.dates,
        &tr("So that visitors can follow the days of a trip or a party"),
    );
    let texts = tick(
        &tr("Titles and captions"),
        album.texts,
        &tr(
            "So that visitors who were not there understand what they see. Untick it if something private is written there",
        ),
    );
    let places = tick(
        &tr("Places"),
        album.places,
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
    let map = MapField::new(sender, album.map.is_some());
    fields.append(&map.tick);
    let download = tick(
        &tr("A download button"),
        album.download,
        &tr("For family or friends who want to keep or print the photos: one click saves one"),
    );
    let address = AddressFields::new(&place, album.words(), album.letters);
    address.root.set_margin_top(12);
    fields.append(&address.root);
    let leads = tick(
        &tr("Send the old link to the new one"),
        false,
        &tr("For the people who already have the old link: it takes them to the new address"),
    );
    let old = setting_note(&tr("Else the old link shows nothing any more."));
    old.set_margin_start(28);
    fields.append(&old);

    let photos = gtk::Box::new(gtk::Orientation::Vertical, 6);
    photos.set_size_request(COLUMN + 80, -1);
    photos.append(&left_label(&tr("Photos"), None));
    let grid = gtk::FlowBox::new();
    grid.set_selection_mode(gtk::SelectionMode::None);
    grid.set_min_children_per_line(PER_LINE);
    grid.set_max_children_per_line(PER_LINE);
    grid.set_row_spacing(6);
    grid.set_column_spacing(6);
    grid.set_margin_end(SCROLLBAR_ROOM);
    grid.set_valign(gtk::Align::Start);
    let (mut pictures, mut outs) = (Vec::new(), Vec::new());
    for photo in &album.on_page {
        let (whole, picture, out) = tile(photo);
        grid.append(&whole);
        pictures.push(picture);
        outs.push((photo.name.clone(), out));
    }
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(PHOTOS_HEIGHT)
        .child(&grid)
        .build();
    photos.append(&scroller);
    map.shown.connect_visible_notify(move |shown| {
        scroller.set_max_content_height(match shown.get_visible() {
            true => PHOTOS_OVER_MAP,
            false => PHOTOS_HEIGHT,
        });
    });
    let trouble = left_label("", Some("error"));
    trouble.set_wrap(true);
    trouble.set_visible(false);
    photos.append(&trouble);
    show_pictures(&album, pictures, &trouble);
    let told = setting_note("");
    photos.append(&told);
    photos.append(&setting_note(&tr(
        "To add photos, or to change the licence, the text, the watermark or the size, press Update… while you use the library of these photos.",
    )));

    map.shown.set_margin_top(12);
    photos.append(&map.shown);

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    columns.append(&fields);
    columns.append(&photos);
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 12);
    whole.append(&columns);
    let why_not = left_label("", Some("error"));
    whole.append(&why_not);
    dialog.set_extra_child(Some(&whole));
    dialog.set_prefer_wide_layout(true);
    dialog.set_focus(Some(&title));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("save", &tr("Save"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");

    let outs = Rc::new(outs);
    let show_towns = {
        let (map, outs) = (map.clone(), outs.clone());
        let (on_page, language) = (album.on_page.clone(), album.language.clone());
        move || {
            let is_out = |photo: &OnPage| {
                outs.iter()
                    .any(|(name, out)| out.is_active() && *name == photo.name)
            };
            let left: Vec<OnPage> = (on_page.iter())
                .filter(|photo| !is_out(photo))
                .cloned()
                .collect();
            map.show(towns_on(&left, &language));
        }
    };
    show_towns();
    let show_towns = Rc::new(show_towns);
    let follows = leads.clone();
    let edited = {
        let (title, text) = (title.clone(), text.clone());
        let (dates, texts) = (dates.clone(), texts.clone());
        let (places, download) = (places.clone(), download.clone());
        let (address, leads, outs) = (address.clone(), leads.clone(), outs.clone());
        let map = map.clone();
        move || {
            let wanted = SharedAlbum {
                title: title.text().trim().to_string(),
                text: text.text().trim().to_string(),
                dates: dates.is_active(),
                texts: texts.is_active(),
                places: places.is_active(),
                download: download.is_active(),
                ..album.clone()
            };
            let out: Vec<String> = (outs.iter())
                .filter(|(_, out)| out.is_active())
                .map(|(name, _)| name.clone())
                .collect();
            let chosen = Address {
                leads: leads.is_active(),
                ..address.chosen()
            };
            let moves = !chosen.is_of(&album);
            let towns = album.map.as_ref().map(|map| &map.towns);
            let is_redrawn = map.wanted().as_ref() != towns;
            let changes = wanted != album || !out.is_empty() || moves || is_redrawn;
            changes.then(|| Edited {
                root: root.clone(),
                place: place.clone(),
                wanted,
                out,
                address: moves.then_some(chosen),
                map: None,
            })
        }
    };
    let look = {
        let (asking, title) = (dialog.downgrade(), title.downgrade());
        let (edited, address, count) = (edited.clone(), address.clone(), outs.len());
        let map = map.clone();
        // The fields hold this, which must not hold the window.
        move || {
            let (Some(dialog), Some(title)) = (asking.upgrade(), title.upgrade()) else {
                return;
            };
            let wrong_address = address.show();
            let edited = edited();
            let moves = edited.as_ref().is_some_and(|one| one.address.is_some());
            leads.set_visible(moves);
            old.set_visible(moves && !leads.is_active());
            let out = edited.as_ref().map_or(0, |one| one.out.len());
            let said = ngettext(
                "{} photo is taken out: it is deleted online, and stays in your album.",
                "{} photos are taken out: they are deleted online, and stay in your album.",
                out as u32,
            );
            told.set_text(&said.replace("{}", &out.to_string()));
            told.set_visible(out > 0);
            let why = if title.text().trim().is_empty() {
                Some(tr("Type a title."))
            } else if out == count {
                Some(tr(
                    "No photo would be left: stop sharing the album instead.",
                ))
            } else {
                wrong_address.or_else(|| map.why_not())
            };
            dialog.set_response_enabled("save", why.is_none() && edited.is_some());
            why_not.set_visible(why.is_some());
            why_not.set_text(&why.unwrap_or_default());
        }
    };
    let look = Rc::new(look);
    look();
    let connected = Rc::downgrade(&look);
    // Dropped with the window, which holds the only other one.
    let changed = move || {
        if let Some(look) = connected.upgrade() {
            look();
        }
    };
    for entry in [&title, &text] {
        let changed = changed.clone();
        entry.connect_changed(move |_| changed());
        let asking = dialog.downgrade();
        entry.connect_activate(move |_| save_from(&asking));
    }
    let asking = dialog.downgrade();
    address.words.connect_activate(move |_| save_from(&asking));
    address.connect_changed(changed.clone());
    for tick in [&dates, &texts, &places, &download, &follows] {
        let changed = changed.clone();
        tick.connect_toggled(move |_| changed());
    }
    map.connect_changed(changed.clone());
    for (_, out) in outs.iter() {
        let changed = changed.clone();
        // The buttons hold this, which must not hold them.
        let show_towns = Rc::downgrade(&show_towns);
        out.connect_toggled(move |_| {
            if let Some(show_towns) = show_towns.upgrade() {
                show_towns();
            }
            changed();
        });
    }
    let sender = sender.clone();
    let holds = RefCell::new(Some((look, edited, show_towns)));
    dialog.connect_response(None, move |_, response| {
        let Some((_, edited, _)) = holds.take() else {
            return;
        };
        if response == "save"
            && let Some(edited) = edited()
        {
            match map.map() {
                Ok(map) => {
                    let edited = Edited { map, ..edited };
                    post(&sender, Message::SharedAlbumEdited(Box::new(edited)));
                }
                Err(error) => post(&sender, Message::NotMarked(error)),
            }
        }
    });
    dialog.present(Some(parent));
}

/// Enter in a field saves, as it does elsewhere in the window.
fn save_from(asking: &glib::WeakRef<adw::AlertDialog>) {
    let dialog = asking.upgrade();
    if let Some(dialog) = dialog.filter(|dialog| dialog.is_response_enabled("save")) {
        dialog.set_close_response("save");
        dialog.close();
    }
}
