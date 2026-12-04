#!/usr/bin/env python3
"""render_edl.py — compile a FUNCUT Web project (EDL JSON) into a rendered
video with one ffmpeg invocation. Runs on GitHub Actions (ubuntu-latest) with
only the Python standard library, ffmpeg and ffprobe.

Usage:
    python3 render_edl.py \
        --project web-projects/my-video.funcut.json \
        --media-dir media \
        --out render/out.mp4 \
        [--preset auto|1280x720|1920x1080|2560x1440|3840x2160|1080x1920] \
        [--fps auto|24|25|30|50|60] \
        [--format mp4|webm|gif] \
        [--quality draft|standard|high]

The project format is the same JSON the browser editor saves. Media sources
the runner can fetch:

  - {"kind": "url",   "url": "https://..."}   direct URL (downloaded once)
  - {"kind": "asset", "name": "file.mp4"}     a file in --media-dir (downloaded
                                              from the media-pool release
                                              before the render starts)

Local-file sources are rejected with a clear message: the app uploads those
to the media pool before dispatching this workflow.

Honest limits of the cloud path (v1):
  - 'zoom' and 'pop' entrances render as fades (slides do animate);
  - text wrap is measured with an average character width, not the font;
  - blur is a box-blur approximation of the browser's gaussian.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

FORMAT_ID = "funcut-web-project/1"
MAX_URL_BYTES = 2 * 1024 * 1024 * 1024  # 2 GiB guard

QUALITY = {
    "draft":    dict(crf=26, preset="veryfast", vpx_crf=36, audio_kbps=128),
    "standard": dict(crf=21, preset="medium",   vpx_crf=32, audio_kbps=192),
    "high":     dict(crf=17, preset="slow",     vpx_crf=28, audio_kbps=256),
}

FONT_CANDIDATES = {
    ("sans", False): ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                      "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                      "/usr/share/fonts/truetype/freefont/FreeSans.ttf"],
    ("sans", True):  ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                      "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
                      "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf"],
    ("serif", False): ["/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
                       "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
                       "/usr/share/fonts/truetype/freefont/FreeSerif.ttf"],
    ("serif", True):  ["/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
                       "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
                       "/usr/share/fonts/truetype/freefont/FreeSerifBold.ttf"],
    ("mono", False): ["/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                      "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
                      "/usr/share/fonts/truetype/freefont/FreeMono.ttf"],
    ("mono", True):  ["/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
                      "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
                      "/usr/share/fonts/truetype/freefont/FreeMonoBold.ttf"],
}

AVG_CHAR_EM = {"sans": 0.54, "serif": 0.55, "mono": 0.60}


class RenderError(Exception):
    pass


def log(msg: str) -> None:
    print(f"[render_edl] {msg}", flush=True)


def q(val: str) -> str:
    """Quote a value for an ffmpeg filtergraph option (level-1 escaping)."""
    return "'" + str(val).replace("\\", "\\\\").replace("'", "\\'") + "'"


def n(x: float) -> str:
    """Compact number for ffmpeg expressions."""
    return f"{float(x):.4f}".rstrip("0").rstrip(".")


def hex_to_rgba(color: str, alpha: float) -> str:
    h = (color or "#000000").lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    try:
        r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
    except ValueError:
        r, g, b = 0, 0, 0
    return f"0x{r:02X}{g:02X}{b:02X}{int(round(max(0.0, min(1.0, alpha)) * 255)):02X}"


def wrap_text(content: str, size: float, family: str, max_width_px: float) -> list:
    avg = size * AVG_CHAR_EM.get(family, 0.55)
    per_line = max(1, int(max_width_px / avg)) if avg > 0 else 10_000
    lines = []
    for raw in content.split("\n"):
        raw = raw.rstrip()
        if not raw:
            lines.append("")
            continue
        current = ""
        for word in raw.split(" "):
            trial = word if not current else current + " " + word
            if len(trial) <= per_line or not current:
                current = trial
            else:
                lines.append(current)
                current = word
        lines.append(current)
    return lines


def find_font(family: str, bold: bool) -> Path:
    for candidate in FONT_CANDIDATES.get((family, bold), FONT_CANDIDATES[("sans", bold)]):
        if Path(candidate).is_file():
            return Path(candidate)
    raise RenderError("no usable font found on this runner (install fonts-dejavu)")


def clip_end(clip: dict) -> float:
    return float(clip.get("start", 0)) + float(clip.get("duration", 0))


def project_duration(project: dict) -> float:
    end = 0.0
    for track in project["tracks"]:
        for clip in track["clips"]:
            end = max(end, clip_end(clip))
    return max(0.5, end)


def load_project(path: str) -> dict:
    p = Path(path)
    if not p.is_file():
        raise RenderError(f"project file not found: {path}")
    try:
        project = json.loads(p.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        raise RenderError(f"project JSON is invalid: {e}")
    if project.get("format") != FORMAT_ID:
        raise RenderError(f"unexpected project format: {project.get('format')!r} (want {FORMAT_ID})")
    if not isinstance(project.get("tracks"), list) or not project["tracks"]:
        raise RenderError("project has no tracks")
    for track in project["tracks"]:
        if not isinstance(track.get("clips"), list):
            raise RenderError(f"track {track.get('name')!r} has no clips list")
    return project


def run(cmd: list, check=True):
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if check and proc.returncode != 0:
        excerpt = (proc.stderr or "")[-2000:]
        raise RenderError(f"command failed: {' '.join(cmd[:6])} …\n{excerpt}")
    return proc


# ─────────────────────────── media resolution ───────────────────────────

class MediaStore:
    """Resolves clip sources to local files, downloading each URL once."""

    def __init__(self, media_dir):
        self.media_dir = Path(media_dir) if media_dir else None
        self.cache = {}
        self.probe_cache = {}
        self.tmp = Path(tempfile.mkdtemp(prefix="funcut-media-"))

    def resolve(self, src: dict) -> Path:
        if not src:
            raise RenderError("clip has no source")
        kind = src.get("kind")
        if kind == "url":
            key = ("url", src["url"])
            if key not in self.cache:
                self.cache[key] = self._download(src["url"])
            return self.cache[key]
        if kind == "asset":
            name = src.get("name")
            if not name:
                raise RenderError("asset source without a name")
            key = ("asset", name)
            if key not in self.cache:
                self.cache[key] = self._find_asset(name)
            return self.cache[key]
        raise RenderError(
            f"clip source kind {kind!r} cannot be rendered in the cloud — "
            "open the project in FUNCUT Web and let Cloud render upload local "
            "media to the media pool first"
        )

    def _find_asset(self, name: str) -> Path:
        if self.media_dir and self.media_dir.is_dir():
            direct = self.media_dir / name
            if direct.is_file():
                return direct
            for candidate in sorted(self.media_dir.rglob(Path(name).name)):
                if candidate.is_file():
                    return candidate
        raise RenderError(
            f"media asset {name!r} not found under {self.media_dir or '(no media dir)'} — "
            "was the media-pool release downloaded into --media-dir?"
        )

    def _download(self, url: str) -> Path:
        log(f"downloading {url}")
        suffix = Path(url.split("?")[0]).suffix or ".bin"
        target = self.tmp / f"dl-{abs(hash(url)) % 10_000_000}{suffix}"
        req = urllib.request.Request(url, headers={"User-Agent": "funcut-web-cloud-render/1"})
        try:
            with urllib.request.urlopen(req, timeout=120) as resp, open(target, "wb") as out:
                total = 0
                while True:
                    chunk = resp.read(1 << 20)
                    if not chunk:
                        break
                    total += len(chunk)
                    if total > MAX_URL_BYTES:
                        raise RenderError(f"media at {url} exceeds the 2 GiB guard")
                    out.write(chunk)
        except RenderError:
            raise
        except Exception as e:
            raise RenderError(f"could not download {url}: {e}")
        log(f"  → {target.name} ({total / 1e6:.1f} MB)")
        return target

    def ffprobe(self, path: Path) -> dict:
        if path in self.probe_cache:
            return self.probe_cache[path]
        proc = run(["ffprobe", "-v", "error", "-print_format", "json",
                    "-show_streams", "-show_format", str(path)])
        try:
            data = json.loads(proc.stdout)
        except json.JSONDecodeError:
            raise RenderError(f"could not ffprobe {path}")
        streams = data.get("streams", [])
        video = next((s for s in streams if s.get("codec_type") == "video"), None)
        audio = next((s for s in streams if s.get("codec_type") == "audio"), None)
        facts = {
            "has_video": bool(video),
            "has_audio": bool(audio),
            "width": int(video.get("width", 0)) if video else 0,
            "height": int(video.get("height", 0)) if video else 0,
            "duration": float(data.get("format", {}).get("duration", 0) or 0),
        }
        if facts["duration"] <= 0 and audio and not video:
            facts["duration"] = float(audio.get("duration", 0) or 0)
        self.probe_cache[path] = facts
        return facts


# ─────────────────────────── the compiler ───────────────────────────

class Compiler:
    def __init__(self, project, store, args):
        self.project = project
        self.store = store
        self.args = args
        meta = project["meta"]
        if args.preset and args.preset != "auto":
            w, h = args.preset.lower().split("x")
            self.W, self.H = int(w), int(h)
        else:
            self.W, self.H = int(meta.get("width", 1920)), int(meta.get("height", 1080))
        self.fps = float(args.fps) if args.fps != "auto" else float(meta.get("fps", 30))
        self.duration = project_duration(project)
        self.inputs = []          # ffmpeg input argv chunks, in order
        self.filters = []         # filter_complex statements
        self.audio_labels = []
        self._labels = 0

    # ── helpers ──
    def label(self, prefix):
        name = f"{prefix}{self._labels}"
        self._labels += 1
        return f"[{name}]"

    def push_input(self, argv):
        self.inputs.extend(argv)
        return len([a for a in self.inputs if a == "-i"]) - 1

    # ── main walk ──
    def compile(self):
        bg = (self.project["meta"].get("background") or "#000000").lstrip("#")
        if len(bg) == 3:
            bg = "".join(c * 2 for c in bg)
        self.filters.append(
            f"color=c=0x{bg}:s={self.W}x{self.H}:d={n(self.duration)}:r={n(self.fps)}[base]"
        )
        canvas = "[base]"

        # tracks[0] is the TOP layer in the app → draw it last: iterate reversed.
        for track in reversed(self.project["tracks"]):
            if track.get("hidden"):
                continue
            for clip in track["clips"]:
                if clip.get("type") == "text":
                    continue
                canvas = self.emit_media_clip(clip, canvas)
                if self.args.format != "gif":
                    if not track.get("muted") and not clip.get("muted"):
                        self.emit_audio(clip)

        # text on top of everything, top layer first
        for track in self.project["tracks"]:
            if track.get("hidden"):
                continue
            for clip in track["clips"]:
                if clip.get("type") == "text":
                    canvas = self.emit_text_clip(clip, canvas)

        self.final_video_label = canvas
        return self

    # ── a video / image clip ──
    def emit_media_clip(self, clip, canvas):
        W, H, FPS = self.W, self.H, self.fps
        ctype = clip.get("type")
        if ctype not in ("video", "image", "audio"):
            raise RenderError(f"unknown clip type: {ctype!r}")
        if ctype == "audio":
            return canvas
        path = self.store.resolve(clip.get("src"))
        facts = self.store.ffprobe(path)
        if not facts["has_video"]:
            raise RenderError(f"clip {clip.get('name')!r} points at a file with no picture")

        duration = max(0.05, float(clip.get("duration", 1)))
        start = max(0.0, float(clip.get("start", 0)))
        scale = max(0.01, float(clip.get("scale", 1) or 1))
        opacity = min(1.0, max(0.0, float(clip.get("opacity", 1))))
        in_point = max(0.0, float(clip.get("inPoint", 0) or 0))
        x_off = float(clip.get("x", 0) or 0)
        y_off = float(clip.get("y", 0) or 0)
        rotation = int(round(float(clip.get("rotation", 0) or 0))) % 360
        fx = clip.get("fx") or {}
        anim_dur = max(0.01, float(clip.get("animDur", 0.5)))
        in_anim = clip.get("inAnim", "none")
        out_anim = clip.get("outAnim", "none")

        if ctype == "video":
            idx = self.push_input(["-ss", n(in_point), "-t", n(duration), "-i", str(path)])
        else:
            idx = self.push_input(["-loop", "1", "-t", n(duration), "-i", str(path)])

        box_w, box_h = W * scale, H * scale
        steps = [f"fps={n(FPS)}"]

        if rotation == 90:
            steps.append("transpose=1")
        elif rotation == 180:
            steps.append("transpose=1,transpose=1")
        elif rotation == 270:
            steps.append("transpose=2")

        eq_parts = []
        if float(fx.get("brightness", 1)) != 1:
            eq_parts.append(f"brightness={float(fx['brightness']) - 1:.4f}")
        if float(fx.get("contrast", 1)) != 1:
            eq_parts.append(f"contrast={float(fx['contrast']):.4f}")
        if float(fx.get("saturate", 1)) != 1:
            eq_parts.append(f"saturation={float(fx['saturate']):.4f}")
        if float(fx.get("grayscale", 0)):
            eq_parts.append("saturation=0")
        if eq_parts:
            steps.append("eq=" + ":".join(eq_parts))
        if float(fx.get("hue", 0)):
            steps.append(f"hue=h={float(fx['hue']):.1f}")
        if float(fx.get("blur", 0)):
            radius = max(1, int(float(fx["blur"]) * max(W, H) / 64))
            steps.append(f"boxblur=luma_radius={radius}:luma_power=1")

        steps.append(f"scale={int(round(box_w))}:{int(round(box_h))}:force_original_aspect_ratio=decrease")
        steps.append(
            f"pad={int(round(box_w))}:{int(round(box_h))}:(ow-iw)/2:(oh-ih)/2:color=black"
        )
        steps.append("format=yuva420p")

        # 'zoom' / 'pop' honestly degrade to a fade here; slides animate below.
        if in_anim not in (None, "none"):
            steps.append(f"fade=t=in:st=0:d={n(min(anim_dur, duration))}:alpha=1")
        if out_anim not in (None, "none"):
            fo = min(anim_dur, duration)
            steps.append(f"fade=t=out:st={n(duration - fo)}:d={n(fo)}:alpha=1")
        if opacity < 1:
            steps.append(f"colorchannelmixer=aa={opacity:.4f}")

        lbl = self.label("c")
        self.filters.append(f"[{idx}:v]" + ",".join(steps) + lbl)

        enter = f"clip((t-{n(start)})/{n(anim_dur)},0,1)"
        ox = f"(W-w)/2+{n(x_off * W)}"
        oy = f"(H-h)/2+{n(y_off * H)}"
        if in_anim == "slide-left":
            ox = f"{ox}-(1-{enter})*W/7"
        elif in_anim == "slide-right":
            ox = f"{ox}+(1-{enter})*W/7"
        elif in_anim == "slide-up":
            oy = f"{oy}+(1-{enter})*H/7"

        out = self.label("m")
        self.filters.append(
            f"{canvas}{lbl}overlay=x='{ox}':y='{oy}'"
            f":enable='between(t,{n(start)},{n(start + duration)})'{out}"
        )
        return out

    # ── an audio clip (or the audio of a video clip) ──
    def emit_audio(self, clip):
        if clip.get("type") not in ("video", "audio"):
            return None
        path = self.store.resolve(clip.get("src"))
        facts = self.store.ffprobe(path)
        if not facts["has_audio"]:
            return None
        duration = max(0.05, float(clip.get("duration", 1)))
        start = max(0.0, float(clip.get("start", 0)))
        in_point = max(0.0, float(clip.get("inPoint", 0) or 0))
        volume = min(1.0, max(0.0, float(clip.get("volume", 1))))
        idx = self.push_input(["-ss", n(in_point), "-t", n(duration), "-i", str(path)])
        steps = ["asetpts=PTS-STARTPTS"]
        if volume != 1:
            steps.append(f"volume={volume:.3f}")
        steps.append(f"adelay={int(round(start * 1000))}:all=1")
        lbl = self.label("a")
        self.filters.append(f"[{idx}:a]" + ",".join(steps) + lbl)
        self.audio_labels.append(lbl)
        return lbl

    # ── a text clip, as chained drawtext filters ──
    def emit_text_clip(self, clip, canvas):
        W, H = self.W, self.H
        T = clip.get("text") or {}
        content = T.get("content", "")
        if not content.strip():
            return canvas
        start = max(0.0, float(clip.get("start", 0)))
        duration = max(0.05, float(clip.get("duration", 1)))
        end = start + duration
        size = max(6.0, float(T.get("size", 64)))
        family = T.get("family", "sans")
        bold = int(T.get("weight", 700)) >= 600
        font = find_font(family, bold)
        line_h = size * float(T.get("lineHeight", 1.22))
        max_w = (float(T.get("width", 82)) / 100.0) * W
        lines = wrap_text(content, size, family, max_w)
        block_h = len(lines) * line_h

        x_off = float(clip.get("x", 0) or 0)
        y_off = float(clip.get("y", 0) or 0)
        align = T.get("align", "center")
        anim_dur = max(0.01, float(clip.get("animDur", 0.5)))
        in_anim = clip.get("inAnim", "none")
        out_anim = clip.get("outAnim", "none")

        fi = min(anim_dur, duration)
        fo = min(anim_dur, duration)
        if in_anim in (None, "none"):
            fi_expr = "1"
        else:
            fi_expr = f"clip((t-{n(start)})/{n(fi)},0,1)"
        if out_anim in (None, "none"):
            fo_expr = "1"
        else:
            fo_expr = f"clip(({n(end)}-t)/{n(fo)},0,1)"
        alpha = f"{fi_expr}*{fo_expr}"

        out = canvas
        for i, line in enumerate(lines):
            base_x = f"(w-text_w)/2+{n(x_off * W)}"
            if align == "left":
                base_x = f"(w-text_w)/2+{n(x_off * W)}-{n(max_w / 2)}+text_w/2"
            elif align == "right":
                base_x = f"(w-text_w)/2+{n(x_off * W)}+{n(max_w / 2)}-text_w/2"
            x = base_x
            if in_anim == "slide-left":
                x = f"{base_x}-(1-{fi_expr})*W/7"
            elif in_anim == "slide-right":
                x = f"{base_x}+(1-{fi_expr})*W/7"
            y = f"(h-text_h)/2+{n(y_off * H)}+{n(i * line_h - block_h / 2)}"

            opts = [
                "drawtext",
                f"fontfile={q(str(font))}",
                f"text={q(line)}",
                f"fontsize={int(round(size))}",
                f"fontcolor={q(T.get('color', '#ffffff'))}",
                f"x='{x}'",
                f"y='{y}'",
                f"alpha='{alpha}'",
                "expansion=none",
                f"enable='between(t,{n(start)},{n(end)})'",
            ]
            if int(float(T.get("stroke", 0) or 0)):
                opts.append(f"borderw={int(float(T['stroke']))}")
                opts.append(f"bordercolor={q(T.get('strokeColor', '#000000'))}")
            if T.get("shadow", True):
                opts.append("shadowcolor=black@0.55")
                opts.append(f"shadowx={int(round(size / 18))}")
                opts.append(f"shadowy={int(round(size / 18))}")
            if T.get("bg", False):
                opts.append("box=1")
                opts.append(f"boxcolor={q(hex_to_rgba(T.get('bgColor', '#000000'), T.get('bgAlpha', 0.55)))}")
                opts.append(f"boxborderw={int(round(size * 0.3))}")
            nxt = self.label("t")
            self.filters.append(f"{out}drawtext=" + ":".join(opts[1:]) + nxt)
            out = nxt
        return out

    # ── final command assembly ──
    def build_command(self):
        args = self.args
        fmt = args.format
        qset = QUALITY[args.quality]
        out_path = str(Path(args.out).with_suffix("." + fmt))

        tail = [f"fps={n(min(self.fps, 12))}"] if fmt == "gif" else [f"fps={n(self.fps)}"]
        if fmt == "gif":
            tail.append("scale=-2:'min(480,ih)'")
            tail.append("split[g0][g1];[g0]palettegen=stats_mode=diff[gp];[g1][gp]paletteuse=dither=bayer:bayer_scale=3")
        else:
            tail.append("format=yuv420p")

        final = self.label("vout")
        self.filters.append(f"{self.final_video_label}{','.join(tail)}{final}")

        has_audio = bool(self.audio_labels) and fmt != "gif"
        if has_audio:
            audio_out = self.label("aout")
            self.filters.append(
                f"{''.join(self.audio_labels)}amix=inputs={len(self.audio_labels)}"
                f":normalize=0:dropout_transition=0{audio_out}"
            )

        cmd = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "warning", "-stats"]
        cmd += self.inputs
        cmd += ["-filter_complex", ";".join(self.filters), "-map", final]

        if has_audio:
            cmd += ["-map", audio_out, "-t", n(self.duration)]
            if fmt == "mp4":
                cmd += ["-c:v", "libx264", "-crf", str(qset["crf"]), "-preset", qset["preset"],
                        "-c:a", "aac", "-b:a", f"{qset['audio_kbps']}k", "-movflags", "+faststart"]
            else:
                cmd += ["-c:v", "libvpx-vp9", "-crf", str(qset["vpx_crf"]), "-b:v", "0",
                        "-row-mt", "1", "-c:a", "libopus", "-b:a", f"{qset['audio_kbps']}k"]
        else:
            cmd += ["-t", n(self.duration), "-an"]
            if fmt == "mp4":
                cmd += ["-c:v", "libx264", "-crf", str(qset["crf"]), "-preset", qset["preset"],
                        "-movflags", "+faststart"]
            elif fmt == "webm":
                cmd += ["-c:v", "libvpx-vp9", "-crf", str(qset["vpx_crf"]), "-b:v", "0",
                        "-row-mt", "1"]

        cmd.append(out_path)
        return cmd


# ─────────────────────────── entry point ───────────────────────────

def main() -> int:
    ap = argparse.ArgumentParser(description="FUNCUT Web cloud renderer (EDL → ffmpeg)")
    ap.add_argument("--project", required=True)
    ap.add_argument("--media-dir", default="media")
    ap.add_argument("--preset", default="auto")
    ap.add_argument("--fps", default="auto")
    ap.add_argument("--format", default="mp4", choices=["mp4", "webm", "gif"])
    ap.add_argument("--quality", default="standard", choices=list(QUALITY))
    ap.add_argument("--out", default="render/out.mp4")
    ap.add_argument("--dry-run", action="store_true", help="print the command instead of running")
    args = ap.parse_args()

    try:
        project = load_project(args.project)
        store = MediaStore(args.media_dir)
        comp = Compiler(project, store, args).compile()
        cmd = comp.build_command()
        out_path = cmd[-1]
        if args.dry_run:
            print(" ".join(cmd))
            return 0
        Path(out_path).parent.mkdir(parents=True, exist_ok=True)
        log(f"canvas {comp.W}x{comp.H} @ {comp.fps:g} fps · duration {comp.duration:.2f}s · "
            f"{cmd.count('-i')} input(s) · {len(comp.filters)} filter step(s)")
        log("running ffmpeg…")
        run(cmd)
        facts = store.ffprobe(Path(out_path))
        log(f"✓ wrote {out_path} — {facts['width']}x{facts['height']}, "
            f"{facts['duration']:.2f}s, audio={'yes' if facts['has_audio'] else 'no'}")
        return 0
    except RenderError as e:
        print(f"ERROR: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
