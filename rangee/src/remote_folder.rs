//! Listing the folders of a network share with one question to its server.

use std::path::Path;

use gtk::gio;
use gtk::prelude::*;
use rangee_core::folder_db::FolderFile;

const ASKED: &str = "standard::name,standard::type,standard::size,time::modified";

/// The files of a network folder, or `None` for a folder of this computer,
/// which is listed as well by its path. `None` too when the server does not
/// answer: listing the folder by its path then tells why.
pub fn files_of(folder: &Path) -> Option<Vec<FolderFile>> {
    let folder = gio::File::for_path(folder);
    if folder.is_native() {
        return None;
    }
    listed(&folder).ok()
}

fn listed(folder: &gio::File) -> Result<Vec<FolderFile>, gtk::glib::Error> {
    let links = gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS;
    let mut files = Vec::new();
    for info in folder.enumerate_children(ASKED, links, gio::Cancellable::NONE)? {
        let info = info?;
        if info.file_type() == gio::FileType::Regular {
            files.push(FolderFile {
                name: info.name().into_os_string(),
                size: info.size() as u64,
                modified: info.attribute_uint64("time::modified") as i64,
            });
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::UNIX_EPOCH;

    use super::*;

    #[test]
    fn a_listing_tells_the_size_and_the_time_of_files_and_leaves_the_rest_out() {
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("A.JPG");
        fs::write(&photo, "photo").unwrap();
        fs::create_dir(dir.path().join("raw")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&photo, dir.path().join("B.JPG")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&photo, dir.path().join("B.JPG")).unwrap();

        let files = listed(&gio::File::for_path(dir.path())).unwrap();

        let modified = fs::metadata(&photo).unwrap().modified().unwrap();
        let photo = FolderFile {
            name: "A.JPG".into(),
            size: 5,
            modified: modified.duration_since(UNIX_EPOCH).unwrap().as_secs() as i64,
        };
        assert_eq!(files, [photo]);
        assert_eq!(files_of(dir.path()), None);
    }
}
