export interface RGB {
  r: number; // 0..255
  g: number; // 0..255
  b: number; // 0..255
}

export interface OKLab {
  L: number; // 0..1
  a: number;
  b: number;
}

export interface OKLCH {
  L: number; // 0..1
  C: number; // >= 0
  h: number; // degrees 0..360
}

export interface CoatRamp {
  outline: RGB;
  innerLine: RGB;
  deep: RGB;
  shadow: RGB;
  base: RGB;
  light: RGB;
  highlight: RGB;
  rim: RGB;
  isDark: boolean;
}

export function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

export function hexToRgb(hex: string): RGB {
  const clean = hex.trim().replace(/^#/, '');
  if (clean.length === 3) {
    return {
      r: parseInt(clean[0] + clean[0], 16) || 0,
      g: parseInt(clean[1] + clean[1], 16) || 0,
      b: parseInt(clean[2] + clean[2], 16) || 0,
    };
  }
  const n = parseInt(clean.slice(0, 6), 16);
  if (Number.isNaN(n)) return { r: 40, g: 38, b: 48 };
  return {
    r: (n >> 16) & 255,
    g: (n >> 8) & 255,
    b: n & 255,
  };
}

export function rgbToHex({ r, g, b }: RGB): string {
  const h = (n: number) => clamp(Math.round(n), 0, 255).toString(16).padStart(2, '0');
  return `#${h(r)}${h(g)}${h(b)}`;
}

function srgbToLinear(c: number): number {
  const x = clamp(c / 255, 0, 1);
  return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
}

function linearToSrgb(x: number): number {
  const c = clamp(x, 0, 1);
  const s = c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055;
  return Math.round(clamp(s * 255, 0, 255));
}

export function rgbToOklab(rgb: RGB): OKLab {
  const r = srgbToLinear(rgb.r);
  const g = srgbToLinear(rgb.g);
  const b = srgbToLinear(rgb.b);

  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);

  return {
    L: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    a: 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    b: 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  };
}

export function oklabToRgb(lab: OKLab): RGB {
  const l_ = lab.L + 0.3963377774 * lab.a + 0.2158037573 * lab.b;
  const m_ = lab.L - 0.1055613458 * lab.a - 0.0638541728 * lab.b;
  const s_ = lab.L - 0.0894841775 * lab.a - 1.291485548 * lab.b;

  const l = l_ * l_ * l_;
  const m = m_ * m_ * m_;
  const s = s_ * s_ * s_;

  const r = +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
  const g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
  const b = -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s;

  return {
    r: linearToSrgb(r),
    g: linearToSrgb(g),
    b: linearToSrgb(b),
  };
}

export function oklabToOklch(lab: OKLab): OKLCH {
  const C = Math.hypot(lab.a, lab.b);
  let h = (Math.atan2(lab.b, lab.a) * 180) / Math.PI;
  if (h < 0) h += 360;
  return { L: lab.L, C, h };
}

export function oklchToRgb(lch: OKLCH): RGB {
  const rad = (lch.h * Math.PI) / 180;
  return oklabToRgb({
    L: clamp(lch.L, 0, 1),
    a: Math.max(0, lch.C) * Math.cos(rad),
    b: Math.max(0, lch.C) * Math.sin(rad),
  });
}

export function oklabDistSq(a: OKLab, b: OKLab): number {
  const dL = a.L - b.L;
  const da = a.a - b.a;
  const db = a.b - b.b;
  return dL * dL + da * da + db * db;
}

/**
 * Shift hue slightly toward cool violet-blue (~265°) for shadows or warm gold (~70°) for highlights.
 */
function shiftHueToward(h: number, target: number, amountDeg: number): number {
  let diff = ((target - h + 540) % 360) - 180;
  const step = clamp(diff, -amountDeg, amountDeg);
  return (h + step + 360) % 360;
}

/**
 * Build an asymmetric, pixel-art hue-shifted coat ramp in OKLCH.
 * Dark coats (like a black shaggy dog) get cool charcoal depth + bright top rim + lifted inner-lines
 * so they remain crisp even against pitch-black #0D0D0D window borders.
 */
