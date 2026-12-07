<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors -->

# geneva-chromium — the Chromium motion engine for FUNCUT

A drop-in replacement for the `geneva` motion sidecar that renders the same
timeline v1.1 documents through **headless Chromium**, unlocking the full web
platform for motion design: complete CSS (conic/radial gradients,
backdrop-filter, blend modes, clip-path, 3D transforms, variable fonts), SVG,
and **deterministic JavaScript animation** driven by an injected virtual clock —
the Remotion / HyperFrames authoring model.

## Why

The stock sidecar is closed-source and browserless; its documented limits
(no path drawing, no conic gradients, px/%-only keyframes, no animatable
font weight, no JS) capped what an auto-edit could express. Chromium has none
of those limits. This engine speaks the exact CLI protocol the Rust side
already emits, so no editor code changes: point the env var and every
motion bake, frame, preview, reel and farm render upgrades.

## Use

```bash
cd chromium-engine && ./install.sh        # fetches chrome-headless-shell + OFL fonts
export CONCAT_GENEVA_BIN="$PWD/geneva-chromium"
concat                                    # all motion now renders through Chromium
```

Works on a laptop CPU (1 worker per ~1.6 GB), uses every core it finds, and
picks NVENC automatically when GPUs exist (both T4s on Kaggle).

## Layout

| file | role |
| --- | --- |
| `geneva-chromium` | the wrapper binary `CONCAT_GENEVA_BIN` points at |
| `chromium_motion.py` | the engine: CDP client (stdlib websocket), the stage server (a localhost origin so ES modules and fetch work), render orchestration, ffmpeg encode, the geneva CLI protocol |
| `frameworks.js` | the free-composition runtime: TS/TSX compile, blob-import, settle pump, the module contract |
| `free_showcase.py` | the all-frameworks compendium scene (`scene demo --free`) |
| `fetch-vendor.py` | pins the 22-library shelf into `vendor/` with sha256 (closure-resolved, network-free at render) |
| `runtime.js` | the in-page interpreter: DOM build, eased keyframes (bezier/steps/linear()/springs), word timing, masks, the frozen clock |
| `templates.js` | the scene system: 32 premium HTML/CSS/JS motion templates (`scene list` for the JSON catalog) — backgrounds (gradient-mesh, particle-field, aurora, starfield, grid-plexus, film-grain, vignette), titles (cinematic-title, kinetic-type, bold-impact, glitch-text, neon-outline, typewriter, logo-sting), captions (caption-pop, lower-third, chapter-chip), data storytelling (quote-card, stat-counter, progress-bar, stats-triptych, ticker), transitions and effects (shape-wipe, zoom-punch, light-sweep, confetti-burst, rhythm-bars, split-bars, marquee-words, barcode-scan, hud-frame, cta-subscribe) |
| `install.sh` | fetches chrome-headless-shell + a pinned OFL font set |
| `tests/run_tests.py` | the conformance suite (protocol, determinism, farm, scenes) |

## Verbs

The geneva CLI surface: `--version · probe · explain · guide · validate [--
probe] · frame --at · render [-o %04d.png | -o file.mp4] [--frames a..b] [--
audio-only] · plan --parts · join [--audio] · frameworks [--probe]`, plus the
scene layer: `scene list · scene presets · scene preset <id> · scene clip <id>
[--at s] [--duration s] [--params JSON] · scene demo [--free] [--quick] ·
scene render`. `scene clip` is the director's seam: any template or preset,
resolved without a browser into the ready timeline html clip (the `module`
door) the Rust side's comp model bakes — the same clip the auto edit
pipeline's Motion stage and the AI agent drive through `motion_scenes` /
`motion_bake {scene}`.

## The framework shelf — free composition, no templates

22 pinned JavaScript libraries — React, react-dom, three.js, React Three
Fiber, drei, Rapier (deterministic WASM physics), PixiJS, GSAP (+Text/
MotionPath), anime.js, p5.js, paper.js, opentype.js, Tone.js, D3,
curtains.gl, lottie-web, matter-js, Babel (TypeScript/TSX in-page) and
the Tailwind Play engine — plus the full web platform (HTML5, CSS, SVG,
Canvas, WebGL/GLSL, WebGPU/WGSL where present). Scene tracks and timeline
html clips carry **real code** (`code` / `module` + `lang` + `frameworks`),
compiled and imported against local vendored bytes under the frozen
virtual clock: byte-deterministic, offline, one video, every library.
`scene demo --free` is the 14-track, 22-library compendium.
**docs/FRAMEWORKS.md** is the authoring law; `frameworks` lists the shelf
and `frameworks --probe` reports what the machine's page can do.

## Where it is proven

- **This repo's suite**: 26 checks, `tests/run_tests.py` — including the
  all-shelf live import probe, a 4-framework byte-determinism proof
  (48/48 frames identical across two renders) and the free-scene render.
- **InstaBox (PC-class, 4 vCPU, system Chromium, no GPU)**: the full
  26-check suite green and the whole 22-library compendium rendered
  (432 frames in 134s) — the no-GPU laptop case.
- **Kaggle kernel v3** (dual T4): the compendium renders beside the
  auto-edit as `all-frameworks-showcase.mp4`.

## Determinism contract

Frames are a pure function of (document, t): the wall clock is frozen inside
the page (`Date.now`, `performance.now`, rAF, timers all virtual), CSS
animations are paused and seeked through the Web Animations API, clips are
never unmounted (visibility, not display), text has no composited-layer
promotions, fonts are prewarmed for every weight a render can flip to, and
fresh-page renders are byte-identical. Verified per release by the suite.

License: AGPL-3.0-or-later, same as the editor.
