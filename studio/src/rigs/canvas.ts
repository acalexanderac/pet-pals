export const CELL_W = 48;
export const CELL_H = 48;
export const COLS = 6;
export const ROWS = 5;
export const ATLAS_W = CELL_W * COLS; // 288
export const ATLAS_H = CELL_H * ROWS; // 240

export const enum Zone {
  Empty = 0,
  Crown = 1,
  Face = 2,
  Blaze = 3,
  Muzzle = 4,
  Ear = 5,
  InnerEar = 6,
  Back = 7,
  Flank = 8,
  Chest = 9,
  Belly = 10,
  Paw = 11,
  Tail = 12,
  TailTip = 13,
  EyeWhite = 14,
  EyeIris = 15,
  EyePupil = 16,
  Nose = 17,
  NoseHi = 18,
  Tongue = 19,
  ClosedEye = 20,
  Collar = 21,
  Bell = 22,
  Sprout = 23,
  Whisker = 24,
}

export const enum Shade {
  None = 0,
  Deep = 1,
  Shadow = 2,
  Base = 3,
  Light = 4,
  Highlight = 5,
  Rim = 6,
  Outline = 7,
  InnerLine = 8,
}

export function isCoatZone(z: Zone): boolean {
  return z >= Zone.Crown && z <= Zone.TailTip && z !== Zone.InnerEar;
}

export class SemanticCell {
  zone = new Uint8Array(CELL_W * CELL_H);
  shade = new Uint8Array(CELL_W * CELL_H);

  set(x: number, y: number, z: Zone, s: Shade) {
    const xi = Math.round(x);
    const yi = Math.round(y);
    if (xi < 0 || yi < 0 || xi >= CELL_W || yi >= CELL_H) return;
    const idx = yi * CELL_W + xi;
    this.zone[idx] = z;
    this.shade[idx] = s;
  }

  getZone(x: number, y: number): Zone {
    const xi = Math.round(x);
    const yi = Math.round(y);
    if (xi < 0 || yi < 0 || xi >= CELL_W || yi >= CELL_H) return Zone.Empty;
    return this.zone[yi * CELL_W + xi] as Zone;
  }

  fillRect(x: number, y: number, w: number, h: number, z: Zone, s: Shade) {
    for (let yy = y; yy < y + h; yy++) {
      for (let xx = x; xx < x + w; xx++) {
        this.set(xx, yy, z, s);
      }
    }
  }

