import { buildCoatRamp, type CoatRamp, type RGB } from './color';
import {
  getStardewTokens,
  STARDEW_ATLAS_H,
  STARDEW_ATLAS_W,
  STARDEW_CELL_H,
  STARDEW_CELL_W,
  STARDEW_COLS,
  STARDEW_ROWS,
} from './rigs/stardewData';
import type { AccessoryId, BakedPet, BakeLintReport, PatternId, PetManifest, PetRecipe } from './types';

export const CELL_W = STARDEW_CELL_W;
export const CELL_H = STARDEW_CELL_H;
export const COLS = STARDEW_COLS;
export const ROWS = STARDEW_ROWS;
export const ATLAS_W = STARDEW_ATLAS_W; // 192
export const ATLAS_H = STARDEW_ATLAS_H; // 240

type Role = 'primary' | 'secondary' | 'marking';

function chooseRoleForStardewPixel(
  pattern: PatternId,
  token: number,
  lx: number,
  ly: number,
  species: PetRecipe['species'],
): Role {
  const isNativeSecondary = token >= 8 && token <= 10;

  if (pattern === 'solid') {
    return 'primary';
  }

  if (pattern === 'muzzle_paws') {
    if (isNativeSecondary) return 'secondary';
    // On Cat (which has uniform cream base tokens 4..7), gently tint paws & lower muzzle!
    if (species === 'cat' && (ly >= 41 || (ly >= 22 && ly <= 29 && lx >= 18 && lx <= 30))) {
      return 'secondary';
    }
    return 'primary';
  }

  if (pattern === 'tuxedo') {
    if (isNativeSecondary) return 'secondary';
    // Classic tuxedo: clean white socks + soft lower belly + front bib!
    if (ly >= 41) return 'secondary';
    // Rounded bib/belly curve (organic ellipse instead of a boxy rectangle!)
    const dxBib = (lx - 24) / 6.5;
    const dyBib = (ly - 35) / 7.5;
    if (dxBib * dxBib + dyBib * dyBib <= 1.0) return 'secondary';
    // Soft chin/muzzle highlight
    const dxChin = (lx - 24) / 5.0;
    const dyChin = (ly - 25) / 3.2;
    if (dxChin * dxChin + dyChin * dyChin <= 1.0) return 'secondary';
    return 'primary';
  }

  if (pattern === 'socks') {
    if (ly >= 39) return 'secondary';
    return 'primary';
  }

  if (pattern === 'blaze') {
    if (isNativeSecondary) return 'secondary';
    const dxB = (lx - 24) / 3.0;
    const dyB = (ly - 17) / 9.5;
    if (dxB * dxB + dyB * dyB <= 1.0) return 'secondary';
    if (ly < 22 && (lx < 17 || lx > 30)) return 'marking';
    return 'primary';
  }

  if (pattern === 'saddle') {
    if (isNativeSecondary) return 'secondary';
    const dxS = (lx - 23) / 11.5;
    const dyS = (ly - 25) / 8.0;
    if (dxS * dxS + dyS * dyS <= 1.0) return 'marking';
    if (ly < 18 && (lx < 18 || lx > 29)) return 'marking';
    return 'primary';
  }

  if (pattern === 'calico') {
    // Keep paws & lower chest clean white primary base; paint ORGANIC curved patches of
    // BOTH secondary (e.g. ginger!) AND marking (e.g. charcoal/black!) — zero boxy edges!
    if (ly >= 41) return 'primary';

    const inOval = (cx: number, cy: number, rx: number, ry: number) => {
      const dx = (lx - cx) / rx;
      const dy = (ly - cy) / ry;
      return dx * dx + dy * dy <= 1.0;
    };

    // Bold organic dark patches (right ear/crown + upper back/haunch)
    if (
      inOval(31, 14, 7.5, 7.0) ||
      inOval(29, 30, 7.2, 6.2) ||
      inOval(10, 34, 4.5, 4.2)
    ) {
      return 'marking';
    }
    // Bold organic ginger patches (left ear/crown + left shoulder/flank + tail)
    if (
      inOval(16, 14, 7.5, 7.2) ||
      inOval(15, 29, 7.0, 6.0) ||
      inOval(38, 32, 6.2, 5.8)
    ) {
      return 'secondary';
    }
    return 'primary';
  }

  if (pattern === 'spotted') {
    if (isNativeSecondary) return 'secondary';
    const spots: Array<[number, number, number]> = [
      [15, 16, 4.2],
      [32, 17, 4.0],
      [14, 30, 4.4],
      [28, 28, 4.8],
      [36, 34, 3.8],
      [21, 37, 3.5],
    ];
    for (const [sx, sy, sr] of spots) {
      if ((lx - sx) * (lx - sx) + (ly - sy) * (ly - sy) <= sr * sr) {
        return 'marking';
      }
    }
    return 'primary';
  }

  if (pattern === 'tabby') {
    if (isNativeSecondary) return 'secondary';
    if (ly < 20 && lx % 4 === 0) return 'marking';
    if (ly >= 20 && ly < 40 && (lx + Math.floor(ly / 2)) % 5 <= 1) return 'marking';
    return 'primary';
  }

  return 'primary';
}

