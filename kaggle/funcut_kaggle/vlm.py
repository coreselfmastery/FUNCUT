#!/usr/bin/env python3
"""The critic on a T4: the same reader, forty layers deeper.

FUNCUT's local VLM is SmolVLM2-500M served by a pinned llama-server the app
downloads itself — CPU-only by design (`-ngl 0`, the small machine's dial).
A Kaggle T4 has room the small machine does not, so the GPU critic runs the
same weights, the same binary, the same loopback port — with `-ngl 99`.

The server is pointed at it with `FUNCUT_VLM_ENDPOINT`, the one env the
endpoint allow-list admits on loopback; the MCP server restarts with it and
the craft critique climbs from the flags engine (±1 pt) to the strong one
(0.78 confidence) without a single new weight.
"""

from __future__ import annotations

import glob
import os
import signal
import subprocess
import time
from typing import Any

from . import gpu as gpu_mod
from .paths import layout

PORT = 8099  # the port funcut's own server would take; we take it first


def vlm_dir() -> str:
    """The app data's vml folder, wherever XDG_DATA_HOME points it."""
    return os.path.join(layout().xdg_data, "app.concat.editor", "vlm")


def find_server() -> str | None:
    """The pinned llama-server binary the app downloaded, or None."""
    for pattern in (os.path.join(vlm_dir(), "server", "llama-server"),
                    os.path.join(vlm_dir(), "server", "llama-server*")):
        found = glob.glob(pattern)
        if found:
            return found[0]
    return None


def find_weights() -> tuple[str | None, str | None]:
    """The GGUF and its mmproj, when the profile is on disk."""
    root = vlm_dir()
    gguf = None
    mmproj = None
    for path in glob.glob(os.path.join(root, "**", "*.gguf"), recursive=True):
        name = os.path.basename(path).lower()
        if "mmproj" in name:
            mmproj = mmproj or path
        else:
            gguf = gguf or path
    return gguf, mmproj


def available() -> bool:
    gguf, mmproj = find_weights()
    return bool(find_server() and gguf and gpu_mod.cuda_ok())


def status() -> str:
    if not gpu_mod.cuda_ok():
        return ("No CUDA device — the critic stays on the CPU engine it ships with "
                "(local-vlm-flags, ±1 pt per axis).")
    server = find_server()
    gguf, mmproj = find_weights()
    if not (server and gguf):
        return ("The VLM is not on disk yet — Models tab, 'vlm / mini' download; "
                "then the GPU critic can run it with -ngl 99.")
    return ("The GPU critic can run: llama-server + SmolVLM2 Q8 on a T4, "
            "same weights, same port, forty layers deeper than the shipped dial.")


def start(port: int = PORT, card: int | None = None, timeout: int = 120) -> dict[str, Any]:
    """Launch llama-server with every layer on the card; the honest answer back.

    The weights are the app's own download (models_download kind=vlm), the
    endpoint is loopback (the allow-list's own admission), and the env the
    MCP server reads is returned for its restart.
    """
    if not available():
        return {"ok": False, "why": status()}
    server = find_server()
    gguf, mmproj = find_weights()
    card = card if card is not None else gpu_mod.plan().critic_card
    env = {k: v for k, v in os.environ.items()
           if k in ("PATH", "LANG", "LD_LIBRARY_PATH", "HOME")}
    env["CUDA_VISIBLE_DEVICES"] = str(card)
    cmd = [server, "-m", gguf, "--port", str(port), "--host", "127.0.0.1",
           "-ngl", "99", "-c", "6144"]
    if mmproj:
        cmd.extend(["--mmproj", mmproj])
    log = open(os.path.join(vlm_dir(), "llama-server-gpu.log"), "w", encoding="utf-8")
    child = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT,
                             env=env, start_new_session=True)
    deadline = time.time() + timeout
    healthy = False
    while time.time() < deadline:
        if child.poll() is not None:
            return {"ok": False, "why": f"llama-server exited ({child.returncode}); see llama-server-gpu.log"}
        try:
            import urllib.request

            probe = urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=2)
            if probe.status == 200:
                healthy = True
                break
        except Exception:
            time.sleep(2.0)
    if not healthy:
        stop(child)
        return {"ok": False, "why": "llama-server did not answer /health in time"}
    return {
        "ok": True, "pid": child.pid, "port": port, "card": card,
        "endpoint": f"http://127.0.0.1:{port}",
        "env": {"FUNCUT_VLM_ENDPOINT": f"http://127.0.0.1:{port}"},
    }


def stop(child: subprocess.Popen | dict[str, Any] | None) -> None:
    """One critic down, gently; a session's end should not leak a card."""
    pid = None
    if isinstance(child, dict):
        pid = child.get("pid")
    elif child is not None:
        pid = child.pid
    if pid:
        try:
            os.kill(pid, signal.SIGTERM)
        except OSError:
            pass


def _running_on(port: int = PORT) -> bool:
    try:
        import urllib.request

        probe = urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=2)
        return probe.status == 200
    except Exception:
        return False
