import './style.css';
import { DEFAULT_MODELS, matchPetWithByoAi, type AiProviderId } from './ai';
import { rgbToHex, type RGB } from './color';
import {
  buildCustomSheetPetPal,
  buildPetPalBytes,
  buildTradingCardPng,
  decodeRecipeFromHash,
  encodeRecipeToHash,
  rgbaToPngBytes,
  triggerDownload,
  tryExtractRecipeFromBytes,
} from './export';
import { extractPetPaletteFromCanvas, sampleMedian5x5 } from './photo';
import { PET_PRESETS, type PetPreset, type PresetCategory } from './presets';
import { PreviewSandbox } from './preview';
import { ATLAS_H, ATLAS_W, CELL_H, CELL_W, bakePet } from './rigs';
import {
  DEFAULT_RECIPE,
  type AccessoryId,
  type ActionKind,
  type BakedPet,
  type PatternId,
  type PersonalityPreset,
  type PetRecipe,
  type SpeciesId,
} from './types';

type SampleRole = 'primaryHex' | 'secondaryHex' | 'markingHex' | 'eyeHex' | 'collarHex';

let recipe: PetRecipe = {
  ...DEFAULT_RECIPE,
  ...(decodeRecipeFromHash(window.location.hash) ?? {}),
};

let baked: BakedPet = bakePet(recipe);
let activePhoto: HTMLImageElement | null = null;
let photoOffsetX = 0;
let photoOffsetY = 0;
let photoZoom = 1.0;
let excludedBgColors: RGB[] = [];
let activeSampleRole: SampleRole = 'primaryHex';
let suggestedPatterns: PatternId[] = ['muzzle_paws', 'tuxedo', 'solid'];

const REPO_URL = 'https://github.com/acalexanderac/pet-pals';
const RELEASES_URL = `${REPO_URL}/releases`;

