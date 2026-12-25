use crate::core::compile::CompilePass;
use crate::core::synctex::ForwardJumpResult;
use crate::ui::icons::{icon_button, Icon};
use crate::ui::theme::{
    badge_pill, ghost_chip, hairline_h, paint_soft_shadow, sg_label_med, sg_text, SetloPalette,
    ThemeMode, SPACE_SM,
};
use egui::{pos2, vec2, ColorImage, Context, CornerRadius, Margin, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfLayout {
    Continuous,
    Single,
    Spread,
}

pub enum PdfAction {
    ClickPoint { page: u32, x_pt: f64, y_pt: f64 },
    ExportPdf,
    ToggleFullscreen,
}

pub struct RenderedPage {
    pub page_number: u32,
    pub width_pt: f32,
    pub height_pt: f32,
    pub image: ColorImage,
}

struct RenderJobResult {
    generation: u64,
    num_pages: u32,
    pages: Vec<RenderedPage>,
    error: Option<String>,
}

pub struct PdfViewState {
    pub generation: u64,
    pub raw_bytes: Option<Vec<u8>>,
    pub num_pages: u32,
    pub current_page: u32,
    pub page_draft: String,
    pub zoom: f32,
    pub fit_width: bool,
    pub rotation: u32,
    pub layout: PdfLayout,
    pub textures: Vec<(u32, f32, f32, TextureHandle)>,
    pub rendering: bool,
    pub error: Option<String>,
    pub forward_highlight: Option<(ForwardJumpResult, f64)>,
    pub show_log: bool,
    rx: Option<Receiver<RenderJobResult>>,
    last_render_scale: f32,
    pending_scroll_page: Option<u32>,
    desired_scale: f32,
    desired_changed_at: f64,
}

impl Default for PdfViewState {
    fn default() -> Self {
        Self {
            generation: 0,
            raw_bytes: None,
            num_pages: 0,
            current_page: 1,
            page_draft: "1".into(),
            zoom: 1.0,
            fit_width: true,
            rotation: 0,
            layout: PdfLayout::Continuous,
            textures: Vec::new(),
            rendering: false,
            error: None,
            forward_highlight: None,
            show_log: false,
            rx: None,
            last_render_scale: 0.0,
            pending_scroll_page: None,
            desired_scale: 0.0,
            desired_changed_at: 0.0,
        }
    }
}

impl PdfViewState {
    fn clamp_hidpi_scale(&self, ctx: &Context, logical_scale: f32) -> f32 {
        let ppp = ctx.pixels_per_point().max(1.0);
        let raw = (logical_scale * ppp).clamp(1.0, 5.0);
        let max_tex = ctx.input(|i| i.max_texture_side).max(2048) as f32;
        let max_pt = self
            .textures
            .iter()
            .map(|(_, w, h, _)| w.max(*h))
            .fold(842.0_f32, f32::max);
        // Protect GPU texture limit and cap memory on very long documents while keeping 1–10p docs razor-sharp at 300% zoom.
        let mem_cap = if self.num_pages > 20 { 2.75 } else { 4.5 };
        raw.min(mem_cap).min((max_tex * 0.92) / max_pt.max(1.0))
    }

    pub fn load_pdf(&mut self, ctx: &Context, bytes: Vec<u8>, target_scale: f32) {
        self.raw_bytes = Some(bytes.clone());
        let hidpi = self.clamp_hidpi_scale(ctx, target_scale);
        self.desired_scale = hidpi;
        self.spawn_render(ctx, bytes, hidpi);
    }

    pub fn rerender_if_needed(&mut self, ctx: &Context, target_scale: f32) {
        let hidpi = self.clamp_hidpi_scale(ctx, target_scale);
        let now = ctx.input(|i| i.time);
        if (hidpi - self.desired_scale).abs() > 0.04 {
            self.desired_scale = hidpi;
            self.desired_changed_at = now;
        }
        // Only re-rasterize when the target pixel ratio meaningfully differs from our current texture.
        if (self.desired_scale - self.last_render_scale).abs() <= 0.06 {
            return;
        }
        if self.rendering {
            return;
        }
        // Tiny settle window (90 ms) prevents wasting CPU mid-wheel-scroll, then renders crisp native vector pixels.
        let waited = now - self.desired_changed_at;
        if waited < 0.09 {
            ctx.request_repaint_after(std::time::Duration::from_millis(95));
            return;
        }
        if let Some(bytes) = self.raw_bytes.clone() {
            self.spawn_render(ctx, bytes, self.desired_scale);
        }
    }

    pub fn jump_to_page(&mut self, page: u32) {
        let clamped = page.clamp(1, self.num_pages.max(1));
        self.current_page = clamped;
        self.page_draft = clamped.to_string();
        self.pending_scroll_page = Some(clamped);
    }

    fn spawn_render(&mut self, ctx: &Context, bytes: Vec<u8>, scale: f32) {
        self.generation = self.generation.wrapping_add(1);
        let gen = self.generation;
        self.last_render_scale = scale;
        self.rendering = true;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let repaint_ctx = ctx.clone();

        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| render_pdf_pages(&bytes, scale));
            let msg = match result {
                Ok(Ok((num_pages, pages))) => RenderJobResult {
                    generation: gen,
                    num_pages,
                    pages,
                    error: None,
                },
                Ok(Err(err)) => RenderJobResult {
                    generation: gen,
                    num_pages: 0,
                    pages: Vec::new(),
                    error: Some(err),
                },
                Err(_) => RenderJobResult {
                    generation: gen,
                    num_pages: 0,
                    pages: Vec::new(),
                    error: Some("PDF renderer encountered an unexpected error.".to_string()),
                },
            };
            let _ = tx.send(msg);
            repaint_ctx.request_repaint();
        });
    }

    pub fn poll(&mut self, ctx: &Context) {
        let mut received = None;
        if let Some(rx) = &self.rx {
            if let Ok(msg) = rx.try_recv() {
                received = Some(msg);
            }
        }
        if let Some(msg) = received {
            self.rx = None;
            if msg.generation != self.generation {
                return;
            }
            self.rendering = false;
            self.error = msg.error;
            if self.error.is_none() {
                self.num_pages = msg.num_pages;
                self.current_page = self.current_page.clamp(1, self.num_pages.max(1));
                self.page_draft = self.current_page.to_string();
                let mut next = Vec::with_capacity(msg.pages.len());
                for page in msg.pages {
                    let handle = ctx.load_texture(
                        format!("pdf_p_{}_{}", msg.generation, page.page_number),
                        page.image,
                        TextureOptions::LINEAR,
                    );
                    next.push((page.page_number, page.width_pt, page.height_pt, handle));
                }
                self.textures = next;
            }
        }
    }
}

