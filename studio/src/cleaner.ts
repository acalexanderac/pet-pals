import { oklabDistSq, oklabToRgb, rgbToOklab, type OKLab, type RGB } from './color';
import type { BakedPet, PetManifest } from './types';

export interface CleanSheetOptions {
  cols: number;
  rows: number;
  cellW?: number; // default 48
  cellH?: number; // default 48
  /** Optional list of `[row, col]` cells to horizontally mirror (e.g. fixing a backwards AI frame). */
  flipCells?: Array<[number, number]>;
  /** Rows whose frames should snap bottom-most opaque pixel to foot baseline (default: sit=0, idle=1, sleep=2). */
  groundedRows?: number[];
  name?: string;
  personality?: 'velcro' | 'chill' | 'gremlin';
}

interface BBox {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

function isMagentaSpill(r: number, g: number, b: number): boolean {
  // Strong magenta bias (JPEG compression halo around #FF00FF edges)
  return r > g + 42 && b > g + 42 && r > 110 && b > 110;
}

/**
 * Flood-fill from the borders of a region to build a binary foreground mask (1 = pet, 0 = background).
 * Interior pink noses, tongues, and inner ears are completely protected by the dark outline!
 */
function buildForegroundMask(
  rgba: Uint8ClampedArray,
  w: number,
  h: number,
  keyRgb: RGB,
): Uint8Array {
  const keyLab = rgbToOklab(keyRgb);
  const visited = new Uint8Array(w * h);
  const bg = new Uint8Array(w * h);
  const queue = new Int32Array(w * h);
  let head = 0;
  let tail = 0;

  const isBgPixel = (idx: number): boolean => {
    const p = idx * 4;
    if (rgba[p + 3] < 128) return true;
    const r = rgba[p];
    const g = rgba[p + 1];
    const b = rgba[p + 2];
    if (isMagentaSpill(r, g, b)) return true;
    const lab = rgbToOklab({ r, g, b });
    return oklabDistSq(lab, keyLab) < 0.055;
  };

  const push = (x: number, y: number) => {
    const idx = y * w + x;
    if (visited[idx]) return;
    visited[idx] = 1;
    if (isBgPixel(idx)) {
      bg[idx] = 1;
      queue[tail++] = idx;
    }
  };

  for (let x = 0; x < w; x++) {
    push(x, 0);
    push(x, h - 1);
  }
  for (let y = 0; y < h; y++) {
    push(0, y);
    push(w - 1, y);
  }

  while (head < tail) {
    const cur = queue[head++];
    const x = cur % w;
    const y = (cur - x) / w;
    if (x > 0) push(x - 1, y);
    if (x + 1 < w) push(x + 1, y);
    if (y > 0) push(x, y - 1);
    if (y + 1 < h) push(x, y + 1);
  }

  // Also remove enclosed pure-magenta holes (e.g. gaps between legs or tail loops!)
  // Tighter threshold so pink tongues/noses inside the dark outline are NEVER touched!
  for (let i = 0; i < w * h; i++) {
    if (bg[i]) continue;
    const p = i * 4;
    const r = rgba[p];
    const g = rgba[p + 1];
    const b = rgba[p + 2];
    if (r > 195 && b > 195 && g < 80) {
      bg[i] = 1;
    }
  }

  // 1-pass fringe erosion: strip any pixel directly adjacent to background that still carries magenta JPEG spill
  const fg = new Uint8Array(w * h);
  for (let i = 0; i < w * h; i++) fg[i] = bg[i] ? 0 : 1;

  const toStrip: number[] = [];
  for (let y = 1; y < h - 1; y++) {
    for (let x = 1; x < w - 1; x++) {
      const idx = y * w + x;
      if (!fg[idx]) continue;
      const touchesBg =
        !fg[idx - 1] || !fg[idx + 1] || !fg[idx - w] || !fg[idx + w];
      if (!touchesBg) continue;
      const p = idx * 4;
      const r = rgba[p];
      const g = rgba[p + 1];
      const b = rgba[p + 2];
      // Strip magenta JPEG ringing on the outer contour (note: warm dark plum outline has low R & B, so safe!)
      if (r > g + 28 && b > g + 22 && r + b > 180) {
        toStrip.push(idx);
      }
    }
  }
  for (const idx of toStrip) fg[idx] = 0;

  return fg;
}

/**
 * Sample the dominant (modal) quantized color inside a logical pixel cell (inner 60% avoids edge blur!).
 * Returns `[r, g, b, 255]` or `[0, 0, 0, 0]` if fewer than 42% of sampled pixels are foreground.
 */
function sampleLogicalPixel(
  rgba: Uint8ClampedArray,
  fg: Uint8Array,
  imgW: number,
  imgH: number,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
): [number, number, number, number] {
  const cw = x1 - x0;
  const ch = y1 - y0;
  // Inner 60% of the logical cell skips anti-aliased / JPEG transition borders!
  const ix0 = Math.max(0, Math.floor(x0 + cw * 0.2));
  const ix1 = Math.min(imgW, Math.max(ix0 + 1, Math.ceil(x1 - cw * 0.2)));
  const iy0 = Math.max(0, Math.floor(y0 + ch * 0.2));
  const iy1 = Math.min(imgH, Math.max(iy0 + 1, Math.ceil(y1 - ch * 0.2)));

  let total = 0;
  let fgCount = 0;
  const buckets = new Map<number, { count: number; r: number; g: number; b: number }>();

  for (let y = iy0; y < iy1; y++) {
    for (let x = ix0; x < ix1; x++) {
      total++;
      const idx = y * imgW + x;
      if (!fg[idx]) continue;
      fgCount++;
      const p = idx * 4;
      const r = rgba[p];
      const g = rgba[p + 1];
      const b = rgba[p + 2];
      // Bucket at 5-bit RGB precision to find the crisp modal pixel color
      const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
      const cur = buckets.get(key);
      if (cur) {
        cur.count++;
        cur.r += r;
        cur.g += g;
        cur.b += b;
      } else {
        buckets.set(key, { count: 1, r, g, b });
      }
    }
  }

  if (total === 0 || fgCount / total < 0.44) {
    return [0, 0, 0, 0];
  }

  let best = { count: 0, r: 0, g: 0, b: 0 };
  for (const b of buckets.values()) {
    if (b.count > best.count) best = b;
  }
  return [
    Math.round(best.r / best.count),
    Math.round(best.g / best.count),
    Math.round(best.b / best.count),
    255,
  ];
}

/**
 * Remove isolated 1px orphan specks (4-neighbors all transparent).
 */
function removeOrphanPixels(cell: Uint8ClampedArray, w: number, h: number) {
  const snap = new Uint8ClampedArray(cell);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      if (snap[i + 3] === 0) continue;
      let neighbors = 0;
      if (x > 0 && snap[i - 4 + 3] > 0) neighbors++;
      if (x + 1 < w && snap[i + 4 + 3] > 0) neighbors++;
      if (y > 0 && snap[i - w * 4 + 3] > 0) neighbors++;
      if (y + 1 < h && snap[i + w * 4 + 3] > 0) neighbors++;
      if (neighbors === 0) {
        cell[i] = 0;
        cell[i + 1] = 0;
        cell[i + 2] = 0;
        cell[i + 3] = 0;
      }
    }
  }
}

