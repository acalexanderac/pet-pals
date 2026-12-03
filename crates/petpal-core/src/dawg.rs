use std::collections::HashMap;

use crate::format::{
    ActionSpec, AnchorSpec, Atlas, FrameDuration, HitboxSpec, Manifest, MotionSpec,
    PersonalitySpec, PetBundle, SpriteSpec, premul_rgba,
};
use crate::types::{LoopMode, PersonalityPreset};

const CELL_W: u32 = 48;
const CELL_H: u32 = 48;
const COLS: u32 = 6;
const ROWS: u32 = 5;

/// Semantic palette for the starter shaggy black dawg ("Mochi"), inspired directly
/// by a fluffy black dog perched on a dark UI border.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Pix {
    Empty = 0,
    Outline = 1,   // #0a0a0d crisp 1px silhouette
    DeepFur = 2,   // #16151b velvety black face/core
    MidFur = 3,    // #27252f mid dark-charcoal shaggy fur
    LightFur = 4,  // #3b3846 shaggy tufts & ear ridges
    Rim = 5,       // #555163 cool top/back rim highlight (dark-theme readable!)
    Muzzle = 6,    // #54505e cool grey muzzle & draped paws
    MuzzleHi = 7,  // #726e7e highlight on paws/muzzle
    EyeWhite = 8,  // #f3f3f7 crisp white eye sclera
    EyePupil = 9,  // #101014 dark pupil
    NoseHi = 10,   // #dcdbe4 tiny nose glint
    Tongue = 11,   // #e87a90 happy pink tongue
    ClosedEye = 12,// #45424f subtle sleepy eyelid crease
}

impl Pix {
    fn to_premul(self) -> u32 {
        match self {
            Pix::Empty => 0,
            Pix::Outline => premul_rgba(10, 10, 13, 255),
            Pix::DeepFur => premul_rgba(22, 21, 27, 255),
            Pix::MidFur => premul_rgba(39, 37, 47, 255),
            Pix::LightFur => premul_rgba(61, 58, 72, 255),
            Pix::Rim => premul_rgba(88, 84, 104, 255),
            Pix::Muzzle => premul_rgba(84, 80, 94, 255),
            Pix::MuzzleHi => premul_rgba(116, 112, 128, 255),
            Pix::EyeWhite => premul_rgba(244, 244, 248, 255),
            Pix::EyePupil => premul_rgba(16, 16, 20, 255),
            Pix::NoseHi => premul_rgba(222, 220, 230, 255),
            Pix::Tongue => premul_rgba(232, 122, 144, 255),
            Pix::ClosedEye => premul_rgba(74, 70, 86, 255),
        }
    }
}

struct CellCanvas {
    px: [Pix; (CELL_W * CELL_H) as usize],
}

impl CellCanvas {
    fn new() -> Self {
        Self {
            px: [Pix::Empty; (CELL_W * CELL_H) as usize],
        }
    }

    fn set(&mut self, x: i32, y: i32, p: Pix) {
        if x >= 0 && y >= 0 && (x as u32) < CELL_W && (y as u32) < CELL_H {
            self.px[(y as u32 * CELL_W + x as u32) as usize] = p;
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, p: Pix) {
        for yy in y..(y + h) {
            for xx in x..(x + w) {
                self.set(xx, yy, p);
            }
        }
    }

    fn fill_ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, p: Pix) {
        if rx <= 0 || ry <= 0 {
            return;
        }
        for y in (cy - ry)..=(cy + ry) {
            for x in (cx - rx)..=(cx + rx) {
                let dx = (x - cx) as f32 / (rx as f32 + 0.35);
                let dy = (y - cy) as f32 / (ry as f32 + 0.35);
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, p);
                }
            }
        }
    }

    /// Add a crisp 1px dark silhouette outline around all non-empty pixels, plus a subtle
    /// cool rim highlight on the very top fur contour so the black dog pops on dark themes.
    fn finish_outline_and_rim(&mut self) {
        let snap = self.px;
        // 1. Add cool rim pixels on top-exposed MidFur/LightFur pixels.
        for y in 1..(CELL_H as i32 - 1) {
            for x in 1..(CELL_W as i32 - 1) {
                let cur = snap[(y as u32 * CELL_W + x as u32) as usize];
                if matches!(cur, Pix::MidFur | Pix::LightFur) {
                    let above = snap[((y - 1) as u32 * CELL_W + x as u32) as usize];
                    if above == Pix::Empty {
                        self.set(x, y, Pix::Rim);
                    }
                }
            }
        }
        // 2. Wrap all filled pixels in a crisp 4-connected dark outline.
        let snap2 = self.px;
        for y in 0..CELL_H as i32 {
            for x in 0..CELL_W as i32 {
                if snap2[(y as u32 * CELL_W + x as u32) as usize] != Pix::Empty {
                    continue;
                }
                let touches = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                    .iter()
                    .any(|&(nx, ny)| {
                        nx >= 0
                            && ny >= 0
                            && (nx as u32) < CELL_W
                            && (ny as u32) < CELL_H
                            && snap2[(ny as u32 * CELL_W + nx as u32) as usize] != Pix::Empty
                    });
                if touches {
                    self.set(x, y, Pix::Outline);
                }
            }
        }
    }

    fn blit_into(&self, atlas: &mut [u32], atlas_w: u32, col: u32, row: u32) {
        let ox = col * CELL_W;
        let oy = row * CELL_H;
        for y in 0..CELL_H {
            for x in 0..CELL_W {
                let p = self.px[(y * CELL_W + x) as usize];
                atlas[((oy + y) * atlas_w + (ox + x)) as usize] = p.to_premul();
            }
        }
    }
}