const app = document.querySelector<HTMLDivElement>('#app')!;
app.innerHTML = `
  <div class="page">
    <nav class="nav">
      <a class="wordmark" href="#top"><strong>pet</strong><span>pals</span></a>
      <div class="nav-links">
        <a href="#presets">Presets</a>
        <a href="#studio">Studio</a>
        <a href="#controls">Controls</a>
        <a href="${RELEASES_URL}" target="_blank" rel="noopener noreferrer">Download .exe</a>
        <a href="${REPO_URL}" target="_blank" rel="noopener noreferrer">Source</a>
      </div>
      <div class="nav-actions">
        <a class="pill-cta mint" href="${REPO_URL}" target="_blank" rel="noopener noreferrer">
          <span>★ Star this repo</span>
        </a>
      </div>
    </nav>

    <header class="masthead" id="top">
      <h1>PET PALS</h1>
    </header>

    <section class="hero-split">
      <div class="hero-copy">
        <div>
          <h2 class="hero-headline">
            WANT YOUR REAL PET <span class="hl">ON YOUR DESKTOP</span> WITHOUT ELECTRON BLOAT?
          </h2>
        </div>
        <p class="hero-sub">
          YOU ARE IN THE RIGHT PLACE! ~2.3 MB RAM. 415 KB NATIVE .EXE. THROWABLE PIXEL TOYS &amp; 100% OFFLINE STUDIO.
        </p>
        <div class="hero-cta-row">
          <a class="pill-cta mint" href="#studio">Open Pet Studio ↓</a>
          <a class="pill-cta outline" href="${RELEASES_URL}" target="_blank" rel="noopener noreferrer">Download Windows .exe</a>
          <a class="pill-cta outline" href="${REPO_URL}" target="_blank" rel="noopener noreferrer">★ Star on GitHub</a>
        </div>
        <p class="platform-note">
          <b>Windows x64 ready now</b> · macOS &amp; Linux aimed for next week <span>(before Dec 31, I promise)</span>
        </p>
      </div>

      <div class="hero-mascot-cell">
        <div class="mascot-tile" id="hero-mascot-tile" title="Click to play with your pet!">
          <canvas id="hero-canvas" width="240" height="240"></canvas>
          <div class="mascot-caption">
            <span id="hero-pet-name">MOCHI</span>
            <span id="hero-pet-state">CLICK TO PLAY</span>
          </div>
        </div>
        <div class="hero-pet-tabs" id="hero-pet-tabs">
          <button class="hero-pet-tab active" data-preset="mochi">Mochi</button>
          <button class="hero-pet-tab" data-preset="snowball">White Dog</button>
          <button class="hero-pet-tab" data-preset="maple">Maple</button>
          <button class="hero-pet-tab" data-preset="milo">White Cat</button>
          <button class="hero-pet-tab" data-preset="patches">Calico</button>
        </div>
      </div>
    </section>

    <section class="proof-strip" aria-label="Pet Pals specs">
      <div class="proof-item">
        <span class="proof-val">2.3 MB</span>
        <span class="proof-lbl">Native RAM</span>
      </div>
      <div class="proof-item">
        <span class="proof-val">415 KB</span>
        <span class="proof-lbl">Single .exe</span>
      </div>
      <div class="proof-item">
        <span class="proof-val">100%</span>
        <span class="proof-lbl">Offline Studio</span>
      </div>
      <div class="proof-item">
        <span class="proof-val">0 BYTES</span>
        <span class="proof-lbl">Telemetry</span>
      </div>
      <div class="proof-item">
        <span class="proof-val">4 TOYS</span>
        <span class="proof-lbl">Fling &amp; Fetch</span>
      </div>
      <div class="proof-item">
        <span class="proof-val">AGPL-3.0</span>
        <span class="proof-lbl">Open Source</span>
      </div>
    </section>

    <main class="studio-band" id="studio">
      <div class="studio-header" id="presets">
        <div>
          <div class="studio-kicker">100% CLIENT-SIDE · ZERO UPLOADS · $0 OPEN SOURCE</div>
          <h2 class="studio-title">
            OFFLINE <strong>PET PALS STUDIO</strong> &amp; <span class="mint-text"><strong>PRESET PACKS</strong></span>
          </h2>
        </div>
        <div class="preset-bar" id="preset-filters">
          <button class="seg-btn active" data-cat="all">All (${PET_PRESETS.length})</button>
          <button class="seg-btn" data-cat="dog">Dogs (${PET_PRESETS.filter((p) => p.category === 'dog').length})</button>
          <button class="seg-btn" data-cat="cat">Cats (${PET_PRESETS.filter((p) => p.category === 'cat').length})</button>
        </div>
      </div>

      <section class="preset-gallery-wrap" aria-label="Ready-to-download pet presets">
        <div class="preset-gallery" id="preset-gallery"></div>
        <p class="hint" style="margin-top:8px">
          Click any preset to customize it below, or hit <b>↓ .petpal</b> to download it immediately and drop it onto <code>petpal.exe</code>.
        </p>
      </section>

      <div class="grid">
        <section class="left-col">
          <!-- 1. Offline Photo Sampler -->
          <div class="card">
            <h2>
              <span>1. Photo → Palette (Local Browser Only)</span>
              <button class="seg-btn" id="btn-clear-photo" style="display:none">Clear</button>
            </h2>
            <input type="file" id="photo-input" accept="image/*" hidden />
            <div class="photo-zone" id="photo-zone">
              <div class="photo-placeholder" id="photo-placeholder">
                <strong>Drop a photo of your pet here</strong>
                <span>or click to pick an image · never leaves your device</span>
              </div>
              <canvas class="photo-canvas" id="photo-canvas" width="396" height="220" style="display:none"></canvas>
            </div>
            <div id="photo-controls" style="display:none">
              <div class="photo-tools">
                <button class="seg-btn" id="btn-reextract">Re-Extract</button>
                <button class="seg-btn" id="btn-zoom-in">Zoom +</button>
                <button class="seg-btn" id="btn-zoom-out">Zoom -</button>
                <button class="seg-btn" id="btn-clear-ex">Reset BG Mask (<span id="ex-count">0</span>)</button>
              </div>
              <div class="photo-tools" id="role-chips">
                <button class="role-chip active" data-role="primaryHex"><span class="swatch-dot" id="dot-primaryHex"></span>Main</button>
                <button class="role-chip" data-role="secondaryHex"><span class="swatch-dot" id="dot-secondaryHex"></span>Second/Patch</button>
                <button class="role-chip" data-role="markingHex"><span class="swatch-dot" id="dot-markingHex"></span>Dark/Marks</button>
                <button class="role-chip" data-role="eyeHex"><span class="swatch-dot" id="dot-eyeHex"></span>Eyes</button>
                <button class="role-chip" data-role="collarHex"><span class="swatch-dot" id="dot-collarHex"></span>Collar</button>
              </div>
              <div class="photo-tools" id="detected-swatches"></div>
              <p class="hint"><b>Drag</b> photo to center your pet · <b>Click</b> photo or swatch to sample selected role · <b>Right-click</b> background to exclude.</p>
              <div class="thumbs-row" id="pattern-thumbs"></div>
            </div>
          </div>

          <!-- 2. Parametric Rig Controls -->
          <div class="card">
            <h2><span>2. Base Rig &amp; Traits</span></h2>
            <div class="field-row">
              <div class="field">
                <label for="inp-name">Pet Name</label>
                <input id="inp-name" type="text" maxlength="24" />
              </div>
              <div class="field">
                <label for="sel-personality">Personality</label>
                <select id="sel-personality">
                  <option value="velcro">Velcro Buddy (Balanced)</option>
                  <option value="chill">Chill Loafer (Sleepy)</option>
                  <option value="gremlin">Chaotic Gremlin (Zoomies!)</option>
                </select>
              </div>
            </div>

            <div class="field">
              <label>Species Base Rig (Stardew 16-bit 48×48)</label>
              <div class="seg-group" id="seg-species">
                <button class="seg-btn" data-val="fluffy_dog">Fluffy Dog</button>
                <button class="seg-btn" data-val="sleek_dog">Maple Pup</button>
                <button class="seg-btn" data-val="cat">Cat</button>
              </div>
            </div>

            <div class="field">
              <label>Coat Pattern (Zero-Mixel Semantic Zones)</label>
              <div class="seg-group" id="seg-pattern">
                <button class="seg-btn" data-val="muzzle_paws">Muzzle &amp; Paws</button>
                <button class="seg-btn" data-val="solid">Solid</button>
                <button class="seg-btn" data-val="tuxedo">Tuxedo</button>
                <button class="seg-btn" data-val="socks">Socks</button>
                <button class="seg-btn" data-val="blaze">Blaze</button>
                <button class="seg-btn" data-val="saddle">Saddle</button>
                <button class="seg-btn" data-val="calico">Calico / Tri</button>
                <button class="seg-btn" data-val="spotted">Spotted</button>
                <button class="seg-btn" data-val="tabby">Tabby</button>
              </div>
            </div>

            <div class="field">
              <label>Accessory</label>
              <div class="seg-group" id="seg-accessory">
                <button class="seg-btn" data-val="none">None</button>
                <button class="seg-btn" data-val="collar">Collar + Bell</button>
                <button class="seg-btn" data-val="bandana">Bandana</button>
                <button class="seg-btn" data-val="bow">Tiny Bow</button>
                <button class="seg-btn" data-val="sprout">Leaf Sprout</button>
              </div>
            </div>

            <div class="field" style="margin-bottom:0">
              <label>OKLCH Auto-Shaded Palette (Dark-Theme Proof)</label>
              <div class="color-grid">
                <div class="color-box"><input type="color" id="col-primary" /><span>Main</span></div>
                <div class="color-box"><input type="color" id="col-secondary" /><span>Muzzle</span></div>
                <div class="color-box"><input type="color" id="col-marking" /><span>Marks</span></div>
                <div class="color-box"><input type="color" id="col-eye" /><span>Eyes</span></div>
                <div class="color-box"><input type="color" id="col-collar" /><span>Acc</span></div>
              </div>
            </div>
          </div>

          <!-- 3. Optional Consent-Gated BYO AI Mode A -->
          <details>
            <summary>Optional: BYO AI Auto-Matcher (Vision → Rig Traits)</summary>
            <div class="consent-box">
              Privacy notice: Offline mode never sends anything over the network. Only if you click
              <b>Auto-Match with AI</b> below will your cropped pet photo be sent directly from your
              browser to your chosen provider using your own session-only API key.
            </div>
            <div class="field-row">
              <div class="field">
                <label for="ai-provider">Provider (Browser CORS)</label>
                <select id="ai-provider">
                  <option value="gemini">Google Gemini</option>
                  <option value="openai">OpenAI Direct</option>
                  <option value="openrouter">OpenRouter</option>
                  <option value="anthropic">Anthropic Claude</option>
                </select>
              </div>
              <div class="field">
                <label for="ai-model">Model</label>
                <input id="ai-model" type="text" value="gemini-2.5-flash" />
              </div>
            </div>
            <div class="field">
              <label for="ai-key">Your API Key (never saved)</label>
              <input id="ai-key" type="password" placeholder="Paste API key..." />
            </div>
            <button class="btn" id="btn-ai-match" style="width:100%">Auto-Match Photo with BYO AI</button>
            <div class="status-toast" id="ai-status"></div>
          </details>

          <!-- 4. Import Existing .petpal / Card / Custom Sheet -->
          <details>
            <summary>Import: Existing .petpal, Pet Card PNG, or Custom Aseprite Sheet</summary>
            <p class="hint">
              Load a previously exported <b>.petpal</b> or <b>Pet Trading Card PNG</b> to re-edit it,
              or wrap any <b>288×240 (6×5 of 48×48)</b> pixel-art PNG into a <code>.petpal</code>.
            </p>
            <input type="file" id="import-input" accept=".petpal,image/png" hidden />
            <button class="btn" id="btn-import-file" style="width:100%; margin-top:8px">
              Pick .petpal / Pet Card / 288×240 PNG...
            </button>
          </details>
        </section>

        <section class="right-col">
          <!-- Live Interactive Window Border Preview -->
          <div class="card">
            <h2>
              <span>Live Desktop Border Preview</span>
              <span id="lint-badge" style="color: var(--accent)">20/20 frames · crisp binary alpha</span>
            </h2>
            <canvas class="preview-canvas" id="preview-canvas" width="720" height="300"></canvas>
            <div class="toolbar">
              <div class="seg-group" id="seg-action">
                <button class="seg-btn active" data-act="auto">Auto</button>
                <button class="seg-btn" data-act="sit">Sit</button>
                <button class="seg-btn" data-act="idle">Idle</button>
                <button class="seg-btn" data-act="sleep">Sleep</button>
                <button class="seg-btn" data-act="play">Play</button>
                <button class="seg-btn" data-act="zoomin">Zoomies!</button>
              </div>
              <div class="seg-group">
                <button class="seg-btn active" id="btn-theme">Dark UI</button>
                <button class="seg-btn" id="btn-halo">1px Halo</button>
                <button class="seg-btn active" data-scale="3">3×</button>
                <button class="seg-btn" data-scale="2">2×</button>
                <button class="seg-btn" data-scale="4">4×</button>
              </div>
            </div>
          </div>

          <!-- Export Actions -->
          <div class="card">
            <h2><span>Export for Your ~2.3 MB Rust Runner</span></h2>
            <div class="export-bar">
              <button class="btn primary" id="btn-dl-petpal">Download .petpal</button>
              <button class="btn primary" id="btn-dl-card">Download Pet Card (.png)</button>
              <button class="btn" id="btn-copy-link">Copy Zero-Backend Share Link</button>
              <button class="btn" id="btn-dl-atlas">Export 1× Atlas PNG (192×240)</button>
            </div>
            <div class="status-toast" id="export-status"></div>
            <p class="hint">
              Tip: Drag either the <b>.petpal</b> file OR the <b>Pet Card .png</b> straight onto your
              running <code>petpal.exe</code> desktop buddy to swap instantly!
            </p>
          </div>

          <!-- Full 20-frame Sprite Atlas Inspector -->
          <div class="card">
            <h2><span>Sprite Sheet Inspector (48×48 × 20 frames)</span></h2>
            <div class="sheet-wrap">
              <canvas class="sheet-canvas" id="sheet-canvas" width="${ATLAS_W}" height="${ATLAS_H}"></canvas>
            </div>
          </div>
        </section>
      </div>
    </main>

    <section class="info-grid" id="controls">
      <div class="info-cell">
        <h3>Desktop Controls</h3>
        <ul class="info-list">
          <li><b>Left-drag pet</b> — move or drop onto window/taskbar</li>
          <li><b>Hover back &amp; forth</b> — pet for hearts</li>
          <li><b>Double-click pet</b> — trigger zoomies</li>
          <li><b>Middle-click pet</b> — quick-toss a pixel toy</li>
          <li><b>Drag &amp; fling toy</b> — bounce, bat &amp; fetch loop</li>
          <li><b>Right-click</b> — Toys, Actions, Size, Hide from Screen Share</li>
        </ul>
      </div>
      <div class="info-cell">
        <h3>Open .petpal Format</h3>
        <p>
          Every pet is a tiny stored-only ZIP (<code>manifest.json</code> + <code>atlas.png</code>),
          or a shareable PNG Trading Card with an embedded <code>pPAL</code> chunk. Drop either straight
          onto <code>petpal.exe</code> — zero accounts, zero paywalls, zero cloud lock-in.
        </p>
      </div>
      <div class="info-cell">
        <h3>Built Open Source</h3>
        <p>
          Pure Rust Win32 runner + zero-dependency browser Studio under GNU AGPL-3.0 (free to modify
          anywhere, stays open source forever). Like having a tiny pixel buddy on your taskbar? Give the repo a star!
        </p>
        <div style="display:flex; flex-wrap:wrap; gap:8px; margin-top:4px;">
          <a class="pill-cta mint" href="${REPO_URL}" target="_blank" rel="noopener noreferrer">★ Star acalexanderac/pet-pals</a>
          <a class="pill-cta outline" href="${RELEASES_URL}" target="_blank" rel="noopener noreferrer">Releases</a>
        </div>
      </div>
    </section>

    <footer class="foot-bar">
      <span>PET PALS · GNU AGPL-3.0 · ZERO TELEMETRY</span>
      <span>100% LOCAL STUDIO · RUST WIN32 RUNNER (~2.3 MB RAM)</span>
    </footer>
  </div>
`;

