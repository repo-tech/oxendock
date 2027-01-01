// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! User interface layer.
//!
//! Pure presentation layer. Reads `AppState` and emits typed `Command` values;
//! never performs blocking I/O or Docker API calls directly.

pub mod cloud_hub;
pub mod command_palette;
pub mod components;
pub mod compose;
pub mod containers;
pub mod dashboard;
pub mod diagnostics;
pub mod icons;
pub mod images;
pub mod networks;
pub mod onboarding;
pub mod oxen_ai;
pub mod registries;
pub mod resources;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod topbar;
pub mod volumes;

pub use cloud_hub::render_cloud_hub;
pub use compose::render_compose;
pub use containers::render_containers;
pub use dashboard::render_dashboard;
pub use diagnostics::render_diagnostics;
pub use images::render_images;
pub use networks::render_networks;
pub use registries::render_registries;
pub use resources::render_resources;
pub use settings::render_settings;
pub use sidebar::render_sidebar;
pub use topbar::render_topbar;
pub use volumes::render_volumes;