function colorForToken(
  token: number,
  ramp: CoatRamp,
  isSecondaryToken: boolean,
  isTopRim: boolean,
): RGB {
  if (isSecondaryToken) {
    if (token === 8) return ramp.shadow;
    if (token === 9) return ramp.base;
    return isTopRim && ramp.isDark ? ramp.rim : ramp.light;
  }
  switch (token) {
    case 4:
      return ramp.deep;
    case 5:
      return ramp.shadow;
    case 6:
      return isTopRim && ramp.isDark ? ramp.rim : ramp.base;
    case 7:
    default:
      return isTopRim && ramp.isDark ? ramp.rim : ramp.light;
  }
}

interface NeckAnchor {
  x: number;
  y: number;
  halfW: number;
  front?: boolean;
}

// Hand-verified per-species, per-(row, col) neck crease anchors on the 48x48 Stardew rigs.
// `null` intentionally hides neckwear on tucked Sleep (row 2) and low Play Bow frames.
const NECK_ANCHORS: Record<PetRecipe['species'], (NeckAnchor | null)[][]> = {
  fluffy_dog: [
    // Row 0: Sit (front)
    [
      { x: 22, y: 27, halfW: 5, front: true },
      { x: 22, y: 27, halfW: 5, front: true },
      { x: 22, y: 27, halfW: 5, front: true },
      { x: 23, y: 27, halfW: 5, front: true },
    ],
    // Row 1: Idle (side, facing right)
    [
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
    ],
    // Row 2: Sleep (curled)
    [null, null, null, null],
    // Row 3: Play (cols 0-1 Play Bow, cols 2-3 happy hop)
    [null, null, { x: 32, y: 31, halfW: 4 }, { x: 32, y: 31, halfW: 4 }],
    // Row 4: Gallop/Run
    [
      { x: 33, y: 33, halfW: 4 },
      { x: 32, y: 34, halfW: 3 },
      { x: 33, y: 34, halfW: 3 },
      { x: 32, y: 34, halfW: 3 },
    ],
  ],
  sleek_dog: [
    // Row 0: Sit (front)
    [
      { x: 22, y: 26, halfW: 5, front: true },
      { x: 22, y: 26, halfW: 5, front: true },
      { x: 22, y: 26, halfW: 5, front: true },
      { x: 22, y: 27, halfW: 4, front: true },
    ],
    // Row 1: Idle (side, facing right)
    [
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
      { x: 33, y: 30, halfW: 4 },
    ],
    // Row 2: Sleep (curled)
    [null, null, null, null],
    // Row 3: Play (cols 0-1 Play Bow, cols 2-3 happy hop)
    [null, null, { x: 32, y: 30, halfW: 4 }, { x: 32, y: 31, halfW: 4 }],
    // Row 4: Gallop/Run
    [
      { x: 33, y: 32, halfW: 3 },
      { x: 33, y: 31, halfW: 3 },
      { x: 31, y: 32, halfW: 3 },
      { x: 33, y: 33, halfW: 3 },
    ],
  ],
  cat: [
    // Row 0: Sit (front)
    [
      { x: 22, y: 30, halfW: 4, front: true },
      { x: 22, y: 30, halfW: 4, front: true },
      { x: 22, y: 30, halfW: 4, front: true },
      { x: 23, y: 29, halfW: 4, front: true },
    ],
    // Row 1: Idle (side, facing right)
    [
      { x: 31, y: 31, halfW: 4 },
      { x: 31, y: 31, halfW: 4 },
      { x: 31, y: 31, halfW: 4 },
      { x: 31, y: 31, halfW: 4 },
    ],
    // Row 2: Sleep (curled)
    [null, null, null, null],
    // Row 3: Play (col 0 Play Bow crouch, cols 1-3 hop/wave)
    [
      null,
      { x: 32, y: 29, halfW: 3 },
      { x: 29, y: 29, halfW: 3 },
      { x: 29, y: 28, halfW: 3 },
    ],
    // Row 4: Gallop/Run
    [
      { x: 31, y: 34, halfW: 3 },
      { x: 33, y: 33, halfW: 3 },
      { x: 31, y: 35, halfW: 3 },
      { x: 33, y: 34, halfW: 3 },
    ],
  ],
};