const preview = new PreviewSandbox(document.querySelector<HTMLCanvasElement>('#preview-canvas')!);
const sheetCanvas = document.querySelector<HTMLCanvasElement>('#sheet-canvas')!;
const sheetCtx = sheetCanvas.getContext('2d')!;
const photoCanvas = document.querySelector<HTMLCanvasElement>('#photo-canvas')!;
const photoCtx = photoCanvas.getContext('2d')!;
const exportStatus = document.querySelector<HTMLDivElement>('#export-status')!;

function setStatus(msg: string, isErr = false) {
  exportStatus.textContent = msg;
  exportStatus.className = isErr ? 'status-toast err' : 'status-toast';
}

function renderPhotoCanvas() {
  if (!activePhoto) return;
  const W = photoCanvas.width;
  const H = photoCanvas.height;
  photoCtx.fillStyle = '#151619';
  photoCtx.fillRect(0, 0, W, H);

  const fit = Math.max(W / activePhoto.width, H / activePhoto.height) * photoZoom;
  const dw = activePhoto.width * fit;
  const dh = activePhoto.height * fit;
  const dx = (W - dw) / 2 + photoOffsetX;
  const dy = (H - dh) / 2 + photoOffsetY;
  photoCtx.drawImage(activePhoto, dx, dy, dw, dh);

  // Pet reticle guide overlay (matches wider 0.44 extraction ellipse)
  photoCtx.save();
  photoCtx.strokeStyle = 'rgba(166, 178, 139, 0.85)';
  photoCtx.lineWidth = 2;
  photoCtx.setLineDash([6, 4]);
  photoCtx.beginPath();
  photoCtx.ellipse(W / 2, H / 2, W * 0.44, H * 0.44, 0, 0, Math.PI * 2);
  photoCtx.stroke();
  photoCtx.restore();
}