/// Draw the iconic shaggy black head with floppy shaggy ears, velvety face, grey muzzle & bright eyes.
#[allow(clippy::too_many_arguments)]
fn draw_shaggy_head(
    c: &mut CellCanvas,
    cx: i32,
    cy: i32,
    ear_flare: i32, // 0 normal, +1/+2 flapping up during hops/zoomies
    ear_back: i32,  // >0 streaming back during zoomies
    blink: bool,
    sleep_eyes: bool,
    tongue: bool,
    look_right: bool,
) {
    // Floppy shaggy ears (left & right)
    if ear_back > 0 {
        // Running profile: shaggy ear sweeps back behind head
        c.fill_ellipse(cx - 6 - ear_back, cy - 1 - ear_flare, 6, 3, Pix::MidFur);
        c.fill_ellipse(cx - 8 - ear_back, cy - 1 - ear_flare, 4, 2, Pix::LightFur);
        c.fill_rect(cx - 12 - ear_back, cy - 1 - ear_flare, 3, 2, Pix::MidFur);
    } else if look_right {
        // 3/4 profile: nearer left shaggy ear is lush, far right ear tucks behind cheek
        c.fill_ellipse(cx - 7, cy + 1 - ear_flare, 4, 5, Pix::MidFur);
        c.fill_ellipse(cx - 8, cy + 2 - ear_flare, 3, 3, Pix::LightFur);
        c.set(cx - 11, cy + 3 - ear_flare, Pix::MidFur);

        c.fill_ellipse(cx + 6, cy - 1 - ear_flare, 3, 4, Pix::MidFur);
        c.fill_ellipse(cx + 7, cy - 1 - ear_flare, 2, 2, Pix::LightFur);
    } else {
        // Front iconic shaggy mop ears framing the face (matches user's T3 theme dawg!)
        c.fill_ellipse(cx - 8, cy + 1 - ear_flare, 4, 5, Pix::MidFur);
        c.fill_ellipse(cx - 9, cy + 2 - ear_flare, 3, 3, Pix::LightFur);
        c.set(cx - 12, cy + 3 - ear_flare, Pix::MidFur); // shaggy tuft

        c.fill_ellipse(cx + 8, cy + 1 - ear_flare, 4, 5, Pix::MidFur);
        c.fill_ellipse(cx + 9, cy + 2 - ear_flare, 3, 3, Pix::LightFur);
        c.set(cx + 12, cy + 3 - ear_flare, Pix::MidFur);
    }

    // Fluffy shaggy crown & hair mop on top
    c.fill_ellipse(cx, cy - 3, 8, 5, Pix::MidFur);
    c.fill_ellipse(cx, cy - 5, 6, 3, Pix::LightFur);
    // Shaggy crown spikes (matches the fluffy hair silhouettes in the screenshot!)
    c.set(cx - 4, cy - 8, Pix::LightFur);
    c.set(cx - 1, cy - 9, Pix::LightFur);
    c.set(cx, cy - 9, Pix::LightFur);
    c.set(cx + 3, cy - 8, Pix::LightFur);
    c.set(cx - 6, cy - 6, Pix::LightFur);
    c.set(cx + 6, cy - 6, Pix::LightFur);

    // Velvety dark face core
    c.fill_ellipse(cx, cy + 1, 6, 5, Pix::DeepFur);
    // Soft mid-fur cheek bangs
    c.fill_rect(cx - 6, cy - 2, 2, 4, Pix::MidFur);
    c.fill_rect(cx + 5, cy - 2, 2, 4, Pix::MidFur);

    // Lighter grey muzzle (matches screenshot!)
    let mx = if look_right { cx + 2 } else { cx };
    c.fill_ellipse(mx, cy + 4, 3, 2, Pix::Muzzle);
    c.set(mx, cy + 3, Pix::NoseHi); // tiny bright nose glint
    c.set(mx, cy + 4, Pix::Outline); // cute nose dot below glint

    if tongue {
        c.fill_rect(mx, cy + 6, 2, 2, Pix::Tongue);
        c.set(mx, cy + 7, Pix::Tongue);
    }

    // Crisp 2x2 eyes
    let (lx, rx) = if look_right {
        (cx - 2, cx + 3)
    } else {
        (cx - 4, cx + 2)
    };
    let ey = cy + 1;

    if sleep_eyes {
        c.fill_rect(lx, ey + 1, 2, 1, Pix::ClosedEye);
        c.fill_rect(rx, ey + 1, 2, 1, Pix::ClosedEye);
    } else if blink {
        c.fill_rect(lx, ey + 1, 2, 1, Pix::Muzzle);
        c.fill_rect(rx, ey + 1, 2, 1, Pix::Muzzle);
    } else {
        // Iconic crisp bright 2x2 eyes with pupil
        c.fill_rect(lx, ey, 2, 2, Pix::EyeWhite);
        c.set(lx + 1, ey + 1, Pix::EyePupil);

        c.fill_rect(rx, ey, 2, 2, Pix::EyeWhite);
        c.set(rx + 1, ey + 1, Pix::EyePupil);
    }
}

