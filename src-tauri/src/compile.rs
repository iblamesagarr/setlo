use crate::compat::build_compat_stage;
use crate::history::record_snapshot;
use crate::logparse::{parse_log_cards, LogCard};
use crate::platform;
use crate::project::{normalize_relative_path, resolve_within_root, ProjectState};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};

const DEFAULT_TIMEOUT_SECS: u64 = 120;
const POLL_INTERVAL_MS: u64 = 60;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CompilerEngine {
    Tectonic,
    Latexmk,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompilerAvailability {
    pub tectonic_available: bool,
    pub tectonic_path: Option<String>,
    pub latexmk_available: bool,
    pub latexmk_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompilePass {
    pub label: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompileOutcome {
    pub ok: bool,
    pub cancelled: bool,
    pub timed_out: bool,
    pub engine: CompilerEngine,
    pub entry_path: String,
    pub duration_ms: u64,
    pub has_pdf: bool,
    pub pdf_bytes_len: usize,
    pub synctex_path: Option<String>,
    pub log: String,
    pub error: Option<String>,
    pub diagnostics: Vec<LogCard>,
    pub passes: Vec<CompilePass>,
    pub compat_notes: Vec<String>,
}

#[derive(Default)]
struct CompileStore {
    last_pdf: Option<Vec<u8>>,
    last_synctex: Option<PathBuf>,
    last_entry: Option<String>,
    active_cancel: Option<Arc<AtomicBool>>,
}

pub struct CompileState {
    next_job_id: AtomicU64,
    store: Mutex<CompileStore>,
}

impl CompileState {
    pub fn get_last_synctex(&self) -> Option<PathBuf> {
        self.store
            .lock()
            .ok()
            .and_then(|guard| guard.last_synctex.clone())
    }

    pub fn get_last_pdf(&self) -> Option<Vec<u8>> {
        self.store
            .lock()
            .ok()
            .and_then(|guard| guard.last_pdf.clone())
    }

    pub fn get_last_log(&self) -> String {
        self.store
            .lock()
            .ok()
            .and_then(|guard| {
                let entry = guard.last_entry.clone()?;
                let synctex = guard.last_synctex.clone()?;
                let out_dir = synctex.parent()?;
                read_optional_log_file(out_dir, &entry)
            })
            .unwrap_or_default()
    }
}

impl Default for CompileState {
    fn default() -> Self {
        Self {
            next_job_id: AtomicU64::new(1),
            store: Mutex::new(CompileStore::default()),
        }
    }
}

pub fn fnv1a_64(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn temp_build_dir_for(canonical_root: &Path) -> PathBuf {
    let digest = fnv1a_64(&canonical_root.to_string_lossy());
    std::env::temp_dir().join(format!("setlo-build-{digest:016x}"))
}

pub fn expected_output_stem(entry_rel: &str) -> Result<String, String> {
    let clean = normalize_relative_path(entry_rel)?;
    let stem = clean
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Entry file has no valid name.".to_string())?;
    Ok(stem)
}

pub fn expected_pdf_path(out_dir: &Path, entry_rel: &str) -> Result<PathBuf, String> {
    Ok(out_dir.join(format!("{}.pdf", expected_output_stem(entry_rel)?)))
}

pub fn expected_synctex_path(out_dir: &Path, entry_rel: &str) -> Result<PathBuf, String> {
    Ok(out_dir.join(format!("{}.synctex.gz", expected_output_stem(entry_rel)?)))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CacheStatus {
    pub path: String,
    pub exists: bool,
    pub file_count: usize,
    pub total_bytes: u64,
}

fn collect_dir_stats(dir: &Path, count: &mut usize, bytes: &mut u64) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect_dir_stats(&entry.path(), count, bytes);
        } else if meta.is_file() {
            *count += 1;
            *bytes = bytes.saturating_add(meta.len());
        }
    }
}

#[tauri::command]
pub fn inspect_tectonic_cache() -> CacheStatus {
    let Some(dir) = platform::tectonic_cache_dir() else {
        return CacheStatus {
            path: String::new(),
            exists: false,
            file_count: 0,
            total_bytes: 0,
        };
    };
    if !dir.is_dir() {
        return CacheStatus {
            path: dir.to_string_lossy().into_owned(),
            exists: false,
            file_count: 0,
            total_bytes: 0,
        };
    }
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    collect_dir_stats(&dir, &mut file_count, &mut total_bytes);
    CacheStatus {
        path: dir.to_string_lossy().into_owned(),
        exists: true,
        file_count,
        total_bytes,
    }
}

pub fn build_tectonic_args(
    entry_rel: &str,
    out_dir: &Path,
    draft_mode: bool,
    only_cached: bool,
) -> Vec<String> {
    let mut args = vec![
        "-X".to_string(),
        "compile".to_string(),
        entry_rel.to_string(),
        "--outdir".to_string(),
        out_dir.to_string_lossy().into_owned(),
        "--keep-logs".to_string(),
        "--synctex".to_string(),
        "--untrusted".to_string(),
    ];
    if draft_mode {
        args.push("-r".to_string());
        args.push("0".to_string());
    }
    if only_cached {
        args.push("-C".to_string());
    }
    args
}

pub fn build_latexmk_args(entry_rel: &str, out_dir: &Path) -> Vec<String> {
    vec![
        "-pdf".to_string(),
        "-no-shell-escape".to_string(),
        "-synctex=1".to_string(),
        "-interaction=nonstopmode".to_string(),
        "-file-line-error".to_string(),
        format!("-outdir={}", out_dir.to_string_lossy()),
        entry_rel.to_string(),
    ]
}

pub fn detect_entry_tex(candidates: &[String], active_file: Option<&str>) -> Option<String> {
    let tex_files: Vec<&String> = candidates
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with(".tex"))
        .collect();
    if tex_files.is_empty() {
        return None;
    }

    if let Some(main) = tex_files
        .iter()
        .find(|p| p.eq_ignore_ascii_case("main.tex"))
    {
        return Some((*main).clone());
    }

    if let Some(active) = active_file {
        if let Some(matched) = tex_files.iter().find(|p| p.as_str() == active) {
            return Some((*matched).clone());
        }
    }

    if let Some(root_tex) = tex_files.iter().find(|p| !p.contains('/')) {
        return Some((*root_tex).clone());
    }

    Some(tex_files[0].clone())
}

fn find_on_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_tectonic_binary() -> Option<PathBuf> {
    let names = platform::sidecar_file_names();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in &names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let dev_bin_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries");
    for name in &names {
        let candidate = dev_bin_dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    find_on_path(&platform::executable_name("tectonic"))
}

fn find_latexmk_binary() -> Option<PathBuf> {
    find_on_path(&platform::executable_name("latexmk"))
}

pub fn format_progress_line(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("Fontconfig error:") {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("note: ") {
        if rest.starts_with("downloading ")
            || rest.starts_with("Running ")
            || rest.starts_with("Rerunning ")
            || rest.starts_with("generating format ")
            || rest.starts_with("Writing ")
        {
            return Some(rest.to_string());
        }
    }
    None
}

fn detect_pass_label(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("note: ")?;
    if rest.starts_with("Running TeX") {
        Some("TeX pass".to_string())
    } else if rest.starts_with("Running BibTeX") {
        Some("BibTeX".to_string())
    } else if rest.starts_with("Rerunning TeX") {
        Some("TeX rerun".to_string())
    } else if rest.starts_with("Running xdvipdfmx") {
        Some("xdvipdfmx (PDF)".to_string())
    } else if rest.starts_with("downloading ") {
        Some("Package download".to_string())
    } else {
        None
    }
}

fn read_stream_with_progress<R: std::io::Read + Send + 'static>(
    stream: R,
    app: AppHandle,
    emit_progress: bool,
    pass_events: Arc<Mutex<Vec<(String, Instant)>>>,
) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        let mut collected = Vec::new();
        for line_result in reader.lines() {
            let Ok(line) = line_result else { break };
            if let Some(label) = detect_pass_label(&line) {
                if let Ok(mut events) = pass_events.lock() {
                    events.push((label, Instant::now()));
                }
            }
            if emit_progress {
                if let Some(progress) = format_progress_line(&line) {
                    let _ = app.emit("compile://progress", progress);
                }
            }
            collected.push(line);
        }
        collected.join("\n")
    })
}

