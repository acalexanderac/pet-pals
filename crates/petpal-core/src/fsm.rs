use crate::blit::render_to_dib;
use crate::format::{ActionSpec, PetBundle};
use crate::particles::{ParticleKind, ParticlePool};
use crate::perch::{Shelf, ShelfKind, canvas_size, foot_to_canvas_origin, resolve_scale, solve_shelf};
use crate::toy::{
    TOY_RADIUS_PX, ToyKind, ToyMotion, ToyOut, ToyState, render_toy_to_dib, toy_canvas_size,
    toy_center_to_origin,
};
use crate::types::{
    ActionKind, CELL_OFFSET_X, Desktop, Event, LoopMode, MenuCmd, Out, PerchMode,
    PersonalityPreset, PointerEv, PxPoint, PxSize, ScaleMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MotionMode {
    Perched,
    Dragging {
        grab_dx: i32,
        grab_dy: i32,
    },
    Falling {
        vy_fp: i32, // fixed-point px/sec (x16)
    },
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    fn range_u64(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u32() as u64 % (hi - lo + 1))
    }
}

pub struct Engine {
    pet: PetBundle,
    rng: Rng,

    // User preferences
    perch_mode: PerchMode,
    personality: PersonalityPreset,
    scale_mode: ScaleMode,
    capture_excluded: bool,
    sticker_halo: bool,
    paused: bool,
    suspended: bool,

    // Current action & animation clock
    action: ActionKind,
    frame_step: usize,
    pingpong_rev: bool,
    last_frame_ms: u64,
    last_tick_ms: u64,
    next_decision_ms: u64,
    last_particle_spawn_ms: u64,

    // Internal mood floats
    energy: f32,
    affection: f32,
    pet_sweep_count: u8,
    last_pet_ms: u64,

    // Spatial state
    shelf: Shelf,
    /// Relative X along current shelf [0.0..1.0], remembered cleanly as windows resize.
    rel_x: f32,
    foot_x_fp: f32,
    foot_y_fp: f32,
    vx_fp: f32,
    facing_right: bool,
    zoom_dir: f32, // +1.0 or -1.0
    /// When `Some(rel)`, Mochi casually walks/trots along the shelf to that spot on his own.
    stroll_target_rel: Option<f32>,
    motion: MotionMode,
    scale: u32,
    visible: bool,
    opacity: u8,
    vertical_bob_px: i32,
    shoo_until_ms: u64,
    target_dragging: bool,

    // Particles & render dirty tracking
    particles: ParticlePool,
    dirty_pixels: bool,
    dirty_place: bool,
    last_origin: PxPoint,
    last_frame_index: u32,
    last_flip_x: bool,

    // Interactive desktop toy
    toy: Option<ToyState>,
    toy_carry_target_x: Option<f32>,
    next_quick_toy_idx: usize,
}

impl Engine {
    pub fn new(pet: PetBundle, now_ms: u64, desk: &dyn Desktop) -> Self {
        let cell = pet.manifest.sprite.cell;
        let personality = pet.manifest.personality.preset;
        let shelf = solve_shelf(
            desk.monitors(),
            desk.target(),
            PerchMode::ActiveWindow,
            ScaleMode::Auto,
            cell[0],
            cell[1],
            None,
        );
        let scale = resolve_scale(ScaleMode::Auto, shelf.dpi, cell[1]);
        let rel_x = 0.14; // Cozy left-side perch, just like the T3 composer dog!
        let foot_x = shelf.min_x as f32 + (shelf.max_x - shelf.min_x) as f32 * rel_x;
        let foot_y = shelf.surface_y as f32;
        let origin = foot_to_canvas_origin(
            PxPoint {
                x: foot_x.round() as i32,
                y: foot_y.round() as i32,
            },
            pet.manifest.anchor,
            scale,
            matches!(shelf.kind, ShelfKind::Window(_)),
        );

        Self {
            pet,
            rng: Rng::new(now_ms ^ 0x5EED_CAFE_1337),
            perch_mode: PerchMode::ActiveWindow,
            personality,
            scale_mode: ScaleMode::Auto,
            capture_excluded: false,
            sticker_halo: false,
            paused: false,
            suspended: false,
            action: ActionKind::Sit,
            frame_step: 0,
            pingpong_rev: false,
            last_frame_ms: now_ms,
            last_tick_ms: now_ms,
            next_decision_ms: now_ms + 3_500,
            last_particle_spawn_ms: now_ms,
            energy: 0.72,
            affection: 0.5,
            pet_sweep_count: 0,
            last_pet_ms: 0,
            shelf,
            rel_x,
            foot_x_fp: foot_x,
            foot_y_fp: foot_y,
            vx_fp: 0.0,
            facing_right: true,
            zoom_dir: 1.0,
            stroll_target_rel: None,
            motion: MotionMode::Perched,
            scale,
            visible: true,
            opacity: 255,
            vertical_bob_px: 0,
            shoo_until_ms: 0,
            target_dragging: false,
            particles: ParticlePool::default(),
            dirty_pixels: true,
            dirty_place: true,
            last_origin: origin,
            last_frame_index: u32::MAX,
            last_flip_x: false,
            toy: None,
            toy_carry_target_x: None,
            next_quick_toy_idx: 0,
        }
    }

    pub fn pet(&self) -> &PetBundle {
        &self.pet
    }

    pub fn action(&self) -> ActionKind {
        self.action
    }

    pub fn perch_mode(&self) -> PerchMode {
        self.perch_mode
    }

    pub fn personality(&self) -> PersonalityPreset {
        self.personality
    }

    pub fn scale_mode(&self) -> ScaleMode {
        self.scale_mode
    }

    pub fn capture_excluded(&self) -> bool {
        self.capture_excluded
    }