/**
 * Stamp cute pixel accessories (`sprout`, `bow`, `collar`, `bandana`) onto each 48x48 frame
 * using head-crown detection for headwear and verified per-frame neck anchors for neckwear.
 */
function stampCellAccessory(
  rgba: Uint8ClampedArray,
  atlasW: number,
  ox: number,
  oy: number,
  row: number,
  col: number,
  species: PetRecipe['species'],
  tokens: Uint8Array,
  acc: AccessoryId,
  collarRamp: CoatRamp,
) {
  if (acc === 'none') return;

  const put = (x: number, y: number, rgb: RGB) => {
    if (x < 0 || y < 0 || x >= CELL_W || y >= CELL_H) return;
    const di = ((oy + y) * atlasW + (ox + x)) * 4;
    rgba[di] = rgb.r;
    rgba[di + 1] = rgb.g;
    rgba[di + 2] = rgb.b;
    rgba[di + 3] = 255;
  };

  const isCoat = (x: number, y: number): boolean => {
    if (x < 0 || y < 0 || x >= CELL_W || y >= CELL_H) return false;
    return tokens[(oy + y) * atlasW + (ox + x)] >= 4;
  };

  if (acc === 'collar' || acc === 'bandana') {
    const anchor = NECK_ANCHORS[species]?.[row]?.[col];
    if (!anchor) return;
    const { x: neckX, y: ny, halfW, front } = anchor;

    let placed = 0;
    for (let dx = -halfW; dx <= halfW; dx++) {
      const x = neckX + dx;
      // Slight natural 1px curve at back of neck on side profile so it wraps rather than floats flat.
      const yOff = !front && dx <= -halfW + 1 ? -1 : 0;
      const py = ny + yOff;
      if (!isCoat(x, py)) continue;
      put(x, py, collarRamp.light);
      if (isCoat(x, py + 1)) put(x, py + 1, collarRamp.base);
      placed++;
    }

    if (placed < 2) return;

    if (acc === 'collar') {
      // Hang the tiny gold bell centered on front view, or under the front throat on side profile.
      const bellX = front ? neckX : neckX + Math.max(1, halfW - 2);
      const bellY = ny + 2;
      if (isCoat(bellX, bellY) || isCoat(bellX, bellY - 1)) {
        put(bellX, bellY, { r: 248, g: 212, b: 96 });
        if (isCoat(bellX + 1, bellY)) put(bellX + 1, bellY, { r: 216, g: 164, b: 54 });
      }
    } else {
      // Triangular kerchief drop neatly tucked under the collar line.
      const tipX = front ? neckX : neckX + Math.max(1, halfW - 2);
      for (let dx = -2; dx <= 2; dx++) {
        if (isCoat(tipX + dx, ny + 2)) {
          put(tipX + dx, ny + 2, Math.abs(dx) === 2 ? collarRamp.shadow : collarRamp.base);
        }
      }
      for (let dx = -1; dx <= 1; dx++) {
        if (isCoat(tipX + dx, ny + 3)) {
          put(tipX + dx, ny + 3, dx === 0 ? collarRamp.base : collarRamp.shadow);
        }
      }
      if (isCoat(tipX, ny + 4)) {
        put(tipX, ny + 4, collarRamp.shadow);
      }
    }
    return;
  }

  // Headwear (`sprout`, `bow`): restrict scan to the head region so high curled tails (e.g. Play Bow)
  // are never mistaken for the head!
  const isFront = row === 0 || row === 2;
  const searchMinX = isFront ? 14 : 23;
  const searchMaxX = isFront ? 34 : 44;

  let headTopY = CELL_H;
  for (let y = 0; y < CELL_H; y++) {
    for (let x = searchMinX; x <= searchMaxX; x++) {
      if (tokens[(oy + y) * atlasW + (ox + x)] !== 0) {
        headTopY = y;
        break;
      }
    }
    if (headTopY < CELL_H) break;
  }
  if (headTopY >= CELL_H) return;

  let sumTopX = 0;
  let cntTop = 0;
  for (let y = headTopY; y <= Math.min(CELL_H - 1, headTopY + 5); y++) {
    for (let x = searchMinX; x <= searchMaxX; x++) {
      if (tokens[(oy + y) * atlasW + (ox + x)] !== 0) {
        sumTopX += x;
        cntTop++;
      }
    }
  }
  const headCx = cntTop > 0 ? Math.round(sumTopX / cntTop) : isFront ? 24 : 32;

  const ol = collarRamp.outline;
  if (acc === 'sprout') {
    const sy = Math.max(4, headTopY);
    // Tiny crisp outlined leaf sprout on crown!
    const art = [
      '..oo..oo.',
      '.oLHoHHL.',
      '.oSLoSSL.',
      '..ooSoo..',
      '...oSo...',
    ];
    for (let r = 0; r < art.length; r++) {
      for (let c = 0; c < art[r].length; c++) {
        const ch = art[r][c];
        if (ch === '.') continue;
        const rgb =
          ch === 'o'
            ? { r: 22, g: 38, b: 24 }
            : ch === 'S'
              ? { r: 62, g: 138, b: 60 }
              : ch === 'L'
                ? { r: 108, g: 204, b: 86 }
                : { r: 162, g: 236, b: 124 };
        put(headCx - 4 + c, sy - 4 + r, rgb);
      }
    }
  } else if (acc === 'bow') {
    const by = Math.max(2, headTopY);
    const art = [
      '.oo...oo.',
      'oLLoooLLo',
      'oLHSSSHLo',
      '.ooSSSoo.',
      '...ooo...',
    ];
    for (let r = 0; r < art.length; r++) {
      for (let c = 0; c < art[r].length; c++) {
        const ch = art[r][c];
        if (ch === '.') continue;
        const rgb =
          ch === 'o'
            ? ol
            : ch === 'S'
              ? collarRamp.shadow
              : ch === 'H'
                ? collarRamp.highlight
                : collarRamp.base;
        put(headCx - 4 + c, by - 2 + r, rgb);
      }
    }
  }
}

