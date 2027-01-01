// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Registry authentication profiles with OS-backed secret storage.
//!
//! Profile metadata (registry URL, label, username) is stored in
//! `registries.json` inside OxenDock's per-user config directory.
//! Passwords and tokens are NEVER stored in JSON files and NEVER logged.
//! On Windows, secrets are persisted exclusively in Windows Credential Manager
//! via `advapi32.dll` (`CredWriteW` / `CredReadW` / `CredDeleteW`).
//! Linux uses Secret Service and macOS uses Keychain Services via `keyring`.

use bollard::auth::DockerCredentials;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Registry account profile metadata (contains NO secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryProfile {
    pub id: String,
    pub label: String,
    pub server_address: String,
    pub username: String,
    pub has_saved_credential: bool,
}

impl RegistryProfile {
    pub fn credential_target(&self) -> String {
        format!("OxenDock/Registry/{}", self.server_address.trim())
    }

    pub fn is_docker_hub(&self) -> bool {
        let lower = self.server_address.trim().to_ascii_lowercase();
        lower.is_empty()
            || lower == "docker.io"
            || lower == "index.docker.io"
            || lower == "https://index.docker.io/v1/"
    }

    pub fn canonical_server(&self) -> String {
        if self.is_docker_hub() {
            "https://index.docker.io/v1/".into()
        } else {
            self.server_address.trim().to_string()
        }
    }
}

pub fn profiles_path() -> PathBuf {
    crate::state::settings::Settings::config_dir().join("registries.json")
}

pub fn load_profiles() -> Vec<RegistryProfile> {
    let path = profiles_path();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut profiles: Vec<RegistryProfile> = serde_json::from_str(&content).unwrap_or_default();
    for p in &mut profiles {
        p.has_saved_credential = has_secret(&p.credential_target());
    }
    profiles
}

pub fn save_profiles(profiles: &[RegistryProfile]) -> Result<(), String> {
    let path = profiles_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // Strip transient flag before saving metadata.
    let clean: Vec<RegistryProfile> = profiles
        .iter()
        .cloned()
        .map(|mut p| {
            p.has_saved_credential = false;
            p
        })
        .collect();
    let json = serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())
}

/// Build `bollard::auth::DockerCredentials` by reading the secret from secure OS storage.
pub fn build_credentials(profile: &RegistryProfile) -> Result<DockerCredentials, String> {
    let secret = read_secret(&profile.credential_target())?;
    Ok(DockerCredentials {
        username: Some(profile.username.clone()),
        password: Some(secret),
        serveraddress: Some(profile.canonical_server()),
        ..Default::default()
    })
}

/// Human-readable status of the platform credential store.
pub fn credential_store_status() -> (&'static str, bool) {
    #[cfg(windows)]
    {
        (
            "Windows Credential Manager (native advapi32)",
            win_cred::status().is_ok(),
        )
    }
    #[cfg(target_os = "linux")]
    {
        (
            "Linux Secret Service (keyring)",
            keyring::Entry::store_status().is_ok(),
        )
    }
    #[cfg(target_os = "macos")]
    {
        (
            "macOS Keychain (keyring)",
            keyring::Entry::store_status().is_ok(),
        )
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        ("Unavailable on this platform", false)
    }
}

pub fn store_secret(target: &str, username: &str, secret: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_cred::write(target, username, secret)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let _ = username;
        keyring_entry(target)?
            .set_password(secret)
            .map_err(|e| format!("Failed to store credential securely: {e}"))
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (target, username, secret);
        Err("OS credential storage is unavailable on this platform.".into())
    }
}

pub fn read_secret(target: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        win_cred::read(target)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        keyring_entry(target)?.get_password().map_err(|e| match e {
            keyring::Error::NoEntry => {
                "No saved credential found in the OS credential store.".to_string()
            }
            other => format!("Failed to read credential from the OS credential store: {other}"),
        })
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = target;
        Err("OS credential storage is unavailable on this platform.".into())
    }
}

pub fn delete_secret(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_cred::delete(target)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        match keyring_entry(target)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!(
                "Failed to delete credential from the OS credential store: {e}"
            )),
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = target;
        Err("OS credential storage is unavailable on this platform.".into())
    }
}

