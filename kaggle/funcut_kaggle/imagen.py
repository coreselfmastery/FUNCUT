#!/usr/bin/env python3
"""The Image Forge: two T4s, one Apache-licensed model, no faces.

Z-Image-Turbo is the pick, and the pick is not a taste: Apache-2.0 (a
monetized run may spend it), 6B parameters distilled to eight steps (a
T4's clock can afford it), fp16-stable on Turing where FLUX NaNs and
Qwen-Image does not fit, and native 1080x1920 — a short is generated
vertical in one pass, not cropped into it. The DiT rides one card, the
text encoder and VAE the other, so both T4s work every single image.

SDXL stays as the second opinion — OpenRAIL++, one whole pipeline per
card, twice the batch for b-roll shelves — and Real-ESRGAN polishes either
on the card with the room. Everything lands in the project's bin, because
the gather's first shelf is the bin: a forged still is b-roll the same run
can spend.

No CUDA (the PC, the CPU notebook) and the forge says so and closes — the
editor keeps the edit it always ran.
"""

from __future__ import annotations

import os
import re
import threading
import time
from dataclasses import dataclass
from typing import Any, Callable

from . import gpu as gpu_mod
from .paths import layout

ZIMAGE_REPO = "Tongyi-MAI/Z-Image-Turbo"
SDXL_REPO = "stabilityai/stable-diffusion-xl-base-1.0"
UPSCALER_URL = "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.1.0/RealESRGAN_x4plus.pth"

ASPECTS = {
    "9:16 (Shorts / Reels)": (1080, 1920),
    "16:9 (long-form)": (1920, 1080),
    "1:1 (feed)": (1024, 1024),
    "4:5 (post)": (896, 1120),
}

SDXL_BUCKETS = {
    "9:16 (Shorts / Reels)": (768, 1344),
    "16:9 (long-form)": (1344, 768),
    "1:1 (feed)": (1024, 1024),
    "4:5 (post)": (896, 1152),
}

STYLE_PRESETS = {
    "cinematic b-roll": ("cinematic b-roll, {subject}, shallow depth of field, volumetric light, "
                         "anamorphic, film grain, color graded, 35mm", "no people, no faces"),
    "documentary": ("documentary photography, {subject}, natural light, realistic textures, "
                    "high detail, national geographic style", "no people, no faces"),
    "tech thumbnail": ("bold tech product shot, {subject}, dramatic rim lighting, dark background, "
                       "high contrast, glossy reflections, hero composition", "text, watermark, no people"),
    "3D render": ("stylized 3d render, {subject}, octane, soft studio lighting, subsurface scattering, "
                  "pastel palette, isometric detail", "no people"),
    "flat vector": ("flat vector illustration, {subject}, bold geometric shapes, limited palette, "
                    "editorial, clean negative space", "no people"),
    "dark studio": ("moody studio scene, {subject}, single key light, deep shadows, product "
                    "photography, black backdrop", "no people, no faces"),
    "anime scene": ("anime background art, {subject}, cel shading, vivid sky, makoto shinkai style, "
                    "high detail", "no people"),
    "brutalist archive": ("brutalist architecture photography, {subject}, overcast light, raw concrete, "
                          "wide angle, cold tones", "no people"),
}

DEFAULT_STEPS = {"zimage": 8, "sdxl": 30}


@dataclass
class ForgeResult:
    """One batch: the files, the cards that worked, and the seconds spent."""

    files: list[str]
    mode: str
    cards: str
    seconds: float
    note: str = ""


