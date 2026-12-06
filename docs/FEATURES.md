# FEATURES — the whole inventory, read from the source

> **This is the canonical status page.** When any other document disagrees
> with the counts or the state of a feature here, this page wins. It is
> verified against the source tree and its tool count is held to the code
> by a test (`tools.rs::the_documents_tool_count_is_the_catalogues_own`).
> Other status documents — `KNOWN_ISSUES.md`,
> `docs/COMPLETION-AUDIT-2026-11-16.md`,
> `docs/DIRECTOR-COMPLETION-TRACKER.md`,
> `docs/DIRECTOR-INTEGRATION-PLAN.md` — carry dated detail and should link
> here rather than restate a count.
>
> Each feature below may be at one of four levels, and a feature is only
> "done" at the last:
> **Implemented** (code exists) · **Connected** (the editor or director
> actually calls it) · **Tested** (an integration test exercises the whole
> operation) · **Accepted** (a real project proves it on the target
> machine). A panel or a function existing is level one, not done.

This page lists everything FUNCUT is, verified against the source tree (not
against marketing or README claims): every tool an agent can call, every page
the window shows, every engine, library, model and skill. Counts are exact and
were re-derived from the code for this page. Where a thing is documented in
detail elsewhere, the link says so.

The one-paragraph version: FUNCUT is the Concat editor (a native Rust, GPU
composited, CapCut-class video editor for Linux) tuned for small machines,
plus an agent stack bolted onto it — a built-in MCP server with **122 tools**,
an analysis/sense layer, an emotion-driven edit pipeline with a brand kit, a
motion-graphics engine with its own sidecar, and two Claude skills (a director
that runs a 30-phase measured pipeline, and maestro, a vendored design and
film judgment library) — all drivable from a Forge page inside the editor
with one click.

## The numbers

| What | Count | Where it lives |
| --- | --- | --- |
| MCP tools | **122** | `src/crates/concat-mcp/src/tools.rs` (`catalogue()`) |
| JSON-RPC API methods | 52 requests + 7 progress notifications | `src/crates/concat-api/src/message.rs` |
| Core edit commands (`edit.apply` ops) | **56** plus `batch`, the atomic wrapper | `src/crates/concat-project/src/commands/mod.rs` |
| Effect/filter/transition/audio packages | **327** = 57 filters + 123 effects + 122 transitions + 25 audio | `src/crates/concat-effects/packages/` |
| Text presets | 31 named + default | `src/crates/concat/text-presets/` |
| Motion presets | **33** | `src/crates/concat-motion/src/presets.rs` |
| Motion authoring ops | **31** | `src/crates/concat-motion/src/authoring.rs` |
| Bundled CC0 sounds | 530 (16 MB, 12 categories; 110 of them designed in-repo — the 100-sound Hollywood pack and ten risers and sweeps) | `audio/` |
| BGM library | 1,025 CC0 tracks (FreePD) + 166 MobyGratis (**non-commercial only**) | fetched on demand |
| Stock clips (OpenVid) | 937,957 — the OpenVid-1M **research dataset**, not rights-cleared stock | ~435 MB local index, fetched per clip |
| Stickers | 1,285 (Fluent Emoji, MIT) | ~135 KB index, fetched per sticker |
| Bundled fonts | 41 title faces + 6 script fallbacks + UI face | `src/crates/concat-text/src/lib.rs` |
| UI languages | 26 | `src/crates/concat/src/i18n.rs` |
| Rebindable keyboard actions | 30 | `src/crates/concat/src/keymap.rs` |
| Director-skill prompt playbooks | 27 | `.claude/skills/funcut-director/prompts/` |
| maestro reference modules | 28 over 10 corpora; **157** shot cards | `.claude/skills/maestro/` |
| Whisper models offered | 6 (tiny.en/tiny/base.en/base/small.en/small) | `src/crates/concat-speech/src/transcribe.rs` |
| Neural models in the engine | 9 ONNX + 1 compiled-in | see *Models* below |
| Library pages in the window | 14 | `src/crates/concat/ui/workspace/media-pane.slint` |

## The engine

Everything upstream Concat is, verified in this tree:

- **Timeline.** Multi-track, multi-timeline (sequences as tabs), untyped lanes
  (any media on any lane), magnetic mode, ripple edits, snapping, trim-follow,
  split/razor tool, delete-left/right (Q/W), merge, freeze frame, reverse,
  mirror, rotate, per-lane lock/visibility/mute/height, marquee and band
  selection, keyframe diamonds on the ruler, continuous zoom about the
  pointer, phone pinch zoom with glide momentum.
- **Cutting vocabulary (the 55 commands, plus `batch` the atomic
  wrapper).** Media (add/remove/placeholder/fill-slot), clips (add,
  add-at-first-free, sequence, match, replace, move, trim, split,
  remove-spans, remove, update, consolidate, merge, freeze, detach/reattach
  audio, enhanced copies, colour range), speed (set + curve), transforms
  (place/scale/rotate, fit/fill), text and shape clips, text styling
  (style a range, clear the styles), motion clips, effect layers, keyframes
  (set/clear/clear-all on clips and effects), masks, cutout, cutout strokes,
  stabilize, tracks, timelines (add/remove/rename/reorder/select/linkage,
  background, video format), fonts, media paths.
