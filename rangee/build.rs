//! Packs the application's own icons into the program.

fn main() {
    glib_build_tools::compile_resources(&["data"], "data/rangee.gresource.xml", "rangee.gresource");
}
