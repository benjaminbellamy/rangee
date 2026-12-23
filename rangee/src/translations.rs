//! The translations of the interface. They are compiled into the program
//! and written to Rangée's cache when it starts, where gettext reads them:
//! the program then speaks its languages wherever it was installed.

use std::io;
use std::path::Path;

/// The name gettext knows the catalogues by.
pub const DOMAIN: &str = "rangee";

/// Each language translated, and its compiled catalogue.
const CATALOGUES: [(&str, &[u8]); 1] = [("fr", include_bytes!(concat!(env!("OUT_DIR"), "/fr.mo")))];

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
}
