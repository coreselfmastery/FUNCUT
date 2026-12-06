#!/usr/bin/env python3
"""The Studio: the editor's own face, served from a Kaggle cell.

One Gradio app, seven panes, every one of them the same machine the desktop
editor is — driven through `concat --mcp headless` on the notebook's own
disk. The AUTO EDIT pane walks the 22-stage register from a script, a brief
and a voice the caller picks (spoken before the run, the same walk the
engine's own script-voice stage makes); the Image Forge spends both T4s on
Apache-licensed Z-Image stills and files them into the project's bin where
the gather finds them; the Director pane holds the author's seat
(treatments, plan.json, the watcher); Deliver packages the run's whole
project folder — the editable deliverable, the Premiere-shaped hand-off;
Export ships the master on NVENC with the house dial; Models and System
keep the shelves stocked and the machine honest.

The log below the tabs is the server's own voice — the notifications it
sends while it works, one line at a time, nothing paraphrased.
"""

from __future__ import annotations

import json
import os
import secrets
import threading
import time
from typing import Any

from . import deliver as deliver_mod
from . import gpu as gpu_mod
from . import steward
from . import vlm
from .brand import CSS, header_html, kicker_html
from .driver import (CODECS, DELIVERIES, PRESETS, TREATMENT_KINDS, FuncutSession)
from .imagen import ASPECTS, STYLE_PRESETS, ImageForge, beat_as_prompt, _beats
from .mcp import McpError
from .paths import disk_report, layout


