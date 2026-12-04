// media.js — the media library: local files, URLs, GitHub release assets.
// Each item: {id, name, kind, src:{...}, url, duration, width, height, el, thumb, ready, missing}

import { uid } from './model.js';

export class MediaLibrary {
  constructor() {
    this.items = new Map(); // id -> item
    this.onChanged = null;
  }

  notify() { if (this.onChanged) this.onChanged(); }

  kindForFile(file) {
    if (file.type.startsWith('video/')) return 'video';
    if (file.type.startsWith('audio/')) return 'audio';
    if (file.type.startsWith('image/')) return 'image';
    const ext = (file.name.split('.').pop() || '').toLowerCase();
    if (['mp4', 'webm', 'mov', 'mkv', 'm4v', 'avi'].includes(ext)) return 'video';
    if (['mp3', 'wav', 'ogg', 'm4a', 'aac', 'flac', 'opus'].includes(ext)) return 'audio';
    if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'avif', 'bmp', 'svg'].includes(ext)) return 'image';
    return null;
  }

  addFiles(files) {
    for (const file of files) {
      const kind = this.kindForFile(file);
      if (!kind) { console.warn('skipped', file.name); continue; }
      this.addItem({ kind, name: file.name, src: { kind: 'local', mediaId: null, url: null, name: file.name }, url: URL.createObjectURL(file), file });
    }
  }

  async addUrl(url) {
    let kind = null;
    const clean = url.trim();
    const path = clean.split('?')[0].toLowerCase();
    if (/\.(mp4|webm|mov|mkv|m4v|avi)$/.test(path)) kind = 'video';
    else if (/\.(mp3|wav|ogg|m4a|aac|flac|opus)$/.test(path)) kind = 'audio';
    else if (/\.(png|jpg|jpeg|gif|webp|avif|bmp|svg)$/.test(path)) kind = 'image';
    if (!kind) kind = 'video'; // let the element decide; probe() will correct it
    const item = this.addItem({
      kind, name: clean.split('/').pop().split('?')[0] || 'remote-media',
      src: { kind: 'url', url: clean, name: null },
      url: clean, remote: true,
    });
    // Fetch as blob so canvas draw/capture is not tainted by a cross-origin origin.
    try {
      const res = await fetch(clean, { mode: 'cors' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const blob = await res.blob();
      const blobUrl = URL.createObjectURL(blob);
      item.blobUrl = blobUrl;
      item.url = blobUrl;
      this.notify();
    } catch (err) {
      item.corsBlocked = true;
      this.notify();
    }
    return item;
  }

  // Asset from the GitHub media-pool release (src.name = asset filename).
  addAsset(name, releaseUrl) {
    const item = this.addItem({
      kind: this.kindForName(name),
      name,
      src: { kind: 'asset', name, url: releaseUrl },
      url: releaseUrl,
      remote: true,
    });
    (async () => {
      try {
        const res = await fetch(releaseUrl, { mode: 'cors' });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const blob = await res.blob();
        item.blobUrl = URL.createObjectURL(blob);
        item.url = item.blobUrl;
        this.notify();
      } catch {
        item.corsBlocked = true;
        this.notify();
      }
    })();
    return item;
  }

  kindForName(name) {
    const ext = (name.split('.').pop() || '').toLowerCase();
    if (['mp4', 'webm', 'mov', 'mkv', 'm4v', 'avi'].includes(ext)) return 'video';
    if (['mp3', 'wav', 'ogg', 'm4a', 'aac', 'flac', 'opus'].includes(ext)) return 'audio';
    return 'image';
  }

  addItem(partial) {
    const item = Object.assign({
      id: uid('m'), duration: 0, width: 0, height: 0,
      el: null, thumb: null, ready: false, missing: false,
    }, partial);
    item.src = item.src || { kind: 'local' };
    item.src.mediaId = item.id;
    this.items.set(item.id, item);
    this.probe(item);
    this.notify();
    return item;
  }

  get(id) { return this.items.get(id) || null; }

  // Resolve the media element for a clip src (recreated after reload from url/asset).
  probe(item) {
    const finalKind = (k) => { if (k !== item.kind) { item.kind = k; this.notify(); } };
    const fail = (msg) => {
      item.missing = true;
      item.error = msg;
      this.notify();
    };
    try {
      if (item.kind === 'image') {
        const img = new Image();
        img.onload = () => {
          item.el = img; item.ready = true;
          item.width = img.naturalWidth; item.height = img.naturalHeight;
          item.thumb = thumbFromImage(img);
          this.notify();
        };
        img.onerror = () => fail('image failed to load');
        img.src = item.url;
        return;
      }
      const el = document.createElement(item.kind === 'audio' ? 'audio' : 'video');
      el.preload = 'metadata';
      el.crossOrigin = 'anonymous';
      el.playsInline = true;
      el.onloadedmetadata = () => {
        item.el = el; item.ready = true; item.missing = false;
        item.duration = isFinite(el.duration) ? el.duration : 0;
        if (el.videoWidth) {
          item.width = el.videoWidth; item.height = el.videoHeight;
          finalKind('video');
          const t = Math.min(0.1, item.duration * 0.1);
          el.currentTime = t;
          el.onseeked = () => {
            item.thumb = thumbFromVideo(el);
            el.onseeked = null;
            this.notify();
          };
        } else if (el.videoHeight === 0 && item.kind === 'video') {
          finalKind('audio');
        }
        this.notify();
      };
      el.onerror = () => fail('media failed to load');
      el.src = item.url;
    } catch (err) {
      fail(String(err));
    }
  }

  markMissingClips(project) {
    // After a reload, local files are gone: mark their clips.
    for (const track of project.tracks) {
      for (const clip of track.clips) {
        if (clip.src && clip.src.kind === 'local') {
          const item = this.get(clip.src.mediaId);
          clip.missing = !(item && item.ready);
        }
      }
    }
  }
}

function thumbFromImage(img) {
  const c = document.createElement('canvas');
  c.width = 112; c.height = 64;
  const ctx = c.getContext('2d');
  drawCover(ctx, img, 112, 64, img.naturalWidth, img.naturalHeight);
  return c.toDataURL('image/jpeg', 0.6);
}
function thumbFromVideo(el) {
  const c = document.createElement('canvas');
  c.width = 112; c.height = 64;
  const ctx = c.getContext('2d');
  drawCover(ctx, el, 112, 64, el.videoWidth, el.videoHeight);
  return c.toDataURL('image/jpeg', 0.6);
}
function drawCover(ctx, src, W, H, w, h) {
  if (!w || !h) return;
  const s = Math.max(W / w, H / h);
  const dw = w * s, dh = h * s;
  try { ctx.drawImage(src, (W - dw) / 2, (H - dh) / 2, dw, dh); } catch { /* not decodable yet */ }
}