- **Keyframes.** 12 animatable properties per clip (scale, offset x/y,
  rotation, opacity, volume + 7 mask numbers) with full CSS cubic-bezier
  easing — arbitrary curves, not just presets — edited in a dopesheet or a
  curves view with per-key bezier handles. Effect knobs are keyframable too;
  speed ramps are a separate smooth-Hermite curve system (1/16×–16×) with six
  presets (montage, hero, bullet, jump-cut, flash-in, flash-out).
- **Effects.** 327 packages, all GPU (WGSL) for picture and FFmpeg chains for
  audio: 57 look filters (Cinematic, Film, Retro, Portrait, Food, Scenery…),
  123 effects (the blur family, chroma/luma key, grain, halation, color
  wheels, curves…, plus a 100-pack of viral effects: god rays, bokeh
  sparkle, anamorphic streaks, VHS/CRT/projection tape looks, heat shimmer,
  fisheye and twirl warps, speed lines, radial blurs, motion echoes, beat
  pulses, hue drifts, thermal/night-vision/x-ray false palettes, snow,
  embers, rain, confetti, fireflies, lightning, matrix drizzle, cinema
  bars, halftone/manga/blueprint/sketch stylises…), 122 transitions (the
  classic 22 plus a 100-pack across ten shelves: Viral Zoom, Whip & Pan,
  Glitch, Shape Reveal, Slice & Split, Spin & Flip, Flash & Impact,
  Organic, Meme & Bounce, Cinematic, Social FX - every one GPU-shaded with
  an FFmpeg `xfade` fallback for GPU-less export), and 25 audio packages
  (cleanup, spaces, tones, voices). Multi-pass shaders, 3D LUTs, `.cube`
  import, user packages hot-loaded and GPU-vetted, a 164-filter FFmpeg
  allowlist for safety. Every package's colour pipeline is pinned by probe
  fixtures modelled in doubles and checked on the GPU.
- **Grading.** Colour wheels (lift/gamma/gain with pucks + master), curves
  per channel, stops-based exposure, LUT shelf, adjustment layers that treat
  everything beneath, per-clip or one-look-per-video.
- **Text.** rustybuzz shaping, bidi, 41 bundled faces + 6 script fallbacks
  (CJK, Arabic, Hebrew, Devanagari, Bengali, Thai), colour emoji (COLR v0 +
  bitmap strikes), stroke, shadow, plate with rounded corners, tracking,
  line height, wrapping, per-word reveal maps, 31 presets, user font import.
- **Masks & background removal.** 6 analytic shapes (linear, mirror, circle,
  rectangle, heart, star — all keyframable), painted brush strokes, and
  three auto models: MediaPipe selfie (compiled in — works with nothing
  downloaded), Robust Video Matting MobileNetV3 (person), IS-Net (object),
  plus SlimSAM smart brushes that track a region frame to frame. Masks
  analysed at 10 Hz and cached in the project.
- **Stabilization.** Shi-Tomasi corners + pyramidal Lucas-Kanane flow +
  RANSAC similarity + Gaussian path smoothing; tripod mode, max-zoom clamp,
  measured-zoom readout. Classical CV — no model, no download.
- **Enhance.** Real-ESRGAN realesr-general-x4v3 upscaling (1×/2×/4×),
  tiled, strength-blended against bicubic so skin never goes waxy, with a
  before/after split preview.
- **Rendering.** wgpu compositor in Rgba16Float scene-linear, one draw call
  per layer, 6 blend modes, HDR end to end (HLG/PQ in, BT.2390 tone-map or
  HDR pass-through out), texture budgets sized to the GPU (512/256/128 MB),
  CPU reference renderer as a test oracle, SSIM parity suite.
- **Proxies & decode.** Every file ≥1080p gets a working copy (H.264 or
  all-keyframe MJPEG; HDR sources keep 10-bit HEVC) built on background
  lanes and adopted for scrub; decode-level ladder halves the source until
  it covers the request; hardware decode through NVIDIA's NVDEC on a
  data-centre part (a T4, A100, L4 and the rest of the `Tesla` line) and
  VAAPI by name, with 8-bit H.264 deliberately on the CPU where it is
  faster. `CONCAT_HARDWARE_DECODE=auto|cuda|vaapi|off` overrides the
  choice. SVG via resvg. Waveform and filmstrip caches.
- **Export.** H.264 / HEVC / AV1, 10-bit colour, HDR (BT.2020 HLG/PQ),
  x264/x265/SVT-AV1 and NVENC/QSV/AMF hardware (the GPU row is offered
  wherever any of them is reachable, NVIDIA included), VBR/CBR/average rate
  control, limited/full range, AAC 48 kHz audio, faststart MP4, staged
  progress (cutout → stabilize → video → audio → mux) with cancel. The
  finished sheet offers **Download** — a copy into the Downloads folder,
  numbered rather than replacing — beside Show in folder.
- **Small-machine tuning.** Every cache sizes itself to installed RAM
  (7 caches retuned for ≤6 GB: warm decoders 8→4, stills 24→8, title
  paintings quartered, export pool RAM-shared…), so a 4 GB laptop edits
  20-minute videos. See [docs/FUNCUT.md](FUNCUT.md).