fn summarize_passes(events: &[(String, Instant)], total_end: Instant) -> Vec<CompilePass> {
    if events.is_empty() {
        return Vec::new();
    }
    let mut sorted: Vec<_> = events.to_vec();
    sorted.sort_by_key(|(_, t)| *t);
    let mut out = Vec::with_capacity(sorted.len());
    for i in 0..sorted.len() {
        let (label, start) = &sorted[i];
        let end = sorted
            .get(i + 1)
            .map(|(_, t)| *t)
            .unwrap_or(total_end);
        let ms = end.saturating_duration_since(*start).as_millis() as u64;
        out.push(CompilePass {
            label: label.clone(),
            duration_ms: ms,
        });
    }
    out
}

fn read_optional_log_file(out_dir: &Path, entry_rel: &str) -> Option<String> {
    let stem = expected_output_stem(entry_rel).ok()?;
    let log_path = out_dir.join(format!("{stem}.log"));
    let bytes = fs::read(log_path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn get_active_project_root(state: &State<'_, ProjectState>) -> Result<PathBuf, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?;
    guard
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())
}

#[tauri::command]
pub fn detect_compilers() -> CompilerAvailability {
    let tectonic = find_tectonic_binary();
    let latexmk = find_latexmk_binary();
    CompilerAvailability {
        tectonic_available: tectonic.is_some(),
        tectonic_path: tectonic.map(|p| p.to_string_lossy().into_owned()),
        latexmk_available: latexmk.is_some(),
        latexmk_path: latexmk.map(|p| p.to_string_lossy().into_owned()),
    }
}

#[tauri::command]
pub fn cancel_compile(state: State<'_, CompileState>) -> Result<bool, String> {
    let guard = state
        .store
        .lock()
        .map_err(|_| "Compile state lock failed.".to_string())?;
    if let Some(flag) = &guard.active_cancel {
        flag.store(true, Ordering::SeqCst);
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub fn read_last_pdf(state: State<'_, CompileState>) -> Result<Response, String> {
    let guard = state
        .store
        .lock()
        .map_err(|_| "Compile state lock failed.".to_string())?;
    match &guard.last_pdf {
        Some(bytes) => Ok(Response::new(bytes.clone())),
        None => Err("No compiled PDF is available yet.".to_string()),
    }
}

#[tauri::command]
pub fn export_pdf(dest_path: String, state: State<'_, CompileState>) -> Result<(), String> {
    if dest_path.trim().is_empty() {
        return Err("Export destination path cannot be empty.".to_string());
    }
    let bytes = {
        let guard = state
            .store
            .lock()
            .map_err(|_| "Compile state lock failed.".to_string())?;
        guard
            .last_pdf
            .clone()
            .ok_or_else(|| "Compile the document before exporting a PDF.".to_string())?
    };

    fs::write(&dest_path, bytes).map_err(|err| format!("Could not export PDF: {err}"))
}

fn execute_compiler_pass(
    binary: &Path,
    args: &[String],
    work_dir: &Path,
    out_dir: &Path,
    entry_rel: &str,
    pdf_path: &Path,
    synctex_path: &Path,
    chosen_engine: CompilerEngine,
    cancel_flag: &Arc<AtomicBool>,
    app: &AppHandle,
) -> Result<(bool, bool, bool, u64, String, Option<Vec<u8>>, Option<PathBuf>, Option<i32>, Vec<CompilePass>), String> {
    if pdf_path.exists() {
        let _ = fs::remove_file(pdf_path);
    }
    let start = Instant::now();
    let mut cmd = Command::new(binary);
    cmd.args(args)
        .current_dir(work_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if chosen_engine == CompilerEngine::Tectonic {
        cmd.env("TECTONIC_UNTRUSTED_MODE", "1");
    }

    platform::configure_background_process(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("Failed to start compiler: {err}"))?;

    let pass_events: Arc<Mutex<Vec<(String, Instant)>>> = Arc::new(Mutex::new(Vec::new()));

    let stdout_handle = child
        .stdout
        .take()
        .map(|s| read_stream_with_progress(s, app.clone(), true, Arc::clone(&pass_events)));
    let stderr_handle = child
        .stderr
        .take()
        .map(|s| read_stream_with_progress(s, app.clone(), true, Arc::clone(&pass_events)));

    let timeout = Duration::from_secs(DEFAULT_TIMEOUT_SECS);
    let mut cancelled = false;
    let mut timed_out = false;
    let status = loop {
        if cancel_flag.load(Ordering::SeqCst) {
            cancelled = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => thread::sleep(Duration::from_millis(POLL_INTERVAL_MS)),
            Err(_) => break None,
        }
    };

    let stdout_text = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_text = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    let file_log = read_optional_log_file(out_dir, entry_rel);
    let combined_log = [stdout_text.trim(), stderr_text.trim(), file_log.as_deref().unwrap_or("").trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    let end_time = Instant::now();
    let duration_ms = end_time.duration_since(start).as_millis() as u64;
    let passes = pass_events
        .lock()
        .map(|ev| summarize_passes(&ev, end_time))
        .unwrap_or_default();
    let exit_ok = status.is_some_and(|s| s.success());
    let pdf_bytes = if exit_ok && !cancelled && !timed_out {
        fs::read(pdf_path).ok()
    } else {
        None
    };
    let found_synctex = if exit_ok && synctex_path.is_file() {
        Some(synctex_path.to_path_buf())
    } else {
        None
    };

    Ok((
        exit_ok && pdf_bytes.is_some(),
        cancelled,
        timed_out,
        duration_ms,
        combined_log,
        pdf_bytes,
        found_synctex,
        status.and_then(|s| s.code()),
        passes,
    ))
}

#[tauri::command]
pub async fn compile_project(
    app: AppHandle,
    entry_path: String,
    engine: Option<CompilerEngine>,
    draft_mode: Option<bool>,
    only_cached: Option<bool>,
    project_state: State<'_, ProjectState>,
    compile_state: State<'_, CompileState>,
) -> Result<CompileOutcome, String> {
    let root = get_active_project_root(&project_state)?;
    let normalized_entry = normalize_relative_path(&entry_path)?;
    let entry_rel = normalized_entry
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");

    // Verify entry lives strictly inside the opened project folder.
    let resolved_entry = resolve_within_root(&root, &entry_rel)?;
    if !resolved_entry.is_file() {
        return Err(format!("Entry file '{entry_rel}' does not exist."));
    }

    let chosen_engine = engine.unwrap_or(CompilerEngine::Tectonic);
    let binary = match chosen_engine {
        CompilerEngine::Tectonic => find_tectonic_binary()
            .ok_or_else(|| "Bundled Tectonic compiler was not found. Run scripts/fetch-tectonic.ps1.".to_string())?,
        CompilerEngine::Latexmk => find_latexmk_binary()
            .ok_or_else(|| "System latexmk was not found on PATH.".to_string())?,
    };

    let out_dir = temp_build_dir_for(&root);
    fs::create_dir_all(&out_dir)
        .map_err(|err| format!("Could not create temp build folder: {err}"))?;

    let pdf_path = expected_pdf_path(&out_dir, &entry_rel)?;
    let synctex_path = expected_synctex_path(&out_dir, &entry_rel)?;

    // Cancel any previous in-flight compile and register this job.
    let job_id = compile_state.next_job_id.fetch_add(1, Ordering::SeqCst);
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (had_prev_pdf, prev_pdf_len) = {
        let mut guard = compile_state
            .store
            .lock()
            .map_err(|_| "Compile state lock failed.".to_string())?;
        if let Some(prev) = guard.active_cancel.replace(Arc::clone(&cancel_flag)) {
            prev.store(true, Ordering::SeqCst);
        }
        (
            guard.last_pdf.is_some(),
            guard.last_pdf.as_ref().map_or(0, Vec::len),
        )
    };

    let args = match chosen_engine {
        CompilerEngine::Tectonic => build_tectonic_args(
            &entry_rel,
            &out_dir,
            draft_mode.unwrap_or(false),
            only_cached.unwrap_or(false),
        ),
        CompilerEngine::Latexmk => build_latexmk_args(&entry_rel, &out_dir),
    };

    let entry_rel_for_thread = entry_rel.clone();
    let root_for_thread = root.clone();
    let out_dir_for_thread = out_dir.clone();
    let cancel_for_thread = Arc::clone(&cancel_flag);
    let app_for_thread = app.clone();
    let draft_flag = draft_mode.unwrap_or(false);
    let cached_flag = only_cached.unwrap_or(false);

    let run_result = tauri::async_runtime::spawn_blocking(move || {
        let _ = app_for_thread.emit("compile://progress", "Starting compiler…");
        let first = execute_compiler_pass(
            &binary,
            &args,
            &root_for_thread,
            &out_dir_for_thread,
            &entry_rel_for_thread,
            &pdf_path,
            &synctex_path,
            chosen_engine,
            &cancel_for_thread,
            &app_for_thread,
        )?;

        // Automatic non-destructive compatibility fallback for pdfTeX/legacy/fragment .tex files.
        if !first.0 && !first.1 && !first.2 && chosen_engine == CompilerEngine::Tectonic {
            let _ = app_for_thread.emit(
                "compile://progress",
                "Retrying with XeTeX compatibility shim…",
            );
            let mut combined_diag_log = first.4.clone();
            let mut prev_note_count = 0usize;
            let mut extra_duration_ms = 0u64;

            // Up to 2 compatibility passes so chained issues (e.g. pdfTeX primitive hiding a
            // missing figure environment) are resolved without ever touching the user's file.
            for _ in 0..2 {
                let Ok((stage_root, compat_notes)) = build_compat_stage(
                    &root_for_thread,
                    &out_dir_for_thread,
                    &entry_rel_for_thread,
                    &combined_diag_log,
                ) else {
                    break;
                };
                if compat_notes.is_empty() || compat_notes.len() <= prev_note_count {
                    break;
                }
                prev_note_count = compat_notes.len();
                let compat_args = build_tectonic_args(
                    &entry_rel_for_thread,
                    &out_dir_for_thread,
                    draft_flag,
                    cached_flag,
                );
                let Ok(retry) = execute_compiler_pass(
                    &binary,
                    &compat_args,
                    &stage_root,
                    &out_dir_for_thread,
                    &entry_rel_for_thread,
                    &pdf_path,
                    &synctex_path,
                    chosen_engine,
                    &cancel_for_thread,
                    &app_for_thread,
                ) else {
                    break;
                };
                extra_duration_ms += retry.3;
                if retry.0 {
                    let mut merged_passes = retry.8;
                    merged_passes.insert(
                        0,
                        CompilePass {
                            label: "Compat shim".to_string(),
                            duration_ms: 0,
                        },
                    );
                    return Ok::<_, String>((
                        true,
                        retry.1,
                        retry.2,
                        first.3 + extra_duration_ms,
                        retry.4,
                        retry.5,
                        retry.6,
                        retry.7,
                        merged_passes,
                        compat_notes,
                    ));
                }
                if retry.1 || retry.2 {
                    break;
                }
                combined_diag_log.push('\n');
                combined_diag_log.push_str(&retry.4);
            }
        }

        Ok::<_, String>((
            first.0,
            first.1,
            first.2,
            first.3,
            first.4,
            first.5,
            first.6,
            first.7,
            first.8,
            Vec::new(),
        ))
    })
    .await
    .map_err(|err| format!("Compile task panicked: {err}"))??;

    let (
        ok,
        cancelled,
        timed_out,
        duration_ms,
        log,
        pdf_bytes,
        found_synctex,
        exit_code,
        passes,
        compat_notes,
    ) = run_result;

    let mut snapshot_pdf: Option<Vec<u8>> = None;
    let (has_pdf, pdf_bytes_len, synctex_out) = {
        let mut guard = compile_state
            .store
            .lock()
            .map_err(|_| "Compile state lock failed.".to_string())?;

        // Clear active cancel pointer only if this job is still the active one.
        if let Some(current) = &guard.active_cancel {
            if Arc::ptr_eq(current, &cancel_flag) {
                guard.active_cancel = None;
            }
        }

        // Ignore stale completions when a newer compile has already been launched.
        let is_latest = compile_state.next_job_id.load(Ordering::SeqCst) == job_id + 1;
        if ok && is_latest {
            if let Some(bytes) = pdf_bytes {
                let len = bytes.len();
                snapshot_pdf = Some(bytes.clone());
                guard.last_pdf = Some(bytes);
                guard.last_synctex = found_synctex.clone();
                guard.last_entry = Some(entry_rel.clone());
                (
                    true,
                    len,
                    found_synctex.map(|p| p.to_string_lossy().into_owned()),
                )
            } else {
                (had_prev_pdf, prev_pdf_len, None)
            }
        } else {
            (
                guard.last_pdf.is_some(),
                guard.last_pdf.as_ref().map_or(0, Vec::len),
                guard
                    .last_synctex
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
            )
        }
    };

    if let Some(bytes) = snapshot_pdf {
        record_snapshot(&app, &root, &entry_rel, &bytes, duration_ms);
    }

    let error = if cancelled {
        Some("Compile cancelled.".to_string())
    } else if timed_out {
        Some(format!("Compile timed out after {DEFAULT_TIMEOUT_SECS} seconds."))
    } else if !ok {
        Some(match exit_code {
            Some(code) => format!("Compiler exited with code {code}."),
            None => "Compiler failed without producing a PDF.".to_string(),
        })
    } else {
        None
    };

    let diagnostics = parse_log_cards(&log, Some(&entry_rel));

    Ok(CompileOutcome {
        ok,
        cancelled,
        timed_out,
        engine: chosen_engine,
        entry_path: entry_rel,
        duration_ms,
        has_pdf,
        pdf_bytes_len,
        synctex_path: synctex_out,
        log,
        error,
        diagnostics,
        passes,
        compat_notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_tectonic_args_with_untrusted_and_synctex() {
        let args = build_tectonic_args("main.tex", Path::new("/tmp/setlo-build"), false, false);
        assert!(args.contains(&"--untrusted".to_string()));
        assert!(args.contains(&"--synctex".to_string()));
        assert!(args.contains(&"--keep-logs".to_string()));
        assert!(args.contains(&"--outdir".to_string()));
        assert!(args.contains(&"main.tex".to_string()));
        assert!(!args.contains(&"-r".to_string()));
        assert!(!args.contains(&"-C".to_string()));
        assert!(!args.iter().any(|a| a.contains("shell-escape")));

        let draft = build_tectonic_args("main.tex", Path::new("/tmp/setlo-build"), true, true);
        assert!(draft.contains(&"-r".to_string()));
        assert!(draft.contains(&"0".to_string()));
        assert!(draft.contains(&"-C".to_string()));
    }

    #[test]
    fn builds_safe_latexmk_args_without_shell_escape() {
        let args = build_latexmk_args("paper.tex", Path::new("/tmp/out"));
        assert!(args.contains(&"-no-shell-escape".to_string()));
        assert!(args.contains(&"-synctex=1".to_string()));
        assert!(args.contains(&"-interaction=nonstopmode".to_string()));
    }

    #[test]
    fn detects_entry_tex_in_priority_order() {
        let files = vec![
            "chapters/intro.tex".to_string(),
            "notes.tex".to_string(),
            "main.tex".to_string(),
        ];
        assert_eq!(
            detect_entry_tex(&files, Some("chapters/intro.tex")),
            Some("main.tex".to_string())
        );

        let no_main = vec!["chapters/intro.tex".to_string(), "paper.tex".to_string()];
        assert_eq!(
            detect_entry_tex(&no_main, Some("chapters/intro.tex")),
            Some("chapters/intro.tex".to_string())
        );
        assert_eq!(detect_entry_tex(&no_main, None), Some("paper.tex".to_string()));
        assert_eq!(detect_entry_tex(&["refs.bib".to_string()], None), None);
    }

    #[test]
    fn produces_deterministic_temp_build_dir_and_output_paths() {
        let dir_a = temp_build_dir_for(Path::new("/projects/thesis"));
        let dir_b = temp_build_dir_for(Path::new("/projects/thesis"));
        let dir_c = temp_build_dir_for(Path::new("/projects/other"));
        assert_eq!(dir_a, dir_b);
        assert_ne!(dir_a, dir_c);

        assert_eq!(
            expected_pdf_path(&dir_a, "chapters/paper.tex").expect("pdf path"),
            dir_a.join("paper.pdf")
        );
        assert_eq!(
            expected_synctex_path(&dir_a, "chapters/paper.tex").expect("synctex path"),
            dir_a.join("paper.synctex.gz")
        );
    }

    #[test]
    fn rejects_invalid_output_stem_paths() {
        assert!(expected_pdf_path(Path::new("/tmp"), "../escape.tex").is_err());
        assert!(expected_pdf_path(Path::new("/tmp"), "").is_err());
    }

    #[test]
    fn formats_compile_progress_and_filters_fontconfig_noise() {
        assert_eq!(
            format_progress_line("note: downloading hyperref.sty"),
            Some("downloading hyperref.sty".to_string())
        );
        assert_eq!(
            format_progress_line("note: Running TeX ..."),
            Some("Running TeX ...".to_string())
        );
        assert_eq!(
            format_progress_line("Fontconfig error: Cannot load default config file: No such file: (null)"),
            None
        );
        assert_eq!(format_progress_line(""), None);
    }
}
