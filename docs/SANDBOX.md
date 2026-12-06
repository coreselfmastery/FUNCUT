# FUNCUT in a sandbox

FUNCUT is a Linux video editor with a headless MCP server. A sandbox does
not need a desktop, a GPU, or a build toolchain to install a release and
make an edit: the release bundles carry FFmpeg, and the MCP server runs
without a window.

This page is the shortest complete path. The tool catalogue, safety
switches and the AUTO EDIT contract are in [MCP.md](MCP.md).

## 1. Install the release

The release AppImage is self-contained. The installer puts it in
`~/.local/bin`, checks its digest, and installs the core models the first
run needs.

```sh
git clone https://github.com/coreselfmastery/FUNCUT.git
cd FUNCUT
./install-linux.sh
export PATH="$HOME/.local/bin:$PATH"
concat --version
```

No root is needed. `--no-models` skips the model download, but
transcription, captions and AUTO EDIT need the models, so leave it out
unless you already have them; `--core-models` takes the ~1.8 GB core
set instead of the whole shelf. The 435 MB OpenVid research index comes
by default (`--no-openvid` skips it); its clips carry no per-clip
licence, so AUTO EDIT shops it only on a non-monetized run
(`monetized: false`) and never on a monetized one.

Check the binary before pointing an agent at it:

```sh
concat --version
concat --smoke
```

## 2. Start the headless server

```sh
export CONCAT_MCP_ALLOW=all
export CONCAT_MCP_ROOTS=/workspace/video
concat --mcp headless
```

`CONCAT_MCP_ALLOW=all` serves the whole 119-tool catalogue. Without it the
server serves the 113-tool director surface, which includes `auto_edit`.
`CONCAT_MCP_ROOTS` is the only tree the server may write to; point it at
the sandbox's work folder, not at the repository.

An MCP client configuration looks like this:

```json
{
  "mcpServers": {
    "funcut": {
      "command": "/home/sandbox/.local/bin/concat",
      "args": ["--mcp", "headless"],
      "env": {
        "CONCAT_MCP_ALLOW": "all",
        "CONCAT_MCP_ROOTS": "/workspace/video"
      }
    }
  }
}
```

The first call should be `concat_version`. It returns the mode
(`headless`), the version and the roots the server will write under.

## 3. Make an edit

A minimal edit is `project_create` -> `media_import` -> `edit_apply`.
Every edit is one undoable step; use an atomic `batch` for several.

When the timeline already has narration audio, the one-call edit is:

```json
{
  "name": "auto_edit",
  "arguments": {
    "path": "/workspace/video/MyReel",
    "copy": true,
    "stockProvider": "pexels"
  }
}
```

`auto_edit` copies the project to `MyReel edit` and walks the 22-stage
register: preflight (models first), handoff, script voice (a script-only
run), audio repair, transcription, voice signals, survey, understanding,
plan, timeline, the three-shelf gather (bin, OpenVid on non-monetized
runs, then the live shelf), captions, motion, music, SFX, preview,
revise, verify, watch, export and deliver. It returns the edited project
path, the terminal state, `auto-edit-report.json` and, on success,
`auto-edit-receipt.json`.
It renders its own export (`export/auto-edit.mp4`) and leaves the editable timeline beside it.

Optional fields:

- `script` - authoritative wording. The transcript is aligned to it and
  the measured timings are kept.
- `stockProvider` - `pexels` (default) or `pixabay`, the third shelf the
  gather walks. A non-monetized run also shops the local OpenVid index
  before it; without a live-shelf key the run fills the picture from the
  project's own bin, the OpenVid shelf (non-monetized) and typography.
- `copy` - `true` edits the sibling; `false` edits `path` in place.

The call is budgeted at 1200 seconds because transcription, stock fetches,
motion bakes and the watch render are slow.

## 4. Export

```json
{
  "name": "export_start",
  "arguments": {
    "path": "/workspace/video/MyReel edit",
    "out": "/workspace/video/MyReel.mp4"
  }
}
```

Then poll `export_status` or call `export_wait`. The exporter writes H.264
by default; HEVC and AV1 are options on the same call.

## 5. What a sandbox needs

- Linux x86_64 or aarch64.
- About 2 GB for the app plus the core models; the default install takes
  the whole shelf and the OpenVid index (~5.5 GB) — use `--core-models`
  or `--no-openvid` for a smaller one.
- No GPU. The editor uses a software renderer when no Vulkan device is
  present; install Mesa's `lavapipe` (`mesa-vulkan-drivers` on Debian) if
  preview renders need a Vulkan device.
- Network for the first model download and for live stock shelves.
- A writable `CONCAT_MCP_ROOTS` folder.

If you build from source instead of installing a release, run
`scripts/setup-build-env.sh` first and then
`cargo build --release -p concat`. The binary is
`src/target/release/concat`.

## 6. A Kaggle notebook

A notebook is the same headless machine with two differences that matter:
there is no root and no display, and the home folder is thrown away when
the session ends - only `/kaggle/working` survives a *Save Version*. Put
the launcher and the data folder there and the install is kept with the
notebook; leave them in `$HOME` and every session installs again.

```sh
git clone https://github.com/coreselfmastery/FUNCUT.git
cd FUNCUT
export XDG_DATA_HOME=/kaggle/working/.local/share
./install-linux.sh --bin-dir /kaggle/working/bin
export PATH="/kaggle/working/bin:$PATH"
concat --version && concat --smoke
```

Run the two exports in the first cell of every later session too: the
binary and the models are still in `/kaggle/working`, but `PATH` and
`XDG_DATA_HOME` start empty. `concat --smoke` proves the binary and its
libraries load before an agent is pointed at it.

- **FUSE.** A notebook image may not carry libfuse2. The installer
  checks and, where it is missing, writes a launcher that runs the
  AppImage extracted - expected, and the message says so.
- **No display.** Run `concat --mcp headless` as in section 2. The window
  cannot open here, and nothing in the MCP path asks it to.
- **Disk.** The app plus the core models is roughly 2 GB of the 20 GB in
  `/kaggle/working`; the default install (whole shelf plus OpenVid) is
  ~5.5 GB. `--no-models` gives a quick run with the downloads left to
  Settings; `--core-models` keeps the footprint near 2 GB.
- **A GPU runtime is a T4.** `nvidia-smi` names it. FUNCUT decodes HEVC,
  AV1 and 10-bit on NVDEC and offers NVENC on the export sheet's GPU row;
  the exceptions and what still needs real-hardware acceptance are in
  [KNOWN_ISSUES.md](../KNOWN_ISSUES.md).
- **Network.** The clone, the release and the first model download all
  need it; turn Internet on in the notebook settings.

## 7. Troubleshooting

- **`no GPU or software renderer is available`** - install
  `mesa-vulkan-drivers`; the headless edit still runs, but preview sheets
  need a renderer.
- **`fontconfig` not found while building** - install the development
  package (`libfontconfig1-dev` on Debian).
- **`the project folder ... does not exist`** - `auto_edit` takes a
  project folder, not a `concat.json` file.
- **`no narration audio`** - `auto_edit` edits narration. Add an audio
  clip outside the project's `bgm/` folder; a talking-head video is the
  GUI AUTO EDIT path.
- **A stock search is refused** - save a Pexels or Pixabay key, run with
  `monetized: false` to shop the local OpenVid shelf, or let the run use
  the project's own footage. AUTO EDIT never silently uses stock a
  licence does not cover.
- **The server refuses a path** - it writes only under
  `CONCAT_MCP_ROOTS`; move the project there or start the server in that
  directory.