## The libraries

Nothing here is bundled whole; indexes download once, media arrives per pick.

- **OpenVid stock footage — 937,957 clips, a research dataset, not
  rights-cleared stock.** The clips carry captions and quality
  numbers (aesthetic, motion, temporal consistency, camera motion), searched
  locally (SQLite FTS5 BM25 with stop-word drop and concept fallback), frame
  sizes measured from each clip's own MP4 header, and a semantic second pass:
  a local MobileCLIP2-S0 model re-orders >10-match relevance pages by what
  the clips actually **show**. `openvid_search_batch` shops a whole plan's
  B-roll in one call. The library is the OpenVid-1M text-video research
  dataset: no per-clip licence metadata, no model or property releases -
  fine for internal and prototype work, verify-and-clear for monetised or
  client work, and the person clips are never for endorsements. See
  [docs/STOCK_LICENSING.md](STOCK_LICENSING.md).
- **Music — 1,025 CC0 tracks + 166 NON-COMMERCIAL (read that half
  before shipping anything monetised)**: FreePD (Kevin MacLeod
  and friends, 1,025, whole-track CC0) and Moby's MobyGratis instrumentals
  as OpenLo-Fi (166, free for **non-commercial use only** — never in monetized
  or client work) — a Lo-Fi
  track is one ranged read of exactly its span out of the 554 MB zip. See
  [docs/BGM.md](BGM.md).
- **Sounds — 530 CC0 effects** bundled in the repo (12 categories), each
  with a description, use-for lines and `syncAt` (where its peak lands),
  ranked 6-field search. See [docs/AUDIO_LIBRARY.md](AUDIO_LIBRARY.md). The
  manifest is not the file: `sense/sound_sense.py` measures all 530 and
  finds 30% of the `syncAt` values more than 100 ms from the real peak, and
  scores each sound's six cut-time roles from its waveform. See
  [docs/SOUND-SENSE.md](SOUND-SENSE.md).
- **Stickers — 1,285 rendered 3D emoji**: Microsoft's Fluent Emoji, MIT
  licence — free for commercial and personal use, every result carrying
  its `license` field, with favourites. See [docs/MAGICK.md](MAGICK.md).
- **Templates.** Any project saves as a template (folder + assets + poster);
  slots are placeholder media a later `FillSlot` swaps for the user's file
  in place, across all timelines.
- **Fonts.** 41 bundled title faces, 6 script fallbacks, user import.

## Speech

- **Transcription.** Whisper (whisper.cpp built in) with six models from
  tiny.en (75 MB) to small (470 MB), word-level timestamps (tokens grouped
  into words, clamped to segments), language hints (ISO/BCP-47), progress
  and cancel. Runs as a job on the API as well as in the window.
- **Text-to-speech, three families.** Kokoro v1.0 (36 voices, 9 languages,
  int8 132 MB or full 350 MB), Pocket TTS (Kyutai 100M, 98 MB, with
  delivery-aware pacing) and Chatterbox Turbo (Resemble, ~1.1 GB, desktop).
  **Voice cloning** from ≤10 s of reference audio (Pocket) or ≥5 s
  (Chatterbox, RMS-normalized); clones save to a voices shelf.
- **Delivery presets** (neutral/conversational/urgent/excited/calm/awed/
  somber/authoritative) set rate and sentence-breath together; `speed`
  (0.5–2), `pauses` (0–1) and `steps` (1–16) override.
- **Voiceover recording.** In-window panel: live meter, input gain,
  count-in, teleprompter with scroll speeds, retake, and **one-switch
  silence removal** (−40 dBFS, ≥0.35 s pauses, applied as one ripple edit).

## The agent layer

- **The MCP server** (`concat --mcp`, [docs/MCP.md](MCP.md)): *122 tools**
  over stdio, both protocol eras (initialize handshake and per-request
  `_meta`), schemas generated from the API's own types so an agent cannot
  invent an argument. It reaches the engine through the open window
  (`window`) or runs the engine itself (`headless`); project locks keep the
  two from fighting. The catalogue by area:

