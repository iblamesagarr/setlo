use crate::core::compile::CacheStatus;
use crate::core::project::FileNode;
use crate::ui::editor::EditorPrefs;
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::theme::{
    accent_cta, draw_modal_scrim, ghost_chip, hairline_h, section_kicker, segmented_control,
    sg_bold, sg_heading, sg_medium, sg_text, SetloPalette, ThemeMode,
};
use egui::{pos2, vec2, Context, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke};

pub fn render_settings_modal(
    ctx: &Context,
    palette: &SetloPalette,
    prefs: &mut EditorPrefs,
    cache_status: Option<&CacheStatus>,
    open: &mut bool,
) {
    if !*open {
        return;
    }
    let mut keep_open = *open;

    if draw_modal_scrim(ctx, palette, "scrim_settings") {
        keep_open = false;
    }

    let modal_shadow = egui::epaint::Shadow {
        offset: [0, 16],
        blur: 42,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(
            0,
            0,
            0,
            if palette.mode == ThemeMode::Dark { 165 } else { 42 },
        ),
    };

    egui::Area::new(egui::Id::unique("setlo_settings_sheet"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border_strong))
                .corner_radius(CornerRadius::same(14))
                .shadow(modal_shadow)
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(440.0);
                    ui.spacing_mut().item_spacing.y = 10.0;

                    ui.horizontal(|ui| {
                        ui.label(sg_heading("Preferences", 17.0, palette.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Close,
                                26.0,
                                palette.ink_muted,
                                false,
                                palette.bg_row_hover,
                                palette.accent_soft,
                                "Close (Esc)",
                            )
                            .clicked()
                            {
                                keep_open = false;
                            }
                        });
                    });
                    hairline_h(ui, palette);

                    section_kicker(ui, "Editor", palette);
                    ui.horizontal(|ui| {
                        ui.label(sg_text("Font size", 12.0, palette.ink_muted));
                        ui.add(egui::DragValue::new(&mut prefs.font_size).range(11.0..=22.0));
                        ui.add_space(14.0);
                        ui.label(sg_text("Tab width", 12.0, palette.ink_muted));
                        let tab_idx = if prefs.tab_size == 4 { 1 } else { 0 };
                        ui.allocate_ui(vec2(140.0, 30.0), |ui| {
                            if let Some(n) = segmented_control(ui, &["2 sp", "4 sp"], tab_idx, palette) {
                                prefs.tab_size = if n == 1 { 4 } else { 2 };
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut prefs.word_wrap, "Word wrap");
                        ui.add_space(16.0);
                        ui.label(sg_text("Autosave (s)", 12.0, palette.ink_muted));
                        ui.add(egui::DragValue::new(&mut prefs.autosave_delay_secs).range(0.5..=5.0).speed(0.1));
                    });
                    ui.horizontal(|ui| {
                        ui.label(sg_text("Accent override (#RRGGBB)", 12.0, palette.ink_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut prefs.accent_override_hex)
                                .margin(Margin::symmetric(9, 5))
                                .desired_width(110.0),
                        );
                        if !prefs.accent_override_hex.is_empty()
                            && ghost_chip(ui, "Use OS", false, true, palette, "Reset to Windows accent").clicked()
                        {
                            prefs.accent_override_hex.clear();
                        }
                    });

                    if let Some(cache) = cache_status {
                        hairline_h(ui, palette);
                        section_kicker(ui, "Offline Cache", palette);
                        let txt = if cache.exists {
                            format!(
                                "Tectonic package cache: {} files ({:.1} MB)",
                                cache.file_count,
                                cache.total_bytes as f64 / (1024.0 * 1024.0)
                            )
                        } else {
                            "Tectonic package cache: not downloaded yet".to_string()
                        };
                        ui.label(sg_text(txt, 11.5, palette.ink_muted));
                    }
                });
        });

    if !keep_open {
        *open = false;
    }
}

pub fn collect_flat_files(nodes: &[FileNode], out: &mut Vec<String>) {
    for n in nodes {
        match &n.children {
            Some(children) => collect_flat_files(children, out),
            None => out.push(n.path.clone()),
        }
    }
}

