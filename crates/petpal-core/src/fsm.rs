use crate::blit::render_to_dib;
use crate::format::{ActionSpec, PetBundle};
use crate::particles::{ParticleKind, ParticlePool};
use crate::perch::{Shelf, ShelfKind, canvas_size, foot_to_canvas_origin, resolve_scale, solve_shelf};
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

    pub fn render_current_frame(&mut self, dst: &mut [u32]) {
        let visual_action = if self.stroll_target_rel.is_some() && self.motion == MotionMode::Perched {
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
            self.vertical_bob_px,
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
            MenuCmd::ResetDefaultPet => {
                let dawg = crate::dawg::default_dawg_bundle();
                self.load_pet(dawg, now_ms, desk);
            }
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

        // Advance horizontal motion during Zoomies or casual autonomous Strolling!
        if self.motion == MotionMode::Perched && self.action == ActionKind::Zoomin {
            if let Some(motion) = self.pet.action(ActionKind::Zoomin).motion {
                let speed_px = motion.speed * self.scale as f32;
                let dt_s = dt_ms as f32 / 1000.0;
                self.foot_x_fp += self.zoom_dir * speed_px * dt_s;
                let mut turned = false;
                if self.foot_x_fp <= self.shelf.min_x as f32 {
                    self.foot_x_fp = self.shelf.min_x as f32;
                    self.zoom_dir = 1.0;
                    turned = true;
                } else if self.foot_x_fp >= self.shelf.max_x as f32 {
                    self.foot_x_fp = self.shelf.max_x as f32;
                    self.zoom_dir = -1.0;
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
                        -self.zoom_dir * 14.0,
                        -5.0,
                        320,
                    );
                }
            }
        } else if self.motion == MotionMode::Perched {
            if let Some(target_rel) = self.stroll_target_rel {
                let span = (self.shelf.max_x - self.shelf.min_x).max(0) as f32;
                let target_x = self.shelf.min_x as f32 + span * target_rel;
                let diff = target_x - self.foot_x_fp;
                let walk_speed_px = 28.0 * self.scale as f32;
                let step_px = walk_speed_px * (dt_ms as f32 / 1000.0);
                if diff.abs() <= step_px.max(2.0) || span < 8.0 {
                    self.foot_x_fp = target_x;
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
                    let dir = diff.signum();
                    self.foot_x_fp += dir * step_px;
                    self.facing_right = dir > 0.0;
                    if span > 1.0 {
                        self.rel_x = ((self.foot_x_fp - self.shelf.min_x as f32) / span).clamp(0.0, 1.0);
                    }
                    self.dirty_place = true;
                }
            }
        }

        // Step animation frame clock (relaxed trotting cadence during casual stroll).
        let is_strolling = self.stroll_target_rel.is_some() && self.motion == MotionMode::Perched;
        let spec = if is_strolling {
            self.pet.action(ActionKind::Zoomin).clone()
        } else {
            self.pet.action(self.action).clone()
        };
        let frame_ms = if is_strolling {
            145u64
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
        if self.motion == MotionMode::Perched && now_ms >= self.next_decision_ms && !self.target_dragging {
            self.choose_next_action(now_ms, desk);
        }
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
        }
    }

    fn build_out(&mut self, now_ms: u64) -> Out {
        let origin = foot_to_canvas_origin(
            PxPoint {
                x: self.foot_x_fp.round() as i32,
                y: self.foot_y_fp.round() as i32,
            },
            self.pet.manifest.anchor,
            self.scale,
        );
        if origin != self.last_origin {
            self.last_origin = origin;
            self.dirty_place = true;
        }
        let (w, h) = canvas_size(self.scale);

        // Compute optimal next wakeup timer (0 wakeups when hidden/paused/suspended!).
        let next_wake_ms = if self.paused || self.suspended {
            None
        } else if !self.visible {
            // Lazy 500ms quiet-mode check only while hidden due to fullscreen app.
            Some(500)
        } else if matches!(self.motion, MotionMode::Falling { .. })
            || self.action == ActionKind::Zoomin
            || self.stroll_target_rel.is_some()
        {
            Some(33) // smooth ~30fps horizontal stroll/sprint / gravity fall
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
}
