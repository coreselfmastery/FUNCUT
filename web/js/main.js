// main.js — FUNCUT Web bootstrap: wires the model, media, preview, timeline,
// inspector, local render and the GitHub backend into the app.

import {
  defaultProject, defaultClip, validateProject, serializeProject, fmtTime,
  findClip, projectDuration, History, APP,
} from './model.js';
import { MediaLibrary } from './media.js';
import { PreviewEngine } from './preview.js';
import { TimelineView } from './timeline.js';
import { InspectorView } from './inspector.js';
import { PRESETS } from './presets.js';
import { LocalExporter, downloadBlob } from './exporter.js';
import { GitHubBackend, fmtBytes } from './github.js';
import { CloudRenderController } from './cloud.js';

// ─────────────────────── tiny helpers ───────────────────────
const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

function toast(msg, kind = '') {
  const el = document.createElement('div');
  el.className = `toast ${kind}`;
  el.textContent = msg;
  $('#toasts').appendChild(el);
  setTimeout(() => el.remove(), 4200);
}

function openModal(id) { $('#' + id).hidden = false; }
function closeModal(id) { $('#' + id).hidden = true; }

// ─────────────────────── state ───────────────────────
let project = null;
const media = new MediaLibrary();
const history = new History(80);
const gh = new GitHubBackend();
let preview, timeline, inspector, exporter, cloud;
let selectedClipId = null;

function snapshot() { history.push(project); }

function mutate(label, fn) {
  snapshot();
  const result = fn();
  autosave();
  if (timeline) timeline.refresh();
  if (inspector) inspector.refresh();
  return result;
}

// ─────────────────────── boot ───────────────────────
function boot() {
  loadAutosave();
  preview = new PreviewEngine($('#preview'), project, media);
  timeline = new TimelineView({
    project, media,
    onSelectionChange: (id) => { selectedClipId = id; inspector.setSelection(findClip(project, id)); },
    onProjectChange: (label) => { autosave(); if (label && label.startsWith('add')) snapshot(); preview.dirty = true; },
    onTimeChange: (t) => preview.seek(t),
  });
  inspector = new InspectorView({ project, media, onProjectChange: () => { autosave(); preview.dirty = true; } });
  exporter = new LocalExporter(preview);
  cloud = new CloudRenderController(gh, media, toast);

  preview.onTime = (t) => {
    $('#time-display').textContent = fmtTime(t);
    timeline.setTime(t, false);
  };
  preview.onPlayState = (playing) => {
    $('#btn-play').textContent = playing ? '❚❚' : '▶';
  };
  preview.syncToProject();

  buildMediaPanel();
  buildPresetPanels();
  wireTopbar();
  wireTransport();
  wireTimelineToolbar();
  wireModals();
  wireKeyboard();
  wireGlobalDrop();

  inspector.setSelection(null);
  gh.onStateChange = renderGithubState;
  renderGithubState();
  setInterval(autosave, 5000);
  console.log(`${APP.name} ready — hybrid editor: local browser render + GitHub Actions cloud render.`);
}

// ─────────────────────── project I/O ───────────────────────
function loadAutosave() {
  try {
    const raw = localStorage.getItem('funcutweb.autosave');
    project = raw ? validateProject(JSON.parse(raw)) : defaultProject();
  } catch (err) {
    console.warn('autosave unreadable, starting fresh:', err.message);
    project = defaultProject();
  }
  media.markMissingClips(project);
  history.push(project);
}

function autosave() {
  try { localStorage.setItem('funcutweb.autosave', serializeProject(project)); } catch { /* quota */ }
}

function applyProject(next, { keepHistory = true } = {}) {
  if (keepHistory) snapshot();
  project = next;
  media.markMissingClips(project);
  $('#project-name').value = project.meta.name;
  $('#canvas-preset').value = `${project.meta.width}x${project.meta.height}`;
  if (![...$('#canvas-preset').options].some((o) => o.value === `${project.meta.width}x${project.meta.height}`)) {
    $('#canvas-preset').value = '1920x1080';
  }
  $('#fps-preset').value = String(project.meta.fps);
  $('#project-dims').textContent = `${project.meta.width}×${project.meta.height}`;
  preview.project = project;
  timeline.project = project;
  inspector.project = project;
  selectedClipId = null;
  inspector.setSelection(null);
  preview.syncToProject();
  preview.seek(0);
  timeline.select(null);
  timeline.refresh();
  autosave();
}

