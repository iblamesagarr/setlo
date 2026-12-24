use crate::check::parse_image_dimensions;
use crate::compile::CompileState;
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use serde::Serialize;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 15 * 1024 * 1024;
const MAX_ARCHIVE_FILE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_ZIP_BYTES: u64 = 100 * 1024 * 1024;
const IGNORED_DIRS: &[&str] = &[".git", "node_modules", ".setlo-cache"];

pub struct ProjectState(pub Mutex<Option<PathBuf>>);

impl Default for ProjectState {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub name: String,
    pub path: String,
    pub entries: Vec<FileNode>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub kind: FileKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<FileNode>>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Dir,
    File,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub path: String,
    pub line: u32,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImagePreviewData {
    pub path: String,
    pub mime_type: String,
    pub data_base64: String,
    pub width_px: Option<u32>,
    pub height_px: Option<u32>,
    pub file_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceSummary {
    pub files_changed: usize,
    pub replacements: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileStamp {
    pub path: String,
    pub exists: bool,
    pub modified_ms: u64,
    pub size_bytes: u64,
}

fn display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\")
        .unwrap_or(&raw)
        .to_string()
}

pub fn normalize_relative_path(rel_path: &str) -> Result<PathBuf, String> {
    if rel_path.trim().is_empty() {
        return Err("File path cannot be empty.".to_string());
    }

    let unified = rel_path.replace('\\', "/");
    let candidate = Path::new(&unified);
    if candidate.is_absolute() {
        return Err("Absolute paths are not allowed.".to_string());
    }

    let mut clean = PathBuf::new();
    for component in candidate.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("Path escapes the project folder.".to_string());
            }
        }
    }

    if clean.as_os_str().is_empty() {
        return Err("File path cannot refer to the project root.".to_string());
    }

    Ok(clean)
}

pub fn resolve_within_root(canonical_root: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let clean = normalize_relative_path(rel_path)?;
    let joined = canonical_root.join(&clean);

    if joined.exists() {
        let resolved = fs::canonicalize(&joined)
            .map_err(|err| format!("Could not resolve path '{rel_path}': {err}"))?;
        if !resolved.starts_with(canonical_root) {
            return Err("Path escapes the project folder.".to_string());
        }
        return Ok(resolved);
    }

    let parent = joined
        .parent()
        .ok_or_else(|| "Invalid target path.".to_string())?;
    let resolved_parent = fs::canonicalize(parent)
        .map_err(|err| format!("Parent folder does not exist: {err}"))?;
    if !resolved_parent.starts_with(canonical_root) {
        return Err("Path escapes the project folder.".to_string());
    }
    let file_name = joined
        .file_name()
        .ok_or_else(|| "Invalid file name.".to_string())?;
    Ok(resolved_parent.join(file_name))
}

pub fn should_ignore_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

fn to_posix_rel(root: &Path, path: &Path) -> Result<String, String> {
    let rel = path
        .strip_prefix(root)
        .map_err(|_| "Path is outside project root.".to_string())?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Ok(parts.join("/"))
}

pub fn build_tree(canonical_root: &Path, current: &Path) -> Result<Vec<FileNode>, String> {
    let read_dir =
        fs::read_dir(current).map_err(|err| format!("Could not read folder: {err}"))?;

    let mut nodes = Vec::new();
    for entry_result in read_dir {
        let entry = entry_result.map_err(|err| format!("Could not read entry: {err}"))?;
        let file_type = entry
            .file_type()
            .map_err(|err| format!("Could not inspect entry: {err}"))?;

        if file_type.is_symlink() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().into_owned();
        let entry_path = entry.path();
        let rel = to_posix_rel(canonical_root, &entry_path)?;

        if file_type.is_dir() {
            if should_ignore_dir(&name) {
                continue;
            }
            let children = build_tree(canonical_root, &entry_path)?;
            nodes.push(FileNode {
                name,
                path: rel,
                kind: FileKind::Dir,
                children: Some(children),
            });
        } else if file_type.is_file() {
            nodes.push(FileNode {
                name,
                path: rel,
                kind: FileKind::File,
                children: None,
            });
        }
    }

    nodes.sort_by(|a, b| match (a.kind, b.kind) {
        (FileKind::Dir, FileKind::File) => std::cmp::Ordering::Less,
        (FileKind::File, FileKind::Dir) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(nodes)
}

pub fn read_utf8_file(canonical_root: &Path, rel_path: &str) -> Result<FileContent, String> {
    let target = resolve_within_root(canonical_root, rel_path)?;
    let meta = fs::metadata(&target).map_err(|err| format!("Could not inspect file: {err}"))?;

    if !meta.is_file() {
        return Err("Selected path is not a file.".to_string());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err("File is too large to open in the editor (limit is 5 MB).".to_string());
    }

    let bytes = fs::read(&target).map_err(|err| format!("Could not read file: {err}"))?;
    let content = String::from_utf8(bytes)
        .map_err(|_| "This file is not valid UTF-8 text and cannot be edited here.".to_string())?;
    let normalized = to_posix_rel(canonical_root, &target)?;

    Ok(FileContent {
        path: normalized,
        content,
    })
}

pub fn write_utf8_atomic(
    canonical_root: &Path,
    rel_path: &str,
    content: &str,
) -> Result<(), String> {
    let target = resolve_within_root(canonical_root, rel_path)?;
    let parent = target
        .parent()
        .ok_or_else(|| "Invalid destination path.".to_string())?;
    let file_name = target
        .file_name()
        .ok_or_else(|| "Invalid file name.".to_string())?
        .to_string_lossy();

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_path = parent.join(format!(".{file_name}.{}.{stamp}.setlo-tmp", std::process::id()));

    let write_result = (|| -> Result<(), String> {
        let mut temp_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|err| format!("Could not create temp file for save: {err}"))?;
        temp_file
            .write_all(content.as_bytes())
            .map_err(|err| format!("Could not write file data: {err}"))?;
        temp_file
            .sync_all()
            .map_err(|err| format!("Could not flush file to disk: {err}"))?;
        drop(temp_file);

        fs::rename(&temp_path, &target)
            .map_err(|err| format!("Could not replace file during save: {err}"))?;
        Ok(())
    })();

    if write_result.is_err() && temp_path.exists() {
        let _ = fs::remove_file(&temp_path);
    }

    write_result
}

fn get_active_root(state: &State<'_, ProjectState>) -> Result<PathBuf, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?;
    guard
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())
}