/// Draw a cute rounded grey paw (with darker outline toe notch like the screenshot!).
fn draw_draped_paw(c: &mut CellCanvas, x: i32, y: i32) {
    c.fill_rect(x, y, 5, 3, Pix::Muzzle);
    c.fill_rect(x + 1, y, 3, 1, Pix::MuzzleHi);
    c.set(x + 2, y + 2, Pix::Outline); // little toe split!
}

/// Draw a stubby standing paw.
fn draw_leg(c: &mut CellCanvas, x: i32, top_y: i32, foot_y: i32) {
    let h = (foot_y - top_y + 1).max(2);
    c.fill_rect(x, top_y, 3, h, Pix::MidFur);
    c.fill_rect(x, foot_y - 1, 3, 2, Pix::Muzzle);
    c.set(x + 1, foot_y - 1, Pix::MuzzleHi);
}

/// Row 0: `sit` (4 frames) — THE signature perched pose from the user's T3 screenshot!
/// Paws extend to y=46 (sink=2 below baseline y=44) so they drape over window borders!
fn draw_sit_frame(frame: usize) -> CellCanvas {
    let mut c = CellCanvas::new();
    let breath = if frame == 1 || frame == 3 { 1 } else { 0 };
    let tail_shift = match frame {
        1 => -1,
        3 => 1,
        _ => 0,
    };

    // Shaggy curled haunch / body to the right-back of head
    c.fill_ellipse(29, 37 + breath, 9, 7, Pix::MidFur);
    c.fill_ellipse(30, 35 + breath, 7, 5, Pix::LightFur);
    c.fill_ellipse(28, 39 + breath, 8, 5, Pix::DeepFur);

    // Curled fluffy tail tucked on far right
    c.fill_ellipse(37, 40 + tail_shift, 4, 3, Pix::MidFur);
    c.fill_ellipse(38, 39 + tail_shift, 2, 2, Pix::LightFur);

    // Shaggy head perched forward-left
    draw_shaggy_head(
        &mut c,
        19,
        36 + breath,
        if frame == 3 { 1 } else { 0 },
        0,
        frame == 2,
        false,
        false,
        false,
    );

    // Two adorable grey paws draping OVER the window border (y = 43..46)!
    draw_draped_paw(&mut c, 10, 43);
    draw_draped_paw(&mut c, 23, 43);

    c.finish_outline_and_rim();
    c
}

