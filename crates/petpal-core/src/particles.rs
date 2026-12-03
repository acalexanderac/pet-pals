use crate::format::premul_rgba;
use crate::types::{CANVAS_H, CANVAS_W};

pub const MAX_PARTICLES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Zzz,
    Heart,
    Dust,
    Exclaim,
    Question,
}

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub active: bool,
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age_ms: u32,
    pub life_ms: u32,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            active: false,
            kind: ParticleKind::Dust,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            age_ms: 0,
            life_ms: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParticlePool {
    pub items: [Particle; MAX_PARTICLES],
}

impl Default for ParticlePool {
    fn default() -> Self {
        Self {
            items: [Particle::default(); MAX_PARTICLES],
        }
    }
}

impl ParticlePool {
    pub fn has_active(&self) -> bool {
        self.items.iter().any(|p| p.active)
    }

    pub fn clear(&mut self) {
        for p in &mut self.items {
            p.active = false;
        }
    }

    pub fn spawn(&mut self, kind: ParticleKind, x: f32, y: f32, vx: f32, vy: f32, life_ms: u32) {
        if let Some(slot) = self.items.iter_mut().find(|p| !p.active) {
            *slot = Particle {
                active: true,
                kind,
                x,
                y,
                vx,
                vy,
                age_ms: 0,
                life_ms: life_ms.max(100),
            };
        }
    }

    /// Advance particles by `dt_ms`. Returns true if any particle changed visually.
    pub fn step(&mut self, dt_ms: u32) -> bool {
        let dt_s = dt_ms as f32 / 1000.0;
        let mut any = false;
        for p in &mut self.items {
            if !p.active {
                continue;
            }
            any = true;
            p.age_ms = p.age_ms.saturating_add(dt_ms);
            if p.age_ms >= p.life_ms {
                p.active = false;
                continue;
            }
            p.x += p.vx * dt_s;
            p.y += p.vy * dt_s;
            if p.kind == ParticleKind::Dust {
                p.vx *= 0.90;
            }
        }
        any
    }

    /// Rasterize all active particles onto the 1x 64x64 logical canvas (premul 0xAARRGGBB).
    pub fn draw(&self, canvas: &mut [u32]) {
        for p in &self.items {
            if !p.active {
                continue;
            }
            let frac = p.age_ms as f32 / p.life_ms as f32;
            let alpha = if frac > 0.7 {
                ((1.0 - (frac - 0.7) / 0.3) * 255.0).clamp(0.0, 255.0) as u8
            } else {
                255
            };
            if alpha == 0 {
                continue;
            }
            let (glyph, w, h, rgb, outline) = match p.kind {
                ParticleKind::Zzz => (GLYPH_Z, 5, 5, (190, 215, 255), Some((18, 22, 34))),
                ParticleKind::Heart => (GLYPH_HEART, 7, 6, (255, 110, 145), Some((32, 12, 20))),
                ParticleKind::Dust => (GLYPH_DUST, 4, 3, (215, 212, 205), None),
                ParticleKind::Exclaim => (GLYPH_EXCLAIM, 3, 7, (255, 220, 95), Some((24, 20, 14))),
                ParticleKind::Question => (GLYPH_QUESTION, 5, 7, (170, 230, 255), Some((16, 22, 30))),
            };

            // Slight sine wobble on Zzz for cozy drift.
            let wobble = if p.kind == ParticleKind::Zzz {
                ((p.age_ms as f32 * 0.006).sin() * 1.5).round() as i32
            } else {
                0
            };

            let bx = p.x.round() as i32 + wobble - (w as i32 / 2);
            let by = p.y.round() as i32 - (h as i32 / 2);

            let fg = premul_rgba(rgb.0, rgb.1, rgb.2, alpha);
            let bg = outline.map(|(r, g, b)| premul_rgba(r, g, b, alpha));

            for gy in 0..h {
                for gx in 0..w {
                    let ch = glyph[gy][gx];
                    let color = match ch {
                        b'#' => fg,
                        b'o' => match bg {
                            Some(c) => c,
                            None => continue,
                        },
                        _ => continue,
                    };
                    let cx = bx + gx as i32;
                    let cy = by + gy as i32;
                    if cx >= 0 && cy >= 0 && (cx as u32) < CANVAS_W && (cy as u32) < CANVAS_H {
                        let idx = (cy as u32 * CANVAS_W + cx as u32) as usize;
                        canvas[idx] = alpha_over(color, canvas[idx]);
                    }
                }
            }
        }
    }
}

#[inline]
pub fn alpha_over(src: u32, dst: u32) -> u32 {
    let sa = (src >> 24) & 0xFF;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let inv = 255 - sa;
    let da = (dst >> 24) & 0xFF;
    let oa = sa + ((da * inv + 127) / 255);
    let sr = (src >> 16) & 0xFF;
    let sg = (src >> 8) & 0xFF;
    let sb = src & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let or = (sr + ((dr * inv + 127) / 255)).min(255);
    let og = (sg + ((dg * inv + 127) / 255)).min(255);
    let ob = (sb + ((db * inv + 127) / 255)).min(255);
    (oa.min(255) << 24) | (or << 16) | (og << 8) | ob
}

const GLYPH_Z: &[&[u8]] = &[
    b"#####",
    b"ooo#o",
    b"oo#oo",
    b"o#ooo",
    b"#####",
];

const GLYPH_HEART: &[&[u8]] = &[
    b".oo.oo.",
    b"o##o##o",
    b"o#####o",
    b".o###o.",
    b"..o#o..",
    b"...o...",
];

const GLYPH_DUST: &[&[u8]] = &[
    b".##.",
    b"####",
    b".##.",
];

const GLYPH_EXCLAIM: &[&[u8]] = &[
    b"o#o",
    b"o#o",
    b"o#o",
    b"o#o",
    b"ooo",
    b"o#o",
    b"ooo",
];

const GLYPH_QUESTION: &[&[u8]] = &[
    b".###.",
    b"o#o#o",
    b"..o#o",
    b".o#o.",
    b".o#o.",
    b".ooo.",
    b".o#o.",
];
