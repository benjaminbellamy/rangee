//! Tasks stopped by quitting that are to start again at the next launch.
//! They are written on the working drive they belong to, so that nothing
//! about its photos stays on the computer.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rangee_core::albums::Change;
use serde_json::{Value, json};

/// A part of an import: the album it names, when it names one, its files,
/// and what is to be said of its photos (a title, a caption, keywords).
pub type Part = (Option<String>, Vec<PathBuf>, Change);

/// A task to start again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfinished {
    Import {
        source: PathBuf,
        /// A camera card: only its `DCIM` folder is read.
        card: bool,
        /// Whether its files were to be deleted from the origin afterwards.
        delete_after: bool,
        batches: Vec<Part>,
    },
    Verify {
        /// Relative paths of the albums to verify.
        albums: Vec<String>,
    },
    Bring {
        /// The other drive the photos come from.
        from: PathBuf,
        /// The names of the albums; `None` is the photos filed by day.
        albums: Vec<Option<String>>,
    },
}

fn file(root: &Path) -> PathBuf {
    root.join(".rangee").join("unfinished")
}

// A path that is not Unicode is written approximately: its file is then not
// found again, and is left for the next import.
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn to_text(tasks: &[Unfinished]) -> String {
    let tasks: Vec<Value> = tasks
        .iter()
        .map(|task| match task {
            Unfinished::Import {
                source,
                card,
                delete_after,
                batches,
            } => json!({
                "task": "import",
                "source": text(source),
                "card": card,
                "delete_after": delete_after,
                "batches": batches
                    .iter()
                    .map(|(album, files, said)| json!({
                        "album": album,
                        "files": files.iter().map(|file| text(file)).collect::<Vec<_>>(),
                        "title": said.title,
                        "caption": said.caption,
                        "keywords": said.add_keywords,
                    }))
                    .collect::<Vec<_>>(),
            }),
            Unfinished::Verify { albums } => json!({"task": "verify", "albums": albums}),
            Unfinished::Bring { from, albums } => json!({
                "task": "bring",
                "from": text(from),
                "albums": albums,
            }),
        })
        .collect();
    Value::Array(tasks).to_string()
}

/// The tasks a text holds; `None` when it is not one `to_text` wrote.
pub fn from_text(text: &str) -> Option<Vec<Unfinished>> {
    let strings = |value: &Value| -> Option<Vec<String>> {
        value
            .as_array()?
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect()
    };
    let value: Value = serde_json::from_str(text).ok()?;
    value
        .as_array()?
        .iter()
        .map(|task| match task.get("task")?.as_str()? {
            "import" => Some(Unfinished::Import {
                source: PathBuf::from(task.get("source")?.as_str()?),
                card: task.get("card")?.as_bool()?,
                delete_after: task.get("delete_after")?.as_bool()?,
                batches: task
                    .get("batches")?
                    .as_array()?
                    .iter()
                    .map(|batch| {
                        let album = match batch.get("album")? {
                            Value::Null => None,
                            name => Some(name.as_str()?.to_string()),
                        };
                        let files = strings(batch.get("files")?)?;
                        // Absent from the files written before imports
                        // could say anything of their photos.
                        let said = |key: &str| match batch.get(key) {
                            None | Some(Value::Null) => Some(None),
                            Some(value) => Some(Some(value.as_str()?.to_string())),
                        };
                        let said = Change {
                            title: said("title")?,
                            caption: said("caption")?,
                            add_keywords: match batch.get("keywords") {
                                None => Vec::new(),
                                Some(words) => strings(words)?,
                            },
                            ..Change::default()
                        };
                        Some((album, files.into_iter().map(PathBuf::from).collect(), said))
                    })
                    .collect::<Option<_>>()?,
            }),
            "verify" => Some(Unfinished::Verify {
                albums: strings(task.get("albums")?)?,
            }),
            "bring" => Some(Unfinished::Bring {
                from: PathBuf::from(task.get("from")?.as_str()?),
                albums: task
                    .get("albums")?
                    .as_array()?
                    .iter()
                    .map(|name| match name {
                        Value::Null => Some(None),
                        name => Some(Some(name.as_str()?.to_string())),
                    })
                    .collect::<Option<_>>()?,
            }),
            _ => None,
        })
        .collect()
}

/// Writes the tasks of a drive to start again; none removes the file.
pub fn save(root: &Path, tasks: &[Unfinished]) -> io::Result<()> {
    let file = file(root);
    if tasks.is_empty() {
        return match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    fs::write(file, to_text(tasks))
}

/// The tasks of a drive to start again.
pub fn read(root: &Path) -> io::Result<Vec<Unfinished>> {
    let file = file(root);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    from_text(&text).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: not understood", file.display()),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks() -> Vec<Unfinished> {
        vec![
            Unfinished::Import {
                source: PathBuf::from("/media/card \"B\""),
                card: true,
                delete_after: false,
                batches: vec![
                    (
                        Some("Concert\tParis".to_string()),
                        vec![
                            PathBuf::from("/media/card/DCIM/100_FUJI/DSCF0001.JPG"),
                            PathBuf::from("/media/card/DCIM/100_FUJI/DSCF0001.RAF"),
                        ],
                        Change {
                            title: Some("On \"tour\"".to_string()),
                            add_keywords: vec!["tour".to_string(), "band".to_string()],
                            ..Change::default()
                        },
                    ),
                    (
                        None,
                        vec![PathBuf::from("/media/card/DCIM/a\nb.JPG")],
                        Change::default(),
                    ),
                ],
            },
            Unfinished::Verify {
                albums: vec!["2026/2026-06 Concert Paris".to_string()],
            },
            Unfinished::Bring {
                from: PathBuf::from("/home/ann/Pictures/trip"),
                albums: vec![Some("Tour".to_string()), None],
            },
        ]
    }

    #[test]
    fn unfinished_tasks_survive_their_text() {
        assert_eq!(from_text(&to_text(&tasks())), Some(tasks()));
        assert_eq!(from_text(&to_text(&[])), Some(Vec::new()));
        for other in [
            "",
            "{}",
            "[{\"task\": \"dance\"}]",
            "[{\"task\": \"verify\"}]",
        ] {
            assert_eq!(from_text(other), None, "{other:?}");
        }
    }

    #[test]
    fn an_import_kept_before_it_could_say_anything_is_still_read() {
        let old = r#"[{"task": "import", "source": "/media/card", "card": true,
            "delete_after": false,
            "batches": [{"album": "Tour", "files": ["/media/card/DCIM/a.JPG"]}]}]"#;
        assert_eq!(
            from_text(old),
            Some(vec![Unfinished::Import {
                source: PathBuf::from("/media/card"),
                card: true,
                delete_after: false,
                batches: vec![(
                    Some("Tour".to_string()),
                    vec![PathBuf::from("/media/card/DCIM/a.JPG")],
                    Change::default(),
                )],
            }])
        );
    }

    #[test]
    fn unfinished_tasks_are_kept_on_their_drive_until_none_is_left() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".rangee")).unwrap();
        assert_eq!(read(dir.path()).unwrap(), Vec::new());

        save(dir.path(), &tasks()).unwrap();
        assert_eq!(read(dir.path()).unwrap(), tasks());

        save(dir.path(), &[]).unwrap();
        assert!(!dir.path().join(".rangee/unfinished").exists());
        assert_eq!(read(dir.path()).unwrap(), Vec::new());
    }
}
