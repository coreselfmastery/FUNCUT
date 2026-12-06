#!/usr/bin/env python3
"""The one-shot demo: a script in, both cuts out, every file delivered.

The Studio is the front door; this is the tradesman's entrance. One script
is spoken once with the voice the caller picked, and the same take is
spent twice: a **9:16 short** (1080x1920, the reel) and a **16:9 cut**
(1920x1080, the long-form frame) — two registers, two gathers, two
masters, because a horizontal edit is a different edit, not a crop.

And the delivery is the project, not only the movie: each run's folder —
timeline, bins, media, export, report, receipt, covers — is packaged into
one zip a FUNCUT desktop install opens with File → Open and tweaks, the
Premiere-shaped hand-off. The masters ride inside; the zips land in
`/kaggle/working/deliverables`, where the notebook's Output tab and the
Studio's DELIVER tab both serve them.
"""

from __future__ import annotations

import os
from typing import Any

from . import deliver
from . import steward
from .driver import FuncutSession
from .paths import layout

DEMO_SCRIPT = (
    "Two graphics cards sit inside this notebook, and until today they were "
    "furniture.\n\n"
    "The transformer of a six-billion-parameter image model takes the first "
    "card. Its text encoder and decoder take the second. Every image this "
    "machine makes now carries both of them. Eight steps is all the "
    "distilled model needs, and a vertical short renders in one pass, no "
    "crop, no pillarbox.\n\n"
    "The editor that cut this video is free, open source, and running on a "
    "machine that costs nothing to rent. Download the project it left "
    "beside the movie, open it on your own machine, and move any clip you "
    "like. It is your edit now."
)

# The two cuts the demo ships: the reel and the long-form frame. Each is
# a whole register run on its own project — its own gather, its own
# captions, its own export.
CUTS = (
    {"key": "short", "orientation": "vertical", "suffix": "Short",
     "platform": "shorts"},
    {"key": "long", "orientation": "horizontal", "suffix": "Long",
     "platform": "long-form"},
)


