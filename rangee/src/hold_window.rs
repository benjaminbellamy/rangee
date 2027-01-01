//! The small window that asks which albums a copy of the working drive
//! holds, and the words for what could not leave it.

use std::cell::RefCell;
use std::path::PathBuf;

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::{gettext as tr, ngettext};
use gtk::glib::format_size;
use rangee_core::choose::ToHold;
use rangee_core::leave::{AlbumStays, Left, PhotoStays};

use crate::message::{Message, post};
use crate::window::folder_name;

/// How many photos leave the copy, and the room they free.
pub type Leaving = (usize, u64);

/// Asks which of these drives a copy is made of.
pub fn ask_which_drive(
    parent: &impl IsA<gtk::Widget>,
    drives: Vec<PathBuf>,
    sender: &Sender<Message>,
) {
    let choices = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let mut buttons: Vec<gtk::CheckButton> = Vec::new();
    for drive in &drives {
        let button = gtk::CheckButton::with_label(&folder_name(drive));
        button.set_tooltip_text(Some(&drive.display().to_string()));
        button.set_group(buttons.first());
        choices.append(&button);
        buttons.push(button);
    }
    if let Some(first) = buttons.first() {
        first.set_active(true);
    }
    let dialog = adw::AlertDialog::new(
        Some(&tr("Which library do you want to copy?")),
        Some(&tr(
            "A synced copy is the copy of one library only. To have your other libraries copied too, make a copy of each.",
        )),
    );
    dialog.set_extra_child(Some(&choices));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("copy", &tr("Choose the folder…"));
    dialog.set_response_appearance("copy", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("copy"));
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    dialog.connect_response(Some("copy"), move |_, _| {
        let chosen = buttons.iter().position(gtk::CheckButton::is_active);
        if let Some(drive) = chosen.and_then(|at| drives.get(at)) {
            post(&sender, Message::MakeCopyOf(drive.clone()));
        }
    });
    dialog.present(Some(parent));
}

/// Asks whether everything goes to the copy to be made in the folder named
/// `copy`, or the albums are chosen first, then sends what `answer` makes of
/// it.
pub fn ask_new(
    parent: &impl IsA<gtk::Widget>,
    copy: &str,
    to_hold: &ToHold,
    sender: &Sender<Message>,
    answer: impl Fn(bool) -> Message + 'static,
) {
    let needed = to_hold.albums.iter().map(|album| album.to_copy).sum();
    let dialog = adw::AlertDialog::new(
        Some(&tr("Make a copy in “{}”?").replace("{}", copy)),
        Some(&new_copy_told(needed, to_hold.free)),
    );
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("choose", &tr("Choose the albums"));
    dialog.add_response("all", &tr("Copy everything"));
    dialog.set_response_enabled("all", needed <= to_hold.free);
    dialog.set_response_appearance("all", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    dialog.connect_response(None, move |_, response| match response {
        "all" => post(&sender, answer(true)),
        "choose" => post(&sender, answer(false)),
        _ => {}
    });
    dialog.present(Some(parent));
}

fn new_copy_told(needed: u64, free: u64) -> String {
    let mut text = format!(
        "{} {}\n{} {}\n\n{}",
        tr("All the albums:"),
        format_size(needed),
        tr("Free on its disk:"),
        format_size(free),
        tr(
            "“Copy everything” copies all the albums of this library now, and at each sync those you make later. “Choose the albums” copies nothing yet: you say which ones, then press Sync.",
        ),
    );
    if needed > free {
        text = format!(
            "{text}\n\n{}",
            tr("There is not enough room for all of them.")
        );
    }
    text
}

/// Asks what becomes of the `albums` albums a copy holds, once those nothing
/// is said of are no longer copied, then sends what `answer` makes of
/// whether they are kept, or `no`.
pub fn ask_to_keep(
    parent: &impl IsA<gtk::Widget>,
    copy: &str,
    albums: usize,
    (photos, bytes): Leaving,
    sender: &Sender<Message>,
    answer: impl Fn(bool) -> Message + 'static,
    no: Message,
) {
    let heading = ngettext(
        "Keep the album that is on the copy “{copy}”?",
        "Keep the {} albums that are on the copy “{copy}”?",
        albums as u32,
    )
    .replace("{}", &albums.to_string())
    .replace("{copy}", copy);
    let body = format!(
        "{}\n\n{}\n\n{}",
        tr("From now on, a new album is not copied unless you say so."),
        ngettext(
            "If you do not keep it, the next sync deletes its photo from this copy.",
            "If you do not keep them, the next sync deletes their {} photos from this copy.",
            photos as u32,
        )
        .replace("{}", &photos.to_string()),
        what_deleting_does(bytes),
    );
    let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("delete", &tr("Delete from the copy"));
    dialog.add_response("keep", &tr("Keep"));
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_response_appearance("keep", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("keep"));
    dialog.set_close_response("cancel");
    let sender = sender.clone();
    let no = RefCell::new(Some(no));
    dialog.connect_response(None, move |_, response| match response {
        "keep" => post(&sender, answer(true)),
        "delete" => post(&sender, answer(false)),
        _ => {
            if let Some(no) = no.take() {
                post(&sender, no);
            }
        }
    });
    dialog.present(Some(parent));
}

/// Asks before an album is said to be on the copy named `copy` no longer,
/// then sends `yes` or `no`.
pub fn ask_to_leave(
    parent: &impl IsA<gtk::Widget>,
    copy: &str,
    album: Option<&str>,
    (photos, bytes): Leaving,
    sender: &Sender<Message>,
    yes: Message,
    no: Message,
) {
    let heading = match album {
        Some(album) => {
            tr("Delete the album “{album}” from the copy “{copy}”?").replace("{album}", album)
        }
        None => tr("Delete the photos filed by day from the copy “{copy}”?"),
    }
    .replace("{copy}", copy);
    let body = format!(
        "{}\n\n{}",
        ngettext(
            "The next sync deletes its photo, not before: until then you can change your mind.",
            "The next sync deletes its {} photos, not before: until then you can change your mind.",
            photos as u32,
        )
        .replace("{}", &photos.to_string()),
        what_deleting_does(bytes),
    );
    let dialog = deletion_dialog(&heading, &body);
    let sender = sender.clone();
    let answers = RefCell::new(Some((yes, no)));
    dialog.connect_response(None, move |_, response| {
        if let Some((yes, no)) = answers.take() {
            post(&sender, if response == "delete" { yes } else { no });
        }
    });
    dialog.present(Some(parent));
}

fn what_deleting_does(bytes: u64) -> String {
    format!(
        "{}\n\n{}",
        tr("This frees {}. Nothing is deleted from the original library.")
            .replace("{}", &format_size(bytes)),
        tr(
            "Each photo is first read in the original library and compared. One that is missing or damaged there stays on the copy, and you are told which.",
        )
    )
}

fn deletion_dialog(heading: &str, body: &str) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("delete", &tr("Delete from the copy"));
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog
}

