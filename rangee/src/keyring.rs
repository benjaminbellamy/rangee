//! The keys of the accounts photos are published to, kept in the keyring
//! of the system: the one of the session outside a sandbox, a file of
//! rangée's own that the system unlocks inside one. Never on the drive of
//! the photos. Every call waits for the keyring, which may ask the user to
//! unlock it: none is to be made from the thread of the window.

use std::future::Future;

use gtk::glib;

const APPLICATION: &str = "fr.benjaminbellamy.rangee";

fn attributes(service: &str) -> [(&'static str, &str); 2] {
    [("application", APPLICATION), ("service", service)]
}

fn waited<T>(doing: impl Future<Output = oo7::Result<T>>) -> Result<T, String> {
    glib::MainContext::new()
        .block_on(doing)
        .map_err(|error| error.to_string())
}

/// The key kept for a service, if any.
pub fn key_of(service: &str) -> Result<Option<String>, String> {
    waited(async {
        let keyring = oo7::Keyring::new().await?;
        keyring.unlock().await?;
        let items = keyring.search_items(&attributes(service)).await?;
        match items.first() {
            Some(item) => {
                let secret = item.secret().await?;
                Ok(Some(
                    String::from_utf8_lossy(secret.as_bytes()).into_owned(),
                ))
            }
            None => Ok(None),
        }
    })
}

/// Keeps the key of a service in place of the one kept before; an empty
/// key only forgets that one.
pub fn keep_key(service: &str, key: &str) -> Result<(), String> {
    waited(async {
        let keyring = oo7::Keyring::new().await?;
        keyring.unlock().await?;
        if key.is_empty() {
            return keyring.delete(&attributes(service)).await;
        }
        let label = format!("rangée — {service}");
        keyring
            .create_item(&label, &attributes(service), key, true)
            .await
    })
}

/// Forgets every key rangée ever kept.
pub fn forget_all() -> Result<(), String> {
    waited(async {
        let keyring = oo7::Keyring::new().await?;
        keyring.unlock().await?;
        keyring.delete(&[("application", APPLICATION)]).await
    })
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
