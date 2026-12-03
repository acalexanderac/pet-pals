import { buildCoatRamp, hexToRgb, readableEyeColors, type CoatRamp, type RGB } from './color';
import {
  ATLAS_H,
  ATLAS_W,
  CELL_H,
  CELL_W,
  COLS,
  isCoatZone,
  SemanticCell,
  Shade,
  Zone,
} from './rigs/canvas';
import { drawCatIdle, drawCatPlay, drawCatSit, drawCatSleep, drawCatZoomin } from './rigs/cat';
import { drawDogIdle, drawDogPlay, drawDogSit, drawDogSleep, drawDogZoomin } from './rigs/dog';
import type { BakedPet, BakeLintReport, PatternId, PetManifest, PetRecipe } from './types';

export { ATLAS_H, ATLAS_W, CELL_H, CELL_W, COLS } from './rigs/canvas';

type Role = 'primary' | 'secondary' | 'marking';

function roleForPixel(pattern: PatternId, z: Zone, x: number, y: number): Role {
  if (pattern === 'calico') {
    if (
      z === Zone.Muzzle ||
      z === Zone.Chest ||
      z === Zone.Belly ||
      z === Zone.Paw ||
      z === Zone.Blaze
    ) {
      return 'primary';
    }
    if (z === Zone.Ear) {
      return x < 24 ? 'secondary' : 'marking';
    }
    if (z === Zone.Tail) return 'marking';
    if (z === Zone.TailTip) return 'secondary';
    if (z === Zone.Crown || z === Zone.Face) {
      if (x < 21 && y < 34) return 'secondary';
      if (x > 26 && y < 34) return 'marking';
      return 'primary';
    }
    if (z === Zone.Back || z === Zone.Flank) {
      const inOrangePatch =
        (x >= 13 && x <= 21 && y >= 28 && y <= 38) ||
        (x >= 29 && x <= 37 && y >= 33 && y <= 41);
      const inDarkPatch =
        (x >= 21 && x <= 29 && y >= 29 && y <= 39) ||
        (x >= 11 && x <= 16 && y >= 36 && y <= 42);
      if (inDarkPatch) return 'marking';
      if (inOrangePatch) return 'secondary';
      return 'primary';
    }
    return 'primary';
  }

  if (
    pattern === 'spotted' &&
    (z === Zone.Back || z === Zone.Flank || z === Zone.Ear || z === Zone.Crown || z === Zone.Tail)
  ) {
    const spots: Array<[number, number, number]> = [
      [16, 33, 3.3],
      [25, 31, 3.6],
      [31, 36, 3.2],
      [20, 38, 2.8],
      [13, 27, 2.7],
      [34, 29, 2.9],
      [10, 31, 2.6],
    ];
    for (const [sx, sy, sr] of spots) {
      if ((x - sx) * (x - sx) + (y - sy) * (y - sy) <= sr * sr) {
        return 'marking';
      }
    }
    if (z === Zone.Ear && x > 24) return 'marking';
  }

  if (
    pattern === 'tabby' &&
    (z === Zone.Back || z === Zone.Flank || z === Zone.Crown || z === Zone.Tail || z === Zone.Ear)
  ) {
    if (z === Zone.Ear) return 'marking';
    if (z === Zone.Crown && (x % 3 === 0 || y % 4 === 0)) return 'marking';
    if ((z === Zone.Back || z === Zone.Flank) && (x + Math.floor(y / 3)) % 4 === 0) {
      return 'marking';
    }
    if (z === Zone.Tail && (x + y) % 3 === 0) return 'marking';
  }

  switch (pattern) {
    case 'solid':
      return 'primary';
    case 'muzzle_paws':
      if (z === Zone.Muzzle || z === Zone.Paw) return 'secondary';
      return 'primary';
    case 'tuxedo':
      if (
        z === Zone.Chest ||
        z === Zone.Belly ||
        z === Zone.Paw ||
        z === Zone.Muzzle ||
        z === Zone.TailTip
      ) {
        return 'secondary';
      }
      return 'primary';
    case 'socks':
      if (z === Zone.Paw || z === Zone.TailTip) return 'secondary';
      return 'primary';
    case 'blaze':
      if (z === Zone.Blaze || z === Zone.Muzzle || z === Zone.Chest || z === Zone.Paw) {
        return 'secondary';
      }
      if (z === Zone.Ear || z === Zone.Back || z === Zone.Tail) return 'marking';
      return 'primary';
    case 'saddle':
      if (z === Zone.Back || z === Zone.Ear || z === Zone.Tail) return 'marking';
      if (z === Zone.Muzzle || z === Zone.Paw || z === Zone.Chest || z === Zone.Belly) {
        return 'secondary';
      }
      return 'primary';
    case 'spotted':
      if (z === Zone.Muzzle || z === Zone.Paw || z === Zone.Belly) return 'secondary';
      return 'primary';
    case 'tabby':
      if (z === Zone.Muzzle || z === Zone.Chest || z === Zone.Belly || z === Zone.Paw) {
        return 'secondary';
      }
      return 'primary';
  }
}