    pub fn sticker_halo(&self) -> bool {
        self.sticker_halo
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn active_toy(&self) -> Option<ToyKind> {
        self.toy.map(|t| t.kind)
    }

    pub fn next_quick_toy(&mut self) -> ToyKind {
        let kind = ToyKind::ALL[self.next_quick_toy_idx % ToyKind::ALL.len()];
        self.next_quick_toy_idx = (self.next_quick_toy_idx + 1) % ToyKind::ALL.len();
        kind
    }

    fn is_toy_running(&self, now_ms: u64) -> bool {
        if self.motion != MotionMode::Perched {
            return false;
        }
        let Some(toy) = self.toy else {
            return false;
        };
        match toy.motion {
            ToyMotion::Carried => true,
            ToyMotion::Airborne | ToyMotion::Resting => {
                toy.play_rounds_left > 0
                    && now_ms >= toy.pet_cooldown_until_ms
                    && (toy.x - self.foot_x_fp).abs() > 14.0 * self.scale as f32
            }
            ToyMotion::Dragged { .. } => false,
        }
    }

    pub fn render_current_toy(&mut self, dst: &mut [u32]) {
        if let Some(toy) = self.toy.as_mut() {
            let rot = toy.rot_step();
            render_toy_to_dib(toy.kind, rot, self.scale, dst);
            toy.last_rot_step = rot;
            toy.last_kind = toy.kind;
            toy.dirty_pixels = false;
        } else {
            dst.fill(0);
        }
    }

    pub fn load_pet(&mut self, pet: PetBundle, now_ms: u64, desk: &dyn Desktop) -> Out {
        self.personality = pet.manifest.personality.preset;
        self.pet = pet;
        self.particles.clear();
        self.set_action(ActionKind::Sit, now_ms, 8_000);
        self.particles.spawn(ParticleKind::Heart, 32.0, 18.0, 0.0, -10.0, 1100);
        self.recompute_shelf(desk, true);
        self.dirty_pixels = true;
        self.dirty_place = true;
        self.build_out(now_ms)
    }

    fn run_bob_px(&self) -> i32 {
        if self.motion != MotionMode::Perched {
            return 0;
        }
        let is_toy_running = self.is_toy_running(self.last_tick_ms);
        if self.action == ActionKind::Zoomin || is_toy_running {
            // Crisp 1x-pixel gallop arc: ground push -> mid-air leap (-3) -> tucked gather (-1) -> land (0)
            const GALLOP_ARC: [i32; 4] = [0, -3, -1, 0];
            GALLOP_ARC[self.frame_step % GALLOP_ARC.len()]
        } else if self.stroll_target_rel.is_some() {
            const TROT_ARC: [i32; 4] = [0, -1, 0, -1];
            TROT_ARC[self.frame_step % TROT_ARC.len()]
        } else {
            0
        }
    }

    pub fn render_current_frame(&mut self, dst: &mut [u32]) {
        let toy_running = self.is_toy_running(self.last_tick_ms);
        let visual_action = if (self.stroll_target_rel.is_some() || toy_running)
            && self.motion == MotionMode::Perched
        {
            ActionKind::Zoomin
        } else {
            self.action
        };
        let spec = self.pet.action(visual_action);
        let frame_idx = spec.frames[self.frame_step.min(spec.frames.len() - 1)];
        let flip_x = !self.facing_right
            && (visual_action == ActionKind::Zoomin
                || visual_action == ActionKind::Idle
                || visual_action == ActionKind::Play);

        render_to_dib(
            &self.pet.atlas,
            self.pet.manifest.sprite.cell[0],
            self.pet.manifest.sprite.cell[1],
            self.pet.manifest.sprite.columns,
            frame_idx,
            flip_x,
            self.vertical_bob_px + self.run_bob_px(),
            self.sticker_halo,
            &self.particles,
            self.scale,
            dst,
        );
        self.last_frame_index = frame_idx;
        self.last_flip_x = flip_x;
        self.dirty_pixels = false;
    }

    pub fn step(&mut self, ev: Event, desk: &dyn Desktop) -> Out {
        match ev {
            Event::SystemSuspended { suspended, now_ms } => {
                self.suspended = suspended;
                self.last_tick_ms = now_ms;
                self.last_frame_ms = now_ms;
                self.build_out(now_ms)
            }
            Event::TargetChanged { now_ms }
            | Event::TargetMoved { now_ms }
            | Event::TargetGone { now_ms }
            | Event::DisplaysChanged { now_ms } => {
                self.visible = !desk.quiet_mode();
                self.recompute_shelf(desk, false);
                self.build_out(now_ms)
            }
            Event::TargetDragStart { now_ms } => {
                self.target_dragging = true;
                if matches!(self.shelf.kind, ShelfKind::Window(_))
                    && self.action != ActionKind::Sit
                    && self.action != ActionKind::Sleep
                {
                    self.set_action(ActionKind::Sit, now_ms, 5_000);
                }
                self.build_out(now_ms)
            }
            Event::TargetDragEnd { now_ms } => {
                self.target_dragging = false;
                self.recompute_shelf(desk, false);
                self.build_out(now_ms)
            }
            Event::Menu { now_ms, cmd } => {
                self.handle_menu(now_ms, cmd, desk);
                self.build_out(now_ms)
            }
            Event::Pointer { now_ms, ev } => {
                self.handle_pointer(now_ms, ev, desk);
                self.build_out(now_ms)
            }
            Event::ToyPointer { now_ms, ev } => {
                self.handle_toy_pointer(now_ms, ev);
                self.build_out(now_ms)
            }
            Event::Tick { now_ms } => {
                self.handle_tick(now_ms, desk);
                self.build_out(now_ms)
            }
        }
    }

    fn handle_menu(&mut self, now_ms: u64, cmd: MenuCmd, desk: &dyn Desktop) {
        match cmd {
            MenuCmd::ForceAction(act) => {
                let dur = match act {
                    ActionKind::Zoomin => 4_500,
                    ActionKind::Play => 3_500,
                    ActionKind::Sleep => 45_000,
                    _ => 15_000,
                };
                self.set_action(act, now_ms, dur);
                if act == ActionKind::Play {
                    self.particles.spawn(ParticleKind::Heart, 32.0, 18.0, 2.0, -12.0, 1100);
                } else if act == ActionKind::Sleep {
                    self.particles.spawn(ParticleKind::Zzz, 40.0, 22.0, 4.0, -9.0, 1500);
                }
            }
            MenuCmd::SetPerchMode(mode) => {
                self.perch_mode = mode;
                self.shoo_until_ms = 0;
                self.recompute_shelf(desk, true);
            }
            MenuCmd::SetPersonality(p) => {
                self.personality = p;
                self.next_decision_ms = now_ms + 3_000;
            }
            MenuCmd::SetScale(mode) => {
                self.scale_mode = mode;
                self.recompute_shelf(desk, true);
            }
            MenuCmd::ToggleCaptureExcluded => {
                self.capture_excluded = !self.capture_excluded;
            }
            MenuCmd::ToggleHalo => {
                self.sticker_halo = !self.sticker_halo;
                self.dirty_pixels = true;
            }
            MenuCmd::TogglePaused => {
                self.paused = !self.paused;
                self.last_tick_ms = now_ms;
                self.last_frame_ms = now_ms;
            }
            MenuCmd::Shoo => {
                // Politely hop to the taskbar for 10 minutes or to the opposite end of the shelf.
                self.shoo_until_ms = now_ms + 10 * 60 * 1000;
                self.rel_x = if self.rel_x < 0.5 { 0.85 } else { 0.12 };
                self.particles.spawn(ParticleKind::Exclaim, 32.0, 16.0, 0.0, -8.0, 700);
                self.recompute_shelf(desk, true);
                self.set_action(ActionKind::Sit, now_ms, 12_000);
            }
            MenuCmd::ThrowToy(kind) => {
                self.throw_toy(kind, now_ms, desk);
            }
            MenuCmd::ClearToy => {
                self.toy = None;
                self.toy_carry_target_x = None;
            }
            MenuCmd::ResetDefaultPet => {
                let dawg = crate::dawg::default_dawg_bundle();
                self.load_pet(dawg, now_ms, desk);
            }
        }
    }

    fn toy_floor_y(&self) -> f32 {
        self.shelf.surface_y as f32 - TOY_RADIUS_PX * self.scale as f32
    }

    fn throw_toy(&mut self, kind: ToyKind, now_ms: u64, desk: &dyn Desktop) {
        self.toy_carry_target_x = None;
        self.stroll_target_rel = None;

        let shelf_mid = (self.shelf.min_x + self.shelf.max_x) as f32 * 0.5;
        let dir = if self.foot_x_fp < shelf_mid { 1.0 } else { -1.0 };
        let floor_y = self.toy_floor_y();

        // Spawn slightly above the shelf near the pet (or cursor if on the same shelf side) and arc across!
        let (spawn_x, spawn_y, vx, vy) = if let Some(cur) = desk.cursor() {
            let cx = (cur.x as f32).clamp(self.shelf.min_x as f32, self.shelf.max_x as f32);
            let cy = (cur.y as f32).clamp(
                self.shelf.monitor_rect.top as f32 + 24.0,
                floor_y - 24.0 * self.scale as f32,
            );
            let throw_dir = if (cx - self.foot_x_fp).abs() < 80.0 {
                dir
            } else if cx > shelf_mid {
                -1.0
            } else {
                1.0
            };
            (cx, cy, throw_dir * (300.0 + self.rng.next_f32() * 140.0), -260.0)
        } else {
            let sx = (self.foot_x_fp + dir * 24.0 * self.scale as f32)
                .clamp(self.shelf.min_x as f32, self.shelf.max_x as f32);
            let sy = (floor_y - 44.0 * self.scale as f32).max(self.shelf.monitor_rect.top as f32 + 20.0);
            (sx, sy, dir * (340.0 + self.rng.next_f32() * 120.0), -320.0)
        };

        self.toy = Some(ToyState::new(kind, spawn_x, spawn_y, vx, vy, now_ms));
        self.facing_right = spawn_x >= self.foot_x_fp;
        self.energy = (self.energy + 0.25).min(1.0);
        self.particles.spawn(ParticleKind::Exclaim, 32.0, 15.0, 0.0, -10.0, 650);
        if self.action == ActionKind::Sleep || self.action == ActionKind::Sit {
            self.set_action(ActionKind::Idle, now_ms, 8_000);
        }
        self.dirty_pixels = true;
    }

    fn handle_toy_pointer(&mut self, now_ms: u64, ev: PointerEv) {
        let Some(toy) = self.toy.as_mut() else {
            return;
        };
        match ev {
            PointerEv::Down { screen, .. } => {
                self.toy_carry_target_x = None;
                toy.motion = ToyMotion::Dragged {
                    grab_dx: toy.x.round() as i32 - screen.x,
                    grab_dy: toy.y.round() as i32 - screen.y,
                };
                toy.vx = 0.0;
                toy.vy = 0.0;
                toy.last_drag_x = toy.x;
                toy.last_drag_y = toy.y;
                toy.last_drag_ms = now_ms;
                toy.drag_vx = 0.0;
                toy.drag_vy = 0.0;
                toy.play_rounds_left = 4;
                toy.dirty_place = true;
                if self.action == ActionKind::Sleep {
                    self.set_action(ActionKind::Idle, now_ms, 8_000);
                }
            }
            PointerEv::Move { screen, .. } => {
                if let ToyMotion::Dragged { grab_dx, grab_dy } = toy.motion {
                    let nx = (screen.x + grab_dx) as f32;
                    let ny = (screen.y + grab_dy) as f32;
                    let dt_ms = now_ms.saturating_sub(toy.last_drag_ms);
                    if dt_ms >= 8 {
                        let dt_s = (dt_ms as f32 / 1000.0).max(0.008);
                        let inst_vx = ((nx - toy.last_drag_x) / dt_s).clamp(-1400.0, 1400.0);
                        let inst_vy = ((ny - toy.last_drag_y) / dt_s).clamp(-1400.0, 1400.0);
                        // Exponentially smooth velocity so quick flicks feel crisp and natural
                        toy.drag_vx = toy.drag_vx * 0.35 + inst_vx * 0.65;
                        toy.drag_vy = toy.drag_vy * 0.35 + inst_vy * 0.65;
                        toy.last_drag_x = nx;
                        toy.last_drag_y = ny;
                        toy.last_drag_ms = now_ms;
                    }
                    toy.x = nx;
                    toy.y = ny;
                    toy.dirty_place = true;
                    // Pet watches the toy in your hand!
                    let want_right = nx >= self.foot_x_fp;
                    if want_right != self.facing_right {
                        self.facing_right = want_right;
                        self.dirty_pixels = true;
                    }
                }
            }
            PointerEv::Up { .. } => {
                if let ToyMotion::Dragged { .. } = toy.motion {
                    // Decay stale drag velocity if user held still before releasing
                    let stale_ms = now_ms.saturating_sub(toy.last_drag_ms);
                    let (mut vx, mut vy) = if stale_ms > 90 {
                        (0.0, 0.0)
                    } else {
                        (toy.drag_vx, toy.drag_vy)
                    };
                    // Quick click without dragging = cute playful toss across the shelf!
                    if vx.hypot(vy) < 90.0 {
                        let shelf_mid = (self.shelf.min_x + self.shelf.max_x) as f32 * 0.5;
                        let dir = if toy.x < shelf_mid { 1.0 } else { -1.0 };
                        vx = dir * (280.0 + self.rng.next_f32() * 140.0);
                        vy = -340.0;
                    }
                    toy.vx = vx.clamp(-1400.0, 1400.0);
                    toy.vy = vy.clamp(-1400.0, 1000.0);
                    toy.motion = ToyMotion::Airborne;
                    toy.play_rounds_left = 4;
                    toy.pet_cooldown_until_ms = now_ms + 180;
                    toy.dirty_place = true;
                    self.particles.spawn(ParticleKind::Exclaim, 32.0, 15.0, 0.0, -10.0, 600);
                    self.dirty_pixels = true;
                }
            }
            PointerEv::DoubleClick { .. } => {
                let shelf_mid = (self.shelf.min_x + self.shelf.max_x) as f32 * 0.5;
                let dir = if toy.x < shelf_mid { 1.0 } else { -1.0 };
                toy.motion = ToyMotion::Airborne;
                toy.vx = dir * 420.0;
                toy.vy = -520.0;
                toy.play_rounds_left = 4;
                toy.pet_cooldown_until_ms = now_ms + 200;
                toy.dirty_place = true;
                self.particles.spawn(ParticleKind::Heart, 32.0, 16.0, 2.0, -12.0, 1000);
                self.dirty_pixels = true;
            }
            PointerEv::Hover { .. } => {}
        }
    }

    fn handle_pointer(&mut self, now_ms: u64, ev: PointerEv, desk: &dyn Desktop) {
        match ev {
            PointerEv::Down { screen, .. } => {
                // Start custom drag tracking; if released quickly without moving far, treat as pet click!
                self.motion = MotionMode::Dragging {
                    grab_dx: self.foot_x_fp.round() as i32 - screen.x,
                    grab_dy: self.foot_y_fp.round() as i32 - screen.y,
                };
                self.last_pet_ms = now_ms;
                if self.action == ActionKind::Sleep {
                    self.particles.spawn(ParticleKind::Exclaim, 32.0, 16.0, 0.0, -10.0, 700);
                }
                self.set_action(ActionKind::Play, now_ms, 3_000);
            }
            PointerEv::Move { screen, .. } => {
                if let MotionMode::Dragging { grab_dx, grab_dy } = self.motion {
                    let nx = (screen.x + grab_dx) as f32;
                    let ny = (screen.y + grab_dy) as f32;
                    if (nx - self.foot_x_fp).abs() > 1.5 {
                        self.facing_right = nx >= self.foot_x_fp;
                    }
                    self.foot_x_fp = nx;
                    self.foot_y_fp = ny;
                    self.dirty_place = true;
                }
            }
            PointerEv::Up { .. } => {
                if let MotionMode::Dragging { .. } = self.motion {
                    // Check if user dropped the pet near the shelf or high in the air.
                    self.recompute_shelf(desk, false);
                    let shelf_span = (self.shelf.max_x - self.shelf.min_x).max(1) as f32;
                    self.rel_x = ((self.foot_x_fp - self.shelf.min_x as f32) / shelf_span).clamp(0.0, 1.0);
                    self.foot_x_fp = self.shelf.min_x as f32 + shelf_span * self.rel_x;

                    if (self.foot_y_fp - self.shelf.surface_y as f32).abs() > 12.0
                        && self.foot_y_fp < self.shelf.surface_y as f32
                    {
                        self.motion = MotionMode::Falling { vy_fp: 0 };
                    } else {
                        self.foot_y_fp = self.shelf.surface_y as f32;
                        self.motion = MotionMode::Perched;
                        self.affection = (self.affection + 0.15).min(1.0);
                        self.particles.spawn(ParticleKind::Heart, 32.0, 16.0, 3.0, -14.0, 1100);
                        self.set_action(ActionKind::Play, now_ms, 2_800);
                    }
                    self.dirty_place = true;
                }
            }
            PointerEv::DoubleClick { .. } => {
                self.motion = MotionMode::Perched;
                self.foot_y_fp = self.shelf.surface_y as f32;
                self.energy = (self.energy + 0.35).min(1.0);
                self.zoom_dir = if self.rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
                self.facing_right = self.zoom_dir > 0.0;
                self.set_action(ActionKind::Zoomin, now_ms, 4_200);
                self.particles.spawn(ParticleKind::Exclaim, 32.0, 15.0, 0.0, -10.0, 650);
                self.dirty_pixels = true;
            }
            PointerEv::Hover { local, .. } => {
                // Petting gesture: multiple cursor passes over the pet trigger joyful Play + hearts!
                if now_ms.saturating_sub(self.last_pet_ms) > 220 {
                    if now_ms.saturating_sub(self.last_pet_ms) < 1_400 {
                        self.pet_sweep_count = self.pet_sweep_count.saturating_add(1);
                    } else {
                        self.pet_sweep_count = 1;
                    }
                    self.last_pet_ms = now_ms;

                    // Look toward local pointer X while sitting/idle.
                    let pet_center_x = ((CELL_OFFSET_X + self.pet.manifest.anchor.foot[0]) * self.scale as i32) as i32;
                    let want_right = local.x >= pet_center_x;
                    if want_right != self.facing_right && matches!(self.action, ActionKind::Idle | ActionKind::Play) {
                        self.facing_right = want_right;
                        self.dirty_pixels = true;
                    }

                    if self.pet_sweep_count >= 3 && self.action != ActionKind::Zoomin {
                        self.pet_sweep_count = 0;
                        self.affection = (self.affection + 0.12).min(1.0);
                        self.set_action(ActionKind::Play, now_ms, 2_600);
                        self.particles.spawn(ParticleKind::Heart, 30.0, 18.0, -3.0, -13.0, 1000);
                        self.particles.spawn(ParticleKind::Heart, 36.0, 16.0, 4.0, -15.0, 1150);
                    }
                }
            }
        }
    }

    fn handle_tick(&mut self, now_ms: u64, desk: &dyn Desktop) {
        let dt_ms = now_ms.saturating_sub(self.last_tick_ms).min(250) as u32;
        self.last_tick_ms = now_ms;

        // Reconcile quiet mode (fullscreen game/video) and active shelf on every tick.
        let quiet = desk.quiet_mode();
        self.visible = !quiet;
        if !self.visible || self.paused || self.suspended {
            return;
        }

        if !matches!(self.motion, MotionMode::Dragging { .. }) {
            self.recompute_shelf(desk, false);
        }

        // Advance falling gravity physics if dropped from mid-air.
        if let MotionMode::Falling { mut vy_fp } = self.motion {
            let dt_s = dt_ms as f32 / 1000.0;
            vy_fp = (vy_fp + (1800.0 * dt_s * 16.0) as i32).min(1600 * 16);
            self.foot_y_fp += (vy_fp as f32 / 16.0) * dt_s;
            if self.foot_y_fp >= self.shelf.surface_y as f32 {
                self.foot_y_fp = self.shelf.surface_y as f32;
                self.motion = MotionMode::Perched;
                self.vertical_bob_px = 1; // 1px integer landing settle
                self.particles.spawn(ParticleKind::Dust, 26.0, 58.0, -10.0, -3.0, 320);
                self.particles.spawn(ParticleKind::Dust, 38.0, 58.0, 10.0, -3.0, 320);
                self.set_action(ActionKind::Sit, now_ms, 8_000);
            } else {
                self.motion = MotionMode::Falling { vy_fp };
            }
            self.dirty_place = true;
        } else if self.vertical_bob_px != 0 {
            self.vertical_bob_px = 0;
            self.dirty_pixels = true;
        }

        // Advance toy physics & autonomous fetch/bat play loop!
        let toy_took_control = self.step_toy_and_chase(now_ms, dt_ms, desk);

        // Advance horizontal motion during Zoomies or casual autonomous Strolling!
        if !toy_took_control && self.motion == MotionMode::Perched && self.action == ActionKind::Zoomin {
            if let Some(motion) = self.pet.action(ActionKind::Zoomin).motion {
                let dt_s = dt_ms as f32 / 1000.0;
                // Natural gallop stride surge: faster push-off/leap on frames 1-2, grounded plant on 0 & 3
                let stride_mul = match self.frame_step % 4 {
                    1 => 1.22,
                    2 => 1.08,
                    _ => 0.86,
                };
                let base_speed = motion.speed.min(78.0) * self.scale as f32;
                let desired_vx = self.zoom_dir * base_speed * stride_mul;
                // Smooth acceleration + crisp turnaround skid when reversing direction
                let accel = if self.vx_fp * desired_vx < 0.0 {
                    780.0 * self.scale as f32
                } else {
                    420.0 * self.scale as f32
                };
                let dv = desired_vx - self.vx_fp;
                let max_dv = accel * dt_s;
                self.vx_fp += dv.clamp(-max_dv, max_dv);
                self.foot_x_fp += self.vx_fp * dt_s;

                let mut turned = false;
                if self.foot_x_fp <= self.shelf.min_x as f32 {
                    self.foot_x_fp = self.shelf.min_x as f32;
                    self.zoom_dir = 1.0;
                    self.vx_fp = (self.vx_fp.abs() * 0.25).min(base_speed * 0.35);
                    turned = true;
                } else if self.foot_x_fp >= self.shelf.max_x as f32 {
                    self.foot_x_fp = self.shelf.max_x as f32;
                    self.zoom_dir = -1.0;
                    self.vx_fp = -(self.vx_fp.abs() * 0.25).min(base_speed * 0.35);
                    turned = true;
                }
                self.facing_right = self.zoom_dir > 0.0;
                let span = (self.shelf.max_x - self.shelf.min_x).max(1) as f32;
                self.rel_x = ((self.foot_x_fp - self.shelf.min_x as f32) / span).clamp(0.0, 1.0);
                self.dirty_place = true;
                if turned {
                    self.dirty_pixels = true;
                    let dust_x = if self.facing_right { 20.0 } else { 44.0 };
                    self.particles.spawn(
                        ParticleKind::Dust,
                        dust_x,
                        58.0,
                        -self.zoom_dir * 16.0,
                        -6.0,
                        340,
                    );
                    self.particles.spawn(
                        ParticleKind::Dust,
                        dust_x + if self.facing_right { 3.0 } else { -3.0 },
                        56.0,
                        -self.zoom_dir * 10.0,
                        -9.0,
                        280,
                    );
                }
            }
        } else if !toy_took_control && self.motion == MotionMode::Perched {
            if let Some(target_rel) = self.stroll_target_rel {
                let dt_s = dt_ms as f32 / 1000.0;
                let span = (self.shelf.max_x - self.shelf.min_x).max(0) as f32;
                let target_x = self.shelf.min_x as f32 + span * target_rel;
                let diff = target_x - self.foot_x_fp;
                let dist = diff.abs();
                // Jaunty trot with gentle ease-out deceleration near arrival
                let max_trot = 42.0 * self.scale as f32;
                let ease = (dist / (24.0 * self.scale as f32)).clamp(0.32, 1.0);
                let desired_vx = diff.signum() * max_trot * ease;
                let max_dv = 300.0 * self.scale as f32 * dt_s;
                self.vx_fp += (desired_vx - self.vx_fp).clamp(-max_dv, max_dv);
                let step_px = self.vx_fp.abs() * dt_s;

                if dist <= step_px.max(2.5) || span < 8.0 {
                    self.foot_x_fp = target_x;
                    self.vx_fp = 0.0;
                    self.rel_x = target_rel;
                    self.stroll_target_rel = None;
                    self.dirty_place = true;
                    // Settle naturally into Sit or Idle once we arrive!
                    let next = if self.rng.next_f32() < 0.65 {
                        ActionKind::Sit
                    } else {
                        ActionKind::Idle
                    };
                    let dur = self.rng.range_u64(5_000, 11_000);
                    self.set_action(next, now_ms, dur);
                } else {
                    self.foot_x_fp = (self.foot_x_fp + self.vx_fp * dt_s)
                        .clamp(self.shelf.min_x as f32, self.shelf.max_x as f32);
                    self.facing_right = diff >= 0.0;
                    if span > 1.0 {
                        self.rel_x = ((self.foot_x_fp - self.shelf.min_x as f32) / span).clamp(0.0, 1.0);
                    }
                    self.dirty_place = true;
                }
            } else {
                self.vx_fp = 0.0;
            }
        }

        // Step animation frame clock (hang-time gallop for zoomies/chase, relaxed trot for stroll).
        let is_toy_running = self.is_toy_running(now_ms);
        let is_strolling = self.stroll_target_rel.is_some() && self.motion == MotionMode::Perched;
        let spec = if is_toy_running || is_strolling {
            self.pet.action(ActionKind::Zoomin).clone()
        } else {
            self.pet.action(self.action).clone()
        };
        const GALLOP_MS: [u64; 4] = [95, 115, 95, 105];
        let frame_ms = if is_toy_running || self.action == ActionKind::Zoomin {
            GALLOP_MS[self.frame_step % GALLOP_MS.len()]
        } else if is_strolling {
            135u64
        } else {
            spec.ms.ms_for(self.frame_step) as u64
        };
        if now_ms.saturating_sub(self.last_frame_ms) >= frame_ms {
            self.last_frame_ms = now_ms;
            self.advance_frame(&spec);
            self.dirty_pixels = true;
        }

        // Spawn contextual ambient particles.
        self.maybe_spawn_particles(now_ms);
        if self.particles.step(dt_ms) {
            self.dirty_pixels = true;
        }

        // Gentle energy regen/drain.
        let dt_s = dt_ms as f32 / 1000.0;
        match self.action {
            ActionKind::Sleep => self.energy = (self.energy + 0.03 * dt_s).min(1.0),
            ActionKind::Sit => self.energy = (self.energy + 0.01 * dt_s).min(1.0),
            ActionKind::Zoomin => self.energy = (self.energy - 0.09 * dt_s).max(0.0),
            ActionKind::Play => self.energy = (self.energy - 0.04 * dt_s).max(0.0),
            ActionKind::Idle => {}
        }

        // Check AFK auto-sleep.
        let afk_threshold_ms = self.afk_sleep_ms();
        if self.motion == MotionMode::Perched
            && desk.afk_ms() >= afk_threshold_ms
            && self.action != ActionKind::Sleep
        {
            self.set_action(ActionKind::Sleep, now_ms, 60_000);
        } else if self.action == ActionKind::Sleep
            && desk.afk_ms() < 1_500
            && now_ms >= self.next_decision_ms.saturating_sub(45_000)
        {
            // User came back after being AFK!
            if let Some(cur) = desk.cursor() {
                let dx = (cur.x - self.foot_x_fp as i32).abs();
                let dy = (cur.y - self.foot_y_fp as i32).abs();
                if dx < 90 && dy < 90 {
                    self.particles.spawn(ParticleKind::Exclaim, 32.0, 16.0, 0.0, -9.0, 650);
                    self.set_action(ActionKind::Idle, now_ms, 8_000);
                }
            }
        }

        // Markov behavior transitions when the current state's timer expires.
        if !toy_took_control
            && self.motion == MotionMode::Perched
            && now_ms >= self.next_decision_ms
            && !self.target_dragging
        {
            self.choose_next_action(now_ms, desk);
        }
    }

    /// Step active toy physics and pet chase/bat/carry reactions. Returns true when toy play owns
    /// the pet's horizontal movement for this tick.
    fn step_toy_and_chase(&mut self, now_ms: u64, dt_ms: u32, desk: &dyn Desktop) -> bool {
        let Some(mut toy) = self.toy else {
            self.toy_carry_target_x = None;
            return false;
        };

        let dt_s = dt_ms as f32 / 1000.0;
        let floor_y = self.toy_floor_y();
        let min_x = self.shelf.min_x as f32;
        let max_x = self.shelf.max_x as f32;
        let top_y = self.shelf.monitor_rect.top as f32 + TOY_RADIUS_PX * self.scale as f32;
        let mut took_control = false;

        match toy.motion {
            ToyMotion::Airborne => {
                toy.vy += 1750.0 * dt_s;
                toy.x += toy.vx * dt_s;
                toy.y += toy.vy * dt_s;
                toy.spin_phase += (toy.vx / (20.0 * self.scale as f32).max(1.0)) * dt_s;

                if toy.x <= min_x {
                    toy.x = min_x;
                    toy.vx = toy.vx.abs() * 0.72;
                } else if toy.x >= max_x {
                    toy.x = max_x;
                    toy.vx = -toy.vx.abs() * 0.72;
                }
                if toy.y < top_y {
                    toy.y = top_y;
                    toy.vy = toy.vy.abs() * 0.45;
                }

                if toy.y >= floor_y {
                    toy.y = floor_y;
                    if toy.vy > 115.0 {
                        toy.vy = -toy.vy * toy.elasticity();
                        toy.vx *= 0.86;
                    } else {
                        toy.vy = 0.0;
                        let damp = toy.friction().powf(dt_s * 60.0);
                        toy.vx *= damp;
                        if toy.vx.abs() < 14.0 {
                            toy.vx = 0.0;
                            toy.motion = ToyMotion::Resting;
                        }
                    }
                }
                toy.dirty_place = true;
            }
            ToyMotion::Resting => {
                // Keep resting toy cleanly anchored to shelf bounds
                let clamped_x = toy.x.clamp(min_x, max_x);
                if (clamped_x - toy.x).abs() > 0.5 || (floor_y - toy.y).abs() > 0.5 {
                    toy.x = clamped_x;
                    toy.y = floor_y;
                    toy.dirty_place = true;
                }
            }
            ToyMotion::Dragged { .. } => {
                // User is dragging the toy — pet watches eagerly!
                let want_right = toy.x >= self.foot_x_fp;
                if want_right != self.facing_right {
                    self.facing_right = want_right;
                    self.dirty_pixels = true;
                }
            }
            ToyMotion::Carried => {
                if self.motion != MotionMode::Perched {
                    // User picked up the pet while carrying -> drop the toy gently!
                    toy.motion = ToyMotion::Airborne;
                    toy.vx = if self.facing_right { 70.0 } else { -70.0 };
                    toy.vy = -120.0;
                    self.toy_carry_target_x = None;
                } else {
                    took_control = true;
                    let target_x = self
                        .toy_carry_target_x
                        .unwrap_or((min_x + max_x) * 0.5)
                        .clamp(min_x, max_x);
                    let diff = target_x - self.foot_x_fp;
                    let trot_speed = 64.0 * self.scale as f32;
                    let step_px = trot_speed * dt_s;
                    if diff.abs() <= step_px.max(4.0) {
                        self.foot_x_fp = target_x;
                        let span = (max_x - min_x).max(1.0);
                        self.rel_x = ((self.foot_x_fp - min_x) / span).clamp(0.0, 1.0);
                        self.dirty_place = true;

                        // Drop the toy right in front of the user with a happy hop!
                        let drop_dir = if self.facing_right { 1.0 } else { -1.0 };
                        toy.motion = ToyMotion::Airborne;
                        toy.vx = drop_dir * 85.0;
                        toy.vy = -145.0;
                        toy.play_rounds_left = toy.play_rounds_left.saturating_sub(1);
                        toy.pet_cooldown_until_ms = now_ms + 1_350;
                        self.toy_carry_target_x = None;
                        self.affection = (self.affection + 0.08).min(1.0);
                        self.particles.spawn(ParticleKind::Heart, 32.0, 16.0, 2.0, -13.0, 1_100);
                        self.set_action(ActionKind::Play, now_ms, 1_800);
                    } else {
                        let dir = diff.signum();
                        self.foot_x_fp = (self.foot_x_fp + dir * step_px).clamp(min_x, max_x);
                        self.facing_right = dir > 0.0;
                        let span = (max_x - min_x).max(1.0);
                        self.rel_x = ((self.foot_x_fp - min_x) / span).clamp(0.0, 1.0);
                        self.dirty_place = true;
                    }
                    // Snug mouth position while carrying
                    let mouth_dx = if self.facing_right { 11.0 } else { -11.0 } * self.scale as f32;
                    toy.x = (self.foot_x_fp + mouth_dx).clamp(min_x, max_x);
                    toy.y = self.foot_y_fp - 14.0 * self.scale as f32;
                    toy.dirty_place = true;
                }
            }
        }

        // Autonomous chase & play when perched and the toy still has excitement rounds left!
        if self.motion == MotionMode::Perched
            && matches!(toy.motion, ToyMotion::Airborne | ToyMotion::Resting)
            && toy.play_rounds_left > 0
            && now_ms >= toy.pet_cooldown_until_ms
            && !self.target_dragging
        {
            took_control = true;
            let diff = toy.x - self.foot_x_fp;
            let catch_reach = 18.0 * self.scale as f32;
            let height_reach = 28.0 * self.scale as f32;

            if diff.abs() <= catch_reach && (floor_y - toy.y).abs() <= height_reach {
                // Caught the toy! Either bat it back across the shelf or carry & fetch it!
                self.facing_right = diff >= 0.0;
                self.energy = (self.energy - 0.04).max(0.1);
                let span = (max_x - min_x).max(1.0);
                let should_carry = self.rng.next_f32() < 0.38 && span > 96.0 * self.scale as f32;

                if should_carry {
                    toy.motion = ToyMotion::Carried;
                    let shelf_mid = (min_x + max_x) * 0.5;
                    let fetch_x = desk
                        .cursor()
                        .map(|c| (c.x as f32).clamp(min_x, max_x))
                        .filter(|&cx| (cx - self.foot_x_fp).abs() > 72.0 * self.scale as f32)
                        .unwrap_or_else(|| {
                            if self.foot_x_fp > shelf_mid {
                                min_x + span * 0.22
                            } else {
                                min_x + span * 0.78
                            }
                        });
                    self.toy_carry_target_x = Some(fetch_x);
                    self.particles.spawn(ParticleKind::Heart, 32.0, 17.0, 0.0, -12.0, 950);
                    self.set_action(ActionKind::Idle, now_ms, 8_000);
                } else {
                    // Playful bat across the shelf!
                    let shelf_mid = (min_x + max_x) * 0.5;
                    let bat_dir = if toy.x > shelf_mid { -1.0 } else { 1.0 };
                    toy.motion = ToyMotion::Airborne;
                    toy.vx = bat_dir * (270.0 + self.rng.next_f32() * 190.0);
                    toy.vy = -(250.0 + self.rng.next_f32() * 170.0);
                    toy.play_rounds_left = toy.play_rounds_left.saturating_sub(1);
                    toy.pet_cooldown_until_ms = now_ms + 900;
                    self.facing_right = bat_dir > 0.0;
                    self.particles.spawn(ParticleKind::Heart, 32.0, 16.0, bat_dir * 3.0, -13.0, 1_000);
                    self.particles.spawn(ParticleKind::Dust, 32.0, 58.0, -bat_dir * 12.0, -4.0, 320);
                    let settle_dur = if toy.play_rounds_left == 0 { 6_000 } else { 1_100 };
                    self.set_action(ActionKind::Play, now_ms, settle_dur);
                }
                toy.dirty_place = true;
            } else if diff.abs() > 6.0 {
                // Sprint eagerly toward the toy!
                let dir = diff.signum();
                let chase_speed = 98.0 * self.scale as f32;
                let step_px = (chase_speed * dt_s).min(diff.abs());
                self.foot_x_fp = (self.foot_x_fp + dir * step_px).clamp(min_x, max_x);
                self.facing_right = dir > 0.0;
                let span = (max_x - min_x).max(1.0);
                self.rel_x = ((self.foot_x_fp - min_x) / span).clamp(0.0, 1.0);
                self.dirty_place = true;
                if self.action == ActionKind::Sleep {
                    self.set_action(ActionKind::Idle, now_ms, 8_000);
                }
            }
        }

        if toy.rot_step() != toy.last_rot_step || toy.kind != toy.last_kind {
            toy.dirty_pixels = true;
        }
        self.toy = Some(toy);
        took_control
    }

    fn afk_sleep_ms(&self) -> u64 {
        let base = self.pet.manifest.personality.afk_sleep_secs.max(30) * 1000;
        match self.personality {
            PersonalityPreset::Chill => (base * 2) / 3,
            PersonalityPreset::Velcro => base,
            PersonalityPreset::Gremlin => (base * 3) / 2,
        }
    }

    fn choose_next_action(&mut self, now_ms: u64, desk: &dyn Desktop) {
        if desk.afk_ms() >= self.afk_sleep_ms() {
            self.set_action(ActionKind::Sleep, now_ms, 30_000);
            return;
        }

        let (w_stroll, w_sit, w_idle, w_sleep, w_play, w_zoom) = match self.personality {
            PersonalityPreset::Chill => (18u32, 44, 16, 16, 4, 2),
            PersonalityPreset::Velcro => (34, 24, 14, 5, 13, 10),
            PersonalityPreset::Gremlin => (30, 8, 12, 2, 20, 28),
        };

        let shelf_span = self.shelf.max_x - self.shelf.min_x;
        let can_roam = shelf_span > (self.scale as i32 * 40);
        let can_zoom = shelf_span > (self.scale as i32 * 64) && self.energy > 0.30;
        let wst = if can_roam { w_stroll } else { 0 };
        let wz = if can_zoom { w_zoom } else { 0 };
        let wsl = if self.energy < 0.30 { w_sleep * 3 } else { w_sleep };
        let total = (wst + w_sit + w_idle + wsl + w_play + wz).max(1);
        let roll = self.rng.next_u32() % total;

        if roll < wst {
            // Pick a new destination at least 20% away from our current spot along the shelf!
            let mut target = 0.08 + self.rng.next_f32() * 0.84;
            if (target - self.rel_x).abs() < 0.22 {
                target = if self.rel_x > 0.5 {
                    0.10 + self.rng.next_f32() * 0.28
                } else {
                    0.62 + self.rng.next_f32() * 0.28
                };
            }
            self.set_action(ActionKind::Idle, now_ms, 12_000);
            self.stroll_target_rel = Some(target);
            self.facing_right = target >= self.rel_x;
            return;
        }

        let r2 = roll - wst;
        let next = if r2 < w_sit {
            ActionKind::Sit
        } else if r2 < w_sit + w_idle {
            ActionKind::Idle
        } else if r2 < w_sit + w_idle + wsl {
            ActionKind::Sleep
        } else if r2 < w_sit + w_idle + wsl + w_play {
            ActionKind::Play
        } else {
            ActionKind::Zoomin
        };

        let dur = match next {
            ActionKind::Sit => self.rng.range_u64(5_500, 12_000),
            ActionKind::Idle => self.rng.range_u64(4_000, 8_500),
            ActionKind::Sleep => self.rng.range_u64(14_000, 28_000),
            ActionKind::Play => self.rng.range_u64(2_800, 4_800),
            ActionKind::Zoomin => {
                self.zoom_dir = if self.rel_x > 0.5 { -1.0 } else { 1.0 };
                self.facing_right = self.zoom_dir > 0.0;
                self.rng.range_u64(2_600, 4_800)
            }
        };
        self.set_action(next, now_ms, dur);
    }

    fn maybe_spawn_particles(&mut self, now_ms: u64) {
        match self.action {
            ActionKind::Sleep => {
                if now_ms.saturating_sub(self.last_particle_spawn_ms) >= 1_750 {
                    self.last_particle_spawn_ms = now_ms;
                    self.particles.spawn(ParticleKind::Zzz, 40.0, 28.0, 4.0, -9.0, 1_650);
                }
            }
            ActionKind::Zoomin => {
                if now_ms.saturating_sub(self.last_particle_spawn_ms) >= 240 {
                    self.last_particle_spawn_ms = now_ms;
                    let dx = if self.facing_right { 22.0 } else { 42.0 };
                    self.particles.spawn(
                        ParticleKind::Dust,
                        dx,
                        58.0,
                        -self.zoom_dir * 12.0,
                        -4.0,
                        280,
                    );
                }
            }
            ActionKind::Play => {
                if now_ms.saturating_sub(self.last_particle_spawn_ms) >= 1_100 {
                    self.last_particle_spawn_ms = now_ms;
                    let ox = 28.0 + (self.rng.next_f32() * 10.0);
                    self.particles.spawn(ParticleKind::Heart, ox, 18.0, 2.0, -12.0, 1_050);
                }
            }
            _ => {}
        }
    }

    fn set_action(&mut self, next: ActionKind, now_ms: u64, duration_ms: u64) {
        self.action = next;
        self.stroll_target_rel = None;
        self.frame_step = 0;
        self.pingpong_rev = false;
        self.last_frame_ms = now_ms;
        self.next_decision_ms = now_ms + duration_ms;
        self.dirty_pixels = true;
    }

    fn advance_frame(&mut self, spec: &ActionSpec) {
        let len = spec.frames.len();
        if len <= 1 {
            self.frame_step = 0;
            return;
        }
        match spec.r#loop {
            LoopMode::Loop => {
                self.frame_step = (self.frame_step + 1) % len;
            }
            LoopMode::Pingpong => {
                if self.pingpong_rev {
                    if self.frame_step == 0 {
                        self.pingpong_rev = false;
                        self.frame_step = 1;
                    } else {
                        self.frame_step -= 1;
                    }
                } else if self.frame_step + 1 >= len {
                    self.pingpong_rev = true;
                    self.frame_step = len - 2;
                } else {
                    self.frame_step += 1;
                }
            }
            LoopMode::HoldLast | LoopMode::Once => {
                if self.frame_step + 1 < len {
                    self.frame_step += 1;
                }
            }
        }
    }

