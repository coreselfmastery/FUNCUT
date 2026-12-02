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
| `chromium_motion.py` | the engine: CDP client (stdlib websocket), render orchestration, ffmpeg encode, the geneva CLI protocol |
| `runtime.js` | the in-page interpreter: DOM build, eased keyframes (bezier/steps/linear()/springs), word timing, masks, the frozen clock |
| `templates.js` | the scene system: 32 premium HTML/CSS/JS motion templates (`scene list` for the JSON catalog) — backgrounds (gradient-mesh, particle-field, aurora, starfield, grid-plexus, film-grain, vignette), titles (cinematic-title, kinetic-type, bold-impact, glitch-text, neon-outline, typewriter, logo-sting), captions (caption-pop, lower-third, chapter-chip), data storytelling (quote-card, stat-counter, progress-bar, stats-triptych, ticker), transitions and effects (shape-wipe, zoom-punch, light-sweep, confetti-burst, rhythm-bars, split-bars, marquee-words, barcode-scan, hud-frame, cta-subscribe) |
| `install.sh` | fetches chrome-headless-shell + a pinned OFL font set |
| `tests/run_tests.py` | the conformance suite (protocol, determinism, farm, scenes) |

## Verbs

The geneva CLI surface: `--version · probe · explain · guide · validate [--
probe] · frame --at · render [-o %04d.png | -o file.mp4] [--frames a..b] [--
audio-only] · plan --parts · join [--audio]`, plus the scene layer:
`scene list · scene demo · scene render`.

## Determinism contract

Frames are a pure function of (document, t): the wall clock is frozen inside
the page (`Date.now`, `performance.now`, rAF, timers all virtual), CSS
animations are paused and seeked through the Web Animations API, clips are
never unmounted (visibility, not display), text has no composited-layer
promotions, fonts are prewarmed for every weight a render can flip to, and
fresh-page renders are byte-identical. Verified per release by the suite.

License: AGPL-3.0-or-later, same as the editor.
