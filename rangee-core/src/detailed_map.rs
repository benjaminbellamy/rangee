//! The detailed map of the world, that whoever wants it downloads: too large
//! for those who never look at a map. What it holds is for who draws it.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::Value;

use crate::download::{Site, Told, is_plain};
use crate::{Error, Result, news};

/// Over a slow line.
const PATIENCE: Duration = Duration::from_secs(60 * 60);

/// Downloads the map told by the list at `address` to the file `to`, in
/// place of the one there. False when it was cancelled. `on_bytes` is told
/// how much came, and of how much.
pub fn fetch(
    address: &str,
    identity: &str,
    to: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    let text = news::page(address, identity).map_err(|error| match error {
        Error::News(why) => Error::Map(why),
        other => other,
    })?;
    let told: Value = serde_json::from_str(&text).unwrap_or_default();
    let told = told_in(&told)
        .ok_or_else(|| Error::Map("what the website says cannot be understood".to_string()))?;
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(Error::io(folder))?;
    }
    let mut came = 0;
    let mut on_more = |more| {
        came += more;
        on_bytes(came, told.size);
    };
    Site::of(address, identity, PATIENCE).fetch(&told, to, cancel, &mut on_more, &Error::Map)
}

fn told_in(told: &Value) -> Option<Told<'_>> {
    Some(Told {
        file: told["file"].as_str().filter(|name| is_plain(name))?,
        size: told["size"].as_u64()?,
        sha256: told["sha256"].as_str()?,
    })
}

/// That it is not there is as good.
pub fn delete(map: &Path) -> Result<()> {
    match fs::remove_file(map) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(map)(error)),
        _ => Ok(()),
    }
}
