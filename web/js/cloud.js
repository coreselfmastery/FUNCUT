// cloud.js — the hybrid cloud path: prepare the project for GitHub Actions,
// dispatch the Cloud Render workflow, watch the run, collect the result.

import { slugify } from './model.js';
import { fmtBytes } from './github.js';

export class CloudRenderController {
  constructor(github, media, toast) {
    this.gh = github;
    this.media = media;
    this.toast = toast;
    this.assetMap = JSON.parse(localStorage.getItem('funcutweb.assetMap') || '{}'); // key -> {name, url}
    this.onRunUpdate = null;
  }

  rememberAsset(key, asset) {
    this.assetMap[key] = asset;
    localStorage.setItem('funcutweb.assetMap', JSON.stringify(this.assetMap));
  }

  assetKey(item) {
    // Stable key per source: local files keep their name+size, remote by URL.
    if (item.file) return `file:${item.file.name}:${item.file.size}`;
    if (item.src && item.src.kind === 'asset' && item.src.name) return `asset:${item.src.name}`;
    return `url:${(item.src && item.src.url) || item.url}`;
  }

  uploadName(item) {
    const ext = (item.name.match(/\.[a-z0-9]{1,6}$/i) || ['.bin'])[0].toLowerCase();
    const base = slugify(item.name.replace(/\.[^.]+$/, '')) || 'media';
    return `${base}-${shortHash(this.assetKey(item) + item.name)}${ext}`;
  }

  // Prepare a deep copy of the project whose sources are all renderable by
  // the runner: asset refs and URLs only. Uploads local files to the pool.
  async prepareProject(project, log, existingAssets = null) {
    const gh = this.gh;
    if (!gh.connected) throw new Error('Connect GitHub first (the GitHub button, top right)');
    const clone = structuredClone(project);
    const pool = await gh.ensureMediaPool();
    const poolAssets = existingAssets || await gh.listMediaPool();
    const uploadQueue = new Map(); // mediaId -> {clip, item, key}
    let uploads = 0;

    for (const track of clone.tracks) {
      for (const clip of track.clips) {
        if (!clip.src) throw new Error(`Clip "${clip.name}" has no source`);
        if (clip.src.kind === 'asset') continue; // already a pool asset
        const item = this.media.get(clip.src.mediaId);
        if (!item) throw new Error(`Clip "${clip.name}" references missing media — re-add the file`);
        const key = this.assetKey(item);

        // Reuse a previous upload of the same source.
        if (this.assetMap[key]) {
          clip.src = { kind: 'asset', mediaId: clip.src.mediaId, name: this.assetMap[key].name, url: this.assetMap[key].url };
          continue;
        }
        // Remote URL: the runner fetches it directly.
        if (clip.src.kind === 'url' && clip.src.url) continue;

        // Local file → must be uploaded (once per media item).
        if (item.file) {
          if (!uploadQueue.has(item.id)) uploadQueue.set(item.id, { item, key });
          clip._uploadMediaId = item.id; // remember which media to fill in after upload
        } else if (item.src && item.src.kind === 'url' && item.src.url) {
          // Fetched remote media: keep the original URL for the runner.
          clip.src = { kind: 'url', mediaId: clip.src.mediaId, url: item.src.url };
        } else if (item.src && item.src.kind === 'asset' && item.src.url) {
          clip.src = { kind: 'asset', mediaId: clip.src.mediaId, name: item.src.name, url: item.src.url };
        } else {
          throw new Error(`Clip "${clip.name}" has no source the runner can fetch`);
        }
      }
    }

    if (uploadQueue.size) {
      const uploaded = new Map(); // mediaId -> asset
      for (const [mediaId, { item, key }] of uploadQueue) {
        let asset = poolAssets.find((a) => a.name === this.uploadName(item));
        if (!asset) {
          const name = this.uploadName(item);
          log(`↑ uploading ${item.name} (${fmtBytes(item.file.size)})…`);
          asset = await gh.uploadAsset(pool, item.file, name);
          log(`✓ uploaded as ${name}`);
        } else {
          log(`↺ ${item.name} already in the media pool`);
        }
        this.rememberAsset(key, asset);
        uploaded.set(mediaId, asset);
      }
      for (const track of clone.tracks) {
        for (const clip of track.clips) {
          if (clip._uploadMediaId) {
            const asset = uploaded.get(clip._uploadMediaId);
            clip.src = { kind: 'asset', mediaId: clip._uploadMediaId, name: asset.name, url: asset.url };
            delete clip._uploadMediaId;
          }
        }
      }
      uploads = uploadQueue.size;
    }
    return { project: clone, pool, uploads };
  }

  async render(project, opts, log) {
    const gh = this.gh;
    const prepared = await this.prepareProject(project, log, opts.existingAssets || null);
    const { project: clone } = prepared;

    log('· saving project to the repository…');
    const saved = await gh.saveProject(clone, opts.existingPath || null);
    const projectPath = (saved && saved.content && saved.content.path) ||
      `web-projects/${slugify(clone.meta.name)}.funcut.json`;
    log(`✓ project at ${projectPath}`);

    const inputs = {
      project_path: projectPath,
      preset: opts.preset || 'auto',
      fps: String(opts.fps || 'auto'),
      format: opts.format || 'mp4',
      quality: opts.quality || 'standard',
      media_release: 'media-pool',
    };
    log('· dispatching the Cloud Render workflow…');
    await gh.dispatchRender(inputs);
    const dispatchedAt = Date.now();
    log('✓ workflow dispatched — watching the run');

    let run = null;
    for (let i = 0; i < 30; i++) {
      await sleep(6000);
      run = await gh.findRun(dispatchedAt);
      if (run) break;
    }
    if (!run) throw new Error('Could not find the dispatched run — is render.yml on the main branch?');
    log(`▶ run #${run.run_number} ${run.status} — ${run.html_url}`);

    let lastStatus = run.status;
    while (run.status !== 'completed') {
      await sleep(6000);
      const found = (await gh.listRuns()).find((r) => r.id === run.id);
      if (!found) break;
      run = found;
      if (run.status !== lastStatus) {
        lastStatus = run.status;
        log(`▶ ${run.status}`);
      }
      if (this.onRunUpdate) this.onRunUpdate(run);
    }
    if (run.conclusion !== 'success') {
      throw new Error(`Run finished with "${run.conclusion}" — open ${run.html_url} for the log`);
    }

    // The run published a render-N release; find its asset.
    for (let i = 0; i < 10; i++) {
      const rels = await gh.listRenderReleases();
      const mine = rels.find((r) => r.tag === `render-${run.run_number}`);
      if (mine && mine.assets.length) {
        const asset = mine.assets.find((a) => /\.(mp4|webm|gif)$/i.test(a.name)) || mine.assets[0];
        log(`✓ rendered: ${asset.name} (${fmtBytes(asset.size)})`);
        return { run, release: mine, asset, projectPath };
      }
      await sleep(4000);
    }
    throw new Error(`Run succeeded but no release appeared — check ${run.html_url}`);
  }
}

function shortHash(str) {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0).toString(36).slice(0, 8);
}

function sleep(ms) { return new Promise((r) => setTimeout(r, ms)); }