/**
 * Find `expected` contiguous foreground spans along an axis projection (automatic gutter detection!).
 * Handles uneven AI sprite-sheet row/column spacing so paws NEVER get sliced into the next row.
 */
function findProjectionBands(
  counts: Int32Array,
  expected: number,
  minPixels: number,
): Array<[number, number]> {
  const len = counts.length;
  const raw: Array<[number, number]> = [];
  let inRun = false;
  let start = 0;
  for (let i = 0; i < len; i++) {
    if (counts[i] >= minPixels) {
      if (!inRun) {
        inRun = true;
        start = i;
      }
    } else if (inRun) {
      inRun = false;
      raw.push([start, i - 1]);
    }
  }
  if (inRun) raw.push([start, len - 1]);

  // Drop tiny noise specks (< 12px wide)
  let bands = raw.filter(([a, b]) => b - a >= 12);

  // If fragmented (e.g. a detached tail tip), merge the closest adjacent bands until <= expected
  while (bands.length > expected) {
    let bestIdx = 0;
    let bestGap = Infinity;
    for (let i = 0; i < bands.length - 1; i++) {
      const gap = bands[i + 1][0] - bands[i][1];
      if (gap < bestGap) {
        bestGap = gap;
        bestIdx = i;
      }
    }
    bands.splice(bestIdx, 2, [bands[bestIdx][0], bands[bestIdx + 1][1]]);
  }

  // Fallback to uniform slicing only if projection found fewer than expected bands
  if (bands.length !== expected) {
    const step = len / expected;
    return Array.from({ length: expected }, (_, i) => [
      Math.floor(i * step),
      Math.floor((i + 1) * step) - 1,
    ]);
  }
  return bands;
}

