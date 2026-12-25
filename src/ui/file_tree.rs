use crate::core::project::{FileKind, FileNode, SearchMatch};
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::theme::{
    ghost_chip, hairline_h, segmented_control, sg_medium, sg_text, SetloPalette,
};
use egui::{pos2, vec2, Color32, Margin, Rect, Sense, Ui};

pub enum FileTreeAction {
    OpenFile(String),
    RenameEntry { old_path: String, new_path: String },
    DeleteFile(String),
    DeleteFolder(String),
    CreateEntry { kind: FileKind, path: String },
    RunSearch,
    RunReplaceAll,
    OpenMatch { path: String, line: usize },
}

pub struct FileTreeState {
    pub show_search: bool,
    pub new_entry_kind: Option<FileKind>,
    pub new_entry_input: String,
    pub focus_new_entry: bool,
    pub renaming_path: Option<String>,
    pub rename_input: String,
    pub focus_rename: bool,
    pub search_query: String,
    pub replace_text: String,
    pub case_sensitive: bool,
    pub search_matches: Vec<SearchMatch>,
    pub search_ran: bool,
}

impl Default for FileTreeState {
    fn default() -> Self {
        Self {
            show_search: false,
            new_entry_kind: None,
            new_entry_input: String::new(),
            focus_new_entry: false,
            renaming_path: None,
            rename_input: String::new(),
            focus_rename: false,
            search_query: String::new(),
            replace_text: String::new(),
            case_sensitive: false,
            search_matches: Vec::new(),
            search_ran: false,
        }
    }
}

pub fn render_file_tree_panel(
    ui: &mut Ui,
    palette: &SetloPalette,
    entries: &[FileNode],
    active_path: Option<&str>,
    state: &mut FileTreeState,
) -> Option<FileTreeAction> {
    let mut action: Option<FileTreeAction> = None;

    let sel = if state.show_search { 1 } else { 0 };
    if let Some(next) = segmented_control(ui, &["Files", "Search"], sel, palette) {
        state.show_search = next == 1;
    }
    ui.add_space(10.0);

    if state.show_search {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.search_query)
                    .hint_text("Find across project…")
                    .margin(Margin::symmetric(9, 6))
                    .desired_width((ui.available_width() - 34.0).max(60.0)),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                action = Some(FileTreeAction::RunSearch);
            }
            if ghost_chip(ui, "Aa", state.case_sensitive, true, palette, "Match case").clicked() {
                state.case_sensitive = !state.case_sensitive;
            }
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.replace_text)
                .hint_text("Replace with…")
                .margin(Margin::symmetric(9, 6))
                .desired_width(ui.available_width()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ghost_chip(ui, "Find", true, true, palette, "Search project").clicked() {
                action = Some(FileTreeAction::RunSearch);
            }
            if ghost_chip(
                ui,
                "Replace All",
                false,
                !state.search_query.trim().is_empty(),
                palette,
                "Replace all matches across project",
            )
            .clicked()
            {
                action = Some(FileTreeAction::RunReplaceAll);
            }
        });
        ui.add_space(8.0);
        hairline_h(ui, palette);
        ui.add_space(6.0);

        egui::ScrollArea::vertical().id_salt("search_scroll").show(ui, |ui| {
            if state.search_matches.is_empty() {
                let msg = if state.search_ran {
                    "No matches found."
                } else {
                    "Search .tex, .bib, .sty, and .cls files."
                };
                ui.label(sg_text(msg, 11.5, palette.ink_faint));
            } else {
                ui.label(sg_text(
                    format!("{} match(es)", state.search_matches.len()),
                    11.0,
                    palette.ink_muted,
                ));
                ui.add_space(6.0);
                for m in &state.search_matches {
                    let fname = m.path.split('/').next_back().unwrap_or(&m.path);
                    let row_text = format!("{fname}:{}", m.line);
                    let preview = m.preview.trim();
                    let resp = ui
                        .allocate_ui_with_layout(
                            vec2(ui.available_width(), 38.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let (rect, r) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 36.0),
                                    Sense::click(),
                                );
                                if r.hovered() {
                                    ui.painter().rect_filled(rect, 6.0, palette.bg_row_hover);
                                }
                                ui.painter().text(
                                    pos2(rect.left() + 8.0, rect.top() + 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    &row_text,
                                    sg_medium(11.0),
                                    palette.accent,
                                );
                                ui.painter().text(
                                    pos2(rect.left() + 8.0, rect.top() + 25.0),
                                    egui::Align2::LEFT_CENTER,
                                    preview,
                                    egui::FontId::monospace(10.5),
                                    palette.ink_muted,
                                );
                                r
                            },
                        )
                        .inner;
                    if resp.on_hover_text(&m.path).clicked() {
                        action = Some(FileTreeAction::OpenMatch {
                            path: m.path.clone(),
                            line: m.line as usize,
                        });
                    }
                }
            }
        });
        return action;
    }

    if let Some(kind) = state.new_entry_kind {
        let hint = match kind {
            FileKind::Dir => "figures",
            FileKind::File => "chapters/intro.tex",
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.new_entry_input)
                    .hint_text(hint)
                    .margin(Margin::symmetric(8, 5))
                    .desired_width((ui.available_width() - 64.0).max(60.0)),
            );
            if state.focus_new_entry {
                resp.request_focus();
                state.focus_new_entry = false;
            }
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if esc {
                state.new_entry_input.clear();
                state.new_entry_kind = None;
            } else if (ghost_chip(ui, "Add", true, !state.new_entry_input.trim().is_empty(), palette, "Create").clicked()
                || enter)
                && !state.new_entry_input.trim().is_empty()
            {
                action = Some(FileTreeAction::CreateEntry {
                    kind,
                    path: state.new_entry_input.trim().to_string(),
                });
                state.new_entry_input.clear();
                state.new_entry_kind = None;
            }
            if icon_button(
                ui,
                Icon::Close,
                20.0,
                palette.ink_muted,
                false,
                palette.bg_row_hover,
                palette.accent_soft,
                "Cancel",
            )
            .clicked()
            {
                state.new_entry_input.clear();
                state.new_entry_kind = None;
            }
        });
        ui.add_space(6.0);
    }

    egui::ScrollArea::vertical().id_salt("tree_scroll").show(ui, |ui| {
        render_nodes(ui, palette, entries, active_path, state, 0, &mut action);
    });

    action
}