pub fn has_secret(target: &str) -> bool {
    #[cfg(windows)]
    {
        win_cred::exists(target)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        match keyring_entry(target) {
            Ok(entry) => match entry.get_secret() {
                Ok(mut secret) => {
                    secret.fill(0);
                    true
                }
                Err(keyring::Error::NoEntry) => false,
                Err(error) => {
                    tracing::warn!(%error, "Unable to check whether a credential is saved");
                    false
                }
            },
            Err(error) => {
                tracing::warn!(%error, "Unable to check whether a credential is saved");
                false
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = target;
        false
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn keyring_entry(target: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("OxenDock", target)
        .map_err(|e| format!("Failed to access the OS credential store: {e}"))
}

#[cfg(windows)]
mod win_cred {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
    const ERROR_NOT_FOUND: i32 = 1168;

    #[repr(C)]
    struct FileTime {
        low_date_time: u32,
        high_date_time: u32,
    }

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        cred_type: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut core::ffi::c_void,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
        fn CredReadW(
            target_name: *const u16,
            cred_type: u32,
            flags: u32,
            credential: *mut *mut CredentialW,
        ) -> i32;
        fn CredDeleteW(target_name: *const u16, cred_type: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut core::ffi::c_void);
    }

    /// Probe the current logon session without creating or modifying credentials.
    pub fn status() -> Result<(), String> {
        let target_w = wide_null("OxenDock/.__credential_store_status_probe__");
        let mut credential = ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) };
        if ok != 0 {
            if !credential.is_null() {
                unsafe { CredFree(credential as *mut core::ffi::c_void) };
            }
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_NOT_FOUND) {
            Ok(())
        } else {
            Err(format!(
                "Windows Credential Manager is unavailable: {error}"
            ))
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn write(target: &str, username: &str, secret: &str) -> Result<(), String> {
        let mut target_w = wide_null(target);
        let mut user_w = wide_null(username);
        let mut blob = secret.as_bytes().to_vec();
        let cred = CredentialW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target_w.as_mut_ptr(),
            comment: ptr::null_mut(),
            last_written: FileTime {
                low_date_time: 0,
                high_date_time: 0,
            },
            credential_blob_size: blob.len() as u32,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: ptr::null_mut(),
            target_alias: ptr::null_mut(),
            user_name: user_w.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&cred, 0) };
        // Zero secret buffer promptly.
        blob.fill(0);
        if ok == 0 {
            Err(format!(
                "Failed to write credential to Windows Credential Manager: {}",
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(())
        }
    }

    pub fn read(target: &str) -> Result<String, String> {
        let target_w = wide_null(target);
        let mut ptr_cred: *mut CredentialW = ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr_cred) };
        if ok == 0 || ptr_cred.is_null() {
            return Err("No saved credential found in Windows Credential Manager.".into());
        }
        let result = unsafe {
            let cred = &*ptr_cred;
            if cred.credential_blob.is_null() || cred.credential_blob_size == 0 {
                Ok(String::new())
            } else {
                let slice = std::slice::from_raw_parts(
                    cred.credential_blob,
                    cred.credential_blob_size as usize,
                );
                String::from_utf8(slice.to_vec())
                    .map_err(|_| "Stored credential is not valid UTF-8.".to_string())
            }
        };
        unsafe { CredFree(ptr_cred as *mut core::ffi::c_void) };
        result
    }

    pub fn exists(target: &str) -> bool {
        let target_w = wide_null(target);
        let mut ptr_cred: *mut CredentialW = ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr_cred) };
        if ok != 0 && !ptr_cred.is_null() {
            unsafe { CredFree(ptr_cred as *mut core::ffi::c_void) };
            true
        } else {
            false
        }
    }

    pub fn delete(target: &str) -> Result<(), String> {
        let target_w = wide_null(target);
        let ok = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            // ERROR_NOT_FOUND (1168) is safe to treat as already deleted.
            if err.raw_os_error() == Some(1168) {
                return Ok(());
            }
            Err(format!(
                "Failed to delete credential from Windows Credential Manager: {err}"
            ))
        } else {
            Ok(())
        }
    }
}
