# webapp — the desktop editor window, compiled for the browser

**Live:** <https://coreselfmastery.github.io/FUNCUT/>

This is not a web edition of FUNCUT. It is **the desktop editor itself**:
the Pages workflow compiles the same `.slint` tree the `concat` binary
shows on a desk (`src/crates/concat/ui`) — the same GUI, the same fonts,
the same 26 locales, the same project model (`concat-project`) — to
WebAssembly and serves it on GitHub Pages. When the desktop app's GUI
changes in the repository, the site changes with it: the workflow deploys
on every `main` commit that touches the GUI, and on every release.

## What is the same

| Part | Where it comes from |
|---|---|
| The window, every pane, the timeline, the dialogs, the theme | `src/crates/concat/ui/**` — compiled unchanged |
| The words, all 26 languages | `src/crates/concat/locales/**` — the same files, the same keys |
| The fonts (Hanken Grotesk, the 41 base faces, the script fallbacks) | `src/crates/concat-text/fonts/**` — the same bytes, registered the same way |
| The project document | `concat-project` — a project made here is a project the desktop app opens |
| The launch screen | create, open, forget, search, sort — the same sheet, same chips, same frame ladders |
| Settings | the same sheet: language, theme, accent — kept in the browser |

## What a browser cannot do (yet)

The desktop app's engine — FFmpeg probes and renders, the AI captions and
voices, the GPU compositor, the model downloads — is native. In the
browser build those verbs answer with a notice instead of pretending:
import, export, text-to-speech and the engine-side settings say what they
need. Media import, timeline editing against the real document model and
a GitHub-backed project store are the next layers on this same GUI, not
a different editor.

## The build

The crate is standalone (not a workspace member) so the engine's CI lane
never builds it; only the Pages workflow does:

```sh
rustup target add wasm32-unknown-unknown
cargo build --manifest-path webapp/Cargo.toml \
  --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir webapp/pkg --out-name funcut_web \
  webapp/target/wasm32-unknown-unknown/release/funcut_web.wasm
cp webapp/index.html webapp/pkg/
# serve webapp/pkg over HTTP and open it
```

Slint 1.18.1 is pinned to the exact version the desktop's lockfile
carries, so the browser's GUI is compiled by the same compiler version
as the desk's. The build profile mirrors the desktop's own memory
profile for the window crate (opt-level 1, 256 codegen units, thin LTO,
line tables) — the Slint compiler's output is one enormous module, the
thing that profile was written for.

## Why the old `web/` edition is gone

The first Pages edition (`web/`, removed) was a separate hand-written
browser editor with a different GUI. That is not what this site is:
this site is the desktop app's window itself. Same editor, same GUI.

License: AGPL-3.0-or-later, like the rest of FUNCUT.