/**
 * Deterministic global OKLab palette quantizer (zero dithering) to strip JPEG color noise
 * and restore a crisp 16-20 color true indie pixel-art palette!
 */
function quantizeAtlasColors(rgba: Uint8ClampedArray, maxColors: number): number {
  // Collect unique opaque pixel samples (subsampled stride if huge)
  const labs: OKLab[] = [];
  for (let i = 0; i < rgba.length; i += 4) {
    if (rgba[i + 3] === 0) continue;
    labs.push(rgbToOklab({ r: rgba[i], g: rgba[i + 1], b: rgba[i + 2] }));
  }
  if (labs.length === 0) return 0;

  // Deterministic furthest-point seeding in OKLab (preserves dark outlines, bright catchlights, pink tongues!)
  const k = Math.min(maxColors, labs.length);
  const centers: OKLab[] = [labs[0]];
  const minDists = new Float64Array(labs.length).fill(Infinity);
  for (let c = 1; c < k; c++) {
    const last = centers[c - 1];
    let bestIdx = 0;
    let bestDist = -1;
    for (let i = 0; i < labs.length; i++) {
      const d = oklabDistSq(labs[i], last);
      if (d < minDists[i]) minDists[i] = d;
      if (minDists[i] > bestDist) {
        bestDist = minDists[i];
        bestIdx = i;
      }
    }
    if (bestDist <= 0.0001) break;
    centers.push({ ...labs[bestIdx] });
  }

  // 8 iterations of k-means refinement
  const actualK = centers.length;
  const assign = new Uint8Array(labs.length);
  for (let iter = 0; iter < 8; iter++) {
    for (let i = 0; i < labs.length; i++) {
      let best = 0;
      let bestD = Infinity;
      for (let c = 0; c < actualK; c++) {
        const d = oklabDistSq(labs[i], centers[c]);
        if (d < bestD) {
          bestD = d;
          best = c;
        }
      }
      assign[i] = best;
    }
    const sumL = new Float64Array(actualK);
    const sumA = new Float64Array(actualK);
    const sumB = new Float64Array(actualK);
    const cnt = new Int32Array(actualK);
    for (let i = 0; i < labs.length; i++) {
      const c = assign[i];
      sumL[c] += labs[i].L;
      sumA[c] += labs[i].a;
      sumB[c] += labs[i].b;
      cnt[c]++;
    }
    for (let c = 0; c < actualK; c++) {
      if (cnt[c] > 0) {
        centers[c] = { L: sumL[c] / cnt[c], a: sumA[c] / cnt[c], b: sumB[c] / cnt[c] };
      }
    }
  }

  const paletteRgb = centers.map(oklabToRgb);
  let sampleIdx = 0;
  for (let i = 0; i < rgba.length; i += 4) {
    if (rgba[i + 3] === 0) continue;
    const rgb = paletteRgb[assign[sampleIdx++]];
    rgba[i] = rgb.r;
    rgba[i + 1] = rgb.g;
    rgba[i + 2] = rgb.b;
  }
  return actualK;
}

/**
 * Deterministic AI / Raw Sprite-Sheet Cleaner:
 * - Border flood-fill chroma key + JPEG magenta despill (keeps pink noses/tongues intact!)
 * - Automatic alpha-projection gutter slicing (zero clipped paws even with uneven AI spacing!)
 * - Global uniform scale across all frames (zero size-popping!)
 * - Inner-cell modal resampling to crisp `48x48` logical pixels with strictly binary alpha
 * - Bottom-third horizontal centroid & foot-baseline alignment (zero animation jitter!)
 * - 18-color OKLab global palette quantization (eliminates JPEG noise -> crisp indie pixel art!)
 */
