use crate::core::logparse::{LogCard, Severity};
use crate::ui::icons::{icon_button, Icon};
use crate::ui::theme::{ghost_chip, hairline_h, sg_label_med, sg_text, SetloPalette, SPACE_SM};
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Color32, CornerRadius, FontId, Margin, RichText, Stroke, Ui};
use std::collections::HashMap;

pub struct EditorPrefs {
    pub font_size: f32,
    pub tab_size: usize,
    pub word_wrap: bool,
    pub autosave_delay_secs: f32,
    pub custom_ignore_words: String,
    pub accent_override_hex: String,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            font_size: 13.5,
            tab_size: 2,
            word_wrap: true,
            autosave_delay_secs: 1.2,
            custom_ignore_words: String::new(),
            accent_override_hex: String::new(),
        }
    }
}

#[derive(Default)]
pub struct FindState {
    pub open: bool,
    pub just_opened: bool,
    pub query: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub active_idx: usize,
}

pub enum FindAction {
    JumpToMatch(usize, usize),
    ReplaceCurrent { start_char: usize, end_char: usize, replacement: String },
    ReplaceAll { query: String, replacement: String, case_sensitive: bool },
    Close,
}

pub enum ToolbarAction {
    Insert(String),
    Wrap { prefix: &'static str, suffix: &'static str },
    OpenFind,
    ToggleAutoCompile,
    ToggleDraftMode,
    ToggleOnlyCached,
    ForwardSync,
}

pub struct EditorResult {
    pub changed: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub char_cursor: usize,
    pub selection_chars: Option<(usize, usize)>,
    pub completion_choice: Option<(String, String)>,
}

/// Converts a char index into a safe UTF-8 byte offset inside `text`.
pub fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

/// Converts a byte offset into a char index inside `text`.
pub fn byte_to_char(text: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(text.len());
    let safe = text
        .char_indices()
        .map(|(b, _)| b)
        .take_while(|&b| b <= clamped)
        .last()
        .unwrap_or(0);
    text[..safe].chars().count()
}