/// What could not leave a drive, a line for each album or photo.
pub fn stays_told<'a>(left: impl IntoIterator<Item = &'a Left>) -> Vec<String> {
    let mut lines = Vec::new();
    for album in left {
        let name = album.album.clone().unwrap_or_else(|| tr("Filed by day"));
        match &album.stays {
            Some(AlbumStays::InTrash(files)) => lines.push(format!(
                "{name}: {}",
                ngettext(
                    "{} file is in its trash in this library. Empty it, then sync again.",
                    "{} files are in its trash in this library. Empty it, then sync again.",
                    *files as u32,
                )
                .replace("{}", &files.to_string())
            )),
            Some(AlbumStays::OtherFiles(files)) => lines.push(format!(
                "{name}: {} {}",
                tr("the other library does not have these files, or not the same:"),
                files.join(", ")
            )),
            Some(AlbumStays::OnlyHere) => lines.push(format!(
                "{name}: {}",
                tr("the other library does not hold this album. It leaves once synced with a library that does.")
            )),
            None => {}
        }
        for (folder, stem, why) in &album.kept {
            let why = match why {
                PhotoStays::Missing => tr("missing in the other library"),
                PhotoStays::Differs => tr("damaged or different in the other library"),
                PhotoStays::Unreadable(error) => {
                    format!("{} ({error})", tr("cannot be read in the other library"))
                }
                PhotoStays::SaidHereOnly => {
                    tr("what is said of it did not reach the other library")
                }
            };
            lines.push(format!("{folder}/{stem}: {why}"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_copy_tells_when_everything_does_not_fit() {
        assert!(new_copy_told(100, 99).contains("not enough room"));
        assert!(!new_copy_told(100, 100).contains("not enough room"));
    }

    #[test]
    fn what_stays_on_the_copy_is_told_with_why() {
        let left = [
            Left {
                album: Some("Tour".to_string()),
                kept: vec![("2026/T".to_string(), "A".to_string(), PhotoStays::Missing)],
                ..Left::default()
            },
            Left {
                album: Some("Home".to_string()),
                stays: Some(AlbumStays::InTrash(2)),
                ..Left::default()
            },
        ];
        assert_eq!(
            stays_told(&left),
            [
                "2026/T/A: missing in the other library",
                "Home: 2 files are in its trash in this library. Empty it, then sync again.",
            ]
        );
        assert!(stays_told(&[Left::default()]).is_empty());
    }
}
