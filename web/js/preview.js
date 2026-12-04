// preview.js — canvas preview engine: draws one composited frame for time t,
// keeps media elements in sync during play and scrub.

import { drawOrder, clipEnd, popCurve, easeOutCubic, projectDuration } from './model.js';

const FONTS = {
  sans: `"Inter", system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`,
  serif: `Georgia, "Times New Roman", serif`,
  mono: `"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`,
};

export class PreviewEngine {
  constructor(canvas, project, media) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.project = project;
    this.media = media;
    this.t = 0;
    this.playing = false;
    this.playStartPerf = 0;
    this.playStartT = 0;
    this.dirty = true;
    this.onTime = null;
    this.onPlayState = null;
    this.audioRig = null; // set by exporter: {ctx, dest} once WebAudio captures
    this.onDraw = null;

    const loop = () => {
      if (this.playing) {
        const now = performance.now();
        let t = this.playStartT + (now - this.playStartPerf) / 1000;
        const dur = this.duration();
        if (t >= dur) { t = dur; this.pause(); this.t = t; this.onTime && this.onTime(t); }
        this.t = t;
        this.syncMedia(true);
        this.dirty = true;
        this.onTime && this.onTime(t);
      } else {
        this.syncMedia(false);
      }
      if (this.dirty) {
        this.drawFrame(this.t);
        this.dirty = false;
      }
      requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  }

  duration() { return Math.max(0.04, projectDuration(this.project)); }

  syncToProject() {
    if (this.canvas.width !== this.project.meta.width || this.canvas.height !== this.project.meta.height) {
      this.canvas.width = this.project.meta.width;
      this.canvas.height = this.project.meta.height;
    }
    this.dirty = true;
  }

  play() {
    if (this.playing) return;
    if (this.t >= this.duration() - 0.001) this.t = 0;
    this.playing = true;
    this.playStartPerf = performance.now();
    this.playStartT = this.t;
    this.onPlayState && this.onPlayState(true);
  }

  pause() {
    this.playing = false;
    this.pauseAllMedia();
    this.onPlayState && this.onPlayState(false);
  }

  toggle() { this.playing ? this.pause() : this.play(); }

  seek(t) {
    const dur = this.duration();
    this.t = Math.max(0, Math.min(dur, t));
    this.playStartPerf = performance.now();
    this.playStartT = this.t;
    this.dirty = true;
    this.onTime && this.onTime(this.t);
  }

  pauseAllMedia() {
    for (const item of this.media.items.values()) {
      if (item.el && item.el.pause) { try { item.el.pause(); } catch { /* noop */ } }
    }
  }

  // Keep the element of every active media clip aligned with the clock.
  syncMedia(playing) {
    const t = this.t;
    const active = new Set();
    for (const { track, clip } of drawOrder(this.project, t)) {
      const item = clip.src ? this.media.get(clip.src.mediaId) : null;
      if (!item || !item.el || item.kind === 'image') continue;
      const el = item.el;
      const desired = clip.inPoint + (t - clip.start);
      active.add(item.id);
      const vol = (clip.muted || track.muted) ? 0 : clip.volume;
      el.volume = Math.max(0, Math.min(1, vol));
      if (playing) {
        if (el.paused && el.readyState >= 2) { el.play().catch(() => {}); }
        if (Math.abs(el.currentTime - desired) > 0.34) { try { el.currentTime = desired; } catch { /* noop */ } }
      } else {
        if (!el.paused) el.pause();
        if (Math.abs(el.currentTime - desired) > 0.04 && isFinite(desired)) {
          try { el.currentTime = desired; } catch { /* noop */ }
          el.onseeked = () => { el.onseeked = null; this.dirty = true; };
        }
      }
    }
    for (const item of this.media.items.values()) {
      if (active.has(item.id)) continue;
      if (item.el && item.el.pause && !item.el.paused) item.el.pause();
    }
  }

  // Animation factors at local progress p (0..1) for in, q for out.
  animAt(clip, t) {
    const local = t - clip.start;
    const end = clip.duration;
    const dur = Math.max(0.01, clip.animDur);
    let alpha = 1, scale = clip.scale, dx = 0, dy = 0;
    const inAnim = clip.inAnim || 'none';
    const outAnim = clip.outAnim || 'none';
    if (inAnim !== 'none' && local < dur) {
      const p = easeOutCubic(Math.max(0, local / dur));
      switch (inAnim) {
        case 'fade': alpha *= p; break;
        case 'slide-left': alpha *= p; dx -= (1 - p) * 0.14; break;
        case 'slide-right': alpha *= p; dx += (1 - p) * 0.14; break;
        case 'slide-up': alpha *= p; dy += (1 - p) * 0.14; break;
        case 'zoom': alpha *= Math.min(1, p * 1.4); scale *= 0.55 + 0.45 * p; break;
        case 'pop': scale *= popCurve(Math.max(0, local / dur)); break;
      }
    }
    if (outAnim !== 'none' && end - local < dur) {
      const q = easeOutCubic(Math.max(0, (end - local) / dur));
      if (outAnim === 'fade') alpha *= q;
      if (outAnim === 'fade') scale *= 0.98 + 0.02 * q;
    }
    return { alpha, scale, dx, dy };
  }

  drawFrame(t) {
    const { meta } = this.project;
    const ctx = this.ctx;
    const W = meta.width, H = meta.height;
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, W, H);
    ctx.fillStyle = meta.background || '#000000';
    ctx.fillRect(0, 0, W, H);
    ctx.restore();

