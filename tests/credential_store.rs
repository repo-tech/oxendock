#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

use oxendock::cloud::authentication::{delete_secret, has_secret, read_secret, store_secret};
use uuid::Uuid;

struct CredentialCleanup(String);

impl Drop for CredentialCleanup {
    fn drop(&mut self) {
        let _ = delete_secret(&self.0);
    }
}

#[test]
fn credential_lifecycle_stores_reads_replaces_and_deletes_secret() {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Err(error) = keyring::Entry::store_status().as_ref() {
        eprintln!("Skipping credential lifecycle: native credential store unavailable: {error}");
        return;
    }

    let target = format!("OxenDock/Test/{}", Uuid::new_v4());
    let _cleanup = CredentialCleanup(target.clone());

    assert!(!has_secret(&target));
    store_secret(&target, "test-account", "first-test-secret")
        .expect("credential store should accept a test secret");
    assert!(has_secret(&target));
    assert_eq!(read_secret(&target).unwrap(), "first-test-secret");

    store_secret(&target, "test-account", "replacement-test-secret")
        .expect("credential store should replace an existing secret");
    assert_eq!(read_secret(&target).unwrap(), "replacement-test-secret");

    delete_secret(&target).expect("credential should be deleted");
    assert!(!has_secret(&target));
    assert!(read_secret(&target).is_err());
}