fn file_icon_and_color(name: &str, is_active: bool, palette: &SetloPalette) -> (Icon, Color32, Color32) {
    let lower = name.to_ascii_lowercase();
    let (icon, tint) = if lower.ends_with(".bib") {
        (Icon::Refs, palette.syn_env)
    } else if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".gif")
        || lower.ends_with(".bmp")
    {
        (Icon::Image, palette.syn_math)
    } else if lower.ends_with(".sty") || lower.ends_with(".cls") {
        (Icon::FileCode, palette.syn_cmd)
    } else {
        (Icon::Files, palette.ink_faint)
    };
    if is_active {
        (icon, palette.accent, palette.ink)
    } else {
        (icon, tint, palette.ink_muted)
    }
}

fn render_nodes(
    ui: &mut Ui,
    palette: &SetloPalette,
    nodes: &[FileNode],
    active_path: Option<&str>,
    state: &mut FileTreeState,
    depth: usize,
    action: &mut Option<FileTreeAction>,
) {
    for node in nodes {
        let is_renaming = state.renaming_path.as_deref() == Some(node.path.as_str());
        if is_renaming {
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 14.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.rename_input)
                        .margin(Margin::symmetric(6, 4))
                        .desired_width((ui.available_width() - 56.0).max(50.0)),
                );
                if state.focus_rename {
                    resp.request_focus();
                    state.focus_rename = false;
                }
                let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if esc {
                    state.renaming_path = None;
                } else if (ghost_chip(ui, "OK", true, !state.rename_input.trim().is_empty(), palette, "Confirm rename").clicked()
                    || enter)
                    && !state.rename_input.trim().is_empty()
                {
                    *action = Some(FileTreeAction::RenameEntry {
                        old_path: node.path.clone(),
                        new_path: state.rename_input.trim().to_string(),
                    });
                    state.renaming_path = None;
                }
                if icon_button(
                    ui,
                    Icon::Close,
                    18.0,
                    palette.ink_muted,
                    false,
                    palette.bg_row_hover,
                    palette.accent_soft,
                    "Cancel",
                )
                .clicked()
                {
                    state.renaming_path = None;
                }
            });
            continue;
        }

        match node.kind {
            FileKind::Dir => {
                let id = ui.make_persistent_id(format!("dir:{}", node.path));
                let header = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    depth < 1,
                );
                let resp = header.show_header(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let ir = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover()).0;
                        paint_icon(ui.painter(), ir, Icon::Folder, palette.ink_faint);
                        ui.label(sg_text(&node.name, 12.0, palette.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 1.0;
                            if icon_button(ui, Icon::Trash, 18.0, palette.ink_faint, false, palette.bg_row_hover, palette.accent_soft, "Delete folder").clicked() {
                                *action = Some(FileTreeAction::DeleteFolder(node.path.clone()));
                            }
                            if icon_button(ui, Icon::Edit, 18.0, palette.ink_faint, false, palette.bg_row_hover, palette.accent_soft, "Rename folder").clicked() {
                                state.renaming_path = Some(node.path.clone());
                                state.rename_input = node.path.clone();
                                state.focus_rename = true;
                            }
                        });
                    });
                });
                resp.body(|ui| {
                    if let Some(children) = &node.children {
                        render_nodes(ui, palette, children, active_path, state, depth + 1, action);
                    }
                });
            }
            FileKind::File => {
                let is_active = active_path == Some(node.path.as_str());
                let (icon, icon_col, text_col) = file_icon_and_color(&node.name, is_active, palette);
                let row_h = 26.0;
                let indent = depth as f32 * 14.0;
                let full_w = ui.available_width();
                let (row_rect, row_resp) = ui.allocate_exact_size(vec2(full_w, row_h), Sense::click());
                let hovered = ui.rect_contains_pointer(row_rect);

                if is_active {
                    ui.painter().rect_filled(row_rect, 6.0, palette.accent_soft);
                    let bar = Rect::from_min_max(
                        pos2(row_rect.left() + 2.0, row_rect.top() + 5.0),
                        pos2(row_rect.left() + 4.0, row_rect.bottom() - 5.0),
                    );
                    ui.painter().rect_filled(bar, 1.0, palette.accent);
                } else if hovered {
                    ui.painter().rect_filled(row_rect, 6.0, palette.bg_row_hover);
                }

                let ir = Rect::from_center_size(
                    pos2(row_rect.left() + 14.0 + indent, row_rect.center().y),
                    vec2(13.0, 13.0),
                );
                paint_icon(ui.painter(), ir, icon, icon_col);

                let font = if is_active {
                    sg_medium(12.0)
                } else {
                    egui::FontId::proportional(12.0)
                };
                let max_text_x = if hovered { row_rect.right() - 44.0 } else { row_rect.right() - 8.0 };
                let text_clip = Rect::from_min_max(
                    pos2(ir.right() + 7.0, row_rect.top()),
                    pos2(max_text_x.max(ir.right() + 20.0), row_rect.bottom()),
                );
                ui.painter().with_clip_rect(text_clip).text(
                    pos2(text_clip.left(), row_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &node.name,
                    font,
                    if hovered && !is_active { palette.ink } else { text_col },
                );

                // Hover-only Rename / Delete icons (clean, uncluttered tree at rest!)
                let mut icon_clicked = false;
                if hovered {
                    let del_rect = Rect::from_center_size(
                        pos2(row_rect.right() - 12.0, row_rect.center().y),
                        vec2(18.0, 18.0),
                    );
                    let edit_rect = Rect::from_center_size(
                        pos2(row_rect.right() - 32.0, row_rect.center().y),
                        vec2(18.0, 18.0),
                    );
                    let edit_resp = ui.interact(edit_rect, ui.make_persistent_id(format!("ed:{}", node.path)), Sense::click());
                    let del_resp = ui.interact(del_rect, ui.make_persistent_id(format!("dl:{}", node.path)), Sense::click());
                    if edit_resp.hovered() {
                        ui.painter().rect_filled(edit_rect, 4.0, palette.bg_pill_hover);
                    }
                    if del_resp.hovered() {
                        ui.painter().rect_filled(del_rect, 4.0, Color32::from_rgba_unmultiplied(palette.danger.r(), palette.danger.g(), palette.danger.b(), 32));
                    }
                    paint_icon(ui.painter(), Rect::from_center_size(edit_rect.center(), vec2(11.0, 11.0)), Icon::Edit, palette.ink_muted);
                    paint_icon(ui.painter(), Rect::from_center_size(del_rect.center(), vec2(11.0, 11.0)), Icon::Trash, if del_resp.hovered() { palette.danger } else { palette.ink_muted });
                    if edit_resp.on_hover_text("Rename").clicked() {
                        state.renaming_path = Some(node.path.clone());
                        state.rename_input = node.path.clone();
                        state.focus_rename = true;
                        icon_clicked = true;
                    } else if del_resp.on_hover_text("Delete").clicked() {
                        *action = Some(FileTreeAction::DeleteFile(node.path.clone()));
                        icon_clicked = true;
                    }
                }
                if !icon_clicked && row_resp.on_hover_text(&node.path).clicked() {
                    *action = Some(FileTreeAction::OpenFile(node.path.clone()));
                }
            }
        }
    }
}