/// Converts a 1-based `(line, col)` into a character offset inside `text`.
pub fn line_col_to_char(text: &str, target_line: usize, target_col: usize) -> usize {
    let mut ln = 1usize;
    let mut col = 1usize;
    for (ci, ch) in text.chars().enumerate() {
        if ln == target_line && col >= target_col {
            return ci;
        }
        if ln > target_line {
            return ci;
        }
        if ch == '\n' {
            if ln == target_line {
                return ci;
            }
            ln += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    text.chars().count()
}

/// Finds non-overlapping `(start_char, end_char)` matches for `query` inside `text`.
pub fn find_char_matches(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = if case_sensitive {
        text.chars().collect()
    } else {
        text.chars().flat_map(char::to_lowercase).collect()
    };
    let needle: Vec<char> = if case_sensitive {
        query.chars().collect()
    } else {
        query.chars().flat_map(char::to_lowercase).collect()
    };
    if needle.is_empty() || needle.len() > hay.len() {
        return Vec::new();
    }
    // Map lowercase expanded char index back to original char index cleanly.
    let mut orig_map = Vec::with_capacity(hay.len() + 1);
    if case_sensitive {
        for i in 0..=text.chars().count() {
            orig_map.push(i);
        }
    } else {
        for (oi, ch) in text.chars().enumerate() {
            for _ in ch.to_lowercase() {
                orig_map.push(oi);
            }
        }
        orig_map.push(text.chars().count());
    }

    let mut matches = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == needle[..] {
            let s = orig_map[i];
            let e = orig_map[i + needle.len()];
            matches.push((s, e));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    matches
}

/// Replaces all occurrences of `query` with `replacement`, returning `(new_text, count)`.
pub fn replace_all_matches(
    text: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    let matches = find_char_matches(text, query, case_sensitive);
    if matches.is_empty() {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut last_byte = 0usize;
    for &(sc, ec) in &matches {
        let sb = char_to_byte(text, sc);
        let eb = char_to_byte(text, ec);
        out.push_str(&text[last_byte..sb]);
        out.push_str(replacement);
        last_byte = eb;
    }
    out.push_str(&text[last_byte..]);
    (out, matches.len())
}

/// Estimates readable prose word count inside a LaTeX buffer (ignoring comments & commands).
pub fn count_latex_words(text: &str) -> usize {
    let mut words = 0usize;
    for line in text.lines() {
        let mut content = line;
        // Strip unescaped % comments
        let bytes = line.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b'%' {
                let mut slashes = 0usize;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    slashes += 1;
                    j -= 1;
                }
                if slashes % 2 == 0 {
                    content = &line[..i];
                    break;
                }
            }
        }
        let mut chars = content.chars().peekable();
        let mut in_word = false;
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                if in_word {
                    words += 1;
                    in_word = false;
                }
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_alphabetic() || next == '@' {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
            if ch.is_alphanumeric() || ch == '\'' || ch == '-' {
                if ch.is_alphanumeric() {
                    in_word = true;
                }
            } else if in_word {
                words += 1;
                in_word = false;
            }
        }
        if in_word {
            words += 1;
        }
    }
    words
}

/// Inserts `snippet` exactly at `char_cursor` and returns the new cursor char index.
pub fn insert_at_cursor(text: &mut String, char_cursor: usize, snippet: &str) -> usize {
    let byte = char_to_byte(text, char_cursor);
    text.insert_str(byte, snippet);
    char_cursor + snippet.chars().count()
}

/// Removes up to `spaces` leading spaces (or one leading `\t`) from the line containing `char_cursor`.
pub fn unindent_line_at_cursor(text: &mut String, char_cursor: usize, spaces: usize) -> usize {
    let byte = char_to_byte(text, char_cursor);
    let line_start = text[..byte].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let mut removed = 0usize;
    let slice = &text[line_start..];
    if slice.starts_with('\t') {
        text.remove(line_start);
        removed = 1;
    } else {
        for _ in 0..spaces {
            if text[line_start..].starts_with(' ') {
                text.remove(line_start);
                removed += 1;
            } else {
                break;
            }
        }
    }
    let start_char = byte_to_char(text, line_start);
    if char_cursor >= start_char + removed {
        char_cursor - removed
    } else {
        start_char
    }
}

/// Wraps the active selection `(start, end)` with `prefix`/`suffix`, or inserts `prefix + "text" + suffix` at cursor.
pub fn wrap_selection_or_insert(
    text: &mut String,
    selection: Option<(usize, usize)>,
    cursor: usize,
    prefix: &str,
    suffix: &str,
) -> usize {
    if let Some((a, b)) = selection {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if lo < hi {
            let b_lo = char_to_byte(text, lo);
            let b_hi = char_to_byte(text, hi);
            let inner = text[b_lo..b_hi].to_string();
            let replacement = format!("{prefix}{inner}{suffix}");
            text.replace_range(b_lo..b_hi, &replacement);
            return lo + replacement.chars().count();
        }
    }
    let inner = "text";
    let replacement = format!("{prefix}{inner}{suffix}");
    let _ = insert_at_cursor(text, cursor, &replacement);
    cursor + prefix.chars().count() + inner.chars().count()
}

/// Replaces the partial fragment typed inside `\cite{...` or `\ref{...` at `char_cursor`.
pub fn apply_completion_at_cursor(
    text: &mut String,
    char_cursor: usize,
    kind: &str,
    key: &str,
) -> usize {
    let needle = if kind == "cite" { "\\cite{" } else { "\\ref{" };
    let cursor_byte = char_to_byte(text, char_cursor);
    let prefix = &text[..cursor_byte];
    if let Some(pos) = prefix.rfind(needle) {
        let start_byte = pos + needle.len();
        let frag = &prefix[start_byte..];
        if !frag.contains('}') && !frag.contains('\n') {
            let needs_close = !text[cursor_byte..].starts_with('}');
            let repl = if needs_close {
                format!("{key}}}")
            } else {
                key.to_string()
            };
            text.replace_range(start_byte..cursor_byte, &repl);
            let new_byte = start_byte + repl.len();
            return text[..new_byte].chars().count();
        }
    }
    insert_at_cursor(text, char_cursor, key)
}

pub fn render_find_bar(
    ui: &mut Ui,
    palette: &SetloPalette,
    content: &str,
    state: &mut FindState,
) -> Option<FindAction> {
    if !state.open {
        return None;
    }
    let mut action = None;
    let matches = find_char_matches(content, &state.query, state.case_sensitive);
    if matches.is_empty() {
        state.active_idx = 0;
    } else if state.active_idx >= matches.len() {
        state.active_idx = 0;
    }

    egui::Frame::new()
        .fill(palette.bg_sidebar)
        .inner_margin(Margin::symmetric(14, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let find_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("Find in file…")
                        .margin(Margin::symmetric(9, 5))
                        .desired_width(180.0),
                );
                if state.just_opened {
                    find_resp.request_focus();
                    state.just_opened = false;
                }
                if find_resp.changed() {
                    state.active_idx = 0;
                    if let Some(&(s, e)) = find_char_matches(content, &state.query, state.case_sensitive).first() {
                        action = Some(FindAction::JumpToMatch(s, e));
                    }
                }
                let enter_hit = find_resp.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter_hit && !matches.is_empty() {
                    let shift = ui.input(|i| i.modifiers.shift);
                    if shift {
                        state.active_idx = if state.active_idx == 0 { matches.len() - 1 } else { state.active_idx - 1 };
                    } else {
                        state.active_idx = (state.active_idx + 1) % matches.len();
                    }
                    let (s, e) = matches[state.active_idx];
                    action = Some(FindAction::JumpToMatch(s, e));
                }

                let count_label = if state.query.is_empty() {
                    "0 / 0".to_string()
                } else if matches.is_empty() {
                    "No match".to_string()
                } else {
                    format!("{} / {}", state.active_idx + 1, matches.len())
                };
                ui.label(sg_text(
                    count_label,
                    11.0,
                    if !state.query.is_empty() && matches.is_empty() {
                        palette.danger
                    } else {
                        palette.ink_muted
                    },
                ));

                if ghost_chip(ui, "Aa", state.case_sensitive, true, palette, "Case sensitive").clicked() {
                    state.case_sensitive = !state.case_sensitive;
                    state.active_idx = 0;
                }
                if ghost_chip(ui, "↑", false, !matches.is_empty(), palette, "Previous match (Shift+Enter)").clicked() {
                    state.active_idx = if state.active_idx == 0 { matches.len() - 1 } else { state.active_idx - 1 };
                    let (s, e) = matches[state.active_idx];
                    action = Some(FindAction::JumpToMatch(s, e));
                }
                if ghost_chip(ui, "↓", false, !matches.is_empty(), palette, "Next match (Enter)").clicked() {
                    state.active_idx = (state.active_idx + 1) % matches.len();
                    let (s, e) = matches[state.active_idx];
                    action = Some(FindAction::JumpToMatch(s, e));
                }

                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.replace)
                        .hint_text("Replace with…")
                        .margin(Margin::symmetric(9, 5))
                        .desired_width(150.0),
                );
                if ghost_chip(ui, "Replace", false, !matches.is_empty(), palette, "Replace current match").clicked() {
                    let (s, e) = matches[state.active_idx];
                    action = Some(FindAction::ReplaceCurrent {
                        start_char: s,
                        end_char: e,
                        replacement: state.replace.clone(),
                    });
                }
                if ghost_chip(ui, "All", false, !matches.is_empty(), palette, "Replace all matches in this file").clicked() {
                    action = Some(FindAction::ReplaceAll {
                        query: state.query.clone(),
                        replacement: state.replace.clone(),
                        case_sensitive: state.case_sensitive,
                    });
                }
                if icon_button(ui, Icon::Close, 22.0, palette.ink_muted, false, palette.bg_row_hover, palette.accent_soft, "Close Find (Esc)").clicked() {
                    action = Some(FindAction::Close);
                }
            });
        });
    hairline_h(ui, palette);

    action
}

