//! Application entry point.
//!
//! Creates a single background Tokio runtime, loads settings, builds the
//! egui/eframe native window, and shuts the runtime down when the window
//! closes. No blocking work is performed on the UI thread.

use eframe::egui;
use oxendock::app::OxenDockApp;
use oxendock::constants;
use oxendock::runtime::Runtime;
use oxendock::state::{AppState, Settings};

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("oxendock=info,warn")),
        )
        .init();

    tracing::info!("starting OxenDock v{}", constants::APP_VERSION);

    // One long-lived runtime owns all background work.
    let (runtime, event_rx) = Runtime::new()?;
    let command_tx = runtime.command_tx();

    // Load persisted settings and build initial application state.
    let settings = Settings::load();
    let state = AppState::new(settings);

    let title = format!("{} v{}", constants::APP_NAME, constants::APP_VERSION);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&title)
            .with_min_inner_size([constants::WINDOW_MIN_WIDTH, constants::WINDOW_MIN_HEIGHT])
            .with_inner_size([
                constants::WINDOW_DEFAULT_WIDTH,
                constants::WINDOW_DEFAULT_HEIGHT,
            ])
            .with_resizable(true),
        ..Default::default()
    };

    let app_builder = move |_cc: &eframe::CreationContext| -> Result<
        Box<dyn eframe::App>,
        Box<dyn std::error::Error + Send + Sync>,
    > {
        let mut app = OxenDockApp::new(state, command_tx, event_rx);
        app.initialize();
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };

    eframe::run_native(&title, options, Box::new(app_builder))
        .map_err(|e| anyhow::anyhow!("eframe error: {e}"))?;

    // Window closed: shut down the runtime and wait for background tasks.
    runtime.shutdown();
    tracing::info!("OxenDock shut down cleanly");
    Ok(())
}
