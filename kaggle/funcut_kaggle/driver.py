#!/usr/bin/env python3
"""The driver: one MCP server, every tool the Studio spends, named honestly.

The 22-stage register is one call — `auto_edit` — and this module's job is
to make that call with a brief the engine's own contract accepts, then to
keep the surfaces around it honest: the handshake that names the server,
the model downloads that end before the run starts, the export loop that
waits in 590-second slices because that is the wait call's own ceiling,
and the receipts a finished run leaves beside the master.

Everything the server refuses arrives with its own words in a McpError;
the Studio shows those words, it does not paraphrase them.
"""

from __future__ import annotations

import json
import os
import re
import time
from typing import Any

from .mcp import McpError, McpStdio, notification_line
from .paths import Layout, layout

# The register's own 22, as the runner names them (concat-director's
# Stage::ALL) — the record this file keeps so a reader never has to
# wonder what order the job they are watching walks.
SPINE_STAGES = [
    "preflight", "handoff-voiceover", "script voice", "audio repair",
    "transcription", "voice signals", "survey", "understanding", "plan",
    "timeline", "the three-shelf gather", "captions", "motion", "music",
    "SFX", "preview", "revise", "timeline-ready", "verify", "watch",
    "export", "deliver",
]

# The terminal outcomes a register walk can answer with; anything else
# ("started" above all) means the walk goes on.
SPINE_TERMINAL = ("completed", "completed-with-warnings", "failed", "cancelled")

TREATMENT_KINDS = [
    "stat", "count", "chart", "map", "timeline", "scene3d", "quote",
    "chapter", "chip", "sting", "cta", "question", "lower-third",
    "headline", "compare", "leaderboard", "device", "terminal", "broll",
]

ORIENTATIONS = {"vertical": "vertical", "horizontal": "horizontal", "square": "square"}

# The forge's own aspect vocabulary, keyed by the orientation the register
# edits in: a vertical run gets vertical stills, not crops of horizontal
# ones.
ASPECT_BY_ORIENTATION = {
    "vertical": "9:16 (Shorts / Reels)",
    "horizontal": "16:9 (long-form)",
    "square": "1:1 (feed)",
}

DELIVERIES = ("neutral", "conversational", "urgent", "excited", "calm",
              "awed", "somber", "authoritative")

# The arc the engine's own script-voice stage reads: the opening section is
# the hook, the close the call, the middle the story. "auto" spends this.
ARC_DELIVERY = ("urgent", "conversational", "authoritative")

CODECS = ("h264", "hevc", "av1")

PRESETS = ("veryslow", "slower", "slow", "medium", "fast", "faster", "veryfast", "superfast", "ultrafast")


