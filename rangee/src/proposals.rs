//! What an AI assistant proposes to change, handed over to the window by a
//! file, and what became of it, handed back the same way. The assistant has
//! rangée of its own, which only looks: the window alone writes, once the
//! user agreed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gtk::glib;
use serde_json::{Value, json};

const ASKED: &str = "asked";
const SAID: &str = "said";

/// A proposal that waits for the user.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub id: String,
    /// The drive the assistant looked at.
    pub root: PathBuf,
    /// As [`rangee_core::assistant::proposed`] reads them.
    pub changes: Value,
}

/// The folder where they are handed over.
pub struct Desk(PathBuf);

impl Desk {
    pub fn new() -> Desk {
        Desk(glib::user_data_dir().join("rangee").join("assistant"))
    }

    fn path(&self, id: &str, kind: &str) -> PathBuf {
        self.0.join(format!("{id}.{kind}"))
    }

    fn write(&self, id: &str, kind: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;
        // Whole at once: the other side may look at any time.
        let temporary = self.path(id, "tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, self.path(id, kind))
    }

    /// Hands a proposal over, and tells the name to ask about it.
    pub fn propose(&self, root: &Path, changes: &Value) -> io::Result<String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_err(io::Error::other)?;
        let id = format!("{}-{}", now.as_millis(), std::process::id());
        let whole = json!({"root": root, "changes": changes});
        self.write(&id, ASKED, &whole.to_string())?;
        Ok(id)
    }

    /// Those that wait, the first one first.
    pub fn waiting(&self) -> io::Result<Vec<Waiting>> {
        let mut found = Vec::new();
        for id in self.of_kind(ASKED)? {
            let text = fs::read_to_string(self.path(&id, ASKED))?;
            let whole: Value = serde_json::from_str(&text)?;
            found.push(Waiting {
                id,
                root: PathBuf::from(whole["root"].as_str().unwrap_or_default()),
                changes: whole["changes"].clone(),
            });
        }
        Ok(found)
    }

    fn of_kind(&self, kind: &str) -> io::Result<Vec<String>> {
        let entries = match fs::read_dir(&self.0) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(&format!(".{kind}")) {
                found.push(id.to_string());
            }
        }
        found.sort();
        Ok(found)
    }

    /// Tells the assistant what became of a proposal.
    pub fn say(&self, id: &str, words: &str) -> io::Result<()> {
        self.write(id, SAID, words)?;
        fs::remove_file(self.path(id, ASKED))
    }

    /// What became of a proposal, waited for this long. `None` when the user
    /// has not answered yet.
    pub fn outcome(&self, id: &str, wait: Duration) -> io::Result<Option<String>> {
        // Given by an assistant: only a name of ours leads to a file.
        let ours = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-');
        let none = || io::Error::other(format!("there is no proposal {id:?}"));
        if !ours {
            return Err(none());
        }
        let until = SystemTime::now() + wait;
        loop {
            match fs::read_to_string(self.path(id, SAID)) {
                Ok(words) => {
                    fs::remove_file(self.path(id, SAID))?;
                    return Ok(Some(words));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            // Told just before the question is taken away, never after.
            if !self.path(id, ASKED).exists() && !self.path(id, SAID).exists() {
                return Err(none());
            }
            if SystemTime::now() >= until {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Takes a proposal back.
    pub fn withdraw(&self, id: &str) -> io::Result<()> {
        fs::remove_file(self.path(id, ASKED))
    }

    /// Clears what was left when rangée closed: nobody waits for it still.
    pub fn clear(&self) -> io::Result<()> {
        for kind in [ASKED, SAID] {
            for id in self.of_kind(kind)? {
                fs::remove_file(self.path(&id, kind))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposal_is_handed_over_and_its_outcome_handed_back_once() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Desk(dir.path().join("assistant"));
        assert_eq!(desk.waiting().unwrap(), []);
        let changes = json!([{"photo": "a/b", "hearts": 5}]);
        let id = desk.propose(Path::new("/drive"), &changes).unwrap();
        let waiting = desk.waiting().unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!((&waiting[0].id, &waiting[0].changes), (&id, &changes));
        assert_eq!(waiting[0].root, Path::new("/drive"));
        assert_eq!(desk.outcome(&id, Duration::ZERO).unwrap(), None);

        desk.say(&id, "done").unwrap();
        assert_eq!(desk.waiting().unwrap(), []);
        let told = desk.outcome(&id, Duration::ZERO).unwrap();
        assert_eq!(told.as_deref(), Some("done"));
        for unknown in [id.as_str(), "", "../settings"] {
            assert!(desk.outcome(unknown, Duration::ZERO).is_err(), "{unknown}");
        }

        desk.propose(Path::new("/drive"), &changes).unwrap();
        desk.clear().unwrap();
        assert_eq!(desk.waiting().unwrap(), []);
    }
}