#[tauri::command]
pub fn open_project(
    folder_path: String,
    state: State<'_, ProjectState>,
) -> Result<ProjectInfo, String> {
    let canonical = fs::canonicalize(&folder_path)
        .map_err(|err| format!("Could not open folder '{folder_path}': {err}"))?;
    if !canonical.is_dir() {
        return Err("Selected path is not a folder.".to_string());
    }

    let entries = build_tree(&canonical, &canonical)?;
    let name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path(&canonical));

    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?;
    *guard = Some(canonical.clone());

    Ok(ProjectInfo {
        name,
        path: display_path(&canonical),
        entries,
    })
}

#[tauri::command]
pub fn list_project_tree(state: State<'_, ProjectState>) -> Result<Vec<FileNode>, String> {
    let root = get_active_root(&state)?;
    build_tree(&root, &root)
}

#[tauri::command]
pub fn read_project_file(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<FileContent, String> {
    let root = get_active_root(&state)?;
    read_utf8_file(&root, &rel_path)
}

#[tauri::command]
pub fn write_project_file(
    rel_path: String,
    content: String,
    state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = get_active_root(&state)?;
    write_utf8_atomic(&root, &rel_path, &content)
}

pub fn create_utf8_file(
    canonical_root: &Path,
    rel_path: &str,
    initial_content: &str,
) -> Result<FileContent, String> {
    let clean = normalize_relative_path(rel_path)?;
    let joined = canonical_root.join(&clean);
    if joined.exists() {
        return Err(format!("File '{}' already exists.", clean.to_string_lossy()));
    }
    if let Some(parent) = joined.parent() {
        if !parent.exists() {
            // Verify closest existing ancestor is inside project root before creating dirs.
            let mut ancestor = parent;
            while !ancestor.exists() {
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| "Invalid parent folder.".to_string())?;
            }
            let canon_ancestor = fs::canonicalize(ancestor)
                .map_err(|err| format!("Could not resolve parent folder: {err}"))?;
            if !canon_ancestor.starts_with(canonical_root) {
                return Err("Path escapes the project folder.".to_string());
            }
            fs::create_dir_all(parent)
                .map_err(|err| format!("Could not create folder: {err}"))?;
        }
    }
    let target = resolve_within_root(canonical_root, rel_path)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|err| format!("Could not create file: {err}"))?;
    file.write_all(initial_content.as_bytes())
        .map_err(|err| format!("Could not write initial content: {err}"))?;
    file.sync_all()
        .map_err(|err| format!("Could not flush file: {err}"))?;
    let normalized = to_posix_rel(canonical_root, &target)?;
    Ok(FileContent {
        path: normalized,
        content: initial_content.to_string(),
    })
}

#[tauri::command]
pub fn create_project_file(
    rel_path: String,
    initial_content: Option<String>,
    state: State<'_, ProjectState>,
) -> Result<FileContent, String> {
    let root = get_active_root(&state)?;
    create_utf8_file(&root, &rel_path, initial_content.as_deref().unwrap_or(""))
}

pub fn rename_file_within_root(
    canonical_root: &Path,
    old_rel: &str,
    new_rel: &str,
) -> Result<String, String> {
    let src = resolve_within_root(canonical_root, old_rel)?;
    if !src.is_file() {
        return Err("Only files can be renamed.".to_string());
    }
    let clean_new = normalize_relative_path(new_rel)?;
    let dst = canonical_root.join(&clean_new);
    if dst.exists() {
        return Err(format!("'{}' already exists.", clean_new.to_string_lossy()));
    }
    if let Some(parent) = dst.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Could not create target folder: {err}"))?;
        }
    }
    let resolved_dst = resolve_within_root(canonical_root, new_rel)?;
    fs::rename(&src, &resolved_dst).map_err(|err| format!("Could not rename file: {err}"))?;
    to_posix_rel(canonical_root, &resolved_dst)
}