pub fn render_format_toolbar(
    ui: &mut Ui,
    palette: &SetloPalette,
    auto_compile: bool,
    draft_mode: bool,
    only_cached: bool,
    can_sync: bool,
) -> Option<ToolbarAction> {
    let mut action = None;
    egui::Frame::new()
        .fill(palette.bg_editor)
        .inner_margin(Margin::symmetric(14, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.spacing_mut().item_spacing.y = 4.0;
                let sep = |ui: &mut Ui| {
                    ui.add_space(4.0);
                    let r = ui.allocate_exact_size(egui::vec2(1.0, 14.0), egui::Sense::hover()).0;
                    ui.painter().line_segment(
                        [egui::pos2(r.center().x, r.top()), egui::pos2(r.center().x, r.bottom())],
                        Stroke::new(1.0, palette.border_subtle),
                    );
                    ui.add_space(4.0);
                };

                if ghost_chip(ui, "B", false, true, palette, "Bold (Ctrl+B)").clicked() {
                    action = Some(ToolbarAction::Wrap { prefix: "\\textbf{", suffix: "}" });
                }
                if ghost_chip(ui, "I", false, true, palette, "Italic (Ctrl+I)").clicked() {
                    action = Some(ToolbarAction::Wrap { prefix: "\\textit{", suffix: "}" });
                }
                if ghost_chip(ui, "U", false, true, palette, "Underline (Ctrl+U)").clicked() {
                    action = Some(ToolbarAction::Wrap { prefix: "\\underline{", suffix: "}" });
                }
                if ghost_chip(ui, "</>", false, true, palette, "Monospace (\\texttt{})").clicked() {
                    action = Some(ToolbarAction::Wrap { prefix: "\\texttt{", suffix: "}" });
                }
                sep(ui);
                if ghost_chip(ui, "Sec", false, true, palette, "Insert \\section{}").clicked() {
                    action = Some(ToolbarAction::Insert("\n\\section{Title}\n".to_string()));
                }
                if ghost_chip(ui, "List", false, true, palette, "Insert itemize list").clicked() {
                    action = Some(ToolbarAction::Insert(
                        "\n\\begin{itemize}\n  \\item \n\\end{itemize}\n".to_string(),
                    ));
                }
                if ghost_chip(ui, "Fig", false, true, palette, "Insert figure environment").clicked() {
                    action = Some(ToolbarAction::Insert(
                        "\n\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=0.8\\linewidth]{figures/image.png}\n  \\caption{Caption.}\n  \\label{fig:label}\n\\end{figure}\n".to_string(),
                    ));
                }
                sep(ui);
                if ghost_chip(ui, "$x$", false, true, palette, "Inline math").clicked() {
                    action = Some(ToolbarAction::Wrap { prefix: "$", suffix: "$" });
                }
                if ghost_chip(ui, "Cite", false, true, palette, "Insert \\cite{}").clicked() {
                    action = Some(ToolbarAction::Insert("\\cite{}".to_string()));
                }
                if ghost_chip(ui, "Ref", false, true, palette, "Insert \\ref{}").clicked() {
                    action = Some(ToolbarAction::Insert("\\ref{}".to_string()));
                }
                ui.menu_button(sg_label_med("Ω", 12.0, palette.ink_muted), |ui| {
                    let syms = [
                        ("α", "\\alpha"), ("β", "\\beta"), ("γ", "\\gamma"), ("θ", "\\theta"),
                        ("λ", "\\lambda"), ("σ", "\\sigma"), ("π", "\\pi"), ("Ω", "\\Omega"),
                        ("≤", "\\leq"), ("≥", "\\geq"), ("≠", "\\neq"), ("≈", "\\approx"),
                        ("→", "\\rightarrow"), ("⇒", "\\Rightarrow"), ("∞", "\\infty"), ("∑", "\\sum"),
                    ];
                    egui::Grid::new("sym_grid").spacing([6.0, 4.0]).show(ui, |ui| {
                        for (idx, (lbl, tex)) in syms.iter().enumerate() {
                            if ghost_chip(ui, lbl, false, true, palette, tex).clicked() {
                                action = Some(ToolbarAction::Insert((*tex).to_string()));
                                ui.close();
                            }
                            if (idx + 1) % 4 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
                if ghost_chip(ui, "Find", false, true, palette, "Find & Replace (Ctrl+F)").clicked() {
                    action = Some(ToolbarAction::OpenFind);
                }
                sep(ui);
                if ghost_chip(ui, "Auto", auto_compile, true, palette, "Auto-compile 1.4 s after typing").clicked() {
                    action = Some(ToolbarAction::ToggleAutoCompile);
                }
                if ghost_chip(ui, "Draft", draft_mode, true, palette, "Fast single-pass (-r 0)").clicked() {
                    action = Some(ToolbarAction::ToggleDraftMode);
                }
                if ghost_chip(ui, "Offline", only_cached, true, palette, "Cached packages only (-C)").clicked() {
                    action = Some(ToolbarAction::ToggleOnlyCached);
                }
                if ghost_chip(ui, "Sync", false, can_sync, palette, "Jump from cursor line to PDF (Ctrl+J)").clicked() {
                    action = Some(ToolbarAction::ForwardSync);
                }
            });
        });
    hairline_h(ui, palette);
    action
}

pub fn build_latex_layout_job(
    text: &str,
    font_size: f32,
    wrap_width: f32,
    palette: &SetloPalette,
    diag_by_line: &HashMap<usize, Severity>,
    active_line: usize,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(font_size);
    let lines: Vec<&str> = text.split('\n').collect();

    for (line_idx, line) in lines.iter().enumerate() {
        let line_no = line_idx + 1;
        let line_sev = diag_by_line.get(&line_no).copied();
        let underline = match line_sev {
            Some(Severity::Error) => Stroke::new(1.6, palette.danger),
            Some(Severity::Warning) => Stroke::new(1.2, palette.warn),
            _ => Stroke::NONE,
        };
        let bg = if line_sev == Some(Severity::Error) {
            Color32::from_rgba_unmultiplied(palette.danger.r(), palette.danger.g(), palette.danger.b(), 22)
        } else if line_no == active_line {
            palette.bg_current_line
        } else {
            Color32::TRANSPARENT
        };

        append_highlighted_line(&mut job, line, &font, palette, underline, bg);
        if line_idx + 1 < lines.len() {
            job.append(
                "\n",
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: palette.ink,
                    background: bg,
                    ..Default::default()
                },
            );
        }
    }
    job
}

fn append_highlighted_line(
    job: &mut LayoutJob,
    line: &str,
    font: &FontId,
    palette: &SetloPalette,
    underline: Stroke,
    bg: Color32,
) {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut in_math = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            let mut slashes = 0usize;
            let mut j = i;
            while j > 0 && bytes[j - 1] == b'\\' {
                slashes += 1;
                j -= 1;
            }
            if slashes % 2 == 0 {
                push_seg(job, &line[i..], font, palette.syn_comment, underline, bg, true);
                return;
            }
        }
        if b == b'$' {
            in_math = !in_math;
            push_seg(job, "$", font, palette.syn_math, underline, bg, false);
            i += 1;
            continue;
        }
        if b == b'\\' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'@') {
                i += 1;
            }
            if i == start + 1 && i < bytes.len() {
                i += 1;
            }
            let token = &line[start..i];
            let color = if token == "\\begin" || token == "\\end" {
                palette.syn_env
            } else {
                palette.syn_cmd
            };
            push_seg(job, token, font, color, underline, bg, false);
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']') {
            push_seg(job, &line[i..i + 1], font, palette.syn_brace, underline, bg, false);
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() {
            if matches!(bytes[i], b'%' | b'$' | b'\\' | b'{' | b'}' | b'[' | b']') {
                break;
            }
            i += 1;
        }
        let color = if in_math { palette.syn_math } else { palette.ink };
        push_seg(job, &line[start..i], font, color, underline, bg, false);
    }
}

