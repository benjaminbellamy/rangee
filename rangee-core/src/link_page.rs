//! The page of an album shared by a link: one file that holds all it needs
//! but the photos beside it, and loads nothing from anywhere else.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use sha2::{Digest, Sha256};

use crate::link::SharedAlbum;
use crate::link_map::MapOnPage;

const LOOK: &str = include_str!("link_page/page.css");
const DOES: &str = include_str!("link_page/page.js");
/// What the page says, in the languages of rangée: it takes that of the
/// visitor.
const WORDS: &str = include_str!("link_page/words.json");
/// Shown in the tab of the browser.
const LOGO: &str = include_str!("../../rangee.svg");
const WEBSITE: &str = "https://rangee.benjaminbellamy.fr/";

/// The buttons over a large photo.
const CLOSE: &str = r#"<path d="M6 6l12 12M18 6L6 18"/>"#;
const FULL: &str = r#"<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>"#;
const SAVE: &str = r#"<path d="M12 4v11M7 11l5 5 5-5M5 20h14"/>"#;
const ABOUT: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.2v.1"/>"#;
const PREVIOUS: &str = r#"<path d="M15 5l-7 7 7 7"/>"#;
const NEXT: &str = r#"<path d="M9 5l7 7-7 7"/>"#;
const PLAY: &str = r#"<path d="M8 5l11 7-11 7z"/>"#;
const PAUSE: &str = r#"<path d="M9 5v14M15 5v14"/>"#;

/// A photo as the page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct OnPage {
    /// The names of its two files, beside the page.
    pub name: String,
    pub small: String,
    /// What tells which photo of the drive it is, whatever its name, its
    /// album or its marks become.
    pub of: String,
    pub size: (u32, u32),
    pub small_size: (u32, u32),
    pub said: Said,
    /// The name it holds of its author.
    pub author: Option<String>,
}

/// What can be said of a photo; empty for what is not known.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    pub title: String,
    pub caption: String,
    /// When it was taken, by the clock of the camera.
    pub taken: String,
    /// Its latitude and longitude, and the name of the place.
    pub place: Option<((f64, f64), String)>,
}

impl Said {
    /// What the page of this album says of it.
    fn on(&self, album: &SharedAlbum) -> Said {
        let mut said = self.clone();
        if !album.texts {
            said.title.clear();
            said.caption.clear();
        }
        if !album.dates {
            said.taken.clear();
        }
        said.place = said.place.filter(|_| album.places);
        said
    }

