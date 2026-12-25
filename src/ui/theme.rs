use crate::core::platform::SystemAccent;
use crate::ui::icons::{paint_icon, Icon};
use egui::{
    pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Painter, Rect, Response, RichText, Sense, Stroke, Ui, Visuals,
};
use std::fs;
use std::sync::Arc;

pub const SPACE_XS: i8 = 4;
pub const SPACE_SM: i8 = 8;
pub const SPACE_MD: i8 = 12;
pub const SPACE_LG: i8 = 16;

const SPACE_GROTESK_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/SpaceGrotesk-Regular.ttf");
const SPACE_GROTESK_MEDIUM: &[u8] =
    include_bytes!("../../assets/fonts/SpaceGrotesk-Medium.ttf");
const SPACE_GROTESK_BOLD: &[u8] =
    include_bytes!("../../assets/fonts/SpaceGrotesk-Bold.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

pub fn sg_font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn sg_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sg_medium".into()))
}

pub fn sg_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sg_bold".into()))
}

pub fn sg_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(sg_font(size)).color(color)
}

pub fn sg_heading(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(sg_bold(size)).color(color)
}

pub fn sg_label_med(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(sg_medium(size)).color(color)
}

#[derive(Debug, Clone)]
pub struct SetloPalette {
    pub mode: ThemeMode,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub glass_blue: Color32,
    pub glass_cyan: Color32,
    pub bg_canvas: Color32,
    pub bg_chrome: Color32,
    pub bg_rail: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_strong: Color32,
    pub bg_pill: Color32,
    pub bg_pill_hover: Color32,
    pub bg_editor: Color32,
    pub bg_pdf_stage: Color32,
    pub bg_row_hover: Color32,
    pub bg_current_line: Color32,
    pub bg_input: Color32,
    pub scrim: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub border_subtle: Color32,
    pub specular: Color32,
    pub ink: Color32,
    pub ink_muted: Color32,
    pub ink_faint: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub syn_cmd: Color32,
    pub syn_comment: Color32,
    pub syn_math: Color32,
    pub syn_env: Color32,
    pub syn_brace: Color32,
}

