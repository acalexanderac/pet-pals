use crate::format::{Atlas, premul_rgba};
use crate::particles::{ParticlePool, alpha_over};
use crate::types::{CANVAS_H, CANVAS_W, CELL_OFFSET_X, CELL_OFFSET_Y};

/// Compose the 1x 64x64 logical frame (sprite cell + optional 1px sticker halo + particles)
/// and nearest-neighbor scale it by integer `scale` into the premultiplied BGRA `dst` slice.
#[allow(clippy::too_many_arguments)]
pub fn render_to_dib(
    atlas: &Atlas,
    cell_w: u32,
    cell_h: u32,
    columns: u32,
    frame_index: u32,
    flip_x: bool,
    vertical_offset_px: i32,
    sticker_halo: bool,
    particles: &ParticlePool,
    scale: u32,
    dst: &mut [u32],
) {
    let mut logical = [0u32; (CANVAS_W * CANVAS_H) as usize];

    let col = frame_index % columns;
    let row = frame_index / columns;
    let src_ox = col * cell_w;
    let src_oy = row * cell_h;

    // 1. Copy sprite cell into 64x64 logical canvas with optional horizontal mirror and integer Y offset.
    let copy_w = cell_w.min(CANVAS_W);
    let copy_h = cell_h.min(CANVAS_H);
    for y in 0..copy_h {
        let dy = CELL_OFFSET_Y + y as i32 + vertical_offset_px;
        if dy < 0 || (dy as u32) >= CANVAS_H {
            continue;
        }
        let sy = src_oy + y;
        if sy >= atlas.height {
            continue;
        }
        for x in 0..copy_w {
            let sx_local = if flip_x { copy_w - 1 - x } else { x };
            let sx = src_ox + sx_local;
            if sx >= atlas.width {
                continue;
            }
            let dx = CELL_OFFSET_X + x as i32;
            if dx < 0 || (dx as u32) >= CANVAS_W {
                continue;
            }
            let px = atlas.pixels[(sy * atlas.width + sx) as usize];
            if px != 0 {
                logical[(dy as u32 * CANVAS_W + dx as u32) as usize] = px;
            }
        }
    }

    // 2. Optional subtle 1px light sticker halo around opaque pet pixels (for pitch-black borders).
    if sticker_halo {
        let snap = logical;
        let halo_px = premul_rgba(235, 238, 250, 140);
        for y in 1..(CANVAS_H as i32 - 1) {
            for x in 1..(CANVAS_W as i32 - 1) {
                let idx = (y as u32 * CANVAS_W + x as u32) as usize;
                if snap[idx] != 0 {
                    continue;
                }
                let touches = snap[((y - 1) as u32 * CANVAS_W + x as u32) as usize] != 0
                    || snap[((y + 1) as u32 * CANVAS_W + x as u32) as usize] != 0
                    || snap[(y as u32 * CANVAS_W + (x - 1) as u32) as usize] != 0
                    || snap[(y as u32 * CANVAS_W + (x + 1) as u32) as usize] != 0;
                if touches {
                    logical[idx] = alpha_over(halo_px, logical[idx]);
                }
            }
        }
    }

    // 3. Draw active pixel particles on top.
    particles.draw(&mut logical);

    // 4. Nearest-neighbor integer scale directly into the target DIB buffer.
    let s = scale.max(1) as usize;
    let out_w = CANVAS_W as usize * s;
    let out_h = CANVAS_H as usize * s;
    debug_assert_eq!(dst.len(), out_w * out_h);

    for sy in 0..CANVAS_H as usize {
        let row_start = sy * s * out_w;
        let src_row = &logical[sy * CANVAS_W as usize..(sy + 1) * CANVAS_W as usize];
        // Write first scaled scanline
        let first_line = &mut dst[row_start..row_start + out_w];
        for (sx, &px) in src_row.iter().enumerate() {
            let base = sx * s;
            for k in 0..s {
                first_line[base + k] = px;
            }
        }
        // Replicate that scanline s-1 times
        for dup in 1..s {
            let dst_start = row_start + dup * out_w;
            dst.copy_within(row_start..row_start + out_w, dst_start);
        }
    }
}
