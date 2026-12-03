# FUNCUT on Kaggle — the Studio notebook

The repo already knew how to live in a notebook — [`docs/SANDBOX.md`](../docs/SANDBOX.md)
section 6: install into `/kaggle/working`, run `concat --mcp headless`, point an
agent at it. This directory is that path grown into what the notebook deserves:
three cells, a branded Studio, and both T4s spent.

## The three cells

| Cell | What it does | What it costs |
|---|---|---|
| **1 — Install** | Clones the repo, installs the newest published release (or builds `concat` from `main`), pre-fetches the AUTO EDIT core models | ~5 min release / ~40 min first source build — then skipped, because everything is kept in `/kaggle/working` |
| **2 — Studio** | Starts `concat --mcp headless` and serves the FUNCUT-branded web UI on a public link (credentials printed, not guessed) | stays running while you work |
| **3 — Demo** | Optional: one script in, one faceless short out, no clicking | one AUTO EDIT run |

Notebook settings: **GPU T4 x2**, Internet **ON**. Optional secret: `PEXELS_API_KEY`
(Add-ons → Secrets) — without a key the licensed live shelves refuse and the gather
fills from the project's bin (the forge's stills) and typography.

## What the Studio holds

- **AUTO EDIT** — the 22-stage register from a script and a brief: voice, transcription,
  the three-shelf gather, captions, motion, music, SFX, preview, revise, verify, watch,
  export, deliver. Treatments (the author's seat), the platform pack (`aspects`),
  monetized/licence-safe toggles, Kokoro voice and delivery.
- **IMAGE FORGE** — [Z-Image-Turbo](https://huggingface.co/Tongyi-MAI/Z-Image-Turbo)
  (Apache-2.0, 6B, 8 steps): the transformer on one T4, the text encoder and VAE on the
  other — **both cards work every image**. Native 1080×1920 for Shorts, 1920×1080 for
  long-form, 1:1 and 4:5. Real-ESRGAN 4× polish on the card with the room. *Storyboard
  the script* drafts one still per beat and files the batch into the project's bin —
  the gather's first shelf. SDXL mode runs one whole pipeline per card for twice the
  batch. On a machine with no CUDA the forge says so and closes; the editor keeps the
  edit it always ran.
- **DIRECTOR** — plan.json validated against the engine's own schema, the creative
  brief read/written on a project, treatments drafted from a script.
- **EXPORT** — CRF 18, preset slow (the house dial), h264/hevc/av1; on a T4 the encoder
  walk leads with NVENC.
- **MODELS** — the shelves read and stocked; the core set pre-fetches what a run spends
  (whisper base, the sound readers, the picture shelf, the TTS voices) so the preflight
  never meets the download budget's own ceiling; OpenVid's 937,957-clip research index
  (non-monetized runs only).
- **SYSTEM** — the machine named honestly: GPU topology, NVENC, disk truth, keys, and
  the **GPU critic** — the same SmolVLM2 weights the app ships, run on llama-server
  with `-ngl 99` through `FUNCUT_VLM_ENDPOINT`, lifting the craft critique from the
  flags engine to the strong one.

## Release or edge

`bootstrap.setup(mode=...)`:

- `"release"` — the newest **published** build. Minutes, and it is what a saved session
  re-uses.
- `"source"` — `concat` built from this repository's `main`, the work that is not in a
  release yet. The CI's own recipe (thin LTO, pinned natives, staged libraries, Geneva
  beside the binary) with `sccache` warmth kept in `/kaggle/working/.sccache`: the
  first session pays the ~40 minutes, later sessions a fraction of it.

The integration drives the MCP contract both builds serve, so a release install today
and an edge install tomorrow are the same Studio.

## The disks, spent once

`/kaggle/working` (~20 GB) is the only tree a *Save Version* keeps: the launcher, the
models, the edge build warmth, the edits. The scratch (`/kaggle/tmp`, ~73 GB) holds
what a session may lose: the cargo target dir, the HF cache for the big weights.
The choice is made once, in `funcut_kaggle/paths.py`.

## The package

```
kaggle/
  funcut-kaggle.ipynb      the notebook (pushed to Kaggle as "FUNCUT Studio")
  kernel-metadata.json     the pusher's own manifest
  funcut_kaggle/
    paths.py               where things live, and what survives
    bootstrap.py           install (release + edge), session env, smoke
    mcp.py                 the MCP stdio client (JSON-RPC 2.0)
    driver.py              auto_edit, exports, models, stock — named honestly
    gpu.py                 the two T4s: named, spent, never fought over
    imagen.py              the Image Forge (Z-Image split / SDXL dual / ESRGAN)
    vlm.py                 the critic on a T4 (-ngl 99)
    brand.py               the editor's own palette and type, in a browser
    studio.py              the Gradio app
    demo.py                the one-shot script→video demo
```

The MCP client speaks the same wire `scripts/auto_director.py` speaks, and is tested
against a mock that speaks it back; the Studio's panes are the same calls.

## Licences worth saying out loud

Z-Image-Turbo is Apache-2.0 (a monetized run may spend it), SDXL base is OpenRAIL++-M,
Real-ESRGAN's weights are BSD-3. FLUX.1-dev was measured and set aside: non-commercial,
and fp16-unstable on Turing anyway (diffusers#9096). The editor itself is AGPL-3.0.
