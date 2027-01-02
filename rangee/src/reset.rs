//! Making rangée as on its first day on this computer: what it keeps there
//! is erased. No drive, no storage and no sharing place is touched.

use std::fs;
use std::io;
use std::path::PathBuf;

use adw::prelude::*;
use gettextrs::gettext as tr;
use gtk::glib;

use crate::message::{Message, post};

/// What is to be typed, the same in every language.
const WORD: &str = "RESET";

/// The folders of rangée on this computer: what it remembers of the drives,
/// the small pictures and, last, the settings. While those stand, a reset
/// that failed can be asked for again.
pub fn folders() -> [PathBuf; 3] {
    [
        glib::user_data_dir(),
        glib::user_cache_dir(),
        glib::user_config_dir(),
    ]
    .map(|folder| folder.join("rangee"))
}

/// Deletes the folders with all they hold; gives those it could not, each
/// with the reason.
pub fn erase(folders: &[PathBuf]) -> Vec<String> {
    folders
        .iter()
        .filter_map(|folder| match fs::remove_dir_all(folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Some(format!("{}: {error}", folder.display()))
            }
            _ => None,
        })
        .collect()
}

/// Asks twice: says what is erased and what stays, then has a word typed.
pub fn ask(window: &adw::ApplicationWindow, sender: &async_channel::Sender<Message>) {
    let body = [
        tr("Not one photo is erased. What stays:"),
        tr("• your photos, albums, hearts, keywords and names, in all your libraries"),
        tr("• your online backup"),
        tr("• what you shared"),
        String::new(),
        tr("Erased from your computer:"),
        tr("• all your settings"),
        tr("• the list of your libraries"),
        tr("• your accounts, with their keys and passwords"),
        tr("• the list of your backups, with their passphrases"),
        tr("• the music you downloaded for the slideshows"),
        tr("• the detailed map, if you downloaded it"),
        String::new(),
        tr(
            "Export your accounts first: one file keeps them all, with the passphrases of your backups. Without its passphrase, nobody can open your online backup again.",
        ),
    ]
    .join("\n");
    let first = adw::AlertDialog::new(Some(&tr("Reset the settings of rangée?")), None);
    // The text of such a window is centred: a list is not read well so.
    let said = gtk::Label::new(Some(&body));
    said.set_xalign(0.0);
    said.set_wrap(true);
    first.set_extra_child(Some(&said));
    first.add_response("cancel", &tr("Cancel"));
    first.add_response("go on", &tr("Continue…"));
    first.add_response("export", &tr("Export the accounts…"));
    first.set_response_appearance("export", adw::ResponseAppearance::Suggested);
    first.set_default_response(Some("cancel"));
    first.set_close_response("cancel");
    let (over, to) = (window.clone(), sender.clone());
    first.connect_response(None, move |_, response| match response {
        "go on" => ask_again(&over, &to),
        "export" => post(&to, Message::ExportAccounts),
        _ => {}
    });
    first.present(Some(window));
}

fn ask_again(window: &adw::ApplicationWindow, sender: &async_channel::Sender<Message>) {
    let second = adw::AlertDialog::new(
        Some(&tr("Are you sure?")),
        Some(&tr("Type {} to erase your settings and your accounts. Your photos stay. rangée then closes.").replace("{}", WORD)),
    );
    let typed = gtk::Entry::new();
    typed.set_tooltip_text(Some(&tr(
        "A click can be a mistake, a word typed in capital letters cannot",
    )));
    second.set_extra_child(Some(&typed));
    second.add_response("cancel", &tr("Cancel"));
    second.add_response("reset", &tr("Reset the settings"));
    second.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
    second.set_response_enabled("reset", false);
    second.set_default_response(Some("cancel"));
    second.set_close_response("cancel");
    let asking = second.downgrade();
    typed.connect_changed(move |typed| {
        if let Some(asking) = asking.upgrade() {
            asking.set_response_enabled("reset", typed.text().trim() == WORD);
        }
    });
    let to = sender.clone();
    second.connect_response(Some("reset"), move |_, _| post(&to, Message::Reset));
    second.set_focus(Some(&typed));
    second.present(Some(window));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_go_with_all_they_hold_and_nothing_beside_them() {
        let dir = tempfile::tempdir().unwrap();
        let (kept, never_made) = (dir.path().join("rangee"), dir.path().join("none"));
        fs::create_dir_all(kept.join("covers")).unwrap();
        fs::write(kept.join("covers/a"), b"a picture").unwrap();
        let photos = dir.path().join("photos");
        fs::create_dir(&photos).unwrap();
        fs::write(photos.join("a.jpg"), b"a photo").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&photos, kept.join("link")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&photos, kept.join("link")).unwrap();

        assert_eq!(erase(&[kept.clone(), never_made]), Vec::<String>::new());
        assert!(!kept.exists());
        assert_eq!(fs::read(photos.join("a.jpg")).unwrap(), b"a photo");
    }

    #[test]
    fn what_cannot_be_deleted_is_told_and_does_not_keep_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let (not_a_folder, kept) = (dir.path().join("file"), dir.path().join("rangee"));
        fs::write(&not_a_folder, b"x").unwrap();
        fs::create_dir(&kept).unwrap();
        let failed = erase(&[not_a_folder.clone(), kept.clone()]);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].starts_with(&format!("{}: ", not_a_folder.display())));
        assert!(!kept.exists());
    }
}