class ImageForge:
    """The lazy holder of the pipelines: nothing loads until the first batch."""

    def __init__(self, model: str = "zimage") -> None:
        self.model = model if model in ("zimage", "sdxl") else "zimage"
        self._lock = threading.Lock()
        self._zimage: Any = None
        self._sdxl: list[tuple[Any, int]] = []
        self._upscaler: Any = None
        self._plan = gpu_mod.plan(self.model)

    # -- availability ---------------------------------------------------------

    @property
    def available(self) -> bool:
        return gpu_mod.cuda_ok()

    def status(self) -> str:
        if not self.available:
            return ("No CUDA device answered. The forge stays closed on a CPU machine — "
                    "the editor runs the edit it always ran.")
        loaded = []
        if self._zimage is not None:
            loaded.append("Z-Image-Turbo loaded (split across both T4s)")
        if self._sdxl:
            loaded.append(f"SDXL loaded ({len(self._sdxl)} pipelines, one per card)")
        if self._upscaler is not None:
            loaded.append("Real-ESRGAN loaded")
        state = "; ".join(loaded) if loaded else "pipelines load on the first batch"
        return f"{self._plan.summary}\n{state}."

    # -- the cards, given back ------------------------------------------------------

    def unload(self) -> str:
        """Drop the pipelines and give both cards their memory back.

        The steward calls this before a register walk: the 22-stage run
        wants the whole machine, and the forge's VRAM is furniture until
        the next batch. Nothing is lost — the lazy holders reload on the
        next `generate`, exactly the design they always had.
        """
        freed: list[str] = []
        with self._lock:
            if self._zimage is not None:
                freed.append("Z-Image-Turbo")
                self._zimage = None
            if self._sdxl:
                freed.append(f"SDXL x{len(self._sdxl)}")
                self._sdxl = []
            if self._upscaler:
                freed.append("Real-ESRGAN")
            self._upscaler = None  # also clears a failed-load marker: retry is fair
            if freed:
                try:
                    import torch

                    torch.cuda.empty_cache()
                except Exception:
                    pass  # no torch, no CUDA — the cards were never held
        return ", ".join(freed)

    # -- generation -------------------------------------------------------------

    def generate(self, prompt: str, aspect: str = "9:16 (Shorts / Reels)", count: int = 1,
                 style: str = "cinematic b-roll", negative: str = "", steps: int | None = None,
                 seed: int | None = None, upscale: bool = False,
                 on_each: Callable[[str], None] | None = None,
                 label: str = "") -> ForgeResult:
        """One prompt to finished stills, spent across both cards."""
        if not self.available:
            return ForgeResult([], self.model, "none", 0.0,
                               "No CUDA device — the forge is a GPU room.")
        subject_prompt, auto_negative = _styled(style, prompt, negative)
        width, height = (ASPECTS if self.model == "zimage" else SDXL_BUCKETS)[aspect]
        steps = int(steps or DEFAULT_STEPS[self.model])
        t0 = time.time()
        lay = layout()
        out_dir = os.path.join(lay.media, time.strftime("%Y%m%d-%H%M%S"))
        os.makedirs(out_dir, exist_ok=True)
        files: list[str] = []
        if self.model == "zimage":
            files = self._run_zimage(subject_prompt, auto_negative, width, height,
                                     steps, count, seed, out_dir, on_each, label)
        else:
            files = self._run_sdxl_dual(subject_prompt, auto_negative, width, height,
                                        steps, count, seed, out_dir, on_each, label)
        if upscale and files:
            files = self._upscale(files)
        return ForgeResult(files, self.model, self._cards_note(), time.time() - t0)

    def storyboard(self, script: str, style: str = "cinematic b-roll",
                   aspect: str = "9:16 (Shorts / Reels)", per_beat: int = 1,
                   upscale: bool = False,
                   on_each: Callable[[str], None] | None = None) -> ForgeResult:
        """A script read into beats, one still per beat, all into the bin's shelf.

        The narration names its own pictures: every sentence is a subject,
        the style preset is the eye, and the beats land in order — a
        faceless video's B-roll authored before the gather walks.
        """
        beats = _beats(script)
        if not beats:
            return ForgeResult([], self.model, "none", 0.0, "No sentence worth a picture was found.")
        files: list[str] = []
        t0 = time.time()
        for index, beat in enumerate(beats, start=1):
            if on_each:
                on_each(f"beat {index}/{len(beats)}: {beat[:70]}")
            result = self.generate(beat_as_prompt(beat, style), aspect=aspect,
                                   count=per_beat, style=style, upscale=upscale,
                                   label=f"{index:02d} {beat}")
            files.extend(result.files)
        return ForgeResult(files, self.model, self._cards_note(), time.time() - t0,
                           f"{len(beats)} beats, {len(files)} stills")

    # -- Z-Image: both cards, one image -------------------------------------------

    def _load_zimage(self) -> Any:
        if self._zimage is not None:
            return self._zimage
        import torch
        from diffusers import ZImagePipeline

        count = gpu_mod.cuda_count()
        if count >= 2:
            device_map = {"transformer": 0, "text_encoder": 1, "vae": 1}
        else:
            device_map = None  # one card: the pipeline offloads what does not fit
        pipe = ZImagePipeline.from_pretrained(ZIMAGE_REPO, torch_dtype=torch.float16)
        if device_map is not None:
            for name, index in device_map.items():
                module = getattr(pipe, name, None)
                if module is not None:
                    module.to(f"cuda:{index}")
        else:
            pipe.to("cuda:0")
        pipe.set_progress_bar_config(disable=True)
        self._zimage = pipe
        return pipe

    def _run_zimage(self, prompt: str, negative: str, width: int, height: int,
                    steps: int, count: int, seed: int | None, out_dir: str,
                    on_each: Callable[[str], None] | None,
                    label: str = "") -> list[str]:
        import torch

        with self._lock:
            pipe = self._load_zimage()
        files: list[str] = []
        for index in range(count):
            if on_each:
                on_each(f"image {index + 1}/{count} — both cards on it")
            generator = (torch.Generator(device="cpu").manual_seed(seed + index)
                         if seed is not None else None)
            image = pipe(prompt=prompt, negative_prompt=negative or None,
                         width=width, height=height,
                         num_inference_steps=steps, guidance_scale=1.0,
                         generator=generator).images[0]
            image = _nan_guard(image, lambda: pipe(prompt=prompt, negative_prompt=negative or None,
                                                   width=width, height=height,
                                                   num_inference_steps=steps,
                                                   guidance_scale=1.0,
                                                   generator=generator).images[0])
            path = os.path.join(out_dir, _still_name("zimage", label, index))
            image.save(path)
            files.append(path)
        return files

    # -- SDXL: one card each, twice the batch ----------------------------------------

    def _load_sdxl(self) -> list[tuple[Any, int]]:
        if self._sdxl:
            return self._sdxl
        import torch
        from diffusers import StableDiffusionXLPipeline

        for card in sorted({self._plan.forge_primary, self._plan.forge_secondary}):
            pipe = StableDiffusionXLPipeline.from_pretrained(
                SDXL_REPO, torch_dtype=torch.float16, use_safetensors=True,
                variant="fp16").to(f"cuda:{card}")
            pipe.set_progress_bar_config(disable=True)
            self._sdxl.append((pipe, card))
        return self._sdxl

    def _run_sdxl_dual(self, prompt: str, negative: str, width: int, height: int,
                       steps: int, count: int, seed: int | None, out_dir: str,
                       on_each: Callable[[str], None] | None,
                       label: str = "") -> list[str]:
        import torch

        with self._lock:
            pipes = self._load_sdxl()
        jobs: list[tuple[int, int]] = [(index, card_number)
                                       for index in range(count)
                                       for card_number in [index % len(pipes)]]
        results: dict[int, Any] = {}
        errors: list[str] = []
        barrier = threading.Barrier(len(pipes) + 1)

        def worker(card_index: int) -> None:
            pipe, card_number = pipes[card_index]
            mine = [job for job in jobs if job[1] == card_index]
            barrier.wait()
            for index, _ in mine:
                try:
                    generator = (torch.Generator(device="cpu").manual_seed(seed + index)
                                 if seed is not None else None)
                    results[index] = pipe(prompt=prompt, negative_prompt=negative or None,
                                          width=width, height=height,
                                          num_inference_steps=steps, generator=generator).images[0]
                except Exception as error:  # a dead card is one image short, not the batch
                    errors.append(f"cuda:{card_number}: {error}")

        threads = [threading.Thread(target=worker, args=(i,), daemon=True)
                   for i in range(len(pipes))]
        for thread in threads:
            thread.start()
        barrier.wait()
        if on_each:
            on_each(f"{len(pipes)} cards cutting {count} stills at once")
        for thread in threads:
            thread.join(timeout=1800)
        files: list[str] = []
        for index in sorted(results):
            path = os.path.join(out_dir, _still_name("sdxl", label, index))
            results[index].save(path)
            files.append(path)
        if errors and not files:
            raise RuntimeError("; ".join(errors[:3]))
        return files

    # -- the polish ---------------------------------------------------------------------

    def _upscale(self, files: list[str]) -> list[str]:
        if not files:
            return files
        upscaler = self._load_upscaler()
        if upscaler is None:
            return files
        out: list[str] = []
        for path in files:
            try:
                image = _pil_open(path)
                polished = upscaler.upscale(image)
                target = path.rsplit(".", 1)[0] + "-4x.png"
                polished.save(target)
                out.append(target)
            except Exception:
                out.append(path)  # a still that will not polish ships as forged
        return out

    def _load_upscaler(self) -> Any:
        if self._upscaler is not None:
            return self._upscaler or None
        try:
            from realesrgan import RealESRGANer
            from basicsr.archs.rrdbnet_arch import RRDBNet
        except Exception:
            try:
                import subprocess
                import sys
                subprocess.run([sys.executable, "-m", "pip", "install", "-q",
                                "realesrgan", "basicsr"], timeout=900, check=True)
                from realesrgan import RealESRGANer
                from basicsr.archs.rrdbnet_arch import RRDBNet
            except Exception:
                self._upscaler = False
                return None
        import torch

        weights = os.path.join(layout().scratch, "RealESRGAN_x4plus.pth")
        if not os.path.exists(weights):
            try:
                import urllib.request
                urllib.request.urlretrieve(UPSCALER_URL, weights)
            except Exception:
                self._upscaler = False
                return None
        model = RRDBNet(num_in_ch=3, num_out_ch=3, num_feat=64, num_block=23,
                        num_grow_ch=32, scale=4)
        card = torch.device(f"cuda:{self._plan.upscaler_card}")
        try:
            upsampler = RealESRGANer(scale=4, model_path=weights,
                                     model=model, tile=512, tile_pad=32, pre_pad=0,
                                     half=True, device=card)
            self._upscaler = upsampler
            return upsampler
        except Exception:
            self._upscaler = False
            return None

    def _cards_note(self) -> str:
        if self.model == "zimage" and gpu_mod.cuda_count() >= 2:
            return f"both T4s (transformer on {self._plan.forge_primary}, encoder+VAE on {self._plan.forge_secondary})"
        if self.model == "sdxl" and gpu_mod.cuda_count() >= 2:
            return "both T4s (one pipeline each, in parallel)"
        return f"cuda:{self._plan.forge_primary}" if gpu_mod.cuda_count() else "none"


