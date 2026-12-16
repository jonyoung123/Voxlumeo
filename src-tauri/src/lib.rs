//! Voxlumeo native core.
//!
//! Module map (grows phase by phase; see docs/architecture):
//! - `commands`  — thin IPC entry points
//! - `errors`    — user-safe structured errors
//! - `models`    — versioned IPC contracts
//!
//! Planned owners: `audio` (single CPAL capture session), `recognition`,
//! `services` (providers, models, local content), `presentation`
//! (authoritative ProgramState, audience window) and `broadcast`
//! (loopback-only overlay HTTP/SSE server).

pub mod commands;
pub mod errors;
pub mod models;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::app::get_app_info])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