function getCleanPhotoCanvas(): HTMLCanvasElement {
  const clean = document.createElement('canvas');
  clean.width = photoCanvas.width;
  clean.height = photoCanvas.height;
  if (!activePhoto) return clean;
  const c = clean.getContext('2d')!;
  const fit = Math.max(clean.width / activePhoto.width, clean.height / activePhoto.height) * photoZoom;
  const dw = activePhoto.width * fit;
  const dh = activePhoto.height * fit;
  c.drawImage(activePhoto, (clean.width - dw) / 2 + photoOffsetX, (clean.height - dh) / 2 + photoOffsetY, dw, dh);
  return clean;
}

function renderDetectedSwatches(swatches: string[]) {
  const wrap = document.querySelector<HTMLDivElement>('#detected-swatches')!;
  wrap.innerHTML = '';
  if (swatches.length === 0) return;
  const lbl = document.createElement('span');
  lbl.style.fontFamily = 'var(--mono)';
  lbl.style.fontSize = '10px';
  lbl.style.color = 'var(--muted)';
  lbl.textContent = 'Detected:';
  wrap.appendChild(lbl);
  for (const hex of swatches) {
    const btn = document.createElement('button');
    btn.className = 'role-chip';
    btn.title = `Assign ${hex} to selected role`;
    btn.innerHTML = `<span class="swatch-dot" style="background:${hex}"></span>${hex}`;
    btn.addEventListener('click', () => {
      recipe[activeSampleRole] = hex;
      syncAll();
      renderPatternThumbs();
      setStatus(`Assigned ${hex} to ${activeSampleRole.replace('Hex', '')}`);
    });
    wrap.appendChild(btn);
  }
}

function runOfflinePhotoExtract() {
  if (!activePhoto) return;
  const clean = getCleanPhotoCanvas();
  const res = extractPetPaletteFromCanvas(clean, excludedBgColors);
  recipe.primaryHex = res.primaryHex;
  recipe.secondaryHex = res.secondaryHex;
  recipe.markingHex = res.markingHex;
  suggestedPatterns = res.suggestedPatterns;
  recipe.pattern = res.suggestedPatterns[0];
  syncAll();
  renderDetectedSwatches(res.swatches);
  renderPatternThumbs();
  preview.triggerRevealBounce();
  setStatus('Extracted palette offline (0 bytes uploaded). Click a thumbnail or swatch to refine!');
}

function renderPatternThumbs() {
  const wrap = document.querySelector<HTMLDivElement>('#pattern-thumbs')!;
  wrap.innerHTML = '';
  for (const pat of suggestedPatterns) {
    const btn = document.createElement('button');
    btn.className = `pattern-thumb ${recipe.pattern === pat ? 'active' : ''}`;
    const c = document.createElement('canvas');
    c.width = 48;
    c.height = 48;
    const tmp = bakePet({ ...recipe, pattern: pat });
    const ctx = c.getContext('2d')!;
    const img = ctx.createImageData(48, 48);
    for (let y = 0; y < 48; y++) {
      for (let x = 0; x < 48; x++) {
        const si = (y * tmp.width + x) * 4;
        const di = (y * 48 + x) * 4;
        img.data[di] = tmp.rgba[si];
        img.data[di + 1] = tmp.rgba[si + 1];
        img.data[di + 2] = tmp.rgba[si + 2];
        img.data[di + 3] = tmp.rgba[si + 3];
      }
    }
    ctx.putImageData(img, 0, 0);
    btn.appendChild(c);
    const lbl = document.createElement('span');
    lbl.textContent = pat.replace('_', ' ');
    btn.appendChild(lbl);
    btn.addEventListener('click', () => {
      recipe.pattern = pat;
      syncAll();
      renderPatternThumbs();
    });
    wrap.appendChild(btn);
  }
}

