// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

use oxendock::cloud::authentication::{
    credential_store_status, delete_secret, has_secret, read_secret, store_secret,
};
use uuid::Uuid;

struct CredentialCleanup(String);

impl Drop for CredentialCleanup {
    fn drop(&mut self) {
        let _ = delete_secret(&self.0);
    }
}

#[test]
fn credential_lifecycle_stores_reads_replaces_and_deletes_secret() {
    let (store_name, available) = credential_store_status();
    if !available {
        eprintln!(
            "Skipping credential lifecycle integration test: {store_name} is unavailable in this process context. Run under an interactive desktop logon session to exercise actual secret read/write/replace/delete behavior."
        );
        return;
    }

    // CredReadW can succeed for a missing target even when CredWriteW cannot
    // persist credentials in this process's logon context. Probe the operation
    // the lifecycle test actually requires before running its assertions.
    let probe_target = format!("OxenDock/Test/Probe/{}", Uuid::new_v4());
    if let Err(error) = store_secret(&probe_target, "test-probe", "disposable-probe") {
        let _ = delete_secret(&probe_target);
        if error.contains("1312") {
            eprintln!(
                "Skipping credential lifecycle integration test: Windows CredWriteW reports ERROR_NO_SUCH_LOGON_SESSION (1312). Run under an interactive desktop logon session to exercise actual secret read/write/replace/delete behavior."
            );
            return;
        }
        panic!("credential-store write probe failed unexpectedly: {error}");
    }
    delete_secret(&probe_target).expect("credential-store write probe should be removable");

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