function newProject() {
  if (!confirm('Start a new empty project? Unsaved work is kept only in this browser.')) return;
  applyProject(defaultProject(), { keepHistory: true });
  toast('New project', 'ok');
}

function openProjectFile() {
  $('#open-input').onchange = async (e) => {
    const file = e.target.files[0];
    e.target.value = '';
    if (!file) return;
    try {
      const text = await file.text();
      applyProject(validateProject(JSON.parse(text)));
      toast(`Opened ${file.name}`, 'ok');
    } catch (err) {
      toast(`Could not open: ${err.message}`, 'err');
    }
  };
  $('#open-input').click();
}

function saveProjectFile() {
  const name = (project.meta.name || 'project').replace(/[^\w\-. ]+/g, '_');
  downloadBlob(new Blob([serializeProject(project)], { type: 'application/json' }), `${name}.funcut.json`);
  toast('Project saved as a JSON file', 'ok');
}

// ─────────────────────── media panel ───────────────────────
function buildMediaPanel() {
  media.onChanged = renderMediaList;
  renderMediaList();
  $('#btn-add-files').addEventListener('click', () => $('#file-input').click());
  $('#file-input').addEventListener('change', (e) => {
    media.addFiles(Array.from(e.target.files));
    e.target.value = '';
  });
  $('#btn-add-url').addEventListener('click', async () => {
    const url = prompt('Direct media URL (video / audio / image):');
    if (!url) return;
    toast('Fetching media…');
    const item = await media.addUrl(url);
    if (item.corsBlocked) toast('Loaded for preview, but the host blocks CORS — Cloud render still works', 'err');
    else toast(`Added ${item.name}`, 'ok');
  });
}

function renderMediaList() {
  const list = $('#media-list');
  if (!list) return;
  list.innerHTML = '';
  for (const item of media.items.values()) {
    const li = document.createElement('li');
    li.className = 'media-item' + (item.missing ? ' missing' : '');
    li.draggable = true;
    li.innerHTML = `
      <div class="media-thumb">${item.thumb ? `<img src="${item.thumb}" alt="">` : (item.kind === 'audio' ? '♪' : '…')}</div>
      <div class="media-meta">
        <div class="media-name" title="${escapeAttr(item.name)}">${escapeHtml(item.name)}</div>
        <div class="media-sub">${item.kind}${item.duration ? ` · ${item.duration.toFixed(1)}s` : ''}${item.missing ? ' · missing' : ''}</div>
      </div>
      <span class="badge ${item.src ? item.src.kind : ''}">${item.src ? item.src.kind : 'local'}</span>`;
    li.addEventListener('dragstart', (e) => {
      e.dataTransfer.setData('application/x-funcut-media', item.id);
      e.dataTransfer.effectAllowed = 'copy';
    });
    li.addEventListener('dblclick', () => {
      // Place on the first compatible track at the playhead.
      const wantKind = item.kind === 'audio' ? 'audio' : 'video';
      let track = project.tracks.find((t) => t.kind === wantKind && !t.hidden);
      if (!track) track = project.tracks.find((t) => t.kind === 'overlay');
      if (!track) track = project.tracks[0];
      mutate(`place ${item.kind}`, () => {
        timeline.addMediaClip(track, item, preview.t);
      });
    });
    list.appendChild(li);
  }
}

// ─────────────────────── presets ───────────────────────
function buildPresetPanels() {
  for (const holder of [$('#text-presets'), $('#motion-presets')]) holder.innerHTML = '';
  for (const preset of PRESETS) {
    const btn = document.createElement('button');
    btn.className = 'preset-btn';
    btn.innerHTML = `<span class="preset-name">${preset.name}</span><span class="preset-desc">${preset.desc}</span>`;
    btn.addEventListener('click', () => {
      const partial = preset.make();
      const over = structuredClone(partial);
      const clip = defaultClip('text', over);
      clip.start = preview.t;
      mutate('add preset', () => {
        // put on the top-most track
        const track = project.tracks.find((t) => t.kind === 'overlay') || project.tracks[0];
        track.clips.push(clip);
        timeline.select(clip.id);
        selectedClipId = clip.id;
        inspector.setSelection(findClip(project, clip.id));
      });
      preview.dirty = true;
    });
    $(`#${preset.tab}-presets`).appendChild(btn);
  }
}