    fn recompute_shelf(&mut self, desk: &dyn Desktop, force_snap: bool) {
        let effective_mode = if self.last_tick_ms < self.shoo_until_ms {
            PerchMode::TaskbarOnly
        } else {
            self.perch_mode
        };
        let cell = self.pet.manifest.sprite.cell;
        let new_shelf = solve_shelf(
            desk.monitors(),
            desk.target(),
            effective_mode,
            self.scale_mode,
            cell[0],
            cell[1],
            Some(PxPoint {
                x: self.foot_x_fp.round() as i32,
                y: self.foot_y_fp.round() as i32,
            }),
        );
        let new_scale = resolve_scale(self.scale_mode, new_shelf.dpi, cell[1]);
        if new_scale != self.scale {
            self.scale = new_scale;
            self.dirty_pixels = true;
            self.dirty_place = true;
            if let Some(toy) = self.toy.as_mut() {
                toy.dirty_pixels = true;
                toy.dirty_place = true;
            }
        }

        if new_shelf != self.shelf || force_snap {
            let switched_kind = new_shelf.kind != self.shelf.kind;
            self.shelf = new_shelf;
            if self.motion == MotionMode::Perched {
                let span = (self.shelf.max_x - self.shelf.min_x).max(0) as f32;
                self.foot_x_fp = self.shelf.min_x as f32 + span * self.rel_x;
                self.foot_y_fp = self.shelf.surface_y as f32;
                self.dirty_place = true;
                if switched_kind && !force_snap && self.action == ActionKind::Zoomin {
                    self.action = ActionKind::Sit;
                    self.frame_step = 0;
                    self.dirty_pixels = true;
                }
            }
            let floor_y = self.toy_floor_y();
            let min_x = self.shelf.min_x as f32;
            let max_x = self.shelf.max_x as f32;
            if let Some(toy) = self.toy.as_mut() {
                if toy.motion == ToyMotion::Resting {
                    toy.x = toy.x.clamp(min_x, max_x);
                    toy.y = floor_y;
                    toy.dirty_place = true;
                }
            }
        }
    }

