import {
  oklabDistSq,
  oklabToOklch,
  oklabToRgb,
  rgbToHex,
  rgbToOklab,
  type OKLab,
  type RGB,
} from './color';
import type { PatternId } from './types';

export interface PhotoExtractResult {
  primaryHex: string;
  secondaryHex: string;
  markingHex: string;
  suggestedPatterns: PatternId[];
  swatches: string[];
}

interface WeightedSample {
  lab: OKLab;
  weight: number;
  yNorm: number; // 0 top .. 1 bottom inside reticle
  rNorm: number; // distance from center [0..1]
}

/**
 * Fur-gamut prior: real animal fur is either near-neutral (black/grey/white) or warm
 * red-orange-amber-brown-cream (OKLCH hue ~12°..105°). Grass greens, cyan/blue skies,
 * and neon pink/purple backgrounds are aggressively rejected.
 */
function furGamutWeight(lab: OKLab): number {
  const { C, h } = oklabToOklch(lab);
  if (C < 0.04) return 0.92; // Blacks, charcoals, greys, whites, creams
  if (h >= 12 && h <= 105) {
    // Natural browns, gingers, fawns, oranges, golds — slightly boosted so vibrant markings never vanish!
    return C < 0.24 ? 1.35 : 0.85;
  }
  if (h >= 106 && h <= 185 && C > 0.045) return 0.02; // Grass / foliage green
  if (h >= 186 && h <= 300 && C > 0.06) return 0.06; // Sky / denim / blue blankets
  return 0.12;
}

function isLikelyBackgroundHue(lab: OKLab): boolean {
  const { C, h } = oklabToOklch(lab);
  // Grass green, foliage, teal, blue sky, neon magenta
  return (h >= 106 && h <= 190 && C > 0.045) || (h >= 191 && h <= 300 && C > 0.07);
}

/** Deterministic PRNG (Mulberry32) so the same photo always yields the exact same pet. */
function makeRng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

interface Cluster {
  center: OKLab;
  mass: number;
  meanY: number;
  lightnesses: number[];
}

function runWeightedKMeans(samples: WeightedSample[], k: number, seed: number): Cluster[] {
  if (samples.length === 0) return [];
  const rng = makeRng(seed);
  const actualK = Math.min(k, samples.length);

  // Seeded k-means++ initialization
  const centers: OKLab[] = [];
  centers.push({ ...samples[Math.floor(rng() * samples.length)].lab });
  for (let c = 1; c < actualK; c++) {
    let total = 0;
    const dists = new Float64Array(samples.length);
    for (let i = 0; i < samples.length; i++) {
      let best = Infinity;
      for (const ctr of centers) {
        const d = oklabDistSq(samples[i].lab, ctr);
        if (d < best) best = d;
      }
      dists[i] = best * samples[i].weight;
      total += dists[i];
    }
    let r = rng() * total;
    let pick = 0;
    for (let i = 0; i < samples.length; i++) {
      r -= dists[i];
      if (r <= 0) {
        pick = i;
        break;
      }
    }
    centers.push({ ...samples[pick].lab });
  }

  const assign = new Uint8Array(samples.length);
  for (let iter = 0; iter < 10; iter++) {
    for (let i = 0; i < samples.length; i++) {
      let bestIdx = 0;
      let bestD = Infinity;
      for (let c = 0; c < actualK; c++) {
        const d = oklabDistSq(samples[i].lab, centers[c]);
        if (d < bestD) {
          bestD = d;
          bestIdx = c;
        }
      }
      assign[i] = bestIdx;
    }

    for (let c = 0; c < actualK; c++) {
      let sumW = 0;
      let sL = 0;
      let sa = 0;
      let sb = 0;
      for (let i = 0; i < samples.length; i++) {
        if (assign[i] === c) {
          const w = samples[i].weight;
          sumW += w;
          sL += samples[i].lab.L * w;
          sa += samples[i].lab.a * w;
          sb += samples[i].lab.b * w;
        }
      }
      if (sumW > 0) {
        centers[c] = { L: sL / sumW, a: sa / sumW, b: sb / sumW };
      }
    }
  }

  const clusters: Cluster[] = centers.map((center) => ({
    center,
    mass: 0,
    meanY: 0,
    lightnesses: [],
  }));
  for (let i = 0; i < samples.length; i++) {
    const cl = clusters[assign[i]];
    cl.mass += samples[i].weight;
    cl.meanY += samples[i].yNorm * samples[i].weight;
    cl.lightnesses.push(samples[i].lab.L);
  }
  for (const cl of clusters) {
    if (cl.mass > 0) {
      cl.meanY /= cl.mass;
      cl.lightnesses.sort((a, b) => a - b);
      // 65th-percentile lightness avoids deep camera shadows & blown specular glare!
      const p65 = cl.lightnesses[Math.floor(cl.lightnesses.length * 0.65)];
      if (p65 !== undefined) {
        cl.center = { L: p65 * 0.65 + cl.center.L * 0.35, a: cl.center.a, b: cl.center.b };
      }
    }
  }
  return clusters.filter((c) => c.mass > 0).sort((a, b) => b.mass - a.mass);
}

