use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_NOT_FOUND;
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW,
    CredFree, CredReadW, CredWriteW,
};

use super::APPLICATION;

/// A text as the system takes it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The name a key is kept under.
fn name_of(service: &str) -> Vec<u16> {
    wide(&format!("{APPLICATION}/{service}"))
}

/// What the system says of a call: whether it found what was asked for.
fn found(answer: windows_sys::core::BOOL) -> Result<bool, String> {
    if answer != 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
        true => Ok(false),
        false => Err(error.to_string()),
    }
}

pub fn key_of(service: &str) -> Result<Option<String>, String> {
    let mut kept: *mut CREDENTIALW = null_mut();
    // SAFETY: the name ends with a NUL. What is found is given back to the
    // system once its key is copied.
    unsafe {
        if !found(CredReadW(
            name_of(service).as_ptr(),
            CRED_TYPE_GENERIC,
            0,
            &mut kept,
        ))? {
            return Ok(None);
        }
        let key = match (*kept).CredentialBlobSize {
            0 => String::new(),
            length => {
                let bytes = std::slice::from_raw_parts((*kept).CredentialBlob, length as usize);
                String::from_utf8_lossy(bytes).into_owned()
            }
        };
        CredFree(kept.cast());
        Ok(Some(key))
    }
}

pub fn keep_key(service: &str, key: &str) -> Result<(), String> {
    let mut name = name_of(service);
    if key.is_empty() {
        // SAFETY: the name ends with a NUL.
        return found(unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) }).map(drop);
    }
    let mut bytes = key.as_bytes().to_vec();
    let kept = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_mut_ptr(),
        // Of this computer only: it does not follow the user to others.
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: `name` and `bytes` outlive the call, which copies them.
    match unsafe { CredWriteW(&kept, 0) } {
        0 => Err(io::Error::last_os_error().to_string()),
        _ => Ok(()),
    }
}

pub fn forget_all() -> Result<(), String> {
    let ours = wide(&format!("{APPLICATION}/*"));
    let (mut count, mut all): (u32, *mut *mut CREDENTIALW) = (0, null_mut());
    // SAFETY: the system tells how many it found, and each has a name. They
    // are given back to it once deleted.
    unsafe {
        if !found(CredEnumerateW(ours.as_ptr(), 0, &mut count, &mut all))? {
            return Ok(());
        }
        let forgotten = std::slice::from_raw_parts(all, count as usize)
            .iter()
            .try_for_each(|kept| {
                found(CredDeleteW((**kept).TargetName, (**kept).Type, 0)).map(drop)
            });
        CredFree(all.cast());
        forgotten
    }
}
