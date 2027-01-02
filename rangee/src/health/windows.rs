//! Windows tells little of a drive to a program without rights: only the names
//! of cards so far.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use rangee_core::disk::{DiskKind, disk_of};
use rangee_core::health::Health;

use super::{NoReport, WholeRead, folder_name, plain};

const NOT_YET: &str = "not written for Windows yet";

pub fn full_report(_root: &Path) -> Result<String, NoReport> {
    Err(NoReport::Failed(NOT_YET.to_string()))
}

pub fn read_whole_card(
    _root: &Path,
    _cancel: &AtomicBool,
    _progress: &mut dyn FnMut(u64, u64),
) -> Result<WholeRead, NoReport> {
    Err(NoReport::Failed(NOT_YET.to_string()))
}

/// A name for the memory card that holds `root`, the same each time that
/// card is plugged in: its reports are filed under it. A plain folder used
/// as a card goes by its own name.
pub fn card_name(root: &Path) -> Result<String, String> {
    let disk = disk_of(root).map_err(|error| format!("{}: {error}", root.display()))?;
    Ok(match disk.kind {
        DiskKind::External => format!("uuid-{}", plain(&disk.id)),
        _ => folder_name(root),
    })
}

pub fn card_identity(_root: &Path) -> Option<(String, String)> {
    None
}

pub fn read(_root: &Path) -> Result<Option<Health>, String> {
    Ok(None)
}
