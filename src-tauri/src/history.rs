use crate::check::count_pdf_pages;
use crate::compile::fnv1a_64;
use crate::project::{should_ignore_dir, write_utf8_atomic, ProjectState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

const MAX_SNAPSHOTS: usize = 25;
const MAX_SNAPSHOT_PDF_BYTES: usize = 15 * 1024 * 1024;
const MAX_DIFF_LINES: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuildSnapshot {
    pub id: String,
    pub timestamp_secs: u64,
    pub entry_path: String,
    pub page_count: u32,
    pub duration_ms: u64,
    pub sources: BTreeMap<String, String>,
    #[serde(default)]
    pub has_pdf: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: String,
    pub timestamp_secs: u64,
    pub entry_path: String,
    pub page_count: u32,
    pub duration_ms: u64,
    pub file_count: usize,
    pub has_pdf: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiffKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub lines: Vec<DiffLine>,
    pub added_count: usize,
    pub removed_count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotComparison {
    pub older_id: String,
    pub newer_id: String,
    pub older_pages: u32,
    pub newer_pages: u32,
    pub page_delta: i32,
    pub files: Vec<FileDiff>,
}

fn history_file_for(app: &AppHandle, canonical_root: &Path) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    let dir = base.join("history");
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create history directory: {err}"))?;
    let hash = fnv1a_64(&canonical_root.to_string_lossy());
    Ok(dir.join(format!("{hash:016x}.json")))
}

fn snapshot_pdf_path(app: &AppHandle, canonical_root: &Path, id: &str) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    let dir = base.join("history");
    fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not create history directory: {err}"))?;
    let safe_id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let hash = fnv1a_64(&canonical_root.to_string_lossy());
    Ok(dir.join(format!("{hash:016x}-{safe_id}.pdf")))
}

fn collect_source_map(root: &Path, current: &Path, map: &mut BTreeMap<String, String>) {
    let Ok(rd) = fs::read_dir(current) else {
        return;
    };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if ft.is_dir() {
            if !should_ignore_dir(&name) {
                collect_source_map(root, &path, map);
            }
        } else if ft.is_file() {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".tex") || lower.ends_with(".bib") || lower.ends_with(".sty") {
                if let (Ok(rel), Ok(content)) = (path.strip_prefix(root), fs::read_to_string(&path)) {
                    let key = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    map.insert(key, content);
                }
            }
        }
    }
}

pub fn load_snapshots_from_file(path: &Path) -> Vec<BuildSnapshot> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_snapshots_to_file(path: &Path, snapshots: &[BuildSnapshot]) -> Result<(), String> {
    let json = serde_json::to_string(snapshots)
        .map_err(|err| format!("Could not serialize snapshots: {err}"))?;
    fs::write(path, json).map_err(|err| format!("Could not save snapshots: {err}"))
}

pub fn record_snapshot(
    app: &AppHandle,
    canonical_root: &Path,
    entry_path: &str,
    pdf_bytes: &[u8],
    duration_ms: u64,
) {
    let Ok(store_path) = history_file_for(app, canonical_root) else {
        return;
    };
    let mut snapshots = load_snapshots_from_file(&store_path);
    let mut sources = BTreeMap::new();
    collect_source_map(canonical_root, canonical_root, &mut sources);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let id = format!("{}-{}", now.as_secs(), now.subsec_millis());
    let page_count = count_pdf_pages(pdf_bytes);
    let mut has_pdf = false;
    if pdf_bytes.len() <= MAX_SNAPSHOT_PDF_BYTES {
        if let Ok(pdf_path) = snapshot_pdf_path(app, canonical_root, &id) {
            if fs::write(&pdf_path, pdf_bytes).is_ok() {
                has_pdf = true;
            }
        }
    }

    snapshots.push(BuildSnapshot {
        id,
        timestamp_secs: now.as_secs(),
        entry_path: entry_path.to_string(),
        page_count,
        duration_ms,
        sources,
        has_pdf,
    });

    if snapshots.len() > MAX_SNAPSHOTS {
        let drop_count = snapshots.len() - MAX_SNAPSHOTS;
        for evicted in snapshots.drain(0..drop_count) {
            if let Ok(old_pdf) = snapshot_pdf_path(app, canonical_root, &evicted.id) {
                let _ = fs::remove_file(old_pdf);
            }
        }
    }

    let _ = save_snapshots_to_file(&store_path, &snapshots);
}