#[tauri::command]
pub fn rename_project_file(
    old_rel: String,
    new_rel: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = get_active_root(&state)?;
    rename_file_within_root(&root, &old_rel, &new_rel)
}

pub fn delete_file_within_root(canonical_root: &Path, rel_path: &str) -> Result<(), String> {
    let target = resolve_within_root(canonical_root, rel_path)?;
    if !target.is_file() {
        return Err("Only individual files can be deleted.".to_string());
    }
    fs::remove_file(&target).map_err(|err| format!("Could not delete file: {err}"))
}

#[tauri::command]
pub fn delete_project_file(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = get_active_root(&state)?;
    delete_file_within_root(&root, &rel_path)
}

#[tauri::command]
pub fn import_project_asset(
    source_path: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = get_active_root(&state)?;
    let src = PathBuf::from(&source_path);
    if !src.is_file() {
        return Err("Selected source item is not a file.".to_string());
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| "Selected file has no valid name.".to_string())?
        .to_string_lossy()
        .into_owned();
    let dst = resolve_within_root(&root, &file_name)?;
    if dst.exists() {
        return Err(format!("A file named '{file_name}' already exists in this project."));
    }
    fs::copy(&src, &dst).map_err(|err| format!("Could not import file: {err}"))?;
    to_posix_rel(&root, &dst)
}

fn collect_search_matches(
    root: &Path,
    current: &Path,
    needle: &str,
    case_sensitive: bool,
    out: &mut Vec<SearchMatch>,
) {
    if out.len() >= 150 {
        return;
    }
    let Ok(rd) = fs::read_dir(current) else {
        return;
    };
    for entry in rd.flatten() {
        if out.len() >= 150 {
            break;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if ft.is_dir() {
            if !should_ignore_dir(&name) {
                collect_search_matches(root, &path, needle, case_sensitive, out);
            }
        } else if ft.is_file() {
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(".tex")
                || lower.ends_with(".bib")
                || lower.ends_with(".sty")
                || lower.ends_with(".cls")
                || lower.ends_with(".md")
                || lower.ends_with(".txt"))
            {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(rel) = to_posix_rel(root, &path) else {
                continue;
            };
            for (idx, line) in content.lines().enumerate() {
                if out.len() >= 150 {
                    break;
                }
                let matched = if case_sensitive {
                    line.contains(needle)
                } else {
                    line.to_lowercase().contains(needle)
                };
                if matched {
                    let preview: String = line.trim().chars().take(120).collect();
                    out.push(SearchMatch {
                        path: rel.clone(),
                        line: (idx + 1) as u32,
                        preview,
                    });
                }
            }
        }
    }
}

pub fn search_in_project(
    canonical_root: &Path,
    query: &str,
    case_sensitive: bool,
) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let needle = if case_sensitive {
        trimmed.to_string()
    } else {
        trimmed.to_lowercase()
    };
    let mut matches = Vec::new();
    collect_search_matches(canonical_root, canonical_root, &needle, case_sensitive, &mut matches);
    matches
}

#[tauri::command]
pub fn search_project(
    query: String,
    case_sensitive: Option<bool>,
    state: State<'_, ProjectState>,
) -> Result<Vec<SearchMatch>, String> {
    let root = get_active_root(&state)?;
    Ok(search_in_project(&root, &query, case_sensitive.unwrap_or(false)))
}

pub fn should_archive_rel_path(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    !(lower.ends_with(".aux")
        || lower.ends_with(".log")
        || lower.ends_with(".synctex.gz")
        || lower.ends_with(".out")
        || lower.ends_with(".toc")
        || lower.ends_with(".bbl")
        || lower.ends_with(".blg")
        || lower.ends_with(".setlo-tmp"))
}

fn collect_zip_entries(
    root: &Path,
    current: &Path,
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|err| format!("Could not read folder: {err}"))?;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| format!("Could not read entry: {err}"))?;
        let ft = entry
            .file_type()
            .map_err(|err| format!("Could not inspect entry: {err}"))?;
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if ft.is_dir() {
            if !should_ignore_dir(&name) {
                collect_zip_entries(root, &path, writer, options)?;
            }
        } else if ft.is_file() {
            let meta = entry
                .metadata()
                .map_err(|err| format!("Could not stat file: {err}"))?;
            if meta.len() > MAX_ARCHIVE_FILE_BYTES {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|_| "Path outside project root.".to_string())?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if !should_archive_rel_path(&rel) {
                continue;
            }
            let data = fs::read(&path).map_err(|err| format!("Could not read '{rel}': {err}"))?;
            writer
                .start_file(&rel, options)
                .map_err(|err| format!("Zip write error: {err}"))?;
            writer
                .write_all(&data)
                .map_err(|err| format!("Zip data error: {err}"))?;
        }
    }
    Ok(())
}

pub fn zip_project_bytes(canonical_root: &Path) -> Result<Vec<u8>, String> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    collect_zip_entries(canonical_root, canonical_root, &mut writer, options)?;
    let finished = writer
        .finish()
        .map_err(|err| format!("Could not finalize archive: {err}"))?;
    Ok(finished.into_inner())
}