impl SetloPalette {
    pub fn from_mode_and_accent(mode: ThemeMode, accent_src: &SystemAccent) -> Self {
        let base_accent = Color32::from_rgb(accent_src.r, accent_src.g, accent_src.b);
        match mode {
            ThemeMode::Light => {
                // Crisp editorial light studio ("Proofing Paper")
                let accent = base_accent;
                let accent_hover = Color32::from_rgb(
                    accent.r().saturating_sub(14),
                    accent.g().saturating_sub(14),
                    accent.b().saturating_sub(10),
                );
                Self {
                    mode,
                    accent,
                    accent_hover,
                    accent_soft: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22),
                    glass_blue: accent,
                    glass_cyan: Color32::from_rgb(14, 140, 178),
                    bg_canvas: Color32::from_rgb(242, 243, 247),
                    bg_chrome: Color32::from_rgb(246, 247, 250),
                    bg_rail: Color32::from_rgb(238, 240, 245),
                    bg_sidebar: Color32::from_rgb(248, 249, 252),
                    bg_card: Color32::from_rgb(244, 246, 249),
                    bg_card_strong: Color32::from_rgb(255, 255, 255),
                    bg_pill: Color32::from_rgba_unmultiplied(255, 255, 255, 232),
                    bg_pill_hover: Color32::from_rgb(255, 255, 255),
                    bg_editor: Color32::from_rgb(255, 255, 255),
                    bg_pdf_stage: Color32::from_rgb(228, 231, 238),
                    bg_row_hover: Color32::from_rgba_unmultiplied(15, 23, 42, 11),
                    bg_current_line: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 10),
                    bg_input: Color32::from_rgb(242, 244, 248),
                    scrim: Color32::from_rgba_unmultiplied(15, 23, 42, 68),
                    border: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                    border_strong: Color32::from_rgba_unmultiplied(15, 23, 42, 42),
                    border_subtle: Color32::from_rgba_unmultiplied(15, 23, 42, 14),
                    specular: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                    ink: Color32::from_rgb(17, 21, 28),
                    ink_muted: Color32::from_rgb(84, 93, 108),
                    ink_faint: Color32::from_rgb(138, 147, 164),
                    ok: Color32::from_rgb(20, 142, 74),
                    warn: Color32::from_rgb(186, 110, 14),
                    danger: Color32::from_rgb(212, 48, 44),
                    syn_cmd: Color32::from_rgb(16, 88, 178),
                    syn_comment: Color32::from_rgb(138, 148, 164),
                    syn_math: Color32::from_rgb(12, 126, 106),
                    syn_env: Color32::from_rgb(156, 68, 42),
                    syn_brace: Color32::from_rgb(168, 92, 22),
                }
            }
            ThemeMode::Dark => {
                // Refined obsidian ink studio — calm tonal steps, zero neon wireframes
                let r = ((accent_src.r as u16 + 118) / 2).min(255) as u8;
                let g = ((accent_src.g as u16 + 138) / 2).min(255) as u8;
                let b = ((accent_src.b as u16 + 196) / 2).min(255) as u8;
                let accent = Color32::from_rgb(r, g, b);
                let accent_hover = Color32::from_rgb(
                    accent.r().saturating_add(16),
                    accent.g().saturating_add(16),
                    accent.b().saturating_add(18),
                );
                Self {
                    mode,
                    accent,
                    accent_hover,
                    accent_soft: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34),
                    glass_blue: accent,
                    glass_cyan: Color32::from_rgb(76, 198, 224),
                    bg_canvas: Color32::from_rgb(11, 13, 18),
                    bg_chrome: Color32::from_rgb(16, 19, 25),
                    bg_rail: Color32::from_rgb(12, 15, 20),
                    bg_sidebar: Color32::from_rgb(18, 22, 29),
                    bg_card: Color32::from_rgb(22, 26, 34),
                    bg_card_strong: Color32::from_rgb(26, 31, 41),
                    bg_pill: Color32::from_rgba_unmultiplied(32, 38, 50, 224),
                    bg_pill_hover: Color32::from_rgb(42, 49, 64),
                    bg_editor: Color32::from_rgb(14, 17, 23),
                    bg_pdf_stage: Color32::from_rgb(8, 10, 14),
                    bg_row_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 13),
                    bg_current_line: Color32::from_rgba_unmultiplied(255, 255, 255, 9),
                    bg_input: Color32::from_rgb(20, 24, 32),
                    scrim: Color32::from_rgba_unmultiplied(3, 5, 10, 156),
                    border: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                    border_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                    border_subtle: Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                    specular: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                    ink: Color32::from_rgb(236, 240, 246),
                    ink_muted: Color32::from_rgb(150, 160, 178),
                    ink_faint: Color32::from_rgb(94, 103, 120),
                    ok: Color32::from_rgb(56, 198, 114),
                    warn: Color32::from_rgb(242, 184, 72),
                    danger: Color32::from_rgb(244, 92, 82),
                    syn_cmd: Color32::from_rgb(122, 184, 248),
                    syn_comment: Color32::from_rgb(96, 108, 126),
                    syn_math: Color32::from_rgb(92, 212, 184),
                    syn_env: Color32::from_rgb(232, 152, 122),
                    syn_brace: Color32::from_rgb(238, 186, 112),
                }
            }
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = match self.mode {
            ThemeMode::Light => Visuals::light(),
            ThemeMode::Dark => Visuals::dark(),
        };
        visuals.panel_fill = self.bg_canvas;
        visuals.window_fill = self.bg_card_strong;
        visuals.extreme_bg_color = self.bg_input;
        visuals.faint_bg_color = self.bg_card;
        visuals.override_text_color = Some(self.ink);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        visuals.window_stroke = Stroke::new(1.0, self.border_strong);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(
                0,
                0,
                0,
                if self.mode == ThemeMode::Dark { 150 } else { 32 },
            ),
        };
        visuals.window_shadow = visuals.popup_shadow;
        visuals.widgets.noninteractive.bg_fill = self.bg_card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.ink);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
        visuals.widgets.inactive.bg_fill = self.bg_pill;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.ink);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.bg_fill = self.bg_pill_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.border_strong);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.ink);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        visuals.widgets.open.bg_fill = self.bg_pill_hover;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.border_strong);
        visuals.widgets.open.corner_radius = CornerRadius::same(8);
        ctx.set_visuals(visuals);

        let mut style = (*ctx.global_style()).clone();
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(11.0, 6.0);
        style.spacing.window_margin = Margin::same(18);
        style.spacing.interact_size = vec2(26.0, 26.0);
        style.spacing.combo_height = 240.0;
        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.handle_min_length = 28.0;
        style.text_styles.insert(egui::TextStyle::Heading, sg_bold(18.0));
        style.text_styles.insert(egui::TextStyle::Body, sg_font(13.0));
        style.text_styles.insert(egui::TextStyle::Button, sg_medium(12.0));
        style.text_styles.insert(egui::TextStyle::Small, sg_font(11.0));
        style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
        ctx.set_global_style(style);
    }
}