function syncAll() {
  baked = bakePet(recipe);
  preview.setBaked(baked);
  sheetCtx.putImageData(new ImageData(new Uint8ClampedArray(baked.rgba), baked.width, baked.height), 0, 0);

  const badge = document.querySelector<HTMLSpanElement>('#lint-badge')!;
  badge.textContent = baked.lint.ok
    ? `${baked.lint.nonEmptyFrames}/20 frames · ${baked.lint.uniqueColors} colors · crisp alpha`
    : `Lint warnings: ${baked.lint.warnings.join(', ')}`;

  // Sync form controls
  (document.querySelector<HTMLInputElement>('#inp-name')!).value = recipe.name;
  (document.querySelector<HTMLSelectElement>('#sel-personality')!).value = recipe.personality;
  (document.querySelector<HTMLInputElement>('#col-primary')!).value = recipe.primaryHex;
  (document.querySelector<HTMLInputElement>('#col-secondary')!).value = recipe.secondaryHex;
  (document.querySelector<HTMLInputElement>('#col-marking')!).value = recipe.markingHex;
  (document.querySelector<HTMLInputElement>('#col-eye')!).value = recipe.eyeHex;
  (document.querySelector<HTMLInputElement>('#col-collar')!).value = recipe.collarHex;

  // Sync role dots
  const roles: SampleRole[] = ['primaryHex', 'secondaryHex', 'markingHex', 'eyeHex', 'collarHex'];
  for (const r of roles) {
    const dot = document.querySelector<HTMLSpanElement>(`#dot-${r}`);
    if (dot) dot.style.background = recipe[r];
  }

  const markGroup = (id: string, val: string) => {
    document.querySelectorAll<HTMLButtonElement>(`#${id} .seg-btn`).forEach((b) => {
      b.classList.toggle('active', b.dataset.val === val);
    });
  };
  markGroup('seg-species', recipe.species);
  markGroup('seg-pattern', recipe.pattern);
  markGroup('seg-accessory', recipe.accessory);

  document.querySelector<HTMLSpanElement>('#ex-count')!.textContent = String(excludedBgColors.length);
}

// --- Bind Controls ---
function bindSeg<T extends string>(id: string, onPick: (val: T) => void) {
  document.querySelectorAll<HTMLButtonElement>(`#${id} .seg-btn`).forEach((b) => {
    b.addEventListener('click', () => {
      onPick(b.dataset.val as T);
      syncAll();
      if (activePhoto) renderPatternThumbs();
    });
  });
}

bindSeg<SpeciesId>('seg-species', (v) => {
  recipe.species = v;
});
bindSeg<PatternId>('seg-pattern', (v) => (recipe.pattern = v));
bindSeg<AccessoryId>('seg-accessory', (v) => (recipe.accessory = v));

document.querySelector<HTMLInputElement>('#inp-name')!.addEventListener('input', (e) => {
  recipe.name = (e.target as HTMLInputElement).value;
  syncAll();
});

document.querySelector<HTMLSelectElement>('#sel-personality')!.addEventListener('change', (e) => {
  recipe.personality = (e.target as HTMLSelectElement).value as PersonalityPreset;
  syncAll();
});

const colorBindings: Array<[string, SampleRole]> = [
  ['#col-primary', 'primaryHex'],
  ['#col-secondary', 'secondaryHex'],
  ['#col-marking', 'markingHex'],
  ['#col-eye', 'eyeHex'],
  ['#col-collar', 'collarHex'],
];
for (const [sel, key] of colorBindings) {
  document.querySelector<HTMLInputElement>(sel)!.addEventListener('input', (e) => {
    recipe[key] = (e.target as HTMLInputElement).value;
    syncAll();
    if (activePhoto) renderPatternThumbs();
  });
}

// Presets Gallery (live baked pixel thumbnails + 1-click .petpal download!)
let activePresetId: string | null = 'mochi';
let activePresetFilter: 'all' | PresetCategory = 'all';
const presetGalleryEl = document.querySelector<HTMLDivElement>('#preset-gallery')!;
const presetTmpCanvas = document.createElement('canvas');
presetTmpCanvas.width = CELL_W;
presetTmpCanvas.height = CELL_H;
const presetTmpCtx = presetTmpCanvas.getContext('2d')!;

function selectPreset(presetId: string) {
  const found = PET_PRESETS.find((p) => p.id === presetId);
  if (!found) return;
  activePresetId = found.id;
  recipe = { ...found.recipe };
  syncAll();
  preview.triggerRevealBounce();
  document.querySelectorAll<HTMLButtonElement>('#hero-pet-tabs .hero-pet-tab').forEach((b) => {
    b.classList.toggle('active', b.dataset.preset === found.id);
  });
  presetGalleryEl.querySelectorAll<HTMLElement>('.preset-card').forEach((card) => {
    card.classList.toggle('active', card.dataset.presetId === found.id);
  });
}

async function downloadPresetPetPal(preset: PetPreset) {
  try {
    const presetBaked = bakePet(preset.recipe);
    const bytes = await buildPetPalBytes(presetBaked);
    const fname = `${safeSlug(preset.recipe.name)}-${preset.id}.petpal`;
    triggerDownload(bytes, fname, 'application/octet-stream');
    setStatus(`Downloaded ${fname} (${(bytes.length / 1024).toFixed(1)} KB) — drag onto petpal.exe!`);
  } catch (err) {
    setStatus(String(err), true);
  }
}

