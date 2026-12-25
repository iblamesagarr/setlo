#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use setlo::ui::app::SetloApp;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icons/setlo-icon.png");

fn load_app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

const DEFAULT_WINDOW_SIZE: egui::Vec2 = egui::vec2(1360.0, 860.0);
const MIN_WINDOW_SIZE: egui::Vec2 = egui::vec2(860.0, 540.0);

fn startup_window_geometry(monitor_size: Option<egui::Vec2>) -> (egui::Vec2, Option<egui::Pos2>) {
    let Some(monitor) = monitor_size.filter(|m| m.x > 0.0 && m.y > 0.0) else {
        return (DEFAULT_WINDOW_SIZE, None);
    };
    let max_w = (monitor.x * 0.88).max(MIN_WINDOW_SIZE.x.min(monitor.x));
    let max_h = (monitor.y * 0.86).max(MIN_WINDOW_SIZE.y.min(monitor.y));
    let size = egui::vec2(DEFAULT_WINDOW_SIZE.x.min(max_w), DEFAULT_WINDOW_SIZE.y.min(max_h));
    let pos = egui::pos2(
        ((monitor.x - size.x) * 0.5).max(0.0),
        ((monitor.y - size.y) * 0.45).max(0.0),
    );
    (size, Some(pos))
}

fn covers_monitor(outer: egui::Rect, monitor: egui::Vec2) -> bool {
    outer.width() >= monitor.x - 4.0 && outer.height() >= monitor.y - 60.0
}

enum StartupState {
    WaitingForShow,
    SentUnmaximize,
    SentGeometry,
    Done,
}

struct WindowedStartupApp {
    inner: SetloApp,
    frames: u8,
    state: StartupState,
}

impl WindowedStartupApp {
    fn new(inner: SetloApp) -> Self {
        Self {
            inner,
            frames: 0,
            state: StartupState::WaitingForShow,
        }
    }

    /// Work around a winit 0.30 / eframe 0.38 Windows quirk where unhiding the window
    /// after frame 1 can maximize it or leave its normal geometry covering the screen.
    fn enforce_initial_windowed_mode(&mut self, ctx: &egui::Context) {
        if matches!(self.state, StartupState::Done) {
            return;
        }
        self.frames = self.frames.saturating_add(1);
        if self.frames == 1 {
            ctx.request_repaint();
            return;
        }

        let (vp_max, vp_outer, monitor) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.maximized, vp.outer_rect, vp.monitor_size)
        });

        let looks_maximized = vp_max == Some(true)
            || match (vp_outer, monitor) {
                (Some(outer), Some(mon)) if mon.x > 0.0 && mon.y > 0.0 => covers_monitor(outer, mon),
                _ => false,
            };

        match self.state {
            StartupState::WaitingForShow => {
                if looks_maximized {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                    ctx.request_repaint();
                    self.state = StartupState::SentUnmaximize;
                } else if self.frames >= 4 {
                    self.state = StartupState::Done;
                } else {
                    ctx.request_repaint();
                }
            }
            StartupState::SentUnmaximize => {
                let (size, pos) = startup_window_geometry(monitor);
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                if let Some(pos) = pos {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                }
                ctx.request_repaint();
                self.state = StartupState::SentGeometry;
            }
            StartupState::SentGeometry => {
                self.state = StartupState::Done;
            }
            StartupState::Done => {}
        }
    }
}

impl eframe::App for WindowedStartupApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.enforce_initial_windowed_mode(ui.ctx());
        self.inner.ui(ui, frame);
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Setlo")
        .with_inner_size(DEFAULT_WINDOW_SIZE)
        .with_min_inner_size(MIN_WINDOW_SIZE)
        .with_maximized(false)
        .with_fullscreen(false);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Setlo",
        options,
        Box::new(|cc| Ok(Box::new(WindowedStartupApp::new(SetloApp::new(cc))))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_default_window_on_1080p_monitor() {
        let (size, pos) = startup_window_geometry(Some(egui::vec2(1920.0, 1080.0)));
        assert_eq!(size, egui::vec2(1360.0, 860.0));
        let pos = pos.expect("position should be computed");
        assert!((pos.x - 280.0).abs() < 1.0);
        assert!((pos.y - 99.0).abs() < 1.0);
    }

    #[test]
    fn clamps_window_to_fit_small_or_hidpi_monitor() {
        let (size, pos) = startup_window_geometry(Some(egui::vec2(1280.0, 720.0)));
        assert!(size.x <= 1280.0 * 0.88 + 0.1);
        assert!(size.y <= 720.0 * 0.86 + 0.1);
        assert!(size.x >= MIN_WINDOW_SIZE.x);
        assert!(size.y >= MIN_WINDOW_SIZE.y);
        assert!(pos.is_some());
    }

    #[test]
    fn detects_monitor_covering_outer_rect() {
        let mon = egui::vec2(1920.0, 1080.0);
        let maximized_rect =
            egui::Rect::from_min_max(egui::pos2(-8.0, -8.0), egui::pos2(1928.0, 1040.0));
        let windowed_rect =
            egui::Rect::from_min_max(egui::pos2(280.0, 99.0), egui::pos2(1656.0, 998.0));
        assert!(covers_monitor(maximized_rect, mon));
        assert!(!covers_monitor(windowed_rect, mon));
    }
}
