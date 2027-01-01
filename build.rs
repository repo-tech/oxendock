// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "assets/branding/oxendock-icon.ico";
        if std::path::Path::new(icon).is_file() {
            let mut resource = winresource::WindowsResource::new();
            resource.set_icon(icon);
            if let Err(error) = resource.compile() {
                println!("cargo::warning=Could not embed OxenDock icon: {error}");
            }
        }
        println!("cargo:rerun-if-changed={icon}");
    }
}
