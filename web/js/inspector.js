// inspector.js — the right panel: clip properties or project properties.

import { ANIMS } from './model.js';

export class InspectorView {
  constructor(opts) {
    this.project = opts.project;
    this.media = opts.media;
    this.onProjectChange = opts.onProjectChange || (() => {});
    this.el = document.getElementById('inspector');
    this.titleEl = document.getElementById('inspector-title');
    this.selected = null; // {track, clip}
    this.render = this.render.bind(this);
  }

  setSelection(sel) {
    this.selected = sel;
    this.render();
  }

  refresh() { this.render(); }

  render() {
    if (!this.selected || !this.selected.clip) { this.renderProject(); return; }
    this.renderClip(this.selected.track, this.selected.clip);
  }

  // ─────────────── project panel ───────────────
  renderProject() {
    const meta = this.project.meta;
    this.titleEl.textContent = 'Project';
    this.el.innerHTML = `
      <div class="insp-group"><h5>Canvas</h5>
        <div class="insp-row"><label>Background</label><div class="ctrl">
          <input type="color" data-p="background" value="${meta.background}"></div></div>
        <p class="hint small">Resolution and FPS live in the transport bar under the preview.</p>
      </div>
      <div class="insp-group"><h5>Tracks</h5>
        <p class="hint small">${this.project.tracks.length} tracks · ${this.project.tracks.reduce((n, t) => n + t.clips.length, 0)} clips.</p>
        <p class="hint small">Select a clip to edit it. Nothing selected → you are here.</p>
      </div>
      <div class="insp-group"><h5>Shortcuts</h5>
        <p class="hint small mono">Space play/pause · S split · D duplicate<br>Del remove · ←/→ nudge 1s · Home/End<br>Ctrl+Z undo · Ctrl+Shift+Z redo · Ctrl+S save file</p>
      </div>`;
    this.el.querySelector('[data-p="background"]').addEventListener('input', (e) => {
      this.project.meta.background = e.target.value;
      this.onProjectChange('background');
    });
  }