pub fn extract_zip_safely(zip_bytes: &[u8], dest_dir: &Path) -> Result<usize, String> {
    fs::create_dir_all(dest_dir).map_err(|err| format!("Could not create destination: {err}"))?;
    let canonical_dest = fs::canonicalize(dest_dir)
        .map_err(|err| format!("Could not resolve destination: {err}"))?;
    let cursor = Cursor::new(zip_bytes);
    let mut archive =
        ZipArchive::new(cursor).map_err(|err| format!("Archive is invalid: {err}"))?;
    let mut extracted = 0usize;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|err| format!("Could not read zip entry: {err}"))?;
        if file.is_dir() {
            continue;
        }
        let clean_rel = normalize_relative_path(file.name())?;
        let out_path = canonical_dest.join(&clean_rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Could not create folder during extract: {err}"))?;
        }
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|err| format!("Could not extract file: {err}"))?;
        fs::write(&out_path, buf)
            .map_err(|err| format!("Could not write extracted file: {err}"))?;
        extracted += 1;
    }

    Ok(extracted)
}

#[tauri::command]
pub fn export_project_zip(
    dest_path: String,
    state: State<'_, ProjectState>,
) -> Result<usize, String> {
    let root = get_active_root(&state)?;
    if dest_path.trim().is_empty() {
        return Err("Export path cannot be empty.".to_string());
    }
    let bytes = zip_project_bytes(&root)?;
    let len = bytes.len();
    fs::write(&dest_path, bytes).map_err(|err| format!("Could not write zip archive: {err}"))?;
    Ok(len)
}

fn image_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

#[tauri::command]
pub fn read_project_image(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<ImagePreviewData, String> {
    let root = get_active_root(&state)?;
    let target = resolve_within_root(&root, &rel_path)?;
    if !target.is_file() {
        return Err("Selected path is not an image file.".to_string());
    }
    let mime = image_mime_for_path(&target)
        .ok_or_else(|| "Unsupported image format.".to_string())?;
    let meta = fs::metadata(&target).map_err(|err| format!("Could not read image info: {err}"))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("Image is larger than 15 MB and cannot be previewed.".to_string());
    }
    let bytes = fs::read(&target).map_err(|err| format!("Could not read image: {err}"))?;
    let dims = parse_image_dimensions(&bytes);
    let normalized = to_posix_rel(&root, &target)?;
    Ok(ImagePreviewData {
        path: normalized,
        mime_type: mime.to_string(),
        data_base64: BASE64_STANDARD.encode(&bytes),
        width_px: dims.map(|(w, _)| w),
        height_px: dims.map(|(_, h)| h),
        file_bytes: meta.len(),
    })
}

#[tauri::command]
pub fn import_zip_project(
    zip_path: String,
    dest_dir: String,
    state: State<'_, ProjectState>,
) -> Result<ProjectInfo, String> {
    let src_zip = PathBuf::from(&zip_path);
    if !src_zip.is_file() {
        return Err("Selected zip file does not exist.".to_string());
    }
    let meta = fs::metadata(&src_zip).map_err(|err| format!("Could not inspect zip file: {err}"))?;
    if meta.len() > MAX_ZIP_BYTES {
        return Err("Zip archive exceeds 100 MB safety limit.".to_string());
    }
    let zip_bytes = fs::read(&src_zip).map_err(|err| format!("Could not read zip file: {err}"))?;
    let target_dir = PathBuf::from(&dest_dir);
    let extracted = extract_zip_safely(&zip_bytes, &target_dir)?;
    if extracted == 0 {
        return Err("Zip archive contained no files.".to_string());
    }

    // If an Overleaf zip wraps everything inside a single top-level folder, open that folder directly.
    let mut open_root = fs::canonicalize(&target_dir)
        .map_err(|err| format!("Could not resolve extracted folder: {err}"))?;
    if let Ok(rd) = fs::read_dir(&open_root) {
        let items: Vec<_> = rd.flatten().collect();
        if items.len() == 1 && items[0].path().is_dir() {
            if let Ok(inner) = fs::canonicalize(items[0].path()) {
                open_root = inner;
            }
        }
    }

    let entries = build_tree(&open_root, &open_root)?;
    let name = open_root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path(&open_root));

    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?;
    *guard = Some(open_root.clone());

    Ok(ProjectInfo {
        name,
        path: display_path(&open_root),
        entries,
    })
}

pub fn create_folder_within_root(canonical_root: &Path, rel_path: &str) -> Result<String, String> {
    let clean = normalize_relative_path(rel_path)?;
    let joined = canonical_root.join(&clean);
    if joined.exists() {
        return Err(format!("'{}' already exists.", clean.to_string_lossy()));
    }
    let mut ancestor = joined.as_path();
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| "Invalid folder path.".to_string())?;
    }
    let canon_ancestor = fs::canonicalize(ancestor)
        .map_err(|err| format!("Could not resolve parent folder: {err}"))?;
    if !canon_ancestor.starts_with(canonical_root) {
        return Err("Path escapes the project folder.".to_string());
    }
    fs::create_dir_all(&joined).map_err(|err| format!("Could not create folder: {err}"))?;
    let canon = fs::canonicalize(&joined)
        .map_err(|err| format!("Could not resolve new folder: {err}"))?;
    to_posix_rel(canonical_root, &canon)
}