pub fn render_quick_open_modal(
    ctx: &Context,
    palette: &SetloPalette,
    open: &mut bool,
    just_opened: &mut bool,
    query: &mut String,
    entries: &[FileNode],
) -> Option<String> {
    if !*open {
        return None;
    }
    let mut chosen = None;
    let mut keep = *open;

    if draw_modal_scrim(ctx, palette, "scrim_quick_open") {
        keep = false;
    }

    let modal_shadow = egui::epaint::Shadow {
        offset: [0, 16],
        blur: 42,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, if palette.mode == ThemeMode::Dark { 165 } else { 42 }),
    };
    egui::Area::new(egui::Id::unique("setlo_quick_open"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border_strong))
                .corner_radius(CornerRadius::same(14))
                .shadow(modal_shadow)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(500.0);
                    ui.horizontal(|ui| {
                        let ir = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()).0;
                        paint_icon(ui.painter(), ir, Icon::Search, palette.ink_muted);
                        let resp = ui.add(
                            egui::TextEdit::singleline(query)
                                .hint_text("Jump to any file…")
                                .frame(Frame::NONE)
                                .font(sg_bold(14.5))
                                .margin(Margin::symmetric(4, 6))
                                .desired_width(f32::INFINITY),
                        );
                        if *just_opened {
                            resp.request_focus();
                            *just_opened = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let mut files = Vec::new();
                            collect_flat_files(entries, &mut files);
                            let q = query.trim().to_ascii_lowercase();
                            if let Some(first) = files.into_iter().find(|f| q.is_empty() || f.to_ascii_lowercase().contains(&q)) {
                                chosen = Some(first);
                                keep = false;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    hairline_h(ui, palette);
                    ui.add_space(6.0);

                    let mut files = Vec::new();
                    collect_flat_files(entries, &mut files);
                    let q = query.trim().to_ascii_lowercase();
                    let filtered: Vec<String> = files
                        .into_iter()
                        .filter(|f| q.is_empty() || f.to_ascii_lowercase().contains(&q))
                        .take(40)
                        .collect();
                    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        if filtered.is_empty() {
                            ui.label(sg_text("No matching files.", 12.0, palette.ink_faint));
                        }
                        for (idx, f) in filtered.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                            if idx == 0 && !q.is_empty() {
                                ui.painter().rect_filled(rect, 7.0, palette.accent_soft);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 7.0, palette.bg_row_hover);
                            }
                            let ir = Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(13.0, 13.0));
                            paint_icon(ui.painter(), ir, Icon::Files, if idx == 0 && !q.is_empty() { palette.accent } else { palette.ink_faint });
                            ui.painter().text(
                                pos2(ir.right() + 9.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                f,
                                sg_medium(12.5),
                                palette.ink,
                            );
                            if resp.clicked() {
                                chosen = Some(f.clone());
                                keep = false;
                            }
                        }
                    });
                });
        });
    if !keep {
        *open = false;
    }
    chosen
}

pub struct PaletteCmd {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub fn render_command_palette(
    ctx: &Context,
    palette: &SetloPalette,
    open: &mut bool,
    just_opened: &mut bool,
    query: &mut String,
    commands: &[PaletteCmd],
) -> Option<&'static str> {
    if !*open {
        return None;
    }
    let mut chosen = None;
    let mut keep = *open;

    if draw_modal_scrim(ctx, palette, "scrim_palette") {
        keep = false;
    }