class FuncutSession:
    """A started `concat --mcp headless` and the tools it serves."""

    def __init__(self, command: str | None = None, env: dict[str, str] | None = None,
                 lay: Layout | None = None) -> None:
        self.lay = (lay or layout())
        self.command = command or self._default_command()
        self._env = env
        self.server: McpStdio | None = None
        self.handshake: dict[str, Any] = {}
        self.server_info: dict[str, Any] = {}
        # The spine job this session started, if one is walking — the id
        # `job_cancel` needs when the caller says stop.
        self._spine_job: str | None = None

    # -- lifecycle -----------------------------------------------------------

    def _default_command(self) -> str:
        launcher = os.path.join(self.lay.bin_dir, "concat")
        if os.path.exists(launcher):
            return f"{launcher} --mcp headless"
        return "concat --mcp headless"

    def start(self, extra_env: dict[str, str] | None = None) -> dict[str, Any]:
        env = self._env or self.lay.mcp_env(extra_env)
        if extra_env:
            env = {**env, **{k: v for k, v in extra_env.items() if v}}
        self.close()
        self.server = McpStdio(self.command, env=env)
        self.handshake = self.server.start() or {}
        info = self.server.call("concat_version") or {}
        self.server_info = info if isinstance(info, dict) else {}
        return self.server_info

    def close(self) -> None:
        if self.server is not None:
            self.server.close()
            self.server = None

    def restart(self, extra_env: dict[str, str] | None = None) -> dict[str, Any]:
        return self.start(extra_env)

    @property
    def alive(self) -> bool:
        return self.server is not None and self.server.alive

    def _call(self, tool: str, arguments: dict[str, Any] | None = None) -> Any:
        if self.server is None or not self.server.alive:
            raise McpError("the server is not running — start it first (Studio: System tab, or session.start())")
        return self.server.call(tool, arguments)

    # -- identity ------------------------------------------------------------

    def version(self) -> dict[str, Any]:
        info = self._call("concat_version")
        if isinstance(info, dict):
            self.server_info = info
        return self.server_info

    def tool_names(self) -> list[str]:
        result = self.server.request("tools/list", {}) if self.server else {}
        names = [t.get("name") for t in (result or {}).get("tools", []) if isinstance(t, dict)]
        return sorted(n for n in names if isinstance(n, str))

    # -- models ----------------------------------------------------------------

    def models_list(self) -> dict[str, Any]:
        reply = self._call("models_list")
        return reply if isinstance(reply, dict) else {}

    def models_download(self, kind: str, model_id: str = "all") -> str:
        """A download as a job, waited for in the wait call's own slices."""
        job = self._call("models_download", {"kind": kind, "id": model_id})
        job_id = _job_id(job)
        if not job_id:
            return "already on disk"
        return self._wait_analysis(job_id)

    def _wait_analysis(self, job_id: Any, max_minutes: int = 25) -> str:
        deadline = time.time() + max_minutes * 60
        last = ""
        while time.time() < deadline:
            status = self._call("analysis_wait", {"job": job_id, "timeoutSeconds": 590})
            state = _job_state(status)
            last = state or last
            if state in ("done", "failed", "cancelled"):
                return state
            time.sleep(1.0)
        return last or "waiting"

    # -- projects ---------------------------------------------------------------

    def project_create(self, name: str, orientation: str = "vertical",
                       rate: int = 30) -> dict[str, Any]:
        size = {"vertical": (1080, 1920), "horizontal": (1920, 1080),
                "square": (1080, 1080)}[ORIENTATIONS[orientation]]
        reply = self._call("project_create", {
            "location": self.lay.edits,
            "name": name,
            "video": {"width": size[0], "height": size[1], "rateNum": rate, "rateDen": 1},
        })
        return reply if isinstance(reply, dict) else {}

    def media_import(self, project_path: str, file: str) -> dict[str, Any]:
        reply = self._call("media_import", {"path": project_path, "file": file})
        return reply if isinstance(reply, dict) else {}

    def tts_generate(self, project: str, text: str, voice: int = 0, speed: float = 1.0,
                     delivery: str = "neutral", model: str | None = None) -> dict[str, Any]:
        args: dict[str, Any] = {
            "project": project, "text": text, "voice": voice,
            "speed": speed, "delivery": delivery,
        }
        if model:
            args["model"] = model
        job = self._call("tts_generate", args)
        return self._wait_job_output(job)

    def _wait_job_output(self, job: Any, max_minutes: int = 20) -> Any:
        """A job's own output, whatever shape the wire carries it in.

        The real server keeps a speech job's SpeakResult as JSON **text**
        inside `JobStatus.output`; the first version of this helper read the
        text, saw it was not a dict, and handed back the whole status -
        whose `path` is the project folder, so the placement walk probed a
        directory and died. The text is returned now, and the caller's own
        decoder reads the wav out of it.
        """
        job_id = _job_id(job)
        if not job_id:
            return job if isinstance(job, dict) else {}
        deadline = time.time() + max_minutes * 60
        while time.time() < deadline:
            status = self._call("analysis_wait", {"job": job_id, "timeoutSeconds": 590})
            if _job_state(status) in ("done", "failed", "cancelled"):
                out = _job_output(status)
                if isinstance(out, (dict, str)) and out:
                    return out
                return status if isinstance(status, dict) else {}
            time.sleep(1.0)
        return {}

    # -- the voice, spoken before the run (real voice control) ------------------

    def ensure_tts_models(self) -> list[str]:
        """The voice row a script-voiced run needs, downloaded; returns its id.

        The shelf reports `downloaded` and `sizeBytes`, not the
        `missingBytes` the first version of this walk filtered on - so a
        fresh install answered an empty list, skipped the download, and
        the run died at speech with a model-not-downloaded refusal. The
        compact Kokoro row is the one the engine's default voice speaks
        with; the other banks (Chatterbox, Pocket, the full-precision
        Kokoro) stay on the shelf until a caller asks for them by name.
        A download that does not finish is raised here, with the model
        named, instead of being discovered three stages later.
        """
        models = self.models_list()
        rows = [row for row in models.get("tts", []) if isinstance(row, dict)]
        missing = [row for row in rows
                   if row.get("id")
                   and (row.get("missingBytes") or row.get("downloaded") is False)]
        if not missing:
            return []
        # The engine's own default: the compact Kokoro build. A shelf that
        # does not carry it falls back to any Kokoro row, then to the first
        # missing row - never to silence.
        preferred = ([row for row in missing if "int8" in str(row.get("id", ""))]
                     or [row for row in missing if row.get("family") == "kokoro"]
                     or missing[:1])
        spent: list[str] = []
        for row in preferred:
            target = str(row.get("id"))
            state = self.models_download("tts", target)
            if state not in ("done", "already on disk"):
                raise McpError(
                    f"the TTS model {target} did not download ({state}) - "
                    "the run cannot speak its script; download it with "
                    "models_download {kind: 'tts'} or Settings > Speech")
            spent.append(target)
        return spent

    def speak_sections(self, project_path: str, script: str, voice: int = 8,
                       delivery: str = "auto", speed: float = 1.0,
                       ensure_models: bool = True,
                       on_each=None) -> list[str]:
        """The script spoken, one wav per section — the caller's own voice.

        The register's own script-voice stage speaks a script with voice 8
        and a delivery it derives from the arc; this is the same walk with
        the voice, delivery and speed the caller picked, so a Kaggle run
        answers the same knob the GUI's speech pane answers. The sections
        split the way the engine splits them — a blank line is the
        boundary — and "auto" spends the engine's own arc rule.

        `project_path` must be a project the server has open (the one
        `project_create` answers): the wav lands in that project's own
        audio folder, the same place the register's takes land.

        Returns the wav paths, in order; an empty list means nothing was
        worth speaking.
        """
        sections = [s.strip() for s in (script or "").split("\n\n") if s.strip()]
        if not sections:
            return []
        if ensure_models:
            self.ensure_tts_models()
        if delivery not in ("auto",) + DELIVERIES:
            raise McpError(f"unknown delivery {delivery!r}; choose auto or one of "
                           + ", ".join(DELIVERIES))
        speed = float(speed)
        if not 0.5 <= speed <= 2.0:
            raise McpError("speed must be a number from 0.5 to 2")
        wavs: list[str] = []
        for at, section in enumerate(sections):
            if delivery == "auto":
                if len(sections) > 1 and at == 0:
                    section_delivery = ARC_DELIVERY[0]
                elif len(sections) > 1 and at + 1 == len(sections):
                    section_delivery = ARC_DELIVERY[2]
                else:
                    section_delivery = ARC_DELIVERY[1]
            else:
                section_delivery = delivery
            if on_each:
                on_each(f"section {at + 1}/{len(sections)} — voice {voice}, "
                        f"{section_delivery}: {section[:60]}")
            out = self.tts_generate(project_path, section, voice=voice,
                                    speed=speed, delivery=section_delivery)
            wav = _spoken_wav(out)
            if not wav:
                raise McpError(f"tts_generate answered without a wav path: {out}")
            wavs.append(wav)
        return wavs

    def place_takes(self, project_path: str, wavs: list[str],
                    on_each=None) -> list[str]:
        """Wavs onto the timeline's own voiceover lane — the run's take.

        The same calls the register's script-voice stage makes, in the same
        order: probe (the file's own duration is the truth the butt-join
        needs), import (the bin), the lane (once, at the bottom), the clip.
        A wav the reader cannot open raises with its own words.
        """
        placed: list[str] = []
        lane = ""
        cursor = 0.0
        for wav in wavs:
            probe = self._call("media_probe", {"path": wav})
            duration = _probe_duration(probe)
            if duration is None or duration <= 0:
                raise McpError(f"the probe did not report a positive duration for {wav}")
            imported = self._call("media_import", {"path": project_path, "file": wav})
            media_id = (imported or {}).get("createdId") if isinstance(imported, dict) else None
            if not media_id:
                raise McpError(f"media_import answered without a createdId for {wav}: {imported}")
            if not lane:
                added = self._call("track_add", {"path": project_path, "bottom": True})
                lane = (added or {}).get("createdId") if isinstance(added, dict) else None
                if not lane:
                    raise McpError(f"track_add answered without a createdId: {added}")
            clip = self._call("clip_add", {"path": project_path, "mediaId": media_id,
                                            "trackId": lane, "start": round(cursor, 3)})
            clip_id = (clip or {}).get("createdId") if isinstance(clip, dict) else None
            if not clip_id:
                raise McpError(f"clip_add answered without a createdId: {clip}")
            placed.append(clip_id)
            cursor += duration
            if on_each:
                on_each(f"take placed at {cursor - duration:.1f}s ({duration:.1f}s)")
        return placed

    def voice_project(self, project_path: str, script: str, voice: int = 8,
                      delivery: str = "auto", speed: float = 1.0,
                      on_each=None) -> list[str]:
        """Speak the script and land it as the project's narration take.

        The project must be open with the server (the state
        `project_create` leaves it in) — the wavs land in its own audio
        folder and the take on its own lane.
        """
        wavs = self.speak_sections(project_path, script, voice=voice,
                                   delivery=delivery, speed=speed,
                                   on_each=on_each)
        if not wavs:
            return []
        return self.place_takes(project_path, wavs, on_each=on_each)

    # -- the forge, before the spine -------------------------------------------

    def forge_stills(self, project_path: str, script: str, orientation: str = "vertical",
                     style: str = "cinematic b-roll", per_beat: int = 1,
                     forge: Any = None, on_each=None) -> dict[str, Any]:
        """The image forge as the gather's first shelf — or its honest skip.

        On a CUDA machine the script's beats become stills, named for the
        words they say (the local-bin shelf answers a slot by the words in a
        file's own name), and they are imported into the project before the
        register walks. On a CPU machine the forge stays closed and the run
        keeps the shelf-and-typography edit it always ran. The cards are
        given back before the walk: NVENC and the chromium engine want them,
        and the lazy pipelines reload on the next batch.
        """
        from . import imagen as imagen_mod

        forge = forge if forge is not None else imagen_mod.ImageForge()
        if not getattr(forge, "available", False):
            return {"files": [], "imported": [], "skipped": True,
                    "note": ("no CUDA device — the forge is a GPU room; "
                             "the register keeps its shelf edit")}
        aspect = ASPECT_BY_ORIENTATION.get(orientation, ASPECT_BY_ORIENTATION["vertical"])
        result = forge.storyboard(script, style=style, aspect=aspect,
                                  per_beat=per_beat, on_each=on_each)
        imported = imagen_mod.send_to_project_bin(self, project_path, result.files)
        # The register owns the machine while it walks; the forge's VRAM is
        # furniture until the next batch, and the lazy holders reload then.
        freed = forge.unload() if hasattr(forge, "unload") else ""
        placed = [path for path in imported if path]
        note = (f"{len(placed)} forged still(s) in the bin" if placed
                else "the forge made no stills — the register keeps its shelf edit")
        if freed:
            note += f"; the forge gave the cards back ({freed})"
        return {"files": result.files, "imported": placed, "skipped": False,
                "seconds": result.seconds, "note": note}

    # -- the spine ----------------------------------------------------------------

    def auto_edit(self, project_path: str, script: str | None = None,
                  stock_provider: str = "pexels", copy: bool = True,
                  monetized: bool = True, brief: dict[str, Any] | None = None,
                  orientation: str | None = None,
                  voice: int | None = None, delivery: str = "auto",
                  speed: float = 1.0, on_each=None, on_stage=None,
                  no_export: bool = False, caption_style: str | None = None,
                  creative: str | None = None,
                  resume_from: str | None = None) -> dict[str, Any]:
        """One call, the whole 22-stage register — started, then watched home.

        The brief is merged field-by-field into creative-brief.json before the
        run; treatments, aspects and the platform pack ride in it. The call
        is a **job**: the server answers `outcome: "started"` with a job id
        at once, and the walk goes on without this call — so this method
        watches it home, `auto_edit_status` poll by poll, until the outcome
        is terminal. A watcher that wants the run's own words as it walks
        passes `on_stage`; the voice's own lines reach `on_each` as before.

        A `voice` numbered (the Kokoro shelf is 0-52) speaks the script into
        the project as its narration take *before* the register walks — the
        same tts/probe/import/lane/clip walk the engine's own script-voice
        stage makes, with the caller's own dial — and the register then
        spends the take it finds (`voice=None` lets the register speak with
        its own defaults, exactly the GUI's one-click behaviour).
        """
        if voice is not None and script and script.strip():
            # A script-voiced run speaks before the register opens the
            # project, so the TTS call needs it open here.
            self._call("project_open", {"path": project_path})
            self.voice_project(project_path, script, voice=int(voice),
                               delivery=delivery, speed=speed, on_each=on_each)
        arguments: dict[str, Any] = {"path": project_path, "copy": copy}
        if script:
            arguments["script"] = script
        arguments["stockProvider"] = stock_provider
        # The licence word is the run's, not a default the server has to
        # guess: without it every Studio run was read as monetized and the
        # OpenVid shelf it had just been handed stayed shut.
        arguments["monetized"] = bool(monetized)
        if orientation:
            arguments["orientation"] = ORIENTATIONS[orientation]
        if brief:
            arguments["brief"] = _clean_brief(brief)
        if no_export:
            arguments["noExport"] = True
        if caption_style:
            arguments["captionStyle"] = caption_style
        if creative:
            arguments["creative"] = creative
        if resume_from:
            arguments["resumeFrom"] = resume_from
        reply = self._call("auto_edit", arguments)
        if not isinstance(reply, dict):
            return {}
        job = reply.get("job")
        if not job or reply.get("outcome") in SPINE_TERMINAL:
            # A synchronous answer (an older server, or the run refused
            # before it began): the walk already ended in this reply.
            return reply
        return self._watch_spine(job, on_stage=on_stage)

    def _watch_spine(self, job: Any, on_stage=None,
                     max_minutes: int = 170) -> dict[str, Any]:
        """The started run watched home: `auto_edit_status`, poll by poll.

        The status reply is bounded by design — state, progress, a bounded
        batch of the run's own recent lines — so a poll every few seconds
        costs nothing and a watcher that polls once a minute misses nothing
        that matters. The terminal reply carries everything the synchronous
        run ever answered: outcome, report, receipt, write errors, the
        resume note. A failed or cancelled run answers as an error outcome
        (the server marks the reply `isError`); its JSON is the same shape,
        so it is recovered from the error's own words and returned, never
        raised — the caller reads `outcome: "failed"` like any other end.
        """
        self._spine_job = str(job)
        try:
            deadline = time.time() + max_minutes * 60
            while time.time() < deadline:
                status = self._spine_status(job)
                # The status reply's `recent` lines are drained per read —
                # every line in every reply is new since the last one.
                for line in status.get("recent") or []:
                    if on_stage:
                        try:
                            on_stage(line)
                        except Exception:
                            pass
                outcome = status.get("outcome")
                if outcome in SPINE_TERMINAL:
                    return status
                if status.get("running") is False:
                    # The walk stopped without its answer yet — one more
                    # read after a settle, then the outcome is the truth.
                    time.sleep(3.0)
                    settled = self._spine_status(job)
                    for line in settled.get("recent") or []:
                        if on_stage:
                            try:
                                on_stage(line)
                            except Exception:
                                pass
                    if settled.get("outcome") in SPINE_TERMINAL:
                        return settled
                    if settled.get("running") is False:
                        return settled
                time.sleep(5.0)
            return {"outcome": "timeout",
                    "job": job,
                    "detail": f"the run was still walking after {max_minutes} minutes of watching"}
        finally:
            self._spine_job = None

    def _spine_status(self, job: Any) -> dict[str, Any]:
        """One status read; a failed run's error words carry its JSON."""
        try:
            status = self._call("auto_edit_status", {"job": job})
        except McpError as error:
            recovered = _json_after_colon(str(error))
            if isinstance(recovered, dict):
                return recovered
            raise
        return status if isinstance(status, dict) else {}

    def cancel_spine(self) -> dict[str, Any]:
        """`job_cancel` for the run this session started, if one is walking.

        The ask lands at the next stage boundary; the reply says whether a
        run was still walking to stop. A run that already ended is not an
        error — there was nothing to stop.
        """
        job = self._spine_job
        if not job:
            return {"stopped": False, "detail": "no spine job of this session is walking"}
        try:
            reply = self._call("job_cancel", {"job": job})
        except McpError as error:
            return {"stopped": False, "detail": str(error)}
        return reply if isinstance(reply, dict) else {"stopped": False}

    def creative_brief(self, project_path: str, brief: dict[str, Any] | None = None) -> dict[str, Any]:
        if brief is None:
            reply = self._call("creative_brief", {"path": project_path, "action": "get"})
        else:
            reply = self._call("creative_brief", {"path": project_path, "action": "set",
                                                  "brief": _clean_brief(brief)})
        return reply if isinstance(reply, dict) else {}

    # -- export ---------------------------------------------------------------------

    def export(self, project_path: str, output: str, codec: str = "h264",
               crf: int = 18, preset: str = "slow", width: int | None = None,
               height: int | None = None) -> dict[str, Any]:
        """An export with the house dial: CRF 18, preset slow.

        On a T4 the encoder walk leads with NVENC when the driver is there —
        the export sheet's GPU row is the window's own, but headless the
        hardware families lead where reachable, and on this GPU that is
        NVENC. CRF maps to NVENC's own constant-quality dial.
        """
        args: dict[str, Any] = {"path": project_path, "output": output,
                                "codec": codec, "crf": int(crf), "preset": preset}
        if width and height:
            args["width"] = int(width)
            args["height"] = int(height)
        started = self._call("export_start", args)
        job = _job_id(started)
        if not job:
            return {"state": "failed", "detail": started}
        return self.export_wait(job)

    def export_wait(self, job: str, max_minutes: int = 120) -> dict[str, Any]:
        """The wait call's own ceiling is 590 s a slice; the loop keeps slicing."""
        deadline = time.time() + max_minutes * 60
        status: dict[str, Any] = {}
        while time.time() < deadline:
            status = self._call("export_wait", {"job": job, "timeoutSeconds": 590}) or {}
            if _job_state(status) in ("done", "failed", "cancelled"):
                break
            time.sleep(1.0)
        return status if isinstance(status, dict) else {"state": "unknown"}

    # -- stock and shelves -------------------------------------------------------------

    def stock_search(self, provider: str, query: str, orientation: str | None = None,
                     limit: int = 12, kind: str = "video") -> dict[str, Any]:
        args: dict[str, Any] = {"provider": provider, "query": query, "limit": int(limit), "kind": kind}
        if orientation:
            args["orientation"] = ORIENTATIONS.get(orientation, orientation)
        reply = self._call("stock_search", args)
        return reply if isinstance(reply, dict) else {}

    def openvid_status(self) -> dict[str, Any]:
        reply = self._call("openvid_status")
        return reply if isinstance(reply, dict) else {}

    # -- receipts ----------------------------------------------------------------------

    def read_receipt(self, project_path: str) -> dict[str, Any]:
        """The report and receipt a finished run leaves beside the master."""
        out: dict[str, Any] = {}
        for leaf in ("auto-edit-report.json", "auto-edit-receipt.json"):
            path = os.path.join(project_path, leaf)
            if os.path.exists(path):
                try:
                    with open(path, encoding="utf-8") as handle:
                        out[leaf] = json.load(handle)
                except (OSError, ValueError) as error:
                    out[leaf] = {"unreadable": str(error)}
        return out

    # -- observation -------------------------------------------------------------------

    def drain_log(self) -> list[str]:
        if self.server is None:
            return []
        lines = []
        for note in self.server.drain_notifications():
            line = notification_line(note)
            if line:
                lines.append(line)
        return lines