function renderPresetGallery() {
  presetGalleryEl.innerHTML = '';
  const visible =
    activePresetFilter === 'all'
      ? PET_PRESETS
      : PET_PRESETS.filter((p) => p.category === activePresetFilter);

  for (const preset of visible) {
    const card = document.createElement('div');
    card.className = `preset-card${preset.id === activePresetId ? ' active' : ''}`;
    card.dataset.presetId = preset.id;
    card.setAttribute('role', 'button');
    card.tabIndex = 0;

    const thumb = document.createElement('canvas');
    thumb.width = CELL_W * 2;
    thumb.height = CELL_H * 2;
    const tctx = thumb.getContext('2d')!;
    tctx.imageSmoothingEnabled = false;

    const presetBaked = bakePet(preset.recipe);
    const imgData = presetTmpCtx.createImageData(CELL_W, CELL_H);
    for (let y = 0; y < CELL_H; y++) {
      const srcOff = y * presetBaked.width * 4;
      imgData.data.set(presetBaked.rgba.subarray(srcOff, srcOff + CELL_W * 4), y * CELL_W * 4);
    }
    presetTmpCtx.putImageData(imgData, 0, 0);
    tctx.drawImage(presetTmpCanvas, 0, 0, CELL_W, CELL_H, 0, 0, thumb.width, thumb.height);

    const meta = document.createElement('div');
    meta.className = 'preset-meta';
    const title = document.createElement('strong');
    title.textContent = preset.label;
    const sub = document.createElement('span');
    sub.textContent = preset.subtitle;
    meta.append(title, sub);

    const dlBtn = document.createElement('button');
    dlBtn.type = 'button';
    dlBtn.className = 'preset-dl-btn';
    dlBtn.textContent = '↓ .petpal';
    dlBtn.title = `Download ${preset.label} (${preset.subtitle}) as .petpal`;
    dlBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      selectPreset(preset.id);
      void downloadPresetPetPal(preset);
    });

    card.append(thumb, meta, dlBtn);
    card.addEventListener('click', () => selectPreset(preset.id));
    card.addEventListener('keydown', (e) => {
      if (e.target !== card) return;
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        selectPreset(preset.id);
      }
    });
    presetGalleryEl.appendChild(card);
  }
}

document.querySelectorAll<HTMLButtonElement>('#preset-filters .seg-btn').forEach((btn) => {
  btn.addEventListener('click', () => {
    activePresetFilter = btn.dataset.cat as 'all' | PresetCategory;
    document.querySelectorAll('#preset-filters .seg-btn').forEach((b) => b.classList.remove('active'));
    btn.classList.add('active');
    renderPresetGallery();
  });
});

renderPresetGallery();

// Photo upload & interactive reticle / eyedropper
const photoInput = document.querySelector<HTMLInputElement>('#photo-input')!;
const photoZone = document.querySelector<HTMLDivElement>('#photo-zone')!;
const photoPlaceholder = document.querySelector<HTMLDivElement>('#photo-placeholder')!;
const photoControls = document.querySelector<HTMLDivElement>('#photo-controls')!;
const clearPhotoBtn = document.querySelector<HTMLButtonElement>('#btn-clear-photo')!;

function loadPhotoFile(file: File) {
  const url = URL.createObjectURL(file);
  const img = new Image();
  img.onload = () => {
    URL.revokeObjectURL(url);
    activePhoto = img;
    photoOffsetX = 0;
    photoOffsetY = 0;
    photoZoom = 1.0;
    excludedBgColors = [];
    photoZone.classList.add('has-photo');
    photoPlaceholder.style.display = 'none';
    photoCanvas.style.display = 'block';
    photoControls.style.display = 'block';
    clearPhotoBtn.style.display = 'inline-block';
    renderPhotoCanvas();
    runOfflinePhotoExtract();
  };
  img.src = url;
}

photoZone.addEventListener('click', () => {
  if (!activePhoto) photoInput.click();
});
photoInput.addEventListener('change', () => {
  const f = photoInput.files?.[0];
  if (f) loadPhotoFile(f);
  photoInput.value = '';
});
photoZone.addEventListener('dragover', (e) => {
  e.preventDefault();
});
photoZone.addEventListener('drop', (e) => {
  e.preventDefault();
  const f = e.dataTransfer?.files?.[0];
  if (f && f.type.startsWith('image/')) loadPhotoFile(f);
});

clearPhotoBtn.addEventListener('click', (e) => {
  e.stopPropagation();
  activePhoto = null;
  excludedBgColors = [];
  photoZone.classList.remove('has-photo');
  photoPlaceholder.style.display = 'block';
  photoCanvas.style.display = 'none';
  photoControls.style.display = 'none';
  clearPhotoBtn.style.display = 'none';
});

document.querySelector('#btn-reextract')!.addEventListener('click', runOfflinePhotoExtract);
document.querySelector('#btn-zoom-in')!.addEventListener('click', () => {
  photoZoom = Math.min(3, photoZoom + 0.2);
  renderPhotoCanvas();
  runOfflinePhotoExtract();
});
document.querySelector('#btn-zoom-out')!.addEventListener('click', () => {
  photoZoom = Math.max(0.6, photoZoom - 0.2);
  renderPhotoCanvas();
  runOfflinePhotoExtract();
});
document.querySelector('#btn-clear-ex')!.addEventListener('click', () => {
  excludedBgColors = [];
  runOfflinePhotoExtract();
});

document.querySelectorAll<HTMLButtonElement>('#role-chips .role-chip').forEach((btn) => {
  btn.addEventListener('click', () => {
    activeSampleRole = btn.dataset.role as SampleRole;
    document.querySelectorAll('#role-chips .role-chip').forEach((b) => b.classList.remove('active'));
    btn.classList.add('active');
  });
});

let photoDragStart: { x: number; y: number; ox: number; oy: number; moved: boolean } | null = null;
let suppressNextPhotoClick = false;

