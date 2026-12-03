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
import time
from typing import Any

from .mcp import McpError, McpStdio, notification_line
from .paths import Layout, layout

SPINE_STAGES = [
    "preflight", "handoff", "script voice", "audio repair", "transcription",
    "voice signals", "survey", "understanding", "plan", "timeline",
    "the three-shelf gather", "captions", "motion", "music", "SFX",
    "preview", "revise", "verify", "watch", "export", "deliver",
]

TREATMENT_KINDS = [
    "stat", "count", "chart", "map", "timeline", "scene3d", "quote",
    "chapter", "chip", "sting", "cta", "question", "lower-third",
    "headline", "compare", "leaderboard", "device", "terminal", "broll",
]

ORIENTATIONS = {"vertical": "vertical", "horizontal": "horizontal", "square": "square"}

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

    def _wait_job_output(self, job: Any, max_minutes: int = 20) -> dict[str, Any]:
        job_id = _job_id(job)
        if not job_id:
            return job if isinstance(job, dict) else {}
        deadline = time.time() + max_minutes * 60
        while time.time() < deadline:
            status = self._call("analysis_wait", {"job": job_id, "timeoutSeconds": 590})
            if _job_state(status) in ("done", "failed", "cancelled"):
                out = _job_output(status)
                if isinstance(out, dict):
                    return out
                return status if isinstance(status, dict) else {}
            time.sleep(1.0)
        return {}

    # -- the spine ----------------------------------------------------------------

    def auto_edit(self, project_path: str, script: str | None = None,
                  stock_provider: str = "pexels", copy: bool = True,
                  monetized: bool = True, brief: dict[str, Any] | None = None,
                  orientation: str | None = None) -> dict[str, Any]:
        """One call, the whole 22-stage register.

        The brief is merged field-by-field into creative-brief.json before the
        run; treatments, aspects and the platform pack ride in it. The call
        blocks for as long as the run takes — the server's own budget for it
        is 3600 s — so the Studio runs it on a worker thread and reads the
        notifications for the live log.
        """
        arguments: dict[str, Any] = {"path": project_path, "copy": copy}
        if script:
            arguments["script"] = script
            arguments["stockProvider"] = stock_provider
        else:
            arguments["stockProvider"] = stock_provider
        if orientation:
            arguments["orientation"] = ORIENTATIONS[orientation]
        if brief:
            arguments["brief"] = _clean_brief(brief)
        reply = self._call("auto_edit", arguments)
        return reply if isinstance(reply, dict) else {}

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


def _clean_brief(brief: dict[str, Any]) -> dict[str, Any]:
    """Drop the empty rows; a malformed row drops itself, never the run."""
    cleaned: dict[str, Any] = {}
    for key, value in brief.items():
        if value is None or value == "" or value == [] or value == {}:
            continue
        if key == "director" and isinstance(value, list):
            rows = []
            for row in value:
                if not isinstance(row, dict):
                    continue
                kept = {k: row[k] for k in ("start", "end", "kind", "words", "query", "note")
                        if row.get(k) not in (None, "", [])}
                if kept.get("start") is not None and kept.get("end") is not None and kept.get("kind"):
                    rows.append(kept)
            if rows:
                cleaned["director"] = rows
            continue
        cleaned[key] = value
    return cleaned