fn render_pdf_pages(bytes: &[u8], scale: f32) -> Result<(u32, Vec<RenderedPage>), String> {
    let data = Arc::new(bytes.to_vec());
    let pdf = Pdf::new(data).map_err(|err| format!("Invalid PDF: {err:?}"))?;
    let pages = pdf.pages();
    let num_pages = pages.len() as u32;
    let cache = RenderCache::new();
    let interp = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };

    let cap = pages.len().min(120);
    let mut out = Vec::with_capacity(cap);
    for (idx, page) in pages.iter().take(cap).enumerate() {
        let (w_pt, h_pt) = page.render_dimensions();
        let pixmap = render(page, &cache, &interp, &render_settings, &pixmap_settings);
        let pw = pixmap.width() as usize;
        let ph = pixmap.height() as usize;
        let rgba = pixmap.data_as_u8_slice();
        out.push(RenderedPage {
            page_number: idx as u32 + 1,
            width_pt: w_pt,
            height_pt: h_pt,
            image: ColorImage::from_rgba_premultiplied([pw, ph], rgba),
        });
    }
    Ok((num_pages, out))
}

#[allow(clippy::too_many_arguments)]
pub fn render_pdf_panel(
    ui: &mut Ui,
    palette: &SetloPalette,
    state: &mut PdfViewState,
    is_compiling: bool,
    compile_progress: Option<&str>,
    compile_error: Option<&str>,
    compile_log: &str,
    passes: &[CompilePass],
    compat_notes: &[String],
    compiled_entry: Option<&str>,
    fullscreen: bool,
) -> Option<PdfAction> {
    let mut action = None;

    // Pinned subtle header strip
    if is_compiling || !passes.is_empty() || compiled_entry.is_some() {
        egui::Frame::new()
            .fill(palette.bg_chrome)
            .inner_margin(Margin::symmetric(16, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if is_compiling {
                        ui.spinner();
                        ui.label(sg_label_med(compile_progress.unwrap_or("Compiling…"), 11.5, palette.accent));
                    } else {
                        if let Some(entry) = compiled_entry {
                            let pdf_name = entry
                                .split('/')
                                .next_back()
                                .unwrap_or(entry)
                                .replace(".tex", ".pdf");
                            ui.label(sg_label_med(pdf_name, 11.5, palette.ink));
                        }
                        if !compat_notes.is_empty() {
                            badge_pill(ui, &format!("Compat · {}", compat_notes.len()), palette.accent);
                        }
                        for p in passes.iter().take(4) {
                            ui.label(sg_text(format!("{} {}ms", p.label, p.duration_ms), 10.5, palette.ink_faint));
                        }
                        if state.rendering {
                            ui.spinner();
                        }
                    }
                });
            });
        hairline_h(ui, palette);
    }

    // Build failed alert banner (clean left stripe)
    if let Some(err) = compile_error {
        egui::Frame::new()
            .fill(egui::Color32::from_rgba_unmultiplied(palette.danger.r(), palette.danger.g(), palette.danger.b(), 18))
            .inner_margin(Margin::symmetric(14, SPACE_SM))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(sg_label_med(format!("Build failed · {err}"), 12.0, palette.danger));
                    if !compile_log.is_empty() && ghost_chip(ui, "Log", state.show_log, true, palette, "Toggle raw compiler log").clicked() {
                        state.show_log = !state.show_log;
                    }
                });
            });
        hairline_h(ui, palette);
        if state.show_log && !compile_log.is_empty() {
            egui::ScrollArea::vertical().id_salt("pdf_err_log").max_height(120.0).show(ui, |ui| {
                let mut log_copy = compile_log.to_string();
                ui.add(
                    egui::TextEdit::multiline(&mut log_copy)
                        .font(egui::FontId::monospace(10.5))
                        .margin(Margin::symmetric(12, 8))
                        .desired_width(f32::INFINITY),
                );
            });
            hairline_h(ui, palette);
        }
    }

    if let Some(pdf_err) = &state.error {
        ui.label(sg_text(format!("PDF render error: {pdf_err}"), 12.0, palette.danger));
    }

    // Ctrl+MouseWheel zoom when hovering PDF pane
    let (ctrl_scroll, ptr_inside) = ui.input(|i| {
        let hovered = i.pointer.hover_pos().is_some_and(|p| ui.max_rect().contains(p));
        let delta = if i.modifiers.ctrl || i.modifiers.command { i.smooth_scroll_delta.y } else { 0.0 };
        (delta, hovered)
    });
    if ptr_inside && ctrl_scroll.abs() > 0.1 {
        state.fit_width = false;
        state.zoom = (state.zoom + ctrl_scroll.signum() * 0.12).clamp(0.5, 3.0);
    }

    // Tighten vertical item spacing so stage + hairline + dock fit with zero overflow.
    ui.spacing_mut().item_spacing.y = 0.0;

    // Always pin the bottom dock inside the PDF stage with generous clearance above status bar.
    let dock_h = 68.0;
    let stage_h = (ui.available_height() - dock_h).max(120.0);
    let avail_w = (ui.available_width() - 56.0).max(160.0);
    let target_logical_scale = if state.layout == PdfLayout::Spread {
        state.textures.first().map(|(_, w_pt, _, _)| {
            let draw_w = (avail_w * 0.47).max(160.0);
            if *w_pt > 0.0 { (draw_w / *w_pt).clamp(0.75, 4.0) } else { 1.0 }
        })
    } else if state.fit_width {
        state.textures.first().map(|(_, w_pt, _, _)| {
            if *w_pt > 0.0 { (avail_w / *w_pt).clamp(0.75, 4.0) } else { 1.0 }
        })
    } else {
        Some(state.zoom.clamp(0.5, 4.0))
    };
    if let Some(ls) = target_logical_scale {
        state.rerender_if_needed(ui.ctx(), ls);
    }

    egui::Frame::new()
        .fill(palette.bg_pdf_stage)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), stage_h - 28.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    if state.textures.is_empty() {
                        ui.add_space((stage_h * 0.34).max(32.0));
                        if state.rendering {
                            ui.spinner();
                            ui.add_space(SPACE_SM as f32);
                            ui.label(sg_text("Rasterizing proof with pure-Rust hayro…", 12.5, palette.ink_muted));
                        } else {
                            ui.label(sg_label_med("Ready to typeset", 15.0, palette.ink));
                            ui.add_space(4.0);
                            ui.label(sg_text("Press Ctrl+S or click Compile to render a proof.", 12.0, palette.ink_muted));
                        }
                        return;
                    }

                    let now = ui.input(|i| i.time);
                    if let Some((_, expiry)) = &state.forward_highlight {
                        if now > *expiry {
                            state.forward_highlight = None;
                        }
                    }

                    let to_show: Vec<(u32, f32, f32, &TextureHandle)> = match state.layout {
                        PdfLayout::Continuous => state.textures.iter().map(|(p, w, h, t)| (*p, *w, *h, t)).collect(),
                        PdfLayout::Single => state
                            .textures
                            .iter()
                            .filter(|(p, _, _, _)| *p == state.current_page)
                            .map(|(p, w, h, t)| (*p, *w, *h, t))
                            .collect(),
                        PdfLayout::Spread => state
                            .textures
                            .iter()
                            .filter(|(p, _, _, _)| *p == state.current_page || *p == state.current_page + 1)
                            .map(|(p, w, h, t)| (*p, *w, *h, t))
                            .collect(),
                    };

                    let mut scroll = egui::ScrollArea::both()
                        .id_salt("pdf_viewport")
                        .auto_shrink([false, false]);

                    if let Some(target_pg) = state.pending_scroll_page.take() {
                        if state.layout == PdfLayout::Continuous {
                            let est_y: f32 = state
                                .textures
                                .iter()
                                .take_while(|(p, _, _, _)| *p < target_pg)
                                .map(|(_, w_pt, h_pt, _)| {
                                    let dw = if state.fit_width { avail_w } else { (w_pt * state.zoom).max(160.0) };
                                    dw * (h_pt / w_pt.max(1.0)) + 16.0
                                })
                                .sum();
                            scroll = scroll.vertical_scroll_offset(est_y);
                        }
                    }

                    scroll.show(ui, |ui| {
                        if state.layout == PdfLayout::Spread {
                            ui.horizontal_top(|ui| {
                                let draw_w = (avail_w * 0.47).max(160.0);
                                for (page_no, w_pt, h_pt, tex) in to_show {
                                    let draw_h = draw_w * (h_pt / w_pt.max(1.0));
                                    draw_page_image(ui, palette, page_no, w_pt, h_pt, draw_w, draw_h, tex, &state.forward_highlight, &mut action);
                                    ui.add_space(12.0);
                                }
                            });
                        } else {
                            ui.vertical_centered(|ui| {
                                ui.add_space(6.0);
                                for (page_no, w_pt, h_pt, tex) in to_show {
                                    let draw_w = if state.fit_width { avail_w } else { (w_pt * state.zoom).max(160.0) };
                                    let draw_h = draw_w * (h_pt / w_pt.max(1.0));
                                    draw_page_image(ui, palette, page_no, w_pt, h_pt, draw_w, draw_h, tex, &state.forward_highlight, &mut action);
                                    ui.add_space(14.0);
                                }
                            });
                        }
                    });
                },
            );
        });

    // Pinned centered floating pill dock with clean top/bottom/side clearance
    hairline_h(ui, palette);
    egui::Frame::new()
        .fill(palette.bg_pdf_stage)
        .inner_margin(Margin {
            left: 14,
            top: 12,
            right: 14,
            bottom: 14,
        })
        .show(ui, |ui| {
            let outer_w = ui.available_width();
            let pill_inner_w = 338.0_f32.min((outer_w - 30.0).max(200.0));
            let pill_total_w = pill_inner_w + 28.0;
            let left_pad = ((outer_w - pill_total_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(left_pad);
                let dock = egui::Frame::new()
                    .fill(palette.bg_card_strong)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(99))
                    .inner_margin(Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.set_height(26.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let vsep = |ui: &mut Ui| {
                                ui.add_space(5.0);
                                let r = ui.allocate_exact_size(vec2(1.0, 14.0), Sense::hover()).0;
                                ui.painter().line_segment(
                                    [pos2(r.center().x, r.top()), pos2(r.center().x, r.bottom())],
                                    Stroke::new(1.0, palette.border_subtle),
                                );
                                ui.add_space(5.0);
                            };

                            if icon_button(ui, Icon::ChevronLeft, 24.0, if state.current_page > 1 { palette.ink } else { palette.ink_faint }, false, palette.bg_row_hover, palette.accent_soft, "Previous page").clicked() && state.current_page > 1 {
                                state.jump_to_page(state.current_page - 1);
                            }
                            let resp = ui.add_sized(
                                vec2(32.0, 24.0),
                                egui::TextEdit::singleline(&mut state.page_draft)
                                    .margin(Margin::symmetric(3, 3))
                                    .align(egui::Align2::CENTER_CENTER),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                if let Ok(p) = state.page_draft.trim().parse::<u32>() {
                                    state.jump_to_page(p);
                                } else {
                                    state.page_draft = state.current_page.to_string();
                                }
                            }
                            ui.label(sg_text(format!("/ {}", state.num_pages.max(1)), 11.5, palette.ink_muted));
                            if icon_button(ui, Icon::ChevronRight, 24.0, if state.current_page < state.num_pages { palette.ink } else { palette.ink_faint }, false, palette.bg_row_hover, palette.accent_soft, "Next page").clicked() && state.current_page < state.num_pages {
                                state.jump_to_page(state.current_page + 1);
                            }

                            vsep(ui);

                            if icon_button(ui, Icon::Minus, 22.0, palette.ink_muted, false, palette.bg_row_hover, palette.accent_soft, "Zoom out (Ctrl+-)").clicked() {
                                state.fit_width = false;
                                state.zoom = (state.zoom - 0.15).clamp(0.5, 3.0);
                            }
                            let zlabel = if state.fit_width {
                                "Fit".to_string()
                            } else {
                                format!("{}%", (state.zoom * 100.0).round() as u32)
                            };
                            if ghost_chip(ui, &zlabel, state.fit_width, true, palette, "Fit width (Ctrl+0)").clicked() {
                                state.fit_width = true;
                            }
                            if icon_button(ui, Icon::Plus, 22.0, palette.ink_muted, false, palette.bg_row_hover, palette.accent_soft, "Zoom in (Ctrl+=)").clicked() {
                                state.fit_width = false;
                                state.zoom = (state.zoom + 0.15).clamp(0.5, 3.0);
                            }

                            vsep(ui);

                            let layout_tip = match state.layout {
                                PdfLayout::Continuous => "Continuous scroll (click for Single)",
                                PdfLayout::Single => "Single page (click for Spread)",
                                PdfLayout::Spread => "Two-page spread (click for Continuous)",
                            };
                            if icon_button(ui, Icon::Layout, 24.0, if state.layout != PdfLayout::Continuous { palette.accent } else { palette.ink_muted }, state.layout != PdfLayout::Continuous, palette.bg_row_hover, palette.accent_soft, layout_tip).clicked() {
                                state.layout = match state.layout {
                                    PdfLayout::Continuous => PdfLayout::Single,
                                    PdfLayout::Single => PdfLayout::Spread,
                                    PdfLayout::Spread => PdfLayout::Continuous,
                                };
                            }
                            if icon_button(ui, Icon::Download, 24.0, if state.raw_bytes.is_some() { palette.ink_muted } else { palette.ink_faint }, false, palette.bg_row_hover, palette.accent_soft, "Export PDF").clicked() && state.raw_bytes.is_some() {
                                action = Some(PdfAction::ExportPdf);
                            }
                            if icon_button(ui, Icon::Fullscreen, 24.0, if fullscreen { palette.accent } else { palette.ink_muted }, fullscreen, palette.bg_row_hover, palette.accent_soft, "Fullscreen reader (F11)").clicked() {
                                action = Some(PdfAction::ToggleFullscreen);
                            }
                        });
                    });
                let dr = dock.response.rect;
                ui.painter().line_segment(
                    [pos2(dr.left() + 20.0, dr.top() + 0.5), pos2(dr.right() - 20.0, dr.top() + 0.5)],
                    Stroke::new(1.0, palette.specular),
                );
            });
        });

    action
}