photoCanvas.addEventListener('mousedown', (e) => {
  if (!activePhoto || e.button !== 0) return;
  photoDragStart = { x: e.clientX, y: e.clientY, ox: photoOffsetX, oy: photoOffsetY, moved: false };
});

window.addEventListener('mousemove', (e) => {
  if (!photoDragStart || !activePhoto) return;
  const dx = e.clientX - photoDragStart.x;
  const dy = e.clientY - photoDragStart.y;
  if (Math.hypot(dx, dy) > 4) {
    photoDragStart.moved = true;
    photoOffsetX = photoDragStart.ox + dx;
    photoOffsetY = photoDragStart.oy + dy;
    renderPhotoCanvas();
  }
});

window.addEventListener('mouseup', () => {
  if (!photoDragStart) return;
  const wasDrag = photoDragStart.moved;
  photoDragStart = null;
  if (wasDrag) {
    suppressNextPhotoClick = true;
    runOfflinePhotoExtract();
  }
});

photoCanvas.addEventListener('click', (e) => {
  if (!activePhoto) return;
  if (suppressNextPhotoClick) {
    suppressNextPhotoClick = false;
    return;
  }
  const rect = photoCanvas.getBoundingClientRect();
  const x = ((e.clientX - rect.left) / rect.width) * photoCanvas.width;
  const y = ((e.clientY - rect.top) / rect.height) * photoCanvas.height;
  const clean = getCleanPhotoCanvas();
  const rgb = sampleMedian5x5(clean, x, y);
  recipe[activeSampleRole] = rgbToHex(rgb);
  syncAll();
  renderPatternThumbs();
  setStatus(`Sampled ${recipe[activeSampleRole]} into ${activeSampleRole.replace('Hex', '')}`);
});

photoCanvas.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  if (!activePhoto) return;
  const rect = photoCanvas.getBoundingClientRect();
  const x = ((e.clientX - rect.left) / rect.width) * photoCanvas.width;
  const y = ((e.clientY - rect.top) / rect.height) * photoCanvas.height;
  const clean = getCleanPhotoCanvas();
  const rgb = sampleMedian5x5(clean, x, y);
  excludedBgColors.push(rgb);
  runOfflinePhotoExtract();
  setStatus(`Excluded background color ${rgbToHex(rgb)} & re-extracted!`);
});

// Preview toolbar
document.querySelectorAll<HTMLButtonElement>('#seg-action .seg-btn').forEach((btn) => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('#seg-action .seg-btn').forEach((b) => b.classList.remove('active'));
    btn.classList.add('active');
    preview.setActionMode(btn.dataset.act as ActionKind | 'auto');
  });
});

let darkMode = true;
document.querySelector<HTMLButtonElement>('#btn-theme')!.addEventListener('click', (e) => {
  darkMode = !darkMode;
  preview.setDarkTheme(darkMode);
  const btn = e.currentTarget as HTMLButtonElement;
  btn.textContent = darkMode ? 'Dark UI' : 'Light UI';
  btn.classList.toggle('active', darkMode);
});

let haloOn = false;
document.querySelector<HTMLButtonElement>('#btn-halo')!.addEventListener('click', (e) => {
  haloOn = !haloOn;
  preview.setHalo(haloOn);
  (e.currentTarget as HTMLButtonElement).classList.toggle('active', haloOn);
});

document.querySelectorAll<HTMLButtonElement>('[data-scale]').forEach((btn) => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('[data-scale]').forEach((b) => b.classList.remove('active'));
    btn.classList.add('active');
    preview.setScale(Number(btn.dataset.scale));
  });
});

// Exports
function safeSlug(name: string): string {
  return (name.trim().toLowerCase().replace(/[^a-z0-9_-]+/g, '-') || 'petpal').slice(0, 32);
}

document.querySelector('#btn-dl-petpal')!.addEventListener('click', async () => {
  try {
    const bytes = await buildPetPalBytes(baked);
    const fname = `${safeSlug(recipe.name)}.petpal`;
    triggerDownload(bytes, fname, 'application/octet-stream');
    setStatus(`Exported ${fname} (${(bytes.length / 1024).toFixed(1)} KB) — drag onto petpal.exe!`);
  } catch (err) {
    setStatus(String(err), true);
  }
});

document.querySelector('#btn-dl-card')!.addEventListener('click', async () => {
  try {
    const bytes = await buildTradingCardPng(baked, recipe);
    const fname = `${safeSlug(recipe.name)}-card.png`;
    triggerDownload(bytes, fname, 'image/png');
    setStatus(`Exported Pet Card ${fname} (${(bytes.length / 1024).toFixed(1)} KB) — share or drag onto petpal.exe!`);
  } catch (err) {
    setStatus(String(err), true);
  }
});

document.querySelector('#btn-dl-atlas')!.addEventListener('click', async () => {
  try {
    const bytes = await rgbaToPngBytes(baked.rgba, baked.width, baked.height);
    triggerDownload(bytes, `${safeSlug(recipe.name)}-atlas-288x240.png`, 'image/png');
    setStatus('Exported 1× 288×240 PNG sprite sheet.');
  } catch (err) {
    setStatus(String(err), true);
  }
});

document.querySelector('#btn-copy-link')!.addEventListener('click', async () => {
  const hash = encodeRecipeToHash(recipe);
  window.history.replaceState(null, '', hash);
  const full = window.location.href;
  try {
    await navigator.clipboard.writeText(full);
    setStatus('Copied zero-backend share link to clipboard!');
  } catch {
    setStatus(`URL updated with share hash (${hash.slice(0, 28)}...)`);
  }
});

// Optional BYO AI Mode A
const aiProviderSel = document.querySelector<HTMLSelectElement>('#ai-provider')!;
const aiModelInp = document.querySelector<HTMLInputElement>('#ai-model')!;
const aiKeyInp = document.querySelector<HTMLInputElement>('#ai-key')!;
const aiStatus = document.querySelector<HTMLDivElement>('#ai-status')!;

