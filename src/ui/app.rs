use crate::core::ats::{analyze_resume_ats, expand_tex_inputs, AtsReport};
use crate::core::compile::{
    self, cancel_compile, compile_project, detect_compilers, export_pdf, inspect_tectonic_cache,
    CacheStatus, CompileOutcome, CompileState, CompilerAvailability, CompilerEngine,
};
use crate::core::latex_helpers::{
    apply_diagnostic_fix, choose_compile_target, extract_outline, generate_template_files,
    has_documentclass_or_begin, scan_bib_keys, scan_labels,
};
use crate::core::logparse::{LogCard, Severity};
use crate::core::platform::{self, SystemAccent};
use crate::core::project::{
    self, create_folder_within_root, delete_folder_within_root, export_project_zip,
    find_root_tex_for, import_zip_project, list_project_tree, open_project, read_utf8_file,
    rename_entry_within_root, replace_matches_in_project, search_in_project, write_utf8_atomic,
    FileKind, FileNode, ProjectInfo, ProjectState,
};
use crate::core::settings::{
    clear_recovery_draft, load_app_settings, load_project_settings, load_recovery_drafts,
    record_recent_project, save_last_session, save_project_settings, save_recovery_draft,
    LastSession, ProjectSettings, RecentProject,
};
use crate::core::synctex::{synctex_backward, synctex_forward};
use crate::ui::ats_panel::{render_ats_panel, AtsAction, AtsPanelState};
use crate::ui::builders::{render_templates_modal, TemplatesModalState};
use crate::ui::coach_panel::{render_coach_drawer, CoachAction, CoachState};
use crate::ui::editor::{
    apply_completion_at_cursor, char_to_byte, count_latex_words, insert_at_cursor,
    line_col_to_char, render_find_bar, render_format_toolbar, render_latex_editor,
    replace_all_matches, wrap_selection_or_insert, EditorPrefs, FindAction, FindState,
    ToolbarAction,
};
use crate::ui::file_tree::{render_file_tree_panel, FileTreeAction, FileTreeState};
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::modals::{
    render_command_palette, render_goto_line_modal, render_quick_open_modal, render_settings_modal,
    PaletteCmd,
};
use crate::ui::pdf_view::{render_pdf_panel, PdfAction, PdfLayout, PdfViewState};
use crate::ui::theme::{
    accent_cta, compile_pill, editor_card_frame, hairline_h, install_system_fonts,
    paint_drafting_canvas, pill_icon_label, rail_button, section_kicker, sg_bold, sg_heading,
    sg_label_med, sg_text, status_pill, surface_btn, SetloPalette, ThemeMode, SPACE_MD,
};
use egui::scroll_area::ScrollBarVisibility;
use egui::{
    Color32, ColorImage, Context, CornerRadius, Margin, Rect, RichText, Stroke, TextureHandle,
    TextureOptions,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RailSection {
    Files,
    Ats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedUiPrefs {
    font_size: f32,
    tab_size: usize,
    word_wrap: bool,
    autosave_delay_secs: f32,
    accent_override_hex: String,
}

fn ui_prefs_path() -> Option<PathBuf> {
    crate::core::app_data_dir().ok().map(|d| d.join("ui_prefs.json"))
}

fn load_ui_prefs() -> EditorPrefs {
    let Some(path) = ui_prefs_path() else {
        return EditorPrefs::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return EditorPrefs::default();
    };
    let Ok(p) = serde_json::from_str::<PersistedUiPrefs>(&raw) else {
        return EditorPrefs::default();
    };
    EditorPrefs {
        font_size: p.font_size.clamp(11.0, 22.0),
        tab_size: if p.tab_size == 4 { 4 } else { 2 },
        word_wrap: p.word_wrap,
        autosave_delay_secs: p.autosave_delay_secs.clamp(0.5, 5.0),
        custom_ignore_words: String::new(),
        accent_override_hex: p.accent_override_hex,
    }
}

fn save_ui_prefs(prefs: &EditorPrefs) {
    let Some(path) = ui_prefs_path() else {
        return;
    };
    let dto = PersistedUiPrefs {
        font_size: prefs.font_size,
        tab_size: prefs.tab_size,
        word_wrap: prefs.word_wrap,
        autosave_delay_secs: prefs.autosave_delay_secs,
        accent_override_hex: prefs.accent_override_hex.clone(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&dto) {
        let _ = fs::write(path, json);
    }
}

struct OpenTab {
    path: String,
    name: String,
    content: String,
    saved_content: String,
    dirty_since: Option<Instant>,
    draft_saved: bool,
}

enum BgEvent {
    CompileProgress(String),
    CompileDone(Result<CompileOutcome, String>),
    AtsDone {
        gen: u64,
        report: AtsReport,
    },
}

struct ImagePreview {
    path: String,
    width: u32,
    height: u32,
    bytes: usize,
    tex: TextureHandle,
}

struct ToastItem {
    id: u64,
    message: String,
    is_err: bool,
    expires_at: f64,
}

fn truncate_mid(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars || max_chars < 6 {
        return text.to_string();
    }
    let head: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{head}…")
}

fn is_image_ext(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
    )
}

pub struct SetloApp {
    project_state: Arc<ProjectState>,
    compile_state: Arc<CompileState>,
    project: Option<ProjectInfo>,
    compilers: CompilerAvailability,
    engine: CompilerEngine,
    cache_status: Option<CacheStatus>,
    entry_path: Option<String>,
    compiled_entry: Option<String>,
    tabs: Vec<OpenTab>,
    closed_tabs: Vec<String>,
    active_tab: Option<String>,
    active_image: Option<ImagePreview>,
    brand_tex: Option<TextureHandle>,
    labels: Vec<String>,
    bib_keys: Vec<String>,

    rail: RailSection,
    left_open: bool,
    right_open: bool,
    coach_open: bool,
    zen_mode: bool,
    pdf_fullscreen: bool,
    auto_compile: bool,
    draft_mode: bool,
    only_cached: bool,
    last_edit_for_compile: Option<Instant>,

    is_compiling: bool,
    compile_progress: Option<String>,
    last_outcome: Option<CompileOutcome>,

    theme_mode: ThemeMode,
    accent: SystemAccent,
    palette: SetloPalette,
    prefs: EditorPrefs,
    prefs_dirty: bool,
    settings_open: bool,
    cursor_ln: usize,
    cursor_col: usize,
    cursor_char: usize,
    selection_chars: Option<(usize, usize)>,
    pending_jump_range: Option<(usize, usize)>,
    pending_focus_on_jump: bool,
    find_state: FindState,

    file_tree_state: FileTreeState,
    ats_state: AtsPanelState,
    ats_generation: u64,
    coach_state: CoachState,
    templates_state: TemplatesModalState,
    pdf_state: PdfViewState,

    quick_open: bool,
    quick_just_opened: bool,
    quick_query: String,
    palette_open: bool,
    palette_just_opened: bool,
    palette_query: String,
    goto_open: bool,
    goto_just_opened: bool,
    goto_input: String,

    recent_projects: Vec<RecentProject>,
    toasts: VecDeque<ToastItem>,
    next_toast_id: u64,

    bg_tx: mpsc::Sender<BgEvent>,
    bg_rx: Receiver<BgEvent>,
}

impl SetloApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_system_fonts(&cc.egui_ctx);
        let accent = platform::read_system_accent_color();
        let app_settings = load_app_settings().unwrap_or_default();
        let prefs = load_ui_prefs();
        let theme_mode = match app_settings.last_session.as_ref().map(|s| s.theme.as_str()) {
            Some("light") => ThemeMode::Light,
            _ => ThemeMode::Dark,
        };
        let palette = SetloPalette::from_mode_and_accent(theme_mode, &accent);
        palette.apply(&cc.egui_ctx);

        let compilers = detect_compilers();
        let engine = if !compilers.tectonic_available && compilers.latexmk_available {
            CompilerEngine::Latexmk
        } else {
            CompilerEngine::Tectonic
        };
        let cache_status = Some(inspect_tectonic_cache());
        let brand_tex = image::load_from_memory(include_bytes!("../../assets/icons/setlo-icon.png"))
            .ok()
            .map(|img| {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                cc.egui_ctx
                    .load_texture("setlo_brand_icon", color_img, TextureOptions::LINEAR)
            });
        let (bg_tx, bg_rx) = mpsc::channel();

        let mut pdf_state = PdfViewState::default();
        if let Some(sess) = &app_settings.last_session {
            pdf_state.layout = match sess.layout.as_str() {
                "single" => PdfLayout::Single,
                "spread" => PdfLayout::Spread,
                _ => PdfLayout::Continuous,
            };
            pdf_state.fit_width = sess.zoom_mode != "manual";
            if sess.zoom.is_finite() && sess.zoom > 0.4 {
                pdf_state.zoom = (sess.zoom as f32).clamp(0.5, 3.0);
            }
        }

        let mut app = Self {
            project_state: Arc::new(ProjectState::default()),
            compile_state: Arc::new(CompileState::default()),
            project: None,
            compilers,
            engine,
            cache_status,
            entry_path: None,
            compiled_entry: None,
            tabs: Vec::new(),
            closed_tabs: Vec::new(),
            active_tab: None,
            active_image: None,
            brand_tex,
            labels: Vec::new(),
            bib_keys: Vec::new(),

            rail: RailSection::Files,
            left_open: true,
            right_open: true,
            coach_open: false,
            zen_mode: false,
            pdf_fullscreen: false,
            auto_compile: false,
            draft_mode: false,
            only_cached: false,
            last_edit_for_compile: None,

            is_compiling: false,
            compile_progress: None,
            last_outcome: None,

            theme_mode,
            accent,
            palette,
            prefs,
            prefs_dirty: false,
            settings_open: false,
            cursor_ln: 1,
            cursor_col: 1,
            cursor_char: 0,
            selection_chars: None,
            pending_jump_range: None,
            pending_focus_on_jump: false,
            find_state: FindState::default(),

            file_tree_state: FileTreeState::default(),
            ats_state: AtsPanelState::default(),
            ats_generation: 0,
            coach_state: CoachState::default(),
            templates_state: TemplatesModalState::default(),
            pdf_state,

            quick_open: false,
            quick_just_opened: false,
            quick_query: String::new(),
            palette_open: false,
            palette_just_opened: false,
            palette_query: String::new(),
            goto_open: false,
            goto_just_opened: false,
            goto_input: String::new(),

            recent_projects: app_settings.recent_projects,
            toasts: VecDeque::new(),
            next_toast_id: 1,

            bg_tx,
            bg_rx,
        };

        if let Some(sess) = app_settings.last_session {
            if let Some(path) = sess.project_path {
                if Path::new(&path).is_dir() {
                    app.open_project_dir(&cc.egui_ctx, &path, Some(sess.open_tabs), sess.active_tab);
                }
            }
        }
        app
    }

    fn editor_id_for(path: &str) -> egui::Id {
        egui::Id::unique(format!("setlo_editor:{path}"))
    }

    fn toast(&mut self, msg: impl Into<String>, is_err: bool, now: f64) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push_back(ToastItem {
            id,
            message: msg.into(),
            is_err,
            expires_at: now + 4.5,
        });
        while self.toasts.len() > 4 {
            self.toasts.pop_front();
        }
    }

    fn current_root(&self) -> Option<PathBuf> {
        self.project_state.0.lock().ok().and_then(|g| g.clone())
    }

    fn collect_tex_files(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(proj) = &self.project {
            fn walk(nodes: &[FileNode], out: &mut Vec<String>) {
                for n in nodes {
                    match &n.children {
                        Some(ch) => walk(ch, out),
                        None if n.path.to_ascii_lowercase().ends_with(".tex") => {
                            out.push(n.path.clone())
                        }
                        None => {}
                    }
                }
            }
            walk(&proj.entries, &mut out);
        }
        out
    }

    fn run_ats_scan_async(&mut self, ctx: &Context, target_override: Option<&str>) {
        let target_path = target_override
            .map(str::to_string)
            .or_else(|| self.active_tab.clone());
        let Some(act_path) = target_path else {
            return;
        };
        if !act_path.to_ascii_lowercase().ends_with(".tex") {
            return;
        }
        let source_opt = self
            .tabs
            .iter()
            .find(|t| t.path == act_path)
            .map(|t| t.content.clone())
            .or_else(|| {
                self.current_root()
                    .and_then(|r| read_utf8_file(&r, &act_path).ok().map(|f| f.content))
            });
        let Some(source) = source_opt else {
            return;
        };
        let pdf_bytes = if self.compiled_entry.as_deref() == Some(act_path.as_str()) {
            self.compile_state.get_last_pdf()
        } else {
            None
        };
        let jd = self.ats_state.jd_text.clone();
        let root_opt = self.current_root();
        self.ats_generation = self.ats_generation.wrapping_add(1);
        let gen = self.ats_generation;
        let tx = self.bg_tx.clone();
        let rctx = ctx.clone();

        std::thread::spawn(move || {
            let expanded = if let Some(root) = root_opt {
                expand_tex_inputs(&root, &act_path, &source)
            } else {
                source
            };
            let report = analyze_resume_ats(&expanded, pdf_bytes.as_deref(), &jd);
            let _ = tx.send(BgEvent::AtsDone { gen, report });
            rctx.request_repaint();
        });
    }

    fn refresh_tree_and_index(&mut self) {
        if let Ok(entries) = list_project_tree(&self.project_state) {
            if let Some(proj) = &mut self.project {
                proj.entries = entries.clone();
            }
            if let Some(root) = self.current_root() {
                let mut tex_sources = Vec::new();
                let mut bib_sources = Vec::new();
                fn walk(
                    nodes: &[FileNode],
                    root: &Path,
                    tex: &mut Vec<String>,
                    bib: &mut Vec<String>,
                ) {
                    for n in nodes {
                        if let Some(ch) = &n.children {
                            walk(ch, root, tex, bib);
                        } else {
                            let lower = n.path.to_ascii_lowercase();
                            if lower.ends_with(".tex") {
                                if let Ok(c) = fs::read_to_string(root.join(&n.path)) {
                                    tex.push(c);
                                }
                            } else if lower.ends_with(".bib") {
                                if let Ok(c) = fs::read_to_string(root.join(&n.path)) {
                                    bib.push(c);
                                }
                            }
                        }
                    }
                }
                walk(&entries, &root, &mut tex_sources, &mut bib_sources);
                self.labels = scan_labels(&tex_sources);
                self.bib_keys = scan_bib_keys(&bib_sources);
            }
        }
    }

    fn jump_active_to_line(&mut self, line: usize) {
        if let Some(path) = &self.active_tab {
            if let Some(tab) = self.tabs.iter().find(|t| &t.path == path) {
                self.cursor_ln = line.max(1);
                self.cursor_col = 1;
                let ch = line_col_to_char(&tab.content, line.max(1), 1);
                self.pending_jump_range = Some((ch, ch));
                self.pending_focus_on_jump = true;
            }
        }
    }

    fn insert_snippet_at_cursor(&mut self, snippet: &str) {
        if let Some(path) = self.active_tab.clone() {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path) {
                let next = insert_at_cursor(&mut tab.content, self.cursor_char, snippet);
                self.cursor_char = next;
                self.pending_jump_range = Some((next, next));
                self.pending_focus_on_jump = true;
                tab.dirty_since = Some(Instant::now());
                tab.draft_saved = false;
                if self.auto_compile {
                    self.last_edit_for_compile = Some(Instant::now());
                }
            }
        }
    }

    fn wrap_at_cursor(&mut self, prefix: &str, suffix: &str) {
        if let Some(path) = self.active_tab.clone() {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path) {
                let next = wrap_selection_or_insert(
                    &mut tab.content,
                    self.selection_chars,
                    self.cursor_char,
                    prefix,
                    suffix,
                );
                self.cursor_char = next;
                self.pending_jump_range = Some((next, next));
                self.pending_focus_on_jump = true;
                tab.dirty_since = Some(Instant::now());
                tab.draft_saved = false;
                if self.auto_compile {
                    self.last_edit_for_compile = Some(Instant::now());
                }
            }
        }
    }

    fn close_tab(&mut self, path: &str) {
        if self.tabs.iter().any(|t| t.path == path) {
            self.closed_tabs.retain(|p| p != path);
            self.closed_tabs.push(path.to_string());
            if self.closed_tabs.len() > 20 {
                self.closed_tabs.remove(0);
            }
        }
        self.tabs.retain(|t| t.path != path);
        if self.active_tab.as_deref() == Some(path) {
            self.active_tab = self.tabs.first().map(|t| t.path.clone());
        }
    }

    fn reopen_last_closed_tab(&mut self, ctx: &Context) {
        while let Some(rel) = self.closed_tabs.pop() {
            if self.tabs.iter().any(|t| t.path == rel) {
                continue;
            }
            self.open_file_in_tab(ctx, &rel, false);
            return;
        }
    }

    fn open_project_dir(
        &mut self,
        ctx: &Context,
        folder: &str,
        restore_tabs: Option<Vec<String>>,
        restore_active: Option<String>,
    ) {
        let info = match open_project(folder.to_string(), &self.project_state) {
            Ok(i) => i,
            Err(err) => {
                self.toast(
                    format!("Could not open folder: {err}"),
                    true,
                    ctx.input(|i| i.time),
                );
                return;
            }
        };
        if let Ok(updated) = record_recent_project(info.path.clone(), info.name.clone()) {
            self.recent_projects = updated.recent_projects;
        }
        if let Ok(ps) = load_project_settings(&self.project_state) {
            self.auto_compile = ps.auto_compile;
            self.draft_mode = ps.draft_mode;
            self.only_cached = ps.only_cached;
            if ps.engine == "latexmk" && self.compilers.latexmk_available {
                self.engine = CompilerEngine::Latexmk;
            }
            self.entry_path = ps.entry_path;
        }

        self.project = Some(info);
        self.tabs.clear();
        self.closed_tabs.clear();
        self.active_tab = None;
        self.active_image = None;
        self.last_outcome = None;
        self.compiled_entry = None;
        self.pdf_state.raw_bytes = None;
        self.pdf_state.textures.clear();
        self.ats_state.report = None;
        self.refresh_tree_and_index();

        let tex_files = self.collect_tex_files();
        let default_entry = self
            .entry_path
            .clone()
            .filter(|e| tex_files.contains(e))
            .or_else(|| choose_compile_target(None, None, None, None, &tex_files));
        self.entry_path = default_entry.clone();

        let targets = restore_tabs
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| default_entry.clone().into_iter().collect());
        for rel in targets.into_iter().take(12) {
            self.open_file_in_tab(ctx, &rel, false);
        }
        if let Some(act) = restore_active {
            if let Some(tab) = self.tabs.iter().find(|t| t.path == act) {
                self.active_tab = Some(act.clone());
                if tab.path.to_ascii_lowercase().ends_with(".tex")
                    && has_documentclass_or_begin(&tab.content)
                {
                    self.entry_path = Some(tab.path.clone());
                }
            }
        }
        if let Ok(drafts) = load_recovery_drafts(&self.project_state) {
            if !drafts.is_empty() {
                let first_name = drafts[0].rel_path.clone();
                let ans = rfd::MessageDialog::new()
                    .set_title("Restore unsaved drafts?")
                    .set_description(format!(
                        "Found {} unsaved recovery draft(s) (e.g. '{first_name}'). Restore them?",
                        drafts.len()
                    ))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if ans == rfd::MessageDialogResult::Yes {
                    for d in drafts {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == d.rel_path) {
                            tab.content = d.content;
                            tab.dirty_since = Some(Instant::now());
                        }
                    }
                }
            }
        }
        self.persist_session();
    }

    fn persist_session(&self) {
        let Some(proj) = &self.project else { return };
        let theme_str = match self.theme_mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        let layout_str = match self.pdf_state.layout {
            PdfLayout::Continuous => "continuous",
            PdfLayout::Single => "single",
            PdfLayout::Spread => "spread",
        };
        let _ = save_last_session(LastSession {
            project_path: Some(proj.path.clone()),
            open_tabs: self.tabs.iter().map(|t| t.path.clone()).collect(),
            active_tab: self.active_tab.clone(),
            zoom: self.pdf_state.zoom as f64,
            zoom_mode: if self.pdf_state.fit_width { "fit" } else { "manual" }.into(),
            layout: layout_str.into(),
            theme: theme_str.into(),
        });
        let _ = save_project_settings(
            ProjectSettings {
                entry_path: self.entry_path.clone(),
                engine: if self.engine == CompilerEngine::Latexmk {
                    "latexmk"
                } else {
                    "tectonic"
                }
                .into(),
                draft_mode: self.draft_mode,
                auto_compile: self.auto_compile,
                only_cached: self.only_cached,
                check_profile_id: "default".into(),
            },
            &self.project_state,
        );
    }

    fn open_file_in_tab(&mut self, ctx: &Context, rel: &str, update_entry: bool) {
        let Some(root) = self.current_root() else { return };
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".gif")
            || lower.ends_with(".webp")
            || lower.ends_with(".bmp")
        {
            if let Ok(bytes) = fs::read(root.join(rel)) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let tex =
                        ctx.load_texture(format!("img:{rel}"), color_img, TextureOptions::LINEAR);
                    self.active_image = Some(ImagePreview {
                        path: rel.to_string(),
                        width: rgba.width(),
                        height: rgba.height(),
                        bytes: bytes.len(),
                        tex,
                    });
                    return;
                }
            }
            self.toast(
                format!("Could not decode image '{rel}'."),
                true,
                ctx.input(|i| i.time),
            );
            return;
        }

        self.active_image = None;
        if let Some(existing) = self.tabs.iter().find(|t| t.path == rel) {
            let content_clone = existing.content.clone();
            self.active_tab = Some(rel.to_string());
            if update_entry && rel.to_ascii_lowercase().ends_with(".tex") {
                if has_documentclass_or_begin(&content_clone) {
                    self.entry_path = Some(rel.to_string());
                } else if let Some(smart) = find_root_tex_for(&root, rel) {
                    self.entry_path = Some(smart);
                }
            }
            if self.rail == RailSection::Ats && self.ats_state.report.is_some() {
                self.run_ats_scan_async(ctx, None);
            }
            return;
        }
        match read_utf8_file(&root, rel) {
            Ok(loaded) => {
                let name = loaded
                    .path
                    .split('/')
                    .next_back()
                    .unwrap_or(&loaded.path)
                    .to_string();
                let is_standalone = loaded.path.to_ascii_lowercase().ends_with(".tex")
                    && has_documentclass_or_begin(&loaded.content);
                self.tabs.push(OpenTab {
                    path: loaded.path.clone(),
                    name,
                    saved_content: loaded.content.clone(),
                    content: loaded.content,
                    dirty_since: None,
                    draft_saved: true,
                });
                self.active_tab = Some(loaded.path.clone());
                if update_entry && loaded.path.to_ascii_lowercase().ends_with(".tex") {
                    if is_standalone {
                        self.entry_path = Some(loaded.path);
                    } else if let Some(smart) = find_root_tex_for(&root, &loaded.path) {
                        self.entry_path = Some(smart);
                    }
                }
                if self.rail == RailSection::Ats && self.ats_state.report.is_some() {
                    self.run_ats_scan_async(ctx, None);
                }
            }
            Err(err) => {
                self.toast(format!("Open failed: {err}"), true, ctx.input(|i| i.time));
            }
        }
    }

    fn save_all_dirty(&mut self, now: f64) -> bool {
        let Some(root) = self.current_root() else {
            return false;
        };
        let mut fail_msg = None;
        for tab in &mut self.tabs {
            if tab.content != tab.saved_content {
                match write_utf8_atomic(&root, &tab.path, &tab.content) {
                    Ok(()) => {
                        tab.saved_content = tab.content.clone();
                        tab.dirty_since = None;
                        tab.draft_saved = true;
                        let _ = clear_recovery_draft(tab.path.clone(), &self.project_state);
                    }
                    Err(err) => {
                        fail_msg = Some(format!("Save failed ({}): {err}", tab.path));
                        break;
                    }
                }
            }
        }
        if let Some(msg) = fail_msg {
            self.toast(msg, true, now);
            return false;
        }
        true
    }

    fn handle_dropped_files(&mut self, ctx: &Context, now: f64) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        for file in dropped {
            let path = file.path().to_path_buf();
            if path.as_os_str().is_empty() {
                continue;
            }
            if path.is_dir() {
                self.open_project_dir(ctx, &path.to_string_lossy(), None, None);
                self.toast("Opened dropped folder.", false, now);
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "zip" {
                if let Some(dest) = rfd::FileDialog::new()
                    .set_title("Choose folder to extract dropped .zip")
                    .pick_folder()
                {
                    match import_zip_project(
                        path.to_string_lossy().into(),
                        dest.to_string_lossy().into(),
                        &self.project_state,
                    ) {
                        Ok(info) => {
                            self.open_project_dir(ctx, &info.path, None, None);
                            self.toast("Imported .zip project.", false, now);
                        }
                        Err(err) => self.toast(err, true, now),
                    }
                }
                continue;
            }
            if is_image_ext(&path) {
                if let Some(root) = self.current_root() {
                    let fig_dir = root.join("figures");
                    if fs::create_dir_all(&fig_dir).is_ok() {
                        let orig = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "image.png".into());
                        let mut target = fig_dir.join(&orig);
                        let stem = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("image");
                        let mut n = 1usize;
                        while target.exists() {
                            target = fig_dir.join(format!("{stem}_{n}.{ext}"));
                            n += 1;
                        }
                        let final_name = target
                            .file_name()
                            .map(|x| x.to_string_lossy().into_owned())
                            .unwrap_or(orig);
                        if fs::copy(&path, &target).is_ok() {
                            self.refresh_tree_and_index();
                            if self.active_tab.is_some() {
                                self.insert_snippet_at_cursor(&format!(
                                    "\n\\begin{{figure}}[htbp]\n  \\centering\n  \\includegraphics[width=0.8\\linewidth]{{figures/{final_name}}}\n  \\caption{{Caption.}}\n\\end{{figure}}\n"
                                ));
                            }
                            self.toast(format!("Imported figures/{final_name}"), false, now);
                        }
                    }
                } else {
                    self.toast("Open a project folder before dropping images.", true, now);
                }
            }
        }
    }

    fn start_compile(&mut self, ctx: &Context, explicit_entry: Option<String>) {
        if self.project.is_none() || self.is_compiling {
            return;
        }
        let tex_files = self.collect_tex_files();
        let active = self
            .active_tab
            .as_ref()
            .and_then(|p| self.tabs.iter().find(|t| &t.path == p));
        let Some(target) = choose_compile_target(
            explicit_entry.as_deref(),
            active.map(|t| t.path.as_str()),
            active.map(|t| t.content.as_str()),
            self.entry_path.as_deref(),
            &tex_files,
        ) else {
            self.toast(
                "No .tex file found in this project.",
                true,
                ctx.input(|i| i.time),
            );
            return;
        };
        let now = ctx.input(|i| i.time);
        if !self.save_all_dirty(now) {
            return;
        }
        self.entry_path = Some(target.clone());
        self.right_open = true;
        self.is_compiling = true;
        self.compile_progress = Some("Starting compiler…".into());
        self.last_edit_for_compile = None;

        let ps = Arc::clone(&self.project_state);
        let cs = Arc::clone(&self.compile_state);
        let tx = self.bg_tx.clone();
        let engine = self.engine;
        let draft = self.draft_mode;
        let cached = self.only_cached;
        let rctx = ctx.clone();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let rctx_prog = rctx.clone();
            let cb = Arc::new(move |line: String| {
                let _ = tx_prog.send(BgEvent::CompileProgress(line));
                rctx_prog.request_repaint();
            });
            let res = compile_project(&target, Some(engine), draft, cached, &ps, &cs, cb);
            let _ = tx.send(BgEvent::CompileDone(res));
            rctx.request_repaint();
        });
    }

    fn poll_background(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let events: Vec<BgEvent> = self.bg_rx.try_iter().collect();
        for ev in events {
            match ev {
                BgEvent::CompileProgress(line) => {
                    self.compile_progress = Some(line);
                }
                BgEvent::CompileDone(res) => {
                    self.is_compiling = false;
                    self.compile_progress = None;
                    self.cache_status = Some(inspect_tectonic_cache());
                    match res {
                        Ok(outcome) => {
                            let has_diags = !outcome.diagnostics.is_empty();
                            if outcome.ok && outcome.has_pdf {
                                let entry = outcome.entry_path.clone();
                                self.compiled_entry = Some(entry.clone());
                                if let Ok(bytes) = compile::read_last_pdf(&self.compile_state) {
                                    self.pdf_state.load_pdf(ctx, bytes, 1.35);
                                }
                                self.coach_open = has_diags;
                                // Auto-trigger fast non-blocking ATS analysis on every successful compile.
                                self.run_ats_scan_async(ctx, Some(&entry));
                            } else {
                                self.coach_open = true;
                            }
                            self.last_outcome = Some(outcome);
                            self.persist_session();
                        }
                        Err(err) => {
                            self.toast(format!("Compile error: {err}"), true, now);
                        }
                    }
                }
                BgEvent::AtsDone { gen, report } => {
                    if gen == self.ats_generation {
                        self.ats_state.report = Some(report);
                    }
                }
            }
        }
        self.pdf_state.poll(ctx);
        while self.toasts.front().is_some_and(|t| t.expires_at < now) {
            self.toasts.pop_front();
        }
    }

    fn apply_accent_override(&mut self) {
        let hex = self.prefs.accent_override_hex.trim();
        let src = if hex.len() == 7 && hex.starts_with('#') {
            let r = u8::from_str_radix(&hex[1..3], 16).unwrap_or(self.accent.r);
            let g = u8::from_str_radix(&hex[3..5], 16).unwrap_or(self.accent.g);
            let b = u8::from_str_radix(&hex[5..7], 16).unwrap_or(self.accent.b);
            SystemAccent {
                hex: hex.to_string(),
                r,
                g,
                b,
                source: "custom".into(),
            }
        } else {
            self.accent.clone()
        };
        self.palette = SetloPalette::from_mode_and_accent(self.theme_mode, &src);
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let (
            sp, p, s, o, n, w, st, f, g, sz, j, az, b, i_key, u, f11, z_in, z_out, z_fit, esc,
        ) = ctx.input_mut(|inp| {
            let cmd = egui::Modifiers::COMMAND;
            let cmd_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
            let alt = egui::Modifiers::ALT;
            (
                inp.consume_key(cmd_shift, egui::Key::P),
                inp.consume_key(cmd, egui::Key::P),
                inp.consume_key(cmd, egui::Key::S),
                inp.consume_key(cmd, egui::Key::O),
                inp.consume_key(cmd, egui::Key::N),
                inp.consume_key(cmd, egui::Key::W),
                inp.consume_key(cmd_shift, egui::Key::T),
                inp.consume_key(cmd, egui::Key::F),
                inp.consume_key(cmd, egui::Key::G),
                inp.consume_key(cmd_shift, egui::Key::Z),
                inp.consume_key(cmd, egui::Key::J),
                inp.consume_key(alt, egui::Key::Z),
                inp.consume_key(cmd, egui::Key::B),
                inp.consume_key(cmd, egui::Key::I),
                inp.consume_key(cmd, egui::Key::U),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::F11),
                inp.consume_key(cmd, egui::Key::Equals) || inp.consume_key(cmd, egui::Key::Plus),
                inp.consume_key(cmd, egui::Key::Minus),
                inp.consume_key(cmd, egui::Key::Num0),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });

        if sp {
            self.palette_open = !self.palette_open;
            if self.palette_open {
                self.palette_just_opened = true;
            }
        } else if p && self.project.is_some() {
            self.quick_open = !self.quick_open;
            if self.quick_open {
                self.quick_just_opened = true;
            }
        } else if s {
            self.start_compile(ctx, None);
        } else if o {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                self.open_project_dir(ctx, &dir.to_string_lossy(), None, None);
            }
        } else if n && self.project.is_some() {
            self.rail = RailSection::Files;
            self.left_open = true;
            self.file_tree_state.new_entry_kind = Some(FileKind::File);
            self.file_tree_state.focus_new_entry = true;
        } else if w {
            if let Some(act) = self.active_tab.clone() {
                self.close_tab(&act);
            }
        } else if st && self.project.is_some() {
            self.reopen_last_closed_tab(ctx);
        } else if f && self.active_tab.is_some() {
            self.find_state.open = true;
            self.find_state.just_opened = true;
        } else if g && self.active_tab.is_some() {
            self.goto_open = true;
            self.goto_just_opened = true;
            self.goto_input = self.cursor_ln.to_string();
        } else if sz {
            self.zen_mode = !self.zen_mode;
        } else if az {
            self.prefs.word_wrap = !self.prefs.word_wrap;
            self.prefs_dirty = true;
        } else if b && self.active_tab.is_some() {
            self.wrap_at_cursor("\\textbf{", "}");
        } else if i_key && self.active_tab.is_some() {
            self.wrap_at_cursor("\\textit{", "}");
        } else if u && self.active_tab.is_some() {
            self.wrap_at_cursor("\\underline{", "}");
        } else if f11 {
            self.right_open = true;
            self.pdf_fullscreen = !self.pdf_fullscreen;
        } else if z_in {
            self.pdf_state.fit_width = false;
            self.pdf_state.zoom = (self.pdf_state.zoom + 0.15).clamp(0.5, 3.0);
        } else if z_out {
            self.pdf_state.fit_width = false;
            self.pdf_state.zoom = (self.pdf_state.zoom - 0.15).clamp(0.5, 3.0);
        } else if z_fit {
            self.pdf_state.fit_width = true;
        } else if j {
            self.do_forward_sync(ctx);
        } else if esc {
            if self.file_tree_state.new_entry_kind.is_some() {
                self.file_tree_state.new_entry_input.clear();
                self.file_tree_state.new_entry_kind = None;
            } else if self.file_tree_state.renaming_path.is_some() {
                self.file_tree_state.renaming_path = None;
            } else if self.palette_open {
                self.palette_open = false;
            } else if self.quick_open {
                self.quick_open = false;
            } else if self.goto_open {
                self.goto_open = false;
            } else if self.find_state.open {
                self.find_state.open = false;
            } else if self.settings_open {
                self.settings_open = false;
            } else if self.templates_state.open {
                self.templates_state.open = false;
            } else if self.pdf_fullscreen {
                self.pdf_fullscreen = false;
            } else if self.zen_mode {
                self.zen_mode = false;
            }
        }
    }

    fn do_forward_sync(&mut self, ctx: &Context) {
        if let Some(tab) = self.active_tab.clone() {
            if let Ok(Some(hit)) =
                synctex_forward(tab, self.cursor_ln as u32, &self.project_state, &self.compile_state)
            {
                self.pdf_state.jump_to_page(hit.page);
                let exp = ctx.input(|i| i.time) + 2.5;
                self.pdf_state.forward_highlight = Some((hit, exp));
                self.right_open = true;
            }
        }
    }
}

