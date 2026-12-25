pub mod ats;
pub mod compat;
pub mod compile;
pub mod latex_helpers;
pub mod logparse;
pub mod platform;
pub mod project;
pub mod settings;
pub mod synctex;

use std::fs;
use std::path::PathBuf;

/// Returns Setlo's OS-standard app data directory (`%APPDATA%\app.setlo.desktop` on Windows).
pub fn app_data_dir() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| "Could not locate OS application data directory.".to_string())?;
    let dir = base.join("app.setlo.desktop");
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create app data directory: {err}"))?;
    Ok(dir)
}