/// Embeds authentic SIL OFL 1.1 **Space Grotesk** (Regular, Medium, Bold) directly into
/// the binary paired with `Cascadia Mono` / `Consolas` for LaTeX code and `Segoe UI Symbol`.
pub fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "sg_regular".into(),
        Arc::new(FontData::from_static(SPACE_GROTESK_REGULAR)),
    );
    fonts.font_data.insert(
        "sg_medium".into(),
        Arc::new(FontData::from_static(SPACE_GROTESK_MEDIUM)),
    );
    fonts.font_data.insert(
        "sg_bold".into(),
        Arc::new(FontData::from_static(SPACE_GROTESK_BOLD)),
    );

    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "sg_regular".into());

    let mut med_fam = vec!["sg_medium".to_string(), "sg_regular".to_string()];
    let mut bold_fam = vec!["sg_bold".to_string(), "sg_medium".to_string()];

    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert("segoe_sym".into(), Arc::new(FontData::from_owned(bytes)));
        prop.push("segoe_sym".into());
        med_fam.push("segoe_sym".into());
        bold_fam.push("segoe_sym".into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("segoe_sym".into());
    }

    fonts
        .families
        .insert(FontFamily::Name("sg_medium".into()), med_fam);
    fonts
        .families
        .insert(FontFamily::Name("sg_bold".into()), bold_fam);

    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf") {
        fonts.font_data.insert("cascadia_mono".into(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "cascadia_mono".into());
    } else if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert("consolas".into(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }

    ctx.set_fonts(fonts);
}

/// Paints a crisp, restrained drafting dot-grid texture for the full-canvas Start Screen.
pub fn paint_drafting_canvas(painter: &Painter, rect: Rect, palette: &SetloPalette) {
    painter.rect_filled(rect, 0.0, palette.bg_canvas);
    let dot_col = match palette.mode {
        ThemeMode::Dark => Color32::from_rgba_unmultiplied(255, 255, 255, 11),
        ThemeMode::Light => Color32::from_rgba_unmultiplied(15, 23, 42, 16),
    };
    let step = 28.0_f32;
    let mut y = rect.top() + 14.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 14.0;
        while x < rect.right() {
            painter.circle_filled(pos2(x, y), 1.0, dot_col);
            x += step;
        }
        y += step;
    }
    // Very faint radial wash behind the hero mark (single subtle tone, not concentric rings)
    let glow_a = if palette.mode == ThemeMode::Dark { 14 } else { 12 };
    let glow = Color32::from_rgba_unmultiplied(
        palette.accent.r(),
        palette.accent.g(),
        palette.accent.b(),
        glow_a,
    );
    painter.circle_filled(pos2(rect.center().x, rect.top() + rect.height() * 0.28), 260.0, glow);
}

