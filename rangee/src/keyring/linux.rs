use std::future::Future;

use gtk::glib;

use super::APPLICATION;

fn attributes(service: &str) -> [(&'static str, &str); 2] {
    [("application", APPLICATION), ("service", service)]
}

fn waited<T>(doing: impl Future<Output = oo7::Result<T>>) -> Result<T, String> {
    glib::MainContext::new()
        .block_on(doing)
        .map_err(|error| error.to_string())
}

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

pub fn forget_all() -> Result<(), String> {
    waited(async {
        let keyring = oo7::Keyring::new().await?;
        keyring.unlock().await?;
        keyring.delete(&[("application", APPLICATION)]).await
    })
}
