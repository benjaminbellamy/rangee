//! The health of drives and memory cards, as the system tells it.

use std::path::Path;

#[cfg(target_os = "linux")]
#[path = "health/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "health/macos.rs"]
mod system;

pub use system::{card_identity, card_name, full_report, read, read_whole_card};

/// Whether rangée runs closed in a Flatpak, from where no program can be
/// run as administrator.
pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Whether reports can be made that need the administrator: nothing can be
/// run that way from inside a Flatpak, and rangée does not know how on macOS
/// yet.
pub fn can_ask_administrator() -> bool {
    cfg!(target_os = "linux") && !sandboxed()
}

/// Why a full report could not be had.
// On macOS no report is asked for yet.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub enum NoReport {
    /// `root` is not on a disk of this computer.
    NoDisk,
    /// smartmontools is not installed.
    NoSmartctl,
    /// The password was not given, or was refused.
    NotAllowed,
    Failed(String),
}

const BY_SIZE: &str = "size-";

/// Whether the reports in this folder may be of several cards of one size,
/// none of which gives a number.
pub fn shares_its_name(reports: &Path) -> bool {
    reports
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(BY_SIZE))
}

/// What can be part of the name of a folder, whatever the system.
fn plain(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

/// The name of a plain folder used as a card.
fn folder_name(root: &Path) -> String {
    let folder = root.file_name().map(|name| name.to_string_lossy());
    format!("folder-{}", plain(&folder.unwrap_or_default()))
}

/// What reading a whole card gave.
// On macOS no report is asked for yet.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Debug)]
pub struct WholeRead {
    pub bytes: u64,
    /// The size of the card.
    pub total: u64,
    pub seconds: f64,
    /// What the reading program complained of: the parts it could not read.
    pub errors: String,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_without_a_number_shares_its_reports_with_those_of_its_size() {
        assert!(shares_its_name(Path::new("cards/size-493113344")));
        assert!(!shares_its_name(Path::new("cards/uuid-AB12-CD34")));
    }
}
