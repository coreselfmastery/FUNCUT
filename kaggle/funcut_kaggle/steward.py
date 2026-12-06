#!/usr/bin/env python3
"""The model steward: one machine, one budget, spent by whoever is walking it.

Kaggle gives the notebook two T4s and its RAM, and every GPU-side holder in
this package is a guest of that budget. The steward's one rule is the one
the machine itself would vote for: **a register walk owns the machine while
it walks.** Before `auto_edit` spends its 22 stages, the image forge's
pipelines drop and the GPU critic stops — the VRAM and the RAM they held
become the run's, so the exporter's NVENC walk and the chromium motion
engine's own encode find both cards free and the whisper/ggml lanes find
the RAM. When the run answers, nothing reloads in a hurry: the forge
reloads on its next batch (the lazy design it already had) and the critic
restarts from the System tab when it is wanted again.

The PC story stays what it always was: no CUDA, nothing loaded, and the
steward's answer is an honest "nothing was holding the cards".
"""

from __future__ import annotations

from typing import Any


def before_run(forge: Any = None, stop_critic: bool = True) -> str:
    """Free the GPU-side guests before a register walk; what was freed, named.

    `forge` is any object with an `unload()` (the Studio's ImageForge);
    `stop_critic` also takes down a running GPU critic — a detached
    llama-server on the loopback port, killed by pid because the process
    that started it may be long gone. Returns the one line the log wants.
    """
    freed: list[str] = []
    if forge is not None and hasattr(forge, "unload"):
        names = forge.unload()
        if names:
            freed.append(f"the forge ({names})")
    if stop_critic:
        from . import vlm

        stopped = vlm.stop_running()
        if stopped:
            freed.append(f"the GPU critic ({stopped})")
    return "; ".join(freed) if freed else "nothing was holding the cards"


def after_run() -> str:
    """The walk is over; the lazy holders decide their own next load.

    Deliberately eager about nothing: reloading the forge "in case" would
    spend VRAM the next register walk has to ask for back again.
    """
    return "the cards are the next caller's"