// ─────────────────────── topbar ───────────────────────
function wireTopbar() {
  $('#btn-new').addEventListener('click', newProject);
  $('#btn-open').addEventListener('click', openProjectFile);
  $('#btn-save').addEventListener('click', saveProjectFile);
  $('#btn-about').addEventListener('click', () => { openModal('modal-about'); loadDesktopReleaseLink(); });
  $('#btn-github').addEventListener('click', () => { openModal('modal-github'); renderGithubState(); });
  $('#btn-export').addEventListener('click', () => { openModal('modal-export'); });
  $('#project-name').addEventListener('input', (e) => { project.meta.name = e.target.value; autosave(); });

  // tabs
  $$('#left-tabs .tab').forEach((tab) => {
    tab.addEventListener('click', () => {
      $$('#left-tabs .tab').forEach((t) => t.classList.remove('active'));
      tab.classList.add('active');
      $$('#left .panel').forEach((p) => p.classList.toggle('active', p.dataset.panel === tab.dataset.tab));
    });
  });
}

// ─────────────────────── transport ───────────────────────
function wireTransport() {
  $('#btn-play').addEventListener('click', () => preview.toggle());
  $('#btn-to-start').addEventListener('click', () => preview.seek(0));
  $('#btn-to-end').addEventListener('click', () => preview.seek(projectDuration(project)));
  $('#btn-back-1s').addEventListener('click', () => preview.seek(preview.t - 1));
  $('#btn-fwd-1s').addEventListener('click', () => preview.seek(preview.t + 1));
  $('#canvas-preset').addEventListener('change', (e) => {
    const [w, h] = e.target.value.split('x').map(Number);
    mutate('canvas', () => { project.meta.width = w; project.meta.height = h; });
    $('#project-dims').textContent = `${w}×${h}`;
    preview.syncToProject();
  });
  $('#fps-preset').addEventListener('change', (e) => {
    mutate('fps', () => { project.meta.fps = parseInt(e.target.value, 10); });
  });
}

// ─────────────────────── timeline toolbar ───────────────────────
function wireTimelineToolbar() {
  $('#btn-add-track').addEventListener('click', () => {
    mutate('add track', () => {
      project.tracks.unshift({ id: `t${Date.now().toString(36)}`, kind: 'overlay', name: `Track ${project.tracks.length + 1}`, muted: false, hidden: false, clips: [] });
    });
  });
  $('#btn-split').addEventListener('click', splitSelected);
  $('#btn-duplicate').addEventListener('click', duplicateSelected);
  $('#btn-delete').addEventListener('click', deleteSelected);
}

function splitSelected() {
  const t = preview.t;
  const target = findClip(project, selectedClipId);
  const clip = target && t > target.clip.start + 0.05 && t < target.clip.start + target.clip.duration - 0.05 ? target.clip : null;
  if (!clip) { toast('Select a clip and put the playhead inside it'); return; }
  mutate('split', () => {
    const at = t - clip.start;
    const right = structuredClone(clip);
    right.id = `c${Date.now().toString(36)}r`;
    right.start = t;
    right.duration = clip.duration - at;
    right.inPoint = (clip.inPoint || 0) + at;
    right.inAnim = 'none';
    clip.duration = at;
    clip.outAnim = 'none';
    target.track.clips.push(right);
  });
}

function duplicateSelected() {
  const target = findClip(project, selectedClipId);
  if (!target) return;
  mutate('duplicate', () => {
    const copy = structuredClone(target.clip);
    copy.id = `c${Date.now().toString(36)}d`;
    copy.start = target.clip.start + target.clip.duration;
    target.track.clips.push(copy);
    timeline.select(copy.id);
  });
}

function deleteSelected() {
  const target = findClip(project, selectedClipId);
  if (!target) return;
  mutate('delete clip', () => {
    const i = target.track.clips.indexOf(target.clip);
    if (i >= 0) target.track.clips.splice(i, 1);
    timeline.select(null);
  });
}

