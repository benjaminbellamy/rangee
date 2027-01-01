//! The window of the music of the slideshows: what the website has, whose it
//! is and under which licence, and what is on this computer.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::{gio, glib};
use rangee_core::music::{self, Piece};

use crate::button_face::dress_in_full;
use crate::message::{Message, post};
use crate::music::folder;
use crate::online_backup::{note, say};
use crate::window::{block_spinner, close_on_escape, left_label};

/// What names the application to the website.
pub const IDENTITY: &str = "rangee";

struct MusicWindow {
    window: gtk::Window,
    waiting: gtk::Box,
    trouble: gtk::Label,
    /// How many pieces there are, and how many are here.
    told: gtk::Label,
    list: gtk::ListBox,
    accept: gtk::CheckButton,
    download: gtk::Button,
    delete: gtk::Button,
}

/// Opens it over `parent` and reads the list at this address.
pub fn open(parent: &impl IsA<gtk::Window>, sender: &Sender<Message>, address: String) {
    let window = gtk::Window::new();
    window.set_title(Some(&tr("Music for the slideshows")));
    window.set_transient_for(Some(parent));
    window.set_modal(true);
    window.set_default_size(680, 720);
    close_on_escape(&window);

    let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    waiting.append(&block_spinner(24));
    waiting.append(&left_label(&tr("Reading the list on the website…"), None));
    let trouble = note();
    trouble.add_css_class("error");
    trouble.set_selectable(true);
    let told = left_label("", Some("heading"));
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    list.set_visible(false);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroll.set_overlay_scrolling(false);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&list));
    let accept = gtk::CheckButton::with_label(&tr("I accept the licences of these pieces"));
    accept.set_tooltip_text(Some(&tr(
        "The authors allow you to use their music under these conditions. You may need them if you show your slideshow in public",
    )));
    let download = gtk::Button::new();
    dress_in_full(&download, "folder-download-symbolic", &tr("Download"));
    download.set_sensitive(false);
    let delete = gtk::Button::new();
    dress_in_full(&delete, "user-trash-symbolic", &tr("Delete the music"));
    delete.set_tooltip_text(Some(&tr(
        "To make room on your computer, or to have silent slideshows. You can download it again",
    )));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&delete);
    buttons.append(&download);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    for side in [
        gtk::Widget::set_margin_top,
        gtk::Widget::set_margin_bottom,
        gtk::Widget::set_margin_start,
        gtk::Widget::set_margin_end,
    ] {
        side(content.upcast_ref(), 24);
    }
    content.append(&left_label(&tr(
        "These pieces play in random order during your slideshows. They come from the website of rangée. Each one has its own licence: click it to read it.",
    ), None));
    content.append(&waiting);
    content.append(&trouble);
    content.append(&told);
    content.append(&scroll);
    content.append(&accept);
    content.append(&buttons);
    window.set_child(Some(&content));

    let shown = Rc::new(MusicWindow {
        window,
        waiting,
        trouble,
        told,
        list,
        accept,
        download,
        delete,
    });
    shown.accept.set_visible(false);
    shown.download.set_visible(false);
    shown.delete.set_visible(false);
    shown.window.present();
    let sender = sender.clone();
    glib::spawn_future_local(async move {
        let asked = address.clone();
        let (there, here) =
            gio::spawn_blocking(move || (music::read(&asked, IDENTITY), music::kept(&folder())))
                .await
                .expect("reading the lists does not panic");
        shown.show(there, here, &sender);
    });
}