  // ─────────────── clip panel ───────────────
  renderClip(track, clip) {
    this.titleEl.textContent = `Clip · ${clip.type}`;
    const fx = clip.fx;
    const T = clip.text || {};
    const h = (label, prop, min, max, step, get, set, fmt) => `
      <div class="insp-row"><label>${label}</label><div class="ctrl">
        <input type="range" data-p="${prop}" min="${min}" max="${max}" step="${step}" value="${get()}">
        <span class="val">${fmt ? fmt(get()) : get()}</span>
      </div></div>`;
    const num = (label, prop, get, set, min, max, step) => `
      <div class="insp-row"><label>${label}</label><div class="ctrl">
        <input type="number" data-p="${prop}" value="${get()}" min="${min}" max="${max}" step="${step || 0.1}">
      </div></div>`;

    let html = `
      <div class="insp-group"><h5>Timing</h5>
        ${num('Start (s)', 'start', () => clip.start.toFixed(2), null, 0)}
        ${num('Duration', 'duration', () => clip.duration.toFixed(2), null, 0.1)}
        ${clip.type !== 'text' && clip.type !== 'image' ? num('In point', 'inPoint', () => clip.inPoint.toFixed(2), null, 0) : ''}
        <div class="insp-row"><label>Track</label><div class="ctrl">
          <select data-p="track">
            ${this.project.tracks.map((t) => `<option value="${t.id}" ${t.id === track.id ? 'selected' : ''}>${escapeHtml(t.name)}</option>`).join('')}
          </select>
        </div></div>
      </div>`;

    if (clip.type !== 'audio') {
      html += `
      <div class="insp-group"><h5>Transform</h5>
        ${h('Scale', 'scale', 0.05, 4, 0.01, () => clip.scale, null, (v) => `${(+v).toFixed(2)}x`)}
        ${h('Position X', 'x', -1, 1, 0.005, () => clip.x, null, (v) => (+v).toFixed(2))}
        ${h('Position Y', 'y', -1, 1, 0.005, () => clip.y, null, (v) => (+v).toFixed(2))}
        ${h('Rotation', 'rotation', -180, 180, 1, () => clip.rotation, null, (v) => `${Math.round(v)}°`)}
        ${h('Opacity', 'opacity', 0, 1, 0.01, () => clip.opacity, null, (v) => `${Math.round(v * 100)}%`)}
      </div>`;
    }

    if (clip.type !== 'audio' && clip.type !== 'text') {
      html += `
      <div class="insp-group"><h5>Color</h5>
        ${h('Brightness', 'fx.brightness', 0, 3, 0.01, () => fx.brightness, null, (v) => (+v).toFixed(2))}
        ${h('Contrast', 'fx.contrast', 0, 3, 0.01, () => fx.contrast, null, (v) => (+v).toFixed(2))}
        ${h('Saturation', 'fx.saturate', 0, 3, 0.01, () => fx.saturate, null, (v) => (+v).toFixed(2))}
        ${h('Hue', 'fx.hue', -180, 180, 1, () => fx.hue, null, (v) => `${Math.round(v)}°`)}
        ${h('Blur', 'fx.blur', 0, 30, 0.2, () => fx.blur, null, (v) => (+v).toFixed(1))}
        ${h('Grayscale', 'fx.grayscale', 0, 1, 0.05, () => fx.grayscale, null, (v) => `${Math.round(v * 100)}%`)}
      </div>`;
    }

    if (clip.type === 'text') {
      html += `
      <div class="insp-group"><h5>Text</h5>
        <textarea id="insp-text-content" data-p="text.content" spellcheck="false">${escapeHtml(T.content || '')}</textarea>
        <div class="insp-row"><label>Font</label><div class="ctrl">
          <select data-p="text.family">
            ${['sans', 'serif', 'mono'].map((f) => `<option ${T.family === f ? 'selected' : ''}>${f}</option>`).join('')}
          </select>
          <select data-p="text.weight">
            ${[400, 500, 700, 800, 900].map((w) => `<option ${T.weight === w ? 'selected' : ''}>${w}</option>`).join('')}
          </select>
        </div></div>
        ${h('Size', 'text.size', 12, 320, 1, () => T.size, null, (v) => `${Math.round(v)}px`)}
        ${h('Line height', 'text.lineHeight', 0.9, 2.2, 0.02, () => T.lineHeight, null, (v) => (+v).toFixed(2))}
        ${h('Wrap width', 'text.width', 20, 100, 1, () => T.width, null, (v) => `${Math.round(v)}%`)}
        <div class="insp-row"><label>Align</label><div class="ctrl">
          <select data-p="text.align">${['left', 'center', 'right'].map((a) => `<option ${T.align === a ? 'selected' : ''}>${a}</option>`).join('')}</select>
        </div></div>
        <div class="insp-row"><label>Color</label><div class="ctrl">
          <input type="color" data-p="text.color" value="${T.color}">
          <label class="check-row" style="margin:0"><input type="checkbox" data-p="text.shadow" ${T.shadow ? 'checked' : ''}>shadow</label>
        </div></div>
        <div class="insp-row"><label>Plate</label><div class="ctrl">
          <label class="check-row" style="margin:0"><input type="checkbox" data-p="text.bg" ${T.bg ? 'checked' : ''}>bg</label>
          <input type="color" data-p="text.bgColor" value="${T.bgColor}" ${T.bg ? '' : 'disabled'}>
        </div></div>
        <div class="insp-row"><label>Plate alpha</label><div class="ctrl">
          <input type="range" data-p="text.bgAlpha" min="0" max="1" step="0.05" value="${T.bgAlpha}">
          <span class="val">${Math.round((T.bgAlpha ?? 0.5) * 100)}%</span>
        </div></div>
        <div class="insp-row"><label>Outline</label><div class="ctrl">
          <input type="range" data-p="text.stroke" min="0" max="20" step="1" value="${T.stroke || 0}">
          <input type="color" data-p="text.strokeColor" value="${T.strokeColor || '#000000'}">
        </div></div>
      </div>`;
    }

    html += `
      <div class="insp-group"><h5>Animation</h5>
        <div class="insp-row"><label>Entrance</label><div class="ctrl">
          <select data-p="inAnim">${ANIMS.map((a) => `<option ${clip.inAnim === a ? 'selected' : ''}>${a}</option>`).join('')}</select>
        </div></div>
        <div class="insp-row"><label>Exit</label><div class="ctrl">
          <select data-p="outAnim">${['none', 'fade'].map((a) => `<option ${clip.outAnim === a ? 'selected' : ''}>${a}</option>`).join('')}</select>
        </div></div>
        ${h('Anim time', 'animDur', 0.1, 2, 0.05, () => clip.animDur, null, (v) => `${(+v).toFixed(2)}s`)}
      </div>`;

    if (clip.type !== 'text' && clip.type !== 'image') {
      html += `
      <div class="insp-group"><h5>Audio</h5>
        ${h('Volume', 'volume', 0, 1, 0.01, () => clip.volume, null, (v) => `${Math.round(v * 100)}%`)}
        <label class="check-row"><input type="checkbox" data-p="muted" ${clip.muted ? 'checked' : ''}>Muted</label>
      </div>`;
    }

    this.el.innerHTML = html;
    this.wire(track, clip);
  }