// ─────────────────────── keyboard ───────────────────────
function wireKeyboard() {
  window.addEventListener('keydown', (e) => {
    const tag = (e.target.tagName || '').toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select' || e.target.isContentEditable) return;
    const anyModalOpen = $$('.modal-backdrop').some((m) => !m.hidden);
    if (e.key === 'Escape' && anyModalOpen) { $$('.modal-backdrop').forEach((m) => { m.hidden = true; }); return; }
    if (anyModalOpen) return;

    if (e.code === 'Space') { e.preventDefault(); preview.toggle(); }
    else if (e.key === 's' || e.key === 'S') splitSelected();
    else if (e.key === 'd' || e.key === 'D') duplicateSelected();
    else if (e.key === 'Delete' || e.key === 'Backspace') deleteSelected();
    else if (e.key === 'ArrowLeft') preview.seek(preview.t - (e.shiftKey ? 1 / project.meta.fps : 1));
    else if (e.key === 'ArrowRight') preview.seek(preview.t + (e.shiftKey ? 1 / project.meta.fps : 1));
    else if (e.key === 'Home') preview.seek(0);
    else if (e.key === 'End') preview.seek(projectDuration(project));
    else if ((e.ctrlKey || e.metaKey) && (e.key === 'z' || e.key === 'Z')) {
      e.preventDefault();
      const next = e.shiftKey ? history.redo() : history.undo();
      if (next) { applyProject(next, { keepHistory: false }); }
    }
    else if ((e.ctrlKey || e.metaKey) && (e.key === 's' || e.key === 'S')) { e.preventDefault(); saveProjectFile(); }
    else if ((e.ctrlKey || e.metaKey) && (e.key === 'y' || e.key === 'Y')) {
      e.preventDefault();
      const next = history.redo();
      if (next) applyProject(next, { keepHistory: false });
    }
  });
}

// file drop anywhere → import
function wireGlobalDrop() {
  window.addEventListener('dragover', (e) => { if (e.dataTransfer.types.includes('Files')) e.preventDefault(); });
  window.addEventListener('drop', (e) => {
    if (e.dataTransfer.files && e.dataTransfer.files.length) {
      e.preventDefault();
      media.addFiles(Array.from(e.dataTransfer.files));
      toast(`Added ${e.dataTransfer.files.length} file(s)`, 'ok');
      $$('#left-tabs .tab').forEach((t) => t.classList.toggle('active', t.dataset.tab === 'media'));
    }
  });
}

// ─────────────────────── modals ───────────────────────
function wireModals() {
  $$('.modal-backdrop').forEach((backdrop) => {
    backdrop.addEventListener('pointerdown', (e) => { if (e.target === backdrop) backdrop.hidden = true; });
  });
  $$('[data-close]').forEach((btn) => btn.addEventListener('click', () => closeModal(btn.dataset.close)));

  // Export modal choice
  const localCard = $('#choice-local'), cloudCard = $('#choice-cloud');
  localCard.addEventListener('click', () => pickExportMode('local'));
  cloudCard.addEventListener('click', () => pickExportMode('cloud'));

  $('#btn-render-local').addEventListener('click', runLocalRender);
  $('#btn-render-cloud').addEventListener('click', runCloudRender);
  $('#export-overlay-cancel').addEventListener('click', () => { exporter.cancel = true; });

  // GitHub modal
  $('#gh-connect-btn').addEventListener('click', async () => {
    gh.token = $('#gh-token').value.trim();
    gh.owner = $('#gh-owner').value.trim() || 'coreselfmastery';
    gh.repo = $('#gh-repo').value.trim() || 'FUNCUT';
    const status = $('#gh-status');
    status.textContent = 'connecting…';
    status.className = 'gh-status';
    try {
      const me = await gh.connect();
      gh.saveState();
      status.textContent = `connected as ${me.login}`;
      status.className = 'gh-status ok';
      toast(`GitHub connected as ${me.login}`, 'ok');
      await refreshGithubPanels();
    } catch (err) {
      status.textContent = `failed: ${err.message}`;
      status.className = 'gh-status err';
    }
  });
  $('#gh-disconnect').addEventListener('click', () => { gh.disconnect(); $('#gh-status').textContent = ''; renderGithubState(); });
  $('#gh-refresh-projects').addEventListener('click', refreshGithubProjects);
  $('#gh-save-project').addEventListener('click', async () => {
    if (!gh.connected) { toast('Connect first', 'err'); return; }
    try {
      await gh.saveProject(project);
      toast('Project saved to the repository', 'ok');
      await refreshGithubProjects();
    } catch (err) { toast(`Save failed: ${err.message}`, 'err'); }
  });
  $('#gh-refresh-media').addEventListener('click', refreshMediaPool);
  $('#gh-upload-media').addEventListener('click', async () => {
    if (!gh.connected) { toast('Connect first', 'err'); return; }
    try {
      await cloud.prepareProject(project, (line) => console.log('[media-pool]', line));
      toast('Media uploaded to the pool', 'ok');
      await refreshMediaPool();
    } catch (err) { toast(`Upload failed: ${err.message}`, 'err'); }
  });
  $('#gh-refresh-renders').addEventListener('click', refreshRenderReleases);
}