fn push_seg(
    job: &mut LayoutJob,
    text: &str,
    font: &FontId,
    color: Color32,
    underline: Stroke,
    background: Color32,
    italics: bool,
) {
    if text.is_empty() {
        return;
    }
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font.clone(),
            color,
            underline,
            background,
            italics,
            ..Default::default()
        },
    );
}

/// Renders the syntax-highlighted LaTeX editor with pixel-aligned gutter dots,
/// current-line tint, Tab / Shift+Tab indentation, cursor/selection jump requests,
/// and `\cite`/`\ref` completion strip.
#[allow(clippy::too_many_arguments)]
pub fn render_latex_editor(
    ui: &mut Ui,
    editor_id: egui::Id,
    content: &mut String,
    is_latex: bool,
    prefs: &EditorPrefs,
    palette: &SetloPalette,
    diagnostics: &[LogCard],
    labels: &[String],
    bib_keys: &[String],
    jump_to_range: Option<(usize, usize)>,
    focus_on_jump: bool,
    last_active_line: usize,
) -> EditorResult {
    let mut diag_by_line = HashMap::new();
    for d in diagnostics {
        if let Some(ln) = d.line {
            let entry = diag_by_line.entry(ln as usize).or_insert(d.severity);
            if d.severity == Severity::Error {
                *entry = Severity::Error;
            }
        }
    }

    // Apply programmatic cursor / selection jump (Coach, Outline, Search, SyncTeX, Find, Go-to-Line).
    let mut should_scroll_to_line = None;
    let total_chars = content.chars().count();
    if let Some((start_c, end_c)) = jump_to_range {
        let s = start_c.min(total_chars);
        let e = end_c.min(total_chars);
        let mut state = egui::TextEdit::load_state(ui.ctx(), editor_id).unwrap_or_default();
        if s == e {
            state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(s))));
        } else {
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(s), CCursor::new(e))));
        }
        state.store(ui.ctx(), editor_id);
        if focus_on_jump {
            ui.memory_mut(|m| m.request_focus(editor_id));
        }
        let b = char_to_byte(content, s);
        should_scroll_to_line = Some(content[..b].bytes().filter(|&c| c == b'\n').count() + 1);
    }

    // Intercept Tab / Shift+Tab inside focused editor for clean indentation.
    let mut tab_changed = false;
    let has_focus = ui.memory(|m| m.has_focus(editor_id));
    if has_focus {
        let shift_tab = ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
        let plain_tab = !shift_tab && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
        if shift_tab || plain_tab {
            if let Some(state) = egui::TextEdit::load_state(ui.ctx(), editor_id) {
                let cursor = state
                    .cursor
                    .char_range()
                    .map(|r| {
                        let c: usize = r.primary.index.into();
                        c
                    })
                    .unwrap_or(0);
                let width = prefs.tab_size.max(2);
                let next_cur = if plain_tab {
                    insert_at_cursor(content, cursor, &" ".repeat(width))
                } else {
                    unindent_line_at_cursor(content, cursor, width)
                };
                let mut next_state = state;
                next_state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(next_cur))));
                next_state.store(ui.ctx(), editor_id);
                tab_changed = true;
            }
        }
    }

    let line_count = content.split('\n').count().max(1);
    let gutter_digits = line_count.to_string().len().max(2);
    let pal_clone = palette.clone();
    let diag_clone = diag_by_line.clone();
    let font_size = prefs.font_size;
    let wrap = prefs.word_wrap;
    let mono_font = FontId::monospace(font_size);
    let row_height = ui.fonts_mut(|f| f.row_height(&mono_font)).max(font_size * 1.25);

    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
        let s = text.as_str();
        let w = if wrap { wrap_width } else { f32::INFINITY };
        let job = if is_latex {
            build_latex_layout_job(s, font_size, w, &pal_clone, &diag_clone, last_active_line)
        } else {
            LayoutJob::simple(s.to_string(), FontId::monospace(font_size), pal_clone.ink, w)
        };
        ui.fonts_mut(|f| f.layout_job(job))
    };

    let mut changed = tab_changed;
    let mut cursor_line = last_active_line;
    let mut cursor_col = 1usize;
    let mut char_cursor = 0usize;
    let mut selection_chars = None;
    let mut completion_choice = None;
    let mut completion_ctx: Option<(&'static str, String)> = None;

    let mut scroll = egui::ScrollArea::both()
        .id_salt(editor_id)
        .auto_shrink([false, false]);
    if let Some(ln) = should_scroll_to_line {
        scroll = scroll.vertical_scroll_offset(((ln.saturating_sub(5)) as f32 * row_height).max(0.0));
    }

    let avail_h = ui.available_height().max(220.0);
    let min_rows = ((avail_h / row_height).floor() as usize).max(16);

    scroll.show(ui, |ui| {
        ui.add_space(14.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(14.0);
            let mut gutter = String::with_capacity(line_count * (gutter_digits + 2));
            for i in 1..=line_count {
                let marker = match diag_by_line.get(&i) {
                    Some(Severity::Error) => "●",
                    Some(Severity::Warning) => "•",
                    _ => " ",
                };
                gutter.push_str(&format!("{marker}{i:>gutter_digits$}"));
                if i < line_count {
                    gutter.push('\n');
                }
            }
            ui.add(
                egui::Label::new(
                    RichText::new(gutter)
                        .font(mono_font.clone())
                        .color(palette.ink_faint),
                )
                .selectable(false),
            );
            ui.add_space(12.0);
            let sep_rect = ui.available_rect_before_wrap();
            let sep_bottom = sep_rect.bottom().max(sep_rect.top() + line_count as f32 * row_height + 40.0);
            ui.painter().line_segment(
                [egui::pos2(sep_rect.left(), sep_rect.top() - 6.0), egui::pos2(sep_rect.left(), sep_bottom)],
                Stroke::new(1.0, palette.border_subtle),
            );
            ui.add_space(14.0);

            let out = egui::TextEdit::multiline(content)
                .id(editor_id)
                .font(mono_font.clone())
                .margin(Margin::ZERO)
                .frame(egui::Frame::NONE)
                .desired_width((ui.available_width() - 20.0).max(160.0))
                .desired_rows(min_rows)
                .lock_focus(true)
                .layouter(&mut layouter)
                .show(ui);
            changed |= out.response.changed();

            if let Some(range) = out.cursor_range {
                let p_idx: usize = range.primary.index.into();
                let s_idx: usize = range.secondary.index.into();
                char_cursor = p_idx;
                if p_idx != s_idx {
                    selection_chars = Some((p_idx, s_idx));
                }
                let mut seen = 0usize;
                let mut ln = 1usize;
                let mut col = 1usize;
                for ch in content.chars() {
                    if seen >= p_idx {
                        break;
                    }
                    if ch == '\n' {
                        ln += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    seen += 1;
                }
                cursor_line = ln;
                cursor_col = col;

                let byte_idx = char_to_byte(content, p_idx);
                let prefix = &content[..byte_idx];
                if let Some(pos) = prefix.rfind("\\cite{") {
                    let frag = &prefix[pos + 6..];
                    if !frag.contains('}') && !frag.contains('\n') {
                        completion_ctx = Some(("cite", frag.to_string()));
                    }
                } else if let Some(pos) = prefix.rfind("\\ref{") {
                    let frag = &prefix[pos + 5..];
                    if !frag.contains('}') && !frag.contains('\n') {
                        completion_ctx = Some(("ref", frag.to_string()));
                    }
                }
            }
            ui.add_space(12.0);
        });
        ui.add_space(28.0);
    });

    if let Some((kind, frag)) = completion_ctx {
        let pool = if kind == "cite" { bib_keys } else { labels };
        let matches: Vec<&String> = pool
            .iter()
            .filter(|k| k.to_ascii_lowercase().contains(&frag.to_ascii_lowercase()))
            .take(8)
            .collect();
        if !matches.is_empty() {
            egui::Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, SPACE_SM))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(sg_label_med(format!("Insert \\{kind}:"), 11.5, palette.accent));
                        for k in matches {
                            if ui.small_button(k).clicked() {
                                completion_choice = Some((kind.to_string(), k.clone()));
                            }
                        }
                    });
                });
        }
    }

    EditorResult {
        changed,
        cursor_line,
        cursor_col,
        char_cursor,
        selection_chars,
        completion_choice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_wraps_and_completes_at_cursor() {
        let mut s = "Hello world".to_string();
        let cur = insert_at_cursor(&mut s, 6, "Rust ");
        assert_eq!(s, "Hello Rust world");
        assert_eq!(cur, 11);

        let mut w = "bold word here".to_string();
        let end = wrap_selection_or_insert(&mut w, Some((5, 9)), 0, "\\textbf{", "}");
        assert_eq!(w, "bold \\textbf{word} here");
        assert!(end > 9);

        let mut c = "See \\cite{smi} next.".to_string();
        let after = apply_completion_at_cursor(&mut c, 13, "cite", "smith2024");
        assert_eq!(c, "See \\cite{smith2024} next.");
        assert_eq!(after, 19);

        assert_eq!(line_col_to_char("abc\ndefg\nhi", 2, 3), 6);
    }

    #[test]
    fn finds_and_replaces_case_sensitively_and_insensitively() {
        let sample = "Alpha alpha ALPHA café";
        let ci = find_char_matches(sample, "alpha", false);
        assert_eq!(ci, vec![(0, 5), (6, 11), (12, 17)]);
        let cs = find_char_matches(sample, "alpha", true);
        assert_eq!(cs, vec![(6, 11)]);
        let (replaced, count) = replace_all_matches(sample, "alpha", "beta", false);
        assert_eq!(count, 3);
        assert_eq!(replaced, "beta beta beta café");
    }

    #[test]
    fn unindents_spaces_and_tabs_cleanly() {
        let mut s = "    hello\n\tworld".to_string();
        let cur = unindent_line_at_cursor(&mut s, 7, 2);
        assert_eq!(s, "  hello\n\tworld");
        assert_eq!(cur, 5);
        let cur2 = unindent_line_at_cursor(&mut s, 11, 2);
        assert_eq!(s, "  hello\nworld");
        assert_eq!(cur2, 10);
    }

    #[test]
    fn counts_latex_words_ignoring_comments_and_commands() {
        let tex = r#"
\section{Introduction} % ignored comment words
This paper presents a fast editor.
\textbf{Setlo} compiles documents! \% still counted
"#;
        // Introduction, This, paper, presents, a, fast, editor, Setlo, compiles, documents, still, counted
        assert_eq!(count_latex_words(tex), 12);
    }
}
