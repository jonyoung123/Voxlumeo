use tauri::{AppHandle, Runtime};

use crate::errors::AppResult;
use crate::models::app_info::AppInfo;

/// Application identity and platform, for Settings › About and diagnostics.
#[tauri::command]
pub fn get_app_info<R: Runtime>(app: AppHandle<R>) -> AppResult<AppInfo> {
    let package = app.package_info();
    Ok(AppInfo::current(
        package.name.clone(),
        package.version.to_string(),
    ))
}
