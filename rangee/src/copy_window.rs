//! The window that tells where a copy of a photo found somewhere comes from.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use rangee_core::link::{SharedAlbum, link_now, still_shown};
use rangee_core::publish::Published;
use rangee_core::traced::{Search, Traced};

use crate::bell::when_said;
use crate::best_pictures::small_texture;
use crate::button_face::dress;
use crate::message::{Message, post};
use crate::window::{block_spinner, published_text, service_name};

/// What is known of the copy.
#[derive(Debug, Clone)]
pub enum Clue {
    /// The code read on it, as it was typed.
    Code(String),
    /// A picture file of it.
    Picture(PathBuf),
}

pub struct CopyWindow {
    dialog: adw::Dialog,
    /// What the copy is told by: grey while one is looked for.
    clues: gtk::Box,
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
fn nothing(clue: &Clue, search: &Search) -> String {
    match clue {
        Clue::Code(_) => tr("No photo of this library was shared with this code."),
        Clue::Picture(_) if search.compared + search.unread == 0 => {
            tr("No photo of this library was shared yet.")
        }
        Clue::Picture(_) => tr("This is none of the photos you shared from this library."),
    }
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
            .title(tr("Where does this copy come from?"))
            .content_width(560)
            .child(&bar)
            .build();
        content.append(&text(
            &tr(
                "You found one of your photos somewhere? rangée tells which one it is, and where you shared that copy.",
            ),
            "",
        ));

        let clues = gtk::Box::new(gtk::Orientation::Vertical, 6);
        clues.append(&text(&tr("A code is written on the photo"), "heading"));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let code = gtk::Entry::new();
        code.set_hexpand(true);
        code.set_placeholder_text(Some("R7K2"));
        code.set_tooltip_text(Some(&tr(
            "Each shared copy has its own code: it tells which share this one comes from",
        )));
        let look = button(
            "system-search-symbolic",
            &tr("Look for this code"),
            &tr("Look for the photo that was shared with this code (Enter)"),
        );
        look.set_sensitive(false);
        let typed = look.clone();
        code.connect_changed(move |code| typed.set_sensitive(!code.text().trim().is_empty()));
        let (asking, typed) = (sender.clone(), code.clone());
        look.connect_clicked(move |_| {
            post(
                &asking,
                Message::TraceCopy(Clue::Code(typed.text().to_string())),
            );
        });
        let entered = look.clone();
        code.connect_activate(move |_| {
            entered.activate();
        });
        line.append(&code);
        line.append(&look);
        clues.append(&line);
        let title = text(&tr("No code is written on it"), "heading");
        title.set_margin_top(12);
        clues.append(&title);
        clues.append(&text(
            &tr(
                "Save the photo you found on your computer, or a screenshot of it, then choose it here. rangée compares it with the photos you shared, and looks for a hidden code in it.",
            ),
            "dim-label",
        ));
        let choose = button(
            "document-open-symbolic",
            &tr("Choose the photo…"),
            &tr("Choose the file of the copy you found; it is only read"),
        );
        choose.set_halign(gtk::Align::Start);
        let asking = sender.clone();
        choose.connect_clicked(move |_| post(&asking, Message::ChooseCopy));
        clues.append(&choose);
        content.append(&clues);
        let answer = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.append(&answer);

        let stop = Arc::new(AtomicBool::new(false));
        let closed = stop.clone();
        dialog.connect_closed(move |_| closed.store(true, Ordering::Relaxed));
        dialog.present(Some(parent));
        code.grab_focus();
        Rc::new(CopyWindow {
            dialog,
            clues,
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
        self.clues.set_sensitive(false);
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

    /// Shows what was found for a clue in the library at `root`, which shared
    /// these `albums` by a link.
    pub fn tell(
        &self,
        root: &Path,
        clue: &Clue,
        told: Result<Search, String>,
        albums: &[SharedAlbum],
    ) {
        self.clear();
        self.clues.set_sensitive(true);
        let search = match told {
            Ok(search) => search,
            Err(error) => return self.answer.append(&text(&error, "error")),
        };
        match &search.found {
            Some(photo) => self.show(root, clue, photo, albums),
            None => self.answer.append(&text(&nothing(clue, &search), "")),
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

    fn show(&self, root: &Path, clue: &Clue, photo: &Traced, albums: &[SharedAlbum]) {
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
                if let Clue::Picture(_) = clue {
                    says.append(&text(
                        &tr("No hidden code was found in this copy. You shared the photo here:"),
                        "",
                    ));
                }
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
