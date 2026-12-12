# FUNCUT on InstaBox — an agent's recipe

InstaBox (<https://instabox.sh>) gives each agent a Linux machine of its
own in the cloud. This page is the complete recipe: from an empty machine
to a published first-draft video, with every command an agent can run
verbatim. Nothing here needs a desktop — the whole flow is headless MCP.

## 0. The one-paragraph version

Create a machine, install the release, put a script through `auto_edit`,
pull the export. The machine keeps its `/data` disk across stops, so the
install is paid once and every later video is one call.

## 1. Create the machine and install

From wherever the InstaBox CLI (or API key) lives:

```sh
npx instabox@latest sh                       # sign in, install CLI, start a machine
instabox exec <machine> -- bash -lc 'uname -m && nproc && free -h | head -2'
```

The default `agent-browser` template (Debian 13, 4 vCPU / 8 GiB) is enough
for a 1080p end-to-end edit. Then, on the machine (every `instabox exec`
or Terminal tab is a shell there):

```sh
git clone https://github.com/coreselfmastery/FUNCUT.git
cd FUNCUT
./install-linux.sh          # AppImage + every model (~5 GB) + the OpenVid stock index (~435 MB)
                            #   + the app's own --prefetch walk: all 530 sounds, all 1,285
                            #   stickers, both music catalogs (census included), the vision
                            #   critic and the rerank pair - the install downloads everything,
                            #   so no first run waits on a download
concat --version && concat --smoke
```

`--no-models` skips the model pre-fetch (the run then downloads what it
needs at its own preflight); `--core-models` takes only the ~1.8 GB core
set; `--no-openvid` skips the stock index. The app's own
`concat --prefetch` (run by the installer right after the app lands)
walks every remaining first-use download - every sound file, every
sticker picture, both music catalogs, the vision critic, the rerank
pair - and can be re-run any time; a warm machine walks past what is
already there. A 20 GiB `/data` disk holds the install, the models and several
projects comfortably; keep projects under `/data` (the persistent disk),
not `/tmp` (RAM tmpfs). One Python pair the plan's own analysis wants:

```sh
pip install --break-system-packages librosa soundfile   # the beats/beats-grid analysis
```

A checkout that builds from source can run the same everything walk
through the lean CLI, with no window to build:

```sh
cd FUNCUT/src
cargo build -p concat-cli
./target/debug/concat-cli prefetch        # the same walk, machine-readable lines
```

## 2. Optional: arm the intelligence layer

The 18 release ships an optional LLM layer the auto-edit consults for the
judgment no local heuristic carries — a stronger hook, the curiosity gap,
per-line graphic treatments, pattern-break placements. Any
OpenAI-compatible endpoint works:

```sh
export FUNCUT_LLM_BASE_URL=https://api.z.ai/api/paas/v4   # or any OpenAI-compatible root
export FUNCUT_LLM_API_KEY=<your key>
export FUNCUT_LLM_MODEL=glm-4.5                            # or your model
concat --mcp headless <<< '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"llm_enrich","arguments":{"action":"status"}}}'
```

`status` answers `ok: true` with no network spent. Without the three
variables the layer answers `ok: false` and the run proceeds on its
measured local plan — an unarmed layer never blocks or slows a run.

## 3. Make the video

One call, one JSON-RPC line at a time (or a real MCP client). The headless
server confines writes to `CONCAT_MCP_ROOTS`:

```sh
export CONCAT_MCP_ALLOW=all CONCAT_MCP_ROOTS=/data/video
concat --mcp headless
```

Then, over stdio (each line is one JSON-RPC message):

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"agent","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"project_create","arguments":{"path":"/data/video/My Reel","width":1920,"height":1080,"rate":30}}}
```

And the one call that does everything — script to exported MP4, the whole
22-stage register (the `.18` creative pass inside it):

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"auto_edit","arguments":{
  "path": "/data/video/My Reel",
  "script": "Here's a money truth nobody puts in a commercial: most wealth is boring.\n\nBut here's what the crowd always misses...",
  "orientation": "vertical",
  "monetized": false,
  "copy": true,
  "brief": {"goal": "watch to the end", "platform": "youtube"}
}}}
```

- `script` — the narration; the run speaks it (TTS), times every word,
  and edits to the measurements. Blank-line paragraphs become takes.
- `orientation` — `horizontal` (16:9), `vertical` (9:16 Shorts) or
  `square`; absent keeps the project's own frame.
- `monetized` — `true` (default) arms the licence gates (no research-only
  stock, no non-commercial beds); `false` unlocks OpenVid's 937k clips and
  the MobyGratis shelf for personal/research use.
- `copy` — `true` (default) edits a sibling copy; `false` edits in place.
- `voice` — the TTS voice index a script-voiced run speaks with; absent
  keeps the stock voice.
- `captionStyle` — `auto` (default: each line's delivery decides the
  look), `pop` (the ALL-CAPS outline viral look on every line) or
  `classic` (the calm read end to end).
- `creative` — `max` (~25% more pattern interrupts, cards and accents),
  `balanced` (default) or `safe` (~25% fewer).
- `noExport` — `true` stops at the certified timeline (no render): the
  saved project is the deliverable, for fast iteration loops.
- `brief` — creative intent (`goal`, `audience`, `thesis`, `curiosityGap`,
  `payoff`, `brandKit`, `constraints`, `avoid`) merged before the run.

The reply carries `report` and `receipt` JSON; the video is at
`<project>/export/auto-edit.mp4`, the cover beside it, the plan and the
craft journal under `<project>/auto-edit/`. A 2-minute narration on 4 vCPU
runs roughly 8-15 minutes end to end (models warm).

Long-form (20 min+) works the same way — the `.18` card, entity and SFX
budgets scale with runtime, and a 20-minute script is still one call. Give
the machine the time: `auto_edit`'s own tool budget is an hour.

## 4. Judge it, then loop

The run already watched and scored its own export (the receipt carries the
six-axis craft scores; the watch gate refuses under 7.0). To look yourself:

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"preview_frame","arguments":{"path":"/data/video/My Reel edit","at":3.0}}}
```

`preview_frame` returns an inline image block — a vision-capable agent can
see the frame. Every run appends to the project's `craft-history.json`,
and the `.18` spine reads it at plan time: a project the critic keeps
scoring low on shot choice earns the variety remedy, low `rhythm` tightens
the cut cadence to 2.6 s, low `design` densifies the card and burst
layers, and a low `hook` forces the opening's own pattern interrupt — each
named in the receipt's signal log, spent on the NEXT run automatically.

Pull the result:

```sh
instabox cp <machine>:/data/video/My\ Reel\ edit/export/auto-edit.mp4 ./
# or: instabox pull <machine> /data/video/ "My Reel edit/export/"
```

## 5. What the `.18` first draft now does

For every sentence the run measures the delivery (emotion, intensity, act,
pacing, emphasis), then picks the visual treatment the sentence's own
structure asks for: numbers become counting tickers, dates become
timelines, places become drawn maps, quotes become pull quotes, contrasts
become split cards, processes become explainer steps, superlatives become
word stings, lists become agendas. Motion density, entity cards and SFX
scale with runtime; the hook's captions pop in with a back-out overshoot;
one shot in five wears a pattern-interrupt burst (zoom punch, light leak,
speed lines) tied to the measured temperature; the hook and the strongest
lines take mean-preserving speed ramps; dead spans the shelf could not
cover get designed gradient backdrops instead of holes; cuts snap to the
music's downbeats; the close is the end card, not a repeated subscribe
ask; and the mix master lands at −14 LUFS / −1 dBTP with the bed ducked
under every spoken line.

The music itself is played, not just placed: after the duck's curve lands,
the bed falls almost away for the breath before the piece's strongest
reveal and snaps back as the answer arrives, breathes a soft pulse on its
own measured bars in the gaps the voice leaves open, and the last seconds
descend to real silence instead of a file that stopped. And the project
learns: the critique's journal is read at plan time, and the cadence, the
card budget and the hook's interrupt all adapt to what the last passes
scored — the tenth video is better than the first for a reason the record
can name.

## 6. Troubleshooting

- **A stage failed at preflight** — the model it needs is named in the
  reply; `models_download` it or re-run `install-linux.sh`.
- **`concat: command not found`** — `~/.local/bin` is not on the PATH of
  the non-interactive shell; call it by full path or `export
  PATH="$HOME/.local/bin:$PATH"` first.
- **A stopped machine** — `instabox start <machine>`; `/data` (the
  projects, the models) survives the stop.
- **The Chromium sidecar** — `install-linux.sh` fetches it best-effort; if
  it is missing, motion cards warn and skip while everything else runs.

The general headless contract (allowlists, roots, the full tool surface)
is [docs/SANDBOX.md](SANDBOX.md); the tool catalogue is
[docs/MCP.md](MCP.md).
