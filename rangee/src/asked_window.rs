//! The window of a sentence typed in the address bar: a model reads it, then
//! the photos it asks for are shown, or what it asks about the program is
//! answered here.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;

use crate::button_face::dress;
use crate::message::{Message, post};
use crate::place::Place;
use crate::window::sparkle_spinner;

/// What a model made of a sentence.
#[derive(Debug, Clone)]
pub enum Reply {
    /// The search of the photos asked for, and the words left out because no
    /// photo has them. The search is empty when nothing is left of it.
    Photos {
        search: String,
        left_out: Vec<String>,
    },
    Answer {
        text: String,
        /// Which of [`features`] to open.
        feature: Option<usize>,
        /// The heading of the part of the documentation it comes from.
        part: String,
    },
}

/// Something of the program an answer can open.
pub struct Feature {
    /// As the user reads it.
    pub name: String,
    /// What it is for, told to the model.
    pub purpose: &'static str,
    icon: &'static str,
    open: fn() -> Message,
}

pub fn features() -> Vec<Feature> {
    let feature = |icon, name: String, purpose, open| Feature {
        name,
        purpose,
        icon,
        open,
    };
    let setting = |tab: String, purpose, open| Feature {
        name: format!("{} › {tab}", tr("Settings")),
        purpose,
        icon: "rangee-settings-symbolic",
        open,
    };
    vec![
        feature(
            "rangee-import-card-symbolic",
            tr("Import"),
            "copy photos and videos from a card, a phone or a folder",
            || Message::Go(Place::Import),
        ),
        feature(
            "rangee-trash-out-symbolic",
            tr("Trash"),
            "see, restore or empty the photos thrown away",
            || Message::ShowTrash(None),
        ),
        feature(
            "x-office-calendar-symbolic",
            tr("Timeline"),
            "all the photos by date",
            || Message::Go(Place::Timeline),
        ),
        feature(
            "folder-pictures-symbolic",
            tr("Albums"),
            "the list of the albums, and where each is backed up",
            || Message::Go(Place::Albums),
        ),
        feature(
            "system-users-symbolic",
            tr("People"),
            "name the people of the photos",
            || Message::Go(Place::People),
        ),
        feature(
            "mark-location-symbolic",
            tr("Map"),
            "the photos on a map",
            || Message::Go(Place::Map),
        ),
        feature(
            "rangee-keyword-symbolic",
            tr("Keywords"),
            "all the keywords in a cloud",
            || Message::Go(Place::Keywords),
        ),
        feature(
            "rangee-memories-symbolic",
            tr("Memories"),
            "the memories of the day",
            || Message::Go(Place::Memories),
        ),
        feature(
            "rangee-health-symbolic",
            tr("Verify the drive"),
            "check that no file of the drive is damaged",
            || Message::Go(Place::Verify),
        ),
        setting(
            tr("General"),
            "language of the program, look of the buttons, messages, reset",
            || Message::ShowSettings("general"),
        ),
        setting(tr("Import"), "how photos are imported", || {
            Message::ShowSettings("import")
        }),
        setting(
            tr("Sharing"),
            "set up Immich, Wikimedia Commons and Pixelfed",
            || Message::ShowSettings("sharing"),
        ),
        setting(tr("Places"), "names of the places of the photos", || {
            Message::ShowSettings("places")
        }),
        setting(
            tr("Analysis"),
            "what is analysed after an import, photos that look alike",
            || Message::ShowSettings("analysis"),
        ),
        setting(
            tr("Memories"),
            "which memories come back, speed of the slideshow",
            || Message::ShowSettings("memories"),
        ),
        setting(
            tr("Local copies"),
            "copies of the photos on another disk or a NAS",
            || Message::ShowSettings(crate::copies_setup::TAB),
        ),
        setting(
            tr("S3/FTP connections"),
            "backup of the photos online, web hosting for shared albums",
            || Message::ShowSettings(crate::online_backup::TAB),
        ),
        setting(
            tr("AI"),
            "turn AI on or off, choose the models, language of the captions",
            || Message::ShowSettings("ai"),
        ),
    ]
}

/// The window while a model reads a sentence, then with what it says.
pub struct AskedWindow {
    dialog: adw::Dialog,
    content: gtk::Box,
    sentence: String,
    model: String,
    sender: Sender<Message>,
    /// Set when the answer is no longer waited for.
    pub stop: Arc<AtomicBool>,
}

