// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! OxenDock desktop entry point.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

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

    let (runtime, event_rx) = Runtime::new()?;
    let command_tx = runtime.command_tx();
    let settings = Settings::load();
    let state = AppState::new(settings);
    let title = format!("{} v{}", constants::APP_NAME, constants::APP_VERSION);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!(
        "../../assets/branding/oxendock-icon-256.png"
    ))
    .unwrap_or_default();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&title)
            .with_icon(icon)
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
    runtime.shutdown();
    tracing::info!("OxenDock shut down cleanly");
    Ok(())
}
