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

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        give_icon();
    }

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

/// Puts the icon in the program itself, where Windows looks for it.
fn give_icon() {
    let list = "../packaging/windows/rangee.rc";
    println!("cargo:rerun-if-changed=../packaging/windows");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let compiled = Path::new(&out).join("icon.o");
    let windres = match cfg!(windows) {
        true => "windres",
        false => "x86_64-w64-mingw32-windres",
    };
    let status = Command::new(windres)
        .args(["--include-dir", "../packaging/windows", list, "-o"])
        .arg(&compiled)
        .status()
        .expect("windres, of binutils, is needed to give the program its icon");
    assert!(status.success(), "windres refused {list}");
    println!("cargo:rustc-link-arg-bins={}", compiled.display());
}
