//! Packs the application's own icons into the program, and compiles its
//! translations to go in it too.

use std::path::Path;
use std::process::Command;

fn main() {
    glib_build_tools::compile_resources(
        &["data", ".."],
        "data/rangee.gresource.xml",
        "rangee.gresource",
    );

    println!("cargo:rerun-if-changed=po");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let catalogues = std::fs::read_dir("po").expect("the po folder is read");
    for catalogue in catalogues {
        let path = catalogue.expect("the po folder is read").path();
        if path.extension().is_none_or(|extension| extension != "po") {
            continue;
        }
        let language = path.file_stem().expect("a catalogue has a name");
        let compiled = Path::new(&out).join(language).with_extension("mo");
        let status = Command::new("msgfmt")
            .arg("--check")
            .arg("-o")
            .arg(&compiled)
            .arg(&path)
            .status()
            .expect("msgfmt, of gettext, is needed to compile the translations");
        assert!(status.success(), "msgfmt refused {}", path.display());
    }
}