impl MusicWindow {
    fn show(
        &self,
        there: rangee_core::Result<Vec<Piece>>,
        here: rangee_core::Result<Vec<Piece>>,
        sender: &Sender<Message>,
    ) {
        self.waiting.set_visible(false);
        let mut troubles = Vec::new();
        let mut list_of = |read: rangee_core::Result<Vec<Piece>>| {
            read.unwrap_or_else(|error| {
                troubles.push(error.to_string());
                Vec::new()
            })
        };
        let here = list_of(here);
        let mut all = list_of(there);
        say(&self.trouble, &troubles.join("\n"));
        let missing = music::missing(&all, &here);
        // What was taken off the website still plays, and is still told.
        for piece in &here {
            if !all.iter().any(|one| one.file == piece.file) {
                all.push(piece.clone());
            }
        }
        for piece in &all {
            self.list.append(&line(piece));
        }
        self.list.set_visible(!all.is_empty());
        self.told.set_text(&summary(all.len(), missing.len()));

        self.delete.set_visible(!here.is_empty());
        let window = self.window.clone();
        self.delete.connect_clicked(move |button| {
            button.set_sensitive(false);
            let window = window.clone();
            let button = button.clone();
            glib::spawn_future_local(async move {
                let deleted = gio::spawn_blocking(|| music::delete(&folder())).await;
                match deleted.expect("deleting does not panic") {
                    Ok(()) => window.close(),
                    Err(error) => {
                        button.set_sensitive(true);
                        let told = adw::AlertDialog::new(
                            Some(&tr("The music was not deleted")),
                            Some(&error.to_string()),
                        );
                        told.add_response("close", &tr("Close"));
                        told.present(Some(&window));
                    }
                }
            });
        });

        if missing.is_empty() {
            return;
        }
        let size = missing.iter().map(|piece| piece.size).sum();
        let words = format!("{} ({})", tr("Download"), glib::format_size(size));
        dress_in_full(&self.download, "folder-download-symbolic", &words);
        self.accept.set_visible(true);
        self.download.set_visible(true);
        let download = self.download.clone();
        self.accept
            .connect_toggled(move |accept| download.set_sensitive(accept.is_active()));
        let (window, sender) = (self.window.clone(), sender.clone());
        self.download.connect_clicked(move |_| {
            post(&sender, Message::DownloadMusic(missing.clone()));
            window.close();
        });
    }
}

fn summary(all: usize, missing: usize) -> String {
    let count = |text: String, number: usize| text.replace("{}", &number.to_string());
    let pieces = count(ngettext("{} piece", "{} pieces", all as u32), all);
    match (all, missing) {
        (0, _) => tr("There is no music yet"),
        (_, 0) => format!("{pieces}, {}", tr("all on your computer")),
        _ if missing == all => pieces,
        _ => {
            let left = count(tr("{} still to download"), missing);
            format!("{pieces}, {left}")
        }
    }
}

/// A piece, whose it is, and its licence to click.
fn line(piece: &Piece) -> gtk::ListBoxRow {
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.append(&left_label(&piece.title, Some("heading")));
    words.append(&left_label(&piece.artist, None));
    if let Some(album) = &piece.album {
        words.append(&left_label(album, None));
    }
    let licence = gtk::LinkButton::with_label(&piece.terms, &piece.licence);
    licence.set_valign(gtk::Align::Center);
    licence.set_tooltip_text(Some(&piece.terms));
    let size = left_label(&glib::format_size(piece.size), None);
    size.set_wrap(false);
    size.set_valign(gtk::Align::Center);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line.set_margin_start(12);
    line.set_margin_end(12);
    line.append(&words);
    line.append(&licence);
    line.append(&size);
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_child(Some(&line));
    row
}

/// Downloads these pieces, as a task.
pub fn spawn_download(
    sender: Sender<Message>,
    task: u64,
    address: String,
    pieces: Vec<Piece>,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let size = pieces.iter().map(|piece| piece.size).sum::<u64>();
        let mut came = 0;
        let mut on_bytes = |more: u64| {
            came += more;
            let text = format!("{} / {}", glib::format_size(came), glib::format_size(size));
            let fraction = (came as f64 / size.max(1) as f64).min(1.0);
            post(
                &sender,
                Message::Progress {
                    task,
                    fraction,
                    text,
                },
            );
        };
        let to = folder();
        let got = music::fetch(&address, IDENTITY, &pieces, &to, &cancel, &mut on_bytes);
        let (summary, failed) = match got {
            Ok(true) => (
                tr("The music is there: your next slideshow plays it."),
                false,
            ),
            Ok(false) => (
                tr("Download stopped. The pieces that came whole are kept."),
                false,
            ),
            Err(error) => (
                format!("{} {error}", tr("The music did not come whole:")),
                true,
            ),
        };
        post(&sender, Message::MusicDownloaded);
        crate::tasks::finish(&sender, task, summary, failed);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_tells_how_many_pieces_are_missing() {
        assert_eq!(summary(0, 0), "There is no music yet");
        assert_eq!(summary(1, 1), "1 piece");
        assert_eq!(summary(3, 3), "3 pieces");
        assert_eq!(summary(3, 1), "3 pieces, 1 still to download");
        assert_eq!(summary(3, 0), "3 pieces, all on your computer");
    }
}
