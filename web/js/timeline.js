// timeline.js — the DOM timeline: tracks, clips, drag/trim/split interactions,
// ruler, playhead, zoom, snapping, media drop.

import { clipEnd, defaultClip } from './model.js';

const HEADER_W = 148;
const LANE_H = 56;

export class TimelineView {
  constructor(opts) {
    this.project = opts.project;
    this.media = opts.media;
    this.onSelectionChange = opts.onSelectionChange || (() => {});
    this.onProjectChange = opts.onProjectChange || (() => {}); // (label) after a mutation
    this.onTimeChange = opts.onTimeChange || (() => {});
    this.selectedClipId = null;

    this.scrollEl = document.getElementById('timeline-scroll');
    this.headersEl = document.getElementById('track-headers');
    this.lanesEl = document.getElementById('lanes');
    this.rulerEl = document.getElementById('ruler');
    this.playheadEl = document.getElementById('playhead');
    this.zoomEl = document.getElementById('zoom-range');
    this.snapEl = document.getElementById('snap-toggle');

    this.pxPerSec = 60;
    this.drag = null;

    this.zoomEl.addEventListener('input', () => {
      this.setZoom(parseFloat(this.zoomEl.value), null);
    });
    this.scrollEl.addEventListener('wheel', (e) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      const rect = this.lanesEl.getBoundingClientRect();
      const timeAt = (e.clientX - rect.left) / this.pxPerSec;
      const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
      this.pxPerSec = Math.max(4, Math.min(320, this.pxPerSec * factor));
      this.zoomEl.value = String(Math.round(this.pxPerSec));
      this.refresh();
      const wantX = timeAt * this.pxPerSec;
      this.scrollEl.scrollLeft = Math.max(0, wantX - (e.clientX - rect.left));
    }, { passive: false });