    fn build_out(&mut self, now_ms: u64) -> Out {
        // Always keep perched foot X strictly inside the current shelf bounds.
        if self.motion == MotionMode::Perched {
            self.foot_x_fp = self
                .foot_x_fp
                .clamp(self.shelf.min_x as f32, self.shelf.max_x as f32);
        }
        let (w, h) = canvas_size(self.scale);
        let apply_sink = matches!(self.shelf.kind, ShelfKind::Window(_));
        let mut origin = foot_to_canvas_origin(
            PxPoint {
                x: self.foot_x_fp.round() as i32,
                y: self.foot_y_fp.round() as i32,
            },
            self.pet.manifest.anchor,
            self.scale,
            apply_sink,
        );
        if self.motion == MotionMode::Perched {
            let max_origin_x = (self.shelf.monitor_work.right - w as i32)
                .max(self.shelf.monitor_work.left);
            let max_origin_y = (self.shelf.monitor_rect.bottom - h as i32)
                .max(self.shelf.monitor_rect.top);
            origin.x = origin.x.clamp(self.shelf.monitor_work.left, max_origin_x);
            origin.y = origin.y.clamp(self.shelf.monitor_rect.top, max_origin_y);
        }
        if origin != self.last_origin {
            self.last_origin = origin;
            self.dirty_place = true;
        }

        // Compute interactive toy window output (strictly clamped inside monitor rect).
        let (toy_w, toy_h) = toy_canvas_size(self.scale);
        let mut toy_active_anim = false;
        let toy_out = if let Some(toy) = self.toy.as_mut() {
            let mut toy_origin = toy_center_to_origin(toy.x, toy.y, self.scale);
            if !matches!(toy.motion, ToyMotion::Dragged { .. }) {
                let max_tx = (self.shelf.monitor_work.right - toy_w as i32)
                    .max(self.shelf.monitor_work.left);
                let max_ty = (self.shelf.monitor_rect.bottom - toy_h as i32)
                    .max(self.shelf.monitor_rect.top);
                toy_origin.x = toy_origin.x.clamp(self.shelf.monitor_work.left, max_tx);
                toy_origin.y = toy_origin.y.clamp(self.shelf.monitor_rect.top, max_ty);
            }
            if toy_origin != toy.last_origin {
                toy.last_origin = toy_origin;
                toy.dirty_place = true;
            }
            toy_active_anim = matches!(toy.motion, ToyMotion::Airborne | ToyMotion::Carried)
                || (toy.motion == ToyMotion::Resting && toy.play_rounds_left > 0);
            let out = ToyOut {
                visible: self.visible,
                dirty_pixels: toy.dirty_pixels,
                dirty_place: toy.dirty_place,
                origin: toy_origin,
                size: PxSize { w: toy_w, h: toy_h },
            };
            toy.dirty_place = false;
            out
        } else {
            ToyOut {
                visible: false,
                dirty_pixels: false,
                dirty_place: false,
                origin: PxPoint::default(),
                size: PxSize { w: toy_w, h: toy_h },
            }
        };

        // Compute optimal next wakeup timer (0 wakeups when hidden/paused/suspended!).
        let next_wake_ms = if self.paused || self.suspended {
            None
        } else if !self.visible {
            // Lazy 500ms quiet-mode check only while hidden due to fullscreen app.
            Some(500)
        } else if matches!(self.motion, MotionMode::Falling { .. })
            || self.action == ActionKind::Zoomin
            || self.stroll_target_rel.is_some()
            || toy_active_anim
        {
            Some(33) // smooth ~30fps horizontal stroll/sprint / gravity fall / toy fetch
        } else if self.particles.has_active() {
            Some(50) // crisp 20fps floating particles
        } else {
            let spec = self.pet.action(self.action);
            let frame_dur = spec.ms.ms_for(self.frame_step) as u64;
            let elapsed = now_ms.saturating_sub(self.last_frame_ms);
            let rem = frame_dur.saturating_sub(elapsed).clamp(33, 600);
            Some(rem as u32)
        };

        let out = Out {
            dirty_pixels: self.dirty_pixels,
            dirty_place: self.dirty_place,
            visible: self.visible,
            origin,
            size: PxSize { w, h },
            scale: self.scale,
            opacity: self.opacity,
            click_through_all: false,
            capture_excluded: self.capture_excluded,
            toy: toy_out,
            next_wake_ms,
        };
        self.dirty_place = false;
        out
    }
}

