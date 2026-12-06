// exporter.js — local, in-browser render: canvas capture + WebAudio mix →
// MediaRecorder (MP4 where the browser supports it, WebM otherwise).

import { projectDuration } from './model.js';

export class LocalExporter {
  constructor(preview) {
    this.preview = preview;
    this.running = false;
    this.cancel = false;
  }

  static pickMime() {
    const candidates = [
      'video/mp4;codecs="avc1.42E01E,mp4a.40.2"',
      'video/mp4;codecs="avc1.4d002a,mp4a.40.2"',
      'video/mp4',
      'video/webm;codecs=vp9,opus',
      'video/webm;codecs=vp8,opus',
      'video/webm',
    ];
    for (const mime of candidates) {
      if (typeof MediaRecorder !== 'undefined' && MediaRecorder.isTypeSupported(mime)) return mime;
    }
    return null;
  }

  // Build (once) a WebAudio rig so every media element's sound is capturable.
  rigAudio() {
    if (!this.preview.audioRig) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      const ctx = new AC();
      const dest = ctx.createMediaStreamDestination();
      this.preview.audioRig = { ctx, dest, nodes: new Map() };
    }
    const rig = this.preview.audioRig;
    if (rig.ctx.state === 'suspended') rig.ctx.resume().catch(() => {});
    for (const item of this.preview.media.items.values()) {
      if (!item.el || item.kind === 'image' || rig.nodes.has(item.id)) continue;
      try {
        const src = rig.ctx.createMediaElementSource(item.el);
        src.connect(rig.dest);
        src.connect(rig.ctx.destination);
        rig.nodes.set(item.id, src);
      } catch (err) {
        console.warn('audio rig failed for', item.name, err);
      }
    }
    return rig;
  }

  async export(opts = {}) {
    if (this.running) throw new Error('A render is already running');
    const preview = this.preview;
    const project = preview.project;
    const duration = projectDuration(project);
    if (duration <= 0.05) throw new Error('The timeline is empty — nothing to render');
    const fps = project.meta.fps || 30;
    const mime = LocalExporter.pickMime();
    if (!mime) throw new Error('This browser cannot record video (MediaRecorder unavailable)');

    this.running = true;
    this.cancel = false;
    const overlay = opts.overlay; // {show, set, text}
    const ext = mime.includes('mp4') ? 'mp4' : 'webm';

    const rig = this.rigAudio();
    const canvasStream = preview.canvas.captureStream(fps);
    const tracks = [...canvasStream.getVideoTracks(), ...(rig ? rig.dest.stream.getAudioTracks() : [])];
    const stream = new MediaStream(tracks);

    const chunks = [];
    const recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 8_000_000 });
    recorder.ondataavailable = (e) => { if (e.data && e.data.size) chunks.push(e.data); };

    const done = new Promise((resolve, reject) => {
      recorder.onstop = () => resolve();
      recorder.onerror = (e) => reject(new Error('Recorder error: ' + (e.error?.name || 'unknown')));
    });

    preview.pause();
    preview.seek(0);
    // Give decoders a beat to land on frame 0 before capture starts.
    await new Promise((r) => setTimeout(r, 350));

    recorder.start(400);
    preview.play();
    preview.audioRigActive = true;

    await new Promise((resolve) => {
      const tick = () => {
        if (this.cancel) { resolve(); return; }
        const t = preview.t;
        if (opts.onProgress) opts.onProgress(Math.min(1, t / duration), t, duration);
        if (overlay) overlay.set(Math.min(100, Math.round((t / duration) * 100)), t, duration);
        if (t >= duration - 0.001) { resolve(); return; }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });

    preview.pause();
    preview.seek(0);
    recorder.stop();
    await done;
    this.running = false;
    if (this.cancel) { this.cancel = false; throw new Error('cancelled'); }

    const blob = new Blob(chunks, { type: mime.split(';')[0] });
    return { blob, ext, mime };
  }
}

export function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 4000);
}
