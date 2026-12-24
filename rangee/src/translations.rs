//! The translations of the interface. They are compiled into the program
//! and written to rangée's cache when it starts, where gettext reads them:
//! the program then speaks its languages wherever it was installed.

use std::io;
use std::path::Path;

/// The name gettext knows the catalogues by.
pub const DOMAIN: &str = "rangee";

/// Its catalogue, compiled by the build.
macro_rules! catalogue {
    ($language:literal) => {
        (
            $language,
            include_bytes!(concat!(env!("OUT_DIR"), "/", $language, ".mo")).as_slice(),
        )
    };
}

/// Each language translated, and its compiled catalogue.
const CATALOGUES: [(&str, &[u8]); 5] = [
    catalogue!("de"),
    catalogue!("es"),
    catalogue!("fr"),
    catalogue!("it"),
    catalogue!("nl"),
];

/// Writes the catalogues under `folder`, laid out as gettext expects, when
/// they are not there already as this program has them.
pub fn write(folder: &Path) -> io::Result<()> {
    for (language, catalogue) in CATALOGUES {
        let messages = folder.join(language).join("LC_MESSAGES");
        let file = messages.join(format!("{DOMAIN}.mo"));
        if std::fs::read(&file).is_ok_and(|written| written == catalogue) {
            continue;
        }
        std::fs::create_dir_all(&messages)?;
        std::fs::write(&file, catalogue)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogues_are_written_where_gettext_looks_for_them() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path()).unwrap();
        for (language, catalogue) in CATALOGUES {
            let file = folder
                .path()
                .join(language)
                .join("LC_MESSAGES")
                .join("rangee.mo");
            assert_eq!(std::fs::read(file).unwrap(), catalogue);
        }
    }

    /// The texts of a catalogue or of the template: each `msgid`, with its
    /// plural when it has one, and what stands for them, in the order of
    /// the file. Every text is on one line there.
    fn texts(file: &str) -> Vec<(Vec<String>, Vec<String>)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("po").join(file);
        let mut texts: Vec<(Vec<String>, Vec<String>)> = Vec::new();
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let Some((key, text)) = line.split_once(' ') else {
                continue;
            };
            let text = text.trim_matches('"').to_string();
            match key {
                "msgid" => texts.push((vec![text], Vec::new())),
                "msgid_plural" => texts.last_mut().unwrap().0.push(text),
                key if key.starts_with("msgstr") => texts.last_mut().unwrap().1.push(text),
                _ => {}
            }
        }
        // The first is the header.
        texts.remove(0);
        texts
    }

    #[test]
    fn every_language_says_every_text_with_what_the_program_fills_in() {
        let template = texts("rangee.pot");
        assert!(!template.is_empty());
        for (language, _) in CATALOGUES {
            let translated = texts(&format!("{language}.po"));
            let asked: Vec<&Vec<String>> = template.iter().map(|(asked, _)| asked).collect();
            let said: Vec<&Vec<String>> = translated.iter().map(|(asked, _)| asked).collect();
            assert_eq!(
                asked, said,
                "{language} does not hold the texts of the template"
            );
            for (asked, said) in &translated {
                assert_eq!(asked.len(), said.len(), "{language}: {asked:?}");
                for (asked, said) in asked.iter().zip(said) {
                    assert!(!said.is_empty(), "{language} does not translate {asked:?}");
                    assert_eq!(
                        asked.matches("{}").count(),
                        said.matches("{}").count(),
                        "{language}: {asked:?}"
                    );
                }
            }
        }
    }
}
