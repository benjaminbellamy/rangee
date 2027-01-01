//! What only a passphrase opens.

use age::secrecy::SecretString;

use crate::{Error, Result};

/// How hard a passphrase is to guess: as the age tool does, about a second
/// for each try. The same on every computer, for a slow one to be able to
/// open what a fast one sealed.
const WORK: u8 = 18;

/// Encrypts `bytes` so that only this passphrase opens them.
pub fn seal(bytes: &[u8], passphrase: &str) -> Result<Vec<u8>> {
    let mut lock = age::scrypt::Recipient::new(SecretString::from(passphrase.to_string()));
    lock.set_work_factor(WORK);
    age::encrypt(&lock, bytes).map_err(|error| Error::Sealed(error.to_string()))
}

/// The bytes [`seal`] was given. Another passphrase is
/// [`Error::WrongPassphrase`]; what is not sealed, or is damaged,
/// [`Error::Sealed`].
pub fn unseal(sealed: &[u8], passphrase: &str) -> Result<Vec<u8>> {
    let mut opened = age::scrypt::Identity::new(SecretString::from(passphrase.to_string()));
    opened.set_max_work_factor(WORK);
    age::decrypt(&opened, sealed).map_err(|error| match error {
        age::DecryptError::DecryptionFailed
        | age::DecryptError::KeyDecryptionFailed
        | age::DecryptError::NoMatchingKeys => Error::WrongPassphrase,
        _ => Error::Sealed(error.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_passphrase_opens_what_was_sealed() {
        let sealed = seal(b"a secret", "six plain words").unwrap();
        assert!(!sealed.windows(8).any(|part| part == b"a secret"));
        assert_eq!(unseal(&sealed, "six plain words").unwrap(), b"a secret");
        assert!(matches!(
            unseal(&sealed, "six plain word"),
            Err(Error::WrongPassphrase)
        ));
        assert!(matches!(
            unseal(b"a photo", "six plain words"),
            Err(Error::Sealed(_))
        ));
        let mut damaged = sealed;
        *damaged.last_mut().unwrap() ^= 1;
        assert!(unseal(&damaged, "six plain words").is_err());
    }
}
