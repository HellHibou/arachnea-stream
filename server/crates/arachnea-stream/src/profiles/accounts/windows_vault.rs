//! Windows Credential Manager storage, with secrets kept out of command lines.

use anyhow::Result;
use std::{mem::MaybeUninit, ptr::NonNull};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NOT_FOUND},
    Security::Credentials::*,
};

/// Owns a non-null CredReadW allocation until its credential data has been copied.
struct Credential(NonNull<CREDENTIALW>);

impl Drop for Credential {
    fn drop(&mut self) {
        // SAFETY: This guard owns the CredReadW allocation and frees it exactly once.
        unsafe { CredFree(self.0.as_ptr().cast()) };
    }
}

/// Encodes a credential target as a NUL-terminated UTF-16 string.
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

/// Reads one Credential Manager entry.
///
/// # Arguments
/// * `service` - Installation-specific vault namespace.
/// * `account` - Account UUID or the active-account reference.
///
/// # Errors
/// Returns an error if the entry cannot be read, has an invalid buffer, or is not UTF-8.
pub(super) fn read(service: &str, account: &str) -> Result<String> {
    let target = wide(&format!("{service}/{account}"));
    let mut credential = MaybeUninit::<*mut CREDENTIALW>::uninit();
    // SAFETY: The target is NUL terminated and credential is a writable output pointer.
    anyhow::ensure!(
        unsafe {
            CredReadW(
                target.as_ptr(),
                CRED_TYPE_GENERIC,
                0,
                credential.as_mut_ptr(),
            )
        } != 0,
        "Credential Manager read failed"
    );
    // SAFETY: CredReadW initializes the output pointer on success, checked above.
    let credential = unsafe { credential.assume_init() };
    let credential = Credential(
        NonNull::new(credential)
            .ok_or_else(|| anyhow::anyhow!("Credential Manager returned a null credential"))?,
    );
    // SAFETY: The successful read returned a non-null allocation owned by the live guard.
    let entry = unsafe { credential.0.as_ref() };
    let bytes = if entry.CredentialBlobSize == 0 {
        Ok(Vec::new())
    } else if entry.CredentialBlob.is_null() {
        Err(anyhow::anyhow!(
            "Credential Manager returned a null credential blob"
        ))
    } else {
        // SAFETY: The non-null blob points to CredentialBlobSize bytes in the Win32 allocation.
        let blob = unsafe {
            std::slice::from_raw_parts(entry.CredentialBlob, entry.CredentialBlobSize as usize)
        };
        Ok(blob.to_vec())
    };
    drop(credential);
    Ok(String::from_utf8(bytes?)?)
}

/// Writes one user-scoped Credential Manager entry.
///
/// # Arguments
/// * `service` - Installation-specific vault namespace.
/// * `account` - Account UUID or the active-account reference.
/// * `value` - Secret or non-secret reference stored by the OS.
///
/// # Errors
/// Returns a vault error without including the supplied value.
pub(super) fn write(service: &str, account: &str, value: &str) -> Result<()> {
    let mut target = wide(&format!("{service}/{account}"));
    let mut username = wide(account);
    let mut bytes = value.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        UserName: username.as_mut_ptr(),
        CredentialBlobSize: u32::try_from(bytes.len())?,
        CredentialBlob: bytes.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: All buffers outlive this synchronous call and contain valid pointers/lengths.
    anyhow::ensure!(
        unsafe { CredWriteW(&credential, 0) } != 0,
        "Credential Manager write failed"
    );
    Ok(())
}

/// Deletes one credential, accepting an already absent entry.
///
/// # Arguments
/// * `service` - Installation-specific namespace.
/// * `account` - Account UUID or active-account reference.
///
/// # Errors
/// Returns a vault error other than not-found.
pub(super) fn delete(service: &str, account: &str) -> Result<()> {
    let target = wide(&format!("{service}/{account}"));
    // SAFETY: The target is NUL terminated and lives through both OS calls.
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        anyhow::ensure!(
            unsafe { GetLastError() } == ERROR_NOT_FOUND,
            "Credential Manager delete failed"
        );
    }
    Ok(())
}
