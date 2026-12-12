<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors -->

# The framework shelf — free composition for FUNCUT's AI and its humans

The chromium engine does not hand the AI a template list. It hands it the
JavaScript ecosystem: a **pinned shelf of 22 libraries** (plus the web
platform itself), imported from local bytes, executed under a frozen
virtual clock, deterministic to the byte. A scene track or a timeline clip
carries **real code** — TypeScript, TSX, JSX or plain ESM — and the engine
compiles it, imports it and drives it. Compose with React and Tailwind,
animate with GSAP or anime.js, draw with three.js, PixiJS, p5.js,
paper.js, D3 or opentype.js, simulate with Rapier (3D WASM) or matter-js
(2D), sequence music with Tone.js, shader with GLSL and (where the
machine's Chromium brings WebGPU) WGSL — **all in one video**.

`scene demo --free` is the proof: 14 code tracks, 22 libraries, one
52-second compendium, byte-deterministic across runs.

## The shelf

| library | version | import | global |
| --- | --- | --- | --- |
| react | 18.3.1 | `react` (+ `react/jsx-runtime`) | — |
| react-dom | 18.3.1 | `react-dom`, `react-dom/client` | — |
| three.js | 0.169.0 | `three` | — |
| @react-three/fiber | 8.17.10 | `@react-three/fiber` | — |
| @react-three/drei | 9.114.3 | `@react-three/drei` | — |
| @react-three/rapier | 1.4.0 | `@react-three/rapier` | — |
| pixi.js | 8.6.6 | `pixi.js` | — |
| gsap (+ Text, MotionPath) | 3.13.0 | `gsap` | `gsap` |
| anime.js | 3.2.2 | `animejs` | `anime` |
| p5.js | 1.11.13 | `p5` | `p5` |
| paper.js | 0.12.17 | `paper` | `paper` |
| opentype.js | 1.3.4 | `opentype.js` | `opentype` |
| tone.js | 15.0.4 | `tone` | `Tone` |
| d3 | 7.9.0 | `d3` | `d3` |
| curtains.gl | 8.1.6 | `curtains.gl` | `Curtains` |
| lottie-web | 5.12.2 | `lottie-web` | `lottie` |
| matter-js | 0.20.0 | `matter-js` | `Matter` |
| @babel/standalone | 7.26.4 | `@babel/standalone` | `Babel` |
| tailwind (Play engine) | 3.4.16 | — | `tailwind` |

Plus the platform: HTML5, CSS (the whole engine — gradients, blend modes,
backdrop-filter, clip-path, 3D transforms), SVG, Canvas 2D, WebGL2/GLSL,
WebGPU/WGSL where `navigator.gpu` exists, WebAudio under the virtual
clock. `frameworks` lists the shelf; `frameworks --probe` loads it in a
live page and reports what the machine can do.

Aliases an author may use: `tailwind`, `typescript`, `babel`, `r3f`,
`fiber`, `drei`, `rapier`, `curtains`, `pixi`.

## Where code lives

**A scene code track** (the free-composition layer):

```json
{ "code": "<the module source>", "lang": "tsx",
  "frameworks": ["react", "drei", "three"],
  "at": 12, "duration": 4.5, "z": 10, "params": { ... } }
```

**A timeline html clip module** (the engine-protocol door — any clip the
editor or the auto-edit composes can carry it):

```json
{ "kind": "html", "width": "100%", "height": "100%",
  "lang": "ts", "frameworks": ["gsap"], "module": "<the module source>" }
```

The module may import anything on the shelf (`import { Canvas } from
"@react-three/fiber"`); imports resolve to the vendored bytes through the
engine's import map — never the network. TS/TSX/JSX compile in-page
through Babel when `lang` says so. `ctx` is a module-scope binding:

```
ctx = { root, params, assets, theme, W, H, width, height, fps, duration, api }
```

`root` is the track's own layer (a scene track) or the clip's box (a
timeline clip). The module may also `export default async function
setup(ctx)` (or `export function setup`) for async work — a WASM physics
init, a fetch — and the build waits for it.

## The law: a frame is a pure function of t

- Animate with `chromium.onFrame(t)`; `t` is the track's own local time.
- Never accumulate state across frames. **Seek**: rebuild by advancing
  your own simulation from 0 to t inside onFrame (the rapier and
  matter-js tracks in the showcase are the worked examples).
- GSAP/anime timelines: build them paused, then `tl.time(t)` /
  `tl.seek(t * 1000)` per frame.
- R3F: `frameloop` default — its loop rides the engine's virtual rAF,
  one tick per frame; read `chromium.time` inside `useFrame`.
- p5: instance mode with `noLoop()`, then `p.redraw()` from onFrame.
- three/PixiJS/curtains: WebGL under software raster (byte-stable);
  PixiJS takes `preference: "webgl"` (the WebGPU backend is not
  determinism-safe under SwiftShader).
- Tone.js: `AudioContext.currentTime` **is** the virtual clock; draw
  from `t`, don't rely on real playback.
- `Math.random` is a seeded PRNG, reset per build: unseeded randomness
  (drei's stars, particle fields) is the same in every worker and run.
- Fonts: `fetch("/gc-fonts/<Family>.ttf")` reaches the engine's staged
  set (opentype.js loads from there).
- WGSL: probe `navigator.gpu` first (`frameworks --probe` reports it),
  and fall back to WebGL2.

A module that fails to compile, import or set up fails the **build**
loudly — never a silent blank layer. `validate` refuses unknown framework
names and wrong `lang`s before a render starts.

## Determinism contract (what the suite proves)

Same document + same frame index → byte-identical PNG, in a fresh page,
in any worker, in any order. The virtual clock owns `Date.now`,
`performance.now`, rAF, timers and `AudioContext.currentTime`; CSS
animations are paused and seeked; grayscale AA everywhere; one seeded
`Math.random` per build; module imports resolve to local pinned bytes.
Verified per release by `tests/run_tests.py` (26 checks, including the
all-shelf import probe and the free-scene render).

## Setup

`install.sh` pins the shelf once (~12 MB; `fetch-vendor.py` verifies
sha256 on re-run). Offline machines simply lack the shelf — timelines
and scenes that never name a framework never touch it. Kaggle and the
one-command stack (`setup-funcut.sh`) bring it in automatically.

## Licenses

MIT/ISC/OFL except p5.js (LGPL-2.1 — bundled unmodified, source
available at the pinned URL) — recorded in `vendor/manifest.json` per
library and in the repo's `THIRD_PARTY_NOTICES.md`.