class Studio:
    """The app, its session, its forge, and the log they share."""

    def __init__(self, session: FuncutSession | None = None, forge: ImageForge | None = None) -> None:
        # The session's layout wins when one is handed in, so a Studio built
        # on a session that lives in a test tree delivers into that tree.
        self.lay = (session.lay if session is not None else None) or layout()
        self.session = session or FuncutSession(lay=self.lay)
        self.forge = forge or ImageForge()
        self._log_lock = threading.Lock()
        self._log_lines: list[str] = []
        self._spine_running = threading.Event()
        self._last_result: dict[str, Any] = {}

    # -- the shared log ---------------------------------------------------------

    def say(self, line: str) -> None:
        stamp = time.strftime("%H:%M:%S")
        with self._log_lock:
            self._log_lines.append(f"[{stamp}] {line}")
            if len(self._log_lines) > 400:
                self._log_lines = self._log_lines[-400:]

    def log_tail(self, count: int = 60) -> str:
        with self._log_lock:
            return "\n".join(self._log_lines[-count:])

    def _require_server(self) -> FuncutSession:
        if not self.session.alive:
            self.say("the server was not running — starting it")
            info = self.session.start()
            self.say(f"concat {info.get('concat', '?')} answered; it writes under "
                     f"{info.get('mcp', {}).get('writesUnder', self.lay.edits)}")
        return self.session

    def _projects(self) -> list[str]:
        """Project folders under the writable roots — the honest list."""
        found: list[str] = []
        if os.path.isdir(self.lay.edits):
            for name in sorted(os.listdir(self.lay.edits)):
                path = os.path.join(self.lay.edits, name)
                if os.path.isdir(path) and (os.path.exists(os.path.join(path, "concat.json"))):
                    found.append(path)
        return found

    def _api_keys(self) -> dict[str, bool]:
        keys = {"PEXELS_API_KEY": bool(os.environ.get("PEXELS_API_KEY")),
                "PIXABAY_API_KEY": bool(os.environ.get("PIXABAY_API_KEY"))}
        try:
            from kaggle_secrets import UserSecretsClient

            vault = UserSecretsClient()
            for name in keys:
                if not keys[name]:
                    try:
                        os.environ[name] = vault.get_secret(name)
                        keys[name] = True
                    except Exception:
                        pass
        except Exception:
            pass
        return keys

    # -- AUTO EDIT ------------------------------------------------------------

    def run_auto_edit(self, name, orientation, aspects, voice, delivery, speed,
                      stock_provider, monetized, script, audience, platform, goal,
                      thesis, curiosity_gap, payoff, arc, tone, reference_style,
                      constraints, avoid, treatments, forge_stills=True):
        if self._spine_running.is_set():
            return ("A run is already walking the register — one spine at a time.", None, "", None, "")
        if not (script or "").strip():
            return ("The register edits narration. Paste a script — the run voices it, then cuts it.", None, "", None, "")
        keys = self._api_keys()
        if stock_provider == "none":
            provider = "pexels"
            note = "no live shelf: the gather fills from the project's bin (the forge's stills) and typography"
        else:
            provider = stock_provider
            note = (f"live shelf: {provider}" if keys.get(f"{provider.upper()}_API_KEY")
                    else f"live shelf: {provider} without a key — licensed shelves refuse, the bin and typography answer")
        self._spine_running.set()
        try:
            # The steward's rule: the register owns the machine while it
            # walks — the forge's pipelines drop, the critic stops, and
            # NVENC and the chromium engine find both cards free.
            freed = steward.before_run(self.forge)
            if freed != "nothing was holding the cards":
                self.say(f"the steward freed {freed} — the register owns the machine")
            session = self._require_server()
            self.say(f"project '{name or 'Reel'}' — {orientation}"
                     + (f" + companions {aspects}" if aspects else ""))
            self.say(note)
            project = session.project_create(name or "Reel", orientation=orientation)
            project_path = project.get("path") or os.path.join(self.lay.edits, name or "Reel")
            self.say(f"project: {project_path}")
            brief: dict[str, Any] = {}
            for key, value in (("audience", audience), ("platform", platform), ("goal", goal),
                               ("thesis", thesis), ("curiosityGap", curiosity_gap),
                               ("payoff", payoff), ("emotionalArc", arc), ("tone", tone),
                               ("referenceStyle", reference_style), ("constraints", constraints),
                               ("avoid", avoid)):
                if (value or "").strip():
                    brief[key] = value.strip()
            if monetized is False:
                brief["monetized"] = False
            if aspects:
                brief["aspects"] = list(aspects)
            rows = _treatment_rows(treatments)
            if rows:
                brief["director"] = rows
                self.say(f"{len(rows)} treatment row(s) take their seats on their spans")
            self.say(f"the voice is spoken first — Kokoro {int(voice)}, delivery {delivery}, speed {speed}")
            if forge_stills:
                # The forge is the gather's first shelf on a GPU machine: one
                # still per beat, named for its own words, in the bin before
                # the register walks. A CPU machine answers its honest skip.
                forged = session.forge_stills(project_path, script.strip(),
                                              orientation=orientation, forge=self.forge,
                                              on_each=lambda line: self.say(f"forge: {line}"))
                self.say(forged["note"])
            self.say("the register walks — preflight first, the models before the words")
            result = session.auto_edit(project_path, script=script.strip(),
                                       stock_provider=provider, monetized=bool(monetized),
                                       brief=brief, orientation=orientation,
                                       voice=int(voice), delivery=delivery,
                                       speed=float(speed),
                                       on_each=lambda line: self.say(f"voice: {line}"),
                                       on_stage=lambda line: self.say(line))
            outcome = result.get("outcome", "unknown")
            self.say(f"the run answered: {outcome}")
            self._last_result = result
            run_project = result.get("project", project_path)
            master = os.path.join(run_project, "export", "auto-edit.mp4")
            video = master if os.path.exists(master) else None
            summary = _outcome_markdown(result, project_path)
            # The editable project, packaged beside the master: the
            # Premiere-shaped hand-off — unzip on the PC, File → Open,
            # every clip and caption where the run left it.
            archive, archive_note = None, ""
            try:
                packed = deliver_mod.package(run_project, lay=self.lay)
                archive = packed.archive
                archive_note = packed.as_markdown()
                self.say(f"packaged the project: {packed.archive} "
                         f"({packed.bytes / 1e6:.0f} MB)")
                summary = summary + "\n\n" + archive_note
            except (OSError, FileNotFoundError) as error:
                self.say(f"packaging refused: {error}")
            receipts = json.dumps(session.read_receipt(run_project),
                                  indent=2, ensure_ascii=False)[:20000]
            return summary, video, receipts, archive, self._deliveries_markdown()
        except (McpError, RuntimeError) as error:
            self.say(f"the run stopped: {error}")
            return (f"The run stopped with its own words:\n\n```\n{error}\n```", None, "", None, "")
        finally:
            self._spine_running.clear()

    def stop_auto_edit(self):
        """The Stop button: `job_cancel`, at the next stage boundary.

        The run's own rollback is the runner's (a cancelled run rolls its
        stages back); the Studio only asks. A run that already ended is
        answered honestly — there was nothing to stop.
        """
        if not self._spine_running.is_set():
            return "No run is walking — there is nothing to stop."
        try:
            reply = self._require_server().cancel_spine()
            stopped = bool(reply.get("stopping")) or "stopping" in reply
            self.say("stop asked — the run rolls back at its next stage boundary"
                     if stopped else f"the stop was refused: {reply}")
            return ("Stop asked — the run rolls back at its next stage boundary. "
                    "The log below tells the story as it lands.")
        except (McpError, RuntimeError) as error:
            self.say(f"the stop was refused: {error}")
            return f"The stop was refused:\n\n```\n{error}\n```"

    # -- IMAGE FORGE ---------------------------------------------------------

    def forge_generate(self, model, prompt, style, aspect, count, steps, seed, upscale):
        if not self.forge.available:
            return ("No CUDA device answered — the forge is a GPU room; the CPU notebook keeps its honest no.", [])
        if not (prompt or "").strip():
            return ("Name the picture first — the forge does not guess a subject.", [])
        self.forge.model = model if model in ("zimage", "sdxl") else "zimage"
        self.say(f"forge: {self.forge.model}, {aspect}, {count} still(s), steps {steps}"
                 + (", 4x polish" if upscale else ""))
        try:
            result = self.forge.generate(prompt.strip(), aspect=aspect, count=int(count),
                                         style=style, steps=int(steps) or None,
                                         seed=int(seed) if seed else None, upscale=bool(upscale),
                                         on_each=lambda line: self.say(f"forge: {line}"))
            self.say(f"forge: {len(result.files)} still(s) in {result.seconds:.0f}s — {result.cards}")
            gallery = [(path, os.path.basename(path)) for path in result.files]
            self._last_result = {"forge_files": result.files}
            note = (f"**{len(result.files)} still(s)** in {result.seconds:.0f} s — {result.cards}."
                    + ("" if not upscale else " Polished 4x where the card had the room."))
            return note, gallery
        except Exception as error:
            self.say(f"forge refused: {error}")
            return (f"The forge refused:\n\n```\n{error}\n```", [])

    def forge_storyboard(self, script, style, aspect, upscale):
        if not self.forge.available:
            return ("No CUDA device answered — the forge is a GPU room.", [])
        if not (script or "").strip():
            return ("Paste the script — every sentence is a picture waiting to be named.", [])
        try:
            result = self.forge.storyboard(script, style=style, aspect=aspect,
                                           upscale=bool(upscale),
                                           on_each=lambda line: self.say(f"storyboard: {line}"))
            self.say(f"storyboard: {result.note} — {result.cards}")
            gallery = [(path, os.path.basename(path)) for path in result.files]
            self._last_result = {"forge_files": result.files}
            return (f"**{result.note}** in {result.seconds:.0f} s — {result.cards}. "
                    f"The stills are in the media shelf; 'Send to the bin' makes them the gather's first shelf."), gallery
        except Exception as error:
            self.say(f"storyboard refused: {error}")
            return (f"The storyboard refused:\n\n```\n{error}\n```", [])

    def forge_send_to_bin(self, project_path):
        files = (self._last_result or {}).get("forge_files") or []
        if not files:
            return "Nothing forged yet — generate stills first, then send them."
        if not project_path:
            return "Pick the project whose bin should hold them."
        session = self._require_server()
        sent, refused = 0, 0
        for path in files:
            try:
                session.media_import(project_path, path)
                sent += 1
            except McpError:
                refused += 1
        self.say(f"{sent} still(s) into the bin of {os.path.basename(project_path)}"
                 + (f"; {refused} refused" if refused else ""))
        return (f"{sent} still(s) now sit in the project's bin — the gather's first shelf. "
                + (f"{refused} were refused." if refused else "The next AUTO EDIT run can spend them."))

    # -- DIRECTOR ------------------------------------------------------------

    def plan_validate(self, plan_text):
        try:
            plan = json.loads(plan_text or "{}")
        except ValueError as error:
            return f"That is not JSON yet:\n\n```\n{error}\n```"
        try:
            session = self._require_server()
            reply = session._call("plan_validate", {"plan": plan})
            verdict = (f"**valid:** {reply.get('valid')}  \n"
                       f"**creative ready:** {reply.get('creativeReady')}  \n"
                       f"**craft score:** {reply.get('craftScore')}")
            blockers = reply.get("creativeBlockers") or []
            if blockers:
                verdict += "\n\n**Blockers:**\n" + "\n".join(f"- {b}" for b in blockers[:12])
            notes = reply.get("creativeNotes") or []
            if notes:
                verdict += "\n\n**Notes:**\n" + "\n".join(f"- {n}" for n in notes[:12])
            return verdict
        except (McpError, RuntimeError) as error:
            return f"The validator refused:\n\n```\n{error}\n```"

    def brief_get(self, project_path):
        if not project_path:
            return "Pick a project first."
        try:
            session = self._require_server()
            reply = session.creative_brief(project_path)
            return f"```json\n{json.dumps(reply.get('brief', reply), indent=2, ensure_ascii=False)[:16000]}\n```"
        except (McpError, RuntimeError) as error:
            return f"```\n{error}\n```"

    def brief_set(self, project_path, brief_text):
        if not project_path:
            return "Pick a project first."
        try:
            brief = json.loads(brief_text or "{}")
        except ValueError as error:
            return f"That is not JSON yet:\n\n```\n{error}\n```"
        try:
            session = self._require_server()
            session.creative_brief(project_path, brief=brief)
            return "The brief is written. The next run spends it."
        except (McpError, RuntimeError) as error:
            return f"````\n{error}\n````"

    def treatments_from_script(self, script):
        """Sentences to treatment rows: the author's seat, drafted.

        A number named is a stat; a question asked is a question; a chapter
        word is a chapter; the rest are b-roll with the sentence as the
        stock query. A draft, never a verdict — the rows are yours to edit.
        """
        rows = []
        for beat in _beats(script or ""):
            lower = beat.lower()
            kind, words = "broll", None
            if any(c.isdigit() for c in beat):
                kind = "stat"
                words = _first_number_words(beat)
            elif beat.strip().endswith("?"):
                kind = "question"
            elif any(w in lower for w in ("chapter", "part one", "part two", "step one", "step two", "finally", "first", "second")):
                kind = "chapter"
            rows.append({"kind": kind, "words": words, "query": beat[:90], "note": f"beat {len(rows) + 1}"})
        return (f"```json\n{json.dumps(rows, indent=2, ensure_ascii=False)}\n```\n"
                f"A draft — paste rows you like into the treatments table, spans in seconds. "
                f"Card vocabulary: {', '.join(TREATMENT_KINDS)}.")

    # -- DELIVER -----------------------------------------------------------------

    def _deliveries_markdown(self) -> str:
        """The deliveries tree as the table both tabs show."""
        rows = deliver_mod.list_deliveries(self.lay)
        if not rows:
            return ("No deliveries yet. An AUTO EDIT run packages its project "
                    "automatically; the DELIVER tab packages any project by hand.")
        head = "| archive | size | when |\n|---|---|---|\n"
        body = "\n".join(f"| `{r['name']}` | {r['mb']} MB | {r['when']} |" for r in rows)
        return head + body + "\n\nThe zips live in `/kaggle/working/deliveries` — the notebook's Output tab serves them too."

    def deliver_package(self, project_path, archive_name):
        """One project into one zip, on demand."""
        if not project_path:
            return "Pick the project to package.", None, self._deliveries_markdown()
        try:
            packed = deliver_mod.package(project_path, name=(archive_name or None) or None,
                                         lay=self.lay)
            self.say(f"packaged: {packed.archive} ({packed.bytes / 1e6:.0f} MB)")
            return packed.as_markdown(), packed.archive, self._deliveries_markdown()
        except (OSError, FileNotFoundError) as error:
            return f"The packaging refused:\n\n```\n{error}\n```", None, self._deliveries_markdown()

    def deliver_download(self, choice):
        """A delivery from the table, as a file the browser takes."""
        if not choice:
            return None
        path = choice if os.path.isabs(choice) else os.path.join(
            deliver_mod.deliveries_dir(self.lay), choice)
        return path if os.path.exists(path) else None

    def deliver_sweep(self, keep):
        dropped = deliver_mod.sweep(keep=int(keep), lay=self.lay)
        self.say(f"deliveries swept: {dropped} archive(s) dropped, newest {int(keep)} kept")
        return (f"{dropped} archive(s) dropped; the newest {int(keep)} stay.",
                self._deliveries_markdown())

    # -- EXPORT ---------------------------------------------------------------

    def run_export(self, project_path, output_name, codec, crf, preset):
        if not project_path:
            return "Pick the project to ship.", None, ""
        session = self._require_server()
        out = os.path.join(self.lay.edits, output_name or "master.mp4")
        if not out.endswith(".mp4"):
            out += ".mp4"
        try:
            self.say(f"export: {os.path.basename(out)} — {codec}, CRF {int(crf)}, preset {preset}")
            status = session.export(project_path, out, codec=codec, crf=int(crf), preset=preset)
            state = _state_of(status)
            self.say(f"export answered: {state}")
            if state == "done":
                nvenc_line = ("NVENC led the walk — the T4's own row answered."
                              if gpu_mod.nvenc_available()
                              else "NVENC was not reachable; libx264 answered.")
                return (f"**Shipped.** `{out}`\n\n{nvenc_line}",
                        out, json.dumps(status, indent=2, default=str)[:8000])
            return (f"The export ended **{state}**:\n\n```json\n{json.dumps(status, indent=2, default=str)[:4000]}\n```",
                    None, "")
        except (McpError, RuntimeError) as error:
            self.say(f"export stopped: {error}")
            return f"```\n{error}\n```", None, ""

    # -- MODELS ----------------------------------------------------------------

    def models_render(self):
        try:
            session = self._require_server()
            models = session.models_list()
        except (McpError, RuntimeError) as error:
            return f"```\n{error}\n```"
        rows = []
        for kind in ("tts", "transcriber", "sound", "visual", "vlm"):
            for item in models.get(kind, []):
                if isinstance(item, dict):
                    rows.append([kind, item.get("label") or item.get("id", "?"),
                                 _fmt_bytes(item.get("bytes")), _fmt_bytes(item.get("missingBytes")),
                                 "on disk" if not item.get("missingBytes") else "missing"])
        if not rows:
            return "The shelf answered empty — is the server the one you think it is?"
        head = "| shelf | model | size | missing | state |\n|---|---|---|---|---|\n"
        return head + "\n".join(f"| {r[0]} | {r[1]} | {r[2]} | {r[3]} | {r[4]} |" for r in rows)

    def models_download(self, kind):
        try:
            session = self._require_server()
            if kind in ("tts", "sound"):
                models = session.models_list()
                targets = [row.get("id") for row in models.get(kind, [])
                           if isinstance(row, dict) and row.get("missingBytes")]
                if not targets:
                    return f"{kind}: the whole shelf is already on disk."
                self.say(f"models: {len(targets)} {kind} row(s) download — the wait is the wire, not the shelf")
                states = []
                for target in targets:
                    states.append(f"{target}: {session.models_download(kind, target)}")
                return "\n".join(states)
            if kind == "core":
                self.say("models: the core set — whisper base, the picture shelf, the sound readers")
                states = [f"whisper/base: {session.models_download('whisper', 'base')}",
                          f"picture: {session.models_download('picture', 'picture-models')}"]
                models = session.models_list()
                for shelf in ("sound", "tts"):
                    for row in models.get(shelf, []):
                        if isinstance(row, dict) and row.get("missingBytes"):
                            states.append(f"{row.get('id')}: {session.models_download(shelf, row['id'])}")
                return "\n".join(states)
            model_id = {"whisper-base": "base", "whisper-small": "small", "vlm": "mini",
                        "all": "all", "picture": "picture-models"}.get(kind, "all")
            kind_name = "whisper" if kind.startswith("whisper-") else kind
            self.say(f"models: {kind_name}/{model_id} download starts")
            state = session.models_download(kind_name, model_id)
            self.say(f"models: {kind_name}/{model_id} answered {state}")
            return f"{kind_name}/{model_id}: **{state}** — the shelf is read again below."
        except (McpError, RuntimeError) as error:
            return f"```\n{error}\n```"

    def openvid(self, action):
        try:
            session = self._require_server()
            if action == "prepare":
                reply = session._call("openvid_prepare", {})
                self.say("openvid: the research index is downloading (435 MB) — non-monetized runs only")
            else:
                reply = session.openvid_status()
            return f"```json\n{json.dumps(reply, indent=2, default=str)[:6000]}\n```"
        except (McpError, RuntimeError) as error:
            return f"```\n{error}\n```"

    # -- SYSTEM ------------------------------------------------------------------

    def system_report(self):
        session = self.session
        info = session.server_info or {}
        keys = self._api_keys()
        tools = 0
        try:
            tools = len(session.tool_names()) if session.alive else 0
        except Exception:
            pass
        engine = os.environ.get("CONCAT_CHROMIUM_BIN", "")
        motion = (f"motion engine: chromium-shell ({engine}) — NVENC on the T4s, "
                  "deterministic Chromium raster" if engine
                  else "motion engine: not staged - native engine only (the chromium engine did not stage)")
        return (f"```\nconcat {info.get('concat', 'not started')}\n"
                f"mode {info.get('mcp', {}).get('mode', '-')} | writes under {info.get('mcp', {}).get('writesUnder', self.lay.edits)}\n"
                f"tools served: {tools}\n\n"
                + gpu_mod.report() + "\n\n" + disk_report() + "\n\n"
                + motion + "\n\n"
                + f"PEXELS_API_KEY: {'present' if keys['PEXELS_API_KEY'] else 'absent — licensed shelves refuse without one'}\n"
                + f"PIXABAY_API_KEY: {'present' if keys['PIXABAY_API_KEY'] else 'absent'}\n\n"
                + f"GPU critic: {vlm.status()}\n```")

    def restart_server(self, with_gpu_critic):
        try:
            extra = {}
            if with_gpu_critic:
                started = vlm.start()
                if started.get("ok"):
                    extra = started["env"]
                    self.say(f"the critic now runs on GPU {started['card']} — same weights, forty layers deeper")
                else:
                    self.say(f"the GPU critic would not start: {started.get('why')}")
            info = self.session.restart(extra_env=extra)
            self.say(f"server restarted — concat {info.get('concat', '?')}")
            return self.system_report()
        except (McpError, RuntimeError, OSError) as error:
            return f"```\n{error}\n```"

    # -- the app --------------------------------------------------------------------

    def build(self):
        import gradio as gr

        css_kwargs = {} if _gradio6() else {"css": CSS}
        with gr.Blocks(title="FUNCUT Studio", **css_kwargs) as demo:
            gr.HTML(header_html("The free, open-source CapCut replacement — faceless video, forged on two T4s, no upload, no watermark."))
            with gr.Tabs():
                # ---------------- AUTO EDIT ----------------
                with gr.Tab("AUTO EDIT"):
                    gr.HTML(kicker_html("the 22-stage register — one script, one call, one master"))
                    with gr.Row():
                        name = gr.Textbox(label="Project name", value="My Reel")
                        orientation = gr.Radio(["vertical", "horizontal", "square"], value="vertical",
                                               label="Frame")
                        aspects = gr.CheckboxGroup(["9:16", "1:1"], label="Platform pack (companion exports)")
                    script = gr.Textbox(label="The script — the run voices it, then cuts it", lines=7,
                                        placeholder="Paste the narration. Every sentence is a beat.")
                    with gr.Row():
                        voice = gr.Slider(0, 52, value=8, step=1, label="Voice (Kokoro 0-52)")
                        delivery = gr.Dropdown(["auto"] + list(DELIVERIES), value="auto",
                                               label="Delivery (auto = the arc the engine reads)")
                        speed = gr.Slider(0.5, 2.0, value=1.0, step=0.05, label="Speed")
                    with gr.Row():
                        stock_provider = gr.Radio(["pexels", "pixabay", "none"], value="pexels",
                                                  label="Live stock shelf")
                        monetized = gr.Checkbox(value=True, label="Monetized run (licence-safe shelves only)")
                        forge_stills = gr.Checkbox(value=True,
                                                   label="Forge the script's stills first (GPU; a CPU machine skips)")
                    with gr.Accordion("The brief — the fields the director reads", open=False):
                        with gr.Row():
                            audience = gr.Textbox(label="Audience", placeholder="who this is for")
                            platform = gr.Textbox(label="Platform", placeholder="shorts / long-form")
                            goal = gr.Textbox(label="Goal", placeholder="what the viewer does after")
                        with gr.Row():
                            thesis = gr.Textbox(label="Thesis", placeholder="the one sentence the video proves")
                            curiosity_gap = gr.Textbox(label="Curiosity gap", placeholder="the question that keeps them")
                            payoff = gr.Textbox(label="Payoff", placeholder="the answer that lands")
                        with gr.Row():
                            emotional_arc = gr.Textbox(label="Emotional arc", placeholder="tense -> awed -> resolved")
                            tone = gr.Textbox(label="Tone", placeholder="confident, concrete")
                            reference_style = gr.Textbox(label="Reference style", placeholder="in the style of ...")
                        with gr.Row():
                            constraints = gr.Textbox(label="Constraints")
                            avoid = gr.Textbox(label="Avoid")
                    with gr.Accordion("Treatments — the author's seat on the timeline", open=False):
                        gr.Markdown(f"Rows outrank the measured reading on their span "
                                    f"(`start`/`end` seconds). Card vocabulary: {', '.join(TREATMENT_KINDS)}. "
                                    f"A malformed row drops itself, never the run.")
                        treatments = gr.Dataframe(
                            headers=["start", "end", "kind", "words", "query", "note"],
                            datatype=["number", "number", "text", "text", "text", "text"],
                            label="director rows")
                    start_btn = gr.Button("Start the edit", variant="primary")
                    stop_btn = gr.Button("Stop the run")
                    outcome = gr.Markdown("The agent's words appear here while it works.")
                    master_video = gr.Video(label="The master")
                    project_zip = gr.File(label="The project file — unzip, open in FUNCUT, tweak it",
                                          file_count="single")
                    with gr.Accordion("The receipts — report and receipt JSON", open=False):
                        receipts = gr.Code(language="json", label="auto-edit report / receipt")

                # ---------------- IMAGE FORGE ----------------
                with gr.Tab("IMAGE FORGE"):
                    gr.HTML(kicker_html("Z-Image-Turbo, Apache-2.0 — both T4s on every image"))
                    gr.Markdown("Six billion parameters, distilled to eight steps, split across both cards: "
                                "the transformer on one, the text encoder and decoder on the other. "
                                "Vertical is native — 1080x1920 in one pass, no crop. Still b-roll for "
                                "faceless video, thumbnails, plates — then into the bin, where the gather's first shelf waits.")
                    forge_status = gr.Markdown(self.forge.status())
                    with gr.Row():
                        forge_model = gr.Radio(["zimage", "sdxl"], value="zimage",
                                               label="Model (zimage: both cards, one image / sdxl: one card each, twice the batch)")
                        forge_style = gr.Dropdown(list(STYLE_PRESETS), value="cinematic b-roll", label="Style")
                    forge_prompt = gr.Textbox(label="The subject", lines=2,
                                              placeholder="a neon data centre corridor, cold blue light, cables like a loom")
                    with gr.Row():
                        forge_aspect = gr.Radio(list(ASPECTS), value="9:16 (Shorts / Reels)", label="Aspect")
                        forge_count = gr.Slider(1, 8, value=2, step=1, label="How many")
                        forge_steps = gr.Slider(4, 40, value=8, step=1, label="Steps")
                    with gr.Row():
                        forge_seed = gr.Number(label="Seed (optional)", precision=0)
                        forge_upscale = gr.Checkbox(value=False, label="Polish 4x (Real-ESRGAN, on the card with the room)")
                        forge_btn = gr.Button("Forge", variant="primary")
                    forge_note = gr.Markdown()
                    forge_gallery = gr.Gallery(label="Forged stills", columns=4, height=420)
                    forge_btn.click(self.forge_generate,
                                    inputs=[forge_model, forge_prompt, forge_style, forge_aspect,
                                            forge_count, forge_steps, forge_seed, forge_upscale],
                                    outputs=[forge_note, forge_gallery])
                    with gr.Accordion("Storyboard the script — one still per beat, drafted by the narration", open=False):
                        board_script = gr.Textbox(label="The script", lines=6)
                        with gr.Row():
                            board_style = gr.Dropdown(list(STYLE_PRESETS), value="cinematic b-roll", label="Style")
                            board_aspect = gr.Radio(list(ASPECTS), value="9:16 (Shorts / Reels)", label="Aspect")
                            board_upscale = gr.Checkbox(value=False, label="Polish 4x")
                            board_btn = gr.Button("Storyboard", variant="primary")
                        board_note = gr.Markdown()
                        board_gallery = gr.Gallery(label="Beats", columns=4, height=420)
                        board_btn.click(self.forge_storyboard,
                                        inputs=[board_script, board_style, board_aspect, board_upscale],
                                        outputs=[board_note, board_gallery])
                    with gr.Row():
                        bin_project = gr.Dropdown(choices=self._projects(), label="Send the last batch to this project's bin")
                        bin_btn = gr.Button("Send to the bin")
                    bin_note = gr.Markdown()
                    bin_btn.click(self.forge_send_to_bin, inputs=[bin_project], outputs=[bin_note])

                # ---------------- DELIVER ----------------
                with gr.Tab("DELIVER"):
                    gr.HTML(kicker_html("the edit as a project, not only a movie — the Premiere-shaped hand-off"))
                    gr.Markdown("Every run's folder is the editable deliverable: `concat.json` is the "
                                "timeline the way a `.prproj` is, the bins carry the media the cut "
                                "spends, and the master rides inside its `export/`. Unzip on the PC, "
                                "FUNCUT → File → Open — every clip, caption, treatment and key is "
                                "where the run left it. An AUTO EDIT run packages itself; this tab "
                                "packages any project by hand, and the table lists everything the "
                                "session has delivered.")
                    deliveries_table_auto = gr.Markdown(self._deliveries_markdown(),
                                                        visible=True)
                    with gr.Row():
                        deliver_project = gr.Dropdown(choices=self._projects(), label="Project to package")
                        deliver_name = gr.Textbox(label="Archive name (optional)",
                                                  placeholder="My Reel — blank stamps it")
                        deliver_btn = gr.Button("Package the project", variant="primary")
                    deliver_note = gr.Markdown()
                    deliver_file = gr.File(label="The project file", file_count="single")
                    deliver_btn.click(self.deliver_package,
                                      inputs=[deliver_project, deliver_name],
                                      outputs=[deliver_note, deliver_file, deliveries_table_auto])
                    with gr.Accordion("Take one from the table", open=False):
                        take_choice = gr.Dropdown(
                            choices=[row["name"] for row in deliver_mod.list_deliveries(self.lay)],
                            label="Archive")
                        take_btn = gr.Button("Serve it")
                        take_file = gr.File(label="The archive", file_count="single")
                        take_btn.click(self.deliver_download, inputs=[take_choice], outputs=[take_file])
                    with gr.Accordion("Sweep — keep the newest, drop the rest", open=False):
                        with gr.Row():
                            sweep_keep = gr.Slider(1, 40, value=12, step=1, label="Keep the newest")
                            sweep_btn = gr.Button("Sweep")
                        sweep_note = gr.Markdown()
                        sweep_btn.click(self.deliver_sweep, inputs=[sweep_keep],
                                        outputs=[sweep_note, deliveries_table_auto])

                    # The AUTO EDIT run's own wiring, made once every
                    # component it touches exists — the run packages the
                    # project, so its outputs reach into this tab's table.
                    start_btn.click(self.run_auto_edit,
                                    inputs=[name, orientation, aspects, voice, delivery, speed,
                                            stock_provider, monetized, script, audience, platform,
                                            goal, thesis, curiosity_gap, payoff, emotional_arc,
                                            tone, reference_style, constraints, avoid, treatments,
                                            forge_stills],
                                    outputs=[outcome, master_video, receipts, project_zip,
                                             deliveries_table_auto])
                    stop_btn.click(self.stop_auto_edit, inputs=[], outputs=[outcome])

                # ---------------- DIRECTOR ----------------
                with gr.Tab("DIRECTOR"):
                    gr.HTML(kicker_html("the author's seat — brief, plan, treatments, the watcher"))
                    gr.Markdown("The 30-phase director skill reads a **plan.json** and walks its own twenty "
                                "phases (`scripts/auto_director.py`). Paste a plan to validate it against the "
                                "engine's own schema, or set a project's creative brief and let `auto_edit` "
                                "author the plan itself.")
                    with gr.Accordion("Plan.json — validate against the engine's own schema", open=False):
                        plan_text = gr.Textbox(label="plan.json", lines=10, placeholder='{ "aspect": "9:16", "mode": "reel", ... }')
                        plan_btn = gr.Button("Validate the plan")
                        plan_verdict = gr.Markdown()
                        plan_btn.click(self.plan_validate, inputs=[plan_text], outputs=[plan_verdict])
                    with gr.Accordion("The creative brief on a project", open=False):
                        brief_project = gr.Dropdown(choices=self._projects(), label="Project")
                        with gr.Row():
                            brief_get_btn = gr.Button("Read it")
                            brief_set_btn = gr.Button("Write it back")
                        brief_text = gr.Textbox(label="brief (JSON patch)", lines=8)
                        brief_note = gr.Markdown()
                        brief_get_btn.click(self.brief_get, inputs=[brief_project], outputs=[brief_text])
                        brief_set_btn.click(self.brief_set, inputs=[brief_project, brief_text], outputs=[brief_note])
                    with gr.Accordion("Treatments from a script — the author's seat, drafted", open=False):
                        treat_script = gr.Textbox(label="The script", lines=6)
                        treat_btn = gr.Button("Draft the rows")
                        treat_out = gr.Markdown()
                        treat_btn.click(self.treatments_from_script, inputs=[treat_script], outputs=[treat_out])

                # ---------------- EXPORT ----------------
                with gr.Tab("EXPORT"):
                    gr.HTML(kicker_html("the house dial — CRF 18, preset slow, NVENC where the driver answers"))
                    gr.Markdown("On a T4 the encoder walk leads with NVENC; CRF rides it as constant quality. "
                                "The master is never touched — a re-export renders a new file beside it.")
                    with gr.Row():
                        export_project = gr.Dropdown(choices=self._projects(), label="Project")
                        export_name = gr.Textbox(label="Output name", value="master.mp4")
                    with gr.Row():
                        export_codec = gr.Radio(list(CODECS), value="h264", label="Codec")
                        export_crf = gr.Slider(0, 51, value=18, step=1, label="CRF (18 is the house)")
                        export_preset = gr.Dropdown(list(PRESETS), value="slow", label="Preset")
                    export_btn = gr.Button("Ship the master", variant="primary")
                    export_note = gr.Markdown()
                    export_video = gr.Video(label="The render")
                    export_status = gr.Code(language="json", label="The job's last word")
                    export_btn.click(self.run_export,
                                     inputs=[export_project, export_name, export_codec, export_crf, export_preset],
                                     outputs=[export_note, export_video, export_status])

                # ---------------- MODELS ----------------
                with gr.Tab("MODELS"):
                    gr.HTML(kicker_html("the shelves — stocked before the run asks"))
                    models_btn = gr.Button("Read the shelves")
                    models_table = gr.Markdown()
                    models_btn.click(self.models_render, inputs=[], outputs=[models_table])
                    with gr.Row():
                        dl_core = gr.Button("Core set (the AUTO EDIT spend)")
                        dl_whisper = gr.Button("Whisper small")
                        dl_tts = gr.Button("TTS voices")
                        dl_sound = gr.Button("Sound + BGM")
                        dl_picture = gr.Button("Picture models")
                        dl_vlm = gr.Button("VLM (the critic)")
                        dl_all = gr.Button("Everything (~5 GB)")
                    dl_note = gr.Markdown()
                    for button, kind in ((dl_core, "core"), (dl_whisper, "whisper-small"), (dl_tts, "tts"),
                                         (dl_sound, "sound"), (dl_picture, "picture"), (dl_vlm, "vlm"),
                                         (dl_all, "all")):
                        button.click(lambda k=kind: self.models_download(k), inputs=[], outputs=[dl_note])
                    with gr.Accordion("OpenVid — the 937,957-clip research index (non-monetized runs only)", open=False):
                        with gr.Row():
                            ov_status_btn = gr.Button("Status")
                            ov_prepare_btn = gr.Button("Prepare (435 MB)")
                        ov_note = gr.Markdown()
                        ov_status_btn.click(lambda: self.openvid("status"), inputs=[], outputs=[ov_note])
                        ov_prepare_btn.click(lambda: self.openvid("prepare"), inputs=[], outputs=[ov_note])
                    with gr.Accordion("The critic on a T4 — same weights, forty layers deeper", open=False):
                        critic_note = gr.Markdown(vlm.status())
                        with gr.Row():
                            critic_btn = gr.Button("Move the critic to the GPU")
                            critic_restart = gr.Checkbox(value=True, label="restart the server with it")
                        critic_btn.click(lambda checked: self.restart_server(checked),
                                         inputs=[critic_restart], outputs=[critic_note])

                # ---------------- SYSTEM ----------------
                with gr.Tab("SYSTEM"):
                    gr.HTML(kicker_html("the machine, named honestly"))
                    sys_btn = gr.Button("Read the machine")
                    sys_report = gr.Markdown(self.system_report())
                    sys_btn.click(self.system_report, inputs=[], outputs=[sys_report])
                    restart_btn = gr.Button("Restart the server (no GPU critic)")
                    restart_btn.click(lambda: self.restart_server(False), inputs=[], outputs=[sys_report])
                    gr.Markdown("Docs: [FUNCUT](https://github.com/coreselfmastery/FUNCUT) - "
                                "[SANDBOX.md](https://github.com/coreselfmastery/FUNCUT/blob/main/docs/SANDBOX.md) - "
                                "[MCP.md](https://github.com/coreselfmastery/FUNCUT/blob/main/docs/MCP.md) - "
                                "AGPL-3.0. The session keeps `/kaggle/working`; everything else is thrown away.")

            log_box = gr.Textbox(label="The server's own words", lines=8, max_lines=14, elem_classes=["fc-log"])
            timer = gr.Timer(1.0)
            timer.tick(self.log_tail, outputs=[log_box])
        return demo

    def launch(self, share: bool = True, port: int = 7860, auth: bool = True,
               quiet: bool = False):
        """The Studio on a public link — credentials printed, not guessed."""
        demo = self.build()
        launch_kwargs = {"css": CSS} if _gradio6() else {}
        password = secrets.token_urlsafe(6)
        credentials = ("funcut", password) if auth else None
        if not self.session.alive:
            try:
                info = self.session.start()
                self.say(f"concat {info.get('concat', '?')} is serving "
                         f"{len(self.session.tool_names())} tools, headless")
            except (McpError, OSError) as error:
                self.say(f"the server would not start: {error}")
        launch_args = dict(server_name="127.0.0.1", server_port=port,
                           auth=credentials, show_error=True, quiet=quiet,
                           allowed_paths=[self.lay.working], **launch_kwargs)
        try:
            demo.queue(default_concurrency_limit=4).launch(share=share, **launch_args)
        except Exception as error:
            # A tunnel that will not open is not a dead Studio: the local
            # server is usually already up, and an automated run-all must
            # not die on a link nobody clicked. Fall back to the local
            # face and say so.
            if not share:
                raise
            print(f"the public link refused ({error}); serving on the kernel's own proxy instead")
            self.say(f"the public link refused: {error}")
            demo.queue(default_concurrency_limit=4).launch(share=False, **launch_args)
        if auth:
            print(f"\n  Studio credentials: funcut / {password}\n  (the link is public; the door is not)\n")
        return demo