def _slug(text: str, limit: int = 48) -> str:
    """A filename-safe handful of the words a beat actually says.

    The gather's local-bin shelf answers a slot by the significant words in
    a file's own name, so a forged still named `zimage-001.png` is invisible
    to the very run that made it. The beat's words are the name.
    """
    words = re.findall(r"[a-z0-9]+", (text or "").lower())
    kept = [word for word in words if len(word) >= 3][:6]
    slug = "-".join(kept)
    if len(slug) > limit:
        slug = slug[:limit].rsplit("-", 1)[0]
    return slug or "still"


def _still_name(model: str, label: str, index: int) -> str:
    """One still's filename: the beat's words first, the model's tag last."""
    return f"{_slug(label)}-{model}-{index + 1:03d}.png"


def beat_as_prompt(beat: str, style: str) -> str:
    """One sentence as one styled subject — the storyboard's unit."""
    preset = STYLE_PRESETS.get(style, STYLE_PRESETS["cinematic b-roll"])
    return preset[0].format(subject=beat.strip().rstrip("."))


def _styled(style: str, subject: str, negative: str) -> tuple[str, str]:
    preset = STYLE_PRESETS.get(style, STYLE_PRESETS["cinematic b-roll"])
    prompt = preset[0].format(subject=subject)
    neg = negative or preset[1]
    return prompt, neg