    for (const { clip } of drawOrder(this.project, t)) {
      ctx.save();
      this.drawClip(ctx, clip, t, W, H);
      ctx.restore();
    }
    if (this.onDraw) this.onDraw();
  }

  filterString(clip) {
    const fx = clip.fx || {};
    const parts = [];
    if (fx.brightness !== undefined && fx.brightness !== 1) parts.push(`brightness(${fx.brightness})`);
    if (fx.contrast !== undefined && fx.contrast !== 1) parts.push(`contrast(${fx.contrast})`);
    if (fx.saturate !== undefined && fx.saturate !== 1) parts.push(`saturate(${fx.saturate})`);
    if (fx.hue) parts.push(`hue-rotate(${fx.hue}deg)`);
    if (fx.grayscale) parts.push(`grayscale(${fx.grayscale})`);
    if (fx.blur) parts.push(`blur(${fx.blur * (this.project.meta.width / 1920)}px)`);
    return parts.join(' ');
  }

  drawClip(ctx, clip, t, W, H) {
    const anim = this.animAt(clip, t);
    ctx.globalAlpha = Math.max(0, Math.min(1, clip.opacity * anim.alpha));
    const filter = this.filterString(clip);
    if (filter) ctx.filter = filter;
    ctx.translate(W / 2 + (clip.x + anim.dx) * W, H / 2 + (clip.y + anim.dy) * H);
    if (clip.rotation) ctx.rotate((clip.rotation * Math.PI) / 180);

    if (clip.type === 'text') { this.drawText(ctx, clip, W, H); return; }

    const item = clip.src ? this.media.get(clip.src.mediaId) : null;
    if (!item || !item.el || item.missing) {
      if (clip.type !== 'audio') this.drawPlaceholder(ctx, clip, item, W, H);
      return;
    }
    if (clip.type === 'audio') return; // audio contributes no picture
    const el = item.el;
    const nw = el.videoWidth || el.naturalWidth || 0;
    const nh = el.videoHeight || el.naturalHeight || 0;
    if (!nw || !nh) return;
    const s = Math.min(W / nw, H / nh) * anim.scale; // contain-fit, scaled
    const dw = nw * s, dh = nh * s;
    try { ctx.drawImage(el, -dw / 2, -dh / 2, dw, dh); } catch { /* frame not ready */ }
  }

  drawPlaceholder(ctx, clip, item, W, H) {
    const w = Math.min(W * 0.4, 480), h = w * 9 / 16;
    ctx.fillStyle = 'rgba(30, 33, 44, 0.9)';
    ctx.strokeStyle = 'rgba(120,130,160,0.6)';
    ctx.lineWidth = 2;
    ctx.fillRect(-w / 2, -h / 2, w, h);
    ctx.strokeRect(-w / 2, -h / 2, w, h);
    ctx.fillStyle = '#8b93a8';
    ctx.font = `500 ${Math.round(W / 42)}px ${FONTS.sans}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    const label = item && item.name ? item.name : clip.name || 'media';
    ctx.fillText(label.slice(0, 36), 0, 0);
    if (!item) ctx.fillText('(relink by re-adding the media file)', 0, W / 30);
  }

  wrapText(ctx, text, maxW) {
    const lines = [];
    for (const raw of String(text || '').split('\n')) {
      const words = raw.split(/\s+/).filter(Boolean);
      if (!words.length) { lines.push(''); continue; }
      let line = words[0];
      for (let i = 1; i < words.length; i++) {
        const test = `${line} ${words[i]}`;
        if (ctx.measureText(test).width > maxW && line) { lines.push(line); line = words[i]; }
        else line = test;
      }
      lines.push(line);
    }
    return lines;
  }

  drawText(ctx, clip, W, H) {
    const T = clip.text;
    const size = Math.max(6, T.size);
    const family = FONTS[T.family] || FONTS.sans;
    ctx.font = `${T.weight || 700} ${size}px ${family}`;
    if ('letterSpacing' in ctx && T.letterSpacing) ctx.letterSpacing = `${T.letterSpacing}px`;
    ctx.textBaseline = 'top';
    const maxW = (T.width / 100) * W;
    const lines = this.wrapText(ctx, T.content, maxW);
    const lh = size * (T.lineHeight || 1.22);
    const blockH = lines.length * lh;
    let cy = -blockH / 2;
    const widths = lines.map((l) => ctx.measureText(l).width);
    const blockW = Math.max(1, ...widths, size * 0.6);

    if (T.bg) {
      const padX = size * 0.38, padY = size * 0.22;
      ctx.fillStyle = hexAlpha(T.bgColor, T.bgAlpha);
      roundRect(ctx, -blockW / 2 - padX, cy - padY, blockW + padX * 2, blockH + padY * 2, Math.min(14, size * 0.14));
      ctx.fill();
    }
    if (T.shadow) {
      ctx.shadowColor = 'rgba(0,0,0,0.55)';
      ctx.shadowBlur = size * 0.12;
      ctx.shadowOffsetY = size * 0.05;
    }
    lines.forEach((line, i) => {
      let x;
      if (T.align === 'left') x = -blockW / 2;
      else if (T.align === 'right') x = blockW / 2 - widths[i];
      else x = -widths[i] / 2;
      const y = cy + i * lh;
      if (T.stroke > 0) {
        ctx.lineJoin = 'round';
        ctx.strokeStyle = T.strokeColor || '#000';
        ctx.lineWidth = T.stroke;
        ctx.strokeText(line, x, y);
      }
      ctx.fillStyle = T.color;
      ctx.fillText(line, x, y);
    });
    if ('letterSpacing' in ctx) ctx.letterSpacing = '0px';
  }
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

function hexAlpha(hex, alpha) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex || '#000000');
  const n = m ? parseInt(m[1], 16) : 0;
  const r = (n >> 16) & 255, g = (n >> 8) & 255, b = n & 255;
  return `rgba(${r},${g},${b},${Math.max(0, Math.min(1, alpha))})`;
}
