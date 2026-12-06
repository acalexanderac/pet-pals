import { CELL_H, CELL_W } from './rigs';
import type { ActionKind, BakedPet } from './types';

interface SimParticle {
  kind: 'zzz' | 'heart' | 'dust';
  x: number;
  y: number;
  vx: number;
  vy: number;
  age: number;
  life: number;
}

export class PreviewSandbox {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private atlasCanvas: HTMLCanvasElement;
  private atlasCtx: CanvasRenderingContext2D;

  private baked: BakedPet | null = null;
  private darkTheme = true;
  private scale = 3;
  private halo = false;
  private forcedAction: ActionKind | 'auto' = 'auto';

  private action: ActionKind = 'sit';
  private frameStep = 0;
  private pingpongRev = false;
  private lastFrameMs = 0;
  private lastTickMs = 0;
  private nextDecisionMs = 0;
  private lastParticleMs = 0;

  private petX = 160;
  private velX = 0;
  private facingRight = true;
  private zoomDir = 1;
  private strollTargetX: number | null = null;
  private particles: SimParticle[] = [];
  private rafId = 0;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d')!;
    this.atlasCanvas = document.createElement('canvas');
    this.atlasCtx = this.atlasCanvas.getContext('2d')!;

    this.bindEvents();
    this.start();
  }

  setBaked(baked: BakedPet) {
    this.baked = baked;
    this.atlasCanvas.width = baked.width;
    this.atlasCanvas.height = baked.height;
    this.atlasCtx.putImageData(
      new ImageData(new Uint8ClampedArray(baked.rgba), baked.width, baked.height),
      0,
      0,
    );
  }

  setDarkTheme(dark: boolean) {
    this.darkTheme = dark;
  }

  setScale(scale: number) {
    this.scale = scale;
  }

  setHalo(halo: boolean) {
    this.halo = halo;
  }

  setActionMode(mode: ActionKind | 'auto') {
    this.forcedAction = mode;
    this.strollTargetX = null;
    if (mode !== 'auto') {
      this.action = mode;
      this.frameStep = 0;
      this.pingpongRev = false;
      this.lastFrameMs = performance.now();
    } else {
      this.nextDecisionMs = performance.now() + 2500;
    }
  }

  triggerRevealBounce() {
    this.action = 'play';
    this.frameStep = 0;
    this.strollTargetX = null;
    this.nextDecisionMs = performance.now() + 2400;
    this.spawnHeart(this.petX, this.perchY() - 32 * this.scale);
  }

  private perchY(): number {
    return Math.round(this.canvas.height * 0.64);
  }

  private shelfBounds(): [number, number] {
    const pad = 42 + (CELL_W * this.scale) / 2;
    return [pad, Math.max(pad + 10, this.canvas.width - pad)];
  }

  private spawnHeart(x: number, y: number) {
    this.particles.push({
      kind: 'heart',
      x: x + (Math.random() - 0.5) * 20,
      y,
      vx: (Math.random() - 0.5) * 18,
      vy: -32,
      age: 0,
      life: 950,
    });
  }

  private bindEvents() {
    this.canvas.addEventListener('click', (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const x = ((e.clientX - rect.left) / rect.width) * this.canvas.width;
      const y = ((e.clientY - rect.top) / rect.height) * this.canvas.height;
      if (Math.abs(x - this.petX) < CELL_W * this.scale * 0.6 && Math.abs(y - (this.perchY() - 18 * this.scale)) < 48 * this.scale) {
        this.action = 'play';
        this.strollTargetX = null;
        this.frameStep = 0;
        this.nextDecisionMs = performance.now() + 2800;
        this.spawnHeart(this.petX, this.perchY() - 30 * this.scale);
        this.spawnHeart(this.petX + 12, this.perchY() - 24 * this.scale);
      } else {
        // Click anywhere on the mock window border to call your pet over!
        const [minX, maxX] = this.shelfBounds();
        this.strollTargetX = Math.max(minX, Math.min(maxX, x));
        this.facingRight = this.strollTargetX >= this.petX;
        this.action = 'idle';
        this.frameStep = 0;
      }
    });

    this.canvas.addEventListener('dblclick', () => {
      this.strollTargetX = null;
      this.action = 'zoomin';
      this.frameStep = 0;
      this.zoomDir = this.petX > this.canvas.width / 2 ? -1 : 1;
      this.facingRight = this.zoomDir > 0;
      this.nextDecisionMs = performance.now() + 3800;
    });
  }

  private start() {
    const now = performance.now();
    this.lastFrameMs = now;
    this.lastTickMs = now;
    this.nextDecisionMs = now + 3200;
    this.petX = Math.round(this.canvas.width * 0.3);

    const loop = (t: number) => {
      this.step(t);
      this.draw();
      this.rafId = requestAnimationFrame(loop);
    };
    this.rafId = requestAnimationFrame(loop);
  }

  destroy() {
    cancelAnimationFrame(this.rafId);
  }

  private step(now: number) {
    const dtMs = Math.min(100, Math.max(0, now - this.lastTickMs));
    this.lastTickMs = now;
    const dtS = dtMs / 1000;
    if (!this.baked) return;

    const [minX, maxX] = this.shelfBounds();
    this.petX = Math.max(minX, Math.min(maxX, this.petX));

    // Horizontal motion: Zoomies (gallop surge + turnaround skid) or Strolling (ease-out trot)
    if (this.action === 'zoomin') {
      const strideMul = this.frameStep % 4 === 1 ? 1.22 : this.frameStep % 4 === 2 ? 1.08 : 0.86;
      const baseSpeed = 74 * this.scale;
      const desiredVx = this.zoomDir * baseSpeed * strideMul;
      const accel = this.velX * desiredVx < 0 ? 780 * this.scale : 420 * this.scale;
      const maxDv = accel * dtS;
      this.velX += Math.max(-maxDv, Math.min(maxDv, desiredVx - this.velX));
      this.petX += this.velX * dtS;
      if (this.petX <= minX) {
        this.petX = minX;
        this.zoomDir = 1;
        this.velX = Math.min(baseSpeed * 0.35, Math.abs(this.velX) * 0.25);
        this.spawnDust();
        this.spawnDust();
      } else if (this.petX >= maxX) {
        this.petX = maxX;
        this.zoomDir = -1;
        this.velX = -Math.min(baseSpeed * 0.35, Math.abs(this.velX) * 0.25);
        this.spawnDust();
        this.spawnDust();
      }
      this.facingRight = this.zoomDir > 0;
      if (now - this.lastParticleMs > 230) {
        this.lastParticleMs = now;
        this.spawnDust();
      }
    } else if (this.strollTargetX !== null) {
      const diff = this.strollTargetX - this.petX;
      const dist = Math.abs(diff);
      const maxTrot = 42 * this.scale;
      const ease = Math.max(0.32, Math.min(1.0, dist / (24 * this.scale)));
      const desiredVx = Math.sign(diff) * maxTrot * ease;
      const maxDv = 300 * this.scale * dtS;
      this.velX += Math.max(-maxDv, Math.min(maxDv, desiredVx - this.velX));
      const stepPx = Math.abs(this.velX) * dtS;
      if (dist <= Math.max(2.5, stepPx)) {
        this.petX = this.strollTargetX;
        this.velX = 0;
        this.strollTargetX = null;
        this.action = Math.random() < 0.65 ? 'sit' : 'idle';
        this.frameStep = 0;
        this.nextDecisionMs = now + 4500 + Math.random() * 4500;
      } else {
        this.petX = Math.max(minX, Math.min(maxX, this.petX + this.velX * dtS));
        this.facingRight = diff >= 0;
      }
    } else {
      this.velX = 0;
    }

    // Ambient sleep/play particles
    if (this.action === 'sleep' && now - this.lastParticleMs > 1650) {
      this.lastParticleMs = now;
      this.particles.push({
        kind: 'zzz',
        x: this.petX + 12 * this.scale,
        y: this.perchY() - 18 * this.scale,
        vx: 10,
        vy: -22,
        age: 0,
        life: 1500,
      });
    } else if (this.action === 'play' && now - this.lastParticleMs > 950) {
      this.lastParticleMs = now;
      this.spawnHeart(this.petX, this.perchY() - 28 * this.scale);
    }

    // Step particles
    for (const p of this.particles) {
      p.age += dtMs;
      p.x += p.vx * dtS;
      p.y += p.vy * dtS;
    }
    this.particles = this.particles.filter((p) => p.age < p.life);

    // Frame animation clock
    const visualAction: ActionKind = this.strollTargetX !== null ? 'zoomin' : this.action;
    const spec = this.baked.manifest.actions[visualAction];
    const frameMs =
      this.strollTargetX !== null
        ? 145
        : Array.isArray(spec.ms)
          ? (spec.ms[this.frameStep] ?? spec.ms[spec.ms.length - 1] ?? 160)
          : spec.ms;

    if (now - this.lastFrameMs >= frameMs) {
      this.lastFrameMs = now;
      const len = spec.frames.length;
      if (len > 1) {
        if (spec.loop === 'pingpong') {
          if (this.pingpongRev) {
            if (this.frameStep === 0) {
              this.pingpongRev = false;
              this.frameStep = 1;
            } else {
              this.frameStep--;
            }
          } else if (this.frameStep + 1 >= len) {
            this.pingpongRev = true;
            this.frameStep = len - 2;
          } else {
            this.frameStep++;
          }
        } else {
          this.frameStep = (this.frameStep + 1) % len;
        }
      }
    }

    // Autonomous Markov behavior when in `auto` mode
    if (this.forcedAction === 'auto' && this.strollTargetX === null && now >= this.nextDecisionMs) {
      const r = Math.random();
      if (r < 0.36) {
        const span = maxX - minX;
        let tx = minX + span * (0.1 + Math.random() * 0.8);
        if (Math.abs(tx - this.petX) < span * 0.22) {
          tx = this.petX > minX + span / 2 ? minX + span * 0.16 : minX + span * 0.84;
        }
        this.strollTargetX = tx;
        this.facingRight = tx >= this.petX;
        this.action = 'idle';
        this.frameStep = 0;
        this.nextDecisionMs = now + 9000;
      } else if (r < 0.62) {
        this.action = 'sit';
        this.frameStep = 0;
        this.nextDecisionMs = now + 5500 + Math.random() * 4500;
      } else if (r < 0.76) {
        this.action = 'idle';
        this.frameStep = 0;
        this.nextDecisionMs = now + 4000 + Math.random() * 3000;
      } else if (r < 0.88) {
        this.action = 'play';
        this.frameStep = 0;
        this.nextDecisionMs = now + 3200;
      } else if (r < 0.95) {
        this.action = 'zoomin';
        this.frameStep = 0;
        this.zoomDir = this.petX > minX + (maxX - minX) / 2 ? -1 : 1;
        this.facingRight = this.zoomDir > 0;
        this.nextDecisionMs = now + 3200;
      } else {
        this.action = 'sleep';
        this.frameStep = 0;
        this.nextDecisionMs = now + 7000;
      }
    }
  }

  private spawnDust() {
    this.particles.push({
      kind: 'dust',
      x: this.petX - this.zoomDir * 10 * this.scale,
      y: this.perchY() - 3 * this.scale,
      vx: -this.zoomDir * 24,
      vy: -10,
      age: 0,
      life: 280,
    });
  }

  private draw() {
    const ctx = this.ctx;
    const W = this.canvas.width;
    const H = this.canvas.height;
    ctx.imageSmoothingEnabled = false;

    // 1. Desktop background (Dark T3 blueprint grid vs Light desktop)
    ctx.fillStyle = this.darkTheme ? '#131416' : '#eaecf1';
    ctx.fillRect(0, 0, W, H);
    ctx.strokeStyle = this.darkTheme ? 'rgba(255,255,255,0.035)' : 'rgba(15,20,35,0.05)';
    ctx.lineWidth = 1;
    for (let x = 0; x < W; x += 20) {
      ctx.beginPath();
      ctx.moveTo(x + 0.5, 0);
      ctx.lineTo(x + 0.5, H);
      ctx.stroke();
    }
    for (let y = 0; y < H; y += 20) {
      ctx.beginPath();
      ctx.moveTo(0, y + 0.5);
      ctx.lineTo(W, y + 0.5);
      ctx.stroke();
    }

    // 2. Mock app window box (just like the T3 composer!)
    const perchY = this.perchY();
    const wx = 26;
    const ww = W - 52;
    const wh = H - perchY - 18;
    ctx.fillStyle = this.darkTheme ? '#222326' : '#ffffff';
    ctx.fillRect(wx, perchY, ww, wh);
    ctx.strokeStyle = this.darkTheme ? '#868974' : '#c7ccd8';
    ctx.lineWidth = 1.5;
    ctx.strokeRect(wx + 0.5, perchY + 0.5, ww - 1, wh - 1);

    // Subtle mock titlebar / composer hint text
    ctx.fillStyle = this.darkTheme ? '#6d7079' : '#858b99';
    ctx.font = '12px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText(
      'click border to call pet · click pet for hearts · double-click for zoomies',
      wx + 16,
      perchY + 34,
    );

    if (!this.baked) return;

    // 3. Draw current pet frame with integer scaling & paws draped (`sink: 2`) over perchY!
    const visualAction: ActionKind = this.strollTargetX !== null ? 'zoomin' : this.action;
    const spec = this.baked.manifest.actions[visualAction];
    const frameIdx = spec.frames[Math.min(this.frameStep, spec.frames.length - 1)];
    const cols = this.baked.manifest.sprite.columns;
    const sx = (frameIdx % cols) * CELL_W;
    const sy = Math.floor(frameIdx / cols) * CELL_H;
    const flip =
      !this.facingRight &&
      (visualAction === 'zoomin' || visualAction === 'idle' || visualAction === 'play');

    const drawW = CELL_W * this.scale;
    const drawH = CELL_H * this.scale;
    const anchor = this.baked.manifest.anchor;
    const runBobPx =
      this.action === 'zoomin'
        ? [0, -3, -1, 0][this.frameStep % 4]
        : this.strollTargetX !== null
          ? [0, -1, 0, -1][this.frameStep % 4]
          : 0;
    const drawX = Math.round(this.petX - anchor.foot[0] * this.scale);
    const drawY = Math.round(perchY - (anchor.foot[1] - anchor.sink - runBobPx) * this.scale);

    ctx.save();
    if (this.halo) {
      ctx.filter = 'drop-shadow(1px 0 0 rgba(235,238,252,0.55)) drop-shadow(-1px 0 0 rgba(235,238,252,0.55)) drop-shadow(0 -1px 0 rgba(235,238,252,0.55)) drop-shadow(0 1px 0 rgba(235,238,252,0.55))';
    }
    if (flip) {
      ctx.translate(drawX + drawW, drawY);
      ctx.scale(-1, 1);
      ctx.drawImage(this.atlasCanvas, sx, sy, CELL_W, CELL_H, 0, 0, drawW, drawH);
    } else {
      ctx.drawImage(this.atlasCanvas, sx, sy, CELL_W, CELL_H, drawX, drawY, drawW, drawH);
    }
    ctx.restore();

    // 4. Crisp pixel particles
    for (const p of this.particles) {
      const alpha = Math.max(0, 1 - Math.max(0, p.age / p.life - 0.65) / 0.35);
      ctx.save();
      ctx.globalAlpha = alpha;
      const px = Math.round(p.x);
      const py = Math.round(p.y);
      const u = Math.max(2, this.scale);
      if (p.kind === 'heart') {
        ctx.fillStyle = '#ff6e91';
        ctx.fillRect(px - 2 * u, py - u, 2 * u, 2 * u);
        ctx.fillRect(px + u, py - u, 2 * u, 2 * u);
        ctx.fillRect(px - u, py, 3 * u, 2 * u);
        ctx.fillRect(px, py + 2 * u, u, u);
      } else if (p.kind === 'zzz') {
        ctx.fillStyle = '#b9d6ff';
        ctx.font = `bold ${6 * u}px ui-monospace, monospace`;
        ctx.fillText('z', px + Math.sin(p.age * 0.008) * 4, py);
      } else {
        ctx.fillStyle = this.darkTheme ? '#c9c6be' : '#9698a3';
        ctx.fillRect(px, py, 2 * u, 2 * u);
      }
      ctx.restore();
    }
  }
}