# -- helpers ---------------------------------------------------------------------


def _json_after_colon(message: str) -> Any:
    """The JSON object a tool-error message carries after its tool prefix.

    A failed run's `auto_edit_status` reply is marked `isError`, so the
    client raises `McpError("auto_edit_status: {json…}")`; the JSON is the
    run's own terminal answer and must not be lost to the raising.
    """
    text = message.split(":", 1)[1].strip() if ":" in message else message
    try:
        return json.loads(text)
    except ValueError:
        return None


def _job_id(reply: Any) -> Any:
    if isinstance(reply, dict):
        for key in ("job", "jobId", "id"):
            if key in reply and reply[key] is not None:
                return reply[key]
        # A serde variant wrapper ({"Started": {...}}) carries the job inside.
        if len(reply) == 1:
            (inner,) = reply.values()
            if isinstance(inner, dict):
                return _job_id(inner)
        nested = reply.get("output")
        if isinstance(nested, dict):
            return _job_id(nested)
    return None


def _job_state(reply: Any) -> str | None:
    if isinstance(reply, dict):
        state = reply.get("state")
        if isinstance(state, str):
            return state
        for nested_key in ("output", "status"):
            nested = reply.get(nested_key)
            if isinstance(nested, dict) and isinstance(nested.get("state"), str):
                return nested["state"]
    return None