function pickExportMode(mode) {
  $('#choice-local').classList.toggle('active', mode === 'local');
  $('#choice-cloud').classList.toggle('active', mode === 'cloud');
  $('#export-local-opts').hidden = mode !== 'local';
  $('#export-cloud-opts').hidden = mode !== 'cloud';
  $('#cloud-needs-gh').hidden = gh.connected;
}

// ─────────────────────── local render ───────────────────────
async function runLocalRender() {
  if (projectDuration(project) <= 0.05) { toast('The timeline is empty', 'err'); return; }
  closeModal('modal-export');
  const overlay = $('#export-overlay');
  const bar = $('#export-overlay-bar');
  const text = $('#export-overlay-text');
  const title = $('#export-overlay-title');
  overlay.hidden = false;
  title.textContent = 'Rendering locally — in this browser…';
  overlay.set = (pct, t, dur) => {
    bar.style.width = `${pct}%`;
    text.textContent = `${fmtTime(t)} / ${fmtTime(dur)} · ${pct}%`;
  };
  overlay.set(0, 0, projectDuration(project));
  try {
    const { blob, ext } = await exporter.export({ overlay });
    const name = (project.meta.name || 'funcut').replace(/[^\w\-. ]+/g, '_');
    downloadBlob(blob, `${name}.${ext}`);
    title.textContent = ext === 'mp4' ? 'Rendered — MP4 saved' : 'Rendered — WebM saved';
    text.textContent = `${fmtBytes(blob.size)}`;
    toast(`Local render complete (${ext.toUpperCase()})`, 'ok');
    setTimeout(() => { overlay.hidden = true; }, 1800);
  } catch (err) {
    overlay.hidden = true;
    if (String(err.message) === 'cancelled') toast('Render cancelled');
    else toast(`Local render failed: ${err.message}`, 'err');
  }
}

// ─────────────────────── cloud render ───────────────────────
async function runCloudRender() {
  if (!gh.connected) {
    closeModal('modal-export');
    openModal('modal-github');
    toast('Connect GitHub first — the cloud render runs on Actions', 'err');
    return;
  }
  if (projectDuration(project) <= 0.05) { toast('The timeline is empty', 'err'); return; }
  let logEl = $('#cloud-log');
  if (!logEl) {
    logEl = document.createElement('pre');
    logEl.id = 'cloud-log';
    logEl.className = 'mono';
    logEl.style.cssText = 'background:#0e1118;border:1px solid var(--border);border-radius:8px;padding:10px;font-size:11px;white-space:pre-wrap;max-height:220px;overflow:auto;margin:10px 0 0;';
    $('#export-cloud-opts').appendChild(logEl);
  }
  logEl.textContent = '';
  const log = (line) => { logEl.textContent += line + '\n'; logEl.scrollTop = logEl.scrollHeight; };
  const btn = $('#btn-render-cloud');
  btn.disabled = true;
  log('· preparing — checking sources and the media pool…');
  try {
    const opts = {
      preset: $('#cloud-preset').value,
      fps: $('#cloud-fps').value,
      format: $('#cloud-format').value,
      quality: $('#cloud-quality').value,
    };
    const result = await cloud.render(project, opts, log);
    log(`✓ done — ${result.asset.url}`);
    logEl.textContent += `\nDOWNLOAD: ${result.asset.url}\n`;
    toast('Cloud render finished — see the link below', 'ok');
    await refreshRenderReleases();
  } catch (err) {
    log(`✗ ${err.message}`);
    toast(`Cloud render failed: ${err.message}`, 'err');
  } finally {
    btn.disabled = false;
  }
}

// ─────────────────────── GitHub modal panels ───────────────────────
function renderGithubState() {
  const dot = $('#gh-dot');
  dot.className = 'dot ' + (gh.connected ? 'on' : 'off');
  $('#gh-token').value = gh.token;
  $('#gh-owner').value = gh.owner;
  $('#gh-repo').value = gh.repo;
  $('#gh-disconnect').hidden = !gh.connected;
  $('#cloud-needs-gh').hidden = gh.connected;
  if (gh.connected) {
    $('#gh-status').textContent = `connected as ${gh.user}`;
    $('#gh-status').className = 'gh-status ok';
    refreshGithubPanels().catch(() => {});
  }
}