  /**
   * Stamp a hand-authored pixel-art ASCII sprite grid at `(ox, oy)` using our semantic legend.
   * Every single character places an exact, intentional pixel with proper zone + shade + interior creases!
   */
  stamp(ox: number, oy: number, rows: string[], defaultCoatZone: Zone = Zone.Back) {
    for (let ry = 0; ry < rows.length; ry++) {
      const row = rows[ry];
      for (let rx = 0; rx < row.length; rx++) {
        const ch = row[rx];
        if (ch === '.' || ch === ' ') continue;
        const x = ox + rx;
        const y = oy + ry;
        switch (ch) {
          // Outer & interior form lines
          case 'k':
            this.set(x, y, defaultCoatZone, Shade.Outline);
            break;
          case 'i':
            this.set(x, y, defaultCoatZone, Shade.InnerLine);
            break;
          // Primary coat shades (defaultCoatZone)
          case '1':
            this.set(x, y, defaultCoatZone, Shade.Deep);
            break;
          case '2':
            this.set(x, y, defaultCoatZone, Shade.Shadow);
            break;
          case '3':
            this.set(x, y, defaultCoatZone, Shade.Base);
            break;
          case '4':
            this.set(x, y, defaultCoatZone, Shade.Light);
            break;
          case '5':
            this.set(x, y, defaultCoatZone, Shade.Highlight);
            break;
          // Explicit semantic head/body zones
          case 'f':
            this.set(x, y, Zone.Face, Shade.Base);
            break;
          case 'F':
            this.set(x, y, Zone.Face, Shade.Light);
            break;
          case 'd':
            this.set(x, y, Zone.Face, Shade.Shadow);
            break;
          case 'b':
            this.set(x, y, Zone.Blaze, Shade.Light);
            break;
          case 'm':
            this.set(x, y, Zone.Muzzle, Shade.Base);
            break;
          case 'M':
            this.set(x, y, Zone.Muzzle, Shade.Light);
            break;
          case 's':
            this.set(x, y, Zone.Chest, Shade.Base);
            break;
          case 'S':
            this.set(x, y, Zone.Chest, Shade.Light);
            break;
          case 'y':
            this.set(x, y, Zone.Belly, Shade.Shadow);
            break;
          case 'Y':
            this.set(x, y, Zone.Belly, Shade.Base);
            break;
          case 'l':
            this.set(x, y, Zone.Flank, Shade.Shadow);
            break;
          case 'L':
            this.set(x, y, Zone.Flank, Shade.Base);
            break;
          // Paws
          case 'p':
            this.set(x, y, Zone.Paw, Shade.Base);
            break;
          case 'P':
            this.set(x, y, Zone.Paw, Shade.Light);
            break;
          case 'q':
            this.set(x, y, Zone.Paw, Shade.InnerLine);
            break;
          // Ears
          case 'e':
            this.set(x, y, Zone.Ear, Shade.Base);
            break;
          case 'E':
            this.set(x, y, Zone.Ear, Shade.Light);
            break;
          case 'j':
            this.set(x, y, Zone.Ear, Shade.Shadow);
            break;
          case 'r':
            this.set(x, y, Zone.InnerEar, Shade.Base);
            break;
          // Tail
          case 't':
            this.set(x, y, Zone.Tail, Shade.Base);
            break;
          case 'T':
            this.set(x, y, Zone.Tail, Shade.Light);
            break;
          case 'u':
            this.set(x, y, Zone.TailTip, Shade.Light);
            break;
          case 'U':
            this.set(x, y, Zone.TailTip, Shade.Highlight);
            break;
          // Facial features
          case 'w':
            this.set(x, y, Zone.EyeWhite, Shade.Highlight);
            break;
          case 'x':
            this.set(x, y, Zone.EyePupil, Shade.Deep);
            break;
          case 'c':
            this.set(x, y, Zone.EyeIris, Shade.Base);
            break;
          case 'n':
            this.set(x, y, Zone.Nose, Shade.Outline);
            break;
          case 'g':
            this.set(x, y, Zone.NoseHi, Shade.Highlight);
            break;
          case 'v':
            this.set(x, y, Zone.Tongue, Shade.Base);
            break;
          case 'V':
            this.set(x, y, Zone.Tongue, Shade.Light);
            break;
          case 'z':
            this.set(x, y, Zone.ClosedEye, Shade.InnerLine);
            break;
          case 'a':
            this.set(x, y, Zone.Whisker, Shade.Light);
            break;
          default:
            break;
        }
      }
    }
  }

  /**
   * Add cool top-contour rim highlight (for dark-coat readability) + crisp 4-connected 1px outer silhouette.
   */
  finishRimAndOutline() {
    const zSnap = new Uint8Array(this.zone);
    const sSnap = new Uint8Array(this.shade);

    // 1. Top-exposed coat pixels get `Rim` shade so dark coats stay luminous on dark borders!
    for (let y = 1; y < CELL_H - 1; y++) {
      for (let x = 1; x < CELL_W - 1; x++) {
        const idx = y * CELL_W + x;
        const z = zSnap[idx] as Zone;
        const s = sSnap[idx] as Shade;
        if (isCoatZone(z) && (s === Shade.Base || s === Shade.Light || s === Shade.Highlight)) {
          const above = zSnap[(y - 1) * CELL_W + x] as Zone;
          if (above === Zone.Empty) {
            this.shade[idx] = Shade.Rim;
          }
        }
      }
    }

    // 2. Crisp 4-connected 1px dark outer silhouette outline (skipping whiskers so whiskers stay delicate!).
    const zSnap2 = new Uint8Array(this.zone);
    const dirs = [
      [-1, 0],
      [1, 0],
      [0, -1],
      [0, 1],
    ];
    for (let y = 0; y < CELL_H; y++) {
      for (let x = 0; x < CELL_W; x++) {
        const idx = y * CELL_W + x;
        if (zSnap2[idx] !== Zone.Empty) continue;
        let touched: Zone = Zone.Empty;
        for (const [dx, dy] of dirs) {
          const nx = x + dx;
          const ny = y + dy;
          if (nx >= 0 && ny >= 0 && nx < CELL_W && ny < CELL_H) {
            const nz = zSnap2[ny * CELL_W + nx] as Zone;
            if (nz !== Zone.Empty && nz !== Zone.Whisker) {
              touched = nz;
              break;
            }
          }
        }
        if (touched !== Zone.Empty) {
          this.zone[idx] = touched;
          this.shade[idx] = Shade.Outline;
        }
      }
    }
  }
}