/// Paints a soft realistic multi-layer drop shadow behind floating sheets, docks, and PDF pages.
pub fn paint_soft_shadow(painter: &Painter, rect: Rect, radius: f32, is_dark: bool) {
    let base_a = if is_dark { 52 } else { 16 };
    for (dy, spread, mul) in [(2.0, 1.0, 1.0), (6.0, 4.0, 0.65), (14.0, 10.0, 0.35)] {
        let srect = rect.expand(spread).translate(vec2(0.0, dy));
        let alpha = (base_a as f32 * mul) as u8;
        painter.rect_filled(srect, radius + spread * 0.5, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
    }
}

pub fn hairline_h(ui: &mut Ui, palette: &SetloPalette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0, palette.border_subtle),
    );
}

pub fn section_kicker(ui: &mut Ui, label: &str, palette: &SetloPalette) {
    ui.label(sg_label_med(label.to_ascii_uppercase(), 10.0, palette.ink_faint));
}

/// Renders an atomic, single-line pill badge that wraps cleanly as a whole unit inside `horizontal_wrapped`.
pub fn badge_pill(ui: &mut Ui, label: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(label.to_string(), sg_medium(10.5), color);
    let size = vec2(galley.size().x + 14.0, (galley.size().y + 5.0).max(18.0));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(
            rect,
            rect.height() * 0.5,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28),
        );
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x * 0.5,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            color,
        );
    }
}

/// Clean flat panel card using left accent stripe instead of loud 4-sided colored borders.
pub fn paint_left_stripe_card(
    ui: &mut Ui,
    palette: &SetloPalette,
    stripe_color: Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let inner = Frame::new()
        .fill(palette.bg_card_strong)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 13,
            top: 9,
            right: 11,
            bottom: 9,
        })
        .show(ui, add_contents);
    let r = inner.response.rect;
    let bar = Rect::from_min_max(pos2(r.left() + 1.0, r.top() + 8.0), pos2(r.left() + 3.5, r.bottom() - 8.0));
    ui.painter().rect_filled(bar, 2.0, stripe_color);
}

pub fn accent_button(ui: &mut Ui, label: &str, palette: &SetloPalette) -> Response {
    accent_cta(ui, label, None, palette)
}

pub fn accent_cta(ui: &mut Ui, label: &str, icon: Option<Icon>, palette: &SetloPalette) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), sg_medium(12.5), Color32::WHITE);
    let icon_space = if icon.is_some() { 20.0 } else { 0.0 };
    let w = galley.size().x + 28.0 + icon_space;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            palette.accent_hover
        } else {
            palette.accent
        };
        ui.painter().rect_filled(
            rect.translate(vec2(0.0, 2.0)),
            9.0,
            Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 46),
        );
        ui.painter().rect_filled(rect, 9.0, fill);
        let top_edge = Rect::from_min_max(pos2(rect.left() + 6.0, rect.top() + 0.5), pos2(rect.right() - 6.0, rect.top() + 1.5));
        ui.painter().rect_filled(top_edge, 1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42));
        let start_x = rect.center().x - (galley.size().x + icon_space) * 0.5;
        if let Some(ic) = icon {
            let ir = Rect::from_center_size(pos2(start_x + 6.5, rect.center().y), vec2(13.5, 13.5));
            paint_icon(ui.painter(), ir, ic, Color32::WHITE);
        }
        ui.painter().galley(
            pos2(start_x + icon_space, rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::WHITE,
        );
    }
    resp
}

