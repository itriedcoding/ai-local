//! API key storage.
//!
//! On Windows the key lives in the Windows Credential Manager (DPAPI-encrypted,
//! per-user). The key is never written to the settings file, the conversation
//! database, logs, or anything that leaves the machine.

/// Credential Manager target name, stable across versions.
#[cfg(any(windows, test))]
const CREDENTIAL_TARGET: &str = "VlyChat/vly-api-key";
#[cfg(windows)]
const CREDENTIAL_USER: &str = "Vly AI Gateway";

/// Where the fallback store lives on non-Windows builds (development only).
#[cfg(not(windows))]
const FALLBACK_FILE: &str = "credentials-dev.txt";

/// Store (or replace) the API key.
pub fn save(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("The API key is empty.".into());
    }
    imp::save(key)
}

/// Read the stored key. `Ok(None)` means no key has been saved yet.
pub fn load() -> Result<Option<String>, String> {
    let value = imp::load()?;
    Ok(value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty()))
}

/// Remove the stored key. Succeeds when no key was stored.
pub fn delete() -> Result<(), String> {
    imp::delete()
}

/// `vly_••••••••3f9c` – safe to show in the UI.
pub fn mask(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "•".repeat(chars.len().max(6));
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••••••{tail}")
}

#[cfg(windows)]
mod imp {
    use std::ptr;

    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    use super::{CREDENTIAL_TARGET, CREDENTIAL_USER};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error(context: &str) -> String {
        let code = unsafe { GetLastError() };
        format!("{context} failed (Windows error {code}).")
    }

    pub fn save(key: &str) -> Result<(), String> {
        let mut target = wide(CREDENTIAL_TARGET);
        let mut user = wide(CREDENTIAL_USER);
        let mut blob = key.as_bytes().to_vec();

        let mut credential: CREDENTIALW = unsafe { std::mem::zeroed() };
        credential.Type = CRED_TYPE_GENERIC;
        credential.TargetName = target.as_mut_ptr();
        credential.UserName = user.as_mut_ptr();
        credential.CredentialBlob = blob.as_mut_ptr();
        credential.CredentialBlobSize = blob.len() as u32;
        // LOCAL_MACHINE keeps it for this user on this machine only.
        credential.Persist = CRED_PERSIST_LOCAL_MACHINE;

        let ok = unsafe { CredWriteW(&credential, 0) };
        // Do not leave the key lying in our own heap longer than needed.
        for byte in blob.iter_mut() {
            *byte = 0;
        }
        if ok == 0 {
            return Err(last_error("Saving the API key"));
        }
        Ok(())
    }

    pub fn load() -> Result<Option<String>, String> {
        let target = wide(CREDENTIAL_TARGET);
        let mut raw: *mut CREDENTIALW = ptr::null_mut();
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err(format!("Reading the API key failed (Windows error {code})."));
        }
        if raw.is_null() {
            return Ok(None);
        }
        let credential = unsafe { &*raw };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
        };
        let secret = String::from_utf8_lossy(bytes).to_string();
        unsafe { CredFree(raw as *mut core::ffi::c_void) };
        Ok(Some(secret))
    }

    pub fn delete() -> Result<(), String> {
        let target = wide(CREDENTIAL_TARGET);
        let ok = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code == ERROR_NOT_FOUND {
                return Ok(());
            }
            return Err(format!("Removing the API key failed (Windows error {code})."));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::fs;
    use std::path::PathBuf;

    use super::FALLBACK_FILE;

    fn path() -> PathBuf {
        crate::storage::Store::new().root().join(FALLBACK_FILE)
    }

    pub fn save(key: &str) -> Result<(), String> {
        let path = path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&path, key.as_bytes()).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn load() -> Result<Option<String>, String> {
        match fs::read_to_string(path()) {
            Ok(text) => Ok(Some(text)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn delete() -> Result<(), String> {
        match fs::remove_file(path()) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masking_never_reveals_the_middle() {
        let masked = mask("vly_live_abcdefgh1234");
        assert!(masked.starts_with("vly_"));
        assert!(masked.ends_with("1234"));
        assert!(masked.contains('•'));
        assert_eq!(mask("short"), "••••••");
    }

    #[test]
    fn empty_keys_are_rejected() {
        assert!(save("   ").is_err());
    }
}