/// Draws a PDF page ONCE (fixing the old double-draw bug) with a soft paper shadow,
/// SyncTeX highlight overlay, and click-to-source mapping.
#[allow(clippy::too_many_arguments)]
fn draw_page_image(
    ui: &mut Ui,
    palette: &SetloPalette,
    page_no: u32,
    w_pt: f32,
    h_pt: f32,
    draw_w: f32,
    draw_h: f32,
    tex: &TextureHandle,
    highlight: &Option<(ForwardJumpResult, f64)>,
    action: &mut Option<PdfAction>,
) {
    let (rect, resp) = ui.allocate_exact_size(vec2(draw_w, draw_h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    paint_soft_shadow(ui.painter(), rect, 3.0, palette.mode == ThemeMode::Dark);
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, palette.border_subtle), egui::StrokeKind::Outside);
    if let Some((hit, _)) = highlight {
        if hit.page == page_no {
            let sx = draw_w / w_pt.max(1.0);
            let sy = draw_h / h_pt.max(1.0);
            let hl_rect = Rect::from_min_size(
                pos2(rect.left() + hit.x_pt as f32 * sx - 3.0, rect.top() + hit.y_pt as f32 * sy - 2.0),
                vec2((hit.width_pt as f32 * sx).max(36.0), (hit.height_pt as f32 * sy).max(12.0)),
            );
            ui.painter().rect_filled(
                hl_rect,
                3.0,
                egui::Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 68),
            );
        }
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let x_pt = ((pos.x - rect.left()) / draw_w) * w_pt;
            let y_pt = ((pos.y - rect.top()) / draw_h) * h_pt;
            *action = Some(PdfAction::ClickPoint {
                page: page_no,
                x_pt: x_pt as f64,
                y_pt: y_pt as f64,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hayro_renders_real_tectonic_demo_pdf_with_visible_ink() {
        let path = std::env::temp_dir().join("setlo-diag-demo").join("main.pdf");
        if !path.is_file() {
            return;
        }
        let bytes = std::fs::read(&path).expect("read demo pdf");
        let (num_pages, pages) = render_pdf_pages(&bytes, 1.0).expect("hayro render");
        assert!(num_pages >= 1);
        assert!(!pages.is_empty());
        let first = &pages[0];
        let dark_pixels = first
            .image
            .pixels()
            .iter()
            .filter(|px| px.r() < 180 || px.g() < 180 || px.b() < 180)
            .count();
        assert!(dark_pixels > 100, "Expected visible text ink on PDF page 1, got {dark_pixels}");
    }
}