/**
 * Pure-function Stardew-Tier Pet Baker:
 * Maps 100% offline semantic-indexed `48x48` (4x5 = 20 frames) artist-grade sheets onto
 * OKLCH dark-theme-proof coat ramps + patterns + accessories in <1 ms!
 */
export function bakePet(recipe: PetRecipe): BakedPet {
  const tokens = getStardewTokens(recipe.species);
  const primary = buildCoatRamp(recipe.primaryHex);
  const secondary = buildCoatRamp(recipe.secondaryHex);
  const marking = buildCoatRamp(recipe.markingHex);
  const collar = buildCoatRamp(recipe.collarHex);

  const ramps: Record<Role, CoatRamp> = { primary, secondary, marking };
  const rgba = new Uint8ClampedArray(ATLAS_W * ATLAS_H * 4);
  const colorSet = new Set<number>();

  for (let row = 0; row < ROWS; row++) {
    for (let col = 0; col < COLS; col++) {
      const ox = col * CELL_W;
      const oy = row * CELL_H;
      for (let ly = 0; ly < CELL_H; ly++) {
        for (let lx = 0; lx < CELL_W; lx++) {
          const idx = (oy + ly) * ATLAS_W + (ox + lx);
          const tok = tokens[idx];
          if (tok === 0) continue;

          let rgb: RGB;
          if (tok === 1) {
            // Crisp warm/cool outline & dark eyes
            rgb = primary.outline;
          } else if (tok === 2) {
            // Bright specular eye catchlight
            rgb = { r: 246, g: 247, b: 252 };
          } else if (tok === 3) {
            // Cute rosy pink tongue / cat inner ear / nose
            rgb = { r: 238, g: 132, b: 154 };
          } else {
            const role = chooseRoleForStardewPixel(recipe.pattern, tok, lx, ly, recipe.species);
            const ramp = ramps[role];
            // Check if this coat pixel sits right under the top outer outline -> cool rim highlight on dark coats!
            const above1 = ly > 0 ? tokens[(oy + ly - 1) * ATLAS_W + (ox + lx)] : 0;
            const above2 = ly > 1 ? tokens[(oy + ly - 2) * ATLAS_W + (ox + lx)] : 0;
            const isTopRim = above1 === 0 || (above1 === 1 && above2 === 0);
            rgb = colorForToken(tok, ramp, tok >= 8, isTopRim);
          }

          const di = idx * 4;
          rgba[di] = rgb.r;
          rgba[di + 1] = rgb.g;
          rgba[di + 2] = rgb.b;
          rgba[di + 3] = 255;
          colorSet.add((rgb.r << 16) | (rgb.g << 8) | rgb.b);
        }
      }

      stampCellAccessory(rgba, ATLAS_W, ox, oy, row, col, recipe.species, tokens, recipe.accessory, collar);
    }
  }

  let nonEmptyFrames = 0;
  const warnings: string[] = [];
  for (let row = 0; row < ROWS; row++) {
    for (let col = 0; col < COLS; col++) {
      let hasPx = false;
      for (let y = 0; y < CELL_H && !hasPx; y++) {
        for (let x = 0; x < CELL_W; x++) {
          if (rgba[((row * CELL_H + y) * ATLAS_W + (col * CELL_W + x)) * 4 + 3] > 0) {
            hasPx = true;
            break;
          }
        }
      }
      if (hasPx) nonEmptyFrames++;
      else warnings.push(`Frame (${col},${row}) is empty`);
    }
  }

  const lint: BakeLintReport = {
    ok: warnings.length === 0 && nonEmptyFrames === COLS * ROWS,
    warnings,
    nonEmptyFrames,
    uniqueColors: colorSet.size,
  };

  const rowFrames = (r: number) => [r * COLS, r * COLS + 1, r * COLS + 2, r * COLS + 3];
  const manifest: PetManifest = {
    format: 'petpal',
    version: 1,
    id: `studio-${recipe.species}-${Date.now().toString(36)}`,
    name: recipe.name.trim() || 'Mochi',
    author: 'Pet Pals Studio',
    sprite: {
      atlas: 'atlas.png',
      cell: [CELL_W, CELL_H],
      columns: COLS,
      facing: 'right',
    },
    anchor: {
      foot: [24, 45],
      sink: 1,
    },
    hitboxes: [
      { name: 'head', rect: [8, 6, 32, 20] },
      { name: 'body', rect: [6, 22, 36, 24] },
    ],
    actions: {
      sit: { frames: rowFrames(0), ms: [820, 620, 180, 760], loop: 'loop', weight: 5 },
      idle: { frames: rowFrames(1), ms: [360, 340, 170, 360], loop: 'loop', weight: 4 },
      sleep: { frames: rowFrames(2), ms: 640, loop: 'pingpong', weight: 2, particles: ['zzz'] },
      play: {
        frames: rowFrames(3),
        ms: [200, 150, 150, 190],
        loop: 'loop',
        weight: 2,
        particles: ['heart'],
      },
      zoomin: {
        frames: rowFrames(4),
        ms: [95, 115, 95, 105],
        loop: 'loop',
        weight: 1,
        motion: { speed: 74, mirror: true },
        particles: ['dust'],
      },
    },
    personality: {
      preset: recipe.personality,
      afk_sleep_secs: recipe.afkSleepSecs,
      zoomie_chance:
        recipe.personality === 'gremlin' ? 0.35 : recipe.personality === 'chill' ? 0.08 : 0.25,
    },
    extensions: {
      'x-studio': {
        recipe: { ...recipe },
      },
    },
  };

  return { width: ATLAS_W, height: ATLAS_H, rgba, manifest, lint };
}