#[tauri::command]
pub fn create_project_folder(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = get_active_root(&state)?;
    create_folder_within_root(&root, &rel_path)
}

pub fn rename_entry_within_root(
    canonical_root: &Path,
    old_rel: &str,
    new_rel: &str,
) -> Result<String, String> {
    let src = resolve_within_root(canonical_root, old_rel)?;
    if src == canonical_root {
        return Err("Cannot rename the project root folder.".to_string());
    }
    let clean_new = normalize_relative_path(new_rel)?;
    let dst = canonical_root.join(&clean_new);
    if dst.exists() {
        return Err(format!("'{}' already exists.", clean_new.to_string_lossy()));
    }
    if let Some(parent) = dst.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Could not create target folder: {err}"))?;
        }
    }
    let resolved_dst = resolve_within_root(canonical_root, new_rel)?;
    fs::rename(&src, &resolved_dst).map_err(|err| format!("Could not rename item: {err}"))?;
    to_posix_rel(canonical_root, &resolved_dst)
}

#[tauri::command]
pub fn rename_project_entry(
    old_rel: String,
    new_rel: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = get_active_root(&state)?;
    rename_entry_within_root(&root, &old_rel, &new_rel)
}

pub fn delete_folder_within_root(canonical_root: &Path, rel_path: &str) -> Result<(), String> {
    let target = resolve_within_root(canonical_root, rel_path)?;
    if target == canonical_root {
        return Err("Cannot delete the project root folder.".to_string());
    }
    if !target.is_dir() {
        return Err("Selected path is not a folder.".to_string());
    }
    fs::remove_dir_all(&target).map_err(|err| format!("Could not delete folder: {err}"))
}

#[tauri::command]
pub fn delete_project_folder(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<(), String> {
    let root = get_active_root(&state)?;
    delete_folder_within_root(&root, &rel_path)
}

#[tauri::command]
pub fn import_asset_bytes(
    target_rel_path: String,
    data_base64: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = get_active_root(&state)?;
    let clean = normalize_relative_path(&target_rel_path)?;
    let bytes = BASE64_STANDARD
        .decode(data_base64.trim())
        .map_err(|err| format!("Invalid dropped file data: {err}"))?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("Dropped file exceeds 15 MB limit.".to_string());
    }

    let joined = root.join(&clean);
    if let Some(parent) = joined.parent() {
        if !parent.exists() {
            let mut ancestor = parent;
            while !ancestor.exists() {
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| "Invalid target folder.".to_string())?;
            }
            let canon_ancestor = fs::canonicalize(ancestor)
                .map_err(|err| format!("Could not resolve parent folder: {err}"))?;
            if !canon_ancestor.starts_with(&root) {
                return Err("Path escapes the project folder.".to_string());
            }
            fs::create_dir_all(parent)
                .map_err(|err| format!("Could not create target folder: {err}"))?;
        }
    }

    let mut target = resolve_within_root(&root, &target_rel_path)?;
    if target.exists() {
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "asset".to_string());
        let ext = target
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let parent = target.parent().unwrap_or(&root);
        let mut idx = 2u32;
        loop {
            let candidate = parent.join(format!("{stem}-{idx}{ext}"));
            if !candidate.exists() {
                target = candidate;
                break;
            }
            idx += 1;
        }
    }
    fs::write(&target, bytes).map_err(|err| format!("Could not save imported asset: {err}"))?;
    to_posix_rel(&root, &target)
}

fn replace_case_insensitive(source: &str, needle: &str, replacement: &str) -> (String, usize) {
    let lower_src = source.to_lowercase();
    let lower_needle = needle.to_lowercase();
    if lower_needle.is_empty() {
        return (source.to_string(), 0);
    }
    let mut out = String::with_capacity(source.len());
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Some(found) = lower_src[pos..].find(&lower_needle) {
        let abs = pos + found;
        let end = abs + lower_needle.len();
        // Guard against byte-boundary mismatches on rare Unicode case-folding lengths.
        if !source.is_char_boundary(abs) || !source.is_char_boundary(end) {
            break;
        }
        out.push_str(&source[pos..abs]);
        out.push_str(replacement);
        pos = end;
        count += 1;
    }
    if count == 0 {
        return (source.to_string(), 0);
    }
    out.push_str(&source[pos..]);
    (out, count)
}

