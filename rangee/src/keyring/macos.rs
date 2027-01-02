use security_framework::base::Error;
use security_framework::item::{ItemClass, ItemSearchOptions};
use security_framework::passwords::{
    PasswordOptions, delete_generic_password, generic_password, set_generic_password_options,
};

use super::APPLICATION;

/// `errSecItemNotFound`: the keychain holds nothing of that name.
const NOT_FOUND: i32 = -25300;

/// What was asked for, or nothing when the keychain has none of it.
fn if_there<T>(answer: Result<T, Error>) -> Result<Option<T>, String> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn key_of(service: &str) -> Result<Option<String>, String> {
    let wanted = PasswordOptions::new_generic_password(APPLICATION, service);
    let key = if_there(generic_password(wanted))?;
    Ok(key.map(|key| String::from_utf8_lossy(&key).into_owned()))
}

pub fn keep_key(service: &str, key: &str) -> Result<(), String> {
    if key.is_empty() {
        return if_there(delete_generic_password(APPLICATION, service)).map(drop);
    }
    let mut kept = PasswordOptions::new_generic_password(APPLICATION, service);
    kept.set_label(&format!("rangée — {service}"));
    set_generic_password_options(key.as_bytes(), kept).map_err(|error| error.to_string())
}

pub fn forget_all() -> Result<(), String> {
    let mut ours = ItemSearchOptions::new();
    ours.class(ItemClass::generic_password())
        .service(APPLICATION);
    // Some keychains only delete one at a time.
    while if_there(ours.delete())?.is_some() {}
    Ok(())
}