  wire(track, clip) {
    const path = (p) => p.split('.');
    this.el.querySelectorAll('[data-p]').forEach((input) => {
      const [group, key] = path(input.dataset.p);
      const handler = () => {
        let value;
        if (input.type === 'checkbox') value = input.checked;
        else if (input.type === 'range' || input.type === 'number') value = parseFloat(input.value);
        else if (input.type === 'color') value = input.value;
        else value = input.value;
        if (group === 'text') clip.text[key] = value;
        else if (group === 'fx') clip.fx[key] = value;
        else if (group === 'track') { this.moveClipTo(track, clip, value); return; }
        else if (group === 'start') { clip.start = Math.max(0, value); }
        else if (group === 'duration') { clip.duration = Math.max(0.1, value); }
        else if (group === 'inPoint') { clip.inPoint = Math.max(0, value); }
        else clip[key] = value;
        // update the value chip next to sliders
        const chip = input.parentElement.querySelector('.val');
        if (chip && input.type === 'range') {
          chip.textContent = input.dataset.p.includes('size') ? `${Math.round(value)}px`
            : input.dataset.p.includes('Anim') || input.dataset.p === 'animDur' ? `${(+value).toFixed(2)}s`
            : input.dataset.p.includes('opacity') || input.dataset.p.includes('volume') || input.dataset.p.includes('grayscale') || input.dataset.p.includes('bgAlpha') ? `${Math.round(value * 100)}%`
            : (+value).toFixed(2);
        }
        this.onProjectChange(`set ${input.dataset.p}`);
      };
      input.addEventListener('input', handler);
      if (input.tagName === 'SELECT' || input.type === 'checkbox' || input.type === 'color') {
        input.addEventListener('change', handler);
      }
      // enable/disable bg color with the bg toggle
      if (input.dataset.p === 'text.bg') {
        input.addEventListener('change', () => {
          const bgc = this.el.querySelector('[data-p="text.bgColor"]');
          if (bgc) bgc.disabled = !input.checked;
        });
      }
    });
  }

  moveClipTo(fromTrack, clip, toTrackId) {
    const to = this.project.tracks.find((t) => t.id === toTrackId);
    if (!to || to === fromTrack) return;
    const i = fromTrack.clips.indexOf(clip);
    if (i >= 0) fromTrack.clips.splice(i, 1);
    to.clips.push(clip);
    this.onProjectChange('move clip to track');
  }
}

function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
