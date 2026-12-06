use crate::format::premul_rgba;
use crate::types::{PxPoint, PxSize};

/// Logical toy canvas dimensions (1x source pixels). A 16x16 sprite sits centered inside 24x24
/// with 4px padding on all sides so bouncy squash/spin never clips.
pub const TOY_CANVAS_W: u32 = 24;
pub const TOY_CANVAS_H: u32 = 24;
pub const TOY_SPRITE_OFFSET: i32 = 4;
pub const TOY_RADIUS_PX: f32 = 6.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToyKind {
    Ball,
    Yarn,
    Bone,
    Fish,
}

impl ToyKind {
    pub const ALL: [ToyKind; 4] = [ToyKind::Ball, ToyKind::Yarn, ToyKind::Bone, ToyKind::Fish];

    pub fn label(self) -> &'static str {
        match self {
            ToyKind::Ball => "Tennis Ball",
            ToyKind::Yarn => "Yarn Ball",
            ToyKind::Bone => "Dog Bone",
            ToyKind::Fish => "Fish Plush",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToyOut {
    pub visible: bool,
    pub dirty_pixels: bool,
    pub dirty_place: bool,
    pub origin: PxPoint,
    pub size: PxSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToyMotion {
    Airborne,
    Resting,
    Dragged { grab_dx: i32, grab_dy: i32 },
    Carried,
}

#[derive(Debug, Clone, Copy)]
pub struct ToyState {
    pub kind: ToyKind,
    /// Center position in physical screen space.
    pub x: f32,
    pub y: f32,
    /// Velocity in physical px/sec.
    pub vx: f32,
    pub vy: f32,
    /// Accumulated roll/spin phase (integer part % 4 picks sprite rotation).
    pub spin_phase: f32,
    pub motion: ToyMotion,
    /// How many autonomous fetch/bat rounds the pet will still play before resting.
    pub play_rounds_left: u8,
    /// Cooldown timestamp before the pet reacts to / re-grabs the toy.
    pub pet_cooldown_until_ms: u64,
    /// Track pointer velocity samples during user drag for satisfying flings!
    pub last_drag_x: f32,
    pub last_drag_y: f32,
    pub last_drag_ms: u64,
    pub drag_vx: f32,
    pub drag_vy: f32,
    /// Render cache tracking
    pub last_rot_step: u8,
    pub last_kind: ToyKind,
    pub last_origin: PxPoint,
    pub dirty_pixels: bool,
    pub dirty_place: bool,
}

impl ToyState {
    pub fn new(kind: ToyKind, x: f32, y: f32, vx: f32, vy: f32, now_ms: u64) -> Self {
        Self {
            kind,
            x,
            y,
            vx,
            vy,
            spin_phase: 0.0,
            motion: ToyMotion::Airborne,
            play_rounds_left: 4,
            pet_cooldown_until_ms: now_ms + 220,
            last_drag_x: x,
            last_drag_y: y,
            last_drag_ms: now_ms,
            drag_vx: 0.0,
            drag_vy: 0.0,
            last_rot_step: 255,
            last_kind: kind,
            last_origin: PxPoint::default(),
            dirty_pixels: true,
            dirty_place: true,
        }
    }

    pub fn rot_step(&self) -> u8 {
        ((self.spin_phase.floor() as i32).rem_euclid(4)) as u8
    }

    pub fn elasticity(&self) -> f32 {
        match self.kind {
            ToyKind::Ball => 0.68,
            ToyKind::Yarn => 0.45,
            ToyKind::Bone => 0.52,
            ToyKind::Fish => 0.38,
        }
    }

    pub fn friction(&self) -> f32 {
        match self.kind {
            ToyKind::Ball => 0.94,
            ToyKind::Yarn => 0.92,
            ToyKind::Bone => 0.84,
            ToyKind::Fish => 0.80,
        }
    }
}

pub fn toy_canvas_size(scale: u32) -> (u32, u32) {
    (TOY_CANVAS_W * scale, TOY_CANVAS_H * scale)
}

pub fn toy_center_to_origin(center_x: f32, center_y: f32, scale: u32) -> PxPoint {
    let half_w = (TOY_CANVAS_W * scale) as i32 / 2;
    let half_h = (TOY_CANVAS_H * scale) as i32 / 2;
    PxPoint {
        x: center_x.round() as i32 - half_w,
        y: center_y.round() as i32 - half_h,
    }
}

// 16x16 crisp Stardew-style pixel art templates for all 4 toys!
// Legend: '.' transparent, 'k' outline, 'H' highlight, 'L' light, 'M' mid, 'D' dark, 'W' accent/seam, 'E' eye

const BALL_16: [&[u8; 16]; 16] = [
    b"................",
    b".....kkkkkk.....",
    b"...kkHLLLLLkk...",
    b"..kHHLLWLLLLMk..",
    b"..kHLLWLLLLMML..",
    b".kHLLWLLLLMMMDk.",
    b".kLLWLLLLLMMMDk.",
    b".kLLWLLLLMMMWDk.",
    b".kLLLMLLMMMWDDk.",
    b".kLLMMMMMMWDDDk.",
    b".kLMMMMMMWDDDDk.",
    b"..kMMMMMWDDDDk..",
    b"..kMMMMWDDDDDk..",
    b"...kkDDDDDDkk...",
    b".....kkkkkk.....",
    b"................",
];

const YARN_16: [&[u8; 16]; 16] = [
    b"................",
    b".....kkkkkk.....",
    b"...kkHLLMMMkk...",
    b"..kHLLkMMMMMDk..",
    b"..kLLkHLLMMMMk..",
    b".kHLkHLLkMMMDMk.",
    b".kLkMLLkHLLMMDk.",
    b".kMkMLkHLLkMDDk.",
    b".kMMkkMLLkMDDDk.",
    b".kDMMkMMkMDDkDk.",
    b".kDDMMkkMDDkDDk.",
    b"..kDDMMkDDkDDk..",
    b"..kDDDMMMMDDk...",
    b"...kkDDDDDDkk...",
    b"....kMMkkkkk....",
    b"..kkMMk.........",
];

const BONE_16: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b"................",
    b"..kkk......kkk..",
    b".kHHHk....kHHHk.",
    b".kHLLk....kLLHk.",
    b"..kLLkkkkkkLLk..",
    b"...kLLLLLLLLk...",
    b"...kMMMMMMMMk...",
    b"..kMMkkkkkkMMk..",
    b".kMDDk....kDDMk.",
    b".kDDDk....kDDDk.",
    b"..kkk......kkk..",
    b"................",
    b"................",
    b"................",
];

const FISH_16: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b".......kkkk.....",
    b".....kkHLLLk....",
    b"...kkHLLLLMMkk..",
    b"..kHLLMMEMMMMMk.",
    b".kHLLMMWWMMMMMDk",
    b".kHLLMMMMMMMMMDk",
    b".kLWWWWWMMMMMDkk",
    b"..kWWWWWWMMMDkMk",
    b"...kkWWWWWMDkLMk",
    b".....kkDDDDkkMMk",
    b".......kkkk..kk.",
    b"................",
    b"................",
    b"................",
];

fn toy_color(kind: ToyKind, ch: u8) -> u32 {
    if ch == b'.' {
        return 0;
    }
    match kind {
        ToyKind::Ball => match ch {
            b'k' => premul_rgba(24, 40, 14, 255),
            b'H' => premul_rgba(220, 252, 130, 255),
            b'L' => premul_rgba(164, 232, 56, 255),
            b'M' => premul_rgba(120, 194, 34, 255),
            b'D' => premul_rgba(74, 136, 20, 255),
            b'W' => premul_rgba(246, 248, 242, 255),
            _ => 0,
        },
        ToyKind::Yarn => match ch {
            b'k' => premul_rgba(46, 16, 28, 255),
            b'H' => premul_rgba(255, 164, 186, 255),
            b'L' => premul_rgba(242, 98, 132, 255),
            b'M' => premul_rgba(204, 58, 94, 255),
            b'D' => premul_rgba(146, 34, 62, 255),
            _ => 0,
        },
        ToyKind::Bone => match ch {
            b'k' => premul_rgba(52, 38, 28, 255),
            b'H' => premul_rgba(255, 252, 244, 255),
            b'L' => premul_rgba(244, 236, 218, 255),
            b'M' => premul_rgba(218, 204, 180, 255),
            b'D' => premul_rgba(176, 158, 132, 255),
            _ => 0,
        },
        ToyKind::Fish => match ch {
            b'k' => premul_rgba(18, 36, 48, 255),
            b'H' => premul_rgba(146, 236, 246, 255),
            b'L' => premul_rgba(76, 200, 218, 255),
            b'M' => premul_rgba(44, 150, 178, 255),
            b'D' => premul_rgba(28, 102, 128, 255),
            b'W' => premul_rgba(232, 248, 252, 255),
            b'E' => premul_rgba(20, 22, 28, 255),
            _ => 0,
        },
    }
}

/// Render the toy's 1x 24x24 logical frame with 90-degree crisp pixel rotation and nearest-neighbor
/// integer scaling into the premultiplied BGRA DIB buffer.
pub fn render_toy_to_dib(kind: ToyKind, rot_step: u8, scale: u32, dst: &mut [u32]) {
    let mut logical = [0u32; (TOY_CANVAS_W * TOY_CANVAS_H) as usize];
    let grid = match kind {
        ToyKind::Ball => &BALL_16,
        ToyKind::Yarn => &YARN_16,
        ToyKind::Bone => &BONE_16,
        ToyKind::Fish => &FISH_16,
    };

    // Fish flips horizontally instead of rotating upside-down when sliding; other toys spin 90 deg!
    let r = rot_step % 4;
    for sy in 0..16usize {
        for sx in 0..16usize {
            let ch = grid[sy][sx];
            if ch == b'.' {
                continue;
            }
            let (rx, ry) = if kind == ToyKind::Fish {
                match r {
                    0 => (sx, sy),
                    1 => (15 - sx, sy),
                    2 => (sx, sy.saturating_sub(1)),
                    _ => (15 - sx, sy.saturating_sub(1)),
                }
            } else {
                match r {
                    0 => (sx, sy),
                    1 => (15 - sy, sx),
                    2 => (15 - sx, 15 - sy),
                    _ => (sy, 15 - sx),
                }
            };
            let dx = TOY_SPRITE_OFFSET as usize + rx;
            let dy = TOY_SPRITE_OFFSET as usize + ry;
            logical[dy * TOY_CANVAS_W as usize + dx] = toy_color(kind, ch);
        }
    }

    let s = scale.max(1) as usize;
    let out_w = TOY_CANVAS_W as usize * s;
    let out_h = TOY_CANVAS_H as usize * s;
    debug_assert_eq!(dst.len(), out_w * out_h);

    for sy in 0..TOY_CANVAS_H as usize {
        let row_start = sy * s * out_w;
        let src_row = &logical[sy * TOY_CANVAS_W as usize..(sy + 1) * TOY_CANVAS_W as usize];
        let first_line = &mut dst[row_start..row_start + out_w];
        for (sx, &px) in src_row.iter().enumerate() {
            let base = sx * s;
            for k in 0..s {
                first_line[base + k] = px;
            }
        }
        for dup in 1..s {
            let dst_start = row_start + dup * out_w;
            dst.copy_within(row_start..row_start + out_w, dst_start);
        }
    }
}