    /// As it stands under the photo.
    fn written(&self) -> String {
        let mut told = String::new();
        if !self.title.trim().is_empty() {
            told += &format!("<strong>{}</strong>", escaped(self.title.trim()));
        }
        if !self.caption.trim().is_empty() {
            told += &format!("<p>{}</p>", escaped(self.caption.trim()));
        }
        if !self.taken.is_empty() {
            let taken = escaped(&self.taken);
            told += &format!(
                "<time datetime=\"{taken}\">{}</time>",
                taken.replace('T', " ")
            );
        }
        // Without a name, nothing: a position could be that of a home.
        if let Some((_, name)) = self.place.as_ref().filter(|(_, name)| !name.is_empty()) {
            told += &format!("<span>{}</span>", escaped(name));
        }
        told
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn icon(id: &str, drawn: &str) -> String {
    let id = match id {
        "" => String::new(),
        id => format!(" id=\"{id}\""),
    };
    format!("<svg{id} viewBox=\"0 0 24 24\" aria-hidden=\"true\">{drawn}</svg>")
}

fn figure(album: &SharedAlbum, photo: &OnPage) -> String {
    let said = photo.said.on(album);
    let alt = match said.caption.trim() {
        "" => escaped(said.title.trim()),
        caption => escaped(caption),
    };
    let told = match said.written().as_str() {
        "" => String::new(),
        told => format!("<figcaption>{told}</figcaption>"),
    };
    format!(
        "<figure><a href=\"{}\" data-size=\"{}x{}\"><img src=\"{}\" width=\"{}\" height=\"{}\" \
         alt=\"{alt}\" loading=\"lazy\"></a>{told}</figure>\n",
        photo.name, photo.size.0, photo.size.1, photo.small, photo.small_size.0, photo.small_size.1
    )
}

/// The map under the photos, and its towns. A link to OpenStreetMap shows
/// one pin at most: each town has its own.
fn map(map: &MapOnPage) -> String {
    let outside = "target=\"_blank\" rel=\"noopener noreferrer\"";
    let towns = map.towns.iter().map(|town| {
        let (link, name) = (escaped(&town.link()), escaped(&town.name));
        format!("<a {outside} href=\"{link}\">{name}</a>")
    });
    let names = map.towns.iter().map(|town| escaped(&town.name));
    format!(
        "<section id=\"map\">\n<a id=\"world\" href=\"{}\" {outside}><img src=\"{}\" width=\"{}\" height=\"{}\" \
         alt=\"{}\" loading=\"lazy\"></a>\n<p>{}</p>\n<p><a id=\"drawn\" \
         href=\"https://www.openstreetmap.org/copyright\" {outside}>© OpenStreetMap contributors</a></p>\n</section>\n",
        escaped(&map.link()),
        map.name,
        map.size.0,
        map.size.1,
        names.collect::<Vec<_>>().join(", "),
        towns.collect::<Vec<_>>().join(" · "),
    )
}

/// What shows one photo large.
fn viewer(download: bool) -> String {
    let button = |id: &str, class: &str, drawn: &str| {
        format!("<button id=\"{id}\"{class}>{}</button>\n", icon("", drawn))
    };
    let save = match download {
        true => format!("<a id=\"save\" class=\"button\">{}</a>\n", icon("", SAVE)),
        false => String::new(),
    };
    format!(
        "<dialog id=\"viewer\">\n<img alt=\"\"><img alt=\"\">\n\
         {}{}<div class=\"over top\"><span id=\"count\"></span>\n\
         <button id=\"play\">{}{}</button>\n{}{save}{}{}</div>\n\
         <div class=\"over bottom\"><div id=\"caption\"></div></div>\n</dialog>\n",
        button("previous", " class=\"side\"", PREVIOUS),
        button("next", " class=\"side\"", NEXT),
        icon("play-icon", PLAY),
        icon("pause-icon", PAUSE),
        button("about", "", ABOUT),
        button("full", "", FULL),
        button("close", "", CLOSE),
    )
}

/// How a page names the one script, or the one style, it may hold.
fn named(held: &str) -> String {
    format!("'sha256-{}'", BASE64.encode(Sha256::digest(held)))
}

/// The page left at an address an album had, which leads to where it is.
pub(crate) fn way_to(link: &str) -> String {
    let link = escaped(link);
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"robots\" content=\"noindex, nofollow\">\n\
         <meta name=\"referrer\" content=\"no-referrer\">\n\
         <meta http-equiv=\"refresh\" content=\"0; url={link}\">\n</head>\n\
         <body><a href=\"{link}\">{link}</a></body>\n</html>\n"
    )
}

pub(crate) fn page(album: &SharedAlbum, photos: &[OnPage]) -> String {
    let title = escaped(album.title.trim());
    let text = match album.text.trim() {
        "" => String::new(),
        text => format!("<p>{}</p>\n", escaped(text)),
    };
    let shown: String = photos.iter().map(|photo| figure(album, photo)).collect();
    let map = album.map.as_ref().map(map).unwrap_or_default();
    let rights = match &album.rights {
        Some(rights) => {
            let named = rights.naming(photos.iter().map(|photo| photo.author.as_deref()));
            format!("<p>{}</p>\n", escaped(&named.line()))
        }
        None => String::new(),
    };
    let all = match album.download {
        true => format!(
            "<button id=\"all\" hidden>{}<span id=\"all-word\" role=\"status\"></span></button>",
            icon("", SAVE)
        ),
        false => String::new(),
    };
    let does = format!("const WORDS = {WORDS};\n{DOES}");
    // Whatever a title or a caption holds, nothing else can run.
    let allowed = format!(
        "default-src 'none'; img-src 'self' data:; connect-src 'self'; style-src {}; script-src {}; base-uri 'none'; \
         form-action 'none'",
        named(LOOK),
        named(&does)
    );
    // In the page itself: a file beside it would be one more to send.
    let logo = BASE64.encode(LOGO);
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{allowed}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1, \
         viewport-fit=cover\">\n\
         <meta name=\"robots\" content=\"noindex, nofollow\">\n\
         <meta name=\"referrer\" content=\"no-referrer\">\n\
         <link rel=\"icon\" type=\"image/svg+xml\" href=\"data:image/svg+xml;base64,{logo}\">\n\
         <title>{title}</title>\n<style>{LOOK}</style>\n</head>\n<body>\n\
         <header>\n<h1>{title}</h1>\n{text}<div class=\"about\"><span id=\"when\" hidden></span><span id=\"total\"></span>\
         <button id=\"start\" hidden>{}<span id=\"start-word\"></span></button>{all}</div>\n\
         </header>\n<main>\n{shown}</main>\n{map}<footer>\n{rights}\
         <p id=\"cookies\">🍪 This website has no cookies.</p>\n\
         <p><a id=\"made\" href=\"{WEBSITE}\">Made by rangée</a></p>\n</footer>\n{}<script>{does}</script>\n\
         </body>\n</html>\n",
        icon("", PLAY),
        viewer(album.download),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_speaks_every_language_in_full() {
        let words: serde_json::Value = serde_json::from_str(WORDS).unwrap();
        let words = words.as_object().unwrap();
        let known = |language: &str| -> Vec<&String> {
            let said = words[language].as_object().unwrap();
            assert!(said.values().all(|word| !word.as_str().unwrap().is_empty()));
            said.keys().collect()
        };
        assert_eq!(words.len(), 6);
        for language in ["fr", "de", "es", "it", "nl"] {
            assert_eq!(known(language), known("en"));
        }
    }

    /// Every file a visitor loads comes from the website of the album.
    #[test]
    fn the_page_loads_nothing_from_elsewhere_and_keeps_nothing() {
        let said = Said {
            title: "One".to_string(),
            caption: "Two".to_string(),
            taken: "2026-08-14T10:00:00".to_string(),
            place: Some(((43.5, 5.4), "Aix".to_string())),
        };
        let photo = OnPage {
            name: "1.jpg".to_string(),
            small: "1s.jpg".to_string(),
            of: String::new(),
            size: (3, 2),
            small_size: (3, 2),
            said,
            author: None,
        };
        let album = SharedAlbum {
            download: true,
            dates: true,
            texts: true,
            places: true,
            ..SharedAlbum::default()
        };
        let page = page(&album, &[photo]);
        let icon = "<link rel=\"icon\" type=\"image/svg+xml\" href=\"data:image/svg+xml;base64,";
        let made = format!("<a id=\"made\" href=\"{WEBSITE}\">Made by rangée</a>");
        assert!(page.contains(icon) && page.contains(&made));
        // The icon is in the page, and a link loads nothing until it is
        // followed.
        let rest = page.replace(icon, "").replace(&made, "");
        for outside in ["://", "src=\"//", "@import", "<link", "<iframe"] {
            assert!(!rest.contains(outside), "{outside}");
        }
        assert!(page.contains("default-src 'none'; img-src 'self' data:; connect-src 'self';"));
        for kept in [
            "document.cookie",
            "localStorage",
            "sessionStorage",
            "indexedDB",
        ] {
            assert!(!page.contains(kept), "{kept}");
        }
        assert!(page.contains("🍪 This website has no cookies."));
    }
}
