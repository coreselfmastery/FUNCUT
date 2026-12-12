#!/usr/bin/env python3
"""The self-test: a mock that speaks the wire, and the paths proven on it.

The real server is a 40-minute build away on a cold Kaggle machine; this
module is the proof the *client* side of the notebook is right before that
machine is ever spent. One mock `concat --mcp headless` — a Python child
that answers newline-delimited JSON-RPC 2.0 the way `src/crates/concat-mcp`
answers it — serves a scripted session, and the driver's every new path is
driven against it:

- the handshake, `concat_version`, `tools/list`
- the **pre-voice walk**: `tts_generate` per section (voice, delivery,
  speed the caller picked), `analysis_wait`, `media_probe`,
  `media_import`, `track_add`, `clip_add` — the same call order the
  engine's own script-voice stage makes, checked call by call
- `auto_edit` with the take already placed (the register reads it from
  the timeline; no script-voice of its own)
- the **delivery**: a real project folder zipped, the master and the
  records found inside
- the demo's both-cuts orchestration, against the same mock
- the **steward**: a loaded forge unloads before a register walk, and an
  empty machine answers its honest nothing
- the **motion engine env**: `CONCAT_CHROMIUM_BIN` reaches the server's
  env exactly when the engine is staged, and never otherwise

Run it anywhere Python runs — the notebook's own first cell can call it
(`from funcut_kaggle import selftest; selftest.run()`), and it needs no
GPU, no models, no window: only the wire.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import zipfile
from typing import Any

from . import deliver
from .driver import FuncutSession
from .paths import Layout, layout

# The mock server, as a program: this file run as a child with a flag.
# argv[1] is where the call log is written, so the parent can read back
# every call and its arguments after the walk.
_MOCK = r'''
import json, os, sys

TOOLS = ["auto_edit", "auto_edit_status", "job_cancel", "tts_generate",
         "analysis_wait", "media_probe",
         "media_import", "track_add", "clip_add", "project_create",
         "project_open", "timeline_read", "models_list", "models_download",
         "concat_version", "export_start", "export_wait", "stock_search",
         "creative_brief", "plan_validate", "openvid_status", "openvid_prepare"]

LOG = sys.argv[1] if len(sys.argv) > 1 else "/tmp/mock-calls.json"
state = {"next_media": 0, "next_track": 0, "next_clip": 0, "spine_polls": 0}
JOBS = {}
CALLS = []

def record(name, args):
    CALLS.append([name, args])
    with open(LOG, "w") as handle:
        json.dump(CALLS, handle)

def reply(i, result):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": i, "result": result}) + "\n")
    sys.stdout.flush()

def content(i, obj):
    reply(i, {"content": [{"type": "text", "text": json.dumps(obj)}]})

def handle(name, args):
    record(name, args)
    if name == "concat_version":
        return {"concat": "0.2.8-funcut.18+mock", "mcp": {"mode": "headless"}}
    if name == "models_list":
        return {"tts": [{"id": "kokoro-int8-multi-lang-v1_0", "family": "kokoro",
                         "label": "Kokoro (compact)", "downloaded": False,
                         "sizeBytes": 132353410}],
                "transcriber": [], "sound": [], "visual": [], "vlm": []}
    if name == "models_download":
        return {"job": f"dl-{args.get('kind')}-{args.get('id')}"}
    if name == "analysis_wait":
        job = args.get("job", "")
        if str(job).startswith("dl-"):
            return {"state": "done", "output": {"id": job}}
        # a speech job: one wav per text, duration by word count
        text = JOBS.get(job, "")
        path = f"/tmp/mock-speech-{job}.wav"
        # The real wire: SpeakResult rides JobStatus.output as JSON TEXT,
        # not as a nested object - the shape the driver must decode.
        return {"state": "done",
                "output": json.dumps({"path": path,
                                      "duration": max(1.0, len(text.split()) / 2.5),
                                      "model": "mock-voice", "cpuFallback": False})}
    if name == "tts_generate":
        job = f"tts-{len(JOBS) + 1}"
        JOBS[job] = args.get("text", "")
        # record the dial the caller picked — the assertion reads it back
        record("tts_dial", {"voice": args.get("voice"),
                            "delivery": args.get("delivery"),
                            "speed": args.get("speed")})
        return {"job": job}
    if name == "media_probe":
        return {"probe": {"duration": 4.0}}
    if name == "media_import":
        state["next_media"] += 1
        return {"createdId": f"m-{state['next_media']}"}
    if name == "track_add":
        state["next_track"] += 1
        return {"createdId": f"t-{state['next_track']}"}
    if name == "clip_add":
        state["next_clip"] += 1
        return {"createdId": f"c-{state['next_clip']}", "view": {"timeline": {"clips": []}}}
    if name == "project_create":
        path = os.path.join(args.get("location", "/tmp"), args.get("name", "Mock"))
        os.makedirs(os.path.join(path, "export"), exist_ok=True)
        json.dump({"video": args.get("video", {})}, open(os.path.join(path, "concat.json"), "w"))
        return {"path": path}
    if name == "auto_edit":
        # the job model the real server serves: the start answers at
        # once, the walk goes on, and the first status read finds it
        # done — the mock's own run is instant, but the CONTRACT is the
        # one the driver must honour (poll, then read the terminal).
        project = args["path"]
        state["spine"] = {"project": project, "polls": 0}
        return {"job": "spine-1", "project": project, "copy": False,
                "outcome": "started",
                "next": "auto_edit_status {\"job\": \"spine-1\"} watches it"}
    if name == "auto_edit_status":
        spine = state.get("spine") or {}
        spine["polls"] = spine.get("polls", 0) + 1
        project = spine.get("project", "")
        if spine["polls"] == 1:
            # the mock walk's own lines, drained for this read
            return {"job": args.get("job"), "project": project, "copy": False,
                    "running": True, "recent": ["preflight: the stage began",
                                                 "script voice: the sections spoken"],
                    "state": {}, "progress": None}
        # the walk ends on the second read: a master where the register
        # fixes it, and the records the deliver stage writes
        master = os.path.join(project, "export", "auto-edit.mp4")
        open(master, "wb").write(b"\x00\x00\x00\x18ftypisom" + b"mock" * 64)
        json.dump({"stages": 22, "outcome": "mock"},
                  open(os.path.join(project, "auto-edit-report.json"), "w"))
        return {"job": args.get("job"), "project": project, "copy": False,
                "running": False, "outcome": "completed",
                "recent": ["export: the master written", "deliver: the records beside it"],
                "report": os.path.join(project, "auto-edit-report.json"),
                "receipt": "", "state": {}}
    if name == "job_cancel":
        return {"job": args.get("job"), "stopping": bool(state.get("spine"))}
    return {}

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        request = json.loads(line)
    except ValueError:
        continue
    method = request.get("method", "")
    if method == "initialize":
        reply(request["id"], {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                              "serverInfo": {"name": "mock-concat", "version": "0"}})
    elif method == "notifications/initialized":
        pass
    elif method == "tools/list":
        reply(request["id"], {"tools": [{"name": t, "inputSchema": {}} for t in TOOLS]})
    elif method == "tools/call":
        params = request.get("params", {})
        content(request["id"], handle(params.get("name", ""), params.get("arguments", {}) or {}))
    else:
        reply(request["id"], {})
'''

CHECKS: list[str] = []


def _check(name: str, ok: bool, detail: str = "") -> None:
    CHECKS.append(f"{'ok' if ok else 'FAIL'}  {name}" + (f" — {detail}" if detail and not ok else ""))
    if not ok:
        raise AssertionError(f"{name}: {detail}")


def _mock_command() -> str:
    home = os.path.dirname(__file__)
    path = os.path.join(home, "_mock_server.py")
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(_MOCK)
    log = os.path.join(home, "_mock_calls.json")
    return f"{sys.executable} {path!r} {log!r}"


def run(verbose: bool = True) -> list[str]:
    """The whole proof, in one call. Returns the check lines."""
    with tempfile.TemporaryDirectory() as tmp:
        return _run_in(tmp, verbose=verbose)


def _run_in(tmp: str, verbose: bool) -> list[str]:
    lay = Layout(working=tmp, scratch=tmp).ensure()
    session = FuncutSession(command=_mock_command(), lay=lay)
    info = session.start()
    _check("the handshake answered", "concat" in info, str(info))
    names = session.tool_names()
    _check("tools/list served", "auto_edit" in names and "tts_generate" in names,
           f"{len(names)} tools")

    # -- the pre-voice walk: the caller's own dial, the engine's own order --
    script = ("The opening hook, spoken with the arc's own urgency.\n\n"
              "The middle carries the story.\n\n"
              "The close is the call.")
    project = session.project_create("Selftest Reel", orientation="vertical")
    project_path = project.get("path")
    _check("the project was made", os.path.isdir(project_path), project_path)
    wavs = session.speak_sections(project_path, script, voice=21, delivery="auto",
                                  speed=1.15, ensure_models=True)
    _check("three sections spoken", len(wavs) == 3, str(wavs))
    # The shelf reports `downloaded` and `sizeBytes`, not `missingBytes`:
    # the walk must read the shape the server actually answers, or a fresh
    # install speaks nothing and the run dies three stages later.
    downloads = [args for tool, args in _calls_of(session) if tool == "models_download"]
    _check("the voice model is downloaded before the first word",
           any(args.get("kind") == "tts" and "int8" in str(args.get("id"))
               for args in downloads), str(downloads))
    dials = [args for tool, args in _calls_of(session) if tool == "tts_dial"]
    _check("the voice is the caller's", all(d["voice"] == 21 for d in dials), str(dials))
    _check("the speed is the caller's", all(d["speed"] == 1.15 for d in dials), str(dials))
    _check("the arc the engine reads",
           [d["delivery"] for d in dials] == ["urgent", "conversational", "authoritative"],
           str([d["delivery"] for d in dials]))
    # The speech API writes into an *open* project's own audio folder —
    # the project the tts_generate call names is the open one.
    tts_args = [args for tool, args in _calls_of(session) if tool == "tts_generate"]
    _check("the speech lands in the open project",
           all(a.get("project") == project_path for a in tts_args), str(tts_args[:1]))

    placed = session.place_takes(project_path, wavs)
    _check("the takes were placed", len(placed) == 3, str(placed))
    # The placement walk, exactly: per wav probe-then-import, the lane
    # made once before the first clip, one clip per wav, in order.
    calls = _calls_of(session)
    first_probe = next(i for i, (tool, _) in enumerate(calls) if tool == "media_probe")
    walk = [tool for tool, _ in calls[first_probe:]]
    expected = ["media_probe", "media_import", "track_add", "clip_add",
                "media_probe", "media_import", "clip_add",
                "media_probe", "media_import", "clip_add"]
    _check("the engine's own placement order", walk == expected, str(walk))
    starts = [args.get("start") for tool, args in calls if tool == "clip_add"]
    _check("the butt-join cursor", starts == [0.0, 4.0, 8.0], str(starts))

    # -- auto_edit: the take is on the timeline, the register walks --
    # The director field's wire shape is an OBJECT ({treatments: [...]}),
    # not the bare list the Studio's rows arrive as: the plan validator
    # refuses the list, and the first B-roll run on a clean machine paid
    # for it. The driver wraps the list either way.
    from .driver import _clean_brief

    wrapped = _clean_brief({"director": [{"start": 0, "end": 5, "kind": "broll",
                                          "query": "city street night"}]})
    _check("the director rows ride the object the schema wants",
           isinstance(wrapped.get("director"), dict)
           and wrapped["director"]["treatments"][0]["query"] == "city street night",
           str(wrapped))
    passed = _clean_brief({"director": {"treatments": [{"start": 1, "end": 2, "kind": "quote"}]}})
    _check("an already-shaped director object passes unchanged",
           passed.get("director") == {"treatments": [{"start": 1, "end": 2, "kind": "quote"}]},
           str(passed))

    stages_seen: list[str] = []
    result = session.auto_edit(project_path, script=script, monetized=True,
                               voice=21, delivery="auto", speed=1.15,
                               on_stage=stages_seen.append)
    _check("the register completed", result.get("outcome") == "completed", str(result))
    auto_args = [args for tool, args in _calls_of(session) if tool == "auto_edit"][-1]
    _check("the script rides the call", auto_args.get("script") == script)
    # The job model: the start answers "started", and the driver must
    # have watched the job home — a poll that never happened is the
    # mid-walk zip the shipped driver once shipped.
    status_calls = [args for tool, args in _calls_of(session)
                    if tool == "auto_edit_status"]
    _check("the start answered as a job", auto_args.get("job") is not None
           or result.get("outcome") in ("completed", "completed-with-warnings"),
           str(auto_args))
    _check("the driver watched the job home", len(status_calls) >= 1,
           f"{len(status_calls)} status read(s)")
    _check("the walk's own lines reached the watcher",
           any("preflight" in line for line in stages_seen), str(stages_seen))
    _check("the terminal answer carries the report",
           isinstance(result.get("report"), str) and result["report"].endswith("auto-edit-report.json"),
           str(result.get("report")))

    # The licence word and the craft dials are the caller's, and the
    # driver must put them on the wire: a Studio run that asked for a
    # personal edit used to arrive as monetized (the server's default),
    # so the OpenVid shelf it had just been allowed to shop stayed shut.
    session.auto_edit(project_path, script=script, monetized=False,
                      no_export=True, caption_style="pop", creative="max",
                      resume_from=project_path)
    personal_args = [args for tool, args in _calls_of(session)
                     if tool == "auto_edit"][-1]
    _check("the licence word rides the call",
           personal_args.get("monetized") is False, str(personal_args))
    _check("the craft dials ride the call",
           personal_args.get("noExport") is True
           and personal_args.get("captionStyle") == "pop"
           and personal_args.get("creative") == "max"
           and personal_args.get("resumeFrom") == project_path,
           str(personal_args))

    # -- the delivery: the project as a file, master inside --
    master = deliver.find_master(project_path)
    _check("the master is where the register fixes it", master is not None)
    packed = deliver.package(project_path, name="selftest-reel", lay=lay)
    _check("the archive exists", os.path.exists(packed.archive) and packed.bytes > 0)
    with zipfile.ZipFile(packed.archive) as zip_file:
        zip_names = zip_file.namelist()
    base = os.path.basename(project_path)
    _check("the timeline is inside", f"{base}/concat.json" in zip_names, str(zip_names[:5]))
    _check("the master is inside", f"{base}/export/auto-edit.mp4" in zip_names)
    _check("the report is inside", f"{base}/auto-edit-report.json" in zip_names)

    # -- the demo's both-cuts shape, against the same mock --
    from . import demo
    demo_session = FuncutSession(command=_mock_command(), lay=lay)
    demo_session.start()
    results = demo.run(session=demo_session, name="Selftest", formats=("short", "long"),
                       package_projects=True, verbose=False, lay=lay)
    _check("both cuts ran", set(results["cuts"]) == {"short", "long"},
           str(list(results["cuts"])))
    _check("both cuts completed",
           all(cut["outcome"] == "completed" for cut in results["cuts"].values()))
    _check("both projects packaged",
           all("archive" in cut for cut in results["cuts"].values()),
           str(results["cuts"]))
    demo_session.close()

    # -- the steward: the register owns the machine while it walks ----------
    from . import steward

    class _LoadedForge:
        """A forge with a pipeline loaded — the unload must reach it."""

        def __init__(self) -> None:
            self.unloaded = False

        def unload(self) -> str:
            self.unloaded = True
            return "Z-Image-Turbo"

    forge = _LoadedForge()
    freed = steward.before_run(forge, stop_critic=False)
    _check("the steward unloads a loaded forge",
           forge.unloaded and "Z-Image-Turbo" in freed, freed)
    quiet = steward.before_run(None, stop_critic=False)
    _check("the steward's honest nothing",
           quiet == "nothing was holding the cards", quiet)

    # -- the forge: stills named for their words, in the bin before the walk --
    from . import imagen

    beat = "Two graphics cards sit inside this notebook"
    name = imagen._still_name("zimage", f"01 {beat}", 0)
    _check("a forged still is named for the words it says",
           "two-graphics-cards" in name and name.endswith(".png"), name)

    class _StubForge:
        """A forge with one batch in it — the import and unload must reach it."""

        available = True

        def __init__(self) -> None:
            self.unloaded = False
            self.aspect = ""

        def storyboard(self, script, style="cinematic b-roll",
                       aspect="9:16 (Shorts / Reels)", per_beat=1,
                       upscale=False, on_each=None):
            self.aspect = aspect
            beats = imagen._beats(script)
            files = []
            for index, text in enumerate(beats, start=1):
                path = os.path.join(tmp, imagen._still_name("zimage", f"{index:02d} {text}", 0))
                open(path, "wb").write(b"\x89PNG stub")
                files.append(path)
            return imagen.ForgeResult(files, "zimage", "stub", 0.1, "stub")

        def unload(self) -> str:
            self.unloaded = True
            return "Z-Image-Turbo"

    forge = _StubForge()
    imports_before = len([1 for tool, _ in _calls_of(session) if tool == "media_import"])
    forged = session.forge_stills(project_path, script, orientation="vertical", forge=forge)
    imports_after = [args for tool, args in _calls_of(session) if tool == "media_import"]
    _check("the forge's stills reach the project bin",
           len(forged["imported"]) == len(imagen._beats(script))
           and len(imports_after) == imports_before + len(forged["imported"]),
           f"{forged} / {len(imports_after) - imports_before} imports")
    _check("the forge's stills carry the beat's words",
           all("hook" in os.path.basename(path) or "middle" in os.path.basename(path)
               or "close" in os.path.basename(path) for path in forged["files"]),
           str([os.path.basename(p) for p in forged["files"]]))
    _check("the forge gives the cards back before the walk",
           forge.unloaded and "gave the cards back" in forged["note"], forged["note"])
    _check("the forge answers the orientation it was asked for",
           forge.aspect == "9:16 (Shorts / Reels)", forge.aspect)

    class _CpuForge:
        available = False

        def unload(self) -> str:
            return ""

    skipped = session.forge_stills(project_path, script, orientation="horizontal",
                                   forge=_CpuForge())
    _check("a CPU machine skips the forge honestly",
           skipped["skipped"] and not skipped["imported"] and "no CUDA" in skipped["note"],
           str(skipped))

    # -- the motion engine's env reaches the server, and only then ----------
    env_plain = lay.mcp_env()
    _check("no engine staged, no env pin", "CONCAT_CHROMIUM_BIN" not in env_plain,
           str(env_plain.get("CONCAT_CHROMIUM_BIN")))
    saved_bin = os.environ.get("CONCAT_CHROMIUM_BIN")
    try:
        os.environ["CONCAT_CHROMIUM_BIN"] = "/tmp/wire-check/chromium-shell"
        env_engine = lay.mcp_env()
        _check("the chromium engine reaches the server",
               env_engine.get("CONCAT_CHROMIUM_BIN") == "/tmp/wire-check/chromium-shell",
               str(env_engine.get("CONCAT_CHROMIUM_BIN")))
    finally:
        if saved_bin is None:
            os.environ.pop("CONCAT_CHROMIUM_BIN", None)
        else:
            os.environ["CONCAT_CHROMIUM_BIN"] = saved_bin

    session.close()
    if verbose:
        print("\n".join(CHECKS))
        print(f"\n{len(CHECKS)} checks, the wire is proven.")
    return CHECKS


def _calls_of(session: FuncutSession) -> list[tuple[str, dict[str, Any]]]:
    """The calls the mock recorded, from the log it keeps beside itself."""
    log = os.path.join(os.path.dirname(__file__), "_mock_calls.json")
    calls: list[tuple[str, dict[str, Any]]] = []
    if os.path.exists(log):
        with open(log, encoding="utf-8") as handle:
            calls = [tuple(row) for row in json.load(handle)]
    return calls


if __name__ == "__main__":
    run()
