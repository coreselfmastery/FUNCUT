#!/usr/bin/env python3
"""The one-shot demo: a script in, a faceless short out, no clicking.

The Studio is the front door; this is the tradesman's entrance — one call
that walks the same 22-stage register the GUI walks. A script about the
notebook's own GPUs, voiced by the shipped TTS, cut vertical, exported with
the house dial, and answered with the master's path.
"""

from __future__ import annotations

import os
from typing import Any

from .driver import FuncutSession
from .paths import layout

DEMO_SCRIPT = (
    "Two graphics cards sit inside this notebook, and until today they were "
    "furniture. The transformer of a six-billion-parameter image model takes "
    "the first card. Its text encoder and decoder take the second. Every "
    "image this machine makes now carries both of them. Eight steps is all "
    "the distilled model needs, and a vertical short renders in one pass, "
    "no crop, no pillarbox. The editor that cut this video is free, "
    "open source, and running on a machine that costs nothing to rent."
)


def run(session: FuncutSession | None = None, script: str = DEMO_SCRIPT,
        name: str = "Forge Demo", orientation: str = "vertical",
        stock_provider: str = "pexels", monetized: bool = True,
        verbose: bool = True) -> dict[str, Any]:
    """One script to one master, the whole register, in one call."""
    lay = layout()
    session = session or FuncutSession(lay=lay)
    if not session.alive:
        session.start()
    if verbose:
        info = session.server_info
        print(f"concat {info.get('concat', '?')} — mode {info.get('mcp', {}).get('mode', 'headless')}")
        print(f"the server writes under: {info.get('mcp', {}).get('writesUnder', lay.edits)}")

    project = session.project_create(name, orientation=orientation)
    project_path = project.get("path") or os.path.join(lay.edits, name)
    if verbose:
        print(f"project: {project_path}")

    result = session.auto_edit(
        project_path, script=script, stock_provider=stock_provider,
        monetized=monetized,
        brief={"audience": "creators who rent their GPUs",
               "tone": "confident, concrete, no hype",
               "thesis": "the two T4s are not furniture",
               "platform": "shorts"},
    )
    outcome = result.get("outcome", "unknown")
    report_path = result.get("report", "")
    receipt_path = result.get("receipt", "")
    master = os.path.join(result.get("project", project_path), "export", "auto-edit.mp4")
    if verbose:
        print(f"outcome: {outcome}")
        if report_path:
            print(f"report:  {report_path}")
        if receipt_path:
            print(f"receipt: {receipt_path}")
        if os.path.exists(master):
            print(f"master:  {master}")
    return {"outcome": outcome, "master": master if os.path.exists(master) else None,
            "report": report_path, "receipt": receipt_path, "project": result.get("project", project_path)}


if __name__ == "__main__":
    run()
