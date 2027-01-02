//! The keys of the accounts photos are published to, kept in the keyring
//! of the system: the one of the session outside a sandbox, a file of
//! rangée's own that the system unlocks inside one; on macOS, its keychain;
//! on Windows, its credential manager. Never on the drive of the photos.
//! Every call waits for the keyring, which may ask the user to unlock it:
//! none is to be made from the thread of the window.

#[cfg(target_os = "linux")]
#[path = "keyring/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "keyring/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "keyring/windows.rs"]
mod system;

const APPLICATION: &str = "fr.benjaminbellamy.rangee";

/// The key kept for a service, if any.
pub fn key_of(service: &str) -> Result<Option<String>, String> {
    system::key_of(service)
}

/// Keeps the key of a service in place of the one kept before; an empty
/// key only forgets that one.
pub fn keep_key(service: &str, key: &str) -> Result<(), String> {
    system::keep_key(service, key)
}

/// Forgets every key rangée ever kept.
pub fn forget_all() -> Result<(), String> {
    system::forget_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to the keyring of the session: run it under a session of its own"]
    fn a_key_is_kept_replaced_and_forgotten() {
        assert_eq!(key_of("rangee-test"), Ok(None));
        keep_key("rangee-test", "first").unwrap();
        assert_eq!(key_of("rangee-test"), Ok(Some("first".to_string())));
        keep_key("rangee-test", "second").unwrap();
        assert_eq!(key_of("rangee-test"), Ok(Some("second".to_string())));
        assert_eq!(key_of("another"), Ok(None));
        keep_key("rangee-test", "").unwrap();
        assert_eq!(key_of("rangee-test"), Ok(None));
        keep_key("rangee-test", "third").unwrap();
        keep_key("another", "fourth").unwrap();
        forget_all().unwrap();
        assert_eq!(key_of("rangee-test"), Ok(None));
        assert_eq!(key_of("another"), Ok(None));
    }
}
