//! What rangée is, its licence, and whose music plays in the slideshows.

use adw::prelude::*;
use async_channel::Sender;
use gettextrs::gettext as tr;
use gtk::{gio, glib};
use rangee_core::music::{self, Piece};

use crate::message::{Message, post};
use crate::music::folder;

pub fn open(parent: &adw::ApplicationWindow, sender: &Sender<Message>) {
    let (parent, sender) = (parent.clone(), sender.clone());
    glib::spawn_future_local(async move {
        let kept = gio::spawn_blocking(|| music::kept(&folder())).await;
        let pieces = kept
            .expect("reading the list does not panic")
            .unwrap_or_else(|error| {
                post(&sender, Message::Notice(error.to_string()));
                Vec::new()
            });
        let about = adw::AboutDialog::builder()
            .application_name("rangée")
            .application_icon(crate::APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .license_type(gtk::License::Gpl30)
            .build();
        if !pieces.is_empty() {
            about.add_legal_section(
                &tr("Music for the slideshows"),
                None,
                gtk::License::Custom,
                Some(&credits(&pieces)),
            );
        }
        about.present(Some(&parent));
    });
}

/// Whose each piece is and under which licence, each with its link, as Pango
/// markup.
fn credits(pieces: &[Piece]) -> String {
    let link = |words: &str, to: &str| {
        let (words, to) = (
            glib::markup_escape_text(words),
            glib::markup_escape_text(to),
        );
        format!("<a href=\"{to}\">{words}</a>")
    };
    let each = pieces.iter().map(|piece| {
        let artist = match &piece.artist_page {
            Some(page) => link(&piece.artist, page),
            None => glib::markup_escape_text(&piece.artist).to_string(),
        };
        let mut said = vec![link(&piece.title, &piece.page), artist];
        if let Some(album) = &piece.album {
            said.push(glib::markup_escape_text(album).to_string());
        }
        said.push(link(&piece.licence, &piece.terms));
        said.join("\n")
    });
    each.collect::<Vec<String>>().join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn each_piece_is_told_with_its_links() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.ogg"), b"a").unwrap();
        fs::write(folder.path().join("b.ogg"), b"b").unwrap();
        let list = json!({ "pieces": [
            {
                "file": "a.ogg", "title": "Salt & Sea", "artist": "Ann", "album": "<One>",
                "artist_page": "https://example.org/ann", "licence": "CC BY 4.0",
                "terms": "https://example.org/by", "page": "https://example.org/a?b&c",
                "size": 1, "sha256": "",
            },
            {
                "file": "b.ogg", "title": "Two", "artist": "Bob", "licence": "CC0",
                "artist_page": "http://example.org/not-safe",
                "terms": "https://example.org/zero", "page": "https://example.org/b",
                "size": 1, "sha256": "",
            },
        ]});
        fs::write(folder.path().join("music.json"), list.to_string()).unwrap();
        let said = credits(&music::kept(folder.path()).unwrap());
        assert_eq!(
            said,
            "<a href=\"https://example.org/a?b&amp;c\">Salt &amp; Sea</a>\n\
             <a href=\"https://example.org/ann\">Ann</a>\n&lt;One&gt;\n\
             <a href=\"https://example.org/by\">CC BY 4.0</a>\n\n\
             <a href=\"https://example.org/b\">Two</a>\nBob\n\
             <a href=\"https://example.org/zero\">CC0</a>"
        );
    }
}