/// Row 1: `idle` (5 frames) — Standing shaggy dawg, subtle breathing, tail wag, blink.
fn draw_idle_frame(frame: usize) -> CellCanvas {
    let mut c = CellCanvas::new();
    let bob = if frame == 1 || frame == 3 { 1 } else { 0 };
    let tail_wag = match frame {
        0 => -2,
        1 => 0,
        2 => 2,
        3 => 0,
        _ => -1,
    };

    // Fluffy tail on left (dog faces right)
    c.fill_ellipse(10, 31 + bob + tail_wag / 2, 4, 3, Pix::MidFur);
    c.fill_ellipse(8, 29 + bob + tail_wag, 3, 2, Pix::LightFur);

    // Back legs
    draw_leg(&mut c, 14, 38, 44);
    draw_leg(&mut c, 18, 39, 44);
    // Front legs
    draw_leg(&mut c, 26, 38, 44);
    draw_leg(&mut c, 30, 39, 44);

    // Shaggy fluffy torso
    c.fill_ellipse(22, 35 + bob, 10, 6, Pix::MidFur);
    c.fill_ellipse(21, 33 + bob, 8, 4, Pix::LightFur);
    c.fill_ellipse(23, 37 + bob, 8, 4, Pix::DeepFur);

    // Shaggy head facing right-ish
    draw_shaggy_head(
        &mut c,
        30,
        28 + bob,
        if frame == 4 { 1 } else { 0 },
        0,
        frame == 2,
        false,
        false,
        true,
    );

    c.finish_outline_and_rim();
    c
}

/// Row 2: `sleep` (4 frames) — Cozy curled shaggy loaf resting chin on draped paws.
fn draw_sleep_frame(frame: usize) -> CellCanvas {
    let mut c = CellCanvas::new();
    let breath = match frame {
        0 | 3 => 0,
        _ => 1,
    };

    // Curled loaf body
    c.fill_ellipse(26, 39 + breath, 12, 6, Pix::MidFur);
    c.fill_ellipse(27, 37 + breath, 9, 4, Pix::LightFur);
    c.fill_ellipse(25, 41, 11, 4, Pix::DeepFur);

    // Fluffy tail wrapped snugly around the side
    c.fill_ellipse(36, 42, 4, 3, Pix::MidFur);
    c.fill_ellipse(37, 41, 2, 2, Pix::LightFur);

    // Resting head tucked low
    draw_shaggy_head(&mut c, 18, 39 + breath, 0, 0, false, true, false, false);

    // Paws peeking softly over border
    draw_draped_paw(&mut c, 11, 43);
    draw_draped_paw(&mut c, 21, 43);

    c.finish_outline_and_rim();
    c
}