| Area | Tools |
| --- | --- |
| Projects & reading | `concat_version`, `project_list/create/open/save/close/get`, `project_set_video`, `timeline_read`, `collision_check`, `plan_validate` |
| Auto Edit | `auto_edit` (the one-click fixed spine as a start: a sibling copy by default, a job id answered at once, `resumeFrom` reuses a prior run's sibling), `auto_edit_status` (the run's stage, state, progress and recent lines, its outcome and receipt once it ended), `job_cancel` (stop at the next stage boundary with rollback) |
| Media | `media_probe`, `media_import` |
| OpenVid stock | `openvid_status/prepare/search/search_batch/get/fetch/import` |
| Footage planning | `openvid_rank_for_slot` (a slot's rich description ranked against the library, the CLIP second pass with the tags blended in, used ids and under-floor clips never returned), `footage_continuity` (the filled manifest read the way an editor scrubs: colour, motion, scale, monotony, stillness - each flag with its slot, rule and remedy) |
| Sounds | `sounds_search`, `sounds_add` |
| Music | `bgm_status/prepare/search/fetch/import` |
| Stickers | `magick_status/prepare/search/fetch/add` |
| Cutting | `clip_add`, `clips_add_sequence`, `clip_trim`, `clips_split`, `clip_cut_spans`, `clips_move`, `clips_remove`, `clip_update`, `clip_transform`, `clip_speed`, `clip_frame`, `clip_audio_levels_db`, `track_add`, `timeline_background` |
| Picture | `clip_mask`, `clip_stabilize` |
| Titles & captions | `title_add`, `captions_add`, `captions_animate` |
| Keyframes & effects | `keyframe_set`, `keyframe_clear`, `effects_list`, `effect_layer_add`, `effect_key_set` |
| Analysis (senses) | `analyze_scenes`, `analyze_beats`, `analyze_silence`, `analysis_wait` |
| Speech | `transcribe`, `tts_generate`, `models_list`, `models_download` |
| Batches & history | `edit_apply` (any command or atomic batch), `edit_undo`, `edit_redo` |
| Templates | `template_list`, `template_instantiate` |
| Motion design | `motion_presets`, `motion_inspect`, `motion_probe`, `scene_timeline`, `motion_frame`, `motion_bake` (with `place: true` to land the comp on the timeline), `motion_overlay`, `captions_animate`, `motion_reel` (with per-scene colour grades and the calm/punchy/editorial style axis) |
| Export | `export_start`, `export_status`, `export_wait`, `export_cancel` |
| Looking | `preview_frame` (an image the model can see) |
| Perception & the creative loop | `creative_brief`, `llm_enrich`, `stock_contact_sheet`, `watch_render`, `craft_critique`, `suggest_cuts`, `measure_loudness`, `local_vlm`, `emotion`, `voice_signals` |

- **The JSON-RPC API** (Settings > Automation, or `concat-cli serve`): the
  same 52 request methods over TCP/Unix lines, plus gRPC with an events
  stream. Token-authenticated (constant-time compare), throttled,
  write-roots-restricted.
- **The CLI** (`concat-cli`): `probe`, `render`, `api`, `serve`, `preview`,
  `check` — headless rendering and effect-package validation.
- **The senses.** Analysis runs as jobs (start → id → wait → JSON output):
  scene cuts (PySceneDetect, adaptive/content/threshold detectors), beat
  grids (librosa: bpm, beats, downbeats, onsets in ms), dead air (ffmpeg
  silencedetect or librosa fallback), transcription, TTS and model
  downloads. `suggest_cuts` does the same rhythm work with **no Python
  extras** (ffmpeg-only BPM + beat-aligned cut times). Every script ships
  embedded and is materialized on first use; a missing wheel says the exact
  pip line instead of failing silently.
- **Perception.** An agent gets **images, not paths**: `preview_frame`
  (one composited frame), `stock_contact_sheet` (B-roll candidates as one
  labelled sheet, with per-candidate pixel metrics, a crop/energy-centroid
  hint and ready-to-use `clip_transform` offsets for 9:16 reframing, plus
  optional brief-ranked re-ordering), `watch_render` (the whole cut as one
  contact sheet + measured facts: black frames, letterbox bars, flat and
  duplicate shots, static transitions, an audio energy envelope, EBU R128
  loudness), `motion_frame` (one motion-comp frame).
- **The craft critic** (`craft_critique`): six 0–10 axes (hook, story,
  rhythm, shotChoice, design, sound) on three honest rungs — measured
  pixels only (confidence 0.5), a bundled 0.5B local VLM allowed to flag
  visible defects at most ±1 point (it was tested end-to-end and caught
  hallucinating), or a free-tier hosted vision API (groq/gemini/zai/
  openrouter, one `local_vlm {action:"configure"}` call) for full six-axis
  scoring (0.78). Every model answer is schema-validated with
  degenerate-answer rejection. Each pass journals to `craft-history.json`
  and reports pass/delta/trend. See [docs/VLM.md](VLM.md).
- **The emotion engine** (`emotion`, [docs/EMOTION.md](EMOTION.md)): reads
  the voiceover per line — 7 emotions with intensity, the act (hook/setup/
  tension/turn/reveal/proof/cta), a hormone shorthand, the TTS delivery +
  speed, the easing curve as exact concat-motion authoring JSON, colour
  temperature with a grade hint, the SFX register, the BGM duck depth in
  dB, pacing and 2–3 word stock queries — plus the whole piece's arc
  checked against the brief. Engines: a stem lexicon always (0.55,
  English-only), or tabularisai/multilingual-emotion-classification —
  XLM-RoBERTa across 23 languages, its 11 labels folded onto the edit's 7 —
  on HuggingFace's free Inference API when keyed (75/25 blend, 0.85).
  Actions: `extract`, `brand` (validate + apply a brand
  guide), `gate` (the placement gate below), `verify` (re-transcribe the
  export and align words — what a render loses, duplicates or shifts is a
  defect), `template`.
- **The voice-signal ear** (`voice_signals`,
  [docs/VOICE-SIGNALS.md](VOICE-SIGNALS.md)): the acoustic read of the
  voiceover — per line, momentary loudness relative to the take, speech
  rate with a pace class, the sentence type cross-checked against the
  pitch's terminal rise, the emphasis words the energy peaks land on,
  fillers, a measured word-confidence gate, the speaker, formants and
  voice quality, and the entities the line names (money → stat card, a
  name → lower-third, a date → timeline, PII → redact); around the
  lines, pauses classified (breath / beat / dramatic hold / scene turn /
  dead air), motifs, rhythm layers, the noise-floor BGM decision, the
  diarization with change times, and director hints — cut style, caption
  gate, protected pauses, font and music-genre hints for the detected
  script. Engines: ffmpeg ebur128 + silencedetect and pure-Python regex
  always; the Rust `voice-signals` crate (spectral-prosody,
  oximedia-audio-analysis, polyvoice 0.17, anno offline NER) for
  prosody, forensics, speakers and entities; WhisperX (pip) for aligned
  words with scores. ~36 signals, each naming its source, each carrying a
  confidence and basis in `signalConfidence`; the `decisionPolicy` table
  names the signals each editing decision reads, and the plan's
  `signalLog` (checked by `plan_validate`) records which ones drove each
  cut, caption, graphic, BGM and transition choice.
- **The creative brief & the brand box** (`creative_brief`): the WHY of the
  edit persisted as `creative-brief.json` in the project — audience,
  platform, goal, thesis, curiosityGap, payoff, emotionalArc,
  referenceStyle, tone, durationSeconds, constraints, avoid, and
  **brandKit**: the channel's non-negotiables (id, name, vibe, palette
  hexes, type family/weight, motion easing policy, base grade + amount,
  SFX palette, BGM genres + duck, voice reference, **taboos**). The kit is
  validated (structure, hex colours), applied per act, auto-loaded by every
  creative tool given `project`, and enforced two ways: a taboo found in
  any planned query or caption is a **blocker** (replace the query, never
  the taboo), and the **placement gate** (`emotion {action:"gate"}`) checks
  every stock candidate against the beat's emotion register, act semantics
  and the brand's taboos — 0–1 failed checks passes, 2+ rejects the
  candidate, and if every candidate is rejected the answer is **drop the
  beat**, never pad with a bad match. `plan_validate` reports
  `creativeReady` and its blockers; the director prompt carries the kit.