async function refreshGithubPanels() {
  await Promise.all([refreshGithubProjects(), refreshMediaPool(), refreshRenderReleases()]);
}

async function refreshGithubProjects() {
  const list = $('#gh-project-list');
  if (!gh.connected) { list.innerHTML = ''; return; }
  try {
    const files = await gh.listProjects();
    $('#gh-project-count').textContent = files.length ? `· ${files.length}` : '';
    list.innerHTML = '';
    if (!files.length) { list.innerHTML = '<li class="muted">No saved projects yet — save one below.</li>'; return; }
    for (const file of files) {
      const li = document.createElement('li');
      li.innerHTML = `<span class="grow">${escapeHtml(file.name)}</span>`;
      const loadBtn = document.createElement('button');
      loadBtn.className = 'btn';
      loadBtn.textContent = 'Open';
      loadBtn.addEventListener('click', async () => {
        try {
          const json = await gh.loadProject(file.path);
          applyProject(validateProject(json));
          // rehydrate media items from asset/url sources
          for (const track of project.tracks) for (const clip of track.clips) {
            if (clip.src && clip.src.kind !== 'local' && !media.get(clip.src.mediaId)) {
              media.addAsset(clip.src.name || 'media', clip.src.url);
            }
          }
          toast(`Opened ${file.name}`, 'ok');
        } catch (err) { toast(`Could not open: ${err.message}`, 'err'); }
      });
      li.appendChild(loadBtn);
      list.appendChild(li);
    }
  } catch (err) {
    list.innerHTML = `<li class="muted">error: ${escapeHtml(err.message)}</li>`;
  }
}

async function refreshMediaPool() {
  const list = $('#gh-media-list');
  if (!gh.connected) { list.innerHTML = ''; return; }
  try {
    const assets = await gh.listMediaPool();
    $('#gh-media-count').textContent = assets.length ? `· ${assets.length} files` : '';
    list.innerHTML = assets.length
      ? assets.map((a) => `<li><span class="grow">${escapeHtml(a.name)}</span><span class="muted">${fmtBytes(a.size)}</span></li>`).join('')
      : '<li class="muted">Empty — cloud render uploads what it needs.</li>';
  } catch (err) {
    list.innerHTML = `<li class="muted">error: ${escapeHtml(err.message)}</li>`;
  }
}

async function refreshRenderReleases() {
  const list = $('#gh-render-list');
  if (!gh.connected) { list.innerHTML = ''; return; }
  try {
    const rels = await gh.listRenderReleases();
    $('#gh-render-count').textContent = rels.length ? `· ${rels.length}` : '';
    list.innerHTML = rels.length ? '' : '<li class="muted">No cloud renders yet.</li>';
    for (const rel of rels.slice(0, 10)) {
      const li = document.createElement('li');
      const when = new Date(rel.created).toLocaleString();
      li.innerHTML = `<span class="grow">${rel.tag} <span class="muted">${when}</span></span>`;
      for (const asset of rel.assets.slice(0, 2)) {
        const a = document.createElement('a');
        a.href = asset.url;
        a.download = asset.name;
        a.textContent = `↓ ${asset.name} (${fmtBytes(asset.size)})`;
        li.appendChild(a);
      }
      list.appendChild(li);
    }
  } catch (err) {
    list.innerHTML = `<li class="muted">error: ${escapeHtml(err.message)}</li>`;
  }
}

// ─────────────────────── about modal ───────────────────────
async function loadDesktopReleaseLink() {
  const el = $('#about-desktop');
  try {
    const rel = await gh.latestDesktopRelease();
    if (!rel || !rel.assets) { el.hidden = true; return; }
    const pick = ['x86_64.AppImage', 'amd64.deb', 'x86_64.rpm']
      .flatMap((s) => rel.assets.filter((a) => a.name.endsWith(s)))
      .sort((a, b) => b.size - a.size)[0];
    if (pick) {
      el.href = pick.browser_download_url;
      el.textContent = `Download desktop build ${rel.tag_name}`;
      el.hidden = false;
    }
  } catch { el.hidden = true; }
}

// ─────────────────────── misc ───────────────────────
function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function escapeAttr(s) { return escapeHtml(s).replace(/"/g, '&quot;'); }

boot();