pub fn surface_btn(ui: &mut Ui, label: &str, icon: Option<Icon>, palette: &SetloPalette) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), sg_medium(12.5), palette.ink);
    let icon_space = if icon.is_some() { 20.0 } else { 0.0 };
    let w = galley.size().x + 26.0 + icon_space;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            palette.bg_pill_hover
        } else {
            palette.bg_card_strong
        };
        let border = if resp.hovered() {
            palette.border_strong
        } else {
            palette.border
        };
        ui.painter().rect_filled(rect, 9.0, fill);
        ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
        let start_x = rect.center().x - (galley.size().x + icon_space) * 0.5;
        if let Some(ic) = icon {
            let ir = Rect::from_center_size(pos2(start_x + 6.5, rect.center().y), vec2(13.5, 13.5));
            paint_icon(ui.painter(), ir, ic, palette.ink_muted);
        }
        ui.painter().galley(
            pos2(start_x + icon_space, rect.center().y - galley.size().y * 0.5),
            galley,
            palette.ink,
        );
    }
    resp
}

/// Borderless toolbar chip with subtle hover wash and clean active pill highlight.
pub fn ghost_chip(
    ui: &mut Ui,
    label: &str,
    active: bool,
    enabled: bool,
    palette: &SetloPalette,
    tooltip: &str,
) -> Response {
    let col = if !enabled {
        palette.ink_faint
    } else if active {
        palette.accent
    } else {
        palette.ink_muted
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), sg_medium(11.5), col);
    let w = (galley.size().x + 14.0).max(24.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.accent_soft
        } else if enabled && resp.hovered() {
            palette.bg_row_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 6.0, fill);
        }
        let draw_col = if enabled && resp.hovered() && !active {
            palette.ink
        } else {
            col
        };
        ui.painter().galley(
            pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
            galley,
            draw_col,
        );
    }
    resp.on_hover_text(tooltip)
}

/// Clean Apple/Linear-style recessed segmented control.
pub fn segmented_control(
    ui: &mut Ui,
    labels: &[&str],
    selected: usize,
    palette: &SetloPalette,
) -> Option<usize> {
    let mut picked = None;
    Frame::new()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let seg_w = ((ui.available_width() - (labels.len().saturating_sub(1) as f32 * 2.0))
                    / labels.len().max(1) as f32)
                    .max(40.0);
                for (idx, lbl) in labels.iter().enumerate() {
                    let is_sel = idx == selected;
                    let (rect, resp) = ui.allocate_exact_size(vec2(seg_w, 24.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        if is_sel {
                            ui.painter().rect_filled(rect, 6.0, palette.bg_card_strong);
                            ui.painter().rect_stroke(
                                rect,
                                6.0,
                                Stroke::new(1.0, palette.border_subtle),
                                egui::StrokeKind::Inside,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 6.0, palette.bg_row_hover);
                        }
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            *lbl,
                            sg_medium(11.5),
                            if is_sel { palette.ink } else { palette.ink_muted },
                        );
                    }
                    if resp.clicked() {
                        picked = Some(idx);
                    }
                }
            });
        });
    picked
}

pub fn compile_pill(
    ui: &mut Ui,
    is_compiling: bool,
    enabled: bool,
    palette: &SetloPalette,
) -> Response {
    let label = if is_compiling { "Stop" } else { "Compile" };
    let hint = if is_compiling { "" } else { "Ctrl+S" };
    let width = if is_compiling { 78.0 } else { 132.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let base_col = if is_compiling { palette.danger } else { palette.accent };
        let fill = if !enabled {
            base_col.gamma_multiply(0.38)
        } else if is_compiling && resp.hovered() {
            Color32::from_rgb(
                palette.danger.r().saturating_add(16),
                palette.danger.g().saturating_add(16),
                palette.danger.b().saturating_add(16),
            )
        } else if resp.hovered() {
            palette.accent_hover
        } else {
            base_col
        };
        ui.painter().rect_filled(rect, 8.0, fill);
        let top_edge = Rect::from_min_max(pos2(rect.left() + 6.0, rect.top() + 0.5), pos2(rect.right() - 6.0, rect.top() + 1.5));
        ui.painter().rect_filled(top_edge, 1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 38));
        let ir = Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(11.5, 11.5));
        paint_icon(
            ui.painter(),
            ir,
            if is_compiling { Icon::Stop } else { Icon::Play },
            Color32::WHITE,
        );
        ui.painter().text(
            pos2(rect.left() + 27.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            sg_bold(12.0),
            Color32::WHITE,
        );
        if !hint.is_empty() {
            let badge_rect = Rect::from_min_max(
                pos2(rect.right() - 48.0, rect.top() + 6.5),
                pos2(rect.right() - 6.0, rect.bottom() - 6.5),
            );
            ui.painter().rect_filled(
                badge_rect,
                5.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            );
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                hint,
                FontId::monospace(9.5),
                Color32::from_rgba_unmultiplied(255, 255, 255, 232),
            );
        }
    }
    resp
}