impl eframe::App for SetloApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_accent_override();
        self.palette.apply(&ctx);
        self.poll_background(&ctx);
        self.handle_shortcuts(&ctx);

        let now = ctx.input(|i| i.time);
        self.handle_dropped_files(&ctx, now);

        // Save recovery drafts & autosave dirty tabs
        for tab in &mut self.tabs {
            if let Some(since) = tab.dirty_since {
                let elapsed = since.elapsed().as_secs_f32();
                if elapsed >= 0.4 && !tab.draft_saved {
                    let _ = save_recovery_draft(
                        tab.path.clone(),
                        tab.content.clone(),
                        &self.project_state,
                    );
                    tab.draft_saved = true;
                }
                if elapsed >= self.prefs.autosave_delay_secs {
                    if let Some(root) = self.project_state.0.lock().ok().and_then(|g| g.clone()) {
                        if write_utf8_atomic(&root, &tab.path, &tab.content).is_ok() {
                            tab.saved_content = tab.content.clone();
                            tab.dirty_since = None;
                            tab.draft_saved = true;
                            let _ = clear_recovery_draft(tab.path.clone(), &self.project_state);
                        }
                    }
                }
            }
        }
        if self.prefs_dirty {
            save_ui_prefs(&self.prefs);
            self.prefs_dirty = false;
        }
        if self.auto_compile && !self.is_compiling {
            if let Some(since) = self.last_edit_for_compile {
                if since.elapsed().as_secs_f32() >= 1.4 {
                    self.start_compile(&ctx, None);
                }
            }
        }

        let pal = self.palette.clone();

        // Top chrome bar (clean 1px bottom hairline)
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_chrome)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                let bar_w = ui.available_width();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let brand_rect = ui
                        .allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover())
                        .0;
                    if let Some(tex) = &self.brand_tex {
                        ui.painter().image(
                            tex.id(),
                            brand_rect,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        paint_icon(ui.painter(), brand_rect, Icon::BrandMark, pal.accent);
                    }
                    ui.label(sg_heading("Setlo", 15.5, pal.ink));

                    if self.project.is_some() {
                        ui.label(sg_text("/", 13.0, pal.ink_faint));
                        let proj_name = self
                            .project
                            .as_ref()
                            .map(|p| truncate_mid(&p.name, if bar_w < 1100.0 { 12 } else { 20 }))
                            .unwrap_or_default();
                        ui.label(sg_text(proj_name, 12.5, pal.ink_muted));
                        if let Some(act) = &self.active_tab {
                            let name = act.split('/').next_back().unwrap_or(act);
                            let short = truncate_mid(name, if bar_w < 1150.0 { 14 } else { 24 });
                            ui.label(sg_text("/", 12.5, pal.ink_faint));
                            ui.label(sg_label_med(short, 12.5, pal.ink));
                        }
                    }

                    if let Some(out) = &self.last_outcome {
                        let (lbl, col) = if self.is_compiling {
                            ("Compiling…".to_string(), pal.accent)
                        } else if out.ok {
                            (format!("{} ms", out.duration_ms), pal.ok)
                        } else {
                            ("Failed".to_string(), pal.danger)
                        };
                        if status_pill(ui, &lbl, col, &pal).clicked() {
                            self.coach_open = !self.coach_open;
                        }
                    }

                    if self.project.is_some() && bar_w >= 1140.0 {
                        ui.add_space(6.0);
                        let cmd_w = (bar_w - 860.0).clamp(130.0, 220.0);
                        let (crect, cresp) =
                            ui.allocate_exact_size(egui::vec2(cmd_w, 28.0), egui::Sense::click());
                        if ui.is_rect_visible(crect) {
                            let cfill = if cresp.hovered() {
                                pal.bg_pill_hover
                            } else {
                                pal.bg_input
                            };
                            ui.painter().rect_filled(crect, 8.0, cfill);
                            ui.painter().rect_stroke(
                                crect,
                                8.0,
                                Stroke::new(
                                    1.0,
                                    if cresp.hovered() {
                                        pal.border_strong
                                    } else {
                                        pal.border_subtle
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let ir = Rect::from_center_size(
                                egui::pos2(crect.left() + 13.0, crect.center().y),
                                egui::vec2(12.5, 12.5),
                            );
                            paint_icon(ui.painter(), ir, Icon::Search, pal.ink_faint);
                            ui.painter().text(
                                egui::pos2(crect.left() + 26.0, crect.center().y),
                                egui::Align2::LEFT_CENTER,
                                "Commands…",
                                egui::FontId::proportional(11.5),
                                pal.ink_muted,
                            );
                            if cmd_w >= 190.0 {
                                ui.painter().text(
                                    egui::pos2(crect.right() - 9.0, crect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    "Ctrl+Shift+P",
                                    egui::FontId::monospace(9.5),
                                    pal.ink_faint,
                                );
                            }
                        }
                        if cresp.on_hover_text("Command Palette (Ctrl+Shift+P)").clicked() {
                            self.palette_open = true;
                            self.palette_just_opened = true;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if self.project.is_some() {
                            let can_compile = self.entry_path.is_some();
                            if compile_pill(ui, self.is_compiling, can_compile, &pal).clicked() {
                                if self.is_compiling {
                                    let _ = cancel_compile(&self.compile_state);
                                } else {
                                    self.start_compile(&ctx, None);
                                }
                            }
                        }
                        if self.project.is_some()
                            && bar_w < 1140.0
                            && icon_button(
                                ui,
                                Icon::Command,
                                26.0,
                                pal.ink_muted,
                                self.palette_open,
                                pal.bg_row_hover,
                                pal.accent_soft,
                                "Command Palette (Ctrl+Shift+P)",
                            )
                            .clicked()
                        {
                            self.palette_open = true;
                            self.palette_just_opened = true;
                        }
                        if self.project.is_some()
                            && icon_button(
                                ui,
                                Icon::Refresh,
                                26.0,
                                pal.ink_muted,
                                false,
                                pal.bg_row_hover,
                                pal.accent_soft,
                                "Refresh & compile",
                            )
                            .clicked()
                        {
                            self.refresh_tree_and_index();
                            self.start_compile(&ctx, None);
                        }
                        let t_icon = if self.theme_mode == ThemeMode::Dark {
                            Icon::Sun
                        } else {
                            Icon::Moon
                        };
                        if icon_button(
                            ui,
                            t_icon,
                            26.0,
                            pal.ink_muted,
                            false,
                            pal.bg_row_hover,
                            pal.accent_soft,
                            "Toggle Light / Dark theme",
                        )
                        .clicked()
                        {
                            self.theme_mode = match self.theme_mode {
                                ThemeMode::Light => ThemeMode::Dark,
                                ThemeMode::Dark => ThemeMode::Light,
                            };
                            self.persist_session();
                        }
                        if icon_button(
                            ui,
                            Icon::Sliders,
                            26.0,
                            pal.ink_muted,
                            self.settings_open,
                            pal.bg_row_hover,
                            pal.accent_soft,
                            "Preferences",
                        )
                        .clicked()
                        {
                            self.settings_open = true;
                        }
                        if pill_icon_label(
                            ui,
                            Icon::FilePlus,
                            "Templates",
                            self.templates_state.open,
                            &pal,
                            "New ATS Resume, Report, or Paper template",
                        )
                        .clicked()
                        {
                            self.templates_state.open = true;
                        }
                        if pill_icon_label(
                            ui,
                            Icon::FolderOpen,
                            "Open",
                            false,
                            &pal,
                            "Open project folder (Ctrl+O)",
                        )
                        .clicked()
                        {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.open_project_dir(&ctx, &dir.to_string_lossy(), None, None);
                            }
                        }

                        if self.project.is_some() && self.compilers.latexmk_available {
                            let eng_lbl = if self.engine == CompilerEngine::Latexmk {
                                "latexmk"
                            } else {
                                "Tectonic"
                            };
                            egui::ComboBox::from_id_salt("engine_combo")
                                .selected_text(eng_lbl)
                                .width(84.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.engine,
                                        CompilerEngine::Tectonic,
                                        "Tectonic",
                                    );
                                    ui.selectable_value(
                                        &mut self.engine,
                                        CompilerEngine::Latexmk,
                                        "latexmk",
                                    );
                                });
                        }

                        if self.project.is_some() {
                            let tex_files = self.collect_tex_files();
                            if !tex_files.is_empty() {
                                let selected = self
                                    .entry_path
                                    .as_deref()
                                    .and_then(|p| p.split('/').next_back())
                                    .map(|s| truncate_mid(s, 16))
                                    .unwrap_or_else(|| "main.tex".into());
                                egui::ComboBox::from_id_salt("entry_combo")
                                    .selected_text(selected)
                                    .width(120.0)
                                    .show_ui(ui, |ui| {
                                        for f in tex_files {
                                            if ui
                                                .selectable_label(
                                                    self.entry_path.as_deref()
                                                        == Some(f.as_str()),
                                                    &f,
                                                )
                                                .clicked()
                                            {
                                                self.entry_path = Some(f.clone());
                                                self.start_compile(&ctx, Some(f));
                                            }
                                        }
                                    });
                            }
                        }
                    });
                });
            });
        {
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [egui::pos2(r.left(), r.top()), egui::pos2(r.right(), r.top())],
                Stroke::new(1.0, pal.border_subtle),
            );
        }

        // Whisper-quiet status bar
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_chrome)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(16, 6)),
            )
            .show(ui, |ui| {
                let top_r = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(top_r.left() - 16.0, top_r.top() - 6.0), egui::pos2(top_r.right() + 16.0, top_r.top() - 6.0)],
                    Stroke::new(1.0, pal.border_subtle),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let active_tab_ref = self
                        .active_tab
                        .as_ref()
                        .and_then(|p| self.tabs.iter().find(|t| &t.path == p));
                    let (save_lbl, save_col) = match active_tab_ref {
                        Some(t) if t.content != t.saved_content => ("Unsaved", pal.warn),
                        Some(_) => ("Saved", pal.ok),
                        None => ("Ready", pal.ink_faint),
                    };
                    let dot_r = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover()).0;
                    ui.painter().circle_filled(dot_r.center(), 3.0, save_col);
                    ui.label(sg_label_med(save_lbl, 11.0, pal.ink_muted));

                    let eng_lbl = if self.engine == CompilerEngine::Latexmk {
                        "latexmk"
                    } else {
                        "Tectonic 0.17"
                    };
                    ui.label(sg_text(eng_lbl, 11.0, pal.ink_faint));

                    if let Some(target) = &self.entry_path {
                        let base = target.split('/').next_back().unwrap_or(target);
                        ui.label(sg_text(format!("Target · {base}"), 11.0, pal.ink_muted));
                    }
                    if let Some(rep) = &self.ats_state.report {
                        let col = if rep.score >= 80 { pal.ok } else if rep.score >= 60 { pal.warn } else { pal.danger };
                        if ui
                            .add(egui::Button::new(sg_label_med(format!("ATS · {}", rep.score), 11.0, col)).frame(false))
                            .clicked()
                        {
                            self.rail = RailSection::Ats;
                            self.left_open = true;
                        }
                    }
                    if let Some(out) = &self.last_outcome {
                        let errs = out.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
                        let col = if errs > 0 { pal.danger } else { pal.ink_muted };
                        if ui
                            .add(egui::Button::new(sg_label_med(format!("Coach · {}", out.diagnostics.len()), 11.0, col)).frame(false))
                            .clicked()
                        {
                            self.coach_open = !self.coach_open;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.label(
                            RichText::new(format!("Ln {}, Col {}", self.cursor_ln, self.cursor_col))
                                .small()
                                .monospace()
                                .color(pal.ink_muted),
                        );
                        if let Some(tab) = active_tab_ref {
                            if tab.path.to_ascii_lowercase().ends_with(".tex") {
                                let wc = count_latex_words(&tab.content);
                                ui.label(sg_text(format!("{wc} words"), 11.0, pal.ink_muted));
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(sg_text(
                                    if self.prefs.word_wrap { "Wrap" } else { "No Wrap" },
                                    11.0,
                                    pal.ink_faint,
                                ))
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.prefs.word_wrap = !self.prefs.word_wrap;
                            self.prefs_dirty = true;
                        }
                    });
                });
            });

        // Focused 2-tab Left Rail (Files & ATS) + Collapsible Sidebar
        if self.project.is_some() && !self.zen_mode && !self.pdf_fullscreen {
            let ats_dot = self.ats_state.report.as_ref().map(|r| {
                if r.score >= 80 { pal.ok } else if r.score >= 60 { pal.warn } else { pal.danger }
            });

            egui::Panel::left("rail_panel")
                .exact_size(58.0)
                .resizable(false)
                .frame(egui::Frame::new().fill(pal.bg_rail).inner_margin(Margin::symmetric(5, 10)))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for (sec, icon, lbl, dot) in [
                            (RailSection::Files, Icon::Files, "Files", None),
                            (RailSection::Ats, Icon::Check, "ATS", ats_dot),
                        ] {
                            let active = self.rail == sec && self.left_open;
                            if rail_button(ui, icon, lbl, active, dot, &pal).clicked() {
                                if active {
                                    self.left_open = false;
                                } else {
                                    self.rail = sec;
                                    self.left_open = true;
                                    if sec == RailSection::Ats && self.ats_state.report.is_none() {
                                        self.run_ats_scan_async(&ctx, None);
                                    }
                                }
                            }
                        }
                        ui.add_space(14.0);
                        if icon_button(
                            ui,
                            Icon::SidebarLeft,
                            28.0,
                            pal.ink_muted,
                            self.left_open,
                            pal.bg_row_hover,
                            pal.accent_soft,
                            "Toggle sidebar",
                        )
                        .clicked()
                        {
                            self.left_open = !self.left_open;
                        }
                        if icon_button(
                            ui,
                            Icon::SidebarRight,
                            28.0,
                            pal.ink_muted,
                            self.right_open,
                            pal.bg_row_hover,
                            pal.accent_soft,
                            "Toggle PDF pane",
                        )
                        .clicked()
                        {
                            self.right_open = !self.right_open;
                        }
                    });
                    let rr = ui.max_rect();
                    ui.painter().line_segment(
                        [egui::pos2(rr.right() + 5.0, rr.top() - 10.0), egui::pos2(rr.right() + 5.0, rr.bottom() + 10.0)],
                        Stroke::new(1.0, pal.border_subtle),
                    );
                });

            if self.left_open {
                egui::Panel::left("sidebar_panel")
                    .default_size(if self.rail == RailSection::Ats { 318.0 } else { 264.0 })
                    .min_size(224.0)
                    .max_size(480.0)
                    .resizable(true)
                    .frame(egui::Frame::new().fill(pal.bg_sidebar).inner_margin(Margin {
                        left: 16,
                        top: 14,
                        right: 12,
                        bottom: 10,
                    }))
                    .show(ui, |ui| {
                        let title = match self.rail {
                            RailSection::Files => self
                                .project
                                .as_ref()
                                .map(|p| truncate_mid(&p.name, 16))
                                .unwrap_or_else(|| "Files".to_string()),
                            RailSection::Ats => "ATS Score Checker".to_string(),
                        };
                        ui.horizontal(|ui| {
                            section_kicker(ui, &title, &pal);
                            if self.rail == RailSection::Files && self.project.is_some() {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if icon_button(ui, Icon::Refresh, 23.0, pal.ink_muted, false, pal.bg_row_hover, pal.accent_soft, "Refresh tree").clicked() {
                                        self.refresh_tree_and_index();
                                    }
                                    if icon_button(ui, Icon::Archive, 23.0, pal.ink_muted, false, pal.bg_row_hover, pal.accent_soft, "Export source .zip").clicked() {
                                        if let Some(dest) = rfd::FileDialog::new().set_file_name("project-source.zip").save_file() {
                                            let _ = export_project_zip(dest.to_string_lossy().into(), &self.project_state);
                                            self.toast("Exported source .zip.", false, now);
                                        }
                                    }
                                    if icon_button(ui, Icon::Upload, 23.0, pal.ink_muted, false, pal.bg_row_hover, pal.accent_soft, "Import image/asset").clicked() {
                                        if let (Some(src), Some(root)) = (rfd::FileDialog::new().pick_file(), self.current_root()) {
                                            let fname = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                            let fig_dir = root.join("figures");
                                            let _ = fs::create_dir_all(&fig_dir);
                                            if fs::copy(&src, fig_dir.join(&fname)).is_ok() {
                                                self.refresh_tree_and_index();
                                                self.toast(format!("Imported figures/{fname}"), false, now);
                                            }
                                        }
                                    }
                                    if icon_button(ui, Icon::FolderPlus, 23.0, pal.ink_muted, false, pal.bg_row_hover, pal.accent_soft, "New folder").clicked() {
                                        self.file_tree_state.new_entry_kind = Some(FileKind::Dir);
                                        self.file_tree_state.focus_new_entry = true;
                                    }
                                    if icon_button(ui, Icon::FilePlus, 23.0, pal.ink_muted, false, pal.bg_row_hover, pal.accent_soft, "New file (Ctrl+N)").clicked() {
                                        self.file_tree_state.new_entry_kind = Some(FileKind::File);
                                        self.file_tree_state.focus_new_entry = true;
                                    }
                                });
                            }
                        });
                        ui.add_space(6.0);

                        match self.rail {
                            RailSection::Files => {
                                let entries = self.project.as_ref().map(|p| p.entries.clone()).unwrap_or_default();
                                let act_path = self.active_image.as_ref().map(|i| i.path.clone()).or_else(|| self.active_tab.clone());
                                if let Some(act) = render_file_tree_panel(ui, &pal, &entries, act_path.as_deref(), &mut self.file_tree_state) {
                                    match act {
                                        FileTreeAction::OpenFile(rel) => self.open_file_in_tab(&ctx, &rel, true),
                                        FileTreeAction::CreateEntry { kind, path } => {
                                            if let Some(root) = self.current_root() {
                                                let res = match kind {
                                                    FileKind::Dir => create_folder_within_root(&root, &path).map(|_| ()),
                                                    FileKind::File => {
                                                        let seed = if path.ends_with(".tex") { "% New section\n" } else { "" };
                                                        project::create_utf8_file(&root, &path, seed).map(|_| ())
                                                    }
                                                };
                                                if let Err(err) = res {
                                                    self.toast(err, true, now);
                                                } else {
                                                    self.refresh_tree_and_index();
                                                    if kind == FileKind::File {
                                                        self.open_file_in_tab(&ctx, &path, false);
                                                    }
                                                }
                                            }
                                        }
                                        FileTreeAction::RenameEntry { old_path, new_path } => {
                                            if let Some(root) = self.current_root() {
                                                match rename_entry_within_root(&root, &old_path, &new_path) {
                                                    Ok(norm) => {
                                                        let old_prefix = format!("{old_path}/");
                                                        for t in &mut self.tabs {
                                                            if t.path == old_path {
                                                                t.path = norm.clone();
                                                                t.name = norm.split('/').next_back().unwrap_or(&norm).into();
                                                            } else if t.path.starts_with(&old_prefix) {
                                                                t.path = format!("{norm}{}", &t.path[old_path.len()..]);
                                                            }
                                                        }
                                                        if self.active_tab.as_deref() == Some(old_path.as_str()) {
                                                            self.active_tab = Some(norm.clone());
                                                        }
                                                        if self.entry_path.as_deref() == Some(old_path.as_str()) {
                                                            self.entry_path = Some(norm);
                                                        }
                                                        self.refresh_tree_and_index();
                                                    }
                                                    Err(err) => self.toast(err, true, now),
                                                }
                                            }
                                        }
                                        FileTreeAction::DeleteFile(rel) => {
                                            let ok = rfd::MessageDialog::new()
                                                .set_title("Delete file")
                                                .set_description(format!("Permanently delete '{rel}' from disk?"))
                                                .set_buttons(rfd::MessageButtons::YesNo)
                                                .show() == rfd::MessageDialogResult::Yes;
                                            if ok {
                                                if let Some(root) = self.current_root() {
                                                    let _ = project::delete_file_within_root(&root, &rel);
                                                    self.close_tab(&rel);
                                                    self.refresh_tree_and_index();
                                                }
                                            }
                                        }
                                        FileTreeAction::DeleteFolder(rel) => {
                                            let ok = rfd::MessageDialog::new()
                                                .set_title("Delete folder")
                                                .set_description(format!("Permanently delete folder '{rel}' and ALL files inside it?"))
                                                .set_buttons(rfd::MessageButtons::YesNo)
                                                .show() == rfd::MessageDialogResult::Yes;
                                            if ok {
                                                if let Some(root) = self.current_root() {
                                                    let _ = delete_folder_within_root(&root, &rel);
                                                    let victims: Vec<String> = self
                                                        .tabs
                                                        .iter()
                                                        .filter(|t| t.path.starts_with(&format!("{rel}/")))
                                                        .map(|t| t.path.clone())
                                                        .collect();
                                                    for v in victims {
                                                        self.close_tab(&v);
                                                    }
                                                    self.refresh_tree_and_index();
                                                }
                                            }
                                        }
                                        FileTreeAction::RunSearch => {
                                            if let Some(root) = self.current_root() {
                                                self.file_tree_state.search_matches = search_in_project(&root, &self.file_tree_state.search_query, self.file_tree_state.case_sensitive);
                                                self.file_tree_state.search_ran = true;
                                            }
                                        }
                                        FileTreeAction::RunReplaceAll => {
                                            if let Some(root) = self.current_root() {
                                                self.save_all_dirty(now);
                                                match replace_matches_in_project(&root, &self.file_tree_state.search_query, &self.file_tree_state.replace_text, self.file_tree_state.case_sensitive) {
                                                    Ok(sum) => {
                                                        self.toast(format!("Replaced {} match(es) in {} file(s).", sum.replacements, sum.files_changed), false, now);
                                                        for tab in &mut self.tabs {
                                                            if let Ok(fc) = read_utf8_file(&root, &tab.path) {
                                                                tab.content = fc.content.clone();
                                                                tab.saved_content = fc.content;
                                                            }
                                                        }
                                                    }
                                                    Err(err) => self.toast(err, true, now),
                                                }
                                            }
                                        }
                                        FileTreeAction::OpenMatch { path, line } => {
                                            self.open_file_in_tab(&ctx, &path, false);
                                            self.jump_active_to_line(line);
                                        }
                                    }
                                }
                                if let Some(tab) = self.active_tab.as_ref().and_then(|p| self.tabs.iter().find(|t| &t.path == p)) {
                                    let outline = extract_outline(&tab.content);
                                    if !outline.is_empty() {
                                        ui.add_space(6.0);
                                        hairline_h(ui, &pal);
                                        ui.add_space(6.0);
                                        section_kicker(ui, "Outline", &pal);
                                        let mut jump_ln = None;
                                        egui::ScrollArea::vertical().id_salt("outline_scroll").max_height(145.0).show(ui, |ui| {
                                            for h in outline.iter().take(40) {
                                                ui.horizontal(|ui| {
                                                    ui.add_space((h.level.saturating_sub(1) as f32) * 10.0);
                                                    if ui.add(egui::Button::new(sg_text(&h.title, 11.5, pal.ink_muted)).frame(false)).on_hover_text(format!("Line {}", h.line)).clicked() {
                                                        jump_ln = Some(h.line);
                                                    }
                                                });
                                            }
                                        });
                                        if let Some(ln) = jump_ln {
                                            self.jump_active_to_line(ln);
                                        }
                                    }
                                }
                            }
                            RailSection::Ats => {
                                let has_tex = self
                                    .active_tab
                                    .as_deref()
                                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(".tex"));
                                let act_name = self
                                    .active_tab
                                    .as_deref()
                                    .and_then(|p| p.split('/').next_back());
                                if let Some(act) = render_ats_panel(ui, &pal, has_tex, act_name, &mut self.ats_state) {
                                    match act {
                                        AtsAction::RunScan => self.run_ats_scan_async(&ctx, None),
                                        AtsAction::JumpToLine(ln) => self.jump_active_to_line(ln),
                                        AtsAction::CopyReport(txt) => {
                                            ctx.copy_text(txt);
                                            self.toast("ATS report copied.", false, now);
                                        }
                                    }
                                }
                            }
                        }
                        ui.allocate_space(egui::vec2(0.0, ui.available_height().max(0.0)));
                        let sr = ui.max_rect();
                        ui.painter().line_segment(
                            [egui::pos2(sr.right() + 12.0, sr.top() - 14.0), egui::pos2(sr.right() + 12.0, sr.bottom() + 10.0)],
                            Stroke::new(1.0, pal.border_subtle),
                        );
                    });
            }
        }

        // Right PDF drafting stage
        if self.project.is_some() && self.right_open && !self.zen_mode {
            let panel = if self.pdf_fullscreen {
                egui::Panel::right("pdf_panel")
                    .exact_size(ui.available_width().max(300.0))
                    .resizable(false)
            } else {
                egui::Panel::right("pdf_panel")
                    .default_size(520.0)
                    .min_size(300.0)
                    .max_size(980.0)
                    .resizable(true)
            };
            panel
                .frame(egui::Frame::new().fill(pal.bg_pdf_stage).inner_margin(Margin::same(0)))
                .show(ui, |ui| {
                    let pr = ui.max_rect();
                    ui.painter().line_segment(
                        [egui::pos2(pr.left(), pr.top()), egui::pos2(pr.left(), pr.bottom())],
                        Stroke::new(1.0, pal.border_subtle),
                    );
                    let comp_err = self.last_outcome.as_ref().filter(|o| !o.ok && !o.cancelled).and_then(|o| o.error.as_deref());
                    let comp_log = self.last_outcome.as_ref().map(|o| o.log.as_str()).unwrap_or("");
                    let passes = self.last_outcome.as_ref().map(|o| o.passes.as_slice()).unwrap_or(&[]);
                    let compat = self.last_outcome.as_ref().map(|o| o.compat_notes.as_slice()).unwrap_or(&[]);
                    if let Some(act) = render_pdf_panel(
                        ui,
                        &pal,
                        &mut self.pdf_state,
                        self.is_compiling,
                        self.compile_progress.as_deref(),
                        comp_err,
                        comp_log,
                        passes,
                        compat,
                        self.compiled_entry.as_deref(),
                        self.pdf_fullscreen,
                    ) {
                        match act {
                            PdfAction::ClickPoint { page, x_pt, y_pt } => {
                                if let Ok(Some(hit)) = synctex_backward(page, x_pt, y_pt, &self.project_state, &self.compile_state) {
                                    self.open_file_in_tab(&ctx, &hit.file, false);
                                    self.jump_active_to_line(hit.line as usize);
                                }
                            }
                            PdfAction::ExportPdf => {
                                if let Some(dest) = rfd::FileDialog::new().set_file_name("output.pdf").save_file() {
                                    if let Err(e) = export_pdf(&dest.to_string_lossy(), &self.compile_state) {
                                        self.toast(e, true, now);
                                    } else {
                                        self.toast("PDF exported.", false, now);
                                    }
                                }
                            }
                            PdfAction::ToggleFullscreen => self.pdf_fullscreen = !self.pdf_fullscreen,
                        }
                    }
                });
        }

        // Bottom Error Coach drawer
        if self.project.is_some() && self.coach_open && !self.pdf_fullscreen {
            egui::Panel::bottom("coach_panel")
                .default_size(220.0)
                .resizable(true)
                .frame(egui::Frame::new().fill(pal.bg_sidebar).inner_margin(Margin::symmetric(16, 12)))
                .show(ui, |ui| {
                    let cr = ui.max_rect();
                    ui.painter().line_segment(
                        [egui::pos2(cr.left() - 16.0, cr.top() - 12.0), egui::pos2(cr.right() + 16.0, cr.top() - 12.0)],
                        Stroke::new(1.0, pal.border_subtle),
                    );
                    let cards = self.last_outcome.as_ref().map(|o| o.diagnostics.clone()).unwrap_or_default();
                    let raw_log = self.last_outcome.as_ref().map(|o| o.log.clone()).unwrap_or_default();
                    if let Some(act) = render_coach_drawer(ui, &pal, &cards, &raw_log, &mut self.coach_state) {
                        match act {
                            CoachAction::Close => self.coach_open = false,
                            CoachAction::JumpTo { file, line } => {
                                if let Some(f) = file.or_else(|| self.entry_path.clone()) {
                                    self.open_file_in_tab(&ctx, &f, false);
                                    self.jump_active_to_line(line as usize);
                                }
                            }
                            CoachAction::ApplyFix(card) => {
                                let target = card.file.clone().or_else(|| self.entry_path.clone());
                                if let (Some(t), Some(root)) = (target, self.current_root()) {
                                    if let Ok(fc) = read_utf8_file(&root, &t) {
                                        let (changed, next, reason) = apply_diagnostic_fix(&fc.content, &card);
                                        if changed && write_utf8_atomic(&root, &t, &next).is_ok() {
                                            if let Some(tab) = self.tabs.iter_mut().find(|x| x.path == t) {
                                                tab.content = next.clone();
                                                tab.saved_content = next;
                                            }
                                            self.start_compile(&ctx, self.entry_path.clone());
                                        } else if let Some(msg) = reason {
                                            self.toast(msg, true, now);
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
        }

        // Center Editor (or Full-Canvas Start Screen when no project is open)
        if !self.pdf_fullscreen {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(if self.project.is_none() { pal.bg_canvas } else { pal.bg_editor })
                        .inner_margin(Margin::same(0)),
                )
                .show(ui, |ui| {
                    if self.project.is_none() {
                        paint_drafting_canvas(ui.painter(), ui.max_rect(), &pal);
                        let avail_h = ui.available_height();
                        ui.add_space((avail_h * 0.16).clamp(36.0, 128.0));
                        ui.vertical_centered(|ui| {
                            let mark = ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover()).0;
                            if let Some(tex) = &self.brand_tex {
                                ui.painter().image(
                                    tex.id(),
                                    mark,
                                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                paint_icon(ui.painter(), mark, Icon::BrandMark, pal.accent);
                            }
                            ui.add_space(18.0);
                            ui.label(sg_heading("Typeset without the guesswork.", 36.0, pal.ink));
                            ui.add_space(8.0);
                            ui.label(sg_text(
                                "Fast native Rust LaTeX studio · Bundled Tectonic · Inbuilt ATS Score Checker · Error Coach",
                                14.0,
                                pal.ink_muted,
                            ));
                            ui.add_space(28.0);

                            let cta_w = 436.0_f32.min(ui.available_width() - 32.0).max(260.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(cta_w, 36.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    if accent_cta(ui, "Open Folder", Some(Icon::FolderOpen), &pal).clicked() {
                                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                            self.open_project_dir(&ctx, &dir.to_string_lossy(), None, None);
                                        }
                                    }
                                    if surface_btn(ui, "Import .zip", Some(Icon::Archive), &pal).clicked() {
                                        if let (Some(zip_p), Some(dest)) = (
                                            rfd::FileDialog::new().add_filter("ZIP", &["zip"]).pick_file(),
                                            rfd::FileDialog::new().pick_folder(),
                                        ) {
                                            match import_zip_project(zip_p.to_string_lossy().into(), dest.to_string_lossy().into(), &self.project_state) {
                                                Ok(info) => self.open_project_dir(&ctx, &info.path, None, None),
                                                Err(err) => self.toast(err, true, now),
                                            }
                                        }
                                    }
                                    if surface_btn(ui, "New Template", Some(Icon::FilePlus), &pal).clicked() {
                                        self.templates_state.open = true;
                                    }
                                },
                            );

                            ui.add_space(14.0);
                            ui.label(sg_text(
                                "Drop any project folder, Overleaf .zip, or image onto this window.",
                                12.0,
                                pal.ink_faint,
                            ));

                            if !self.recent_projects.is_empty() {
                                ui.add_space(34.0);
                                let list_w = 500.0_f32.min(ui.available_width() - 48.0).max(260.0);
                                egui::Frame::new()
                                    .fill(pal.bg_card_strong)
                                    .stroke(Stroke::new(1.0, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(list_w);
                                        ui.horizontal(|ui| {
                                            ui.add_space(6.0);
                                            section_kicker(ui, "Recent Projects", &pal);
                                        });
                                        ui.add_space(4.0);
                                        let recents = self.recent_projects.clone();
                                        for rec in recents.iter().take(5) {
                                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(list_w, 40.0), egui::Sense::click());
                                            if resp.hovered() {
                                                ui.painter().rect_filled(rect, 8.0, pal.bg_row_hover);
                                            }
                                            let ir = Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), egui::vec2(15.0, 15.0));
                                            paint_icon(ui.painter(), ir, Icon::Folder, if resp.hovered() { pal.accent } else { pal.ink_muted });
                                            ui.painter().text(egui::pos2(ir.right() + 12.0, rect.center().y - 6.0), egui::Align2::LEFT_CENTER, &rec.name, sg_bold(12.5), pal.ink);
                                            ui.painter().text(egui::pos2(ir.right() + 12.0, rect.center().y + 8.5), egui::Align2::LEFT_CENTER, truncate_mid(&rec.path, 58), egui::FontId::monospace(10.0), pal.ink_faint);
                                            if resp.hovered() {
                                                let ar = Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(14.0, 14.0));
                                                paint_icon(ui.painter(), ar, Icon::ArrowRight, pal.accent);
                                            }
                                            if resp.clicked() {
                                                self.open_project_dir(&ctx, &rec.path, None, None);
                                            }
                                        }
                                    });
                            }

                            ui.add_space(28.0);
                            let hints_w = 420.0_f32.min(ui.available_width() - 32.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(hints_w, 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 18.0;
                                    for (key, desc) in [("Ctrl+O", "Open"), ("Ctrl+Shift+P", "Commands"), ("Ctrl+S", "Compile")] {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            egui::Frame::new()
                                                .fill(pal.bg_card_strong)
                                                .stroke(Stroke::new(1.0, pal.border_subtle))
                                                .corner_radius(CornerRadius::same(5))
                                                .inner_margin(Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(RichText::new(key).monospace().small().color(pal.ink_muted));
                                                });
                                            ui.label(sg_text(desc, 11.5, pal.ink_faint));
                                        });
                                    }
                                },
                            );
                        });
                        return;
                    }

                    editor_card_frame(&pal).show(ui, |ui| {
                        // Sleek flush tab strip (34px) with 2px active accent underline
                        if !self.tabs.is_empty() {
                            let mut close_req = None;
                            let mut open_req = None;
                            egui::Frame::new()
                                .fill(pal.bg_chrome)
                                .inner_margin(Margin::symmetric(0, 0))
                                .show(ui, |ui| {
                                    egui::ScrollArea::horizontal()
                                        .id_salt("tab_strip_scroll")
                                        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                for tab in &self.tabs {
                                                    let dirty = tab.content != tab.saved_content;
                                                    let active = self.active_tab.as_deref() == Some(tab.path.as_str())
                                                        && self.active_image.is_none();
                                                    let label_text = if dirty { format!("● {}", tab.name) } else { tab.name.clone() };
                                                    let galley = ui.painter().layout_no_wrap(
                                                        label_text,
                                                        sg_bold(11.5),
                                                        if active { pal.ink } else { pal.ink_muted },
                                                    );
                                                    let tab_w = galley.size().x + 42.0;
                                                    let (trect, tresp) = ui.allocate_exact_size(egui::vec2(tab_w, 34.0), egui::Sense::click());
                                                    if active {
                                                        ui.painter().rect_filled(trect, 0.0, pal.bg_editor);
                                                        let bar = Rect::from_min_max(
                                                            egui::pos2(trect.left(), trect.bottom() - 2.0),
                                                            egui::pos2(trect.right(), trect.bottom()),
                                                        );
                                                        ui.painter().rect_filled(bar, 0.0, pal.accent);
                                                    } else if tresp.hovered() {
                                                        ui.painter().rect_filled(trect, 0.0, pal.bg_row_hover);
                                                    }
                                                    ui.painter().line_segment(
                                                        [egui::pos2(trect.right(), trect.top() + 7.0), egui::pos2(trect.right(), trect.bottom() - 7.0)],
                                                        Stroke::new(1.0, pal.border_subtle),
                                                    );
                                                    ui.painter().galley(
                                                        egui::pos2(trect.left() + 12.0, trect.center().y - galley.size().y * 0.5),
                                                        galley,
                                                        if active { pal.ink } else { pal.ink_muted },
                                                    );
                                                    let close_rect = Rect::from_center_size(
                                                        egui::pos2(trect.right() - 14.0, trect.center().y),
                                                        egui::vec2(16.0, 16.0),
                                                    );
                                                    let close_resp = ui.interact(
                                                        close_rect,
                                                        ui.make_persistent_id(format!("tab_x:{}", tab.path)),
                                                        egui::Sense::click(),
                                                    );
                                                    if close_resp.hovered() {
                                                        ui.painter().rect_filled(close_rect, 4.0, pal.bg_row_hover);
                                                    }
                                                    if active || tresp.hovered() || close_resp.hovered() {
                                                        paint_icon(
                                                            ui.painter(),
                                                            Rect::from_center_size(close_rect.center(), egui::vec2(10.0, 10.0)),
                                                            Icon::Close,
                                                            if close_resp.hovered() { pal.ink } else { pal.ink_faint },
                                                        );
                                                    }
                                                    if close_resp.on_hover_text("Close tab (Ctrl+W)").clicked() {
                                                        close_req = Some(tab.path.clone());
                                                    } else if tresp.on_hover_text(&tab.path).clicked() {
                                                        open_req = Some(tab.path.clone());
                                                    }
                                                }
                                            });
                                        });
                                });
                            if let Some(p) = open_req {
                                self.open_file_in_tab(&ctx, &p, true);
                            }
                            if let Some(p) = close_req {
                                self.close_tab(&p);
                            }
                            hairline_h(ui, &pal);
                        }

                        if let Some(img) = &self.active_image {
                            let img_path = img.path.clone();
                            let w = img.width;
                            let h = img.height;
                            let b = img.bytes;
                            let tid = img.tex.id();
                            let mut insert_fig = false;
                            ui.add_space(SPACE_MD as f32);
                            ui.horizontal(|ui| {
                                ui.add_space(SPACE_MD as f32);
                                ui.label(sg_label_med(format!("{img_path}  ({w}×{h} px, {} KB)", b / 1024), 12.5, pal.ink));
                                if ui.small_button("Insert \\includegraphics").clicked() {
                                    insert_fig = true;
                                }
                            });
                            let max_w = (ui.available_width() - 32.0).max(120.0);
                            let scale = (max_w / w.max(1) as f32).min(1.0);
                            ui.vertical_centered(|ui| {
                                ui.add_space(SPACE_MD as f32);
                                ui.image((tid, egui::vec2(w as f32 * scale, h as f32 * scale)));
                            });
                            ui.allocate_space(egui::vec2(0.0, ui.available_height().max(0.0)));
                            if insert_fig {
                                self.active_image = None;
                                self.insert_snippet_at_cursor(&format!(
                                    "\n\\begin{{figure}}[htbp]\n  \\centering\n  \\includegraphics[width=0.8\\linewidth]{{{img_path}}}\n  \\caption{{Caption.}}\n\\end{{figure}}\n"
                                ));
                            }
                            return;
                        }

                        let Some(act_path) = self.active_tab.clone() else {
                            let avail_h = ui.available_height();
                            ui.add_space((avail_h * 0.30).clamp(40.0, 140.0));
                            ui.vertical_centered(|ui| {
                                ui.label(sg_heading("No file open", 18.0, pal.ink));
                                ui.add_space(6.0);
                                ui.label(sg_text("Pick a file from the sidebar or press Ctrl+P to Quick Open.", 12.5, pal.ink_muted));
                            });
                            return;
                        };

                        if let Some(tb) = render_format_toolbar(
                            ui,
                            &pal,
                            self.auto_compile,
                            self.draft_mode,
                            self.only_cached,
                            self.pdf_state.raw_bytes.is_some(),
                        ) {
                            match tb {
                                ToolbarAction::Insert(s) => self.insert_snippet_at_cursor(&s),
                                ToolbarAction::Wrap { prefix, suffix } => self.wrap_at_cursor(prefix, suffix),
                                ToolbarAction::OpenFind => {
                                    self.find_state.open = true;
                                    self.find_state.just_opened = true;
                                }
                                ToolbarAction::ToggleAutoCompile => self.auto_compile = !self.auto_compile,
                                ToolbarAction::ToggleDraftMode => self.draft_mode = !self.draft_mode,
                                ToolbarAction::ToggleOnlyCached => self.only_cached = !self.only_cached,
                                ToolbarAction::ForwardSync => self.do_forward_sync(&ctx),
                            }
                        }

                        let active_snapshot = self
                            .tabs
                            .iter()
                            .find(|t| t.path == act_path)
                            .map(|t| t.content.clone())
                            .unwrap_or_default();
                        if let Some(fact) = render_find_bar(ui, &pal, &active_snapshot, &mut self.find_state) {
                            match fact {
                                FindAction::JumpToMatch(s, e) => {
                                    self.pending_jump_range = Some((s, e));
                                    self.pending_focus_on_jump = false;
                                }
                                FindAction::ReplaceCurrent { start_char, end_char, replacement } => {
                                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == act_path) {
                                        let sb = char_to_byte(&tab.content, start_char);
                                        let eb = char_to_byte(&tab.content, end_char);
                                        tab.content.replace_range(sb..eb, &replacement);
                                        let next_c = start_char + replacement.chars().count();
                                        self.pending_jump_range = Some((next_c, next_c));
                                        self.pending_focus_on_jump = false;
                                        tab.dirty_since = Some(Instant::now());
                                        tab.draft_saved = false;
                                    }
                                }
                                FindAction::ReplaceAll { query, replacement, case_sensitive } => {
                                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == act_path) {
                                        let (next_text, count) = replace_all_matches(&tab.content, &query, &replacement, case_sensitive);
                                        if count > 0 {
                                            tab.content = next_text;
                                            tab.dirty_since = Some(Instant::now());
                                            tab.draft_saved = false;
                                            self.toast(format!("Replaced {count} match(es)."), false, now);
                                        }
                                    }
                                }
                                FindAction::Close => self.find_state.open = false,
                            }
                        }

                        let diags: Vec<LogCard> = self
                            .last_outcome
                            .as_ref()
                            .map(|o| {
                                o.diagnostics
                                    .iter()
                                    .filter(|d| {
                                        d.file.as_deref() == Some(act_path.as_str())
                                            || (d.file.is_none() && self.entry_path.as_deref() == Some(act_path.as_str()))
                                    })
                                    .cloned()
                                    .collect()
                            })
                            .unwrap_or_default();

                        let jump_req = self.pending_jump_range.take();
                        let focus_jump = self.pending_focus_on_jump;
                        self.pending_focus_on_jump = false;
                        let is_latex = {
                            let l = act_path.to_ascii_lowercase();
                            l.ends_with(".tex") || l.ends_with(".sty") || l.ends_with(".cls")
                        };

                        let ed_id = Self::editor_id_for(&act_path);
                        let mut completion_hit = None;
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == act_path) {
                            let res = render_latex_editor(
                                ui,
                                ed_id,
                                &mut tab.content,
                                is_latex,
                                &self.prefs,
                                &pal,
                                &diags,
                                &self.labels,
                                &self.bib_keys,
                                jump_req,
                                focus_jump,
                                self.cursor_ln,
                            );
                            self.cursor_ln = res.cursor_line;
                            self.cursor_col = res.cursor_col;
                            self.cursor_char = res.char_cursor;
                            self.selection_chars = res.selection_chars;
                            completion_hit = res.completion_choice;
                            if res.changed {
                                tab.dirty_since = Some(Instant::now());
                                tab.draft_saved = false;
                                if self.auto_compile {
                                    self.last_edit_for_compile = Some(Instant::now());
                                }
                            }
                        }
                        if let Some((kind, key)) = completion_hit {
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == act_path) {
                                let next = apply_completion_at_cursor(&mut tab.content, self.cursor_char, &kind, &key);
                                self.cursor_char = next;
                                self.pending_jump_range = Some((next, next));
                                self.pending_focus_on_jump = true;
                                tab.dirty_since = Some(Instant::now());
                                tab.draft_saved = false;
                            }
                        }
                    });
                });
        }

        // Modals
        if let Some(choice) = render_templates_modal(&ctx, &pal, &mut self.templates_state) {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                let files = generate_template_files(choice.id, &choice.title, &choice.author, &choice.institution);
                let mut first_err = None;
                for (rel, body) in files {
                    if let Err(err) = project::create_utf8_file(&dir, &rel, &body) {
                        if !err.contains("already exists") {
                            first_err = Some(err);
                        }
                    }
                }
                if let Some(err) = first_err {
                    self.toast(format!("Template warning: {err}"), true, now);
                }
                self.open_project_dir(&ctx, &dir.to_string_lossy(), Some(vec!["main.tex".into()]), Some("main.tex".into()));
            }
        }

        let prev_prefs_sig = (
            self.prefs.font_size.to_bits(),
            self.prefs.tab_size,
            self.prefs.word_wrap,
            self.prefs.autosave_delay_secs.to_bits(),
            self.prefs.accent_override_hex.clone(),
        );
        render_settings_modal(&ctx, &pal, &mut self.prefs, self.cache_status.as_ref(), &mut self.settings_open);
        let next_prefs_sig = (
            self.prefs.font_size.to_bits(),
            self.prefs.tab_size,
            self.prefs.word_wrap,
            self.prefs.autosave_delay_secs.to_bits(),
            self.prefs.accent_override_hex.clone(),
        );
        if next_prefs_sig != prev_prefs_sig {
            self.prefs_dirty = true;
        }

        let entries = self.project.as_ref().map(|p| p.entries.clone()).unwrap_or_default();
        if let Some(chosen) = render_quick_open_modal(&ctx, &pal, &mut self.quick_open, &mut self.quick_just_opened, &mut self.quick_query, &entries) {
            self.open_file_in_tab(&ctx, &chosen, true);
        }

        let max_lines = self
            .active_tab
            .as_ref()
            .and_then(|p| self.tabs.iter().find(|t| &t.path == p))
            .map(|t| t.content.split('\n').count().max(1))
            .unwrap_or(1);
        if let Some(ln) = render_goto_line_modal(&ctx, &pal, &mut self.goto_open, &mut self.goto_just_opened, &mut self.goto_input, max_lines) {
            self.jump_active_to_line(ln);
        }

        let cmds = [
            PaletteCmd { id: "open", label: "Open project folder", shortcut: "Ctrl+O" },
            PaletteCmd { id: "newfile", label: "New file in project", shortcut: "Ctrl+N" },
            PaletteCmd { id: "zip", label: "Import Overleaf / LaTeX .zip", shortcut: "" },
            PaletteCmd { id: "compile", label: "Save and compile", shortcut: "Ctrl+S" },
            PaletteCmd { id: "cancel", label: "Cancel active compile", shortcut: "" },
            PaletteCmd { id: "ats", label: "Run ATS Score Checker", shortcut: "" },
            PaletteCmd { id: "find", label: "Find & Replace in file", shortcut: "Ctrl+F" },
            PaletteCmd { id: "goto", label: "Go to line…", shortcut: "Ctrl+G" },
            PaletteCmd { id: "reopen", label: "Reopen closed tab", shortcut: "Ctrl+Shift+T" },
            PaletteCmd { id: "coach", label: "Toggle Error Coach", shortcut: "" },
            PaletteCmd { id: "templates", label: "New from Template", shortcut: "" },
            PaletteCmd { id: "prefs", label: "Preferences", shortcut: "" },
            PaletteCmd { id: "zen", label: "Toggle Zen focus mode", shortcut: "Ctrl+Shift+Z" },
            PaletteCmd { id: "fullscreen", label: "Toggle PDF reader mode", shortcut: "F11" },
            PaletteCmd { id: "theme", label: "Toggle Light / Dark theme", shortcut: "" },
            PaletteCmd { id: "wrap", label: "Toggle word wrap", shortcut: "Alt+Z" },
            PaletteCmd { id: "sync", label: "Forward SyncTeX jump to PDF", shortcut: "Ctrl+J" },
        ];
        if let Some(id) = render_command_palette(&ctx, &pal, &mut self.palette_open, &mut self.palette_just_opened, &mut self.palette_query, &cmds) {
            match id {
                "open" => if let Some(d) = rfd::FileDialog::new().pick_folder() { self.open_project_dir(&ctx, &d.to_string_lossy(), None, None); },
                "newfile" => if self.project.is_some() {
                    self.rail = RailSection::Files;
                    self.left_open = true;
                    self.file_tree_state.new_entry_kind = Some(FileKind::File);
                    self.file_tree_state.focus_new_entry = true;
                },
                "zip" => if let (Some(zp), Some(dest)) = (rfd::FileDialog::new().add_filter("ZIP", &["zip"]).pick_file(), rfd::FileDialog::new().pick_folder()) {
                    if let Ok(info) = import_zip_project(zp.to_string_lossy().into(), dest.to_string_lossy().into(), &self.project_state) {
                        self.open_project_dir(&ctx, &info.path, None, None);
                    }
                },
                "compile" => self.start_compile(&ctx, None),
                "cancel" => { let _ = cancel_compile(&self.compile_state); }
                "ats" => {
                    self.rail = RailSection::Ats;
                    self.left_open = true;
                    self.run_ats_scan_async(&ctx, None);
                }
                "find" => if self.active_tab.is_some() {
                    self.find_state.open = true;
                    self.find_state.just_opened = true;
                },
                "goto" => if self.active_tab.is_some() {
                    self.goto_open = true;
                    self.goto_just_opened = true;
                    self.goto_input = self.cursor_ln.to_string();
                },
                "reopen" => self.reopen_last_closed_tab(&ctx),
                "coach" => self.coach_open = !self.coach_open,
                "templates" => self.templates_state.open = true,
                "prefs" => self.settings_open = true,
                "zen" => self.zen_mode = !self.zen_mode,
                "fullscreen" => {
                    self.right_open = true;
                    self.pdf_fullscreen = !self.pdf_fullscreen;
                }
                "theme" => {
                    self.theme_mode = match self.theme_mode { ThemeMode::Light => ThemeMode::Dark, ThemeMode::Dark => ThemeMode::Light };
                    self.persist_session();
                }
                "wrap" => {
                    self.prefs.word_wrap = !self.prefs.word_wrap;
                    self.prefs_dirty = true;
                }
                "sync" => self.do_forward_sync(&ctx),
                _ => {}
            }
        }

        // Bottom-right floating toast notifications
        if !self.toasts.is_empty() {
            let mut dismiss_id = None;
            let t_shadow = egui::epaint::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.mode == ThemeMode::Dark { 130 } else { 32 }),
            };
            egui::Area::new(egui::Id::unique("setlo_toasts"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -38.0])
                .show(&ctx, |ui| {
                    for item in &self.toasts {
                        let dot = if item.is_err { pal.danger } else { pal.ok };
                        egui::Frame::new()
                            .fill(pal.bg_card_strong)
                            .stroke(Stroke::new(1.0, pal.border_strong))
                            .corner_radius(CornerRadius::same(10))
                            .shadow(t_shadow)
                            .inner_margin(Margin::symmetric(13, 9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.painter().circle_filled(ui.cursor().min + egui::vec2(4.0, 8.5), 3.2, dot);
                                    ui.add_space(12.0);
                                    ui.label(sg_text(&item.message, 12.0, pal.ink));
                                    ui.add_space(6.0);
                                    if icon_button(ui, Icon::Close, 18.0, pal.ink_faint, false, pal.bg_row_hover, pal.accent_soft, "Dismiss").clicked() {
                                        dismiss_id = Some(item.id);
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            if let Some(id) = dismiss_id {
                self.toasts.retain(|t| t.id != id);
            }
        }
    }
}
