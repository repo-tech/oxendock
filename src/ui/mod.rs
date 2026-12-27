//! User interface layer.
//!
//! Rendering only. The UI reads application state and emits commands; it never
//! performs blocking backend work.

pub mod cloud_hub;
pub mod components;
pub mod containers;
pub mod dashboard;
pub mod images;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod topbar;
pub mod volumes;

pub use cloud_hub::render_cloud_hub;
pub use containers::render_containers;
pub use dashboard::render_dashboard;
pub use images::render_images;
pub use settings::render_settings;
pub use sidebar::render_sidebar;
pub use topbar::render_topbar;
pub use volumes::render_volumes;