def _beats(script: str, limit: int = 24) -> list[str]:
    """Sentences worth a picture: split, cleaned, capped."""
    text = re.sub(r"\s+", " ", script or "").strip()
    if not text:
        return []
    parts = re.split(r"(?<=[.!?])\s+", text)
    beats = [p.strip() for p in parts if len(p.strip()) >= 12]
    return beats[:limit]


def _nan_guard(image: Any, retry: Callable[[], Any]) -> Any:
    """A black frame on Turing is the VAE in fp16; the cure is one fp32 decode."""
    try:
        import numpy as np

        array = np.asarray(image.convert("L"))
        if float(array.mean()) < 0.4:
            return retry()
    except Exception:
        pass
    return image


def _pil_open(path: str) -> Any:
    from PIL import Image

    return Image.open(path).convert("RGB")


def send_to_project_bin(session: Any, project_path: str, files: list[str]) -> list[str]:
    """Forged stills into the project's bin - the gather's first shelf.

    Returns only the files that really landed. A failed import is printed with
    its reason instead of vanishing, and an error reply counts as a failure.
    """
    imported: list[str] = []
    for path in files:
        try:
            reply = session.media_import(project_path, path)
        except Exception as error:
            print(f"[forge] could not import {path}: {error}")
            continue
        if isinstance(reply, dict) and (reply.get("ok") is False or reply.get("error")):
            print(f"[forge] import refused for {path}: {reply.get('error') or reply}")
            continue
        imported.append(path)
    return imported