impl AskedWindow {
    pub fn open(
        parent: &impl IsA<gtk::Widget>,
        sender: &Sender<Message>,
        sentence: &str,
        model: &str,
    ) -> AskedWindow {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(6);
        content.set_margin_bottom(24);
        let bar = adw::ToolbarView::new();
        bar.add_top_bar(&adw::HeaderBar::new());
        bar.set_content(Some(&content));
        let dialog = adw::Dialog::builder()
            .title(tr("Your question"))
            .content_width(560)
            .child(&bar)
            .build();
        let stop = Arc::new(AtomicBool::new(false));
        let closed = stop.clone();
        dialog.connect_closed(move |_| closed.store(true, Ordering::Relaxed));

        content.append(&text(sentence, "title-4"));
        let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        waiting.append(&sparkle_spinner(24));
        let reads = text(
            &tr("{} is reading your sentence…").replace("{}", model),
            "dim-label",
        );
        reads.set_hexpand(true);
        waiting.append(&reads);
        let give_up = gtk::Button::new();
        dress(&give_up, "media-playback-stop-symbolic", &tr("Stop"));
        give_up.set_tooltip_text(Some(&tr("Stop waiting for the answer (Escape)")));
        let closing = dialog.downgrade();
        give_up.connect_clicked(move |_| {
            if let Some(dialog) = closing.upgrade() {
                dialog.close();
            }
        });
        waiting.append(&give_up);
        content.append(&waiting);
        dialog.present(Some(parent));
        AskedWindow {
            dialog,
            content,
            sentence: sentence.to_string(),
            model: model.to_string(),
            sender: sender.clone(),
            stop,
        }
    }

    /// Shows what the model made of the sentence. Photos have their page: the
    /// window closes and leads there.
    pub fn tell(&self, told: Result<Reply, String>) {
        // The button that stops goes, and it may have the focus.
        self.dialog.set_focus(None::<&gtk::Widget>);
        while let Some(under) = self
            .content
            .last_child()
            .filter(|last| Some(last) != self.content.first_child().as_ref())
        {
            self.content.remove(&under);
        }
        match told {
            Ok(Reply::Photos { search, .. }) if !search.is_empty() => {
                self.dialog.close();
                post(&self.sender, Message::Go(Place::Search(search)));
            }
            Ok(Reply::Photos { left_out, .. }) => {
                let nothing = match left_out.is_empty() {
                    true => tr("{} did not understand which photos you want.")
                        .replace("{}", &self.model),
                    false => format!("{} {}", tr("No photo was found for:"), left_out.join(", ")),
                };
                self.content.append(&text(&nothing, ""));
                self.offer_search();
            }
            Ok(Reply::Answer {
                text: answer,
                feature,
                part,
            }) => {
                let answer = text(&answer, "");
                answer.set_selectable(true);
                self.content.append(&answer);
                self.content.append(&text(
                    &tr("{} wrote this from the documentation. It makes mistakes.")
                        .replace("{}", &self.model),
                    "dim-label",
                ));
                let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                buttons.set_halign(gtk::Align::End);
                let manual = self.button(
                    "help-browser-symbolic",
                    &tr("Read the documentation"),
                    &format!("{} {part}", tr("Opens the documentation at:")),
                    Message::ShowManual(part.clone()),
                );
                buttons.append(&manual);
                let mut first = manual;
                if let Some(feature) = feature.and_then(|at| features().into_iter().nth(at)) {
                    let open = self.button(
                        feature.icon,
                        &format!("{} {}", tr("Open"), feature.name),
                        &tr("Closes this window and goes there"),
                        (feature.open)(),
                    );
                    buttons.append(&open);
                    first = open;
                }
                self.content.append(&buttons);
                // On the text, the focus would select it all.
                first.grab_focus();
            }
            Err(error) => {
                self.content.append(&text(&error, "error"));
                self.offer_search();
            }
        }
    }

    /// The photos that have the words as they were typed.
    fn offer_search(&self) {
        let search = self.button(
            "system-search-symbolic",
            &tr("Search these words"),
            &tr("Looks for photos that have each of these words, without AI"),
            Message::Go(Place::Search(self.sentence.clone())),
        );
        search.set_halign(gtk::Align::End);
        self.content.append(&search);
        search.grab_focus();
    }

    /// A button that closes the window and has something done.
    fn button(&self, icon: &str, label: &str, tooltip: &str, message: Message) -> gtk::Button {
        let button = gtk::Button::new();
        crate::button_face::dress(&button, icon, label);
        button.set_tooltip_text(Some(tooltip));
        let (dialog, sender) = (self.dialog.downgrade(), self.sender.clone());
        let message = std::cell::RefCell::new(Some(message));
        button.connect_clicked(move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
            if let Some(message) = message.take() {
                post(&sender, message);
            }
        });
        button
    }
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