def _job_output(reply: Any) -> Any:
    if isinstance(reply, dict):
        return reply.get("output", reply)
    return reply


def _spoken_wav(out: Any) -> str | None:
    """The wav path in a speech job's output (SpeakResult carries
    {path, duration}; an older server answers the bare path)."""
    if isinstance(out, dict):
        path = out.get("path") or out.get("wav") or out.get("file")
        if isinstance(path, str) and path:
            return path
        text = out.get("output")
        if isinstance(text, str):
            try:
                parsed = json.loads(text)
            except ValueError:
                return text if text.strip().endswith(".wav") else None
            return _spoken_wav(parsed)
        return None
    if isinstance(out, str):
        try:
            return _spoken_wav(json.loads(out))
        except ValueError:
            return out if out.strip().endswith(".wav") else None
    return None


def _probe_duration(probe: Any) -> float | None:
    """The reader's own duration, wherever the report carries it."""
    if not isinstance(probe, dict):
        return None
    for holder in (probe.get("probe"), probe):
        if not isinstance(holder, dict):
            continue
        for field in ("duration", "durationSeconds", "seconds", "length"):
            value = holder.get(field)
            if isinstance(value, (int, float)) and value > 0:
                return float(value)
    return None


def _clean_brief(brief: dict[str, Any]) -> dict[str, Any]:
    """Drop the empty rows; a malformed row drops itself, never the run.

    `director` is the one field whose wire shape is not the shape a caller
    naturally writes: the schema wants an OBJECT (`{treatments: [...]}`),
    while the Studio's rows and a hand-written brief both arrive as a bare
    list. The list is wrapped here, so the plan validator sees the object
    it requires instead of refusing the whole brief with "is not
    [\\"object\\"]" - the failure the first B-roll run on the clean machine
    paid for.
    """
    cleaned: dict[str, Any] = {}
    for key, value in brief.items():
        if value is None or value == "" or value == [] or value == {}:
            continue
        if key == "director":
            rows = value.get("treatments") if isinstance(value, dict) else value
            kept_rows = []
            for row in rows if isinstance(rows, list) else []:
                if not isinstance(row, dict):
                    continue
                kept = {k: row[k] for k in ("start", "end", "kind", "words", "query", "note")
                        if row.get(k) not in (None, "", [])}
                if kept.get("start") is not None and kept.get("end") is not None and kept.get("kind"):
                    kept_rows.append(kept)
            if kept_rows:
                cleaned["director"] = {"treatments": kept_rows}
            continue
        cleaned[key] = value
    return cleaned