def _gradio6() -> bool:
    """Gradio 6 moved css from the Blocks constructor to launch()."""
    import gradio as gr

    return int(gr.__version__.split(".")[0]) >= 6


# -- helpers ---------------------------------------------------------------


def _treatment_rows(treatments: Any) -> list[dict[str, Any]]:
    """Gradio's dataframe to the brief's own rows; malformed rows drop."""
    rows: list[dict[str, Any]] = []
    if treatments is None:
        return rows
    values = treatments if isinstance(treatments, list) else getattr(treatments, "values", [])
    for row in values:
        try:
            cells = list(row)
        except TypeError:
            continue
        if len(cells) < 6 or cells[0] is None or cells[1] is None or not cells[2]:
            continue
        rows.append({
            "start": float(cells[0]), "end": float(cells[1]), "kind": str(cells[2]),
            "words": cells[3] or None, "query": cells[4] or None, "note": cells[5] or None,
        })
    return rows


def _outcome_markdown(result: dict[str, Any], project_path: str) -> str:
    outcome = result.get("outcome", "unknown")
    icon = {"completed": "The edit shipped", "completed-with-warnings": "The edit shipped, with warnings named"}.get(outcome, f"The run ended {outcome}")
    lines = [f"**{icon}.**", f"- project: `{result.get('project', project_path)}`"]
    if result.get("report"):
        lines.append(f"- report: `{result['report']}`")
    if result.get("receipt"):
        lines.append(f"- receipt: `{result['receipt']}`")
    if result.get("writeErrors"):
        lines.append(f"- write errors: {len(result['writeErrors'])}")
    state = result.get("state") or {}
    if isinstance(state, dict):
        elapsed = [v.get("elapsedMs", 0) for v in state.values()
                   if isinstance(v, dict) and isinstance(v.get("elapsedMs"), (int, float))]
        if elapsed:
            lines.append(f"- the register walked {len(elapsed)} steps in {sum(elapsed) / 1000:.0f} s")
    return "\n".join(lines)


def _state_of(status: dict[str, Any]) -> str:
    return str(status.get("state", "unknown"))


def _fmt_bytes(value: Any) -> str:
    try:
        size = float(value)
    except (TypeError, ValueError):
        return "-"
    for unit in ("B", "KB", "MB", "GB"):
        if size < 1024:
            return f"{size:.0f} {unit}"
        size /= 1024
    return f"{size:.1f} TB"


def _first_number_words(text: str) -> str | None:
    import re

    match = re.search(r"\d[\d.,]*", text)
    return match.group(0).rstrip(".,") if match else None