function shadeFromRamp(ramp: CoatRamp, shade: Shade): RGB {
  switch (shade) {
    case Shade.Outline:
      return ramp.outline;
    case Shade.InnerLine:
      return ramp.innerLine;
    case Shade.Deep:
      return ramp.deep;
    case Shade.Shadow:
      return ramp.shadow;
    case Shade.Base:
      return ramp.base;
    case Shade.Light:
      return ramp.light;
    case Shade.Highlight:
      return ramp.highlight;
    case Shade.Rim:
      return ramp.rim;
    default:
      return ramp.base;
  }
}

/**
 * Pure-function Pet Baker: deterministic `PetRecipe -> BakedPet` (288x240 RGBA8 + manifest + lint report).
 */
export function bakePet(recipe: PetRecipe): BakedPet {
  const primary = buildCoatRamp(recipe.primaryHex);
  const secondary = buildCoatRamp(recipe.secondaryHex);
  const marking = buildCoatRamp(recipe.markingHex);
  const collar = buildCoatRamp(recipe.collarHex);
  const eyes = readableEyeColors(recipe.eyeHex, primary);

  const ramps: Record<Role, CoatRamp> = { primary, secondary, marking };
  const rgba = new Uint8ClampedArray(ATLAS_W * ATLAS_H * 4);
  const colorSet = new Set<number>();
  let nonEmptyFrames = 0;
  const warnings: string[] = [];

  const renderCellToAtlas = (cell: SemanticCell, col: number, row: number) => {
    const ox = col * CELL_W;
    const oy = row * CELL_H;
    let filled = 0;

    for (let y = 0; y < CELL_H; y++) {
      for (let x = 0; x < CELL_W; x++) {
        const idx = y * CELL_W + x;
        const z = cell.zone[idx] as Zone;
        const s = cell.shade[idx] as Shade;
        if (z === Zone.Empty || s === Shade.None) continue;

        let rgb: RGB;
        if (s === Shade.Outline) {
          const role = isCoatZone(z) ? roleForPixel(recipe.pattern, z, x, y) : 'primary';
          rgb = z === Zone.Collar ? collar.outline : ramps[role].outline;
        } else if (isCoatZone(z)) {
          const role = roleForPixel(recipe.pattern, z, x, y);
          const ramp = ramps[role];
          // Keep velvety dark face core on dark coats (Mochi vibe!), clean bright base on light coats!
          const effectiveShade = z === Zone.Face && ramp.isDark && s === Shade.Base ? Shade.Deep : s;
          rgb = shadeFromRamp(ramp, effectiveShade);
        } else {
          switch (z) {
            case Zone.InnerEar:
              rgb = { r: 236, g: 168, b: 180 };
              break;
            case Zone.EyeWhite:
              rgb = eyes.sclera;
              break;
            case Zone.EyeIris:
              // On dark coats (like Mochi!), keep the bottom-left pixel crisp white (or vivid colored iris),
              // with ONE sharp dark pupil pixel on the side so eyes stay razor-clean like your T3 dawg!
              rgb = primary.isDark ? eyes.sclera : eyes.iris;
              break;
            case Zone.EyePupil:
              rgb = eyes.pupil;
              break;
            case Zone.Nose:
              rgb = { r: 16, g: 15, b: 20 };
              break;
            case Zone.NoseHi:
              rgb = { r: 228, g: 226, b: 236 };
              break;
            case Zone.Tongue:
              rgb = s === Shade.Light ? { r: 248, g: 156, b: 176 } : { r: 232, g: 122, b: 146 };
              break;
            case Zone.ClosedEye:
              rgb = primary.isDark ? primary.rim : primary.outline;
              break;
            case Zone.Collar:
              rgb = shadeFromRamp(collar, s);
              break;
            case Zone.Bell:
              rgb = { r: 246, g: 206, b: 94 };
              break;
            case Zone.Sprout:
              rgb =
                s === Shade.Highlight
                  ? { r: 148, g: 228, b: 118 }
                  : s === Shade.Light
                    ? { r: 102, g: 196, b: 84 }
                    : { r: 62, g: 134, b: 58 };
              break;
            case Zone.Whisker:
              rgb = primary.isDark ? { r: 176, g: 174, b: 188 } : { r: 130, g: 132, b: 144 };
              break;
            default:
              rgb = hexToRgb(recipe.primaryHex);
          }
        }

        const di = ((oy + y) * ATLAS_W + (ox + x)) * 4;
        rgba[di] = rgb.r;
        rgba[di + 1] = rgb.g;
        rgba[di + 2] = rgb.b;
        rgba[di + 3] = 255;
        filled++;
        colorSet.add((rgb.r << 16) | (rgb.g << 8) | rgb.b);
      }
    }
    if (filled > 0) nonEmptyFrames++;
    else warnings.push(`Frame (${col},${row}) is empty`);
  };

  const isCat = recipe.species === 'cat';
  for (let i = 0; i < 4; i++) {
    renderCellToAtlas(isCat ? drawCatSit(recipe, i) : drawDogSit(recipe, i), i, 0);
  }
  for (let i = 0; i < 5; i++) {
    renderCellToAtlas(isCat ? drawCatIdle(recipe, i) : drawDogIdle(recipe, i), i, 1);
  }
  for (let i = 0; i < 4; i++) {
    renderCellToAtlas(isCat ? drawCatSleep(recipe, i) : drawDogSleep(recipe, i), i, 2);
  }
  for (let i = 0; i < 6; i++) {
    renderCellToAtlas(isCat ? drawCatPlay(recipe, i) : drawDogPlay(recipe, i), i, 3);
  }
  for (let i = 0; i < 6; i++) {
    renderCellToAtlas(isCat ? drawCatZoomin(recipe, i) : drawDogZoomin(recipe, i), i, 4);
  }

  if (nonEmptyFrames !== 25) {
    warnings.push(`Expected 25 active frames, got ${nonEmptyFrames}`);
  }

  const lint: BakeLintReport = {
    ok: warnings.length === 0,
    warnings,
    nonEmptyFrames,
    uniqueColors: colorSet.size,
  };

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
      foot: [24, 44],
      sink: 2,
    },
    hitboxes: [
      { name: 'head', rect: [10, 18, 26, 18] },
      { name: 'body', rect: [8, 30, 32, 16] },
    ],
    actions: {
      sit: { frames: [0, 1, 2, 3], ms: [900, 650, 140, 750], loop: 'loop', weight: 5 },
      idle: { frames: [6, 7, 8, 9, 10], ms: [420, 320, 140, 340, 380], loop: 'loop', weight: 4 },
      sleep: { frames: [12, 13, 14, 15], ms: 680, loop: 'pingpong', weight: 2, particles: ['zzz'] },
      play: {
        frames: [18, 19, 20, 21, 22, 23],
        ms: [180, 110, 120, 130, 120, 180],
        loop: 'loop',
        weight: 2,
        particles: ['heart'],
      },
      zoomin: {
        frames: [24, 25, 26, 27, 28, 29],
        ms: 72,
        loop: 'loop',
        weight: 1,
        motion: { speed: 88, mirror: true },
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