export function buildCoatRamp(hex: string): CoatRamp {
  const raw = oklabToOklch(rgbToOklab(hexToRgb(hex)));
  const isNeutral = raw.C < 0.022;
  // Give near-neutral coats a subtle cool slate tint so greys/blacks never feel muddy.
  const baseH = isNeutral ? 280 : raw.h;
  // Keep chromatic coats (ginger, golden, russet, cream) vivid and true-to-photo!
  const baseC = isNeutral ? Math.max(raw.C, 0.014) : clamp(raw.C * 1.12, 0.03, 0.27);
  const baseL = clamp(raw.L, 0.22, 0.91);
  const isDark = baseL < 0.38;

  if (isDark) {
    // Dark coat: 1 deep core + 3 distinct highlight steps + cool rim!
    return {
      outline: oklchToRgb({ L: 0.11, C: baseC * 0.7, h: shiftHueToward(baseH, 275, 12) }),
      innerLine: oklchToRgb({ L: baseL + 0.14, C: baseC * 0.85, h: shiftHueToward(baseH, 270, 8) }),
      deep: oklchToRgb({ L: clamp(baseL - 0.06, 0.15, 0.32), C: baseC * 0.95, h: shiftHueToward(baseH, 270, 12) }),
      shadow: oklchToRgb({ L: baseL, C: baseC, h: baseH }),
      base: oklchToRgb({ L: baseL + 0.07, C: baseC * 1.05, h: shiftHueToward(baseH, 265, 8) }),
      light: oklchToRgb({ L: baseL + 0.15, C: baseC * 1.05, h: shiftHueToward(baseH, 260, 12) }),
      highlight: oklchToRgb({ L: baseL + 0.22, C: baseC * 0.95, h: shiftHueToward(baseH, 255, 15) }),
      rim: oklchToRgb({ L: clamp(baseL + 0.26, 0.45, 0.62), C: Math.max(baseC, 0.03), h: shiftHueToward(baseH, 265, 16) }),
      isDark: true,
    };
  }

  // Mid & light coats: rich pixel-art warm-light / cool-shadow ramp preserving saturation.
  const isVeryLight = baseL > 0.78;
  return {
    outline: oklchToRgb({ L: clamp(baseL - 0.54, 0.16, 0.30), C: baseC * 0.85, h: shiftHueToward(baseH, 270, 18) }),
    // Soft cool crease line inside light fur (clearly defines chin, paws, haunch without looking harsh!)
    innerLine: oklchToRgb({ L: clamp(baseL - (isVeryLight ? 0.24 : 0.26), 0.22, 0.66), C: Math.max(baseC, 0.024), h: shiftHueToward(baseH, 265, 16) }),
    deep: oklchToRgb({ L: clamp(baseL - 0.18, 0.24, 0.70), C: baseC * 1.12, h: shiftHueToward(baseH, 270, 14) }),
    shadow: oklchToRgb({ L: clamp(baseL - 0.09, 0.30, 0.82), C: baseC * 1.08, h: shiftHueToward(baseH, 270, 8) }),
    base: oklchToRgb({ L: baseL, C: baseC, h: baseH }),
    light: oklchToRgb({ L: clamp(baseL + (isVeryLight ? 0.05 : 0.08), 0.40, 0.96), C: baseC * 0.96, h: shiftHueToward(baseH, 75, 8) }),
    highlight: oklchToRgb({ L: clamp(baseL + (isVeryLight ? 0.08 : 0.14), 0.48, 0.98), C: baseC * 0.86, h: shiftHueToward(baseH, 75, 12) }),
    rim: oklchToRgb({ L: clamp(baseL + 0.10, 0.54, 0.98), C: baseC * 0.82, h: shiftHueToward(baseH, 80, 10) }),
    isDark: false,
  };
}

/**
 * Ensure iris color stays readable against the surrounding face fur.
 */
export function readableEyeColors(eyeHex: string, faceRamp: CoatRamp): { sclera: RGB; iris: RGB; pupil: RGB } {
  const raw = oklabToOklch(rgbToOklab(hexToRgb(eyeHex)));
  const sclera: RGB = { r: 246, g: 247, b: 252 };
  const pupil: RGB = { r: 18, g: 18, b: 25 };
  // Preserve vivid eye hues (ice blue, emerald green, amber gold); for dark brown/black eyes, use crisp dark tone.
  const iris =
    raw.C > 0.035
      ? oklchToRgb({
          L: clamp(raw.L, faceRamp.isDark ? 0.56 : 0.46, 0.76),
          C: clamp(raw.C * 1.15, 0.09, 0.22),
          h: raw.h,
        })
      : faceRamp.isDark
        ? { r: 195, g: 198, b: 212 }
        : { r: 48, g: 50, b: 64 };
  return { sclera, iris, pupil };
}