fn collect_and_replace(
    root: &Path,
    current: &Path,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    summary: &mut ReplaceSummary,
) -> Result<(), String> {
    let Ok(rd) = fs::read_dir(current) else {
        return Ok(());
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
                collect_and_replace(root, &path, query, replacement, case_sensitive, summary)?;
            }
        } else if ft.is_file() {
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(".tex")
                || lower.ends_with(".bib")
                || lower.ends_with(".sty")
                || lower.ends_with(".cls")
                || lower.ends_with(".md")
                || lower.ends_with(".txt"))
            {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let (updated, count) = if case_sensitive {
                let c = content.matches(query).count();
                if c == 0 {
                    (content, 0)
                } else {
                    (content.replace(query, replacement), c)
                }
            } else {
                replace_case_insensitive(&content, query, replacement)
            };
            if count > 0 {
                let rel = to_posix_rel(root, &path)?;
                write_utf8_atomic(root, &rel, &updated)?;
                summary.files_changed += 1;
                summary.replacements += count;
            }
        }
    }
    Ok(())
}

pub fn replace_matches_in_project(
    canonical_root: &Path,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> Result<ReplaceSummary, String> {
    let mut summary = ReplaceSummary {
        files_changed: 0,
        replacements: 0,
    };
    if query.is_empty() {
        return Ok(summary);
    }
    collect_and_replace(
        canonical_root,
        canonical_root,
        query,
        replacement,
        case_sensitive,
        &mut summary,
    )?;
    Ok(summary)
}

#[tauri::command]
pub fn replace_in_project(
    query: String,
    replacement: String,
    case_sensitive: Option<bool>,
    state: State<'_, ProjectState>,
) -> Result<ReplaceSummary, String> {
    let root = get_active_root(&state)?;
    replace_matches_in_project(&root, &query, &replacement, case_sensitive.unwrap_or(false))
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'%' && (i == 0 || bytes[i - 1] != b'\\') {
            return &line[..i];
        }
    }
    line
}

fn extract_includes(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in content.lines() {
        let line = strip_comment(raw_line);
        for cmd in ["\\input", "\\include", "\\subfile"] {
            let mut from = 0;
            while let Some(pos) = line[from..].find(cmd) {
                let abs = from + pos + cmd.len();
                let rest = line[abs..].trim_start();
                if let Some(after) = rest.strip_prefix('{') {
                    if let Some(close) = after.find('}') {
                        let arg = after[..close].trim().replace('\\', "/");
                        if !arg.is_empty() {
                            out.push(arg);
                        }
                    }
                }
                from = abs;
            }
        }
    }
    out
}

fn has_documentclass(content: &str) -> bool {
    let cleaned: String = content
        .lines()
        .map(strip_comment)
        .collect::<Vec<_>>()
        .join("\n");
    if cleaned.contains("\\begin{document}") {
        return true;
    }
    if let Some(pos) = cleaned.find("\\documentclass") {
        let rest = cleaned[pos + "\\documentclass".len()..].trim_start();
        return rest.starts_with('[') || rest.starts_with('{');
    }
    false
}

fn collect_tex_map(root: &Path, current: &Path, out: &mut Vec<(String, String)>) {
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
                collect_tex_map(root, &path, out);
            }
        } else if ft.is_file() && name.to_ascii_lowercase().ends_with(".tex") {
            if let (Ok(rel), Ok(content)) = (to_posix_rel(root, &path), fs::read_to_string(&path)) {
                out.push((rel, content));
            }
        }
    }
}

pub fn find_root_tex_for(canonical_root: &Path, target_rel: &str) -> Option<String> {
    let target_norm = target_rel.replace('\\', "/");
    let target_no_ext = target_norm
        .strip_suffix(".tex")
        .or_else(|| target_norm.strip_suffix(".TEX"))
        .unwrap_or(&target_norm);
    let mut files = Vec::new();
    collect_tex_map(canonical_root, canonical_root, &mut files);
    // If target itself is standalone, it is its own root.
    if let Some((_, content)) = files.iter().find(|(p, _)| p.eq_ignore_ascii_case(&target_norm)) {
        if has_documentclass(content) {
            return Some(target_norm);
        }
    }
    // Build direct inclusion edges from \documentclass files -> included paths.
    let mut roots: Vec<(String, Vec<String>)> = Vec::new();
    for (rel, content) in &files {
        if has_documentclass(content) {
            roots.push((rel.clone(), extract_includes(content)));
        }
    }
    // Direct match first.
    for (root_path, includes) in &roots {
        for inc in includes {
            let inc_no_ext = inc.strip_suffix(".tex").unwrap_or(inc);
            let resolved_sibling = Path::new(root_path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| format!("{}/{}", p.to_string_lossy().replace('\\', "/"), inc_no_ext));
            if inc_no_ext.eq_ignore_ascii_case(target_no_ext)
                || resolved_sibling
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(target_no_ext))
            {
                return Some(root_path.clone());
            }
        }
    }
    // Fallback: recursive lookup through intermediate chapter files.
    for (root_path, includes) in &roots {
        let mut queue = includes.clone();
        let mut visited = std::collections::HashSet::new();
        while let Some(inc) = queue.pop() {
            let inc_no_ext = inc.strip_suffix(".tex").unwrap_or(&inc).to_string();
            if !visited.insert(inc_no_ext.to_ascii_lowercase()) {
                continue;
            }
            if inc_no_ext.eq_ignore_ascii_case(target_no_ext) {
                return Some(root_path.clone());
            }
            if let Some((_, mid_content)) = files.iter().find(|(p, _)| {
                let p_no_ext = p.strip_suffix(".tex").unwrap_or(p);
                p_no_ext.eq_ignore_ascii_case(&inc_no_ext)
            }) {
                queue.extend(extract_includes(mid_content));
            }
        }
    }
    // Prefer main.tex if present, else first standalone root.
    if let Some((main, _)) = roots.iter().find(|(p, _)| p.eq_ignore_ascii_case("main.tex")) {
        return Some(main.clone());
    }
    roots.into_iter().map(|(p, _)| p).next()
}

