use crate::core::logparse::{LogCard, Severity};
use crate::ui::icons::{icon_button, Icon};
use crate::ui::theme::{
    accent_cta, badge_pill, ghost_chip, hairline_h, paint_left_stripe_card, sg_heading,
    sg_label_med, sg_text, SetloPalette,
};
use egui::{Margin, Ui};

pub enum CoachAction {
    JumpTo { file: Option<String>, line: u32 },
    ApplyFix(LogCard),
    Close,
}

#[derive(Default)]
pub struct CoachState {
    pub show_raw_log: bool,
    pub filter: Option<Severity>,
}

pub fn render_coach_drawer(
    ui: &mut Ui,
    palette: &SetloPalette,
    cards: &[LogCard],
    raw_log: &str,
    state: &mut CoachState,
) -> Option<CoachAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(sg_heading("Error Coach", 13.5, palette.ink));
        ui.add_space(6.0);
        let err_count = cards.iter().filter(|c| c.severity == Severity::Error).count();
        let warn_count = cards.iter().filter(|c| c.severity == Severity::Warning).count();
        if ghost_chip(ui, &format!("All {}", cards.len()), state.filter.is_none(), true, palette, "Show all diagnostics").clicked() {
            state.filter = None;
        }
        if ghost_chip(ui, &format!("Errors {err_count}"), state.filter == Some(Severity::Error), true, palette, "Errors only").clicked() {
            state.filter = Some(Severity::Error);
        }
        if ghost_chip(ui, &format!("Warnings {warn_count}"), state.filter == Some(Severity::Warning), true, palette, "Warnings only").clicked() {
            state.filter = Some(Severity::Warning);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_button(ui, Icon::Close, 22.0, palette.ink_muted, false, palette.bg_row_hover, palette.accent_soft, "Close Error Coach").clicked() {
                action = Some(CoachAction::Close);
            }
            if ghost_chip(ui, "Raw log", state.show_raw_log, true, palette, "Toggle raw compiler log").clicked() {
                state.show_raw_log = !state.show_raw_log;
            }
        });
    });

    ui.add_space(6.0);
    hairline_h(ui, palette);
    ui.add_space(6.0);

    if state.show_raw_log {
        egui::ScrollArea::vertical().id_salt("coach_raw_log").max_height(140.0).show(ui, |ui| {
            let mut log_copy = raw_log.to_string();
            ui.add(
                egui::TextEdit::multiline(&mut log_copy)
                    .font(egui::FontId::monospace(11.0))
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(f32::INFINITY)
                    .interactive(true),
            );
        });
        ui.add_space(6.0);
    }

    egui::ScrollArea::vertical().id_salt("coach_cards").max_height(160.0).show(ui, |ui| {
        let visible: Vec<&LogCard> = match state.filter {
            None => cards.iter().collect(),
            Some(sev) => cards.iter().filter(|c| c.severity == sev).collect(),
        };
        if visible.is_empty() {
            ui.label(sg_text("No diagnostics matching this filter.", 12.0, palette.ink_muted));
            return;
        }
        for card in visible {
            let badge_col = match card.severity {
                Severity::Error => palette.danger,
                Severity::Warning => palette.warn,
                Severity::Info => palette.accent,
            };
            paint_left_stripe_card(ui, palette, badge_col, |ui| {
                ui.horizontal(|ui| {
                    badge_pill(ui, &format!("{:?}", card.severity).to_uppercase(), badge_col);
                    ui.label(sg_label_med(&card.title, 12.5, palette.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(ln) = card.line {
                            let loc = format!("{}:{ln}", card.file.as_deref().unwrap_or("source"));
                            if ghost_chip(ui, &loc, false, true, palette, "Jump to line").clicked() {
                                action = Some(CoachAction::JumpTo {
                                    file: card.file.clone(),
                                    line: ln,
                                });
                            }
                        }
                    });
                });
                ui.add_space(3.0);
                ui.label(sg_text(&card.detail, 12.0, palette.ink));
                ui.label(sg_text(&card.explanation, 11.5, palette.ink_muted));
                ui.label(sg_text(&card.suggestion, 11.5, palette.ink_faint));
                if let Some(fix) = &card.fix {
                    ui.add_space(6.0);
                    if accent_cta(ui, &fix.label, None, palette).clicked() {
                        action = Some(CoachAction::ApplyFix(card.clone()));
                    }
                }
            });
            ui.add_space(6.0);
        }
    });

    action
}
