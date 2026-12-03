export type SpeciesId = 'fluffy_dog' | 'sleek_dog' | 'cat';
export type EarStyle = 'floppy' | 'pointy' | 'round';
export type TailStyle = 'curl' | 'plume' | 'bob';
export type PatternId =
  | 'muzzle_paws'
  | 'solid'
  | 'tuxedo'
  | 'socks'
  | 'blaze'
  | 'saddle'
  | 'calico'
  | 'spotted'
  | 'tabby';
export type AccessoryId = 'none' | 'collar' | 'bandana' | 'bow' | 'sprout';
export type PersonalityPreset = 'velcro' | 'chill' | 'gremlin';
export type ActionKind = 'sit' | 'idle' | 'sleep' | 'play' | 'zoomin';

export interface PetRecipe {
  name: string;
  species: SpeciesId;
  ears: EarStyle;
  tail: TailStyle;
  pattern: PatternId;
  primaryHex: string;
  secondaryHex: string;
  markingHex: string;
  eyeHex: string;
  accessory: AccessoryId;
  collarHex: string;
  personality: PersonalityPreset;
  afkSleepSecs: number;
}

export const DEFAULT_RECIPE: PetRecipe = {
  name: 'Mochi',
  species: 'fluffy_dog',
  ears: 'floppy',
  tail: 'curl',
  pattern: 'muzzle_paws',
  primaryHex: '#25232d',
  secondaryHex: '#595564',
  markingHex: '#3e3a4a',
  eyeHex: '#18181f',
  accessory: 'none',
  collarHex: '#e05a6d',
  personality: 'velcro',
  afkSleepSecs: 180,
};

export interface PetManifest {
  format: 'petpal';
  version: 1;
  id: string;
  name: string;
  author: string;
  sprite: {
    atlas: 'atlas.png';
    cell: [number, number];
    columns: number;
    facing: 'right';
  };
  anchor: {
    foot: [number, number];
    sink: number;
  };
  hitboxes: Array<{ name: string; rect: [number, number, number, number] }>;
  actions: Record<
    ActionKind,
    {
      frames: number[];
      ms: number | number[];
      loop: 'loop' | 'pingpong' | 'once' | 'hold_last';
      weight: number;
      motion?: { speed: number; mirror: boolean };
      particles?: string[];
    }
  >;
  personality: {
    preset: PersonalityPreset;
    afk_sleep_secs: number;
    zoomie_chance: number;
  };
  extensions?: {
    'x-studio'?: {
      recipe: PetRecipe;
    };
  };
}

export interface BakeLintReport {
  ok: boolean;
  warnings: string[];
  nonEmptyFrames: number;
  uniqueColors: number;
}

export interface BakedPet {
  width: number;
  height: number;
  rgba: Uint8ClampedArray;
  manifest: PetManifest;
  lint: BakeLintReport;
}