    this.buildRulerInteractions();
    this.refresh();
  }

  setZoom(px, timeAnchor) {
    this.pxPerSec = Math.max(4, Math.min(320, px));
    this.zoomEl.value = String(Math.round(this.pxPerSec));
    this.refresh();
  }

  contentWidth() {
    let end = 0;
    for (const track of this.project.tracks) for (const c of track.clips) end = Math.max(end, clipEnd(c));
    const view = this.scrollEl.clientWidth - HEADER_W - 24;
    return Math.max((end + 6) * this.pxPerSec, view, 200);
  }

  refresh() {
    const W = Math.ceil(this.contentWidth());
    this.lanesEl.style.width = `${W}px`;
    this.rulerEl.style.width = `${W}px`;
    this.headersEl.innerHTML = '';
    this.lanesEl.innerHTML = '';
    const project = this.project;
    const selId = this.selectedClipId;

    // Ruler pad keeps headers aligned with the ruler height.
    const pad = document.createElement('div');
    pad.className = 'ruler-pad';
    this.headersEl.appendChild(pad);

    for (const track of project.tracks) {
      this.headersEl.appendChild(this.buildTrackHead(track));
      this.lanesEl.appendChild(this.buildLane(track, selId));
    }
    this.drawRuler(W);
    this.movePlayhead();
  }

  buildTrackHead(track) {
    const head = document.createElement('div');
    head.className = 'track-head';
    head.innerHTML = `
      <div class="th-name"><span class="badge kind">${track.kind}</span><span class="tname">${escapeHtml(track.name)}</span></div>
      <div class="th-actions">
        <button data-act="mute" class="${track.muted ? 'on' : ''}" title="Mute track">${track.muted ? 'muted' : 'mute'}</button>
        <button data-act="hide" class="${track.hidden ? 'on' : ''}" title="Show / hide track">${track.hidden ? 'hidden' : 'show'}</button>
        <button data-act="del" title="Delete track">✕</button>
      </div>`;
    head.querySelector('[data-act="mute"]').addEventListener('click', () => {
      track.muted = !track.muted;
      this.onProjectChange('track mute');
      this.refresh();
    });
    head.querySelector('[data-act="hide"]').addEventListener('click', () => {
      track.hidden = !track.hidden;
      this.onProjectChange('track hide');
      this.refresh();
    });
    head.querySelector('[data-act="del"]').addEventListener('click', () => {
      if (this.project.tracks.length <= 1) { this.onProjectChange(''); return; }
      const i = this.project.tracks.indexOf(track);
      this.project.tracks.splice(i, 1);
      if (this.selectedClipId && track.clips.some((c) => c.id === this.selectedClipId)) this.select(null);
      this.onProjectChange('delete track');
      this.refresh();
    });
    return head;
  }

  buildLane(track, selId) {
    const lane = document.createElement('div');
    lane.className = 'lane' + (track.hidden ? ' hidden-track' : '');
    lane.dataset.trackId = track.id;
    lane.style.width = '100%';

    for (const clip of track.clips) {
      lane.appendChild(this.buildClipEl(track, clip, clip.id === selId));
    }

    // media drop from the left panel
    lane.addEventListener('dragover', (e) => {
      if (e.dataTransfer.types.includes('application/x-funcut-media')) {
        e.preventDefault();
        lane.classList.add('drag-over');
      }
    });
    lane.addEventListener('dragleave', () => lane.classList.remove('drag-over'));
    lane.addEventListener('drop', (e) => {
      lane.classList.remove('drag-over');
      const mediaId = e.dataTransfer.getData('application/x-funcut-media');
      const item = this.media.get(mediaId);
      if (!item) return;
      e.preventDefault();
      const time = this.snap(this.xToTime(e.clientX, lane), [0]);
      this.onProjectChange(`add ${item.kind}`);
      this.addMediaClip(track, item, time);
    });

    lane.addEventListener('pointerdown', (e) => {
      if (e.target === lane) this.select(null);
    });
    return lane;
  }

  addMediaClip(track, item, time) {
    const type = item.kind; // video | audio | image
    const dur = type === 'image' ? 4 : Math.max(0.2, item.duration || 4);
    const clip = defaultClip(type, {
      name: item.name, start: Math.max(0, time), duration: dur,
      src: { kind: item.src.kind, mediaId: item.id, url: item.src.url || null, name: item.src.name || null },
    });
    track.clips.push(clip);
    this.select(clip.id);
    this.onProjectChange(`place ${type}`);
    this.refresh();
    return clip;
  }

  buildClipEl(track, clip, selected) {
    const el = document.createElement('div');
    const item = clip.src ? this.media.get(clip.src.mediaId) : null;
    const missing = clip.type !== 'text' && (!item || item.missing);
    el.className = `clip ${clip.type}${missing ? ' missing' : ''}${selected ? ' selected' : ''}`;
    el.dataset.clipId = clip.id;
    el.style.left = `${clip.start * this.pxPerSec}px`;
    el.style.width = `${Math.max(10, clip.duration * this.pxPerSec)}px`;
    el.innerHTML = `
      <span class="clip-label">${clip.type === 'text' ? '✎ ' : ''}${escapeHtml(clip.name || clip.type)}</span>
      ${clip.inAnim && clip.inAnim !== 'none' ? '<span class="clip-fade" style="left:0;background:linear-gradient(90deg,rgba(255,255,255,.35),transparent);width:' + Math.min(20, clip.animDur * this.pxPerSec) + 'px"></span>' : ''}
      ${clip.outAnim && clip.outAnim !== 'none' ? '<span class="clip-fade" style="right:0;background:linear-gradient(-90deg,rgba(255,255,255,.35),transparent);width:' + Math.min(20, clip.animDur * this.pxPerSec) + 'px"></span>' : ''}`;
    const tl = document.createElement('div');
    tl.className = 'trim left';
    const tr = document.createElement('div');
    tr.className = 'trim right';
    el.appendChild(tl);
    el.appendChild(tr);

    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      this.select(clip.id);
      if (e.target === tl) this.startTrim(e, track, clip, 'left');
      else if (e.target === tr) this.startTrim(e, track, clip, 'right');
      else this.startMove(e, track, clip);
    });
    return el;
  }

  select(clipId) {
    this.selectedClipId = clipId;
    document.querySelectorAll('.clip.selected').forEach((n) => n.classList.remove('selected'));
    if (clipId) {
      const el = document.querySelector(`.clip[data-clip-id="${clipId}"]`);
      if (el) el.classList.add('selected');
    }
    this.onSelectionChange(clipId);
  }

  snapTargets(excludeClip) {
    const t = [];
    const ph = this.playheadTime || 0;
    t.push(ph);
    for (const track of this.project.tracks) {
      for (const c of track.clips) {
        if (c === excludeClip) continue;
        t.push(c.start, clipEnd(c));
      }
    }
    return t;
  }

  snap(t, targets) {
    if (!this.snapEl.checked) return t;
    const pxTol = 8 / this.pxPerSec;
    let best = t, bestD = pxTol;
    for (const x of (targets || this.snapTargets())) {
      const d = Math.abs(x - t);
      if (d < bestD) { bestD = d; best = x; }
    }
    return Math.max(0, best);
  }

  startMove(e, track, clip) {
    e.preventDefault();
    const startX = e.clientX;
    const origStart = clip.start;
    const targets = this.snapTargets(clip);
    let moved = false;
    const onMove = (ev) => {
      const dt = (ev.clientX - startX) / this.pxPerSec;
      if (Math.abs(ev.clientX - startX) > 2) moved = true;
      if (!moved) return;
      clip.start = Math.max(0, this.snap(origStart + dt, targets));
      this.refreshClipsOnly();
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (moved) this.onProjectChange('move clip');
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  startTrim(e, track, clip, side) {
    e.preventDefault();
    const item = clip.src ? this.media.get(clip.src.mediaId) : null;
    const srcDur = item && item.duration ? item.duration : Infinity;
    const startX = e.clientX;
    const orig = { start: clip.start, duration: clip.duration, inPoint: clip.inPoint };
    const targets = this.snapTargets(clip);
    let moved = false;
    const onMove = (ev) => {
      const dt = (ev.clientX - startX) / this.pxPerSec;
      if (Math.abs(dt) > 0.005) moved = true;
      if (!moved) return;
      if (side === 'right') {
        let end = this.snap(orig.start + orig.duration + dt, targets);
        let duration = Math.max(0.1, end - clip.start);
        if (isFinite(srcDur)) duration = Math.min(duration, srcDur - clip.inPoint);
        clip.duration = Math.max(0.1, duration);
      } else {
        let start = Math.max(0, this.snap(orig.start + dt, targets));
        let delta = start - clip.start;
        const room = clip.inPoint; // cannot trim before the media in-point
        if (delta < -room) delta = -room;
        clip.start = clip.start + delta;
        clip.inPoint = clip.inPoint + delta;
        clip.duration = Math.max(0.1, clip.duration - delta);
      }
      this.refreshClipsOnly();
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (moved) this.onProjectChange('trim clip');
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  refreshClipsOnly() {
    for (const track of this.project.tracks) {
      const lane = this.lanesEl.querySelector(`.lane[data-track-id="${track.id}"]`);
      if (!lane) continue;
      for (const clip of track.clips) {
        const el = lane.querySelector(`.clip[data-clip-id="${clip.id}"]`);
        if (!el) continue;
        el.style.left = `${clip.start * this.pxPerSec}px`;
        el.style.width = `${Math.max(10, clip.duration * this.pxPerSec)}px`;
      }
    }
    // container may need to grow
    const W = Math.ceil(this.contentWidth());
    if (W > parseFloat(this.lanesEl.style.width)) {
      this.lanesEl.style.width = `${W}px`;
      this.rulerEl.style.width = `${W}px`;
      this.drawRuler(W);
    }
  }

  // ── ruler + playhead ──
  buildRulerInteractions() {
    const scrubTo = (e) => {
      const t = this.snap(this.xToTime(e.clientX, this.rulerEl), [0]);
      this.setTime(t, true);
    };
    this.rulerEl.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      scrubTo(e);
      const onMove = (ev) => scrubTo(ev);
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    });
  }

  xToTime(clientX, el) {
    const rect = el.getBoundingClientRect();
    return Math.max(0, (clientX - rect.left) / this.pxPerSec);
  }

  setTime(t, userDriven) {
    this.playheadTime = t;
    this.movePlayhead();
    if (userDriven) this.onTimeChange(t);
  }

  movePlayhead() {
    const x = (this.playheadTime || 0) * this.pxPerSec;
    this.playheadEl.style.left = `${x}px`;
    // auto-scroll while playing
    const view = this.scrollEl;
    const viewX = x + HEADER_W;
    if (viewX < view.scrollLeft + HEADER_W + 8) view.scrollLeft = Math.max(0, viewX - HEADER_W - 8);
    else if (viewX > view.scrollLeft + view.clientWidth - 40) view.scrollLeft = viewX - view.clientWidth + 40;
  }

  drawRuler(W) {
    const dpr = window.devicePixelRatio || 1;
    const H = 26;
    this.rulerEl.width = Math.max(1, W * dpr);
    this.rulerEl.height = H * dpr;
    const ctx = this.rulerEl.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);
    ctx.fillStyle = '#161a24';
    ctx.fillRect(0, 0, W, H);
    const step = niceStep(this.pxPerSec);
    ctx.font = '10px ' + 'ui-monospace, Menlo, monospace';
    ctx.fillStyle = '#7d86a0';
    ctx.strokeStyle = '#2a3145';
    ctx.textBaseline = 'top';
    const t = 0;
    for (let time = 0; time * this.pxPerSec <= W; time += step) {
      const x = Math.round(time * this.pxPerSec) + 0.5;
      ctx.beginPath();
      ctx.moveTo(x, H - 7);
      ctx.lineTo(x, H);
      ctx.stroke();
      if (step < 1 || time % (step < 1 ? 1 : step) === 0 || step >= 1) {
        ctx.fillText(rulerLabel(time), x + 3, 4);
      }
    }
  }
}

function niceStep(pxPerSec) {
  const targets = [0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300];
  for (const s of targets) if (s * pxPerSec >= 64) return s;
  return 600;
}
function rulerLabel(t) {
  const m = Math.floor(t / 60);
  const s = t - m * 60;
  return `${m}:${s.toFixed(s % 1 ? 2 : 0).padStart(2, '0')}`;
}

function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
