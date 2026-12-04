# FUNCUT Web — the GitHub Pages edition, in depth

The web edition of FUNCUT: the editor that runs on GitHub Pages, with
GitHub itself as the backend and a hybrid export that renders either in the
browser or on GitHub Actions — the user picks per export.

- **The app:** `web/` — zero-build static HTML/CSS/JS, no dependencies.
- **The deploy:** `.github/workflows/pages.yml`.
- **The cloud renderer:** `.github/workflows/render.yml` +
  `web/render/render_edl.py`.

## 1. The architecture

```
browser (GitHub Pages: web/)
   │
   │ save / load projects (JSON)          REST Contents API  → web-projects/
   │ upload source media (binary)         Releases API       → media-pool release
   │ dispatch a render                    Actions API        → Cloud Render workflow
   │ watch the run, fetch the result      Actions + Releases → render-N release
   │
   └─ local render (the other half of hybrid): canvas + WebAudio + MediaRecorder
```

There is no FUNCUT server anywhere in this design. GitHub Pages serves the
static app; the GitHub REST API is the database; Releases are the file store
(source media in, rendered MP4s out); Actions is the render farm. A token the
user pastes into the GitHub panel lives only in that browser's
`localStorage` and travels only to `api.github.com` and
`uploads.github.com`.

## 2. The editor

**Timeline.** Multi-track, untyped lanes (`overlay` / `video` / `audio`
kinds by default, add or remove freely). Track 0 is the top layer and draws
last, the way a layer stack works. Drag clips along time, trim either edge,
split at the playhead (`S`), duplicate (`D`), delete (`Del`), snap to the
playhead and neighbouring clip edges, zoom with the slider or `Ctrl+wheel`
around the cursor. Drag media from the library onto any lane, or
double-click it to drop it at the playhead on the first matching lane.

**Clips.** `video`, `image`, `audio`, `text`. Every clip carries:
start, duration, in-point, position x/y (fractions of the canvas), scale,
rotation, opacity, six color filters (brightness, contrast, saturation,
hue, blur, grayscale), volume and mute, an entrance animation (none, fade,
slide-left/right/up, zoom, pop) and an exit fade.

**Text.** Family (sans / serif / mono), weight, size, color, wrap width,
align, line height, letter spacing, plate (color + alpha), outline, shadow.
The browser composites it on canvas with exact wrapping.

**Presets.** The `funcut.*` motion shelf, rebuilt for the browser:
`funcut.title.card`, `funcut.lower-third`, `funcut.captions.pop`,
`funcut.stat.card`, `funcut.chapter.numbered`, `funcut.cta.endcard`, plus a
plain-text shelf. `funcut.captions.pop` uses the `.18` caption curve from
the ledger — the 0.82 → 1.055 → 1.0 back-out overshoot.

**Project.** Canvas presets (1080p to 4K, 9:16 and 1:1), FPS, background
color. Autosave to `localStorage` every mutation and every 5 seconds;
`Ctrl+S` saves a `.funcut.json` file; open puts one back. Undo/redo over 80
snapshots.

## 3. Hybrid export — the two halves

### Local (browser)

`exporter.js` builds an audio rig once: every media element gets a
`MediaElementSource` into a `MediaStreamDestination` (and to the speakers),
the preview canvas is captured with `captureStream(fps)`, and a
`MediaRecorder` records one real-time pass from t=0 to the end. MP4 where
the browser's recorder supports H.264 (Chrome 126+, Safari), WebM VP9/VP8
otherwise. Cancel mid-render. The output downloads as
`<project-name>.mp4/webm`. This works fully offline — no GitHub connection
needed at all.

### Cloud (GitHub Actions)

`cloud.js` walks the project and rewrites every source to something the
runner can fetch:

- local files → uploaded to the `media-pool` release (deduplicated by
  name+size+hash, remembered in `localStorage` so a re-render uploads
  nothing),
- remote URLs stay URLs (the runner downloads them),
- already-pooled assets stay put.

Then it saves the project to `web-projects/<slug>.funcut.json`, dispatches
the **Cloud Render** workflow with the chosen preset / fps / format /
quality, polls the run every six seconds, and on success links the rendered
file from the `render-<run-number>` release. Every step is logged in the
export panel, with the run URL for the full log on GitHub.

## 4. The cloud renderer (`render_edl.py`)

A pure-stdlib EDL → FFmpeg compiler. It reads the same JSON the browser
saves, so there is one project format everywhere:

- a black canvas the size of the project (or the chosen preset),
- video/image clips: input seek (`-ss`), fps normalization, rotation,
  `eq` color chain, box blur, contain-fit into the clip's scaled box,
  alpha fades (`fade=…:alpha=1` over `yuva420p`), opacity via
  `colorchannelmixer=aa`, then chained `overlay`s with
  `enable='between(t,start,end)'`; slide entrances animate in the overlay
  x/y expressions,
- text clips: `drawtext` chains with exact font files (DejaVu family on the
  runner), plate, outline, shadow and an alpha expression
  `clip((t-S)/FI,0,1)*clip((E-t)/FO,0,1)`,
- audio: per-clip `volume` + `adelay`, one `amix` (normalize=0),
- encoders: x264 (crf 26/21/17 by quality, `+faststart` + AAC) or
  VP9/Opus; GIF via the palettegen/paletteuse pair at 12 fps,
- a 2 GiB download guard, per-source download caching, and errors that
  name the clip and the reason.

Its honest v1 limits are printed at the top of the file: zoom/pop
entrances degrade to fades in the cloud path (slides animate), text wrap is
measured by average character width, and blur is a box blur.

## 5. GitHub Pages deployment

`pages.yml` runs on every push to `main` that touches `web/**`. Its first
step POSTs `build_type: workflow` to the Pages API with the workflow's own
`pages: write` token — the site enables itself on the first run (409 once
it exists is fine). Then the official `configure-pages` /
`upload-pages-artifact` / `deploy-pages` actions deploy `web/` as the site
root. If a repository policy blocks that auto-enable, the workflow logs a
warning and the one-click fallback is Settings → Pages → Source: GitHub
Actions → re-run.

## 6. Security posture

- No token is ever committed, embedded or proxied: the token is per-browser
  (`localStorage`), sent only to GitHub's own API hosts.
- The static site never carries secrets — a public Pages deployment is safe
  by construction.
- URL media is fetched through CORS so the canvas stays untainted for local
  capture; when a host blocks CORS the app says so and the cloud path still
  works, because the runner downloads server-side.
- The 2 GiB download guard in the renderer stops a runaway URL input.

## 7. Roadmap (honest)

- WebCodecs offscreen export (faster-than-realtime local rendering).
- `xfade` transition support on the cloud path.
- The `funcut-motion-engine` (fme) on Actions for HTML/CSS/JS motion comps —
  the same hybrid, one engine deeper.
- Autosave of the media library alongside the project in the repo.
