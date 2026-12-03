#!/usr/bin/env python3
"""The two T4s: named, spent, and never fought over.

A Kaggle GPU notebook is two Tesla T4s and a choice. The image forge splits
Z-Image by component across both cards (the 12 GB transformer on one, the
8 GB text encoder and the VAE on the other — both GPUs work every image);
the SDXL mode does the opposite and runs one whole pipeline per card for
twice the batch; the upscaler rides the card with the room; and the critic
(llama-server, when the GPU critic is on) takes a card of its own. NVENC is
not scheduled at all — the exporter's own walk leads with it on this GPU
wherever the driver is present.

The PC story stays honest: no CUDA, no forge, no critic — the editor runs
the edit it always ran, and this module reports absence instead of failing.
"""

from __future__ import annotations

import shutil
import subprocess
from dataclasses import dataclass


def nvidia_smi() -> dict:
    """The topology as nvidia-smi tells it, or an honest empty answer."""
    smi = shutil.which("nvidia-smi")
    if not smi:
        return {"gpus": [], "raw": "nvidia-smi is not here — a CPU machine keeps its honest no"}
    try:
        out = subprocess.run(
            [smi, "--query-gpu=index,name,memory.total,memory.used,utilization.gpu",
             "--format=csv,noheader,nounits"],
            capture_output=True, text=True, timeout=30)
        gpus = []
        for line in out.stdout.strip().splitlines():
            parts = [p.strip() for p in line.split(",")]
            if len(parts) == 5:
                gpus.append({
                    "index": int(parts[0]), "name": parts[1],
                    "memory_total_mb": int(parts[2]), "memory_used_mb": int(parts[3]),
                    "utilization_pct": int(parts[4]),
                })
        return {"gpus": gpus, "raw": out.stdout.strip()}
    except (OSError, subprocess.TimeoutExpired, ValueError) as error:
        return {"gpus": [], "raw": f"nvidia-smi answered nothing usable: {error}"}


def cuda_count() -> int:
    """Torch's own count, without importing torch when it is absent."""
    try:
        import torch
        return int(torch.cuda.device_count())
    except Exception:
        return 0


def cuda_ok() -> bool:
    return cuda_count() > 0


def nvenc_available() -> bool:
    """The exporter asks the driver; this is the same question from Python.

    NVENC leads on a T4 wherever `/dev/nvidiactl` answers and the ffmpeg
    build carries `h264_nvenc`; the encoder walk is the server's own, this
    only says whether the hardware row exists.
    """
    import os

    if not os.path.exists("/dev/nvidiactl"):
        return False
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        return False
    try:
        out = subprocess.run([ffmpeg, "-hide_banner", "-encoders"],
                             capture_output=True, text=True, timeout=30)
        return "h264_nvenc" in out.stdout
    except (OSError, subprocess.TimeoutExpired):
        return False


@dataclass
class GpuPlan:
    """Which card carries which job — one answer, spent everywhere."""

    gpus: int
    forge_mode: str          # "split" (both cards, one image) | "dual" (one card each) | "none"
    forge_primary: int       # the transformer's card (split) / worker A (dual)
    forge_secondary: int     # the encoder+VAE card (split) / worker B (dual)
    upscaler_card: int
    critic_card: int

    @property
    def summary(self) -> str:
        if self.gpus == 0:
            return "No CUDA device — the forge stays closed, the edit runs the edit it always ran."
        if self.forge_mode == "split":
            return (f"{self.gpus} T4s — Z-Image split: transformer on GPU {self.forge_primary}, "
                    f"text encoder + VAE on GPU {self.forge_secondary}; upscaler and the GPU critic on {self.upscaler_card}. "
                    f"Both cards work every image.")
        return (f"{self.gpus} T4s — one SDXL pipeline per card (GPU {self.forge_primary} and "
                f"GPU {self.forge_secondary}); twice the batch, both cards busy at once.")


def plan(forge_model: str = "zimage") -> GpuPlan:
    """The plan for this machine: split by default, dual when SDXL asks."""
    count = cuda_count()
    if count == 0:
        return GpuPlan(0, "none", 0, 0, 0, 0)
    if count == 1 or forge_model == "sdxl":
        return GpuPlan(count, "dual", 0, count - 1, count - 1, count - 1)
    return GpuPlan(count, "split", 0, 1, 1, 1)


def report() -> str:
    """The System tab's GPU truth, in lines."""
    lines = [nvidia_smi().get("raw", "")]
    lines.append(f"torch CUDA devices: {cuda_count()}")
    lines.append(f"NVENC reachable: {nvenc_available()}")
    lines.append(plan().summary)
    return "\n".join(line for line in lines if line)