#[tauri::command]
pub fn detect_root_tex(
    rel_path: String,
    state: State<'_, ProjectState>,
) -> Result<Option<String>, String> {
    let root = get_active_root(&state)?;
    Ok(find_root_tex_for(&root, &rel_path))
}

#[tauri::command]
pub fn get_file_mtimes(
    rel_paths: Vec<String>,
    state: State<'_, ProjectState>,
) -> Result<Vec<FileStamp>, String> {
    let root = get_active_root(&state)?;
    let mut stamps = Vec::with_capacity(rel_paths.len());
    for rel in rel_paths {
        if let Ok(resolved) = resolve_within_root(&root, &rel) {
            if let Ok(meta) = fs::metadata(&resolved) {
                let modified_ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                stamps.push(FileStamp {
                    path: rel,
                    exists: true,
                    modified_ms,
                    size_bytes: meta.len(),
                });
                continue;
            }
        }
        stamps.push(FileStamp {
            path: rel,
            exists: false,
            modified_ms: 0,
            size_bytes: 0,
        });
    }
    Ok(stamps)
}

#[tauri::command]
pub fn export_submission_bundle(
    dest_path: String,
    check_summary_text: String,
    include_pdf: bool,
    pdf_file_name: Option<String>,
    project_state: State<'_, ProjectState>,
    compile_state: State<'_, CompileState>,
) -> Result<usize, String> {
    let root = get_active_root(&project_state)?;
    if dest_path.trim().is_empty() {
        return Err("Export destination path cannot be empty.".to_string());
    }
    // Re-pack clean source files plus optional compiled PDF and Submission Check summary.
    let source_zip = zip_project_bytes(&root)?;
    let mut reader = zip::ZipArchive::new(Cursor::new(source_zip))
        .map_err(|err| format!("Could not read clean source archive: {err}"))?;

    let mut out_cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out_cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..reader.len() {
            let mut file = reader
                .by_index(i)
                .map_err(|err| format!("Zip read error: {err}"))?;
            let name = file.name().to_string();
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut buf)
                .map_err(|err| format!("Zip read data error: {err}"))?;
            writer
                .start_file(format!("source/{name}"), opts)
                .map_err(|err| format!("Zip write error: {err}"))?;
            writer
                .write_all(&buf)
                .map_err(|err| format!("Zip write data error: {err}"))?;
        }
        writer
            .start_file("SUBMISSION_CHECK.txt", opts)
            .map_err(|err| format!("Zip write error: {err}"))?;
        writer
            .write_all(check_summary_text.as_bytes())
            .map_err(|err| format!("Zip write data error: {err}"))?;

        if include_pdf {
            if let Some(pdf_bytes) = compile_state.get_last_pdf() {
                let name = pdf_file_name
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| "submission.pdf".to_string());
                writer
                    .start_file(name, opts)
                    .map_err(|err| format!("Zip write error: {err}"))?;
                writer
                    .write_all(&pdf_bytes)
                    .map_err(|err| format!("Zip write data error: {err}"))?;
            }
        }
        writer
            .finish()
            .map_err(|err| format!("Could not finalize submission bundle: {err}"))?;
    }

    let bytes = out_cursor.into_inner();
    let len = bytes.len();
    fs::write(&dest_path, bytes)
        .map_err(|err| format!("Could not write submission bundle: {err}"))?;
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_temp_root(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "setlo_project_test_{label}_{}_{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::canonicalize(dir).expect("canonical temp dir")
    }

    #[test]
    fn rejects_empty_absolute_and_parent_traversal_paths() {
        assert!(normalize_relative_path("").is_err());
        assert!(normalize_relative_path("   ").is_err());
        assert!(normalize_relative_path("../secret.tex").is_err());
        assert!(normalize_relative_path("chapters/../../secret.tex").is_err());
        assert!(normalize_relative_path("/etc/passwd").is_err());
        assert!(normalize_relative_path(r"C:\Windows\win.ini").is_err());
        assert!(normalize_relative_path(".").is_err());
    }

    #[test]
    fn accepts_nested_relative_paths_and_normalizes_separators() {
        let normalized = normalize_relative_path(r"chapters\intro.tex").expect("valid path");
        assert_eq!(normalized, PathBuf::from("chapters").join("intro.tex"));
    }

    #[test]
    fn builds_sorted_tree_and_skips_ignored_dirs() {
        let root = make_temp_root("tree");
        fs::create_dir_all(root.join(".git")).expect("create .git");
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main").expect("write HEAD");
        fs::create_dir_all(root.join("sections")).expect("create sections");
        fs::write(root.join("sections/intro.tex"), "\\section{Intro}").expect("write intro");
        fs::write(root.join("zeta.tex"), "").expect("write zeta");
        fs::write(root.join("alpha.bib"), "").expect("write alpha");

        let tree = build_tree(&root, &root).expect("build tree");
        let names: Vec<&str> = tree.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["sections", "alpha.bib", "zeta.tex"]);
        assert_eq!(tree[0].kind, FileKind::Dir);
        assert_eq!(tree[0].children.as_ref().expect("children")[0].path, "sections/intro.tex");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn writes_atomically_and_reads_back_utf8() {
        let root = make_temp_root("rw");
        fs::write(root.join("main.tex"), "hello").expect("seed main.tex");

        write_utf8_atomic(&root, "main.tex", "\\documentclass{article}\n").expect("write");
        let read = read_utf8_file(&root, "main.tex").expect("read");
        assert_eq!(read.path, "main.tex");
        assert_eq!(read.content, "\\documentclass{article}\n");

        // Ensure no leftover temp files remain.
        let names: Vec<String> = fs::read_dir(&root)
            .expect("read_dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["main.tex".to_string()]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_non_utf8_files() {
        let root = make_temp_root("binary");
        fs::write(root.join("bad.bin"), [0xff_u8, 0xfe, 0x00]).expect("write binary");

        let err = read_utf8_file(&root, "bad.bin").expect_err("should reject binary");
        assert!(err.contains("UTF-8"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_only_inside_project_root() {
        let root = make_temp_root("bounds");
        fs::write(root.join("main.tex"), "ok").expect("write");

        let ok = resolve_within_root(&root, "main.tex").expect("inside root");
        assert!(ok.starts_with(&root));
        assert!(resolve_within_root(&root, "../outside.tex").is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_new_nested_file_and_refuses_overwrite() {
        let root = make_temp_root("create");
        let created = create_utf8_file(&root, "chapters/new.tex", "\\section{New}\n").expect("create");
        assert_eq!(created.path, "chapters/new.tex");
        assert!(create_utf8_file(&root, "chapters/new.tex", "dup").is_err());
        assert!(create_utf8_file(&root, "../escape.tex", "bad").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn renames_deletes_and_searches_within_project() {
        let root = make_temp_root("ops");
        create_utf8_file(&root, "draft.tex", "Hello Overleaf world\nSecond line\n").unwrap();
        let renamed = rename_file_within_root(&root, "draft.tex", "chapters/final.tex").unwrap();
        assert_eq!(renamed, "chapters/final.tex");
        assert!(rename_file_within_root(&root, "chapters/final.tex", "../bad.tex").is_err());

        let hits = search_in_project(&root, "overleaf", false);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "chapters/final.tex");
        assert_eq!(hits[0].line, 1);

        assert!(search_in_project(&root, "overleaf", true).is_empty());

        delete_file_within_root(&root, "chapters/final.tex").unwrap();
        assert!(!root.join("chapters/final.tex").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manages_folders_replaces_text_and_detects_non_main_root() {
        let root = make_temp_root("enhanced");
        let created_dir = create_folder_within_root(&root, "chapters").expect("create dir");
        assert_eq!(created_dir, "chapters");

        write_utf8_atomic(&root, "thesis.tex", "\\documentclass{report}\n\\begin{document}\n\\input{chapters/intro}\n\\end{document}\n")
            .expect("write thesis");
        write_utf8_atomic(&root, "chapters/intro.tex", "Old term and old term.")
            .expect("write intro");

        assert_eq!(
            find_root_tex_for(&root, "chapters/intro.tex").as_deref(),
            Some("thesis.tex")
        );

        let replaced = replace_matches_in_project(&root, "old term", "new term", false)
            .expect("replace");
        assert_eq!(replaced.files_changed, 1);
        assert_eq!(replaced.replacements, 2);

        let renamed = rename_entry_within_root(&root, "chapters", "sections")
            .expect("rename folder");
        assert_eq!(renamed, "sections");
        assert!(root.join("sections/intro.tex").is_file());

        delete_folder_within_root(&root, "sections").expect("delete folder");
        assert!(!root.join("sections").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn zips_and_restores_safely_and_blocks_zip_slip() {
        let src = make_temp_root("zip_src");
        let dst = make_temp_root("zip_dst");
        fs::create_dir_all(src.join("sec")).unwrap();
        fs::write(src.join("main.tex"), "\\documentclass{article}").unwrap();
        fs::write(src.join("sec/a.tex"), "hello").unwrap();
        fs::write(src.join("main.log"), "ignored").unwrap();

        let bytes = zip_project_bytes(&src).expect("zip");
        let count = extract_zip_safely(&bytes, &dst).expect("extract");
        assert_eq!(count, 2);
        assert!(dst.join("sec/a.tex").is_file());
        assert!(!dst.join("main.log").exists());

        let mut bad_cur = Cursor::new(Vec::new());
        {
            let mut w = ZipWriter::new(&mut bad_cur);
            w.start_file("../evil.tex", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"nope").unwrap();
            w.finish().unwrap();
        }
        assert!(extract_zip_safely(&bad_cur.into_inner(), &dst).is_err());

        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&dst);
    }
}
