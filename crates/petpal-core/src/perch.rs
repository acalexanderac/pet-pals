use crate::format::AnchorSpec;
use crate::types::{
    CANVAS_H, CANVAS_W, CELL_OFFSET_X, CELL_OFFSET_Y, Monitor, PerchMode, PxPoint, Rect,
    ScaleMode, WinInfo, WinState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfKind {
    Window(u64),
    Taskbar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shelf {
    pub kind: ShelfKind,
    /// Horizontal physical bounds for the pet's foot X coordinate.
    pub min_x: i32,
    pub max_x: i32,
    /// Physical Y coordinate of the perch surface line (top edge of window, or taskbar top).
    pub surface_y: i32,
    /// Physical work area of the monitor hosting this shelf (used to guarantee on-screen clamping).
    pub monitor_work: Rect,
    /// Full physical monitor rect hosting this shelf.
    pub monitor_rect: Rect,
    /// Effective monitor DPI at this shelf.
    pub dpi: u32,
}

/// Choose crisp integer pixel scale for the given monitor DPI and cell height.
pub fn resolve_scale(mode: ScaleMode, dpi: u32, cell_h: u32) -> u32 {
    match mode {
        ScaleMode::Fixed(s) => s.clamp(1, 6),
        ScaleMode::Auto => {
            // Target ~96 DIP logical cell height (so a ~24px tall perched dog renders ~48-72px tall).
            let target_px = (96 * dpi.max(72)) / 96;
            let s = (target_px + cell_h / 3) / cell_h.max(1);
            s.clamp(2, 5)
        }
    }
}

/// Convert a foot position in physical screen space into the top-left origin of the 64x64 scaled canvas.
/// On the taskbar (`apply_sink = false`), paws stand flush on top of the bar; on window borders
/// (`apply_sink = true`), paws drape cleanly over the border by `anchor.sink` pixels.
pub fn foot_to_canvas_origin(
    foot: PxPoint,
    anchor: AnchorSpec,
    scale: u32,
    apply_sink: bool,
) -> PxPoint {
    let sink = if apply_sink { anchor.sink } else { 0 };
    let foot_in_canvas_x = (CELL_OFFSET_X + anchor.foot[0]) * scale as i32;
    let foot_in_canvas_y = (CELL_OFFSET_Y + anchor.foot[1] + 1 - sink) * scale as i32;
    PxPoint {
        x: foot.x - foot_in_canvas_x,
        y: foot.y - foot_in_canvas_y,
    }
}

/// Compute the shelf the pet should stand on given desktop monitors, active window, and perch mode.
pub fn solve_shelf(
    monitors: &[Monitor],
    target: Option<WinInfo>,
    mode: PerchMode,
    scale_mode: ScaleMode,
    cell_w: u32,
    cell_h: u32,
    preferred_point: Option<PxPoint>,
) -> Shelf {
    let default_mon = monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.first())
        .copied()
        .unwrap_or(Monitor {
            rect: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            dpi: 96,
            primary: true,
        });

    if mode == PerchMode::ActiveWindow {
        if let Some(win) = target {
            if win.state == WinState::Normal {
                let mon = monitor_for_rect(monitors, win.frame).unwrap_or(default_mon);
                let scale = resolve_scale(scale_mode, mon.dpi, cell_h);
                let pet_w_px = (cell_w * scale) as i32;
                let headroom_needed = ((cell_h as i32 * 55) / 100) * scale as i32;
                let headroom = win.frame.top - mon.work.top;

                // Keep inside Win11 rounded corners (~12 DIP), away from Min/Max/Close (~152 DIP),
                // AND strictly inside the monitor's visible work area so the pet NEVER walks off-screen!
                let corner_px = (12 * mon.dpi as i32) / 96;
                let caption_btns_px = (152 * mon.dpi as i32) / 96;
                let half_canvas = ((CANVAS_W * scale) / 2) as i32;

                let min_x = (win.frame.left + corner_px + half_canvas)
                    .max(mon.work.left + half_canvas);
                let max_x = (win.frame.right - caption_btns_px - half_canvas)
                    .min(mon.work.right - half_canvas);

                if headroom >= headroom_needed
                    && win.frame.top <= mon.work.bottom
                    && max_x - min_x >= pet_w_px / 2
                {
                    return Shelf {
                        kind: ShelfKind::Window(win.id),
                        min_x,
                        max_x,
                        surface_y: win.frame.top,
                        monitor_work: mon.work,
                        monitor_rect: mon.rect,
                        dpi: mon.dpi,
                    };
                }
            }
        }
    }

    // Fallback: taskbar top edge (or bottom of work area) on the best matching monitor.
    let mon = target
        .and_then(|w| monitor_for_rect(monitors, w.frame))
        .or_else(|| preferred_point.and_then(|p| monitor_for_point(monitors, p)))
        .unwrap_or(default_mon);
    let scale = resolve_scale(scale_mode, mon.dpi, cell_h);
    let half_canvas = ((CANVAS_W * scale) / 2) as i32;
    let margin = (12 * mon.dpi as i32) / 96;
    let surface_y = if mon.work.bottom < mon.rect.bottom {
        mon.work.bottom
    } else {
        mon.rect.bottom
    };

    let min_x = mon.work.left + margin + half_canvas;
    let max_x = (mon.work.right - margin - half_canvas).max(min_x);

    Shelf {
        kind: ShelfKind::Taskbar,
        min_x,
        max_x,
        surface_y,
        monitor_work: mon.work,
        monitor_rect: mon.rect,
        dpi: mon.dpi,
    }
}

pub fn monitor_for_point(monitors: &[Monitor], pt: PxPoint) -> Option<Monitor> {
    monitors
        .iter()
        .find(|m| m.rect.contains(pt))
        .copied()
        .or_else(|| monitors.first().copied())
}

pub fn monitor_for_rect(monitors: &[Monitor], r: Rect) -> Option<Monitor> {
    let center = PxPoint {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    };
    monitor_for_point(monitors, center)
}

pub fn canvas_size(scale: u32) -> (u32, u32) {
    (CANVAS_W * scale, CANVAS_H * scale)
}
