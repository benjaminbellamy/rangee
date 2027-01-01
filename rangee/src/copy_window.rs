//! The window that tells where a copy of a photo found somewhere comes from,
//! by its watermark.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gdk, glib};
use rangee_core::heif::Pixels;
use rangee_core::link::{SharedAlbum, link_now, still_shown};
use rangee_core::publish::Published;
use rangee_core::traced::{Search, Traced};

use crate::bell::when_said;
use crate::best_pictures::small_texture;
use crate::button_face::dress;
use crate::message::{Message, post};
use crate::window::{block_spinner, published_text, service_name};

/// The copy that was found.
#[derive(Debug, Clone)]
pub enum Copy {
    File(PathBuf),
    /// Dropped or pasted from another application.
    Picture(Arc<Pixels>),
}

/// The pixels of a picture another application gave.
fn pixels_of(texture: &gdk::Texture) -> Pixels {
    let mut reader = gdk::TextureDownloader::new(texture);
    reader.set_format(gdk::MemoryFormat::R8g8b8);
    let (bytes, stride) = reader.download_bytes();
    let (wide, tall) = (texture.width() as usize, texture.height() as usize);
    Pixels {
        width: wide as u32,
        height: tall as u32,
        rgb: bytes
            .chunks(stride)
            .take(tall)
            .flat_map(|row| &row[..wide * 3])
            .copied()
            .collect(),
    }
}

/// The copy another application gave, when it is one.
fn copy_in(value: &glib::Value) -> Option<Copy> {
    if let Ok(texture) = value.get::<gdk::Texture>() {
        return Some(Copy::Picture(Arc::new(pixels_of(&texture))));
    }
    let files = value.get::<gdk::FileList>().ok()?.files();
    files.first()?.path().map(Copy::File)
}

pub struct CopyWindow {
    dialog: adw::Dialog,
    /// Where the copy is given: grey while its photo is looked for.
    given: gtk::Box,
    answer: gtk::Box,
    sender: Sender<Message>,
    /// Set when the answer is no longer waited for.
    pub stop: Arc<AtomicBool>,
}

fn text(said: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(said));
    label.set_xalign(0.0);
    label.set_wrap(true);
    if !class.is_empty() {
        label.add_css_class(class);
    }
    label
}

fn button(icon: &str, label: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    dress(&button, icon, label);
    button.set_tooltip_text(Some(tooltip));
    button
}

/// The day and the time a copy was shared, as the system writes them.
fn when(shared: &Published) -> String {
    chrono::DateTime::parse_from_rfc3339(&shared.at).map_or_else(
        |_| shared.at.clone(),
        |at| when_said(at.with_timezone(&chrono::Local).naive_local()),
    )
}

/// What is said when no photo is found.
fn nothing(search: &Search) -> String {
    match search.compared + search.unread {
        0 => tr("No photo of this library was shared yet."),
        _ => tr("This is none of the photos you shared from this library."),
    }
}

/// Takes the picture or the file that was copied in another application.
fn ask_to_paste(clipboard: &gdk::Clipboard, sender: &Sender<Message>) {
    let (clipboard, sender) = (clipboard.clone(), sender.clone());
    glib::spawn_future_local(async move {
        let mut copy = None;
        for kind in [gdk::Texture::static_type(), gdk::FileList::static_type()] {
            // What is there is of another kind, or none: the next is tried.
            if let Ok(value) = clipboard
                .read_value_future(kind, glib::Priority::DEFAULT)
                .await
            {
                copy = copy_in(&value);
            }
            if copy.is_some() {
                break;
            }
        }
        post(&sender, Message::CopyGiven(copy));
    });
}