pub fn compute_line_diff(old_text: &str, new_text: &str) -> (Vec<DiffLine>, usize, usize) {
    let old_lines: Vec<&str> = old_text.lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();

    if old_lines == new_lines {
        return (Vec::new(), 0, 0);
    }

    // Fallback to simple block diff when a file is very large.
    if old_lines.len() > MAX_DIFF_LINES || new_lines.len() > MAX_DIFF_LINES {
        let mut lines = Vec::new();
        for l in &old_lines {
            lines.push(DiffLine {
                kind: DiffKind::Removed,
                text: (*l).to_string(),
            });
        }
        for l in &new_lines {
            lines.push(DiffLine {
                kind: DiffKind::Added,
                text: (*l).to_string(),
            });
        }
        return (lines, new_lines.len(), old_lines.len());
    }

    let m = old_lines.len();
    let n = new_lines.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old_lines[i] == new_lines[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    let (mut i, mut j) = (0usize, 0usize);
    while i < m && j < n {
        if old_lines[i] == new_lines[j] {
            out.push(DiffLine {
                kind: DiffKind::Context,
                text: old_lines[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine {
                kind: DiffKind::Removed,
                text: old_lines[i].to_string(),
            });
            removed += 1;
            i += 1;
        } else {
            out.push(DiffLine {
                kind: DiffKind::Added,
                text: new_lines[j].to_string(),
            });
            added += 1;
            j += 1;
        }
    }
    while i < m {
        out.push(DiffLine {
            kind: DiffKind::Removed,
            text: old_lines[i].to_string(),
        });
        removed += 1;
        i += 1;
    }
    while j < n {
        out.push(DiffLine {
            kind: DiffKind::Added,
            text: new_lines[j].to_string(),
        });
        added += 1;
        j += 1;
    }
    (out, added, removed)
}

pub fn compare_two_snapshots(older: &BuildSnapshot, newer: &BuildSnapshot) -> SnapshotComparison {
    let mut all_keys = std::collections::BTreeSet::new();
    for k in older.sources.keys() {
        all_keys.insert(k.clone());
    }
    for k in newer.sources.keys() {
        all_keys.insert(k.clone());
    }

    let mut files = Vec::new();
    for key in all_keys {
        let a = older.sources.get(&key).map(String::as_str).unwrap_or("");
        let b = newer.sources.get(&key).map(String::as_str).unwrap_or("");
        let (lines, added_count, removed_count) = compute_line_diff(a, b);
        if added_count > 0 || removed_count > 0 {
            files.push(FileDiff {
                path: key,
                lines,
                added_count,
                removed_count,
            });
        }
    }

    SnapshotComparison {
        older_id: older.id.clone(),
        newer_id: newer.id.clone(),
        older_pages: older.page_count,
        newer_pages: newer.page_count,
        page_delta: newer.page_count as i32 - older.page_count as i32,
        files,
    }
}

#[tauri::command]
pub fn list_snapshots(
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<Vec<SnapshotSummary>, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = history_file_for(&app, &root)?;
    let mut list: Vec<SnapshotSummary> = load_snapshots_from_file(&path)
        .into_iter()
        .map(|s| SnapshotSummary {
            id: s.id,
            timestamp_secs: s.timestamp_secs,
            entry_path: s.entry_path,
            page_count: s.page_count,
            duration_ms: s.duration_ms,
            file_count: s.sources.len(),
            has_pdf: s.has_pdf,
        })
        .collect();
    list.reverse(); // Newest first
    Ok(list)
}

#[tauri::command]
pub fn compare_snapshots(
    older_id: String,
    newer_id: String,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<SnapshotComparison, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = history_file_for(&app, &root)?;
    let snapshots = load_snapshots_from_file(&path);
    let older = snapshots
        .iter()
        .find(|s| s.id == older_id)
        .ok_or_else(|| "Older snapshot not found.".to_string())?;
    let newer = snapshots
        .iter()
        .find(|s| s.id == newer_id)
        .ok_or_else(|| "Newer snapshot not found.".to_string())?;
    Ok(compare_two_snapshots(older, newer))
}

#[tauri::command]
pub fn restore_snapshot(
    snapshot_id: String,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<usize, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let path = history_file_for(&app, &root)?;
    let snapshots = load_snapshots_from_file(&path);
    let snap = snapshots
        .iter()
        .find(|s| s.id == snapshot_id)
        .ok_or_else(|| "Snapshot not found.".to_string())?;

    let mut restored = 0usize;
    for (rel_path, content) in &snap.sources {
        write_utf8_atomic(&root, rel_path, content)?;
        restored += 1;
    }
    Ok(restored)
}

#[tauri::command]
pub fn read_snapshot_pdf(
    snapshot_id: String,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<Response, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let pdf_path = snapshot_pdf_path(&app, &root, &snapshot_id)?;
    let bytes = fs::read(&pdf_path)
        .map_err(|err| format!("Snapshot PDF is not available: {err}"))?;
    Ok(Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_accurate_line_diff_and_page_delta() {
        let mut s1 = BTreeMap::new();
        s1.insert("main.tex".to_string(), "line A\nline B\nline C\n".to_string());
        let mut s2 = BTreeMap::new();
        s2.insert("main.tex".to_string(), "line A\nline B edited\nline C\nline D\n".to_string());

        let older = BuildSnapshot {
            id: "1".to_string(),
            timestamp_secs: 100,
            entry_path: "main.tex".to_string(),
            page_count: 2,
            duration_ms: 500,
            sources: s1,
            has_pdf: false,
        };
        let newer = BuildSnapshot {
            id: "2".to_string(),
            timestamp_secs: 200,
            entry_path: "main.tex".to_string(),
            page_count: 3,
            duration_ms: 480,
            sources: s2,
            has_pdf: false,
        };

        let cmp = compare_two_snapshots(&older, &newer);
        assert_eq!(cmp.page_delta, 1);
        assert_eq!(cmp.files.len(), 1);
        assert_eq!(cmp.files[0].added_count, 2);
        assert_eq!(cmp.files[0].removed_count, 1);
    }
}