export function cleanSpriteSheet(
  srcRgba: Uint8ClampedArray,
  srcW: number,
  srcH: number,
  opts: CleanSheetOptions,
): BakedPet {
  const cols = opts.cols;
  const rows = opts.rows;
  const cellW = opts.cellW ?? 48;
  const cellH = opts.cellH ?? 48;
  const groundedRows = new Set(opts.groundedRows ?? [0, 1, 2]);
  const flipSet = new Set((opts.flipCells ?? []).map(([r, c]) => `${r},${c}`));

  // Estimate key color from top-left corner pixel
  const keyRgb: RGB = { r: srcRgba[0], g: srcRgba[1], b: srcRgba[2] };
  const fg = buildForegroundMask(srcRgba, srcW, srcH, keyRgb);

  // 1. Detect exact horizontal row bands via foreground projection (avoids slicing tall sprites!)
  const rowProj = new Int32Array(srcH);
  for (let y = 0; y < srcH; y++) {
    let cnt = 0;
    const rowOff = y * srcW;
    for (let x = 0; x < srcW; x++) {
      if (fg[rowOff + x]) cnt++;
    }
    rowProj[y] = cnt;
  }
  const rowBands = findProjectionBands(rowProj, rows, 4);

  // 2. Within each row band, detect the exact `cols` sprite column bands & tight bounding boxes!
  const cellRects: Array<BBox> = [];
  const boxes: Array<BBox | null> = [];
  let maxSpriteW = 1;
  let maxSpriteH = 1;

  for (let r = 0; r < rows; r++) {
    const [ry0, ry1] = rowBands[r];
    const colProj = new Int32Array(srcW);
    for (let y = ry0; y <= ry1; y++) {
      const rowOff = y * srcW;
      for (let x = 0; x < srcW; x++) {
        if (fg[rowOff + x]) colProj[x]++;
      }
    }
    const colBands = findProjectionBands(colProj, cols, 3);

    for (let c = 0; c < cols; c++) {
      const [cx0, cx1] = colBands[c];
      cellRects.push({ minX: cx0, minY: ry0, maxX: cx1, maxY: ry1 });

      let minX = cx1;
      let minY = ry1;
      let maxX = cx0 - 1;
      let maxY = ry0 - 1;
      for (let y = ry0; y <= ry1; y++) {
        for (let x = cx0; x <= cx1; x++) {
          if (fg[y * srcW + x]) {
            if (x < minX) minX = x;
            if (x > maxX) maxX = x;
            if (y < minY) minY = y;
            if (y > maxY) maxY = y;
          }
        }
      }

      if (maxX >= minX && maxY >= minY) {
        const box: BBox = { minX, minY, maxX, maxY };
        boxes.push(box);
        const bw = maxX - minX + 1;
        const bh = maxY - minY + 1;
        if (bw > maxSpriteW) maxSpriteW = bw;
        if (bh > maxSpriteH) maxSpriteH = bh;
      } else {
        boxes.push(null);
      }
    }
  }

  // 3. Compute ONE global logical pixel pitch so every single frame shares identical scale!
  const targetMaxW = cellW - 4; // 44 logical px max width inside 48x48
  const targetMaxH = cellH - 4; // 44 logical px max height inside 48x48
  const pitch = Math.max(maxSpriteW / targetMaxW, maxSpriteH / targetMaxH);

  // Compute each row's ground baseline inside its own detected row band so airborne frames keep jump height!
  const rowBottoms: number[] = [];
  for (let r = 0; r < rows; r++) {
    const [ry0, ry1] = rowBands[r];
    const ys: number[] = [];
    for (let c = 0; c < cols; c++) {
      const b = boxes[r * cols + c];
      if (b) ys.push(b.maxY - ry0);
    }
    ys.sort((a, b) => a - b);
    rowBottoms.push(ys[Math.floor(ys.length * 0.75)] ?? ry1 - ry0);
  }

  // 4. Resample every cell onto crisp `cellW x cellH` atlas with foot-baseline alignment!
  const atlasW = cols * cellW;
  const atlasH = rows * cellH;
  const atlasRgba = new Uint8ClampedArray(atlasW * atlasH * 4);
  const footRowY = cellH - 2; // bottom-most pixel aligns at y = 46 (matches foot: [24, 45], sink: 1!)
  let nonEmptyFrames = 0;

  for (let r = 0; r < rows; r++) {
    const [ry0] = rowBands[r];
    for (let c = 0; c < cols; c++) {
      const box = boxes[r * cols + c];
      const cellRect = cellRects[r * cols + c];
      if (!box) continue;

      // Bottom-third horizontal centroid (stable even when tails wag!)
      const bHeight = box.maxY - box.minY + 1;
      const lowerStart = box.minY + Math.floor(bHeight * 0.65);
      let sumX = 0;
      let cntX = 0;
      for (let y = lowerStart; y <= box.maxY; y++) {
        for (let x = box.minX; x <= box.maxX; x++) {
          if (fg[y * srcW + x]) {
            sumX += x;
            cntX++;
          }
        }
      }
      const anchorSrcX = cntX > 0 ? sumX / cntX : (box.minX + box.maxX) / 2;
      const anchorSrcY = groundedRows.has(r)
        ? box.maxY + 1
        : ry0 + rowBottoms[r] + 1;

      const cellBuf = new Uint8ClampedArray(cellW * cellH * 4);
      const doFlip = flipSet.has(`${r},${c}`);

      for (let dy = 0; dy < cellH; dy++) {
        const sy0 = anchorSrcY - (footRowY - dy) * pitch;
        const sy1 = sy0 + pitch;
        for (let dx = 0; dx < cellW; dx++) {
          const logicalDx = doFlip ? cellW - 1 - dx : dx;
          const sx0 = anchorSrcX + (logicalDx - cellW / 2) * pitch;
          const sx1 = sx0 + pitch;

          // Keep sampling strictly inside this sprite's detected gutter rect
          const cellMinX = cellRect.minX;
          const cellMaxX = cellRect.maxX + 1;
          const cellMinY = cellRect.minY;
          const cellMaxY = cellRect.maxY + 1;
          if (sx1 <= cellMinX || sx0 >= cellMaxX || sy1 <= cellMinY || sy0 >= cellMaxY) {
            continue;
          }

          const [pr, pg, pb, pa] = sampleLogicalPixel(
            srcRgba,
            fg,
            srcW,
            srcH,
            Math.max(cellMinX, sx0),
            Math.max(cellMinY, sy0),
            Math.min(cellMaxX, sx1),
            Math.min(cellMaxY, sy1),
          );
          if (pa > 0) {
            const di = (dy * cellW + dx) * 4;
            cellBuf[di] = pr;
            cellBuf[di + 1] = pg;
            cellBuf[di + 2] = pb;
            cellBuf[di + 3] = 255;
          }
        }
      }

      removeOrphanPixels(cellBuf, cellW, cellH);

      let filled = 0;
      const ox = c * cellW;
      const oy = r * cellH;
      for (let y = 0; y < cellH; y++) {
        for (let x = 0; x < cellW; x++) {
          const si = (y * cellW + x) * 4;
          if (cellBuf[si + 3] === 0) continue;
          const di = ((oy + y) * atlasW + (ox + x)) * 4;
          atlasRgba[di] = cellBuf[si];
          atlasRgba[di + 1] = cellBuf[si + 1];
          atlasRgba[di + 2] = cellBuf[si + 2];
          atlasRgba[di + 3] = 255;
          filled++;
        }
      }
      if (filled > 0) nonEmptyFrames++;
    }
  }

  // 5. Quantize globally to a crisp 18-color true pixel-art palette (eliminates JPEG noise!)
  const uniqueColors = quantizeAtlasColors(atlasRgba, 18);

  const rowFrames = (r: number) => Array.from({ length: cols }, (_, i) => r * cols + i);
  const manifest: PetManifest = {
    format: 'petpal',
    version: 1,
    id: `cleaned-${Date.now().toString(36)}`,
    name: opts.name?.trim() || 'Buddy',
    author: 'Pet Pals Studio',
    sprite: {
      atlas: 'atlas.png',
      cell: [cellW, cellH],
      columns: cols,
      facing: 'right',
    },
    anchor: {
      foot: [Math.floor(cellW / 2), footRowY - 1],
      sink: 1,
    },
    hitboxes: [
      { name: 'head', rect: [8, 6, cellW - 16, Math.floor(cellH * 0.45)] },
      { name: 'body', rect: [6, Math.floor(cellH * 0.45), cellW - 12, Math.floor(cellH * 0.5)] },
    ],
    actions: {
      sit: { frames: rowFrames(0), ms: [820, 620, 180, 760], loop: 'loop', weight: 5 },
      idle: { frames: rowFrames(1), ms: [360, 340, 170, 360], loop: 'loop', weight: 4 },
      sleep: { frames: rowFrames(2), ms: 640, loop: 'pingpong', weight: 2, particles: ['zzz'] },
      play: { frames: rowFrames(3), ms: [200, 150, 150, 190], loop: 'loop', weight: 2, particles: ['heart'] },
      zoomin: {
        frames: rowFrames(4),
        ms: 85,
        loop: 'loop',
        weight: 1,
        motion: { speed: 88, mirror: true },
        particles: ['dust'],
      },
    },
    personality: {
      preset: opts.personality ?? 'velcro',
      afk_sleep_secs: 180,
      zoomie_chance: 0.25,
    },
  };

  return {
    width: atlasW,
    height: atlasH,
    rgba: atlasRgba,
    manifest,
    lint: {
      ok: nonEmptyFrames === cols * rows,
      warnings: nonEmptyFrames === cols * rows ? [] : [`Found ${nonEmptyFrames}/${cols * rows} frames`],
      nonEmptyFrames,
      uniqueColors,
    },
  };
}
