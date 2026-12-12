# FUNCUT on Kaggle — the Studio notebook

The repo already knew how to live in a notebook — [`docs/SANDBOX.md`](../docs/SANDBOX.md)
section 6: install into `/kaggle/working`, run `concat --mcp headless`, point an
agent at it. This directory is that path grown into what the notebook deserves:
three cells, a branded Studio, both T4s spent, both cuts shipped, and the edit
handed back as a **project file**.

## The three cells

| Cell | What it does | What it costs |
|---|---|---|
| **1 — Install** | Builds `concat` from this repository's `main` (the default — the work that is not in a release yet), stages the **chromium motion engine**, pre-fetches the AUTO EDIT core models, and runs the wire self-test against a mock that speaks the same protocol | ~40 min first source build — then skipped, because everything is kept in `/kaggle/working` |
| **2 — Studio** | Starts `concat --mcp headless` and serves the FUNCUT-branded web UI on a public link (credentials printed, not guessed) | stays running while you work |
| **3 — Demo** | Optional: one script in, **both cuts** out — 9:16 short and 16:9 long-form, one spoken take, masters plus both project zips | two AUTO EDIT runs |

Notebook settings: **GPU T4 x2** (the push manifest asks for it by name), Internet
**ON**. Optional secret: `PEXELS_API_KEY` (Add-ons → Secrets) — without a key the
licensed live shelves refuse and the gather fills from the project's bin (the
forge's stills) and typography.

## The same editor the GUI is

The register is the GUI's own: `auto_edit` over MCP runs the same 22-stage
program the window's button runs — preflight, handoff, script voice, audio
repair, transcription, voice signals, survey, understanding, plan, timeline,
the three-shelf gather, captions, motion, music, SFX, preview, revise,
timeline-ready, export, verify, watch, deliver. Nothing is a re-implementation;
the Studio drives the same tools over the same wire. The notebook runs the
**merged `main`** — the same tree release .19 ships, not a side branch.

**The motion is the .19 register's own.** The bootstrap stages
`chromium-engine` (chrome-headless-shell + the pinned OFL fonts, kept in
`/kaggle/working`) and points `CONCAT_CHROMIUM_BIN` at its wrapper, so every
motion bake, frame, preview and reel renders through headless Chromium —
the full web platform, deterministic JS animation — and its encode leads
with NVENC where the driver answers (both T4s). The engine is pure stdlib
Python and its raster is deliberately deterministic (same frame, same
bytes); the GPU is spent where it is honest: the encode. On a PC the same
engine runs on CPU with libx264 — the pipeline does not change, only the
room.

**The machine is one budget.** The *steward* (`funcut_kaggle/steward.py`)
makes the rule explicit: while a register walk runs, it owns the machine —
the image forge's pipelines unload (`torch.cuda.empty_cache()` after), a
running GPU critic stops, and the 22 stages find both cards and the RAM
free for NVENC and the whisper/ggml lanes. Nothing is lost: the forge
reloads lazily on its next batch and the critic restarts from the System
tab. On a CPU machine the steward's answer is its honest nothing.

