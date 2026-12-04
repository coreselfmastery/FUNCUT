// github.js — the GitHub backend client: REST API for projects, Releases for
// media storage and rendered outputs, Actions for cloud rendering.
// The token lives in this browser's localStorage only; requests go to
// api.github.com / uploads.github.com and nowhere else.

import { serializeProject, slugify } from './model.js';

const API = 'https://api.github.com';
const UPLOADS = 'https://uploads.github.com';

export class GitHubBackend {
  constructor() {
    this.token = localStorage.getItem('funcutweb.gh.token') || '';
    this.owner = localStorage.getItem('funcutweb.gh.owner') || 'coreselfmastery';
    this.repo = localStorage.getItem('funcutweb.gh.repo') || 'FUNCUT';
    this.user = null;
    this.onStateChange = null;
  }

  get connected() { return !!(this.token && this.user); }

  saveState() {
    localStorage.setItem('funcutweb.gh.token', this.token);
    localStorage.setItem('funcutweb.gh.owner', this.owner);
    localStorage.setItem('funcutweb.gh.repo', this.repo);
    if (this.onStateChange) this.onStateChange();
  }

  notify() { if (this.onStateChange) this.onStateChange(); }

  async api(method, path, body, base = API, extraHeaders = {}) {
    const headers = {
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2022-11-28',
      ...extraHeaders,
    };
    if (this.token) headers.Authorization = `Bearer ${this.token}`;
    let payload;
    if (body !== undefined) {
      payload = JSON.stringify(body);
      headers['Content-Type'] = 'application/json';
    }
    const res = await fetch(base + path, { method, headers, body: payload });
    if (!res.ok) {
      let msg = `${res.status} ${res.statusText}`;
      try {
        const data = await res.json();
        if (data && data.message) msg = `${res.status} — ${data.message}`;
      } catch { /* not json */ }
      const err = new Error(msg);
      err.status = res.status;
      throw err;
    }
    if (res.status === 204 || res.status === 201) {
      const text = await res.text();
      return text ? JSON.parse(text) : null;
    }
    return res.json();
  }

  async connect() {
    this.user = null;
    // An unauthenticated /user would 401; a bad token raises here.
    const me = await this.api('GET', '/user');
    this.user = me.login;
    this.notify();
    return me;
  }

  disconnect() {
    this.token = '';
    this.user = null;
    this.saveState();
    this.notify();
  }

  repoPath(prefix) { return `/repos/${this.owner}/${this.repo}${prefix}`; }

  // ─────────────── projects: files in web-projects/ ───────────────
  async listProjects() {
    try {
      const items = await this.api('GET', this.repoPath('/contents/web-projects'));
      if (!Array.isArray(items)) return [];
      return items.filter((i) => i.type === 'file' && i.name.endsWith('.json'))
        .map((i) => ({ name: i.name, path: i.path, sha: i.sha, url: i.html_url }));
    } catch (err) {
      if (err.status === 404) return [];
      throw err;
    }
  }

  async saveProject(project, existingPath = null) {
    const slug = slugify(project.meta.name || 'project');
    const path = existingPath || `web-projects/${slug}.funcut.json`;
    const content = serializeProject(project);
    let sha;
    if (existingPath) {
      try {
        const cur = await this.api('GET', this.repoPath(`/contents/${existingPath}`));
        sha = cur.sha;
      } catch { /* creating */ }
    } else {
      // Overwrite in place if a file with the same name exists.
      const files = await this.listProjects();
      const found = files.find((f) => f.name === `${slug}.funcut.json`);
      if (found) {
        const cur = await this.api('GET', this.repoPath(`/contents/${found.path}`));
        sha = cur.sha;
        return this.api('PUT', this.repoPath(`/contents/${found.path}`), {
          message: `funcut-web: save project ${slug}`,
          content: b64encode(content),
          sha: cur.sha,
        });
      }
    }
    return this.api('PUT', this.repoPath(`/contents/${path}`), {
      message: `funcut-web: save project ${slug}`,
      content: b64encode(content),
      sha,
    });
  }

  async loadProject(path) {
    const file = await this.api('GET', this.repoPath(`/contents/${path}`));
    const json = JSON.parse(b64decode(file.content));
    return json;
  }

  // ─────────────── media pool: a GitHub Release ───────────────
  async ensureMediaPool() {
    const tag = 'media-pool';
    try {
      return await this.api('GET', this.repoPath(`/releases/tags/${tag}`));
    } catch (err) {
      if (err.status !== 404) throw err;
      return this.api('POST', this.repoPath('/releases'), {
        tag_name: tag,
        name: 'Media pool (funcut-web)',
        body: 'Source media uploaded from FUNCUT Web for GitHub Actions rendering. Assets here are referenced by cloud-rendered projects.',
        make_latest: 'false',
      });
    }
  }

  async listMediaPool() {
    try {
      const rel = await this.api('GET', this.repoPath('/releases/tags/media-pool'));
      return (rel.assets || []).map((a) => ({ name: a.name, size: a.size, url: a.browser_download_url }));
    } catch (err) {
      if (err.status === 404) return [];
      throw err;
    }
  }

  async uploadAsset(release, blob, name) {
    const url = new URL(UPLOADS + this.repoPath(`/releases/${release.id}/assets`));
    url.searchParams.set('name', name);
    const headers = {
      Authorization: `Bearer ${this.token}`,
      'Content-Type': 'application/octet-stream',
    };
    const res = await fetch(url, { method: 'POST', headers, body: blob });
    if (!res.ok) {
      const text = await res.text();
      throw new Error(`Upload failed (${res.status}): ${text.slice(0, 200)}`);
    }
    const data = await res.json();
    return { name: data.name, url: data.browser_download_url };
  }

  // ─────────────── cloud render: Actions ───────────────
  async dispatchRender(inputs) {
    return this.api('POST', this.repoPath('/actions/workflows/render.yml/dispatches'), {
      ref: 'main',
      inputs,
    });
  }

  async listRuns() {
    const data = await this.api('GET', this.repoPath('/actions/runs?per_page=20'));
    return data.workflow_runs || [];
  }

  async findRun(dispatchedAtMs) {
    // The most recent Cloud Render run created at/after the dispatch moment.
    const runs = (await this.listRuns()).filter((r) => r.name === 'Cloud Render');
    if (!runs.length) return null;
    const cutoff = dispatchedAtMs - 90_000;
    const mine = runs.filter((r) => Date.parse(r.created_at) >= cutoff);
    return (mine.length ? mine : runs)[0];
  }

  // ─────────────── rendered outputs: render-N releases ───────────────
  async listRenderReleases() {
    const data = await this.api('GET', this.repoPath('/releases?per_page=30'));
    return (data || [])
      .filter((r) => /^render-\d+$/.test(r.tag_name || ''))
      .map((r) => ({
        tag: r.tag_name,
        created: r.created_at,
        url: r.html_url,
        assets: (r.assets || []).map((a) => ({ name: a.name, size: a.size, url: a.browser_download_url })),
      }));
  }

  async latestDesktopRelease() {
    return this.api('GET', this.repoPath('/releases/latest'));
  }
}

export function b64encode(str) {
  const bytes = new TextEncoder().encode(str);
  let bin = '';
  bytes.forEach((b) => { bin += String.fromCharCode(b); });
  return btoa(bin);
}
export function b64decode(b64) {
  const bin = atob(b64.replace(/\s/g, ''));
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export function fmtBytes(n) {
  if (!n && n !== 0) return '';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}
