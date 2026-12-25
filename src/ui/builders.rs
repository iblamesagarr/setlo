use crate::core::latex_helpers::TemplateId;
use crate::ui::icons::{icon_button, Icon};
use crate::ui::theme::{
    accent_cta, draw_modal_scrim, hairline_h, segmented_control, sg_heading, sg_label_med,
    sg_text, SetloPalette, ThemeMode,
};
use egui::{Context, CornerRadius, Frame, Margin, Stroke};

pub struct TemplateChoice {
    pub id: TemplateId,
    pub title: String,
    pub author: String,
    pub institution: String,
}

pub struct TemplatesModalState {
    pub open: bool,
    pub template_id: TemplateId,
    pub title: String,
    pub author: String,
    pub institution: String,
}

impl Default for TemplatesModalState {
    fn default() -> Self {
        Self {
            open: false,
            template_id: TemplateId::Resume,
            title: "Software Engineer Resume".into(),
            author: "Your Name".into(),
            institution: "University Name".into(),
        }
    }
}

pub fn render_templates_modal(
    ctx: &Context,
    palette: &SetloPalette,
    state: &mut TemplatesModalState,
) -> Option<TemplateChoice> {
    if !state.open {
        return None;
    }
    let mut choice = None;
    let mut keep_open = state.open;

    if draw_modal_scrim(ctx, palette, "scrim_templates") {
        keep_open = false;
    }

    let modal_shadow = egui::epaint::Shadow {
        offset: [0, 16],
        blur: 42,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, if palette.mode == ThemeMode::Dark { 165 } else { 42 }),
    };
    egui::Area::new(egui::Id::unique("setlo_templates_sheet"))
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
                    ui.set_width(480.0);
                    ui.spacing_mut().item_spacing.y = 10.0;

                    ui.horizontal(|ui| {
                        ui.label(sg_heading("New from Template", 17.0, palette.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Close,
                                26.0,
                                palette.ink_muted,
                                false,
                                palette.bg_row_hover,
                                palette.accent_soft,
                                "Close",
                            )
                            .clicked()
                            {
                                keep_open = false;
                            }
                        });
                    });
                    hairline_h(ui, palette);

                    let t_idx = match state.template_id {
                        TemplateId::Resume => 0,
                        TemplateId::Report => 1,
                        TemplateId::Paper => 2,
                    };
                    if let Some(next) = segmented_control(ui, &["ATS Resume", "Project Report", "Paper"], t_idx, palette) {
                        state.template_id = match next {
                            1 => TemplateId::Report,
                            2 => TemplateId::Paper,
                            _ => TemplateId::Resume,
                        };
                    }
                    let note = match state.template_id {
                        TemplateId::Resume => "Single-column, clean headings, zero parser traps — optimized for ATS.",
                        TemplateId::Report => "Chaptered report with title page, table of contents, and booktabs table.",
                        TemplateId::Paper => "Two-column academic article starter with equations and sample citation.",
                    };
                    ui.label(sg_text(note, 11.5, palette.ink_muted));

                    ui.horizontal(|ui| {
                        ui.label(sg_label_med("Title", 12.0, palette.ink_muted));
                        ui.add(egui::TextEdit::singleline(&mut state.title).margin(Margin::symmetric(9, 6)).desired_width(340.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label(sg_label_med("Author", 12.0, palette.ink_muted));
                        ui.add(egui::TextEdit::singleline(&mut state.author).margin(Margin::symmetric(9, 6)).desired_width(340.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label(sg_label_med("Institution", 12.0, palette.ink_muted));
                        ui.add(egui::TextEdit::singleline(&mut state.institution).margin(Margin::symmetric(9, 6)).desired_width(340.0));
                    });
                    ui.add_space(4.0);
                    if accent_cta(ui, "Choose Folder & Create Project", Some(Icon::FolderPlus), palette).clicked() {
                        choice = Some(TemplateChoice {
                            id: state.template_id,
                            title: state.title.clone(),
                            author: state.author.clone(),
                            institution: state.institution.clone(),
                        });
                        keep_open = false;
                    }
                });
        });

    if !keep_open {
        state.open = false;
    }
    choice
}