**The voice is real.** The engine's own script-voice stage speaks with voice 8
and a delivery it derives from the arc; the Studio and the demo speak the
script *first* — the same `tts_generate`/`media_probe`/`media_import`/`track_add`/`clip_add`
walk, with the voice (Kokoro 0-52), delivery and speed **you** picked — and
the register then spends the take it finds on the timeline. The
[self-test](#the-self-test) proves the call order call by call.

## The project file — the Premiere-shaped hand-off

The register's deliver stage writes the run's records beside the master inside
the project folder. That folder *is* the editable deliverable: `concat.json`
is the timeline the way a `.prproj` is a timeline, the bins carry the media
the cut spends, and a FUNCUT desktop install opens it with **File → Open** —
every clip, caption, treatment and key where the run left it.

- Every AUTO EDIT run packages its project automatically — the download
  lands under the run's summary, and in the **DELIVER** tab's table.
- The **DELIVER** tab packages any project by hand, serves any archive
  from the table, and sweeps the old ones.
- The zips live in `/kaggle/working/deliveries` — the notebook's Output
  tab serves them after the session ends.

## Both cuts

A 16:9 edit is a different edit, not a crop: the demo speaks the script once
and runs the register twice — a **9:16 short** (1080×1920) and a **16:9 cut**
(1920×1080) — each with its own gather, captions and master, both projects
packaged. The AUTO EDIT pane's *Platform pack* adds companion exports
(`aspects`) to a single run for the frames between.

## What the Studio holds

- **AUTO EDIT** — the 22-stage register from a script, a brief and a voice
  (0-52, delivery, speed). Treatments (the author's seat), the platform pack,
  monetized/licence-safe toggles.
- **IMAGE FORGE** — [Z-Image-Turbo](https://huggingface.co/Tongyi-MAI/Z-Image-Turbo)
  (Apache-2.0, 6B, 8 steps): the transformer on one T4, the text encoder and
  VAE on the other — **both cards work every image**. Native 1080×1920 for
  Shorts, 1920×1080 for long-form, 1:1 and 4:5. Real-ESRGAN 4× polish on the
  card with the room. *Storyboard the script* drafts one still per beat and
  files the batch into the project's bin — the gather's first shelf. SDXL
  mode runs one whole pipeline per card for twice the batch. On a machine
  with no CUDA the forge says so and closes; the editor keeps the edit it
  always ran.
- **DELIVER** — the project as a file: package, download, sweep.
- **DIRECTOR** — plan.json validated against the engine's own schema, the
  creative brief read/written on a project, treatments drafted from a script.
- **EXPORT** — CRF 18, preset slow (the house dial), h264/hevc/av1; on a T4
  the encoder walk leads with NVENC.
- **MODELS** — the shelves read and stocked; the core set pre-fetches what a
  run spends (whisper base, the sound readers, the picture shelf, every TTS
  voice) so the preflight never meets the download budget's own ceiling;
  OpenVid's 937,957-clip research index (non-monetized runs only).
- **SYSTEM** — the machine named honestly: GPU topology, NVENC, the motion
  engine the session env wires, disk truth, keys, and the **GPU critic** —
  the same SmolVLM2 weights the app ships, run on llama-server with
  `-ngl 99` through `FUNCUT_VLM_ENDPOINT`, lifting the craft critique from
  the flags engine to the strong one.

## The self-test

`funcut_kaggle/selftest.py` is the proof the client side is right before a
GPU-minute is spent: a mock `concat --mcp headless` — a Python child that
answers the same newline-delimited JSON-RPC the Rust server answers — serves
a scripted session, and the driver's every path is driven against it:
the handshake, the pre-voice walk (the caller's dial, the engine's own call
order, the butt-join cursor), `auto_edit` with the take placed, the delivery
(the timeline, the master and the report inside the zip), and the demo's
both-cuts shape. Twenty-five checks; the notebook's first cell runs it after the
install, so a broken wire is named before the first real run.

## Release or edge

`bootstrap.setup(mode=...)`:

- `"source"` (the default) — `concat` built from this repository's `main`,
  the work that is not in a release yet, which is the work the notebook
  exists to spend. The CI's own recipe (thin LTO, pinned natives, staged
  libraries, the chromium engine beside the binary) with `sccache` warmth kept in
  `/kaggle/working`: the first session pays the ~40 minutes, later sessions
  skip straight past it (`refresh=True` rebuilds when `main` has moved).
  After the build, one MCP session pre-fetches the core model set, so the
  first run does not pay the downloads inside its own preflight.
- `"release"` — the newest **published** build. Minutes, and it is what a
  saved session re-uses.

The integration drives the MCP contract both builds serve, so a release
install today and an edge install tomorrow are the same Studio.

## The disks, spent once

`/kaggle/working` (~20 GB) is the only tree a *Save Version* keeps: the
launcher, the models, the edge build warmth, the edits, the deliveries. The
scratch (`/kaggle/tmp`, ~73 GB) holds what a session may lose: the cargo
target dir, the HF cache for the big weights. The choice is made once, in
`funcut_kaggle/paths.py`.

## The package

```
kaggle/
  funcut-kaggle.ipynb      the notebook (pushed to Kaggle as "FUNCUT Studio")
  kernel-metadata.json     the pusher's own manifest (T4 x2, by name)
  funcut_kaggle/
    paths.py               where things live, and what survives
    bootstrap.py           install (source + release), session env, smoke
    mcp.py                 the MCP stdio client (JSON-RPC 2.0)
    driver.py              the wire's every tool — and the pre-voice walk
    deliver.py             the project packaged as a file
    gpu.py                 the two T4s: named, spent, never fought over
    imagen.py              the Image Forge (Z-Image split / SDXL dual / ESRGAN)
    vlm.py                 the critic on a T4 (-ngl 99), taken down by pid
    steward.py             the model steward: the register owns the machine
    brand.py               the editor's own palette and type, in a browser
    studio.py              the Gradio app
    demo.py                the one-shot script -> both cuts -> project files
    selftest.py            the mock wire, and the paths proven on it
```

The MCP client speaks the same wire `scripts/auto_director.py` speaks, and is
tested against a mock that speaks it back; the Studio's panes are the same
calls.

## Licences worth saying out loud

Z-Image-Turbo is Apache-2.0 (a monetized run may spend it), SDXL base is
OpenRAIL++-M, Real-ESRGAN's weights are BSD-3. FLUX.1-dev was measured and
set aside: non-commercial, and fp16-unstable on Turing anyway (diffusers#9096).
The editor itself is AGPL-3.0.