/// Row 3: `play` (6 frames) — Play-bow, joyful bounce with ears flying & pink tongue!
fn draw_play_frame(frame: usize) -> CellCanvas {
    let mut c = CellCanvas::new();
    match frame {
        0 => {
            // Play-bow: front dipped low, fluffy rump & tail wagging high!
            c.fill_ellipse(10, 26, 4, 3, Pix::LightFur);
            c.fill_ellipse(12, 29, 4, 3, Pix::MidFur);
            draw_leg(&mut c, 14, 36, 44);
            draw_leg(&mut c, 18, 37, 44);
            c.fill_ellipse(20, 33, 8, 6, Pix::MidFur);
            c.fill_ellipse(20, 31, 6, 4, Pix::LightFur);
            c.fill_ellipse(25, 37, 7, 5, Pix::DeepFur);
            draw_draped_paw(&mut c, 27, 42);
            draw_draped_paw(&mut c, 32, 42);
            draw_shaggy_head(&mut c, 31, 33, 1, 0, false, false, true, true);
        }
        1 => {
            // Crouch spring before hop
            c.fill_ellipse(11, 32, 4, 3, Pix::LightFur);
            draw_leg(&mut c, 14, 39, 44);
            draw_leg(&mut c, 29, 39, 44);
            c.fill_ellipse(22, 37, 10, 6, Pix::MidFur);
            c.fill_ellipse(22, 35, 8, 4, Pix::LightFur);
            draw_shaggy_head(&mut c, 29, 30, 0, 0, false, false, true, true);
        }
        2 => {
            // Mid-air joyful hop!
            c.fill_ellipse(9, 25, 4, 3, Pix::LightFur);
            draw_leg(&mut c, 13, 33, 38);
            draw_leg(&mut c, 29, 31, 36);
            c.fill_ellipse(22, 29, 10, 6, Pix::MidFur);
            c.fill_ellipse(22, 27, 8, 4, Pix::LightFur);
            draw_shaggy_head(&mut c, 30, 22, 2, 0, false, false, true, true);
        }
        3 => {
            // Peak hop facing forward-ish with floppy ears flared!
            c.fill_ellipse(10, 23, 4, 3, Pix::LightFur);
            draw_leg(&mut c, 14, 31, 36);
            draw_leg(&mut c, 28, 31, 36);
            c.fill_ellipse(22, 27, 10, 6, Pix::MidFur);
            c.fill_ellipse(22, 25, 8, 4, Pix::LightFur);
            draw_shaggy_head(&mut c, 27, 21, 3, 0, false, false, true, false);
        }
        4 => {
            // Happy landing bounce
            c.fill_ellipse(10, 30, 4, 3, Pix::LightFur);
            draw_leg(&mut c, 14, 38, 44);
            draw_leg(&mut c, 29, 38, 44);
            c.fill_ellipse(22, 36, 10, 6, Pix::MidFur);
            c.fill_ellipse(22, 34, 8, 4, Pix::LightFur);
            draw_shaggy_head(&mut c, 29, 29, 1, 0, false, false, true, true);
        }
        _ => {
            // Excited wag + happy paw lift
            c.fill_ellipse(9, 28, 4, 3, Pix::LightFur);
            draw_leg(&mut c, 14, 38, 44);
            draw_leg(&mut c, 18, 39, 44);
            draw_leg(&mut c, 26, 38, 44);
            draw_draped_paw(&mut c, 32, 39); // raised playful paw!
            c.fill_ellipse(22, 35, 10, 6, Pix::MidFur);
            c.fill_ellipse(22, 33, 8, 4, Pix::LightFur);
            draw_shaggy_head(&mut c, 29, 27, 1, 0, false, false, true, true);
        }
    }
    c.finish_outline_and_rim();
    c
}

/// Row 4: `zoomin` (6 frames) — Full-stride shaggy sprint facing right (mirrored when left)!
fn draw_zoomin_frame(frame: usize) -> CellCanvas {
    let mut c = CellCanvas::new();
    // 6-phase stubby quadruped gallop: (body_y, back_dx, front_dx, back_lift, front_lift, ear_flare)
    let phases: [(i32, i32, i32, i32, i32, i32); 6] = [
        (36, -5, 5, 1, 2, 1),  // extended stretch
        (34, -3, 3, 3, 3, 2),  // airborne suspension
        (36, 1, -1, 0, 1, 1),  // gathering stride
        (37, 4, -4, 1, 0, 0),  // tucked drive
        (35, 1, 2, 2, 3, 1),   // push-off
        (33, -4, 4, 4, 3, 2),  // joyful bound
    ];
    let (by, bl_dx, fl_dx, bl_lift, fl_lift, ear_fl) = phases[frame % 6];

    // Streaming fluffy tail behind
    c.fill_ellipse(9, by - 3, 5, 3, Pix::MidFur);
    c.fill_ellipse(6, by - 4, 3, 2, Pix::LightFur);

    // Back stubby paws kicking
    draw_leg(&mut c, 13 + bl_dx, by + 2, (44 - bl_lift).min(44));
    draw_leg(&mut c, 16 + bl_dx / 2, by + 3, (44 - bl_lift / 2).min(44));

    // Front stubby paws reaching
    draw_leg(&mut c, 28 + fl_dx, by + 2, (44 - fl_lift).min(44));
    draw_leg(&mut c, 25 + fl_dx / 2, by + 3, (44 - fl_lift / 2).min(44));

    // Compact shaggy sprint body
    c.fill_ellipse(22, by, 11, 5, Pix::MidFur);
    c.fill_ellipse(21, by - 2, 9, 3, Pix::LightFur);
    c.fill_ellipse(23, by + 2, 9, 3, Pix::DeepFur);

    // Head leaning forward with ears streaming back & happy tongue out!
    draw_shaggy_head(&mut c, 32, by - 4, ear_fl, 2, false, false, true, true);

    c.finish_outline_and_rim();
    c
}