- **Loudness proof** (`measure_loudness`): EBU R128 on the exported file —
  integrated LUFS, true peak, range, error against the platform target
  (−14 default, −23 broadcast) and specific mix notes.
- **Motion design** ([docs/MOTION.md](MOTION.md)): a comp is a JSON scene
  graph (groups, rects, ellipses, paths, text with per-word timing, HTML
  nodes, images, Lottie, nested comps; animated tracks on every numeric
  property; linear/steps/spring curves, springs solved analytically; and
  the vector craft — paths that trim their length for draw-on reveals and
  morph command for command into a second outline, track mattes,
  adjustment layers, per-node multi-sample motion blur, glow and chromatic
  aberration among the per-node effects, path masks, and radial gradients)
  baked by the **chromium** motion engine — headless Chromium under a frozen
  virtual clock — to an RGBA PNG sequence, or drawn by the native engine
  with no engine installed. 33 native presets plus the engine's own
  48-template scene catalog (`motion_scenes`, `motion_bake {scene}`).
  presets
  (glass and minimal lower thirds, kinetic caption, stat triptych, wordmark
  sting, pull quote, chapter chip, numbered chapter, agenda list, subscribe
  card, end card, terminal, code diff, bar chart, progress bar, split
  compare, counting number, mesh backdrop, 3D scene) with slots an agent fills;
  every motion reply carries a **route** - the one Chromium surface, the
  renderer that actually draws, the reason, and the native-only features a
  comp delegates - so the one-engine contract is visible to the agent;
  30 editing ops, four of them data-driven and domain-neutral — `add-chart`
  (bar/line/area/donut/dot/compare/progress/candlestick/timeline/table from
  any domain's numbers, drawn
  as rects, ellipses
  and text so the default engine renders them as they stand), `add-counter`
  (a baked count-up — the data graphics' counters, climbing `from` a number
  `to` a number), `add-particles` (a seeded, deterministic particle
  field baked to keyframes) and `set-camera` (a zoom/pan/roll with per-layer
  depth for parallax, folded into each root layer's own tracks);
  `motion_overlay` composites a transparent bake over real footage
  (the honest alpha path); `captions_animate` turns a word-timed transcript
  into a kinetic caption video in one call; `concat-motion-agent` puts the
  same vocabulary on a CLI (`list/inspect/edit/frame/bake/reel/captions`).

## The director skill (the AI's brain)

`.claude/skills/funcut-director/` — how an agent directs a whole video
instead of randomly calling tools. **Thirty phases, numbered 1–30**:

1. **Creative direction** — `creative_brief` before any cutting tool.
2. **Understand the material** — TTS delivery, transcription, silence,
   scenes, beats and `suggest_cuts` when the Python extras are absent.
3. **Read what the voiceover feels** — `emotion {action:"extract"}`; a
   flat script is fixed first.
4. **Read what the voiceover is** — the acoustic score: voice quality,
   prosody, repair diagnosis, the sound and picture doors.
5. **Story map and shot budget** — sections, beats, seconds and shot count.
6. **Scene, beat and transition map** — measured boundaries and the change
   each transition carries.
7. **Tighten the voice** — silence removal with the padding rule.
8. **Voice edit proof** — read the timeline back and check the cut.
9. **Edit plan** — one JSON contract validated to `valid` and
   `creativeReady`.
10. **Storyboard and shot list** — every segment has a designed picture.
11. **Motion design code** — each section's motion decision, written down.
12. **Chromium deep design** — the comp graph, slots, timing, frame proof and
    bake plan, not a stock preset.
13. **Local footage mining** — the project's own bin is the first shelf:
    the user's bytes before any network.
14. **Gather** — batched stock/library searches and contact sheets.
15. **Stock review, gate and continuity** — gate every candidate and fix flags.
16. **Place** — atomic `edit_apply` batches, J-cut lead, motion, SFX, duck.
17. **Motion design** — inspect → ops → frames → bake → overlay.
18. **Caption choreography** — measured words, 2–4 per line, kinetic where
    the beat earns it.
19. **Sound design** — BGM gate, duck per act, SFX on emphasis peaks.
20. **Grade** — one look per video.
21. **Grade proof** — A/B frames at 25% and 75% of runtime.
22. **Watch the whole cut** — `watch_render` → `craft_critique` → revise.
23. **Independent critique and revision** — a fresh-context critic, then one
    high-leverage fix and a full re-watch.
24. **The hook bake-off** — the first three seconds earn the rest: multiple
    hook cuts measured against each other.
25. **The loudness master** — the platform target measured, not wished.
26. **Save and hand off the timeline** — the editable deliverable, no forced
    export.
27. **Final timeline acceptance** — timeline, story, visual and collision
    gates, plus customization readiness.
28. **Delivery, customization and the wow bar** — the honest receipt, the
    measured score, the timeline the user can edit.
29. **The cover and thumbnail pack** — the strongest measured moment at the
    frame the project ships.
30. **The rights and provenance record** — every asset's licence named, the
    synthesised voice sealed, the bed's descriptor recorded.

Backed by **14 hard floors** (motion is the driver, transition mechanics,
pacing bands by words-per-minute, variety laws, motion on every element,
grade not optional, frame fitting with the no-vertical-OpenVid fact, sound
variety, one text system, the memory journal, honest captions, loudness
targets, sticker licensing) and **9 hard rules** (never claim done before
the gates pass, never a segment without a visual, never invent ids, the
preview budget, blockers are blockers, one video one look, searches
parallel/placements sequential, surface remedies, job discipline) — and 19
prompt playbooks in `prompts/` (script analysis, creative direction,
creative visual direction, edit plan, B-roll matching,
cuts and pacing, transitions, SFX design, motion comps, music and ducking,
text animation, colour grading, keyframe motion, 10 niche playbooks, reels
vs longform, memory, review, the quality loop, and the tool
reference).

## maestro (the judgment shelf)

`.claude/skills/maestro/` — vendored verbatim from leobbaroni/maestro 5.0.0:
**28 distilled reference modules** (design direction, motion principles
with numbers, sound design and beat-sync method, brand systems, design
audit, generative engines…) over **ten corpora** (impeccable, taste-skill,
genjutsu, gsap-skills, design-dna, motion-design-skill, higgsfield skills,
comfy-skills, video-shotcraft, and the author's own), including a verified
**157-card product-shot vocabulary** across 10 categories, a
twelve-upstream drift checker (`scripts/maestro/check-upstreams.mjs`), and
per-phase routing: Phase 1 → design-direction, Phase 9 → video-direction +
the 157 shots, Phase 16 → motion-principles, Phase 19 → design-foundations,
Phase 21 → design-audit, SFX/BGM → video-sound. The director's hard floors
always win; maestro refines how a floor is met, never lowers it. See
[docs/MAESTRO.md](MAESTRO.md).

## Forge (one click from script to film)

- **The Forge page** (library page 12 in the window): paste a script, pick a
  voice (5 Kokoro speakers), a niche (10) and a music mood (6), press Start
  — the external `forge` harness runs the funcut-director skill against
  this editor over MCP, its output streams into the page log, and its edits
  land on the open timeline as ordinary undoable commands. Eight API-key
  fields (Groq, Gemini, OpenRouter, Mistral, Cerebras, SambaNova,
  NVIDIA NIM, HuggingFace) are stored in settings and injected as env vars
  for free-tier models; the HuggingFace key is what lets the director's
  `emotion` tool run on the multilingual
  `tabularisai/multilingual-emotion-classification` model rather than the
  English-only lexicon.
- **AUTO EDIT** is the one-click voiceover pass: it repairs and reads the
  takes, tightens measured dead air, lays captions and title entrances,
  grades the full runtime, fills narration gaps from the configured
  Pexels/Pixabay live stock shelf, shops a music bed and ducks it under
  the voice, lands sound accents on the measured emphasis peaks, samples
  the open timeline and scores it, saves the timeline, verifies the saved
  cut and watches it once more. It does **not** render or export: the run
  leaves an editable cut, and Export is the next click when the file is
  wanted. The provider licence travels in the import reply; without a
  configured key the gather stage reports the provider's missing-key
  refusal and leaves the gap empty. It never uses the research-only
  OpenVid index for unattended B-roll. Seventeen stages run in this
  order: handoff, audio-repair, transcribe, voice-signals, understand,
  plan, timeline, gather, captions, motion, music, sfx, preview, revise,
  timeline-ready, verify, watch. The **preview** samples the *open
  timeline*, and the **revise** turns the critic's own numbers into one
  undoable `edit_apply` batch - a fill for bars, a bounded head trim for a
  black opening, a push-in on every *other* shot for static cuts - issuing
  no edit at all on a cut that measured clean. The same fixed spine is
  callable headlessly as the `auto_edit` MCP tool - a start that
  answers a job id at once, watched through `auto_edit_status` and
  stopped through `job_cancel` - it edits a sibling
  copy by default and returns the terminal state and receipt. The plan it
  writes also carries a `youtube` package: the creative profile, five
  title directions, three thumbnail `frameAt` concepts, up to three
  transcript-backed Short windows with measured scores, and a
  section-by-section retention map. See [docs/YOUTUBE.md](YOUTUBE.md).
- **The harness config** (`.forge/mcp.toml`): one stdio server (`concat
  --mcp auto`), a 1200-second call timeout for patient work, servers
  allow-listed to `funcut`, and the per-tool allowlist active in the
  server's `env` - every tool served but `project_close` and
  `export_cancel`, which an agent must never call by surprise.
- Overnight queues (`forge queue`/`forge schedule`), a vision-capable
  director model picker (`FUNCUT_FORGE_MODEL`), and a research ledger of
  every claim. See [docs/forge/FORGE.md](forge/FORGE.md) and
  [ARCHITECTURE.md](forge/ARCHITECTURE.md).

## The window (UI tour)

- **One window, three shells** — desktop workspace, phone editor
  (`CONCAT_PHONE`), and the start screen (recents as poster cards, search,
  sort, drop-to-start).
- **A Blender-style dock**: 5 pane kinds (media, preview, inspector,
  timeline, keyframes), any pane in any seat, drag-to-swap seats,
  splitters, add/remove panels.
- **14 library pages**: Media (categories, sort, marquee select), Audio,
  OpenVid, Music, Stickers, **Forge**, **Motion** (the project's comps,
  listed with their bakes and placed at the playhead), Text (31 presets),
  Shapes, Transitions, Effects, Filters (audition a look by clicking its
  card), Adjustments (adjustment layers + LUT import), Templates.
  Favourites with hearts, per-shelf search.
- **The monitor**: transport, draggable timecode, quality ladder
  (full/half/quarter), output-ratio picker, fit/pan/zoom, on-stage
  transform with snap guides and rotation, mask overlay with grips, save
  frame as PNG.
- **The inspector**: per-kind tabs — transform, canvas/backdrop (blur,
  colour, stills), blend, stabilize (with measured zoom), background
  removal (auto person/object + smart brushes painted live), chroma key,
  masks, crop, **enhance** (AI restore with before/after split), the full
  grading panel (wheels, curves), audio (source, dB fader, fades, pitch
  preservation, the 25 audio packages), speed (curve editor with presets),
  the effect chain, text typography, transition parameters; batch title
  styling and batch volume.
- **The timeline**: tabs for sequences, the full tool tray (split, razor,
  delete left/right, merge, freeze/reverse/mirror/rotate, hand, snap,
  magnetic, captions, TTS, voiceover with live meter, preview axis, zoom,
  VU meters), per-lane lock/visibility/mute/height, filmstrips, waveforms,
  a draggable volume line with unity snap, fade ramps, fx chips, transition
  markers, keyframe diamonds on the ruler, drop ghosts, marquee select.
- **The keyframes pane**: dopesheet or curves view, per-key bezier handles,
  ease presets, step through keys.
- **Dialogs**: new project, export (resolution ladder, codecs with
  encodability notes, 10-bit, HDR, size estimate, progress, cancel),
  captions (script or transcribe; import/export SRT), speech (expression
  tags, voice pickers, quality, clone from a clip, save voices), voiceover
  (teleprompter, count-in, retake, silence removal), project settings,
  relink (one folder, relink all by basename), settings.
- **Settings, 8 pages**: General (language, log level, download source,
  magnetic, proxies on by default + codec, GPU), Appearance (dark/light, 6
  accents + custom, playhead colour, UI scale 100–200 %), Transcriber,
  Speech, **Automation** (the API server, token, MCP pointer), About (copy
  system info, show log), Version (update/rollback), Shortcuts.
- **30 rebindable keyboard actions** with conflict eviction and reset;
  26 languages with user-drop-in locale overrides; Wayland drag-and-drop;
  undo/redo everywhere; toasts; tooltips; context menus.

## Environment variables

`CONCAT_API_ADDRESS` / `CONCAT_API_TOKEN` (reach a server elsewhere) ·
`CONCAT_MCP_ROOTS` (extra write roots for headless agents) ·
`CONCAT_GENEVA_BIN` (the chromium motion engine wrapper's path) · `CONCAT_PHONE` (phone UI) ·
`CONCAT_GPU=software` (software raster) · `FUNCUT_PYTHON` (the sense
interpreter) · `FUNCUT_FFMPEG` (ffmpeg override) · `FUNCUT_VLM_ENDPOINT` /
`FUNCUT_VLM_API_KEY` / `FUNCUT_VLM_MODEL` / `FUNCUT_VLM_STRONG` / `FUNCUT_VLM_DIR`
(any OpenAI-compatible vision critic; STRONG forces six-axis prompts) ·
`FUNCUT_EMOTION_API_KEY` / `HF_TOKEN` (hosted emotion classifier) ·
`FUNCUT_EMOTION_MODEL` · `FUNCUT_MOBILECLIP` (the rerank model dir) ·
`FUNCUT_FORGE_MODEL` / `FORGE_MODEL` (the Forge director's vision model) ·
`GROQ_API_KEY` / `GEMINI_API_KEY` / `ZAI_API_KEY` / `OPENROUTER_API_KEY`
(hosted vision providers).

## Models and licences

Nothing is bundled except the compiled-in MediaPipe selfie segmenter; every
download is SHA-256-verified against `models/manifest.toml` (mirror first,
upstream fallback): Whisper tiny.en→small (MIT, 75–470 MB each) · Kokoro
int8/multi-lang (Apache-2.0, 132/350 MB) · Pocket TTS (CC-BY-4.0, 98 MB) ·
Chatterbox Turbo (MIT, ~1.1 GB) · RVM person matting (GPL-3.0, 15 MB) ·
IS-Net object (Apache-2.0, 179 MB) · SlimSAM brushes (Apache-2.0, 40 MB) ·
Real-ESRGAN enhance (BSD-3, 4.9 MB) · the sound reader, CLAP and YAMNet
(Apache-2.0, 37 MB) · and three text-to-audio generators, TinyAudio-MF
(MIT, 0.48 GB), Stable Audio Open Small (Stability AI Community, 1.2 GB)
and TinyMusician (CC-BY-NC 4.0, inherited from MusicGen-small, 1.0 GB),
which write the accents
and the music bed AUTO EDIT places — see
[docs/SOUND-GENERATION.md](SOUND-GENERATION.md). The optional VLM critic
(SmolVLM2 0.5B ≈ 546 MB, or MiniCPM-V-2 ≈ 2.2 GB) and the MobileCLIP2
rerank model fetch on demand into the app data dir. Stabilization is
classical CV — no model at all.

The picture reader's shelf is thirty ONNX models behind twenty-two door
actions (several models share an action), and four of them are in
`models/manifest.toml` with a real digest: `transnetv2` (MIT, 31 MB, a shot
boundary) · `depth-anything-v2-small` (Apache-2.0, 27 MB quantized, a depth
map) · `dinov2-small` (Apache-2.0, 24 MB quantized, a visual embedding) ·
`clip-vit-b32-visual` (MIT, 89 MB quantized, CLIP's vision tower). Those four
are one row in Settings > Models ("Picture models", 172 MB) and download
into `cutout-models` like the cutout and sound models, digest-checked, which
is the folder `sense_visual` reads - so a set fetched in the window is the
set the AUTO EDIT's stock choice measures with. The other twenty-six are
installed per model from the Hub through `sense_visual` (`hf_search` ->
`hf_files` -> `download`), land in `models/visual/` or wherever
`FUNCUT_VISUAL_MODELS` / `modelDir` says, and
`sense_visual {action:"models"}` is the check: each row carries its file,
its licence, its size, its door, and whether the file is present. A door
whose file is absent answers `present: false` and measures nothing - the
eleven classical readings beside them need no model at all: they are stdlib,
and every door refuses by name when a file is absent.

## Where the code is

| Layer | Path |
| --- | --- |
| Engine vocabulary (time, frames, masks, curves, timeline) | `src/crates/concat-core` |
| FFmpeg media (probe, decode, encode, audio, proxies) | `src/crates/concat-media` |
| GPU compositor + plans | `src/crates/concat-render` |
| The 327 effect packages + WGSL libraries | `src/crates/concat-effects` |
| Text shaping and painting | `src/crates/concat-text` |
| The document and its 55 commands | `src/crates/concat-project` |
| Vision models (cutout, brushes, enhance) | `src/crates/concat-vision` |
| Speech (whisper.cpp, three TTS families) | `src/crates/concat-speech` |
| Motion engine (chromium, presets, scenes, authoring) | `src/crates/concat-motion` + `chromium-engine/` |
| The API (JSON-RPC methods, jobs) | `src/crates/concat-api` |
| The MCP server (122 tools, senses, emotion, voice signals) | `src/crates/concat-mcp` |
| The socket server + CLI | `src/crates/concat-server`, `concat-cli` |
| The window (Slint UI, studio controller) | `src/crates/concat` |
| Session, proxies, models, templates, sounds | `src/crates/concat-host` |
| The skills | `.claude/skills/{funcut-director,maestro,motion,run-concat}` |
| The Forge wiring | `.forge/mcp.toml`, `docs/forge/`, the Forge page |
| Bundled sounds | `audio/` (530, CC0; 110 designed in-repo) |
| Model manifest | `models/manifest.toml` |