pub fn pill_icon_label(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    palette: &SetloPalette,
    tooltip: &str,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        sg_medium(12.0),
        if active { palette.accent } else { palette.ink_muted },
    );
    let w = galley.size().x + 34.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.accent_soft
        } else if resp.hovered() {
            palette.bg_row_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 7.0, fill);
        }
        let col = if active {
            palette.accent
        } else if resp.hovered() {
            palette.ink
        } else {
            palette.ink_muted
        };
        let ir = Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(13.5, 13.5));
        paint_icon(ui.painter(), ir, icon, col);
        ui.painter().galley(
            pos2(rect.left() + 25.0, rect.center().y - galley.size().y * 0.5),
            galley,
            col,
        );
    }
    resp.on_hover_text(tooltip)
}

pub fn status_pill(ui: &mut Ui, text: &str, dot_color: Color32, _palette: &SetloPalette) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), sg_medium(11.0), dot_color);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(
            rect,
            11.0,
            Color32::from_rgba_unmultiplied(dot_color.r(), dot_color.g(), dot_color.b(), 24),
        );
        ui.painter().circle_filled(pos2(rect.left() + 10.0, rect.center().y), 3.0, dot_color);
        ui.painter().galley(
            pos2(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
            galley,
            dot_color,
        );
    }
    resp.on_hover_text(format!("{text} — click to toggle Error Coach"))
}

pub fn rail_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    dot: Option<Color32>,
    palette: &SetloPalette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 48.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.accent_soft
        } else if resp.hovered() {
            palette.bg_row_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 9.0, fill);
        }
        if active {
            let bar = Rect::from_min_max(
                pos2(rect.left() - 4.0, rect.top() + 12.0),
                pos2(rect.left() - 1.5, rect.bottom() - 12.0),
            );
            ui.painter().rect_filled(bar, 1.5, palette.accent);
        }
        let col = if active {
            palette.accent
        } else if resp.hovered() {
            palette.ink
        } else {
            palette.ink_muted
        };
        let ir = Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), vec2(17.0, 17.0));
        paint_icon(ui.painter(), ir, icon, col);
        ui.painter().text(
            pos2(rect.center().x, rect.bottom() - 10.0),
            egui::Align2::CENTER_CENTER,
            label,
            sg_medium(9.5),
            col,
        );
        if let Some(dc) = dot {
            ui.painter().circle_filled(pos2(rect.right() - 8.0, rect.top() + 8.0), 3.4, dc);
        }
    }
    resp.on_hover_text(label)
}

/// Renders a subtle translucent backdrop behind Spotlight/modal overlays.
pub fn draw_modal_scrim(ctx: &egui::Context, palette: &SetloPalette, id: &str) -> bool {
    let screen = ctx.content_rect();
    let mut clicked = false;
    egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, palette.scrim);
            clicked = resp.clicked();
        });
    clicked
}

pub fn card_frame(palette: &SetloPalette) -> Frame {
    Frame::new()
        .fill(palette.bg_card_strong)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(SPACE_MD))
}

pub fn editor_card_frame(palette: &SetloPalette) -> Frame {
    Frame::new()
        .fill(palette.bg_editor)
        .inner_margin(Margin::same(0))
}
