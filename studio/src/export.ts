import type { BakedPet, PetManifest, PetRecipe } from './types';

// --- Pure-TS CRC32 ---
const CRC_TABLE = new Uint32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  CRC_TABLE[i] = c >>> 0;
}

function crc32(data: Uint8Array): number {
  let crc = 0xffffffff;
  for (let i = 0; i < data.length; i++) {
    crc = CRC_TABLE[(crc ^ data[i]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

/**
 * Pure-TS Stored-Only ZIP writer (100% compatible with `petpal-core::format::parse_stored_zip`).
 */
export function writeStoredZip(entries: Array<{ name: string; data: Uint8Array }>): Uint8Array {
  const enc = new TextEncoder();
  const localParts: Uint8Array[] = [];
  const cdParts: Uint8Array[] = [];
  let offset = 0;

  for (const { name, data } of entries) {
    const nameBytes = enc.encode(name);
    const crc = crc32(data);
    const size = data.length;

    const lfh = new Uint8Array(30 + nameBytes.length);
    const lv = new DataView(lfh.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(4, 20, true);
    lv.setUint16(6, 0, true);
    lv.setUint16(8, 0, true); // STORE
    lv.setUint32(14, crc, true);
    lv.setUint32(18, size, true);
    lv.setUint32(22, size, true);
    lv.setUint16(26, nameBytes.length, true);
    lfh.set(nameBytes, 30);

    localParts.push(lfh, data);

    const cdh = new Uint8Array(46 + nameBytes.length);
    const cv = new DataView(cdh.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint16(10, 0, true); // STORE
    cv.setUint32(16, crc, true);
    cv.setUint32(20, size, true);
    cv.setUint32(24, size, true);
    cv.setUint16(28, nameBytes.length, true);
    cv.setUint32(42, offset, true);
    cdh.set(nameBytes, 46);
    cdParts.push(cdh);

    offset += lfh.length + data.length;
  }

  const cdOffset = offset;
  let cdSize = 0;
  for (const p of cdParts) cdSize += p.length;

  const eocd = new Uint8Array(22);
  const ev = new DataView(eocd.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(8, entries.length, true);
  ev.setUint16(10, entries.length, true);
  ev.setUint32(12, cdSize, true);
  ev.setUint32(16, cdOffset, true);

  const total = cdOffset + cdSize + 22;
  const out = new Uint8Array(total);
  let pos = 0;
  for (const p of localParts) {
    out.set(p, pos);
    pos += p.length;
  }
  for (const p of cdParts) {
    out.set(p, pos);
    pos += p.length;
  }
  out.set(eocd, pos);
  return out;
}

export async function rgbaToPngBytes(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
): Promise<Uint8Array> {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  const imgData = new ImageData(new Uint8ClampedArray(rgba), width, height);
  ctx.putImageData(imgData, 0, 0);
  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('PNG encode failed'))), 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}

/**
 * Build a `.petpal` v1 stored-ZIP bundle from a baked pet.
 */
export async function buildPetPalBytes(baked: BakedPet): Promise<Uint8Array> {
  const atlasPng = await rgbaToPngBytes(baked.rgba, baked.width, baked.height);
  const manifestBytes = new TextEncoder().encode(JSON.stringify(baked.manifest, null, 2));
  return writeStoredZip([
    { name: 'manifest.json', data: manifestBytes },
    { name: 'atlas.png', data: atlasPng },
  ]);
}

/**
 * Inject a custom `pPAL` chunk right before `IEND` in a PNG image (PICO-8 cartridge style!).
 */
function injectPpalChunk(pngBytes: Uint8Array, payload: Uint8Array): Uint8Array {
  // Find IEND chunk (last 12 bytes for standard canvas PNGs, or scan safely)
  let off = 8;
  let iendOff = -1;
  const view = new DataView(pngBytes.buffer, pngBytes.byteOffset, pngBytes.byteLength);
  while (off + 12 <= pngBytes.length) {
    const len = view.getUint32(off, false);
    const type =
      String.fromCharCode(pngBytes[off + 4], pngBytes[off + 5], pngBytes[off + 6], pngBytes[off + 7]);
    if (type === 'IEND') {
      iendOff = off;
      break;
    }
    off += 12 + len;
  }
  if (iendOff < 0) throw new Error('Invalid PNG: missing IEND');

  const chunk = new Uint8Array(12 + payload.length);
  const cv = new DataView(chunk.buffer);
  cv.setUint32(0, payload.length, false);
  chunk[4] = 0x70; // 'p'
  chunk[5] = 0x50; // 'P'
  chunk[6] = 0x41; // 'A'
  chunk[7] = 0x4c; // 'L'
  chunk.set(payload, 8);
  const crc = crc32(chunk.subarray(4, 8 + payload.length));
  cv.setUint32(8 + payload.length, crc, false);

  const out = new Uint8Array(pngBytes.length + chunk.length);
  out.set(pngBytes.subarray(0, iendOff), 0);
  out.set(chunk, iendOff);
  out.set(pngBytes.subarray(iendOff), iendOff + chunk.length);
  return out;
}

/**
 * Extract an embedded `PetRecipe` from a PNG Trading Card or `.petpal` ZIP if present.
 */
export function tryExtractRecipeFromBytes(bytes: Uint8Array): PetRecipe | null {
  let zipBytes = bytes;
  // Check PNG signature
  if (bytes.length > 24 && bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let off = 8;
    let found: Uint8Array | null = null;
    while (off + 12 <= bytes.length) {
      const len = view.getUint32(off, false);
      if (
        bytes[off + 4] === 0x70 &&
        bytes[off + 5] === 0x50 &&
        bytes[off + 6] === 0x41 &&
        bytes[off + 7] === 0x4c
      ) {
        found = bytes.subarray(off + 8, off + 8 + len);
        break;
      }
      off += 12 + len;
    }
    if (!found) return null;
    zipBytes = found;
  }

  // Scan local file headers for manifest.json (stored ZIP)
  const view = new DataView(zipBytes.buffer, zipBytes.byteOffset, zipBytes.byteLength);
  let pos = 0;
  const dec = new TextDecoder();
  while (pos + 30 <= zipBytes.length && view.getUint32(pos, true) === 0x04034b50) {
    const compSize = view.getUint32(pos + 18, true);
    const nameLen = view.getUint16(pos + 26, true);
    const extraLen = view.getUint16(pos + 28, true);
    const name = dec.decode(zipBytes.subarray(pos + 30, pos + 30 + nameLen));
    const dataStart = pos + 30 + nameLen + extraLen;
    if (name === 'manifest.json') {
      try {
        const parsed = JSON.parse(dec.decode(zipBytes.subarray(dataStart, dataStart + compSize))) as PetManifest;
        return parsed.extensions?.['x-studio']?.recipe ?? null;
      } catch {
        return null;
      }
    }
    pos = dataStart + compSize;
  }
  return null;
}

/**
 * Render a shareable PICO-8-style Pet Trading Card PNG with the full `.petpal` ZIP embedded inside!
 * Users can post this PNG on Discord/X and drag-and-drop it straight onto `petpal.exe`!
 */
export async function buildTradingCardPng(baked: BakedPet, recipe: PetRecipe): Promise<Uint8Array> {
  const petpalZip = await buildPetPalBytes(baked);

  const W = 320;
  const H = 412;
  const canvas = document.createElement('canvas');
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext('2d')!;
  ctx.imageSmoothingEnabled = false;

  // Dark blueprint grid card background (T3 theme inspired!)
  ctx.fillStyle = '#141416';
  ctx.fillRect(0, 0, W, H);
  ctx.strokeStyle = 'rgba(255,255,255,0.04)';
  ctx.lineWidth = 1;
  for (let x = 0; x < W; x += 16) {
    ctx.beginPath();
    ctx.moveTo(x + 0.5, 0);
    ctx.lineTo(x + 0.5, H);
    ctx.stroke();
  }
  for (let y = 0; y < H; y += 16) {
    ctx.beginPath();
    ctx.moveTo(0, y + 0.5);
    ctx.lineTo(W, y + 0.5);
    ctx.stroke();
  }

  // Outer card border
  ctx.strokeStyle = '#3a3b42';
  ctx.lineWidth = 2;
  ctx.strokeRect(8, 8, W - 16, H - 16);

  // Header
  ctx.fillStyle = '#a3a5b0';
  ctx.font = 'bold 11px ui-monospace, SFMono-Regular, Menlo, monospace';
  ctx.fillText('PET PALS // CARTRIDGE v1', 22, 32);

  // Portrait stage box with mock window border
  const boxX = 22;
  const boxY = 46;
  const boxW = W - 44;
  const boxH = 216;
  ctx.fillStyle = '#1d1e22';
  ctx.fillRect(boxX, boxY, boxW, boxH);
  ctx.strokeStyle = '#4a4c56';
  ctx.lineWidth = 1;
  ctx.strokeRect(boxX + 0.5, boxY + 0.5, boxW - 1, boxH - 1);

  // Mock T3 composer border line inside stage where paws drape over!
  const perchY = boxY + 162;
  ctx.fillStyle = '#25262b';
  ctx.fillRect(boxX + 16, perchY, boxW - 32, boxH - 162 - 14);
  ctx.strokeStyle = '#8b8e78';
  ctx.lineWidth = 2;
  ctx.strokeRect(boxX + 16, perchY, boxW - 32, boxH - 162 - 14);

  // Blit frame 0 (perched Sit pose!) at crisp 4x scale
  const spriteCanvas = document.createElement('canvas');
  spriteCanvas.width = 48;
  spriteCanvas.height = 48;
  const sctx = spriteCanvas.getContext('2d')!;
  const cellImg = sctx.createImageData(48, 48);
  for (let y = 0; y < 48; y++) {
    for (let x = 0; x < 48; x++) {
      const si = (y * baked.width + x) * 4;
      const di = (y * 48 + x) * 4;
      cellImg.data[di] = baked.rgba[si];
      cellImg.data[di + 1] = baked.rgba[si + 1];
      cellImg.data[di + 2] = baked.rgba[si + 2];
      cellImg.data[di + 3] = baked.rgba[si + 3];
    }
  }
  sctx.putImageData(cellImg, 0, 0);

  const scale = 4;
  const drawW = 48 * scale;
  const drawH = 48 * scale;
  const footOffset = (baked.manifest.anchor.foot[1] - baked.manifest.anchor.sink) * scale;
  ctx.drawImage(spriteCanvas, Math.round(W / 2 - drawW / 2), Math.round(perchY - footOffset), drawW, drawH);

  // Pet name & metadata
  ctx.fillStyle = '#f2f3f7';
  ctx.font = 'bold 22px ui-monospace, SFMono-Regular, Menlo, monospace';
  ctx.fillText(recipe.name || 'Mochi', 22, 296);

  ctx.fillStyle = '#9a9da8';
  ctx.font = '12px ui-monospace, SFMono-Regular, Menlo, monospace';
  const speciesLabel = recipe.species.replace('_', ' ');
  ctx.fillText(`${speciesLabel} · ${recipe.pattern.replace('_', ' ')} · ${recipe.personality}`, 22, 318);

  // Swatch chips
  const swatches = [recipe.primaryHex, recipe.secondaryHex, recipe.markingHex, recipe.eyeHex];
  if (recipe.accessory !== 'none') swatches.push(recipe.collarHex);
  swatches.forEach((hex, idx) => {
    const sx = 22 + idx * 28;
    const sy = 334;
    ctx.fillStyle = hex;
    ctx.fillRect(sx, sy, 20, 20);
    ctx.strokeStyle = '#5a5d68';
    ctx.lineWidth = 1;
    ctx.strokeRect(sx + 0.5, sy + 0.5, 19, 19);
  });

  // Footer instructions
  ctx.fillStyle = '#6f727d';
  ctx.font = '10px ui-monospace, SFMono-Regular, Menlo, monospace';
  ctx.fillText('DRAG THIS PNG ONTO PETPAL.EXE TO SPAWN', 22, 386);

  const basePngBlob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Card PNG encode failed'))), 'image/png');
  });
  const basePng = new Uint8Array(await basePngBlob.arrayBuffer());
  return injectPpalChunk(basePng, petpalZip);
}

export function triggerDownload(bytes: Uint8Array, filename: string, mime: string) {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy.buffer], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/**
 * Zero-backend URL-hash preset sharing (`#p=<base64url>`).
 */
export function encodeRecipeToHash(recipe: PetRecipe): string {
  const json = JSON.stringify(recipe);
  const b64 = btoa(unescape(encodeURIComponent(json)))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
  return `#p=${b64}`;
}

export function decodeRecipeFromHash(hash: string): Partial<PetRecipe> | null {
  const m = hash.match(/#p=([A-Za-z0-9_-]+)/);
  if (!m) return null;
  try {
    const b64 = m[1].replace(/-/g, '+').replace(/_/g, '/');
    const json = decodeURIComponent(escape(atob(b64)));
    const parsed = JSON.parse(json);
    return typeof parsed === 'object' && parsed !== null ? (parsed as Partial<PetRecipe>) : null;
  } catch {
    return null;
  }
}

/**
 * Wrap any custom 288x240 (6x5 of 48x48) sprite-sheet PNG into a valid `.petpal` ZIP.
 */
export async function buildCustomSheetPetPal(
  name: string,
  pngBytes: Uint8Array,
  personality: PetRecipe['personality'],
): Promise<Uint8Array> {
  const manifest: PetManifest = {
    format: 'petpal',
    version: 1,
    id: `custom-${Date.now()}`,
    name: name.trim() || 'Custom Pet',
    author: 'Pet Pals Studio',
    sprite: { atlas: 'atlas.png', cell: [48, 48], columns: 6, facing: 'right' },
    anchor: { foot: [24, 44], sink: 2 },
    hitboxes: [
      { name: 'head', rect: [10, 18, 26, 18] },
      { name: 'body', rect: [8, 30, 32, 16] },
    ],
    actions: {
      sit: { frames: [0, 1, 2, 3], ms: [900, 650, 140, 750], loop: 'loop', weight: 5 },
      idle: { frames: [6, 7, 8, 9, 10], ms: [420, 320, 140, 340, 380], loop: 'loop', weight: 4 },
      sleep: { frames: [12, 13, 14, 15], ms: 680, loop: 'pingpong', weight: 2, particles: ['zzz'] },
      play: { frames: [18, 19, 20, 21, 22, 23], ms: [180, 110, 120, 130, 120, 180], loop: 'loop', weight: 2, particles: ['heart'] },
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
      preset: personality,
      afk_sleep_secs: 180,
      zoomie_chance: 0.25,
    },
  };
  const manifestBytes = new TextEncoder().encode(JSON.stringify(manifest, null, 2));
  return writeStoredZip([
    { name: 'manifest.json', data: manifestBytes },
    { name: 'atlas.png', data: pngBytes },
  ]);
}