aiProviderSel.addEventListener('change', () => {
  aiModelInp.value = DEFAULT_MODELS[aiProviderSel.value as AiProviderId];
});

document.querySelector('#btn-ai-match')!.addEventListener('click', async () => {
  if (!activePhoto) {
    aiStatus.textContent = 'Drop a pet photo in section 1 first!';
    aiStatus.className = 'status-toast err';
    return;
  }
  aiStatus.textContent = 'Analyzing photo with your BYO provider...';
  aiStatus.className = 'status-toast';
  try {
    const clean = getCleanPhotoCanvas();
    const dataUrl = clean.toDataURL('image/jpeg', 0.85);
    const patch = await matchPetWithByoAi({
      provider: aiProviderSel.value as AiProviderId,
      apiKey: aiKeyInp.value,
      model: aiModelInp.value.trim() || DEFAULT_MODELS[aiProviderSel.value as AiProviderId],
      photoDataUrl: dataUrl,
    });
    recipe = { ...recipe, ...patch };
    syncAll();
    preview.triggerRevealBounce();
    aiStatus.textContent = `Matched via ${aiProviderSel.value}! Baked cleanly onto crisp 48×48 rig.`;
  } catch (err) {
    aiStatus.textContent = err instanceof Error ? err.message : String(err);
    aiStatus.className = 'status-toast err';
  }
});

// Import .petpal / Pet Card / custom 288x240 PNG sheet
const importInput = document.querySelector<HTMLInputElement>('#import-input')!;
document.querySelector('#btn-import-file')!.addEventListener('click', () => importInput.click());
importInput.addEventListener('change', async () => {
  const file = importInput.files?.[0];
  importInput.value = '';
  if (!file) return;
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const extracted = tryExtractRecipeFromBytes(bytes);
    if (extracted) {
      recipe = { ...DEFAULT_RECIPE, ...extracted };
      syncAll();
      preview.triggerRevealBounce();
      setStatus(`Loaded editable recipe for "${recipe.name}" from ${file.name}!`);
      return;
    }
    // Otherwise check if it's a custom 288x240 PNG sprite sheet and wrap it into a .petpal!
    if (file.type === 'image/png') {
      const zip = await buildCustomSheetPetPal(file.name.replace(/\.png$/i, ''), bytes, recipe.personality);
      triggerDownload(zip, `${safeSlug(file.name.replace(/\.png$/i, ''))}.petpal`, 'application/octet-stream');
      setStatus(`Wrapped custom PNG sheet into a .petpal bundle (${(zip.length / 1024).toFixed(1)} KB)!`);
    } else {
      setStatus('File did not contain an editable Studio recipe.', true);
    }
  } catch (err) {
    setStatus(String(err), true);
  }
});

// Live animated hero mascot tile (always mirrors the active Studio pet!)
const heroCanvas = document.querySelector<HTMLCanvasElement>('#hero-canvas')!;
const heroCtx = heroCanvas.getContext('2d')!;
const heroTile = document.querySelector<HTMLDivElement>('#hero-mascot-tile')!;
const heroPetName = document.querySelector<HTMLSpanElement>('#hero-pet-name')!;
const heroPetState = document.querySelector<HTMLSpanElement>('#hero-pet-state')!;

const HERO_ACTIONS: ActionKind[] = ['sit', 'play', 'zoomin', 'idle'];
let heroActionIdx = 0;
let heroFrameStep = 0;
let heroLastMs = 0;
const heroCellTmp = document.createElement('canvas');
heroCellTmp.width = 48;
heroCellTmp.height = 48;
const heroCellCtx = heroCellTmp.getContext('2d')!;

heroTile.addEventListener('click', () => {
  heroActionIdx = (heroActionIdx + 1) % HERO_ACTIONS.length;
  heroFrameStep = 0;
  heroLastMs = 0;
  heroPetState.textContent = HERO_ACTIONS[heroActionIdx].toUpperCase();
});

document.querySelectorAll<HTMLButtonElement>('#hero-pet-tabs .hero-pet-tab').forEach((btn) => {
  btn.addEventListener('click', () => {
    if (btn.dataset.preset) selectPreset(btn.dataset.preset);
  });
});

function renderHeroFrame(now: number) {
  const actKey = HERO_ACTIONS[heroActionIdx];
  const spec = baked.manifest.actions[actKey] ?? baked.manifest.actions.sit;
  const ms = Array.isArray(spec.ms) ? spec.ms[heroFrameStep % spec.ms.length] : spec.ms;
  if (now - heroLastMs >= ms) {
    heroLastMs = now;
    heroFrameStep = (heroFrameStep + 1) % spec.frames.length;
  }

  const frameIdx = spec.frames[heroFrameStep % spec.frames.length];
  const cols = baked.manifest.sprite.columns;
  const col = frameIdx % cols;
  const row = Math.floor(frameIdx / cols);
  const cw = baked.manifest.sprite.cell[0];
  const ch = baked.manifest.sprite.cell[1];

  const imgData = heroCellCtx.createImageData(cw, ch);
  for (let y = 0; y < ch; y++) {
    const srcOff = ((row * ch + y) * baked.width + col * cw) * 4;
    imgData.data.set(baked.rgba.subarray(srcOff, srcOff + cw * 4), y * cw * 4);
  }
  heroCellCtx.putImageData(imgData, 0, 0);

  heroCtx.clearRect(0, 0, heroCanvas.width, heroCanvas.height);
  heroCtx.imageSmoothingEnabled = false;
  const gallopHop = actKey === 'zoomin' ? [0, -3, -1, 0][heroFrameStep % 4] * 5 : 0;
  heroCtx.drawImage(heroCellTmp, 0, 0, cw, ch, 0, gallopHop, heroCanvas.width, heroCanvas.height);
  heroPetName.textContent = (recipe.name || 'MOCHI').toUpperCase();

  requestAnimationFrame(renderHeroFrame);
}

syncAll();
requestAnimationFrame(renderHeroFrame);
