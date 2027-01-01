//! Tells the tests whether the portraits are there: they show real people,
//! and are not in the repository.

use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(portraits)");
    let faces = Path::new("tests/faces");
    // A folder that is not there, once watched, would rebuild everything
    // each time: the one above tells when it comes.
    let watched = if faces.is_dir() {
        "tests/faces"
    } else {
        "tests"
    };
    println!("cargo::rerun-if-changed={watched}");
    let all = ["DSCF3792.jpg", "DSCF3822.jpg", "DSCF3851.jpg"];
    let there = |name: &str| faces.join(name).is_file();
    if all.into_iter().all(there) {
        println!("cargo::rustc-cfg=portraits");
    }
}
