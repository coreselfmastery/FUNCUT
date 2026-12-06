// model.js — the project data model: tracks, clips, defaults, serialization, undo.
// Pure data + helpers; no DOM here.

export const APP = { name: 'FUNCUT Web', format: 'funcut-web-project/1' };

let idCounter = 0;
export function uid(prefix) {
  idCounter += 1;
  return `${prefix}${Date.now().toString(36)}${idCounter.toString(36)}`;
}

export function defaultProject() {
  return {
    format: APP.format,
    meta: {
      name: 'Untitled project',
      fps: 30,
      width: 1920,
      height: 1080,
      background: '#000000',
    },
    tracks: [
      { id: uid('t'), kind: 'overlay', name: 'Overlay', muted: false, hidden: false, clips: [] },
      { id: uid('t'), kind: 'video', name: 'Main', muted: false, hidden: false, clips: [] },
      { id: uid('t'), kind: 'audio', name: 'Audio', muted: false, hidden: false, clips: [] },
    ],
  };
}

export const ANIMS = ['none', 'fade', 'slide-left', 'slide-right', 'slide-up', 'zoom', 'pop'];

export function defaultClip(type, over = {}) {
  const base = {
    id: uid('c'),
    type, // 'video' | 'image' | 'audio' | 'text'
    name: type,
    src: null, // {kind:'local'|'url'|'asset', mediaId?, url?, name?}
    start: 0,
    duration: 4,
    inPoint: 0,
    // transform (x/y are fractions of canvas size, centered)
    x: 0, y: 0, scale: 1, rotation: 0, opacity: 1,
    fx: { brightness: 1, contrast: 1, saturate: 1, hue: 0, blur: 0, grayscale: 0 },
    volume: 1, muted: false,
    inAnim: 'none', outAnim: 'none', animDur: 0.5,
  };
  if (type === 'text') {
    base.text = {
      content: 'Your text',
      family: 'sans', // 'sans' | 'serif' | 'mono'
      weight: 700,
      size: 84,
      color: '#ffffff',
      bg: false, bgColor: '#000000', bgAlpha: 0.55,
      stroke: 0, strokeColor: '#000000',
      shadow: true,
      align: 'center', // 'left' | 'center' | 'right'
      lineHeight: 1.22,
      letterSpacing: 0,
      width: 82, // wrap width, % of canvas
    };
    base.inAnim = 'fade';
    base.outAnim = 'fade';
    base.duration = 3.5;
  }
  return Object.assign(base, structuredClone(over));
}

export function clipEnd(clip) { return clip.start + clip.duration; }

export function projectDuration(project) {
  let end = 0;
  for (const track of project.tracks) for (const clip of track.clips) end = Math.max(end, clipEnd(clip));
  return end;
}

export function findTrack(project, trackId) {
  return project.tracks.find((t) => t.id === trackId) || null;
}
export function findClip(project, clipId) {
  for (const track of project.tracks) {
    const clip = track.clips.find((c) => c.id === clipId);
    if (clip) return { track, clip };
  }
  return null;
}

// Clips active at time t, in draw order: track 0 is the TOP layer and draws LAST.
export function activeClipsAt(project, t) {
  const out = [];
  for (let i = project.tracks.length - 1; i >= 0; i--) {
    for (const clip of project.tracks[i].clips) {
      if (t >= clip.start && t < clipEnd(clip)) out.push({ track: project.tracks[i], clip });
    }
  }
  return out;
}

// Draw order: last track first (bottom layer) … track 0 last (top layer).
export function drawOrder(project, t) {
  const out = [];
  for (let i = project.tracks.length - 1; i >= 0; i--) {
    if (project.tracks[i].hidden) continue;
    for (const clip of project.tracks[i].clips) {
      if (t >= clip.start && t < clipEnd(clip)) out.push({ track: project.tracks[i], clip });
    }
  }
  return out;
}

export function validateProject(data) {
  if (!data || typeof data !== 'object') throw new Error('Not a project file');
  if (data.format !== APP.format) throw new Error(`Unknown project format: ${data.format}`);
  if (!Array.isArray(data.tracks) || !data.tracks.length) throw new Error('Project has no tracks');
  for (const track of data.tracks) {
    if (!Array.isArray(track.clips)) throw new Error(`Track ${track.name} has no clip list`);
  }
  return data;
}

export function serializeProject(project) {
  return JSON.stringify(project, null, 2);
}

export function slugify(name) {
  return String(name)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 60) || 'project';
}

export function fmtTime(t) {
  if (!isFinite(t) || t < 0) t = 0;
  const m = Math.floor(t / 60);
  const s = Math.floor(t % 60);
  const cs = Math.floor((t - Math.floor(t)) * 100);
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}`;
}

// The .18 caption pop curve, straight from the ledger: 0.82 → 1.055 → 1.0.
export function popCurve(p) {
  if (p <= 0) return 0.82;
  if (p >= 1) return 1.0;
  // fast overshoot at ~35%, settle to 1.0
  const a = Math.min(1, p / 0.35);
  const rise = 0.82 + (1.055 - 0.82) * easeOutCubic(a);
  const settle = p > 0.35 ? 1.0 + (1.055 - 1.0) * (1 - easeOutCubic((p - 0.35) / 0.65)) : 1.055;
  return p <= 0.35 ? rise : settle;
}
export function easeOutCubic(p) { return 1 - Math.pow(1 - Math.min(1, Math.max(0, p)), 3); }

// Undo/redo over project snapshots.
export class History {
  constructor(limit = 80) {
    this.limit = limit;
    this.stack = [];
    this.index = -1;
  }
  push(project) {
    this.stack = this.stack.slice(0, this.index + 1);
    this.stack.push(JSON.stringify(project));
    if (this.stack.length > this.limit) this.stack.shift();
    this.index = this.stack.length - 1;
  }
  canUndo() { return this.index > 0; }
  canRedo() { return this.index < this.stack.length - 1; }
  undo() { if (!this.canUndo()) return null; this.index -= 1; return JSON.parse(this.stack[this.index]); }
  redo() { if (!this.canRedo()) return null; this.index += 1; return JSON.parse(this.stack[this.index]); }
}
