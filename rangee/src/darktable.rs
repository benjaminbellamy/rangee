//! Rendering a photo with darktable, as its edit steps say, through
//! darktable's command line. For Linux, and out of a Flatpak only: from
//! inside one, no program of the computer can be run.

use std::path::Path;
use std::process::Command;

use rangee_core::names::{file_part, split_extension};

const FLATPAK_ID: &str = "org.darktable.Darktable";
const PROGRAM: &str = "darktable-cli";
/// The folder darktable exports to by default, beside the file it exports.
const EXPORT_DIR: &str = "darktable_exported";

/// How to start darktable's command line on this computer: the program
/// itself when it is installed, else the one of darktable's Flatpak.
/// `None` when there is none, or when rangée runs closed in a Flatpak.
pub fn command() -> Option<Vec<String>> {
    if crate::health::sandboxed() {
        return None;
    }
    let program = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    let installed = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(&program).is_file()));
    if installed {
        return Some(vec![PROGRAM.to_string()]);
    }
    let as_flatpak = Command::new("flatpak")
        .args(["info", FLATPAK_ID])
        .output()
        .is_ok_and(|output| output.status.success());
    as_flatpak.then(|| {
        ["flatpak", "run", "--command=darktable-cli", FLATPAK_ID]
            .map(str::to_string)
            .to_vec()
    })
}

/// Where the rendered copy of a file of an album goes, by its place in the
/// album: where darktable would export it, `raw/darktable_exported/DSCF1234.jpg`
/// for `raw/DSCF1234.RAF`.
pub fn export_place(file: &str) -> String {
    let name = file_part(file);
    let folder = &file[..file.len() - name.len()];
    format!("{folder}{EXPORT_DIR}/{}.jpg", split_extension(name).0)
}

/// What darktable's command line is told: the file, the XMP file that
/// holds its edit steps, where to write. It is given folders of its own
/// for its settings and its cache, and no library: the user's darktable,
/// which may be open, is neither read nor written.
pub fn arguments(file: &Path, xmp: &Path, output: &Path, own_dir: &Path) -> Vec<String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    vec![
        text(file),
        text(xmp),
        text(output),
        "--apply-custom-presets".to_string(),
        "false".to_string(),
        "--core".to_string(),
        "--configdir".to_string(),
        text(&own_dir.join("config")),
        "--cachedir".to_string(),
        text(&own_dir.join("cache")),
        "--library".to_string(),
        ":memory:".to_string(),
    ]
}

/// Renders a file with darktable. The program says it succeeded even when
/// it wrote nothing: the copy being there is what tells.
pub fn render(command: &[String], file: &Path, xmp: &Path, output: &Path) -> Result<(), String> {
    let own_dir = gtk::glib::user_cache_dir().join("rangee").join("darktable");
    let folder = output.parent().ok_or("no folder to write to")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let (program, first) = command.split_first().ok_or("no command")?;
    let run = Command::new(program)
        .args(first)
        .args(arguments(file, xmp, output, &own_dir))
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if output.is_file() {
        return Ok(());
    }
    // Its last line is the reason, when it gives one.
    let said = [run.stdout, run.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    let reason = said.lines().rev().find(|line| !line.trim().is_empty());
    Err(reason
        .unwrap_or("darktable wrote nothing")
        .trim()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rendered_copy_goes_where_darktable_would_export_it() {
        assert_eq!(
            export_place("raw/DSCF1234.RAF"),
            "raw/darktable_exported/DSCF1234.jpg"
        );
        assert_eq!(
            export_place("DSCF1234.JPG"),
            "darktable_exported/DSCF1234.jpg"
        );
    }

    #[test]
    fn darktable_is_kept_away_from_the_settings_and_library_of_the_user() {
        let told = arguments(
            Path::new("/d/raw/A.RAF"),
            Path::new("/d/raw/A.RAF.xmp"),
            Path::new("/d/raw/darktable_exported/A.jpg"),
            Path::new("/cache/rangee/darktable"),
        );
        assert_eq!(
            told[..3],
            [
                "/d/raw/A.RAF",
                "/d/raw/A.RAF.xmp",
                "/d/raw/darktable_exported/A.jpg"
            ]
        );
        let after = |option: &str| &told[told.iter().position(|word| word == option).unwrap() + 1];
        let own = |name: &str| Path::new("/cache/rangee/darktable").join(name);
        assert_eq!(Path::new(after("--configdir")), own("config"));
        assert_eq!(Path::new(after("--cachedir")), own("cache"));
        assert_eq!(after("--library"), ":memory:");
        assert!(told.iter().position(|word| word == "--core").unwrap() > 2);
    }
}
