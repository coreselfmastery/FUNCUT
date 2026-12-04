# FUNCUT Web — the browser edition

**Live:** `https://<owner>.github.io/<repo>/` (this repo: <https://coreselfmastery.github.io/FUNCUT/>)

FUNCUT Web is the video editor that runs on **GitHub Pages** with **GitHub itself as the whole backend** — no server, no account, no database. The desktop editor is Rust + Slint and Linux-native ([the main README](../README.md)); this edition carries the timeline, text, presets and export story to any browser.

The full manual lives at [`docs/FUNCUT-WEB.md`](../docs/FUNCUT-WEB.md).

## What it is

- A multi-track timeline editor — video, image, audio and text clips; drag, trim, split, duplicate; per-clip transform, color, fades and entrance animations.
- FUNCUT-style text and motion presets (`funcut.title.card`, `funcut.lower-third`, `funcut.captions.pop`, `funcut.stat.card`, `funcut.chapter.numbered`, `funcut.cta.endcard`), including the `.18` back-out overshoot pop.
- **Hybrid rendering — you pick, per export:**
  - **Local render** — in this browser, canvas + MediaRecorder, works offline, MP4 where the browser supports it (WebM otherwise).
  - **Cloud render** — on GitHub Actions: the project JSON goes to `web-projects/`, local media uploads to the `media-pool` release, the [`Cloud Render`](../.github/workflows/render.yml) workflow compiles the timeline with FFmpeg (`web/render/render_edl.py`) and publishes the result to a `render-N` release.
- **GitHub as the backend**:
  | Need | GitHub feature |
  |---|---|
  | Hosting | GitHub Pages (`web/`, deployed by the [`Pages`](../.github/workflows/pages.yml) workflow) |
  | Project storage | REST Contents API — `web-projects/*.json` |
  | Media storage | Releases — the `media-pool` release |
  | Compute | GitHub Actions — the Cloud Render workflow |
  | Rendered outputs | Releases — `render-N` |

The token you paste into the GitHub panel is stored **only in that browser's `localStorage`** and is sent only to `api.github.com` / `uploads.github.com`. It is never written into the repository. A public Pages site never carries a token.

## Layout

```
web/
├── index.html            the editor shell
├── style.css             the dark editor theme
├── js/
│   ├── model.js          project data model, undo, ids
│   ├── media.js          media library: files, URLs, release assets
│   ├── preview.js        canvas compositor + playback clock
│   ├── timeline.js       tracks, clips, drag/trim/split, ruler, zoom
│   ├── inspector.js      clip + project property panels
│   ├── presets.js        the text/motion preset shelf
│   ├── exporter.js       local render (captureStream + MediaRecorder)
│   ├── github.js         REST client: projects, releases, actions
│   ├── cloud.js          cloud render orchestration (upload → dispatch → poll)
│   └── main.js           wiring, shortcuts, autosave
└── render/
    └── render_edl.py     EDL → FFmpeg compiler, run by GitHub Actions
```

Zero build step, zero npm dependencies — the same doctrine as the FUNCUT tree: what is committed is what runs.

## Development

Open `web/index.html` — that is the entire setup. Serve it over HTTP if you want the manifest and clean module paths:

```sh
python3 -m http.server -d web 8080   # http://localhost:8080
```

Test the cloud renderer locally (needs `ffmpeg`/`ffprobe` on PATH):

```sh
python3 web/render/render_edl.py --project my.funcut.json --media-dir media --out out.mp4
python3 web/render/render_edl.py --project my.funcut.json --dry-run   # print the ffmpeg command
```

## First deployment

The `Pages` workflow enables and deploys the site by itself on its first run. If a first run is red with *Pages site not enabled*: **Settings → Pages → Build and deployment → Source: GitHub Actions**, then re-run the workflow — after that every push to `main` under `web/**` redeploys automatically.

## Honest limits (v1)

- The cloud renderer animates `slide-*` entrances; `zoom` and `pop` degrade to fades there (the browser renders all of them exactly).
- Cloud text wrapping is measured with an average character width, not font metrics.
- Local render captures in real time (a 60-second timeline takes 60 seconds) and records exactly what the preview composites.
- Media from hosts that block CORS may not preview cross-origin; cloud render still works (the runner downloads server-side).

License: AGPL-3.0-or-later, like the rest of FUNCUT.
