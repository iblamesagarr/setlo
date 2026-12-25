use crate::core::ats::{AtsReport, AtsSeverity};
use crate::ui::icons::Icon;
use crate::ui::theme::{
    accent_cta, badge_pill, ghost_chip, hairline_h, paint_left_stripe_card, section_kicker,
    sg_bold, sg_heading, sg_label_med, sg_text, surface_btn, SetloPalette,
};
use egui::{pos2, vec2, Color32, CornerRadius, Frame, Margin, Stroke, Ui};

pub enum AtsAction {
    RunScan,
    JumpToLine(usize),
    CopyReport(String),
}

#[derive(Default)]
pub struct AtsPanelState {
    pub jd_text: String,
    pub report: Option<AtsReport>,
    pub copied_hint_until: f64,
}

fn score_color(score: u32, palette: &SetloPalette) -> Color32 {
    if score >= 80 {
        palette.ok
    } else if score >= 60 {
        palette.warn
    } else {
        palette.danger
    }
}

fn draw_score_ring(ui: &mut Ui, score: u32, grade: &str, color: Color32, palette: &SetloPalette) {
    let size = 68.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let center = rect.center();
    let radius = 27.5;
    let painter = ui.painter();

    painter.circle_stroke(center, radius, Stroke::new(5.5, palette.bg_input));

    let frac = (score.min(100) as f32) / 100.0;
    let steps = (frac * 48.0).ceil().max(1.0) as usize;
    let start = -std::f32::consts::FRAC_PI_2;
    let end = start + frac * std::f32::consts::TAU;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start + (end - start) * t;
            pos2(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    if score > 0 {
        painter.add(egui::Shape::line(pts, Stroke::new(5.5, color)));
    }
    painter.text(
        pos2(center.x, center.y - 4.5),
        egui::Align2::CENTER_CENTER,
        score.to_string(),
        sg_bold(18.5),
        palette.ink,
    );
    painter.text(
        pos2(center.x, center.y + 12.5),
        egui::Align2::CENTER_CENTER,
        grade,
        sg_bold(9.5),
        color,
    );
}

pub fn render_ats_panel(
    ui: &mut Ui,
    palette: &SetloPalette,
    has_active_tex: bool,
    active_name: Option<&str>,
    state: &mut AtsPanelState,
) -> Option<AtsAction> {
    let mut action = None;
    let now = ui.input(|i| i.time);

    if !has_active_tex {
        ui.add_space(4.0);
        ui.label(sg_text(
            "Open a resume .tex file to audit ATS compatibility, formatting safety, action verbs, and keyword match.",
            12.0,
            palette.ink_muted,
        ));
        return None;
    }

    if let Some(name) = active_name {
        ui.label(sg_text(format!("Target · {name}"), 11.0, palette.ink_faint));
        ui.add_space(6.0);
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if accent_cta(ui, "Check Score", Some(Icon::Check), palette).clicked() {
            action = Some(AtsAction::RunScan);
        }
        if let Some(rep) = &state.report {
            let lbl = if now < state.copied_hint_until { "Copied" } else { "Copy" };
            if surface_btn(ui, lbl, Some(Icon::Copy), palette).on_hover_text("Copy ATS summary to clipboard").clicked() {
                state.copied_hint_until = now + 2.0;
                action = Some(AtsAction::CopyReport(rep.to_plain_summary()));
            }
        }
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        section_kicker(ui, "Job Description (optional)", palette);
        if !state.jd_text.trim().is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ghost_chip(ui, "Clear", false, true, palette, "Clear Job Description").clicked() {
                    state.jd_text.clear();
                    action = Some(AtsAction::RunScan);
                }
            });
        }
    });
    ui.add_space(4.0);
    Frame::new()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ats_jd_scroll")
                .max_height(104.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.jd_text)
                            .hint_text("Paste a JD to score keyword match…")
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .font(crate::ui::theme::sg_font(12.0))
                            .desired_rows(4)
                            .desired_width((ui.available_width() - 6.0).max(120.0)),
                    );
                });
        });
    ui.add_space(12.0);
    hairline_h(ui, palette);
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("ats_report_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Reserve crisp right-side breathing room away from the scrollbar & divider seam.
            ui.set_width((ui.available_width() - 10.0).max(160.0));

            let Some(rep) = &state.report else {
                ui.label(sg_text(
                    "Press Ctrl+S to compile (ATS runs automatically) or click Check Score for an instant check.",
                    11.5,
                    palette.ink_faint,
                ));
                return;
            };

            let col = score_color(rep.score, palette);
            Frame::new()
                .fill(palette.bg_card_strong)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        draw_score_ring(ui, rep.score, rep.grade, col, palette);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(sg_heading(format!("{} / 100", rep.score), 16.0, palette.ink));
                            ui.label(sg_text(rep.verdict, 11.5, palette.ink_muted));
                            let meta = match rep.pdf_pages {
                                Some(p) => format!(
                                    "{}w · {} bullets · {}p · {:.2} ms",
                                    rep.word_count,
                                    rep.bullet_count,
                                    p,
                                    rep.elapsed_us as f64 / 1000.0
                                ),
                                None => format!(
                                    "{}w · {} bullets · {:.2} ms",
                                    rep.word_count,
                                    rep.bullet_count,
                                    rep.elapsed_us as f64 / 1000.0
                                ),
                            };
                            ui.label(sg_text(meta, 10.5, palette.ink_faint));
                        });
                    });
                });

            ui.add_space(14.0);
            section_kicker(ui, "Score Breakdown", palette);
            ui.add_space(6.0);
            for cat in &rep.categories {
                let pct = (cat.score as f32 / cat.max_score.max(1) as f32).clamp(0.0, 1.0);
                let bar_col = score_color((pct * 100.0).round() as u32, palette);
                ui.horizontal(|ui| {
                    ui.label(sg_label_med(cat.name, 11.5, palette.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(sg_text(format!("{}/{}", cat.score, cat.max_score), 11.0, palette.ink_muted));
                    });
                });
                ui.add_space(2.0);
                let (brect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.5), egui::Sense::hover());
                ui.painter().rect_filled(brect, 3.0, palette.bg_input);
                let fill_rect = egui::Rect::from_min_size(brect.min, vec2(brect.width() * pct, brect.height()));
                ui.painter().rect_filled(fill_rect, 3.0, bar_col);
                ui.add_space(2.0);
                ui.label(sg_text(&cat.summary, 10.5, palette.ink_faint));
                ui.add_space(8.0);
            }

            if let Some(pct) = rep.jd_match_pct {
                ui.add_space(4.0);
                hairline_h(ui, palette);
                ui.add_space(10.0);
                section_kicker(ui, &format!("JD Keywords · {pct}%"), palette);
                ui.add_space(6.0);
                if !rep.matched_keywords.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                        for k in rep.matched_keywords.iter().take(16) {
                            badge_pill(ui, k, palette.ok);
                        }
                    });
                    ui.add_space(6.0);
                }
                if !rep.missing_keywords.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                        for k in rep.missing_keywords.iter().take(16) {
                            badge_pill(ui, k, palette.danger);
                        }
                    });
                }
                ui.add_space(6.0);
            }

            ui.add_space(4.0);
            hairline_h(ui, palette);
            ui.add_space(10.0);
            section_kicker(ui, &format!("Actionable Fixes ({})", rep.issues.len()), palette);
            ui.add_space(6.0);

            if rep.issues.is_empty() {
                ui.label(sg_label_med("All enterprise ATS checks passed!", 12.0, palette.ok));
            } else {
                for issue in &rep.issues {
                    let (sev_lbl, sev_col) = match issue.severity {
                        AtsSeverity::High => ("HIGH", palette.danger),
                        AtsSeverity::Medium => ("MED", palette.warn),
                        AtsSeverity::Low => ("LOW", palette.ink_muted),
                    };
                    paint_left_stripe_card(ui, palette, sev_col, |ui| {
                        ui.horizontal(|ui| {
                            badge_pill(ui, sev_lbl, sev_col);
                            ui.add_space(4.0);
                            ui.label(sg_text(issue.points_hint, 10.5, palette.ink_faint));
                            if let Some(ln) = issue.line {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ghost_chip(ui, &format!("L{ln}"), false, true, palette, "Jump to line").clicked() {
                                        action = Some(AtsAction::JumpToLine(ln));
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(sg_label_med(&issue.title, 12.0, palette.ink));
                        ui.add_space(1.0);
                        ui.label(sg_text(&issue.detail, 11.0, palette.ink_muted));
                    });
                    ui.add_space(8.0);
                }
            }
            ui.add_space(18.0);
        });

    action
}