    let modal_shadow = egui::epaint::Shadow {
        offset: [0, 16],
        blur: 42,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, if palette.mode == ThemeMode::Dark { 165 } else { 42 }),
    };
    egui::Area::new(egui::Id::unique("setlo_cmd_palette"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border_strong))
                .corner_radius(CornerRadius::same(14))
                .shadow(modal_shadow)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(520.0);
                    let q = query.trim().to_ascii_lowercase();
                    let filtered: Vec<&PaletteCmd> = commands
                        .iter()
                        .filter(|c| q.is_empty() || c.label.to_ascii_lowercase().contains(&q))
                        .collect();

                    ui.horizontal(|ui| {
                        let ir = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()).0;
                        paint_icon(ui.painter(), ir, Icon::Command, palette.accent);
                        let resp = ui.add(
                            egui::TextEdit::singleline(query)
                                .hint_text("Type a command…")
                                .frame(Frame::NONE)
                                .font(sg_bold(14.5))
                                .margin(Margin::symmetric(4, 6))
                                .desired_width(f32::INFINITY),
                        );
                        if *just_opened {
                            resp.request_focus();
                            *just_opened = false;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            if let Some(first) = filtered.first() {
                                chosen = Some(first.id);
                                keep = false;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    hairline_h(ui, palette);
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        if filtered.is_empty() {
                            ui.label(sg_text("No matching commands.", 12.0, palette.ink_faint));
                        }
                        for (idx, cmd) in filtered.iter().enumerate() {
                            let is_top = idx == 0 && !q.is_empty();
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                            if is_top {
                                ui.painter().rect_filled(rect, 7.0, palette.accent_soft);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 7.0, palette.bg_row_hover);
                            }
                            ui.painter().text(
                                pos2(rect.left() + 12.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                cmd.label,
                                if is_top { sg_medium(12.5) } else { egui::FontId::proportional(12.5) },
                                if is_top { palette.accent } else { palette.ink },
                            );
                            if !cmd.shortcut.is_empty() {
                                let kgalley = ui.painter().layout_no_wrap(
                                    cmd.shortcut.to_string(),
                                    egui::FontId::monospace(10.0),
                                    palette.ink_muted,
                                );
                                let kr = Rect::from_min_max(
                                    pos2(rect.right() - kgalley.size().x - 20.0, rect.center().y - 10.0),
                                    pos2(rect.right() - 8.0, rect.center().y + 10.0),
                                );
                                ui.painter().rect_filled(kr, 5.0, palette.bg_input);
                                ui.painter().rect_stroke(kr, 5.0, Stroke::new(1.0, palette.border_subtle), egui::StrokeKind::Inside);
                                ui.painter().galley(
                                    pos2(kr.center().x - kgalley.size().x * 0.5, kr.center().y - kgalley.size().y * 0.5),
                                    kgalley,
                                    palette.ink_muted,
                                );
                            }
                            if resp.clicked() {
                                chosen = Some(cmd.id);
                                keep = false;
                            }
                        }
                    });
                });
        });
    if !keep {
        *open = false;
    }
    chosen
}

pub fn render_goto_line_modal(
    ctx: &Context,
    palette: &SetloPalette,
    open: &mut bool,
    just_opened: &mut bool,
    input: &mut String,
    max_lines: usize,
) -> Option<usize> {
    if !*open {
        return None;
    }
    let mut jump = None;
    let mut keep = *open;

    if draw_modal_scrim(ctx, palette, "scrim_goto") {
        keep = false;
    }

    let modal_shadow = egui::epaint::Shadow {
        offset: [0, 14],
        blur: 36,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, if palette.mode == ThemeMode::Dark { 160 } else { 40 }),
    };
    egui::Area::new(egui::Id::unique("setlo_goto_line"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 120.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border_strong))
                .corner_radius(CornerRadius::same(14))
                .shadow(modal_shadow)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.label(sg_heading("Go to Line", 14.5, palette.ink));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(input)
                                .hint_text(format!("1–{max_lines}"))
                                .margin(Margin::symmetric(10, 7))
                                .desired_width(180.0),
                        );
                        if *just_opened {
                            resp.request_focus();
                            *just_opened = false;
                        }
                        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if enter || accent_cta(ui, "Jump", None, palette).clicked() {
                            if let Ok(n) = input.trim().parse::<usize>() {
                                jump = Some(n.clamp(1, max_lines.max(1)));
                                keep = false;
                            }
                        }
                    });
                    ui.label(RichText::new(format!("Enter a line number between 1 and {max_lines}.")).small().color(palette.ink_faint));
                });
        });
    if !keep {
        *open = false;
    }
    jump
}