def run(session: FuncutSession | None = None, script: str = DEMO_SCRIPT,
        name: str = "Forge Demo", voice: int = 8, delivery: str = "auto",
        speed: float = 1.0, formats: tuple[str, ...] = ("short", "long"),
        stock_provider: str = "pexels", monetized: bool = True,
        package_projects: bool = True, forge_stills: bool = True,
        verbose: bool = True, lay: Any = None) -> dict[str, Any]:
    """One script to two masters and two editable projects, in one call.

    `formats` picks the cuts ("short" 9:16, "long" 16:9); the script is
    spoken once and both projects spend the same take. `forge_stills` asks
    the GPU image forge for a still per beat before each cut's register
    walks — the same words name the file, so the gather's own local-bin
    shelf finds them. On a CPU machine the call answers its honest skip.
    """
    lay = lay or (session.lay if session is not None else None) or layout()
    session = session or FuncutSession(lay=lay)
    if not session.alive:
        session.start()
    if verbose:
        info = session.server_info
        print(f"concat {info.get('concat', '?')} — mode {info.get('mcp', {}).get('mode', 'headless')}")
        print(f"the server writes under: {info.get('mcp', {}).get('writesUnder', lay.edits)}")

    results: dict[str, Any] = {"cuts": {}, "deliveries": {}}

    # The steward's rule, the demo's own walk too: a register run owns the
    # machine. A GPU critic another cell left running stops here, and any
    # forge this process holds drops its cards — NVENC and the chromium
    # engine find both T4s free for the whole 22-stage walk.
    freed = steward.before_run()
    if freed != "nothing was holding the cards" and verbose:
        print(f"the steward freed {freed} — the register owns the machine")

    # The first project is created before the voice is spoken, because the
    # speech API writes its wav into an *open* project's own audio folder
    # (project_create opens it); the second cut then imports the same
    # wavs into its own bin — the TTS is paid once, both cuts spend it.
    first_cut = next((c for c in CUTS if c["key"] in formats), None)
    wavs: list[str] = []
    first_path = ""
    if first_cut:
        first_name = f"{name} {first_cut['suffix']}"
        project = session.project_create(first_name,
                                         orientation=first_cut["orientation"])
        first_path = project.get("path") or os.path.join(lay.edits, first_name)
        if verbose:
            print(f"[{first_cut['key']}] project: {first_path} ({first_cut['orientation']})")
            print(f"speaking the script once — voice {voice}, delivery {delivery}")
        wavs = session.speak_sections(first_path, script, voice=voice,
                                      delivery=delivery, speed=speed,
                                      on_each=(lambda line: print(f"  {line}")) if verbose else None)

    for cut in CUTS:
        if cut["key"] not in formats:
            continue
        project_name = f"{name} {cut['suffix']}"
        if cut["key"] == first_cut["key"]:
            project_path = first_path
        else:
            project = session.project_create(project_name,
                                             orientation=cut["orientation"])
            project_path = project.get("path") or os.path.join(lay.edits, project_name)
            if verbose:
                print(f"[{cut['key']}] project: {project_path} ({cut['orientation']})")
        if wavs:
            session.place_takes(project_path, wavs,
                                on_each=(lambda line: print(f"  [{cut['key']}] {line}")) if verbose else None)
        if forge_stills:
            # The forge is the gather's first shelf on a GPU machine: one
            # still per beat, named for its own words, in the bin before
            # the register walks. A CPU machine answers its honest skip.
            forged = session.forge_stills(
                project_path, script, orientation=cut["orientation"],
                on_each=(lambda line: print(f"  [{cut['key']}] {line}")) if verbose else None)
            if verbose:
                print(f"[{cut['key']}] {forged['note']}")
        result = session.auto_edit(
            project_path, script=script, stock_provider=stock_provider,
            monetized=monetized,
            brief={"audience": "creators who rent their GPUs",
                   "tone": "confident, concrete, no hype",
                   "thesis": "the two T4s are not furniture",
                   "platform": cut["platform"]},
            on_stage=(lambda line: print(f"  [{cut['key']}] {line}")) if verbose else None,
        )
        outcome = result.get("outcome", "unknown")
        run_project = result.get("project", project_path)
        master = os.path.join(run_project, "export", "auto-edit.mp4")
        entry: dict[str, Any] = {
            "outcome": outcome,
            "project": run_project,
            "report": result.get("report", ""),
            "receipt": result.get("receipt", ""),
            "master": master if os.path.exists(master) else None,
        }
        if package_projects:
            try:
                packed = deliver.package(run_project, name=f"{project_name}", lay=lay)
                entry["archive"] = packed.archive
                entry["archive_mb"] = round(packed.bytes / 1e6, 1)
                results["deliveries"][cut["key"]] = packed.archive
                if verbose:
                    print(f"[{cut['key']}] packaged: {packed.archive} "
                          f"({packed.bytes / 1e6:.0f} MB)")
            except (OSError, FileNotFoundError) as error:
                if verbose:
                    print(f"[{cut['key']}] packaging refused: {error}")
        if verbose:
            print(f"[{cut['key']}] outcome: {outcome}")
            if entry["master"]:
                print(f"[{cut['key']}] master:  {entry['master']}")
        results["cuts"][cut["key"]] = entry

    results["outcome"] = "/".join(cut["outcome"] for cut in results["cuts"].values()) or "unknown"
    return results


def summary(results: dict[str, Any]) -> str:
    """The demo's answer as one printable block, paths and all."""
    lines = [f"outcome: {results.get('outcome')}"]
    for key, cut in (results.get("cuts") or {}).items():
        lines.append(f"[{key}] project: {cut.get('project')}")
        lines.append(f"[{key}] master:  {cut.get('master')}")
        archive = cut.get("archive")
        if archive:
            lines.append(f"[{key}] project file (open in FUNCUT, tweak it): {archive}")
    return "\n".join(lines)


if __name__ == "__main__":
    print(summary(run()))
