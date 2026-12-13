#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod backup;
mod calendar_view;
mod database;
mod dialogs;
mod models;
mod notes_view;
mod settings;
mod single_instance;
mod theme;
mod timeline_view;
mod tray;
mod widgets;

use app::DeadlineManagerApp;
use database::{default_db_path, Database};
use models::APP_NAME;
use settings::AppSettings;
use single_instance::SingleInstance;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic;
use std::path::PathBuf;
use tray::{set_windows_app_id, ICON_PNG_BYTES};

fn install_panic_handler(log_path: PathBuf) {
    panic::set_hook(Box::new(move |info| {
        let msg = format!(
            "[{}] Panic: {}\n",
            models::format_iso_seconds(models::now_local()),
            info
        );
        if let Some(parent) = log_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = f.write_all(msg.as_bytes());
        }
    }));
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_PNG_BYTES).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    set_windows_app_id();

    let mut instance = SingleInstance::new(None);
    if !instance.acquire(3.0) {
        return Ok(());
    }
    let show_flag = instance.show_flag();

    let error_log_path = default_db_path()
        .parent()
        .map(|p| p.join("error.log"))
        .unwrap_or_else(|| PathBuf::from("error.log"));
    install_panic_handler(error_log_path);

    let db = Database::open(None).expect("Failed to open SQLite database");
    let settings = AppSettings::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_min_inner_size([640.0, 480.0])
        .with_inner_size([settings.window_width, settings.window_height]);

    if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
        viewport = viewport.with_position([x, y]);
    }
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            Ok(Box::new(DeadlineManagerApp::new(
                cc,
                db,
                settings,
                show_flag,
            )))
        }),
    );

    instance.close();
    result
}