/// Convert premultiplied 0xAARRGGBB pixels to straight RGBA8 bytes (useful for PNG preview dumps).
pub fn premul_to_straight_rgba(pixels: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() * 4);
    for &p in pixels {
        let a = ((p >> 24) & 0xFF) as u8;
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.push(((p >> 16) & 0xFF) as u8);
            out.push(((p >> 8) & 0xFF) as u8);
            out.push((p & 0xFF) as u8);
            out.push(255);
        } else {
            let af = a as u32;
            let r = ((((p >> 16) & 0xFF) * 255 + af / 2) / af).min(255) as u8;
            let g = ((((p >> 8) & 0xFF) * 255 + af / 2) / af).min(255) as u8;
            let b = (((p & 0xFF) * 255 + af / 2) / af).min(255) as u8;
            out.extend_from_slice(&[r, g, b, a]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dawg::default_dawg_bundle;
    use crate::format::{PetBundle, write_stored_zip};
    use crate::types::{Caps, Monitor, Rect, WinInfo, WinState};

    struct FakeDesktop {
        monitors: Vec<Monitor>,
        target: Option<WinInfo>,
        quiet: bool,
        afk: u64,
    }

    impl Desktop for FakeDesktop {
        fn caps(&self) -> Caps {
            Caps {
                perch_on_windows: true,
                alpha_hit_test: true,
                capture_exclusion: true,
                fullscreen_detect: true,
            }
        }
        fn monitors(&self) -> &[Monitor] {
            &self.monitors
        }
        fn target(&self) -> Option<WinInfo> {
            self.target
        }
        fn quiet_mode(&self) -> bool {
            self.quiet
        }
        fn afk_ms(&self) -> u64 {
            self.afk
        }
        fn cursor(&self) -> Option<PxPoint> {
            None
        }
    }

    fn base_desktop(target: Option<WinInfo>) -> FakeDesktop {
        FakeDesktop {
            monitors: vec![Monitor {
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
                    bottom: 1032,
                },
                dpi: 96,
                primary: true,
            }],
            target,
            quiet: false,
            afk: 0,
        }
    }

    #[test]
    fn perches_on_normal_window_and_falls_back_on_maximized() {
        let win = WinInfo {
            id: 42,
            frame: Rect {
                left: 200,
                top: 180,
                right: 1200,
                bottom: 900,
            },
            state: WinState::Normal,
            is_dragging: false,
        };
        let mut desk = base_desktop(Some(win));
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);
        assert_eq!(engine.shelf.kind, ShelfKind::Window(42));
        assert_eq!(engine.shelf.surface_y, 180);
        // Must stay safely left of Min/Max/Close caption buttons (~152 DIP)
        assert!(engine.shelf.max_x <= 1200 - 152);

        // Maximized window should fall back cleanly to the taskbar (y = 1032).
        desk.target = Some(WinInfo {
            state: WinState::Maximized,
            ..win
        });
        engine.step(Event::TargetChanged { now_ms: 1100 }, &desk);
        assert_eq!(engine.shelf.kind, ShelfKind::Taskbar);
        assert_eq!(engine.shelf.surface_y, 1032);
    }

    #[test]
    fn afk_triggers_sleep_and_double_click_triggers_zoomin() {
        let mut desk = base_desktop(None);
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);
        assert_eq!(engine.action(), ActionKind::Sit);

        desk.afk = 200_000;
        engine.step(Event::Tick { now_ms: 1100 }, &desk);
        assert_eq!(engine.action(), ActionKind::Sleep);

        desk.afk = 0;
        engine.step(
            Event::Pointer {
                now_ms: 1200,
                ev: PointerEv::DoubleClick {
                    screen: PxPoint { x: 400, y: 1000 },
                    local: PxPoint { x: 40, y: 40 },
                },
            },
            &desk,
        );
        assert_eq!(engine.action(), ActionKind::Zoomin);
    }

    #[test]
    fn stored_zip_petpal_roundtrip_and_ihdr_guard() {
        let dawg = default_dawg_bundle();
        let manifest_json = serde_json::to_vec(&dawg.manifest).unwrap();

        // Encode dawg atlas to PNG bytes
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, dawg.atlas.width, dawg.atlas.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            let straight = premul_to_straight_rgba(&dawg.atlas.pixels);
            writer.write_image_data(&straight).unwrap();
        }

        let zip_bytes = write_stored_zip(&[
            ("manifest.json", &manifest_json),
            ("atlas.png", &png_bytes),
        ]);
        let loaded = PetBundle::load_bytes(&zip_bytes).expect("roundtrip should succeed");
        assert_eq!(loaded.manifest.name, "Mochi");
        assert_eq!(loaded.atlas.width, 288);
        assert_eq!(loaded.atlas.height, 240);
    }

    #[test]
    fn autonomous_stroll_moves_pet_across_shelf() {
        let desk = base_desktop(None);
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);
        let start_x = engine.foot_x_fp;
        // Advance ~20 seconds in 50ms ticks; Mochi should autonomously stroll or zoom to a new X!
        let mut t = 1000u64;
        let mut moved = false;
        for _ in 0..400 {
            t += 50;
            engine.step(Event::Tick { now_ms: t }, &desk);
            if (engine.foot_x_fp - start_x).abs() > 25.0 {
                moved = true;
                break;
            }
        }
        assert!(moved, "pet should autonomously walk/roam across the shelf");
    }

    #[test]
    fn never_walks_off_monitor_edges_or_sinks_below_taskbar() {
        // Window extending way off both monitor edges
        let wide_win = WinInfo {
            id: 99,
            frame: Rect {
                left: -300,
                top: 200,
                right: 2400,
                bottom: 950,
            },
            state: WinState::Normal,
            is_dragging: false,
        };
        let mut desk = base_desktop(Some(wide_win));
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);
        // Trigger zoomies and simulate 6 seconds across both boundaries
        engine.step(
            Event::Menu {
                now_ms: 1050,
                cmd: MenuCmd::ForceAction(ActionKind::Zoomin),
            },
            &desk,
        );
        let mut t = 1050u64;
        for _ in 0..180 {
            t += 33;
            let out = engine.step(Event::Tick { now_ms: t }, &desk);
            assert!(out.origin.x >= 0, "origin.x went negative: {}", out.origin.x);
            assert!(
                out.origin.x + out.size.w as i32 <= 1920,
                "canvas exceeded monitor right: {} + {}",
                out.origin.x,
                out.size.w
            );
        }

        // Now switch to Taskbar: feet must rest flush at work.bottom (1032) without sinking
        desk.target = None;
        let out = engine.step(Event::TargetChanged { now_ms: t + 50 }, &desk);
        assert_eq!(engine.shelf.kind, ShelfKind::Taskbar);
        let anchor = engine.pet().manifest.anchor;
        let paw_bottom_y = out.origin.y + (crate::types::CELL_OFFSET_Y + anchor.foot[1] + 1) * out.scale as i32;
        assert_eq!(paw_bottom_y, 1032, "paws must stand flush on taskbar top");
    }

    #[test]
    fn restores_visibility_immediately_on_target_change() {
        let mut desk = base_desktop(None);
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);

        desk.quiet = true;
        let hidden = engine.step(Event::Tick { now_ms: 1100 }, &desk);
        assert!(!hidden.visible);

        // Alt+Tabbing out of fullscreen fires TargetChanged before the next tick
        desk.quiet = false;
        let restored = engine.step(Event::TargetChanged { now_ms: 1120 }, &desk);
        assert!(restored.visible, "TargetChanged must immediately restore visibility");
    }

    #[test]
    fn toy_throw_chase_fetch_and_auto_chill() {
        let desk = base_desktop(None);
        let mut engine = Engine::new(default_dawg_bundle(), 1000, &desk);

        // Verify all 4 toy sprites render non-empty crisp pixels
        for kind in ToyKind::ALL {
            let out = engine.step(
                Event::Menu {
                    now_ms: 1050,
                    cmd: MenuCmd::ThrowToy(kind),
                },
                &desk,
            );
            assert!(out.toy.visible);
            let mut dib = vec![0u32; (out.toy.size.w * out.toy.size.h) as usize];
            engine.render_current_toy(&mut dib);
            assert!(dib.iter().any(|&p| p != 0), "toy {kind:?} rendered empty");
        }

        // Simulate 25 seconds of fetch/bat play; toy must stay on-screen and eventually auto-chill!
        let mut t = 1100u64;
        let start_x = engine.foot_x_fp;
        let mut pet_moved = false;
        let mut auto_chilled = false;
        for _ in 0..760 {
            t += 33;
            let out = engine.step(Event::Tick { now_ms: t }, &desk);
            assert!(out.toy.visible);
            assert!(out.toy.origin.x >= 0 && out.toy.origin.x + out.toy.size.w as i32 <= 1920);
            if (engine.foot_x_fp - start_x).abs() > 40.0 {
                pet_moved = true;
            }
            if let Some(toy) = engine.toy {
                if toy.play_rounds_left == 0 && toy.motion == ToyMotion::Resting {
                    auto_chilled = true;
                    break;
                }
            }
        }
        assert!(pet_moved, "pet should chase the thrown toy");
        assert!(auto_chilled, "toy should settle into auto-chill after play rounds");

        // Grabbing and flinging the toy re-triggers play rounds
        engine.step(
            Event::ToyPointer {
                now_ms: t + 20,
                ev: PointerEv::Down {
                    screen: PxPoint { x: 500, y: 980 },
                    local: PxPoint { x: 24, y: 24 },
                },
            },
            &desk,
        );
        engine.step(
            Event::ToyPointer {
                now_ms: t + 50,
                ev: PointerEv::Move {
                    screen: PxPoint { x: 580, y: 900 },
                    local: PxPoint { x: 24, y: 24 },
                },
            },
            &desk,
        );
        engine.step(
            Event::ToyPointer {
                now_ms: t + 70,
                ev: PointerEv::Up {
                    screen: PxPoint { x: 580, y: 900 },
                    local: PxPoint { x: 24, y: 24 },
                },
            },
            &desk,
        );
        assert_eq!(engine.toy.unwrap().motion, ToyMotion::Airborne);
        assert!(engine.toy.unwrap().play_rounds_left > 0);

        // ClearToy puts it away cleanly
        let cleared = engine.step(
            Event::Menu {
                now_ms: t + 100,
                cmd: MenuCmd::ClearToy,
            },
            &desk,
        );
        assert!(!cleared.toy.visible);
        assert!(engine.active_toy().is_none());
    }
}