impl CopyWindow {
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &Sender<Message>) -> Rc<CopyWindow> {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(6);
        content.set_margin_bottom(24);
        let bar = adw::ToolbarView::new();
        bar.add_top_bar(&adw::HeaderBar::new());
        bar.set_content(Some(&content));
        let dialog = adw::Dialog::builder()
            .title(tr("Check a watermark"))
            .content_width(560)
            .child(&bar)
            .build();
        content.append(&text(
            &tr(
                "You found one of your photos somewhere? Give it to rangée, or a screenshot of it: it tells which photo it is, and where you shared it. Everything happens on your computer.",
            ),
            "",
        ));
        let answer = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.append(&answer);

        let given = gtk::Box::new(gtk::Orientation::Vertical, 12);
        given.add_css_class("drop-here");
        let image = gtk::Image::from_icon_name("image-x-generic-symbolic");
        image.set_pixel_size(48);
        image.add_css_class("dim-label");
        given.append(&image);
        let drop_here = gtk::Label::new(Some(&tr("Drop the picture here")));
        drop_here.add_css_class("heading");
        given.append(&drop_here);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::Center);
        let choose = button(
            "document-open-symbolic",
            &tr("Choose a picture…"),
            &tr("When the picture is saved on your computer. The file is only read"),
        );
        let asking = sender.clone();
        choose.connect_clicked(move |_| post(&asking, Message::ChooseCopy));
        buttons.append(&choose);
        let paste = button(
            "edit-paste-symbolic",
            &tr("Paste"),
            &tr("When you copied the picture on a website, or took a screenshot (Ctrl+V)"),
        );
        let asking = sender.clone();
        paste.connect_clicked(move |paste| ask_to_paste(&paste.clipboard(), &asking));
        buttons.append(&paste);
        given.append(&buttons);
        content.append(&given);

        let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
        target.set_types(&[gdk::Texture::static_type(), gdk::FileList::static_type()]);
        let asking = sender.clone();
        target.connect_drop(move |_, value, _, _| {
            post(&asking, Message::CopyGiven(copy_in(value)));
            true
        });
        given.add_controller(target);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let asking = sender.clone();
        let pasting = paste.clone();
        keys.connect_key_pressed(move |_, key, _, held| {
            if key == gdk::Key::v && held.contains(gdk::ModifierType::CONTROL_MASK) {
                ask_to_paste(&pasting.clipboard(), &asking);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        dialog.add_controller(keys);

        let stop = Arc::new(AtomicBool::new(false));
        let closed = stop.clone();
        dialog.connect_closed(move |_| closed.store(true, Ordering::Relaxed));
        dialog.present(Some(parent));
        choose.grab_focus();
        Rc::new(CopyWindow {
            dialog,
            given,
            answer,
            sender: sender.clone(),
            stop,
        })
    }

    fn clear(&self) {
        // The button that stops may have the focus.
        self.dialog.set_focus(None::<&gtk::Widget>);
        while let Some(under) = self.answer.first_child() {
            self.answer.remove(&under);
        }
    }

    /// Shows that a copy is being looked for.
    pub fn wait(&self) {
        self.clear();
        self.given.set_sensitive(false);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.append(&block_spinner(24));
        let says = text(&tr("Comparing it with the photos you shared…"), "dim-label");
        says.set_hexpand(true);
        line.append(&says);
        let stop = button(
            "media-playback-stop-symbolic",
            &tr("Stop"),
            &tr("Stop looking, and close this window (Escape)"),
        );
        let closing = self.dialog.downgrade();
        stop.connect_clicked(move |_| {
            if let Some(dialog) = closing.upgrade() {
                dialog.close();
            }
        });
        line.append(&stop);
        self.answer.append(&line);
    }

    /// Says why what was given is no picture to look for.
    pub fn refuse(&self, why: &str) {
        self.clear();
        self.answer.append(&text(why, "error"));
    }

    /// Shows what was found in the library at `root`, which shared
    /// these `albums` by a link.
    pub fn tell(&self, root: &Path, told: Result<Search, String>, albums: &[SharedAlbum]) {
        self.clear();
        self.given.set_sensitive(true);
        let search = match told {
            Ok(search) => search,
            Err(error) => return self.answer.append(&text(&error, "error")),
        };
        match &search.found {
            Some(photo) => self.show(root, photo, albums),
            None => self.answer.append(&text(&nothing(&search), "")),
        }
        if search.unread > 0 {
            let unread = ngettext(
                "{} photo could not be compared: it cannot be read.",
                "{} photos could not be compared: they cannot be read.",
                search.unread as u32,
            );
            let unread = unread.replace("{}", &search.unread.to_string());
            self.answer.append(&text(&unread, "dim-label"));
        }
    }

    fn show(&self, root: &Path, photo: &Traced, albums: &[SharedAlbum]) {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        match small_texture(&root.join(&photo.folder), &photo.stem) {
            Ok(Some(texture)) => {
                let picture = gtk::Picture::for_paintable(&texture);
                picture.set_size_request(160, 120);
                let small = adw::Clamp::builder().maximum_size(160).child(&picture);
                line.append(&small.build());
            }
            Ok(None) => {}
            Err(error) => post(&self.sender, Message::Log(error)),
        }
        let says = gtk::Box::new(gtk::Orientation::Vertical, 6);
        says.set_hexpand(true);
        says.set_valign(gtk::Align::Center);
        match &photo.copy {
            Some(copy) => {
                let shared = tr("You shared this copy on {place}: {date}.")
                    .replace("{place}", &service_name(copy))
                    .replace("{date}", &when(copy));
                says.append(&text(&shared, "heading"));
            }
            None => {
                says.append(&text(&tr("This is one of your photos."), "heading"));
                says.append(&text(
                    &tr("rangée finds no watermark in this copy. You shared the photo here:"),
                    "",
                ));
                for place in &photo.shared {
                    says.append(&text(&published_text(place, &photo.shared), ""));
                }
            }
        }
        says.append(&text(
            &format!("{}/{}", photo.folder, photo.stem),
            "dim-label",
        ));
        line.append(&says);
        self.answer.append(&line);

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        if let Some(copy) = photo.copy.as_ref().filter(|copy| still_shown(copy, albums)) {
            let link = link_now(copy, albums).to_string();
            let open = button("web-browser-symbolic", &tr("Open the shared copy"), &link);
            let sender = self.sender.clone();
            open.connect_clicked(move |_| post(&sender, Message::OpenLink(link.clone())));
            buttons.append(&open);
        }
        let show = button(
            "image-x-generic-symbolic",
            &tr("Show the photo in its album"),
            &tr("Closes this window and goes there"),
        );
        let (sender, dialog) = (self.sender.clone(), self.dialog.downgrade());
        let place = (photo.folder.clone(), photo.stem.clone());
        show.connect_clicked(move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
            let (folder, stem) = place.clone();
            post(&sender, Message::ShowInAlbum { folder, stem });
        });
        buttons.append(&show);
        self.answer.append(&buttons);
        show.grab_focus();
    }
}
