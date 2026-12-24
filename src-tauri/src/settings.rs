use crate::compile::fnv1a_64;
use crate::project::ProjectState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

const MAX_RECENT_PROJECTS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    pub path: String,
    pub name: String,
    pub last_opened_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastSession {
    pub project_path: Option<String>,
    pub open_tabs: Vec<String>,
    pub active_tab: Option<String>,
    pub zoom: f64,
    pub zoom_mode: String,
    pub layout: String,
    pub theme: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub recent_projects: Vec<RecentProject>,
    pub last_session: Option<LastSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettings {
    pub entry_path: Option<String>,
    pub engine: String,
    pub draft_mode: bool,
    pub auto_compile: bool,
    pub only_cached: bool,
    pub check_profile_id: String,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            entry_path: None,
            engine: "tectonic".to_string(),
            draft_mode: false,
            auto_compile: false,
            only_cached: false,
            check_profile_id: "college_report".to_string(),
        }
    }
}

fn app_settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    fs::create_dir_all(&base)
        .map_err(|err| format!("Could not create app data directory: {err}"))?;
    Ok(base.join("settings.json"))
}

fn project_settings_path(app: &AppHandle, canonical_root: &Path) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    let dir = base.join("projects");
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create project settings directory: {err}"))?;
    let hash = fnv1a_64(&canonical_root.to_string_lossy());
    Ok(dir.join(format!("{hash:016x}.json")))
}

fn read_json_or_default<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<T>(&s).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value)
        .map_err(|err| format!("Could not serialize settings: {err}"))?;
    fs::write(path, json).map_err(|err| format!("Could not write settings: {err}"))
}

pub fn push_recent_project(
    settings: &mut AppSettings,
    path: String,
    name: String,
    timestamp_secs: u64,
) {
    settings
        .recent_projects
        .retain(|item| !item.path.eq_ignore_ascii_case(&path));
    settings.recent_projects.insert(
        0,
        RecentProject {
            path,
            name,
            last_opened_secs: timestamp_secs,
        },
    );
    if settings.recent_projects.len() > MAX_RECENT_PROJECTS {
        settings.recent_projects.truncate(MAX_RECENT_PROJECTS);
    }
}

#[tauri::command]
pub fn load_app_settings(app: AppHandle) -> Result<AppSettings, String> {
    let path = app_settings_path(&app)?;
    Ok(read_json_or_default(&path))
}

#[tauri::command]
pub fn record_recent_project(
    project_path: String,
    project_name: String,
    app: AppHandle,
) -> Result<AppSettings, String> {
    let path = app_settings_path(&app)?;
    let mut settings: AppSettings = read_json_or_default(&path);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    push_recent_project(&mut settings, project_path, project_name, now);
    write_json(&path, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn save_last_session(session: LastSession, app: AppHandle) -> Result<(), String> {
    let path = app_settings_path(&app)?;
    let mut settings: AppSettings = read_json_or_default(&path);
    settings.last_session = Some(session);
    write_json(&path, &settings)
}

#[tauri::command]
pub fn load_project_settings(
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<ProjectSettings, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = project_settings_path(&app, &root)?;
    Ok(read_json_or_default(&path))
}

#[tauri::command]
pub fn save_project_settings(
    settings: ProjectSettings,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = project_settings_path(&app, &root)?;
    write_json(&path, &settings)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryDraft {
    pub rel_path: String,
    pub content: String,
    pub saved_secs: u64,
}

fn drafts_file_path(app: &AppHandle, canonical_root: &Path) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    let dir = base.join("drafts");
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create recovery drafts directory: {err}"))?;
    let hash = fnv1a_64(&canonical_root.to_string_lossy());
    Ok(dir.join(format!("{hash:016x}.json")))
}

#[tauri::command]
pub fn save_recovery_draft(
    rel_path: String,
    content: String,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = drafts_file_path(&app, &root)?;
    let mut drafts: Vec<RecoveryDraft> = read_json_or_default(&path);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    drafts.retain(|d| d.rel_path != rel_path);
    drafts.push(RecoveryDraft {
        rel_path,
        content,
        saved_secs: now,
    });
    write_json(&path, &drafts)
}

#[tauri::command]
pub fn load_recovery_drafts(
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<Vec<RecoveryDraft>, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = drafts_file_path(&app, &root)?;
    Ok(read_json_or_default(&path))
}

#[tauri::command]
pub fn clear_recovery_draft(
    rel_path: String,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = drafts_file_path(&app, &root)?;
    let mut drafts: Vec<RecoveryDraft> = read_json_or_default(&path);
    drafts.retain(|d| d.rel_path != rel_path);
    write_json(&path, &drafts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_and_caps_recent_projects() {
        let mut settings = AppSettings::default();
        for i in 0..15 {
            push_recent_project(
                &mut settings,
                format!("C:\\Projects\\p{i}"),
                format!("p{i}"),
                i as u64,
            );
        }
        assert_eq!(settings.recent_projects.len(), MAX_RECENT_PROJECTS);
        assert_eq!(settings.recent_projects[0].name, "p14");

        // Re-opening p10 moves it to the top without duplicating.
        push_recent_project(
            &mut settings,
            "c:\\projects\\p10".to_string(),
            "p10".to_string(),
            999,
        );
        assert_eq!(settings.recent_projects.len(), MAX_RECENT_PROJECTS);
        assert_eq!(settings.recent_projects[0].name, "p10");
        assert_eq!(settings.recent_projects[0].last_opened_secs, 999);
    }
}
