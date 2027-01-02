//! Rules for names, so that a library can be copied to any file system.

use std::path::Path;

use crate::{Error, Result};

const FORBIDDEN_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Refuses album names that Windows or macOS could not store.
pub fn validate_album_name(name: &str) -> Result<()> {
    let reason = if name.is_empty() {
        "it is empty"
    } else if name.starts_with('.') {
        "it starts with a dot, which would hide the folder"
    } else if name.ends_with('.') || name.ends_with(' ') {
        "it ends with a dot or a space"
    } else if name.starts_with(' ') {
        "it starts with a space"
    } else if name.chars().any(|c| FORBIDDEN_CHARS.contains(&c)) {
        "it contains one of \\ / : * ? \" < > |"
    } else if name.chars().any(char::is_control) {
        "it contains a control character"
    } else if is_year_or_month(name) {
        "it is the name of a year or of a month folder"
    } else {
        return Ok(());
    };
    Err(Error::InvalidAlbumName {
        name: name.to_string(),
        reason,
    })
}

/// Whether a name is shaped like the folder of a year (`2026`) or of a
/// month (`2026-06`): an album over several months sits beside those.
fn is_year_or_month(name: &str) -> bool {
    let digits =
        |text: &str, count| text.len() == count && text.bytes().all(|b| b.is_ascii_digit());
    match name.split_once('-') {
        None => digits(name, 4),
        Some((year, month)) => digits(year, 4) && digits(month, 2),
    }
}

/// The folder, inside a photo folder, that holds its raw files: they stay
/// out of the way of whoever browses the JPEGs without rangée.
pub const RAW_DIR: &str = "raw";

/// The folders, inside a photo folder, where the copies other software
/// exports of its photos are looked for: `exported`, and the one darktable
/// makes by default beside the file it exports from.
pub const EXPORT_DIRS: [&str; 3] = ["exported", "darktable_exported", "raw/darktable_exported"];

/// Whether a file of an export folder is a copy of the photo `stem`: it
/// has its name whatever the case and the extension, or its name followed
/// by `_` and a number, for one more copy of the same photo.
pub fn is_export_of(stem: &str, name: &str) -> bool {
    let exported = split_extension(name).0.to_lowercase();
    match exported.strip_prefix(&stem.to_lowercase()) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('_')
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// Where a raw file named `name` is recorded and stored in its photo folder:
/// `raw/DSCF1234.RAF`. Always with `/`, on every system.
pub fn in_raw_dir(name: &str) -> String {
    format!("{RAW_DIR}/{name}")
}

/// The way to a file from the folder it is told from, as it is recorded:
/// with `/`, on every system. `None` for a name that is not Unicode.
pub(crate) fn with_slashes(way: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = way.iter().map(|part| part.to_str()).collect();
    parts.map(|parts| parts.join("/"))
}

/// The file's own name, out of its recorded place in a photo folder:
/// `DSCF1234.RAF` for `raw/DSCF1234.RAF`.
pub fn file_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Splits `DSCF1234.RAF` into `("DSCF1234", Some("RAF"))`.
pub fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], Some(&name[dot + 1..])),
        _ => (name, None),
    }
}

/// Name for the `n`-th file wanting the same name: `DSCF1234-2.RAF`.
pub fn numbered(name: &str, n: u32) -> String {
    match split_extension(name) {
        (stem, Some(extension)) => format!("{stem}-{n}.{extension}"),
        (stem, None) => format!("{stem}-{n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_recorded_with_slashes() {
        let way: std::path::PathBuf = ["..", "raw", "DSCF1234.RAF"].iter().collect();
        assert_eq!(with_slashes(&way).unwrap(), "../raw/DSCF1234.RAF");
    }

    #[test]
    fn an_exported_copy_has_the_name_of_its_photo_or_that_name_and_a_number() {
        assert!(is_export_of("DSCF1234", "DSCF1234.jpg"));
        assert!(is_export_of("DSCF1234", "dscf1234.TIF"));
        assert!(is_export_of("DSCF1234", "DSCF1234_01.jpg"));
        assert!(!is_export_of("DSCF1234", "DSCF12345.jpg"));
        assert!(!is_export_of("DSCF1234", "DSCF1234_.jpg"));
        assert!(!is_export_of("DSCF1234", "DSCF1234_web.jpg"));
        assert!(!is_export_of("DSCF1234", "DSCF123.jpg"));
    }

    #[test]
    fn a_raw_file_is_recorded_in_its_folder_and_keeps_its_own_name() {
        assert_eq!(in_raw_dir("DSCF1234.RAF"), "raw/DSCF1234.RAF");
        assert_eq!(file_part("raw/DSCF1234.RAF"), "DSCF1234.RAF");
        assert_eq!(file_part("DSCF1234.JPG"), "DSCF1234.JPG");
        assert_eq!(
            numbered(&in_raw_dir("DSCF1234.RAF"), 2),
            "raw/DSCF1234-2.RAF"
        );
    }

    #[test]
    fn accepts_ordinary_names() {
        for name in ["Concert Paris", "Été 2026", "a.b", "Noël (famille)"] {
            validate_album_name(name).unwrap();
        }
    }

    #[test]
    fn refuses_names_that_are_not_portable() {
        for name in [
            "",
            ".hidden",
            "trailing.",
            "trailing ",
            " leading",
            "a/b",
            "a\\b",
            "a:b",
            "a*b",
            "a?b",
            "a\"b",
            "a<b",
            "a>b",
            "a|b",
            "a\nb",
        ] {
            assert!(validate_album_name(name).is_err(), "{name:?} was accepted");
        }
    }

    #[test]
    fn splits_and_numbers() {
        assert_eq!(split_extension("DSCF1234.RAF"), ("DSCF1234", Some("RAF")));
        assert_eq!(split_extension("README"), ("README", None));
        assert_eq!(split_extension(".hidden"), (".hidden", None));
        assert_eq!(numbered("DSCF1234.RAF", 2), "DSCF1234-2.RAF");
        assert_eq!(numbered("README", 3), "README-3");
    }
}
