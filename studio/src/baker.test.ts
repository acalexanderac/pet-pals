import { describe, expect, test } from 'bun:test';
import { buildCoatRamp } from './color';
import { decodeRecipeFromHash, encodeRecipeToHash, tryExtractRecipeFromBytes, writeStoredZip } from './export';
import { PET_PRESETS } from './presets';
import { ATLAS_H, ATLAS_W, bakePet } from './rigs';
import { DEFAULT_RECIPE, type PatternId, type SpeciesId } from './types';

describe('Pet Pals Studio Baker', () => {
  test('dark coat OKLCH ramp stays readable with cool rim highlight', () => {
    const black = buildCoatRamp('#08080a');
    expect(black.isDark).toBe(true);
    // Rim highlight must be noticeably brighter than deep core so black dogs pop on dark themes
    expect(black.rim.r + black.rim.g + black.rim.b).toBeGreaterThan(
      black.deep.r + black.deep.g + black.deep.b + 120,
    );
  });

  test('bakes all 3 Stardew species x 9 patterns with 20/20 frames and strictly binary alpha', () => {
    const speciesList: SpeciesId[] = ['fluffy_dog', 'sleek_dog', 'cat'];
    const patterns: PatternId[] = [
      'muzzle_paws',
      'solid',
      'tuxedo',
      'socks',
      'blaze',
      'saddle',
      'calico',
      'spotted',
      'tabby',
    ];
    for (const species of speciesList) {
      for (const pattern of patterns) {
        const baked = bakePet({ ...DEFAULT_RECIPE, species, pattern });
        expect(baked.width).toBe(ATLAS_W);
        expect(baked.height).toBe(ATLAS_H);
        expect(baked.lint.ok).toBe(true);
        expect(baked.lint.nonEmptyFrames).toBe(20);
        for (let i = 3; i < baked.rgba.length; i += 4) {
          const a = baked.rgba[i];
          expect(a === 0 || a === 255).toBe(true);
        }
      }
    }
  });

  test('stored ZIP and URL hash recipe roundtrip cleanly', () => {
    const baked = bakePet({ ...DEFAULT_RECIPE, name: 'Binx', species: 'cat', pattern: 'tuxedo' });
    const manifestBytes = new TextEncoder().encode(JSON.stringify(baked.manifest));
    const zip = writeStoredZip([
      { name: 'manifest.json', data: manifestBytes },
      { name: 'atlas.png', data: new Uint8Array([1, 2, 3, 4]) },
    ]);
    const extracted = tryExtractRecipeFromBytes(zip);
    expect(extracted?.name).toBe('Binx');
    expect(extracted?.species).toBe('cat');
    expect(extracted?.pattern).toBe('tuxedo');

    const hash = encodeRecipeToHash(extracted!);
    const decoded = decodeRecipeFromHash(hash);
    expect(decoded?.name).toBe('Binx');
    expect(decoded?.pattern).toBe('tuxedo');
  });

  test('all preset gallery entries have unique IDs and bake cleanly for 1-click .petpal export', () => {
    expect(PET_PRESETS.length).toBeGreaterThanOrEqual(10);
    const ids = new Set<string>();
    for (const preset of PET_PRESETS) {
      expect(ids.has(preset.id)).toBe(false);
      ids.add(preset.id);
      const baked = bakePet(preset.recipe);
      expect(baked.lint.ok).toBe(true);
      expect(baked.lint.nonEmptyFrames).toBe(20);
      expect(baked.manifest.name).toBe(preset.recipe.name);
    }
  });

  test('collars and bandanas anchor cleanly to the neck (never on tail/rump or across mouth)', () => {
    const speciesList: SpeciesId[] = ['fluffy_dog', 'sleek_dog', 'cat'];
    for (const species of speciesList) {
      const base = bakePet({
        ...DEFAULT_RECIPE,
        species,
        pattern: 'solid',
        primaryHex: '#f4f6fa',
        secondaryHex: '#f4f6fa',
        markingHex: '#f4f6fa',
        accessory: 'none',
      });
      const collared = bakePet({
        ...DEFAULT_RECIPE,
        species,
        pattern: 'solid',
        primaryHex: '#f4f6fa',
        secondaryHex: '#f4f6fa',
        markingHex: '#f4f6fa',
        accessory: 'collar',
        collarHex: '#ff4f6d',
      });

      const diffPixelsInCell = (row: number, col: number) => {
        const pts: Array<{ x: number; y: number }> = [];
        const ox = col * 48;
        const oy = row * 48;
        for (let y = 0; y < 48; y++) {
          for (let x = 0; x < 48; x++) {
            const i = ((oy + y) * ATLAS_W + (ox + x)) * 4;
            if (
              base.rgba[i] !== collared.rgba[i] ||
              base.rgba[i + 1] !== collared.rgba[i + 1] ||
              base.rgba[i + 2] !== collared.rgba[i + 2]
            ) {
              pts.push({ x, y });
            }
          }
        }
        return pts;
      };

      // Sleep (row 2) and Play Bow (row 3 col 0) hide neckwear cleanly
      for (let col = 0; col < 4; col++) {
        expect(diffPixelsInCell(2, col).length).toBe(0);
      }
      expect(diffPixelsInCell(3, 0).length).toBe(0);

      // Side-profile Idle (row 1): collar must sit below the chin (y >= 29) and on the head/neck half (x >= 24)
      for (let col = 0; col < 4; col++) {
        const pts = diffPixelsInCell(1, col);
        expect(pts.length).toBeGreaterThanOrEqual(6);
        for (const p of pts) {
          expect(p.x).toBeGreaterThanOrEqual(24);
          expect(p.y).toBeGreaterThanOrEqual(29);
        }
      }

      // Gallop (row 4): collar must sit on neck/chest (x >= 24, y >= 30)
      for (let col = 0; col < 4; col++) {
        const pts = diffPixelsInCell(4, col);
        expect(pts.length).toBeGreaterThanOrEqual(6);
        for (const p of pts) {
          expect(p.x).toBeGreaterThanOrEqual(24);
          expect(p.y).toBeGreaterThanOrEqual(30);
        }
      }
    }
  });
});