/// Build the embedded default shaggy black dawg ("Mochi") as a ready-to-render `PetBundle`.
pub fn default_dawg_bundle() -> PetBundle {
    let atlas_w = CELL_W * COLS;
    let atlas_h = CELL_H * ROWS;
    let mut pixels = vec![0u32; (atlas_w * atlas_h) as usize];

    // Row 0: sit (frames 0..4)
    for i in 0..4 {
        draw_sit_frame(i).blit_into(&mut pixels, atlas_w, i as u32, 0);
    }
    // Row 1: idle (frames 6..11)
    for i in 0..5 {
        draw_idle_frame(i).blit_into(&mut pixels, atlas_w, i as u32, 1);
    }
    // Row 2: sleep (frames 12..16)
    for i in 0..4 {
        draw_sleep_frame(i).blit_into(&mut pixels, atlas_w, i as u32, 2);
    }
    // Row 3: play (frames 18..24)
    for i in 0..6 {
        draw_play_frame(i).blit_into(&mut pixels, atlas_w, i as u32, 3);
    }
    // Row 4: zoomin (frames 24..30)
    for i in 0..6 {
        draw_zoomin_frame(i).blit_into(&mut pixels, atlas_w, i as u32, 4);
    }

    let mut actions = HashMap::new();
    actions.insert(
        "sit".into(),
        ActionSpec {
            frames: vec![0, 1, 2, 3],
            ms: FrameDuration::PerFrame(vec![900, 650, 140, 750]),
            r#loop: LoopMode::Loop,
            weight: 5,
            motion: None,
            particles: vec![],
        },
    );
    actions.insert(
        "idle".into(),
        ActionSpec {
            frames: vec![6, 7, 8, 9, 10],
            ms: FrameDuration::PerFrame(vec![420, 320, 140, 340, 380]),
            r#loop: LoopMode::Loop,
            weight: 4,
            motion: None,
            particles: vec![],
        },
    );
    actions.insert(
        "sleep".into(),
        ActionSpec {
            frames: vec![12, 13, 14, 15],
            ms: FrameDuration::Uniform(680),
            r#loop: LoopMode::Pingpong,
            weight: 2,
            motion: None,
            particles: vec!["zzz".into()],
        },
    );
    actions.insert(
        "play".into(),
        ActionSpec {
            frames: vec![18, 19, 20, 21, 22, 23],
            ms: FrameDuration::PerFrame(vec![180, 110, 120, 130, 120, 180]),
            r#loop: LoopMode::Loop,
            weight: 2,
            motion: None,
            particles: vec!["heart".into()],
        },
    );
    actions.insert(
        "zoomin".into(),
        ActionSpec {
            frames: vec![24, 25, 26, 27, 28, 29],
            ms: FrameDuration::Uniform(72),
            r#loop: LoopMode::Loop,
            weight: 1,
            motion: Some(MotionSpec {
                speed: 88.0,
                mirror: true,
            }),
            particles: vec!["dust".into()],
        },
    );

    let manifest = Manifest {
        format: "petpal".into(),
        version: 1,
        id: "builtin-mochi-dawg-v1".into(),
        name: "Mochi".into(),
        author: "Pet Pals".into(),
        sprite: SpriteSpec {
            atlas: "atlas.png".into(),
            cell: [CELL_W, CELL_H],
            columns: COLS,
            facing: "right".into(),
        },
        anchor: AnchorSpec {
            foot: [24, 44],
            sink: 2,
        },
        hitboxes: vec![
            HitboxSpec {
                name: "head".into(),
                rect: [10, 18, 26, 18],
            },
            HitboxSpec {
                name: "body".into(),
                rect: [8, 30, 32, 16],
            },
        ],
        actions,
        personality: PersonalitySpec {
            preset: PersonalityPreset::Velcro,
            afk_sleep_secs: 180,
            zoomie_chance: 0.25,
        },
    };

    PetBundle {
        manifest,
        atlas: Atlas {
            width: atlas_w,
            height: atlas_h,
            pixels,
        },
    }
}
