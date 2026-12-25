use egui::{pos2, vec2, Color32, Painter, Rect, Response, Sense, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    BrandMark,
    Files,
    Check,
    Refs,
    History,
    Play,
    Stop,
    Refresh,
    FolderOpen,
    FilePlus,
    FolderPlus,
    Search,
    Sun,
    Moon,
    Sliders,
    Table,
    Sigma,
    Archive,
    Upload,
    Trash,
    Edit,
    Close,
    ChevronLeft,
    ChevronRight,
    Jump,
    SidebarLeft,
    SidebarRight,
    Sparkle,
    Rotate,
    Fullscreen,
    Copy,
    Command,
    Download,
    Layout,
    Folder,
    FileCode,
    Image,
    Plus,
    Minus,
    ArrowRight,
    Terminal,
}

/// Paints a crisp geometric vector icon on a 16×16 logical grid using thin strokes.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let c = rect.center();
    let ox = c.x - 8.0 * s;
    let oy = c.y - 8.0 * s;
    let p = |x: f32, y: f32| pos2(ox + x * s, oy + y * s);
    let st = Stroke::new((1.45 * s).clamp(1.1, 2.0), color);

    match icon {
        Icon::BrandMark => {
            painter.rect_filled(Rect::from_min_max(p(1.5, 1.5), p(14.5, 14.5)), 3.8 * s, color);
            let inner = Color32::WHITE;
            let ist = Stroke::new((1.5 * s).max(1.2), inner);
            painter.line_segment([p(4.5, 5.2), p(11.5, 5.2)], ist);
            painter.line_segment([p(8.0, 5.2), p(8.0, 11.4)], ist);
            painter.line_segment([p(5.8, 11.4), p(10.2, 11.4)], ist);
        }
        Icon::Files => {
            painter.add(egui::Shape::closed_line(
                vec![p(3.5, 2.0), p(9.5, 2.0), p(12.5, 5.0), p(12.5, 14.0), p(3.5, 14.0)],
                st,
            ));
            painter.line_segment([p(9.5, 2.0), p(9.5, 5.0)], st);
            painter.line_segment([p(9.5, 5.0), p(12.5, 5.0)], st);
        }
        Icon::Check => {
            painter.circle_stroke(p(8.0, 8.0), 5.8 * s, st);
            painter.add(egui::Shape::line(vec![p(5.3, 8.2), p(7.2, 10.1), p(10.9, 6.2)], st));
        }
        Icon::Refs => {
            painter.rect_stroke(Rect::from_min_max(p(3.0, 2.2), p(13.0, 13.8)), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(5.5, 5.5), p(10.5, 5.5)], st);
            painter.line_segment([p(5.5, 8.2), p(10.5, 8.2)], st);
            painter.line_segment([p(5.5, 10.8), p(8.8, 10.8)], st);
        }
        Icon::History => {
            painter.circle_stroke(p(8.0, 8.0), 5.8 * s, st);
            painter.line_segment([p(8.0, 4.7), p(8.0, 8.2)], st);
            painter.line_segment([p(8.0, 8.2), p(10.6, 9.7)], st);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(vec![p(4.6, 3.0), p(12.8, 8.0), p(4.6, 13.0)], color, Stroke::NONE));
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(p(3.8, 3.8), p(12.2, 12.2)), 1.8 * s, color);
        }
        Icon::Refresh => {
            let pts: Vec<_> = (0..=18)
                .map(|i| {
                    let a = -0.3 + (i as f32 / 18.0) * std::f32::consts::PI * 1.65;
                    p(8.0 + a.cos() * 5.2, 8.0 + a.sin() * 5.2)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(12.8, 3.6), p(13.0, 6.8)], st);
            painter.line_segment([p(9.9, 6.6), p(13.0, 6.8)], st);
        }
        Icon::FolderOpen => {
            painter.add(egui::Shape::closed_line(
                vec![p(2.0, 4.0), p(6.2, 4.0), p(7.6, 5.6), p(14.0, 5.6), p(14.0, 12.6), p(2.0, 12.6)],
                st,
            ));
        }
        Icon::FilePlus => {
            painter.add(egui::Shape::closed_line(
                vec![p(3.5, 2.0), p(9.5, 2.0), p(12.5, 5.0), p(12.5, 14.0), p(3.5, 14.0)],
                st,
            ));
            painter.line_segment([p(8.0, 7.2), p(8.0, 11.4)], st);
            painter.line_segment([p(5.9, 9.3), p(10.1, 9.3)], st);
        }
        Icon::FolderPlus => {
            painter.add(egui::Shape::closed_line(
                vec![p(2.0, 4.0), p(6.2, 4.0), p(7.6, 5.6), p(14.0, 5.6), p(14.0, 12.6), p(2.0, 12.6)],
                st,
            ));
            painter.line_segment([p(8.0, 7.4), p(8.0, 11.0)], st);
            painter.line_segment([p(6.2, 9.2), p(9.8, 9.2)], st);
        }
        Icon::Search => {
            painter.circle_stroke(p(7.1, 7.1), 4.3 * s, st);
            painter.line_segment([p(10.3, 10.3), p(13.5, 13.5)], st);
        }
        Icon::Sun => {
            painter.circle_stroke(p(8.0, 8.0), 3.0 * s, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [p(8.0 + a.cos() * 4.6, 8.0 + a.sin() * 4.6), p(8.0 + a.cos() * 6.4, 8.0 + a.sin() * 6.4)],
                    st,
                );
            }
        }
        Icon::Moon => {
            let pts: Vec<_> = (0..=16)
                .map(|i| {
                    let a = 0.65 + (i as f32 / 16.0) * std::f32::consts::PI * 1.45;
                    p(8.2 + a.cos() * 5.2, 8.0 + a.sin() * 5.2)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            painter.add(egui::Shape::line(vec![p(12.2, 11.2), p(8.2, 9.2), p(8.6, 4.0), p(12.2, 4.8)], st));
        }
        Icon::Sliders => {
            painter.line_segment([p(2.5, 5.0), p(13.5, 5.0)], st);
            painter.line_segment([p(2.5, 11.0), p(13.5, 11.0)], st);
            painter.circle_filled(p(6.0, 5.0), 1.9 * s, color);
            painter.circle_filled(p(10.4, 11.0), 1.9 * s, color);
        }
        Icon::Table => {
            painter.rect_stroke(Rect::from_min_max(p(2.2, 3.0), p(13.8, 13.0)), 1.4 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(2.2, 6.4), p(13.8, 6.4)], st);
            painter.line_segment([p(2.2, 9.7), p(13.8, 9.7)], st);
            painter.line_segment([p(6.8, 6.4), p(6.8, 13.0)], st);
        }
        Icon::Sigma => {
            painter.add(egui::Shape::line(
                vec![p(12.0, 3.2), p(4.0, 3.2), p(9.0, 8.0), p(4.0, 12.8), p(12.0, 12.8)],
                st,
            ));
        }
        Icon::Archive => {
            painter.rect_stroke(Rect::from_min_max(p(2.2, 3.0), p(13.8, 6.0)), 1.0 * s, st, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(3.2, 6.0), p(12.8, 13.2)), 1.0 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(6.4, 9.2), p(9.6, 9.2)], st);
        }
        Icon::Upload => {
            painter.line_segment([p(8.0, 11.2), p(8.0, 3.4)], st);
            painter.add(egui::Shape::line(vec![p(4.8, 6.5), p(8.0, 3.2), p(11.2, 6.5)], st));
            painter.add(egui::Shape::line(vec![p(2.8, 11.0), p(2.8, 13.4), p(13.2, 13.4), p(13.2, 11.0)], st));
        }
        Icon::Download => {
            painter.line_segment([p(8.0, 2.8), p(8.0, 10.6)], st);
            painter.add(egui::Shape::line(vec![p(4.8, 7.6), p(8.0, 10.8), p(11.2, 7.6)], st));
            painter.add(egui::Shape::line(vec![p(2.8, 11.2), p(2.8, 13.5), p(13.2, 13.5), p(13.2, 11.2)], st));
        }
        Icon::Trash => {
            painter.line_segment([p(3.0, 4.4), p(13.0, 4.4)], st);
            painter.line_segment([p(6.2, 4.4), p(6.2, 2.8)], st);
            painter.line_segment([p(9.8, 4.4), p(9.8, 2.8)], st);
            painter.line_segment([p(6.2, 2.8), p(9.8, 2.8)], st);
            painter.add(egui::Shape::closed_line(
                vec![p(4.2, 4.4), p(11.8, 4.4), p(11.0, 13.4), p(5.0, 13.4)],
                st,
            ));
        }
        Icon::Edit => {
            painter.add(egui::Shape::closed_line(
                vec![p(3.0, 13.0), p(3.8, 9.8), p(10.8, 2.8), p(13.2, 5.2), p(6.2, 12.2)],
                st,
            ));
        }
        Icon::Close => {
            painter.line_segment([p(4.0, 4.0), p(12.0, 12.0)], st);
            painter.line_segment([p(12.0, 4.0), p(4.0, 12.0)], st);
        }
        Icon::ChevronLeft => {
            painter.add(egui::Shape::line(vec![p(10.0, 3.6), p(5.6, 8.0), p(10.0, 12.4)], st));
        }
        Icon::ChevronRight => {
            painter.add(egui::Shape::line(vec![p(6.0, 3.6), p(10.4, 8.0), p(6.0, 12.4)], st));
        }
        Icon::Jump => {
            painter.line_segment([p(2.8, 8.0), p(12.8, 8.0)], st);
            painter.add(egui::Shape::line(vec![p(9.0, 4.4), p(12.8, 8.0), p(9.0, 11.6)], st));
        }
        Icon::SidebarLeft => {
            painter.rect_stroke(Rect::from_min_max(p(2.0, 3.0), p(14.0, 13.0)), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(6.0, 3.0), p(6.0, 13.0)], st);
        }
        Icon::SidebarRight => {
            painter.rect_stroke(Rect::from_min_max(p(2.0, 3.0), p(14.0, 13.0)), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(10.0, 3.0), p(10.0, 13.0)], st);
        }
        Icon::Sparkle => {
            painter.add(egui::Shape::closed_line(
                vec![p(8.0, 1.8), p(9.6, 6.4), p(14.2, 8.0), p(9.6, 9.6), p(8.0, 14.2), p(6.4, 9.6), p(1.8, 8.0), p(6.4, 6.4)],
                st,
            ));
        }
        Icon::Rotate => {
            let pts: Vec<_> = (0..=16)
                .map(|i| {
                    let a = -1.2 + (i as f32 / 16.0) * std::f32::consts::PI * 1.5;
                    p(8.0 + a.cos() * 4.8, 8.2 + a.sin() * 4.8)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(9.8, 2.2), p(10.2, 4.9)], st);
            painter.line_segment([p(7.5, 4.6), p(10.2, 4.9)], st);
        }
        Icon::Fullscreen => {
            painter.add(egui::Shape::line(vec![p(2.6, 6.0), p(2.6, 2.6), p(6.0, 2.6)], st));
            painter.add(egui::Shape::line(vec![p(10.0, 2.6), p(13.4, 2.6), p(13.4, 6.0)], st));
            painter.add(egui::Shape::line(vec![p(13.4, 10.0), p(13.4, 13.4), p(10.0, 13.4)], st));
            painter.add(egui::Shape::line(vec![p(6.0, 13.4), p(2.6, 13.4), p(2.6, 10.0)], st));
        }
        Icon::Copy => {
            painter.rect_stroke(Rect::from_min_max(p(5.2, 5.2), p(13.0, 13.2)), 1.2 * s, st, egui::StrokeKind::Middle);
            painter.add(egui::Shape::line(vec![p(10.8, 5.2), p(10.8, 2.8), p(3.0, 2.8), p(3.0, 10.8), p(5.2, 10.8)], st));
        }
        Icon::Command => {
            painter.rect_stroke(Rect::from_min_max(p(5.4, 5.4), p(10.6, 10.6)), 0.8 * s, st, egui::StrokeKind::Middle);
            painter.circle_stroke(p(4.0, 4.0), 1.6 * s, st);
            painter.circle_stroke(p(12.0, 4.0), 1.6 * s, st);
            painter.circle_stroke(p(4.0, 12.0), 1.6 * s, st);
            painter.circle_stroke(p(12.0, 12.0), 1.6 * s, st);
        }
        Icon::Layout => {
            painter.rect_stroke(Rect::from_min_max(p(2.2, 3.0), p(13.8, 13.0)), 1.4 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(8.0, 3.0), p(8.0, 13.0)], st);
        }
        Icon::Folder => {
            painter.add(egui::Shape::closed_line(
                vec![p(2.2, 4.2), p(6.3, 4.2), p(7.6, 5.7), p(13.8, 5.7), p(13.8, 12.6), p(2.2, 12.6)],
                st,
            ));
        }
        Icon::FileCode => {
            painter.add(egui::Shape::closed_line(
                vec![p(3.5, 2.2), p(9.5, 2.2), p(12.5, 5.2), p(12.5, 13.8), p(3.5, 13.8)],
                st,
            ));
            painter.add(egui::Shape::line(vec![p(6.8, 8.2), p(5.4, 9.6), p(6.8, 11.0)], st));
            painter.add(egui::Shape::line(vec![p(9.2, 8.2), p(10.6, 9.6), p(9.2, 11.0)], st));
        }
        Icon::Image => {
            painter.rect_stroke(Rect::from_min_max(p(2.4, 3.2), p(13.6, 12.8)), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.circle_filled(p(5.8, 6.4), 1.15 * s, color);
            painter.add(egui::Shape::line(vec![p(3.2, 11.8), p(6.8, 8.3), p(9.4, 10.7), p(11.1, 9.1), p(13.0, 11.4)], st));
        }
        Icon::Plus => {
            painter.line_segment([p(8.0, 3.5), p(8.0, 12.5)], st);
            painter.line_segment([p(3.5, 8.0), p(12.5, 8.0)], st);
        }
        Icon::Minus => {
            painter.line_segment([p(3.5, 8.0), p(12.5, 8.0)], st);
        }
        Icon::ArrowRight => {
            painter.line_segment([p(3.0, 8.0), p(12.8, 8.0)], st);
            painter.add(egui::Shape::line(vec![p(8.8, 4.0), p(12.8, 8.0), p(8.8, 12.0)], st));
        }
        Icon::Terminal => {
            painter.rect_stroke(Rect::from_min_max(p(2.2, 3.2), p(13.8, 12.8)), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.add(egui::Shape::line(vec![p(5.0, 6.4), p(7.4, 8.2), p(5.0, 10.0)], st));
            painter.line_segment([p(8.6, 10.0), p(11.2, 10.0)], st);
        }
    }
}

pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    icon_color: Color32,
    active: bool,
    hover_bg: Color32,
    active_bg: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if active {
            active_bg
        } else if resp.hovered() {
            hover_bg
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 7.0, bg);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(size * 0.62, size * 0.62));
        paint_icon(ui.painter(), icon_rect, icon, icon_color);
    }
    resp.on_hover_text(tooltip)
}