/**
 * Extract pet coat colors & ranked pattern suggestions completely offline from a canvas snapshot.
 * Inside the central pet reticle = candidate fur; outside ring = background color model.
 */
export function extractPetPaletteFromCanvas(
  canvas: HTMLCanvasElement,
  excludedBgColors: RGB[] = [],
): PhotoExtractResult {
  const S = 144;
  const off = document.createElement('canvas');
  off.width = S;
  off.height = S;
  const ctx = off.getContext('2d')!;
  ctx.drawImage(canvas, 0, 0, S, S);
  const { data } = ctx.getImageData(0, 0, S, S);

  const bgSamples: WeightedSample[] = [];
  const fgSamples: WeightedSample[] = [];
  const excludedLabs = excludedBgColors.map(rgbToOklab);

  const cx = S / 2;
  const cy = S / 2;
  const rx = S * 0.44;
  const ry = S * 0.44;

  for (let y = 0; y < S; y += 2) {
    for (let x = 0; x < S; x += 2) {
      const i = (y * S + x) * 4;
      if (data[i + 3] < 200) continue;
      const lab = rgbToOklab({ r: data[i], g: data[i + 1], b: data[i + 2] });
      const nx = (x - cx) / rx;
      const ny = (y - cy) / ry;
      const r2 = nx * nx + ny * ny;

      if (r2 <= 1.0) {
        // Gentle center weight so patches on the pet's back/ears/flank keep full weight!
        const gauss = Math.exp(-0.32 * r2);
        const w = gauss * furGamutWeight(lab);
        if (w > 0.04) {
          fgSamples.push({
            lab,
            weight: w,
            yNorm: (y - (cy - ry)) / (2 * ry),
            rNorm: Math.sqrt(r2),
          });
        }
      } else if (r2 >= 1.25) {
        bgSamples.push({ lab, weight: 1, yNorm: y / S, rNorm: 1 });
      }
    }
  }

  // Border background model:
  // 1. Always reject non-fur background hues (green foliage, blue walls/sky).
  // 2. Also reject any border cluster that has SIGNIFICANTLY MORE mass outside the reticle
  //    than inside (e.g. a dark grey room behind a white cat!) while preserving real coat patches
  //    that live mainly inside the reticle (e.g. a calico's orange/black fur).
  const bgClusters = runWeightedKMeans(bgSamples, 4, 1337);
  const totalBgMass = bgSamples.reduce((a, b) => a + b.weight, 0) || 1;
  const totalFgMass = fgSamples.reduce((a, b) => a + b.weight, 0) || 1;

  const bgLabs: OKLab[] = [...excludedLabs];
  for (const bc of bgClusters) {
    if (isLikelyBackgroundHue(bc.center)) {
      bgLabs.push(bc.center);
      continue;
    }
    const bgShare = bc.mass / totalBgMass;
    let fgNearMass = 0;
    for (const fs of fgSamples) {
      if (oklabDistSq(fs.lab, bc.center) < 0.012) fgNearMass += fs.weight;
    }
    const fgShare = fgNearMass / totalFgMass;
    // If this color dominates the outer border far more than the pet interior, it's background!
    if (bgShare > 0.16 && bgShare > fgShare * 1.45) {
      bgLabs.push(bc.center);
    }
  }

  // Filter out excluded & obvious background colors
  const filteredFg = fgSamples
    .map((s) => {
      if (isLikelyBackgroundHue(s.lab)) return { ...s, weight: 0 };
      for (const ex of excludedLabs) {
        if (oklabDistSq(s.lab, ex) < 0.015) return { ...s, weight: 0 };
      }
      let minBg = Infinity;
      for (const b of bgLabs) {
        const d = oklabDistSq(s.lab, b);
        if (d < minBg) minBg = d;
      }
      const bgPenalty = minBg < 0.008 ? 0.05 : minBg < 0.016 ? 0.35 : 1.0;
      return { ...s, weight: s.weight * bgPenalty };
    })
    .filter((s) => s.weight > 0.04);

  const clusters = runWeightedKMeans(filteredFg.length >= 16 ? filteredFg : fgSamples, 7, 4242);

  // Merge ONLY clusters that genuinely belong to the same coat color (strict threshold so
  // vibrant ginger/orange never collapses into grey/brown, and black stays distinct!)
  const families: Cluster[] = [];
  for (const cl of clusters) {
    const existing = families.find((f) => {
      const dChroma = Math.hypot(f.center.a - cl.center.a, f.center.b - cl.center.b);
      const dL = Math.abs(f.center.L - cl.center.L);
      return dChroma < 0.028 && dL < 0.11;
    });
    if (existing) {
      const total = existing.mass + cl.mass;
      existing.meanY = (existing.meanY * existing.mass + cl.meanY * cl.mass) / total;
      existing.mass = total;
    } else {
      families.push({ ...cl, center: { ...cl.center }, lightnesses: [] });
    }
  }
  families.sort((a, b) => b.mass - a.mass);

  const totalMass = families.reduce((acc, f) => acc + f.mass, 0) || 1;
  // Detect rich warm fur accent (ginger/orange/russet/tan) even if it's only 8-25% of pixels!
  const warmAccent = families.find((f, idx) => {
    if (idx === 0) return false;
    const lch = oklabToOklch(f.center);
    return lch.C > 0.055 && lch.h >= 15 && lch.h <= 95 && f.mass / totalMass >= 0.06;
  });
  const darkAccent = families.find(
    (f, idx) => idx > 0 && f !== warmAccent && f.center.L < 0.36 && f.mass / totalMass >= 0.06,
  );
  const isTricolor = Boolean(warmAccent && darkAccent && families[0] && families[0].center.L > 0.55);

  const pLab = families[0]?.center ?? { L: 0.26, a: 0.005, b: -0.015 };
  const sLab = isTricolor
    ? warmAccent!.center
    : (warmAccent ?? families[1])?.center ?? {
        L: pLab.L < 0.5 ? Math.min(0.86, pLab.L + 0.18) : Math.max(0.26, pLab.L - 0.16),
        a: pLab.a * 0.7,
        b: pLab.b * 0.7,
      };
  const mLab = isTricolor
    ? darkAccent!.center
    : (darkAccent ?? families.find((f) => f !== families[0] && f.center !== sLab))?.center ?? {
        L: pLab.L < 0.5 ? Math.min(0.75, pLab.L + 0.11) : Math.max(0.24, pLab.L - 0.18),
        a: pLab.a * 1.1,
        b: pLab.b * 1.1,
      };

  const primaryHex = rgbToHex(oklabToRgb(pLab));
  const secondaryHex = rgbToHex(oklabToRgb(sLab));
  const markingHex = rgbToHex(oklabToRgb(mLab));

  // Rank top-3 pattern interpretations based on family count & color structure
  const secondRatio = (families[1]?.mass ?? 0) / totalMass;
  const thirdRatio = (families[2]?.mass ?? 0) / totalMass;
  const secondLower = (families[1]?.meanY ?? 0.5) > 0.52;

  let suggestedPatterns: PatternId[];
  if (isTricolor) {
    suggestedPatterns = ['calico', 'spotted', 'saddle'];
  } else if (secondRatio < 0.13) {
    suggestedPatterns = ['muzzle_paws', 'solid', 'socks'];
  } else if (thirdRatio > 0.10) {
    suggestedPatterns = ['calico', 'spotted', 'saddle'];
  } else if (secondLower) {
    suggestedPatterns = ['tuxedo', 'muzzle_paws', 'blaze'];
  } else {
    suggestedPatterns = ['saddle', 'spotted', 'blaze'];
  }

  return {
    primaryHex,
    secondaryHex,
    markingHex,
    suggestedPatterns,
    swatches: families.slice(0, 6).map((f) => rgbToHex(oklabToRgb(f.center))),
  };
}

/**
 * Sample a clean 5x5 median RGB color at `(x, y)` on a photo canvas (avoids JPEG noise!).
 */
export function sampleMedian5x5(canvas: HTMLCanvasElement, x: number, y: number): RGB {
  const ctx = canvas.getContext('2d')!;
  const sx = Math.max(0, Math.min(canvas.width - 5, Math.round(x) - 2));
  const sy = Math.max(0, Math.min(canvas.height - 5, Math.round(y) - 2));
  const { data } = ctx.getImageData(sx, sy, 5, 5);
  const rs: number[] = [];
  const gs: number[] = [];
  const bs: number[] = [];
  for (let i = 0; i < data.length; i += 4) {
    rs.push(data[i]);
    gs.push(data[i + 1]);
    bs.push(data[i + 2]);
  }
  rs.sort((a, b) => a - b);
  gs.sort((a, b) => a - b);
  bs.sort((a, b) => a - b);
  const mid = Math.floor(rs.length / 2);
  return { r: rs[mid], g: gs[mid], b: bs[mid] };
}
