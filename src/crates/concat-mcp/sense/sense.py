"""concat-sense: deterministic visual + auditory perception for FUNCUT.

Pure Python standard library. No pip, no numpy, no Pillow. This is the layer
that lets the editor actually SEE what it is making: it decodes real frames
with ffmpeg, measures them, builds a labelled contact sheet as a PNG, and
returns the PNG as base64 so it can be forwarded over MCP as `type: image`
content (which is the only way a coding agent can look at it).

Commands (all take --spec JSON and print one JSON object on stdout):

  sheet      decode frames -> contact sheet PNG + per-shot pixel metrics
  critique   contact sheet + brief + metrics -> 6-axis craft score + revisions
  vlm        proxy to vlm.py status / setup
  emotion    proxy to emotion.py extract / brand / gate / verify
  embed      the semantic pool's query half: texts -> mobileclip unit vectors
  embedbuild the offline caption-embeddings file openvid.rs unions into search

The pixel metrics are honest but shallow. When a local VLM is reachable,
`critique` uses it as the semantic rater and keeps the pixel metrics as a
grounded cross-check. When it is not, `critique` still returns a usable,
explicitly-labelled heuristic score instead of failing.
"""

from __future__ import annotations

import base64
import binascii
import json
import math
import os
import re
import shutil
import stat
import struct
import subprocess
import sys
import zlib
from pathlib import Path

VLM_DIR = Path(__file__).resolve().parent
if str(VLM_DIR) not in sys.path:
    sys.path.insert(0, str(VLM_DIR))
try:
    from platforms import target_for as _platform_target, describe as _platform_says
except Exception:  # pragma: no cover - a build without the table keeps its defaults
    def _platform_target(_name):
        return None

    def _platform_says(name):
        return f"{name} (no platform table on this install)"

try:
    import vlm as local_vlm
except Exception:  # pragma: no cover - sense must work without the VLM helper
    local_vlm = None
try:
    import emotion as emotion_read
except Exception:  # pragma: no cover - sense must work without the emotion reader
    emotion_read = None
try:
    import voice_signals as voice_read
except Exception:  # pragma: no cover - sense must work without the voice-signal reader
    voice_read = None
try:
    import discourse as discourse_read
except Exception:  # pragma: no cover
    discourse_read = None
try:
    import voice_quality as voiceq_read
except Exception:  # pragma: no cover
    voiceq_read = None
try:
    import prosody_style as prosody_read
except Exception:  # pragma: no cover
    prosody_read = None
try:
    import audio_repair as audiorepair_read
except Exception:  # pragma: no cover
    audiorepair_read = None
try:
    import captions as captions_read
except Exception:  # pragma: no cover
    captions_read = None
try:
    import sound_sense as sound_read
except Exception:  # pragma: no cover
    sound_read = None
try:
    import sound_model as soundmodel_read
except Exception:  # pragma: no cover
    soundmodel_read = None
try:
    import visual_sense as visual_read
except Exception:  # pragma: no cover
    visual_read = None


# ---------------------------------------------------------------------------
# Minimal 5x7 bitmap font, enough for labels like "SHOT 03  00:01.5".
# ---------------------------------------------------------------------------
_FONT = {
    " ": ["00000"] * 7,
    "0": ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "2": ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
    "3": ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
    "4": ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
    "5": ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
    "6": ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
    "7": ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
    "8": ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
    "9": ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    "B": ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
    "C": ["01111", "10000", "10000", "10000", "10000", "10000", "01111"],
    "D": ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "F": ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
    "G": ["01111", "10000", "10000", "10111", "10001", "10001", "01111"],
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
    "I": ["01110", "00100", "00100", "00100", "00100", "00100", "01110"],
    "J": ["00111", "00010", "00010", "00010", "00010", "10010", "01100"],
    "K": ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
    "L": ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "N": ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "P": ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
    "Q": ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "S": ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "U": ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
    "V": ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
    "W": ["10001", "10001", "10001", "10101", "10101", "11011", "10001"],
    "X": ["10001", "10001", "01010", "00100", "01010", "10001", "10001"],
    "Y": ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
    "Z": ["11111", "00001", "00010", "00100", "01000", "10000", "11111"],
    ".": ["00000"] * 6 + ["00100"],
    ",": ["00000"] * 5 + ["00100", "01000"],
    ":": ["00000", "00100", "00100", "00000", "00100", "00100", "00000"],
    "-": ["00000"] * 3 + ["11111"] + ["00000"] * 3,
    "+": ["00000", "00100", "00100", "11111", "00100", "00100", "00000"],
    "/": ["00001", "00010", "00010", "00100", "01000", "01000", "10000"],
    "%": ["11001", "11010", "00010", "00100", "01000", "01011", "10011"],
    "#": ["01010", "01010", "11111", "01010", "11111", "01010", "01010"],
    "(": ["00010", "00100", "01000", "01000", "01000", "00100", "00010"],
    ")": ["01000", "00100", "00010", "00010", "00010", "00100", "01000"],
    "[": ["01110", "01000", "01000", "01000", "01000", "01000", "01110"],
    "]": ["01110", "00010", "00010", "00010", "00010", "00010", "01110"],
    "<": ["00010", "00100", "01000", "10000", "01000", "00100", "00010"],
    ">": ["01000", "00100", "00010", "00001", "00010", "00100", "01000"],
    "=": ["00000", "11111", "00000", "11111", "00000", "00000", "00000"],
    "!": ["00100", "00100", "00100", "00100", "00100", "00000", "00100"],
    "?": ["01110", "10001", "00001", "00110", "00100", "00000", "00100"],
    "_": ["00000"] * 6 + ["11111"],
    "*": ["00000", "10101", "01110", "11111", "01110", "10101", "00000"],
}


def _put_pixel(buf, w, h, x, y, rgb):
    if 0 <= x < w and 0 <= y < h:
        i = (y * w + x) * 3
        buf[i] = rgb[0]
        buf[i + 1] = rgb[1]
        buf[i + 2] = rgb[2]


def _draw_text(buf, w, h, x, y, text, color=(255, 255, 255), scale=1, bg=None):
    text = str(text).upper()
    cw = 6 * scale
    if bg:
        for j in range(-scale, 8 * scale):
            for i in range(-scale, (len(text) * cw) + scale):
                _put_pixel(buf, w, h, x + i, y + j, bg)
    for idx, ch in enumerate(text):
        glyph = _FONT.get(ch, _FONT["?"])
        ox = x + idx * cw
        for gy, row in enumerate(glyph):
            for gx, bit in enumerate(row):
                if bit == "1":
                    for sy in range(scale):
                        for sx in range(scale):
                            _put_pixel(buf, w, h, ox + gx * scale + sx, y + gy * scale + sy, color)


def _png(width, height, rgb):
    raw = bytearray()
    stride = width * 3
    for y in range(height):
        raw.append(0)  # filter type: none
        raw.extend(rgb[y * stride : (y + 1) * stride])

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", binascii.crc32(tag + data) & 0xFFFFFFFF)
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 6))
        + chunk(b"IEND", b"")
    )


# ---------------------------------------------------------------------------
# Pure-Python PNG decoding. Concat's preview.frame returns base64 PNGs, so
# the whole "watch the timeline" loop needs no ffmpeg CLI at all.
# ---------------------------------------------------------------------------
def png_decode(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    pos, idat, ihdr = 8, [], None
    while pos + 8 <= len(data):
        n = struct.unpack(">I", data[pos : pos + 4])[0]
        tag = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + n]
        pos += 12 + n
        if tag == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif tag == b"IDAT":
            idat.append(body)
        elif tag == b"IEND":
            break
    if not ihdr:
        raise ValueError("PNG has no IHDR")
    w, h, depth, colour, _, _, interlace = ihdr
    if depth != 8 or colour not in (0, 2, 6) or interlace != 0:
        raise ValueError(f"unsupported PNG: depth={depth} colour={colour} interlace={interlace}")
    channels = {0: 1, 2: 3, 6: 4}[colour]
    raw = zlib.decompress(b"".join(idat))
    stride = w * channels
    out = bytearray(h * stride)
    prev = bytearray(stride)
    at = 0
    for y in range(h):
        ft = raw[at]
        at += 1
        line = bytearray(raw[at : at + stride])
        at += stride
        for x in range(stride):
            a = line[x - channels] if x >= channels else 0
            b = prev[x]
            c = prev[x - channels] if x >= channels else 0
            if ft == 1:
                line[x] = (line[x] + a) & 0xFF
            elif ft == 2:
                line[x] = (line[x] + b) & 0xFF
            elif ft == 3:
                line[x] = (line[x] + ((a + b) >> 1)) & 0xFF
            elif ft == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 0xFF
            elif ft != 0:
                raise ValueError(f"unknown PNG filter {ft}")
        out[y * stride : (y + 1) * stride] = line
        prev = line
    rgb = bytearray(w * h * 3)
    for i in range(w * h):
        j = i * channels
        if channels == 1:
            rgb[i * 3 : i * 3 + 3] = bytes((out[j], out[j], out[j]))
        else:
            rgb[i * 3 : i * 3 + 3] = out[j : j + 3]
    return bytes(rgb), w, h


def fit_rgb(rgb, sw, sh, dw, dh):
    """Nearest-neighbour scale into dw x dh, padded black like ffmpeg's pad."""
    scale = min(dw / sw, dh / sh)
    cw, ch = max(1, int(sw * scale)), max(1, int(sh * scale))
    ox, oy = (dw - cw) // 2, (dh - ch) // 2
    out = bytearray(b"\x00" * (dw * dh * 3))
    for y in range(ch):
        sy = min(sh - 1, y * sh // ch)
        row = oy + y
        for x in range(cw):
            sx = min(sw - 1, x * sw // cw)
            src = (sy * sw + sx) * 3
            dst = (row * dw + ox + x) * 3
            out[dst : dst + 3] = rgb[src : src + 3]
    return bytes(out)


# ---------------------------------------------------------------------------
# ffmpeg helpers. Concat links FFmpeg as a library and does NOT ship the
# ffmpeg CLI, so we bootstrap a small static build into the app data dir on
# first use for anything that must decode a video file (rather than frames
# the API already rendered).
# ---------------------------------------------------------------------------
FFMPEG_BUILDS = {
    ("Linux", "x86_64"): "ffmpeg-n8.1.3-9-g29e619e767-linux64-gpl-8.1.tar.xz",
    ("Linux", "aarch64"): "ffmpeg-n8.1.3-9-g29e619e767-linuxarm64-gpl-8.1.tar.xz",
    ("Linux", "arm64"): "ffmpeg-n8.1.3-9-g29e619e767-linuxarm64-gpl-8.1.tar.xz",
}
# BtbN's month-last autobuild of FFmpeg 8.1 - the same immutable tag
# scripts/ci/deps.lock pins the CI libraries from, so the CLI the senses
# bootstrap and the libraries the app links are one build of one source
# somebody verified once, not two builds of two versions nobody compared.
# An autobuild tag never changes under a file, where the old
# johnvansickle "release" pointer was replaced under us as FFmpeg
# released; bumping means changing deps.lock and this table together.
FFMPEG_URL_BASE = (
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/"
    "autobuild-2026-09-30-13-08/"
)

# The digests the bootstrap checks its download against, by asset name.
# Every asset above has one, and the selftest refuses a row without: an
# unpinned download is a binary the senses would execute that nobody
# ever looked at. The digests are the release's own asset digests,
# verified against the downloaded bytes (FUNCUT_FFMPEG_SHA256 still
# names a different one - the form a mirror or a pinned cache manager
# uses - and a mismatch against any digest that IS named is a refusal,
# never "run it anyway").
FFMPEG_SHA256 = {
    "ffmpeg-n8.1.3-9-g29e619e767-linux64-gpl-8.1.tar.xz":
        "97ce978979194b5cf7e06a5e68020dbdaa7a4f3294c5452b6a1bc347100dbb79",
    "ffmpeg-n8.1.3-9-g29e619e767-linuxarm64-gpl-8.1.tar.xz":
        "10523d1e0be6b3ce62a9708cc50815c4b5eb5f36ae147fbe2afeecda6f2d6845",
}


def _app_dir():
    explicit = os.environ.get("FUNCUT_VLM_DIR")
    if explicit:
        return Path(explicit)
    data = os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local" / "share")
    return Path(data) / "app.concat.editor"


def _ensure_ffmpeg(spec):
    """Return (ffmpeg, ffprobe) paths, bootstrapping a static build if needed.

    The binary is NEVER taken from the spec. The spec crosses a trust
    boundary - it is built from an agent's tool arguments - and a caller
    that could name "ffmpeg" could name any executable and have the sense
    layer run it. Only the operator's environment may choose a binary:
    FUNCUT_FFMPEG, the PATH, or the pinned bootstrap download below.
    """
    explicit = os.environ.get("FUNCUT_FFMPEG")
    if explicit and os.path.isfile(explicit) and os.access(explicit, os.X_OK):
        ff = explicit
    else:
        ff = shutil.which("ffmpeg")
    if ff:
        fp = os.path.join(os.path.dirname(ff), "ffprobe")
        return ff, (fp if os.path.isfile(fp) else (shutil.which("ffprobe") or "ffprobe"))
    root = _app_dir() / "ffmpeg"
    for name in ("ffmpeg", "ffmpeg.exe"):
        cand = root / name
        if cand.is_file():
            probe = root / ("ffprobe.exe" if name.endswith(".exe") else "ffprobe")
            return str(cand), str(probe if probe.is_file() else cand)
    if spec.get("autoSetup") is False:
        return "ffmpeg", "ffprobe"
    import platform as _p
    asset = FFMPEG_BUILDS.get((_p.system(), _p.machine()))
    if not asset:
        raise RuntimeError(
            "no ffmpeg CLI on this machine; install one or set FUNCUT_FFMPEG to its path "
            "(timeline previews via preview.frame need no ffmpeg at all)"
        )
    import tarfile
    import urllib.request
    root.mkdir(parents=True, exist_ok=True)
    archive = root / asset
    if not archive.is_file():
        # Download to a .part and rename only once the whole file is here:
        # a half-written tarball left at the final name was reused forever
        # after, and the bootstrap never recovered by itself. The stream
        # is capped - a mirror that never ends must not fill the disk. The
        # pinned x86_64 build is 143.4 MB, so the cap sits just above it
        # and far below anything that would fill a disk.
        MAX_BOOTSTRAP_BYTES = 192 * 1024 * 1024
        part = root / (asset + ".part")
        req = urllib.request.Request(FFMPEG_URL_BASE + asset, headers={"User-Agent": "concat-sense/1.0"})
        with urllib.request.urlopen(req, timeout=60) as r, open(part, "wb") as f:
            total = int(r.headers.get("Content-Length") or 0)
            if total > MAX_BOOTSTRAP_BYTES:
                raise RuntimeError(
                    f"the ffmpeg bootstrap claims {total} bytes; the most it fetches is {MAX_BOOTSTRAP_BYTES}"
                )
            done = 0
            while True:
                buf = r.read(1 << 20)
                if not buf:
                    break
                f.write(buf)
                done += len(buf)
                if done > MAX_BOOTSTRAP_BYTES:
                    raise RuntimeError("the ffmpeg bootstrap passed its size cap without ending")
                if total:
                    print(f"[sense] ffmpeg: {done/1e6:.0f}/{total/1e6:.0f} MB", file=sys.stderr, flush=True)
        # The archive's digest is checked before anything is extracted and
        # executed: the row in FFMPEG_SHA256, or the one the operator
        # named in FUNCUT_FFMPEG_SHA256 (the form a mirror or a pinned
        # cache manager uses). A mirror that serves other bytes than the
        # ones somebody looked at once is refused, and the sense layer
        # falls back to the PATH ffmpeg - never "run it anyway".
        import hashlib
        digest = hashlib.sha256(part.read_bytes()).hexdigest()
        want = FFMPEG_SHA256.get(asset) or os.environ.get("FUNCUT_FFMPEG_SHA256")
        if want and digest != want.lower():
            part.unlink(missing_ok=True)
            raise RuntimeError(
                "the ffmpeg bootstrap does not match its pinned sha256 "
                f"(got {digest}); refusing to run it"
            )
        part.rename(archive)
    with tarfile.open(archive) as t:
        for member in t.getmembers():
            if member.isfile() and os.path.basename(member.name) in ("ffmpeg", "ffprobe"):
                src = t.extractfile(member)
                if src is None:
                    continue
                dest = root / os.path.basename(member.name)
                dest.write_bytes(src.read())
                dest.chmod(dest.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    archive.unlink(missing_ok=True)
    ffmpeg = str(root / "ffmpeg")
    # What was extracted must actually be ffmpeg: a page mistaken for an
    # archive, or a half-written member, stops here and the PATH fallback
    # answers - the binaries are executed only after they say their own
    # name, so the bootstrap never chmods-and-runs bytes it has not
    # checked even once.
    code, out, _ = _run([ffmpeg, "-version"], 20)
    if code != 0 or b"ffmpeg version" not in out:
        for name in ("ffmpeg", "ffprobe"):
            (root / name).unlink(missing_ok=True)
        raise RuntimeError("the ffmpeg bootstrap extracted a binary that is not ffmpeg")
    return ffmpeg, str(root / "ffprobe")


def _tools(spec):
    try:
        return _ensure_ffmpeg(spec)
    except Exception as exc:
        print(f"[sense] ffmpeg bootstrap: {exc}", file=sys.stderr, flush=True)
        return (os.environ.get("FUNCUT_FFMPEG") or shutil.which("ffmpeg") or "ffmpeg",
                shutil.which("ffprobe") or "ffprobe")


def _run(cmd, timeout=45):
    try:
        p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        return p.returncode, p.stdout, p.stderr
    except (OSError, subprocess.TimeoutExpired) as exc:
        return -1, b"", str(exc).encode()


def probe_duration(ffprobe, path):
    rc, out, _ = _run([ffprobe, "-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", path], 20)
    try:
        return float(out.decode().strip())
    except Exception:
        return 0.0


def probe_dimensions(ffprobe, path):
    """The file's own pixel shape, (width, height), or None.

    A contact sheet that does not know its source's shape pads every
    frame into a fixed 16:9 tile - and a vertical cut then reads as
    pillarboxed by the very metrics the sheet exists to feed.
    """
    rc, out, _ = _run(
        [ffprobe, "-v", "error", "-select_streams", "v:0",
         "-show_entries", "stream=width,height", "-of", "csv=p=0", path], 20)
    try:
        parts = out.decode().strip().split(",")
        w, h = int(parts[0]), int(parts[1])
        if w > 0 and h > 0:
            return w, h
    except Exception:
        pass
    return None


def extract_frame(ff, path, at, w, h, cover=False):
    """Decode one RGB frame into exactly w*h*3 bytes.

    The default letterboxes, which keeps the whole frame for a contact
    sheet. A model's own image processor usually wants the short edge
    scaled and the centre cropped instead - `cover` is that crop, so a
    letterbox's black bars never become the pixels CLIP judges.
    """
    if cover:
        vf = f"scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1"
    else:
        vf = (
            f"scale={w}:{h}:force_original_aspect_ratio=decrease,"
            f"pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1"
        )
    cmd = [ff, "-v", "error", "-ss", f"{max(0.0, float(at)):.3f}", "-i", path,
           "-frames:v", "1", "-vf", vf, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    rc, out, err = _run(cmd)
    want = w * h * 3
    if rc != 0 or len(out) < want:
        # Some inputs ignore -ss before -i (e.g. single images); retry output seek.
        cmd = [ff, "-v", "error", "-i", path, "-ss", f"{max(0.0, float(at)):.3f}",
               "-frames:v", "1", "-vf", vf, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
        rc, out, err = _run(cmd)
    if len(out) < want:
        # A still image or a one-frame video decodes nothing at any seek
        # past zero - both seek forms answer with an empty packet - so the
        # last resort drops the seek and takes the one frame there is.
        # Without it, a clip shorter than the default `at` of 1 s fails a
        # whole contact sheet, and every still image does too.
        cmd = [ff, "-v", "error", "-i", path,
               "-frames:v", "1", "-vf", vf, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
        rc, out, err = _run(cmd)
    if len(out) < want:
        return None, (err.decode("utf-8", "replace") or "short frame").strip()[:200]
    return bytes(out[:want]), None


def _parse_ebur128(text):
    """The integrated figures out of an ebur128 run's stderr.

    Only the final Summary block carries them. Reading the last occurrence
    matters: the per-frame lines were silenced, but older FFmpeg builds
    ignore framelog and print I: on every frame.
    """
    summary = text[text.rfind("Summary:"):] if "Summary:" in text else text

    def grab(pattern):
        m = re.findall(pattern, summary)
        try:
            return float(m[-1])
        except (ValueError, IndexError):
            return None

    return (
        grab(r"I:\s*(-?[\d.]+)\s*LUFS"),
        grab(r"LRA:\s*(-?[\d.]+)\s*LU"),
        grab(r"Peak:\s*(-?[\d.]+)\s*dBFS"),
    )


def loudness(ff, path, target_lufs=-14.0, target_peak=-1.0):
    """Measure the exported mix with FFmpeg's EBU R128 / true-peak meter.

    A plan's loudness target is a wish; this is the measurement. Short-form
    platforms sit near -14 LUFS integrated with a true peak under -1 dBTP;
    broadcast EBU R128 is -23 LUFS. The caller picks `targetLufs`.
    """
    cmd = [
        ff, "-hide_banner", "-nostats", "-i", path,
        "-filter_complex", "ebur128=peak=true:framelog=quiet",
        "-f", "null", "-",
    ]
    rc, _, err = _run(cmd, 240)
    text = err.decode("utf-8", "replace")
    integrated, lra, true_peak = _parse_ebur128(text)
    if integrated is None:
        return None
    out = {
        "integratedLufs": integrated,
        "truePeakDbtp": true_peak,
        "loudnessRangeLu": lra,
        "targetLufs": target_lufs,
        "targetTruePeakDbtp": target_peak,
        "lufsError": round(integrated - target_lufs, 2),
    }
    notes = []
    if abs(out["lufsError"]) > 3.0:
        notes.append(
            f"Integrated loudness is {integrated:.1f} LUFS, {abs(out['lufsError']):.1f} LU "
            f"from the {target_lufs:.0f} LUFS platform target; normalise the mix before export."
        )
    if true_peak is not None and true_peak > target_peak:
        notes.append(f"True peak {true_peak:.1f} dBTP exceeds the {target_peak:.0f} dBTP ceiling; add a limiter.")
    if lra is not None and lra > 12.0:
        notes.append(f"Loudness range {lra:.1f} LU is very wide; quiet lines will be hard to hear on a phone.")
    out["notes"] = notes
    # The target is met only where both halves were measured: an
    # unmeasured true peak (a parse failure, a stream the reader could
    # not open) is not a pass - a mix that never showed its peak could
    # be clipping, and the gate that reads this boolean would wave it
    # through. The loudness band is 3 LU around the platform target.
    out["platformTargetMet"] = (
        abs(out["lufsError"]) <= 3.0
        and true_peak is not None
        and true_peak <= target_peak
    )
    if true_peak is None:
        out["notes"].append(
            "True peak could not be measured; the platform target is not proven met."
        )
    return out


def _pick_cuts(candidates, duration, wanted, min_gap):
    """Spread `wanted` cuts over the WHOLE piece.

    Picking the globally strongest onsets first clustered every cut into
    one loud chorus and left the opening untouched - the opposite of what
    an editor needs. One cut per equal span of the piece, each on that
    span's strongest onset, then a strongest-first sweep only when half
    the request could not be placed.
    """
    span = duration / wanted
    chosen: list[float] = []
    for bucket in range(wanted):
        lo, hi = bucket * span, (bucket + 1) * span
        pool = [(strength, at) for strength, at in candidates if lo <= at < hi]
        if not pool:
            continue
        strength, at = max(pool, key=lambda pair: pair[0])
        if all(abs(at - other) >= min_gap for other in chosen):
            chosen.append(at)
    if len(chosen) < wanted // 2:
        for strength, at in sorted(candidates, key=lambda pair: -pair[0]):
            if all(abs(at - other) >= min_gap for other in chosen):
                chosen.append(at)
            if len(chosen) >= wanted:
                break
    chosen.sort()
    return chosen


def _onset_curve(energies):
    """The positive short-time energy derivative, as an onset function.

    The first window has no predecessor: the wrap-around subtraction a
    plain `energies[i] - energies[i - 1]` computes at i == 0 reads the
    LAST window (Python's negative index), so any piece that ended louder
    than it began opened with a phantom onset at t=0 - which then shifted
    the threshold, the autocorrelation and the first suggested cut.
    """
    if not energies:
        return []
    onset = [0.0]
    for i in range(1, len(energies)):
        onset.append(max(0.0, energies[i] - energies[i - 1]))
    return onset


def rhythm(ff, path, cuts=12, min_gap=0.35, bpm_hint=None):
    """Beat grid and suggested cut times from the soundtrack, pure stdlib.

    analyze_beats already exists but needs librosa/OpenCV Python extras.
    This is the no-install path: decode mono PCM with ffmpeg, take the
    positive short-time energy derivative as an onset function, find the
    dominant pulse by autocorrelation, then place the requested number of
    cuts on strong onsets that are at least `min_gap` apart. It is an
    honest approximation, not a claim of librosa-grade beat tracking.
    """
    rate = 8000
    cmd = [ff, "-v", "error", "-i", path, "-vn", "-ac", "1", "-ar", str(rate),
           "-f", "s16le", "-acodec", "pcm_s16le", "-"]
    rc, out, _ = _run(cmd, 120)
    n = len(out) // 2
    if rc != 0 or n < rate // 2:
        return None
    vals = struct.unpack("<%dh" % n, out[: n * 2])
    hop, win = 400, 800  # 50 ms hop, 100 ms window at 8 kHz
    energies = []
    for start in range(0, n - win, hop):
        block = vals[start : start + win]
        # RMS with a DC-free approximation; a kick reads as a sharp rise.
        mean = sum(block) / win
        energies.append(math.sqrt(sum((v - mean) ** 2 for v in block) / win) / 32768.0)
    if len(energies) < 8:
        return None
    peak = max(energies) or 1e-9
    energies = [e / peak for e in energies]
    onset = _onset_curve(energies)
    mean = sum(onset) / len(onset)
    var = sum((v - mean) ** 2 for v in onset) / len(onset)
    threshold = mean + 0.6 * math.sqrt(var)

    # Autocorrelation over 30-200 BPM -> lag 6..40 frames of 50 ms (lag 40
    # is 2 s a beat, so the window reaches a slow 30 BPM, not 60).
    def pulse_at(lag):
        return sum(onset[i] * onset[i - lag] for i in range(lag, len(onset)))
    best_lag, best_score = 0, -1.0
    for lag in range(6, min(41, len(onset) // 3)):
        score = pulse_at(lag)
        if score > best_score:
            best_lag, best_score = lag, score
    if bpm_hint:
        try:
            lag = round(60.0 / float(bpm_hint) / (hop / rate))
            if 3 <= lag < len(onset) // 3:
                best_lag = lag
        except (TypeError, ValueError, ZeroDivisionError):
            pass
    bpm = round(60.0 / (best_lag * hop / rate), 1) if best_lag else None

    # Local maxima of the onset function, strongest first.
    candidates = []
    for i in range(1, len(onset) - 1):
        if onset[i] >= onset[i - 1] and onset[i] > onset[i + 1] and onset[i] > threshold:
            candidates.append((onset[i], i * hop / rate))
    duration = n / rate
    chosen = _pick_cuts(candidates, duration, max(1, min(64, int(cuts))), min_gap)
    out = {
        "bpm": bpm,
        "bpmSource": "autocorrelation of the energy-onset function (50 ms hops)",
        "durationSeconds": round(duration, 2),
        "onsetCount": len(candidates),
        "cutTimes": [round(t, 3) for t in chosen],
        "energy": [round(e, 3) for e in energies[:: max(1, len(energies) // 96)]],
        "minGapSeconds": min_gap,
    }
    notes = []
    if not chosen:
        notes.append("No clear onsets found; the track may be ambient. Cut on narrative beats instead of a grid.")
    elif len(chosen) < max(1, int(cuts)) // 2:
        notes.append(f"Only {len(chosen)} strong onsets; do not invent the rest. Fewer, meaningful cuts beat filler cuts.")
    if bpm:
        notes.append(f"Estimated {bpm} BPM. Align section changes and entrances to this pulse, but keep some cuts off-beat for surprise.")
    out["notes"] = notes
    return out


def audio_envelope(ff, path, buckets=48):
    """Low-rate mono PCM energy envelope; works without scipy/numpy."""
    rate = 8000
    cmd = [ff, "-v", "error", "-i", path, "-vn", "-ac", "1", "-ar", str(rate),
           "-f", "s16le", "-acodec", "pcm_s16le", "-"]
    rc, out, err = _run(cmd, 90)
    if rc != 0 or len(out) < 2:
        return None
    n = len(out) // 2
    vals = struct.unpack("<%dh" % n, out[: n * 2])
    if not vals:
        return None
    step = max(1, n // buckets)
    env = []
    for start in range(0, n, step):
        block = vals[start : start + step]
        if not block:
            break
        env.append(math.sqrt(sum((v / 32768.0) ** 2 for v in block) / len(block)))
    peak = max(env) or 1e-6
    return [round(v / peak, 4) for v in env]


# ---------------------------------------------------------------------------
# Pixel metrics
# ---------------------------------------------------------------------------
def _luma_grid(rgb, w, h, gw=32, gh=18):
    grid = []
    for gy in range(gh):
        row = []
        y = min(h - 1, int((gy + 0.5) * h / gh))
        for gx in range(gw):
            x = min(w - 1, int((gx + 0.5) * w / gw))
            i = (y * w + x) * 3
            r, g, b = rgb[i], rgb[i + 1], rgb[i + 2]
            row.append(0.2126 * r + 0.7152 * g + 0.0722 * b)
        grid.append(row)
    return grid


def tile_metrics(rgb, w, h, gw=32, gh=18):
    """Cheap but real measurements: exposure, contrast, detail, bars, crop hint, hash."""
    g = _luma_grid(rgb, w, h, gw, gh)
    flat = [v for row in g for v in row]
    n = len(flat)
    mean = sum(flat) / n
    var = sum((v - mean) ** 2 for v in flat) / n
    std = math.sqrt(var)
    edge = 0.0
    for y in range(gh):
        for x in range(1, gw):
            edge += abs(g[y][x] - g[y][x - 1])
    for x in range(gw):
        for y in range(1, gh):
            edge += abs(g[y][x] - g[y - 1][x])
    edge /= (gh * (gw - 1) + gw * (gh - 1))
    black = sum(1 for v in flat if v < 14) / n
    blown = sum(1 for v in flat if v > 245) / n

    # Uniform dark bands along the borders -> letterbox / pillarbox.
    def band(arr):
        b = sum(1 for v in arr if v < 20) / max(1, len(arr))
        return b
    top = band(g[0] + g[1])
    bot = band(g[-1] + g[-2])
    left = band([r[0] for r in g] + [r[1] for r in g])
    right = band([r[-1] for r in g] + [r[-2] for r in g])
    bar_ratio = max(min(top, bot), min(left, right))

    # Energy centroid -> where the subject actually is, so a 9:16 crop can
    # follow it instead of blindly taking the centre column.
    weights = []
    for y in range(gh):
        for x in range(gw):
            d = max(0.0, abs(g[y][x] - mean) - 6.0)
            weights.append((x, y, d))
    tw = sum(d for _, _, d in weights) or 1.0
    cx = sum(x * d for x, _, d in weights) / tw / (gw - 1)
    cy = sum(y * d for _, y, d in weights) / tw / (gh - 1)

    # Colour, not just light: a frame with contrast but no chroma reads
    # as grey mush. Mean HSV-style saturation over the same grid the luma
    # came from: (max-min)/max per cell, 0 for black cells. (rr/gg/bb:
    # `g` is the luma grid the dHash below still needs.) The same pass
    # accumulates the red and blue means, so the tile also carries a
    # warmth reading - the -1 cool through +1 warm bias the continuity
    # gate's colour-jump rule is written on, measured from the pixels
    # instead of guessed from a library tag.
    sat_total = 0.0
    r_total = 0.0
    b_total = 0.0
    for gy in range(gh):
        y = min(h - 1, int((gy + 0.5) * h / gh))
        for gx in range(gw):
            x = min(w - 1, int((gx + 0.5) * w / gw))
            i = (y * w + x) * 3
            rr, gg, bb = rgb[i], rgb[i + 1], rgb[i + 2]
            mx, mn = max(rr, gg, bb), min(rr, gg, bb)
            sat_total += (mx - mn) / mx if mx > 0 else 0.0
            r_total += rr
            b_total += bb
    saturation = sat_total / (gw * gh)
    warmth = max(-1.0, min(1.0, ((r_total - b_total) / (gw * gh)) / 255.0))

    # 64-bit dHash sampled across the WHOLE frame: 8 rows x 8 horizontal
    # comparisons, evenly strided over the luma grid. The old loop broke
    # at 64 bits barely two rows in, so two frames that differed only
    # below the top border hashed identical - duplicate detection was
    # blind to roughly the lower 90% of every frame.
    bits = 0
    for j in range(8):
        y = (j * gh) // 8
        for i in range(8):
            x = (i * (gw - 1)) // 8
            bits = (bits << 1) | (1 if g[y][x] > g[y][x + 1] else 0)

    # The content's own box: the largest rectangle of non-black pixels.
    # A fit's padding - pillarbox bars a landscape source shows on a
    # vertical tile, letterbox bands the other way - is geometry the
    # placement's own `frameClip fill` crops away before any viewer sees
    # it, so the floors that judge the CLIP should read the content's
    # own share, not the padding's. The box is the rows and columns
    # that carry more than a twentieth non-black pixels; a tile that is
    # all padding (a fade-in's first frame) collapses to the frame and
    # answers its own honest numbers.
    content_black, content_bars = black, bar_ratio
    try:
        row_live = [sum(1 for x in range(gw) if g[y][x] >= 20) for y in range(gh)]
        col_live = [sum(1 for y in range(gh) if g[y][x] >= 20) for x in range(gw)]
        live_rows = [y for y, n in enumerate(row_live) if n * 20 > gw]
        live_cols = [x for x, n in enumerate(col_live) if n * 20 > gh]
        if live_rows and live_cols:
            y0, y1 = live_rows[0], live_rows[-1] + 1
            x0, x1 = live_cols[0], live_cols[-1] + 1
            bh_, bw_ = y1 - y0, x1 - x0
            inner = [g[y][x] for y in range(y0, y1) for x in range(x0, x1)]
            content_black = sum(1 for v in inner if v < 14) / len(inner)
            top = sum(1 for x in range(x0, x1) if g[y0][x] < 20) / bw_
            bot = sum(1 for x in range(x0, x1) if g[y1 - 1][x] < 20) / bw_
            left = sum(1 for y in range(y0, y1) if g[y][x0] < 20) / bh_
            right = sum(1 for y in range(y0, y1) if g[y][x1 - 1] < 20) / bh_
            content_bars = max(min(top, bot), min(left, right))
    except Exception:
        pass

    return {
        "luma": round(mean, 1),
        "contrast": round(std, 1),
        "detail": round(edge, 2),
        "blackFraction": round(black, 3),
        "blownFraction": round(blown, 3),
        "barRatio": round(bar_ratio, 3),
        "contentBlackFraction": round(content_black, 3),
        "contentBarRatio": round(content_bars, 3),
        "saturation": round(saturation, 3),
        "warmth": round(warmth, 3),
        "cropHint": {
            "x": round(max(-1.0, min(1.0, (cx - 0.5) * 2)), 2),
            "y": round(max(-1.0, min(1.0, (cy - 0.5) * 2)), 2),
        },
        "hash": "%016x" % bits,
    }


def _hamming(a, b):
    try:
        return bin(int(a, 16) ^ int(b, 16)).count("1")
    except Exception:
        return 64


def _fmt_time(t):
    t = max(0.0, float(t))
    minutes, seconds = divmod(t, 60.0)
    if seconds >= 59.95:
        # 59.97 formats as "60.0", borrowing from the minute instead of
        # printing a timestamp no clock ever shows.
        minutes, seconds = minutes + 1.0, 0.0
    return f"{int(minutes):02d}:{seconds:04.1f}"


def build_sheet(spec):
    cols = max(1, min(6, int(spec.get("cols", 4))))
    sources = list(spec.get("sources") or [])
    errors = []
    # The reel's own length, for the craft fixes that scale by it: the
    # probed duration when a path is sampled, the last sample's moment
    # when the caller brought the frames.
    span_seconds = None

    # Only reach for ffmpeg when at least one source really is a media file.
    # Timeline previews arrive as base64 PNGs and need no decoder at all.
    needs_ffmpeg = (
        bool(spec.get("path")) or bool(spec.get("paths")) or bool(spec.get("audio"))
        or any(s.get("pngB64") is None for s in sources)
    )
    ff, fp = _tools(spec) if needs_ffmpeg else ("", "")

    probe_failed = False
    if spec.get("path") and not sources:
        path = spec["path"]
        samples = max(2, min(24, int(spec.get("samples", 12))))
        duration = probe_duration(fp, path)
        if duration <= 0:
            # The fallback still samples SOMETHING - but the whole-file
            # arc an agent believes it watched is not what it got, so the
            # sheet has to say so instead of presenting the first few
            # seconds as the whole cut.
            probe_failed = True
            duration = max(1.0, samples * 0.5)
        span_seconds = duration
        sources = [
            {"path": path, "at": round(duration * (i + 0.5) / samples, 3),
             "label": f"{i + 1:02d} {_fmt_time(duration * (i + 0.5) / samples)}"}
            for i in range(samples)
        ]
    elif spec.get("paths") and not sources:
        sources = [{"path": p, "at": float(spec.get("at", 1.0)), "label": str(i + 1)}
                   for i, p in enumerate(spec["paths"])]

    sources = sources[:24]
    if not sources:
        return {"ok": False, "error": "sheet requires sources[], paths[] or path+samples"}

    # The tile's shape: the caller's when they named both sides, and the
    # source's own when they did not. A fixed 16:9 tile letterboxes every
    # other aspect in black, and the sheet's own metrics then read the
    # padding as baked-in bars - a clean vertical cut scored as
    # pillarboxed, hook and shot axes both, on the format the feature
    # exists to edit. The first media file speaks for the sheet; a
    # timeline preview's own PNG speaks the same way.
    tw = max(64, min(480, int(spec.get("tileWidth", 320))))
    if spec.get("tileHeight") is not None:
        th = max(48, min(360, int(spec["tileHeight"])))
    else:
        dims = None
        for s in sources:
            if s.get("path") and os.path.isfile(s["path"]):
                dims = probe_dimensions(fp, s["path"])
                if dims:
                    break
        if not dims:
            for s in sources:
                if s.get("pngB64"):
                    try:
                        _, sw, sh = png_decode(base64.b64decode(s["pngB64"]))
                        if sw > 0 and sh > 0:
                            dims = (sw, sh)
                            break
                    except Exception:
                        pass
        if dims:
            w, h = dims
            if w >= h:
                th = max(48, min(360, round(tw * h / w)))
            else:
                # Portrait: the tile's long side is its height, anchored
                # where the landscape tile's width sits.
                long_side = max(48, min(360, tw))
                tw = max(64, min(480, round(long_side * w / h)))
                th = long_side
        else:
            th = 180

    frames, metas = [], []
    for i, s in enumerate(sources):
        if s.get("pngB64"):
            try:
                raw, sw, sh = png_decode(base64.b64decode(s["pngB64"]))
                rgb = fit_rgb(raw, sw, sh, tw, th)
            except Exception as exc:
                errors.append(f"source {i}: png decode: {exc}")
                continue
        else:
            path = s.get("path")
            if not path or not os.path.isfile(path):
                errors.append(f"source {i}: file not found: {path}")
                continue
            rgb, err = extract_frame(ff, path, s.get("at", 0.5), tw, th)
            if rgb is None:
                errors.append(f"source {i}: {err}")
                continue
        frames.append(rgb)
        m = tile_metrics(rgb, tw, th)
        # The index is the SOURCE's position, not the count of frames
        # decoded so far: the caller merges per-candidate metadata (ids,
        # captions, scores) back onto tiles by it, and one failed fetch
        # mid-list used to shift every caption after it onto the wrong
        # tile - which the ranker then judged against the wrong words.
        m.update({
            "index": i,
            "path": s.get("path"),
            "at": round(float(s.get("at", 0.5)), 3),
            "label": s.get("label") or str(i + 1),
        })
        metas.append(m)

    if not frames:
        return {"ok": False, "error": "no frames decoded", "errors": errors[:8]}

    rows = math.ceil(len(frames) / cols)
    bw, bh = 2, 2
    W = cols * tw + (cols + 1) * bw
    H = rows * th + (rows + 1) * bh
    buf = bytearray(b"\x18\x18\x1e" * (W * H))
    for idx, rgb in enumerate(frames):
        r, c = divmod(idx, cols)
        ox, oy = bw + c * (tw + bw), bh + r * (th + bh)
        for y in range(th):
            start = (oy + y) * W * 3 + ox * 3
            buf[start : start + tw * 3] = rgb[y * tw * 3 : (y + 1) * tw * 3]
        m = metas[idx]
        label = f"{m['index'] + 1:02d} {m['label']}"
        flags = []
        if m["barRatio"] > 0.6:
            flags.append("BARS")
        if m["blackFraction"] > 0.55:
            flags.append("BLACK")
        if m["contrast"] < 18:
            flags.append("FLAT")
        if flags:
            label = label + " " + "/".join(flags)
        _draw_text(buf, W, H, ox + 6, oy + 6, label[:34], (255, 255, 255), 2, (10, 10, 14))

    png = _png(W, H, bytes(buf))
    out_path = spec.get("out")
    if out_path:
        try:
            Path(out_path).parent.mkdir(parents=True, exist_ok=True)
            Path(out_path).write_bytes(png)
        except Exception as exc:
            errors.append(f"write png: {exc}")

    # Cross-frame analysis: duplicates, static runs, cut energy.
    seen = {}
    for m in metas:
        match = None
        for h, members in seen.items():
            if _hamming(m["hash"], h) <= 6:
                match = members
                break
        if match is not None:
            m["duplicateOf"] = match[0]
            match.append(m["index"])
        else:
            seen[m["hash"]] = [m["index"]]
    diffs = []
    for a, b in zip(metas, metas[1:]):
        dm = abs(a["luma"] - b["luma"]) / 25.0 + abs(a["detail"] - b["detail"]) / 8.0
        dm += _hamming(a["hash"], b["hash"]) / 24.0
        diffs.append(round(min(4.0, dm), 3))
        b["cutEnergy"] = diffs[-1]

    notes = []
    if probe_failed:
        notes.append(
            f"The duration probe failed, so these {len(metas)} samples cover only the "
            f"first {duration:.1f} s of the file, NOT the whole cut. Fix the probe (a "
            "corrupt header, a missing ffprobe) or sample explicit times[] before "
            "treating this sheet as the whole piece."
        )
    black_shots = [m["index"] for m in metas if m["blackFraction"] > 0.55]
    bars = [m["index"] for m in metas if m["barRatio"] > 0.6]
    flat = [m["index"] for m in metas if m["contrast"] < 18]
    blown = [m["index"] for m in metas if m.get("blownFraction", 0) > 0.3]
    dups = [m["index"] for m in metas if "duplicateOf" in m]
    static = [i for i, d in enumerate(diffs) if d < 0.45]
    if black_shots:
        notes.append(f"Near-black frames at samples {black_shots}. Trim them or add a visual beat.")
    if bars:
        notes.append(f"Letterbox/pillarbox bars at samples {bars}. Reframe with clip_transform or pick a different clip.")
    if flat:
        notes.append(f"Very low contrast at samples {flat}. These read as dead air; add motion or a new shot.")
    if blown:
        notes.append(f"Overexposed (blown-out) samples {blown}. Clipped highlights cannot be recovered in the edit; pick better-exposed takes.")
    if dups:
        notes.append(f"Visually duplicated samples {dups}. Consecutive near-identical shots feel like a slideshow.")
    if len(static) >= max(3, len(diffs) // 2):
        notes.append(f"{len(static)}/{len(diffs)} sample transitions are near-static. Add entrances, push-ins, or new shots.")
    if len(metas) >= 3 and len(set(m["hash"] for m in metas)) <= max(2, len(metas) // 4):
        notes.append("The whole sequence is built from very few distinct images. Source more varied B-roll.")
    mean_sat = round(sum(m.get("saturation", 0.0) for m in metas) / max(1, len(metas)), 3)
    if mean_sat < 0.05:
        notes.append(
            f"Mean colour saturation is {mean_sat}: near zero across every sample. If the grade is not "
            "deliberately monochrome, the piece reads grey; add colour contrast between sections."
        )

    audio = None
    if spec.get("audio") and spec.get("path"):
        env = audio_envelope(ff, spec["path"])
        if env:
            silence = [i for i, v in enumerate(env) if v < 0.06]
            audio = {
                "envelope": env,
                "mean": round(sum(env) / len(env), 3),
                "dynamicRange": round(max(env) - min(env), 3),
                "silenceFraction": round(len(silence) / len(env), 3),
            }
            if audio["silenceFraction"] > 0.25:
                notes.append(f"{int(audio['silenceFraction'] * 100)}% of the soundtrack is near-silence. Fix the mix or add a music bed.")
            if audio["dynamicRange"] < 0.25:
                notes.append("Soundtrack energy is flat. Use beat-aligned cuts or ducking under the voice.")
            measured = loudness(
                ff, spec["path"],
                float(spec.get("targetLufs", -14.0)),
                float(spec.get("targetTruePeakDbtp", -1.0)),
            )
            if measured:
                audio["loudness"] = measured
                notes.extend(measured.get("notes") or [])
            else:
                notes.append("Integrated loudness could not be measured; do not claim LUFS or true-peak compliance.")

    craft = {
        "samples": len(metas),
        "distinctShots": len(set(m["hash"] for m in metas)),
        "blackFrames": len(black_shots),
        "letterboxedFrames": len(bars),
        "flatFrames": len(flat),
        "overexposedFrames": len(blown),
        "duplicateFrames": len(dups),
        "staticTransitions": len(static),
        "meanCutEnergy": round(sum(diffs) / len(diffs), 3) if diffs else 0.0,
        "meanSaturation": mean_sat,
        # The reel's own length: the heuristic's frame-count fixes scale
        # by it, and without it they trimmed a 90 s reel as though it
        # were the hardcoded 30 s.
        "durationSeconds": round(
            span_seconds if span_seconds is not None
            else (max((m["at"] for m in metas), default=0.0)), 2),
    }
    return {
        "ok": True,
        "pngB64": base64.b64encode(png).decode(),
        "pngPath": out_path,
        "mimeType": "image/png",
        "width": W,
        "height": H,
        "path": out_path,
        "tiles": metas,
        "craft": craft,
        "audio": audio,
        "notes": notes,
        "errors": errors[:8],
    }


# ---------------------------------------------------------------------------
# Multi-frame subject tracking: the crop path an H->V reframe is cut by
# ---------------------------------------------------------------------------

def _median(values):
    ordered = sorted(values)
    n = len(ordered)
    if n == 0:
        return 0.0
    mid = n // 2
    return ordered[mid] if n % 2 else (ordered[mid - 1] + ordered[mid]) / 2.0


def track(spec):
    """Where the subject is, frame after frame - the path a 9:16 crop follows.

    `cropHint` answers "where is the subject" for ONE frame; a vertical edit
    is seconds long and the subject moves. This samples frames across the
    clip and finds the subject in each, then turns the answers into a crop
    path the editor can actually key:

    - The subject's weight in a tile is how far the tile stands out from
      its own frame (deviation from the frame's median luma, the same
      honest measure the single-frame hint uses) PLUS half of how far it
      stands out from the TEMPORAL median of the same tile across every
      sampled frame - so a static background cancels to zero and a moving
      subject dominates, while a standing-out still subject still reads.
    - Confidence is how concentrated the weight is (the top eighth of the
      tiles' share of the total). A flat frame, a letterboxed stretch, a
      subject too small to name: confidence falls under the floor and the
      frame is "lost".
    - A lost frame HOLDS the last known position - through occlusion, and
      through the subject leaving the frame - rather than snapping to the
      centre; the crop camera does not flinch.
    - Before the first confident frame the path sits at the centre, so a
      subject that enters late is entered upon, not teleported to.
    - The smoothed path is reduced to keyframes at the instants it actually
      moves (plus the first and the last), rounded to what clip_transform
      takes.

    Spec: `sources` (as build_sheet takes: [{pngB64 | path, at}]), or
    `path` with `from`/`to`/`samples`/`times` (a span defaults to the whole
    probed duration, 12 samples by default, 24 at most). Optional:
    minConfidence (0.18), grid width/height (32/18).
    """
    gw = max(8, min(64, int(spec.get("gridWidth", 32))))
    gh = max(8, min(48, int(spec.get("gridHeight", 18))))
    min_confidence = max(0.05, min(0.9, float(spec.get("minConfidence", 0.18))))
    sources = list(spec.get("sources") or [])
    errors = []

    # A span of one file: sample it across `from`..`to` (the probed
    # duration by default), `samples` frames or explicit `times`.
    if spec.get("path") and not sources:
        path = spec["path"]
        needs_ffmpeg = True
        ff, fp = _tools(spec)
        duration = probe_duration(fp, path)
        if duration <= 0:
            return {"ok": False, "error": f"could not probe the duration of {path}"}
        start = max(0.0, float(spec.get("from", 0.0)))
        end = min(duration, float(spec.get("to", duration)))
        if end <= start:
            end = duration
        if spec.get("times"):
            times = [max(start, min(end, float(t))) for t in spec["times"]]
        else:
            samples = max(3, min(24, int(spec.get("samples", 12))))
            times = [start + (end - start) * (i + 0.5) / samples for i in range(samples)]
        sources = [{"path": path, "at": t} for t in times]
    else:
        needs_ffmpeg = any(s.get("pngB64") is None for s in sources)
        ff, fp = _tools(spec) if needs_ffmpeg else ("", "")

    sources = sources[:24]
    if len(sources) < 2:
        return {"ok": False, "error": "track needs a path to sample or at least two sources"}

    # Decode every frame and keep its luma grid: the temporal median is
    # taken over the grids, so all frames must be in hand first.
    grids = []
    ats = []
    for i, s in enumerate(sources):
        if s.get("pngB64"):
            try:
                raw, sw, sh = png_decode(base64.b64decode(s["pngB64"]))
                rgb = fit_rgb(raw, sw, sh, 160, 90)
            except Exception as exc:
                errors.append(f"source {i}: png decode: {exc}")
                continue
        else:
            p = s.get("path")
            if not p or not os.path.isfile(p):
                errors.append(f"source {i}: file not found: {p}")
                continue
            rgb, err = extract_frame(ff, p, s.get("at", 0.0), 160, 90)
            if rgb is None:
                errors.append(f"source {i}: {err}")
                continue
        grids.append(_luma_grid(rgb, 160, 90, gw, gh))
        ats.append(float(s.get("at", 0.0)))
    if len(grids) < 2:
        return {"ok": False, "error": "fewer than two frames decoded", "errors": errors[:8]}

    # The temporal median of each tile: what the pixel has been across the
    # whole span, which a moving subject is not.
    tiles = len(grids)
    temporal = [
        _median([grids[f][y][x] for f in range(tiles)])
        for y in range(gh)
        for x in range(gw)
    ]

    raw_path = []
    for f in range(tiles):
        flat = [v for row in grids[f] for v in row]
        frame_median = _median(flat)
        weights = []
        total = 0.0
        for y in range(gh):
            for x in range(gw):
                here = grids[f][y][x]
                from_frame = max(0.0, abs(here - frame_median) - 6.0)
                from_time = max(0.0, abs(here - temporal[y * gw + x]) - 6.0)
                w = from_frame + 0.5 * from_time
                weights.append((x, y, w))
                total += w
        if total < 1e-6:
            raw_path.append({"at": ats[f], "x": None, "y": None, "confidence": 0.0})
            continue
        top = sorted((w for _, _, w in weights), reverse=True)
        share = sum(top[: max(1, len(top) // 8)]) / total
        confidence = min(1.0, share * 2.0)
        tw = total
        cx = sum(x * w for x, _, w in weights) / tw / (gw - 1)
        cy = sum(y * w for _, y, w in weights) / tw / (gh - 1)
        raw_path.append({
            "at": ats[f],
            "x": round(max(-1.0, min(1.0, (cx - 0.5) * 2)), 3),
            "y": round(max(-1.0, min(1.0, (cy - 0.5) * 2)), 3),
            "confidence": round(confidence, 3),
        })

    # The smoothed path: hold the last confident position through a lost
    # frame, exponential smoothing over the confident ones, centre before
    # the first confident one.
    smoothed = []
    held = (0.0, 0.0)
    seen = False
    alpha = 0.55
    for sample in raw_path:
        if sample["x"] is None or sample["confidence"] < min_confidence:
            smoothed.append({"at": sample["at"], "x": held[0], "y": held[1],
                             "confidence": sample["confidence"], "held": seen})
            continue
        if not seen:
            held = (sample["x"], sample["y"])
            seen = True
        else:
            held = (held[0] + alpha * (sample["x"] - held[0]),
                    held[1] + alpha * (sample["y"] - held[1]))
        smoothed.append({"at": sample["at"], "x": round(held[0], 3), "y": round(held[1], 3),
                         "confidence": sample["confidence"], "held": False})

    # Keyframes: the first, the last, and every turn of more than 0.08 -
    # the crop camera cuts its moves, it does not key every sample.
    keys = []
    for sample in smoothed:
        if not keys or abs(sample["x"] - keys[-1]["x"]) > 0.08 or abs(sample["y"] - keys[-1]["y"]) > 0.08:
            keys.append({"at": sample["at"], "x": sample["x"], "y": sample["y"]})
    last = smoothed[-1]
    if not keys or keys[-1]["at"] != last["at"]:
        keys.append({"at": last["at"], "x": last["x"], "y": last["y"]})

    moved = any(abs(s["x"] - smoothed[0]["x"]) > 0.08 or abs(s["y"] - smoothed[0]["y"]) > 0.08
                for s in smoothed)
    return {
        "ok": True,
        "frames": len(smoothed),
        "span": [round(min(ats), 3), round(max(ats), 3)],
        "path": smoothed,
        "keyframes": keys[:12],
        "moved": moved,
        "notes": (
            ["the subject's position is a cropHint in -1..1; keyframes are "
             "the smoothed path's turns, ready for the aspect's offsets"]
            + (["the subject moved enough to key; a static subject needs no path"]
               if not moved else [])
            + errors[:4]
        ),
    }


# ---------------------------------------------------------------------------
# Craft critique
# ---------------------------------------------------------------------------
AXES = ["hook", "story", "rhythm", "shotChoice", "design", "sound"]


def _clamp(v):
    try:
        return max(0.0, min(10.0, float(v)))
    except Exception:
        return 5.0


def _num(v, default=0.0):
    """A number out of a caller-supplied JSON field, or the default: a
    field that is null, a string, or anything else is the default rather
    than a crash - the sheet is agent-shaped input, not ours."""
    try:
        f = float(v)
        return f if f == f and f not in (float("inf"), float("-inf")) else default
    except (TypeError, ValueError):
        return default


def heuristic(brief, sheet):
    c = (sheet or {}).get("craft") or {}
    audio = (sheet or {}).get("audio") or {}
    tiles = (sheet or {}).get("tiles") or []
    n = max(1, _num(c.get("samples"), 1))
    distinct = _num(c.get("distinctShots"), n)
    variety = distinct / n
    black_pen = _num(c.get("blackFrames")) / n
    bar_pen = _num(c.get("letterboxedFrames")) / n
    flat_pen = _num(c.get("flatFrames")) / n
    dup_pen = _num(c.get("duplicateFrames")) / n
    blown_pen = _num(c.get("overexposedFrames")) / n
    static_pen = _num(c.get("staticTransitions")) / max(1, n - 1)
    mean_sat = _num(c.get("meanSaturation"), None)

    hook = 6.2 + 1.6 * variety - 3.0 * black_pen - 2.0 * flat_pen
    # The hook lives or dies on the OPENING: a first frame that is black,
    # barred or flat is a hook that never landed, wherever the rest of the
    # piece goes. Weighted at the first sampled frame only - honest about
    # what a 12-sample sheet can support.
    opening = tiles[0] if tiles else {}
    if opening:
        if _num(opening.get("blackFraction")) > 0.5 or _num(opening.get("barRatio")) > 0.6:
            hook -= 1.5
        elif _num(opening.get("contrast"), 99) < 12:
            hook -= 0.8
    story = 5.6 + 1.2 * variety - 1.5 * dup_pen - 1.0 * max(0.0, static_pen - 0.5)
    rhythm = 6.4 - 3.2 * static_pen + 0.5 * min(2.0, _num(c.get("meanCutEnergy")))
    shot = 7.4 - 4.0 * black_pen - 2.5 * bar_pen - 2.5 * flat_pen - 1.5 * dup_pen - 2.0 * blown_pen
    design = (
        6.1 - 2.2 * flat_pen - 1.2 * dup_pen + 0.8 * min(1.0, _num(c.get("meanCutEnergy")))
        - 0.8 * blown_pen
    )
    # Near-zero saturation across the whole sheet reads grey - but a
    # deliberate monochrome grade is a choice, so this is a nudge with a
    # note, never a hammer.
    if mean_sat is not None and mean_sat < 0.05:
        design -= 0.4
    sound = 6.6
    sound_measured = bool(audio)
    loud = (audio or {}).get("loudness") or {}
    if audio:
        sound -= 2.5 * max(0.0, _num(audio.get("silenceFraction")) - 0.12)
        sound -= 1.5 * max(0.0, 0.4 - _num(audio.get("dynamicRange"), 0.4))
        if loud:
            sound -= min(2.5, abs(_num(loud.get("lufsError"))) / 3.0)
            if not loud.get("platformTargetMet", True):
                sound -= 0.5
            if _num(loud.get("loudnessRangeLu")) > 12.0:
                sound -= 0.5
        else:
            sound = min(sound, 5.5)  # unmeasured loudness is not "compliant"
    else:
        sound = 5.5  # unmeasured, not "good"

    scores = {
        "hook": _clamp(hook), "story": _clamp(story), "rhythm": _clamp(rhythm),
        "shotChoice": _clamp(shot), "design": _clamp(design), "sound": _clamp(sound),
    }
    if sound_measured:
        overall = sum(scores.values()) / len(scores)
    else:
        # A sheet the renderer drew frames for carries no audio reading -
        # the open-project preview the Watch stage critiques before the
        # export exists. The unmeasured axis is still reported (5.5, and
        # a revision that names watch_render audio:true), but counting it
        # in the average held every clean preview under the 7.0 craft bar
        # by arithmetic rather than by craft: five measured axes that
        # averaged 7.0 scored 6.75 overall. The gate reads the axes that
        # were measured.
        overall = sum(value for axis, value in scores.items() if axis != "sound") / (len(scores) - 1)
    notes = list((sheet or {}).get("notes") or [])
    if brief:
        for key in ("audience", "platform", "emotionalArc", "thesis", "curiosityGap", "payoff"):
            if not brief.get(key):
                notes.append(f"Creative brief is missing `{key}`. The edit has no stated {key}; define it before cutting.")
    revisions = []
    if black_pen > 0.05:
        revisions.append("CALL clip_trim on black/empty lead-ins, then re-run watch_render.")
    if bar_pen > 0.1:
        revisions.append("CALL clip_transform to reframe letterboxed sources; use cropHint from stock_contact_sheet for off-centre subjects.")
    if blown_pen > 0.05:
        revisions.append("Replace the overexposed samples with better-exposed takes (openvid_search with minAesthetic); clipped highlights cannot be recovered in the edit.")
    if static_pen > 0.4:
        revisions.append("CALL clip_transform and keyframe_set on consecutive static shots; vary focal length and direction.")
    if dup_pen > 0.1 or variety < 0.6:
        revisions.append("CALL openvid_search with 3 different visual queries and replace repeated frames.")
    if not brief or not brief.get("emotionalArc"):
        revisions.append("CALL creative_brief (action set) with audience, platform, emotionalArc, curiosityGap and payoff, then re-plan.")
    if not audio:
        revisions.append("CALL watch_render with audio:true to measure the soundtrack instead of guessing.")
    elif loud and not loud.get("platformTargetMet", True):
        revisions.append(
            f"Mix is {loud.get('integratedLufs')} LUFS (target {loud.get('targetLufs')}); "
            "normalise with clip_audio_levels_db and re-check watch_render before export."
        )
    if not revisions:
        revisions.append("CALL watch_render again after the next revision and compare craft scores.")
    # Measured fixes: the same facts the revisions speak of, as the
    # structured patch operations the scene builder can apply - a fix
    # names its where, its problem, its change and its op, so the loop
    # from critique to revision is data the whole way through. They
    # carry no `patch` on purpose: their numbers are sampled estimates
    # about the rendered reel, and their `where` names frames rather
    # than nodes - the exact numbers an applier trusts belong to a
    # critic that measured the document it is patching.
    fixes = []
    # The measured fixes carry the engine's own confidence - the same
    # 0.5 the heuristic read says overall - because their existence is
    # measured (the frames are black, the bars are there) and their fix
    # is a judgement: an agent ordering fixes by confidence sees them as
    # half-certain, which is what they are.
    if black_pen > 0.05:
        seconds = round(_num(c.get("blackFrames")) / n
                        * _num(c.get("durationSeconds"), 30.0), 1)
        fixes.append({
            "where": "the opening frames",
            "problem": f"{_num(c.get('blackFrames'))} of {n} sampled frames are black or empty",
            "change": f"trim the first {seconds}s of the reel",
            "op": "retime",
            "confidence": 0.5,
        })
    if bar_pen > 0.1:
        fixes.append({
            "where": "the letterboxed shots",
            "problem": f"{_num(c.get('letterboxedFrames'))} of {n} sampled frames carry bars",
            "change": "reframe to fill the frame (crop or scale up), not pillarbox",
            "op": "shift",
            "confidence": 0.5,
        })
    if static_pen > 0.4:
        fixes.append({
            "where": "the consecutive static cuts",
            "problem": f"{_num(c.get('staticTransitions'))} of {max(1, n - 1)} cuts are static",
            "change": "choreograph the cuts: a whip-pan or rack-focus transition on the storyboard",
            "op": "restyle",
            "confidence": 0.5,
        })
    if dup_pen > 0.1 or variety < 0.6:
        fixes.append({
            "where": "the repeated shots",
            "problem": f"only {distinct:.0f} of {n:.0f} sampled frames are distinct",
            "change": "replace the repeats with different footage",
            "op": "replace",
            "confidence": 0.5,
        })
    return {
        "engine": "heuristic",
        "tier": "heuristic",
        "scores": {k: round(v, 1) for k, v in scores.items()},
        "overall": round(overall, 1),
        "confidence": 0.5,
        "verdict": "measured pixels, colour and audio only; no vision model reviewed the frames",
        "notes": notes[:10],
        "revisions": revisions[:8],
        "fixes": fixes[:8],
    }


# A 0.5B vision model CANNOT judge taste: in an end-to-end test it
# hallucinated a whole film from a plain blue frame and returned scores
# that were all zero. It CAN, with grammar-constrained JSON, flag a few
# visible defects. So the bundled model is a bounded FLAG detector, never
# the critic; only a user-supplied stronger endpoint gets the full prompt.
STRONG_VLM_PROMPT = """You are a demanding video editor. The image is a contact sheet of frames from a short video, in timeline order, each labelled with a number and timestamp.

MEASURED SIGNAL EVIDENCE (which families the run measured, with what confidence, and what each decides): {evidence}
MEASURED VALUES (the voice_signals profile's own numbers for the take): {measured}
CREATIVE BRIEF: {brief}
MEASURED FACTS (real pixel/audio measurements): {facts}

Score each axis 0-10 (0 unwatchable, 5 generic, 8 good, 10 excellent):
hook, story, rhythm, shotChoice, design, sound.
Judge only what the frames and the measurements support. The sound axis is judged from the measured loudness facts in MEASURED FACTS (LUFS, true peak, silence), never guessed from the picture. Be harsh.

The MEASURED VALUES section carries the noise floor and SNR in dBFS, noise type, spectral flatness, integrated LUFS, speech ratio, tempo, and the per-line spans of words-per-minute, pitch slope and pitch range; MEASURED SIGNAL EVIDENCE rates each family the profile measured and names the decision it informs. Cite these numbers when a fix turns on them: "the bed sits under a floor measured at -38 dBFS" is a fix, "the audio feels noisy" is not. A family the evidence leaves out was never measured - do not invent a value for it, and do not penalise the cut for a reading the profile did not take.

Then name the concrete FIXES, not vague advice: up to 6 patch operations the editor can apply exactly as written. Each fix is {{"where": the element or frames ("the chart in frames 6-8", "the caption on frame 3"), "problem": what is wrong, seen in the frames ("clipped off the right edge", "enters 400ms too early", "unreadable against the background"), "change": the exact change with its number and unit ("shift x by -120px", "start 0.4s later", "scale to 0.9", "ease with spring-pop"), "op": one of retime (timing), shift (position), resize (size/scale), restyle (easing, colour, look) or replace (needs new content)}}. A fix without a number and a unit in its change is advice, not a fix - do not give advice. A fix may also carry "patch": the same change as exact JSON the applier reads as written - {{"start": 1.9}} or {{"shift": 0.4}} for a retime, {{"dx": -180, "dy": 0}} for a shift, {{"factor": 1.2}} for a resize, {{"curve": "spring-pop"}} for a restyle. Carry a patch ONLY when every number in it comes from the measured facts above, never from a guess at the picture: a patch is applied exactly as written, so a guessed number in one is worse than prose. Every fix also carries "confidence": a number 0 to 1 saying how sure you are it helps - 0.8 and above only when the frames or the measurements show the problem plainly, 0.4 and below for a read of taste. An agent orders its work by these numbers, so say them honestly.

Reply with a JSON object containing integer "hook","story","rhythm","shotChoice","design","sound" (0-10), a short "verdict", up to 4 "notes" citing frame numbers, up to 4 "revisions" naming concrete editing tools, and up to 6 "fixes" as the patch operations above. No markdown."""

FLAG_PROMPT = """Look at this frame/contact sheet from a video. Describe only what you can actually SEE in one short sentence; do NOT invent people, objects or a story. Then answer three yes/no questions about the image: are any parts nearly black or empty; are there black letterbox/pillarbox bars; is there readable text/captions on screen."""

SCORE_SCHEMA = {
    "type": "object",
    "properties": {
        "hook": {"type": "integer", "minimum": 0, "maximum": 10},
        "story": {"type": "integer", "minimum": 0, "maximum": 10},
        "rhythm": {"type": "integer", "minimum": 0, "maximum": 10},
        "shotChoice": {"type": "integer", "minimum": 0, "maximum": 10},
        "design": {"type": "integer", "minimum": 0, "maximum": 10},
        "sound": {"type": "integer", "minimum": 0, "maximum": 10},
        "verdict": {"type": "string"},
        "notes": {"type": "array", "items": {"type": "string"}},
        "revisions": {"type": "array", "items": {"type": "string"}},
        "fixes": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "where": {"type": "string"},
                    "problem": {"type": "string"},
                    "change": {"type": "string"},
                    "op": {
                        "type": "string",
                        "enum": ["retime", "shift", "resize", "restyle", "replace"],
                    },
                    "patch": {
                        "type": "object",
                        "description": "optional: the same change as exact JSON - only when every number comes from the measured facts, never guessed",
                    },
                    "confidence": {
                        "type": "number",
                        "minimum": 0,
                        "maximum": 1,
                        "description": "how sure the critic is of this fix, 0 to 1 - high when the measured facts carry it, low when it is a read of taste",
                    },
                },
                "required": ["where", "problem", "change", "op"],
            },
        },
    },
    "required": ["hook", "story", "rhythm", "shotChoice", "design", "sound"],
}

# The ops a fix may name - the scene builder's own vocabulary, so a fix
# is a patch operation and not a wish.
FIX_OPS = ("retime", "shift", "resize", "restyle", "replace")

# The curves a restyle patch may name - the easing library's own names,
# mirrored from the Rust `Curve::NAMES` the applier answers to, the same
# way FIX_OPS mirrors its ops.
FIX_CURVES = (
    "linear",
    "ease",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "emphasis",
    "drift",
    "snap",
    "accelerate",
    "anticipate",
    "spring",
    "spring-pop",
    "typewriter",
    "bounce",
)


def _valid_patch(op, patch):
    """A fix's optional `patch`: the exact numbers of its change, as the
    JSON its op reads. The same shapes the Rust critic's own check
    names, mirrored here so a malformed patch is dropped on this side
    rather than refused on that one - a wrong patch dropped is a fix
    that still applies by its prose."""
    if not isinstance(patch, dict):
        return None

    def num(key):
        value = patch.get(key)
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            return None
        return float(value) if math.isfinite(value) else None

    if op == "retime":
        has_start, has_shift = "start" in patch, "shift" in patch
        if set(patch) - {"start", "shift"} or has_start == has_shift:
            return None
        if has_start:
            start = num("start")
            return {"start": start} if start is not None else None
        shift = num("shift")
        return {"shift": shift} if shift is not None else None
    if op == "shift":
        if set(patch) != {"dx", "dy"}:
            return None
        dx, dy = num("dx"), num("dy")
        return {"dx": dx, "dy": dy} if dx is not None and dy is not None else None
    if op == "resize":
        if set(patch) != {"factor"}:
            return None
        factor = num("factor")
        return {"factor": factor} if factor is not None and factor > 0.0 else None
    if op == "restyle":
        if set(patch) != {"curve"}:
            return None
        curve = patch.get("curve")
        if isinstance(curve, str) and curve.strip().lower() in FIX_CURVES:
            return {"curve": curve.strip().lower()}
        return None
    # A replacement needs content the patch does not carry.
    return None

FLAG_SCHEMA = {
    "type": "object",
    "properties": {
        "description": {"type": "string"},
        "blackFrames": {"type": "boolean"},
        "bars": {"type": "boolean"},
        "readableText": {"type": "boolean"},
    },
    "required": ["description", "blackFrames", "bars", "readableText"],
}


def _repair_truncated_json(text):
    """A reply the endpoint cut at its own token cap, closed again: the
    truncation always lands mid-value, so the repair strips the partial
    tail back to the last whole element, closes the string the cut left
    open, and closes the braces and brackets the text still owes - a
    bounded walk that gives up rather than inventing content."""
    for _ in range(32):
        body = re.sub(r"[,:\s]+$", "", text.rstrip())
        if not body.startswith("{"):
            return None
        opens, in_str, esc = [], False, False
        for ch in body:
            if in_str:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
                continue
            if ch == '"':
                in_str = True
            elif ch in "{[":
                opens.append(ch)
            elif ch in "}]" and opens:
                opens.pop()
        closers = ('"' if in_str else "") + "".join(
            "}" if c == "{" else "]" for c in reversed(opens)
        )
        try:
            return json.loads(body + closers)
        except json.JSONDecodeError:
            # a partial scalar or a bare key rides the tail: cut back to
            # the last whole element boundary and try again
            cut = max(body.rfind("}"), body.rfind("]"), body.rfind(","))
            if cut <= 0:
                return None
            text = body[:cut]
    return None


def _parse_model_json(text, schema_name):
    """Extract one JSON object and validate its shape before trusting it."""
    if not text or not text.strip():
        raise ValueError(f"empty {schema_name} response")
    cleaned = text.strip()
    if cleaned.startswith("```"):
        cleaned = re.sub(r"^```[a-zA-Z]*\s*", "", cleaned)
        cleaned = cleaned.rstrip("`").strip()
    match = re.search(r"\{[\s\S]*\}", cleaned)
    if not match:
        raise ValueError(f"no JSON object in {schema_name} response")
    try:
        parsed = json.loads(match.group(0))
    except json.JSONDecodeError:
        # the endpoint cut the reply at its own token cap: the object
        # that would have parsed, closed at the cut, is worth more than
        # the exception - the caller clamps every field it reads anyway
        repaired = _repair_truncated_json(match.group(0))
        if repaired is None:
            raise
        parsed = repaired
    if not isinstance(parsed, dict):
        raise ValueError(f"{schema_name} response is not an object")
    return parsed


def _string_list(value, cap=6, per=200):
    """A model's array-of-strings reply field, defended on both sides: a
    string is tolerated as a one-item list, and anything else is empty -
    because `list("text")` iterates a string into its characters, which
    once turned one malformed reply into a hundred one-letter notes."""
    if isinstance(value, str):
        return [value[:per]] if value.strip() else []
    if isinstance(value, list):
        return [str(v)[:per] for v in value if isinstance(v, str) and v.strip()][:cap]
    return []


def _fix_list(value, cap=8):
    """A model's `fixes` reply, defended the same way the scores are: each
    fix needs its four fields, its op must be one of the five the scene
    builder patches with, and anything malformed is dropped whole rather
    than half-read - a fix that loses its `where` is advice nobody can
    apply. A `patch` rides along only when it is the shape its op reads,
    so a wrong number never reaches the applier as an exact one, and a
    `confidence` rides only when it is a finite 0-1, clamped to the
    range the schema promises - a critic that cannot say a number does
    not get to invent one."""
    if not isinstance(value, list):
        return []
    fixes = []
    for entry in value[:cap]:
        if not isinstance(entry, dict):
            continue
        op = str(entry.get("op") or "").strip().lower()
        where = str(entry.get("where") or "").strip()
        problem = str(entry.get("problem") or "").strip()
        change = str(entry.get("change") or "").strip()
        if not (where and problem and change and op in FIX_OPS):
            continue
        fix = {
            "where": where[:160],
            "problem": problem[:240],
            "change": change[:240],
            "op": op,
        }
        confidence = entry.get("confidence")
        if isinstance(confidence, (int, float)) and not isinstance(confidence, bool) \
                and math.isfinite(float(confidence)):
            fix["confidence"] = round(max(0.0, min(1.0, float(confidence))), 2)
        patch = _valid_patch(op, entry.get("patch"))
        if patch is not None:
            fix["patch"] = patch
        fixes.append(fix)
    return fixes


def _flag_adjustments(flags, base_scores):
    """Bounded, explainable nudges from visible defects only (max +/-1.0
    total per axis, however many flags fire). A tiny model produces false
    positives, so it can never swing the score by more than one point."""
    adjusted = dict(base_scores)
    reasons = []

    def nudge(axis, amount, why):
        original = base_scores[axis]
        wanted = max(0.0, min(10.0, adjusted[axis] + amount))
        capped = max(original - 1.0, min(original + 1.0, wanted))
        adjusted[axis] = round(capped, 2)
        reasons.append(f"{axis} {capped - original:+.2f}: {why}")

    if flags.get("blackFrames") is True:
        nudge("hook", -0.8, "the tiny vision model sees near-black/empty frames")
        nudge("shotChoice", -0.6, "empty frames are a blocking framing defect")
    if flags.get("bars") is True:
        nudge("shotChoice", -0.8, "the tiny vision model sees letterbox/pillarbox bars")
    if flags.get("readableText") is True:
        nudge("design", 0.4, "on-screen text is visible")
    description = str(flags.get("description") or "").lower()
    if any(word in description for word in ("black", "empty", "blank", "dark")):
        nudge("hook", -0.3, "description also mentions dark or empty imagery")
    if any(word in description for word in ("caption", "text", "title")):
        nudge("design", 0.2, "description mentions on-screen type")
    return adjusted, reasons


def _model_scores(parsed):
    """The six axes from a model's parsed reply, or the refusal that stops
    a hallucination wearing the schema's shape (FALL-03): a score that is
    not a number, a tiny model repeating one value across every axis, or
    all-zero/all-ten flattery. Each is degenerate - the critique falls
    back to the next tier rather than blending invention with the
    measurements."""
    raw = {axis: parsed.get(axis) for axis in AXES}
    if not all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in raw.values()):
        raise ValueError("not every axis got a numeric score")
    scores = {axis: _clamp(raw[axis]) for axis in AXES}
    distinct = len(set(round(v, 1) for v in scores.values()))
    if distinct < 3 or all(v == 0 for v in scores.values()) or all(v == 10 for v in scores.values()):
        raise ValueError("degenerate scores (a tiny model repeating one value)")
    return scores


def critique(spec):
    brief = spec.get("brief") or {}
    sheet = spec.get("sheet") or {}
    if isinstance(sheet, str):
        try:
            sheet = json.loads(sheet)
        except Exception:
            sheet = {}
    facts = {
        "craft": sheet.get("craft", {}),
        "audio": {k: v for k, v in (sheet.get("audio") or {}).items() if k != "envelope"},
        "tiles": [
            {k: t.get(k) for k in ("index", "label", "at", "luma", "contrast", "detail", "barRatio", "blownFraction", "saturation", "cropHint")}
            for t in (sheet.get("tiles") or [])
        ],
        "notes": sheet.get("notes", []),
    }
    base = heuristic(brief, sheet)
    # FALL-01: the chain of critics this pass tried, in order, with how
    # each ended - the reply's tier says who answered; this says who was
    # asked and could not. The pixel measurements always underlie the
    # answer, so the heuristic engine is the chain's first rung, not a
    # failure.
    tried = ["heuristic:measured"]
    png_b64 = spec.get("pngB64") or sheet.get("pngB64")
    if not png_b64:
        # An agent cannot hand image bytes back in a tool call; the sheet's
        # pngPath - where watch_render kept it - is how the critic sees the
        # frames it is about to judge. Without this the documented loop
        # could only ever critique measurements, never pictures.
        image_path = spec.get("pngPath") or sheet.get("pngPath")
        if isinstance(image_path, str) and image_path:
            if os.path.isfile(image_path):
                try:
                    with open(image_path, "rb") as fh:
                        png_b64 = base64.b64encode(fh.read()).decode()
                except OSError as exc:
                    base["notes"].append(f"The sheet's image at {image_path} could not be read ({exc}); semantic review skipped.")
            else:
                base["notes"].append(f"The sheet's image at {image_path} is gone; call watch_render again before critiquing.")
    if not png_b64:
        base["notes"].append("No contact sheet image was supplied; semantic review skipped.")
        return {**base, "ok": True, "tried": list(tried)}

    if local_vlm is None:
        base["notes"].append("Local VLM helper unavailable; using measured-pixel critique.")
        return {**base, "ok": True, "tried": list(tried)}

    ep = local_vlm.detect()
    if not ep and spec.get("autoSetup"):
        try:
            local_vlm.start(spec.get("profile", "mini"))
            ep = local_vlm.detect()
        except Exception as exc:
            base["notes"].append(f"Auto VLM setup failed ({type(exc).__name__}: {exc}); using measured-pixel critique.")
    if not ep:
        base["notes"].append("No local vision model running. Run local_vlm setup once for semantic review; using measured-pixel critique.")
        return {**base, "ok": True, "tried": list(tried)}

    # An explicitly configured endpoint is assumed capable; the bundled
    # 0.5B model is not. FUNCUT_VLM_STRONG=1 overrides for experimentation,
    # and a hosted provider entry (free-tier API or any keyed endpoint)
    # counts as strong - those models are exactly the class the six-axis
    # prompt was written for.
    strong = (
        bool(os.environ.get("FUNCUT_VLM_ENDPOINT"))
        or os.environ.get("FUNCUT_VLM_STRONG") == "1"
        or bool(isinstance(ep, dict) and ep.get("hosted"))
    )

    if strong:
        # The signal evidence and the measured values are the parts of the
        # brief a rich run cannot afford to lose, and on a serialised map
        # they sort last - the first casualties of any cap. They ride the
        # prompt as their own sections, each with a generous ceiling of
        # its own, and the brief that remains is capped behind them.
        brief_map = dict(brief) if isinstance(brief, dict) else {}
        evidence = brief_map.pop("signalEvidence", {})
        measured = brief_map.pop("measured", {})
        prompt = STRONG_VLM_PROMPT.format(
            evidence=json.dumps(evidence, ensure_ascii=False)[:3000],
            measured=json.dumps(measured, ensure_ascii=False)[:3000],
            brief=json.dumps(brief_map, ensure_ascii=False)[:6000],
            facts=json.dumps(facts, ensure_ascii=False)[:4000],
        )
        try:
            text = local_vlm.ask(prompt, [png_b64], endpoint=ep, json_schema=SCORE_SCHEMA, max_tokens=2000)
            parsed = _parse_model_json(text, "score")
            scores = _model_scores(parsed)
            tried.append(f"vlm(strong):answered ({ep.get('model', 'local-vlm')})")
            blended = {a: round(0.7 * scores[a] + 0.3 * base["scores"][a], 1) for a in AXES}
            return {
                "ok": True,
                "engine": "local-vlm",
                "tier": "vlm",
                "model": ep.get("model", "local-vlm"),
                "tried": list(tried),
                "scores": blended,
                "rawScores": {k: round(v, 1) for k, v in scores.items()},
                "overall": round(sum(blended.values()) / len(blended), 1),
                "confidence": 0.78,
                "verdict": str(parsed.get("verdict", ""))[:300],
                "notes": _string_list(parsed.get("notes"), 6) + base["notes"][:3],
                "revisions": _string_list(parsed.get("revisions"), 6) or base["revisions"],
                "fixes": _fix_list(parsed.get("fixes")) or base.get("fixes", []),
                "measured": base["scores"],
                "tokenUsage": local_vlm.usage(),
            }
        except Exception as exc:
            tried.append(f"vlm(strong):failed ({type(exc).__name__})")
            base["notes"].append(
                f"Full VLM critique failed ({type(exc).__name__}: {exc}); "
                "falling back to the bounded flag detector."
            )

    # Bundled 0.5B path: it flags visible defects, it does NOT grade craft.
    try:
        text = local_vlm.ask(FLAG_PROMPT, [png_b64], endpoint=ep, json_schema=FLAG_SCHEMA, max_tokens=320)
        flags = _parse_model_json(text, "flag")
        # the booleans arrive as booleans, as "true"/"false" strings, or
        # not at all: a missing field is no defect claimed, never a
        # refused reply - the tier only dies when NONE of the three the
        # schema asks for answered
        def _as_bool(value):
            if isinstance(value, bool):
                return value
            if isinstance(value, str):
                return value.strip().lower() in ("true", "yes", "1")
            if isinstance(value, (int, float)):
                return bool(value)
            return None
        read = {key: _as_bool(flags.get(key)) for key in ("blackFrames", "bars", "readableText")}
        if all(read[key] is None for key in read):
            raise ValueError("flag response is missing boolean fields")
        for key in read:
            if read[key] is not None:
                flags[key] = read[key]
        tried.append(f"vlm-flags:answered ({ep.get('model', 'local-vlm')})")
        adjusted, reasons = _flag_adjustments(flags, base["scores"])
        revisions = list(base["revisions"])
        if flags.get("blackFrames"):
            revisions.insert(0, "CALL clip_trim on the near-black/empty frames the vision model saw.")
        if flags.get("bars"):
            revisions.insert(0, "CALL clip_transform to reframe the letterboxed shots the vision model saw.")
        return {
            "ok": True,
            "engine": "local-vlm-flags",
            "tier": "vlm-flags",
            "model": ep.get("model", "local-vlm"),
            "tried": list(tried),
            "scores": {k: round(v, 1) for k, v in adjusted.items()},
            "overall": round(sum(adjusted.values()) / len(adjusted), 1),
            "confidence": 0.58,
            "verdict": "Measured pixel/audio score with BOUNDED visible-defect flags from a 0.5B vision model.",
            "notes": [
                "A 0.5B model cannot judge taste: it only flags black frames, bars and visible text. "
                "The score is still carried by real measurements, adjusted by at most 1 point per axis.",
                "Its free-text description is unverified and may be wrong; check the contact sheet yourself.",
            ] + reasons + base["notes"][:6],
            "observations": {
                "description": str(flags.get("description", ""))[:240],
                "blackFrames": flags["blackFrames"],
                "bars": flags["bars"],
                "readableText": flags["readableText"],
            },
            "revisions": revisions[:8],
            "fixes": base.get("fixes", []),
            "measured": base["scores"],
            "tokenUsage": local_vlm.usage(),
        }
    except Exception as exc:
        tried.append(f"vlm-flags:failed ({type(exc).__name__})")
        base["notes"].append(f"Local VLM flag check failed ({type(exc).__name__}: {exc}); using measured-pixel critique.")
        return {**base, "ok": True, "tried": list(tried)}


RANK_PROMPT = """This contact sheet has {count} candidate video frames, numbered on each tile. Pick the best ones for a short video.

BRIEF: {brief}
CAPTIONS: {tiles}

Look at the actual pictures. Reject frames that are nearly black, empty, or have black bars. Prefer visible subjects and variety. Use only indices 0 to {last}.

Reply with ONE JSON object with keys "ranking" (an array of objects with integer "index", integer "score" 0-10, and string "why"), "reject" (objects with "index" and "why"), and "queries" (array of strings). Every "why" must name a VISIBLE detail (a colour, a subject, darkness, bars or blur) - never a placeholder. No markdown."""

RANK_SCHEMA = {
    "type": "object",
    "properties": {
        "ranking": {"type": "array", "items": {
            "type": "object",
            "properties": {"index": {"type": "integer"}, "score": {"type": "integer"}, "why": {"type": "string"}},
            "required": ["index", "score"],
        }},
        "reject": {"type": "array", "items": {"type": "object", "properties": {"index": {"type": "integer"}, "why": {"type": "string"}}}},
        "queries": {"type": "array", "items": {"type": "string"}},
    },
    "required": ["ranking"],
}


def rank(spec):
    """Semantic re-ranking of stock candidates. VLM when present, pixels when not."""
    brief = spec.get("brief") or {}
    sheet = spec.get("sheet") or {}
    if isinstance(sheet, str):
        try:
            sheet = json.loads(sheet)
        except Exception:
            sheet = {}
    tiles = sheet.get("tiles") or []
    png_b64 = spec.get("pngB64") or sheet.get("pngB64")
    # Deterministic fallback: reward detail/contrast, punish bars and black,
    # and reward aesthetic/motion metadata when the index supplied it.
    # Every field is read through `_num`/`or` guards: one metric that
    # arrives as a string or null must cost its own term, not the whole
    # ranking - the VLM branch is wrapped in try, this one used not to be.
    scored = []
    for t in tiles:
        m = t.get("metrics") or t
        s = 5.0
        s += min(2.0, _num(m.get("detail")) / 6.0)
        s += min(1.5, _num(m.get("contrast")) / 40.0)
        s -= 3.0 * _num(m.get("barRatio"))
        s -= 4.0 * _num(m.get("blackFraction"))
        if m.get("aesthetic") is not None:
            s += max(-1.0, min(1.5, (_num(m.get("aesthetic"), 3.5) - 3.5) / 2.0))
        scored.append({"index": int(_num(m.get("index"))), "score": round(_clamp(s), 2),
                       "why": "pixel quality (no vision model available)"})
    scored.sort(key=lambda r: -r["score"])
    base = {
        "ok": True, "engine": "heuristic", "ranking": scored,
        "reject": [r for r in scored if r["score"] < 4.0],
        "queries": [],
        "note": "Ranked by measured pixel quality only; run local_vlm (action setup) once for semantic ranking.",
    }
    if not png_b64 or local_vlm is None:
        return base
    ep = local_vlm.detect()
    if not ep and spec.get("autoSetup"):
        try:
            local_vlm.start(spec.get("profile", "mini"))
            ep = local_vlm.detect()
        except Exception:
            ep = None
    if not ep:
        return base
    thin = [
        {k: t.get(k) for k in ("index", "label", "id", "caption", "aesthetic", "motion", "camera", "source")}
        for t in tiles
    ]
    prompt = RANK_PROMPT.format(
        count=len(tiles),
        last=max(0, len(tiles) - 1),
        brief=json.dumps(brief, ensure_ascii=False)[:600],
        tiles=json.dumps(thin, ensure_ascii=False)[:1500],
    )
    try:
        text = local_vlm.ask(prompt, [png_b64], endpoint=ep, json_schema=RANK_SCHEMA, max_tokens=350)
        parsed = _parse_model_json(text, "rank")
        ranking = parsed.get("ranking") or []
        if not isinstance(ranking, list) or not ranking:
            raise ValueError("no ranking returned")
        valid = [r for r in ranking
                 if isinstance(r, dict)
                 and isinstance(r.get("index"), int) and not isinstance(r.get("index"), bool)
                 and 0 <= r["index"] < len(tiles)
                 and isinstance(r.get("score"), (int, float)) and not isinstance(r.get("score"), bool)]
        if not valid:
            raise ValueError("every returned index or score was out of range")
        ranking = valid
        # Keep the model's ordering but anchor on measured quality (40%).
        measured = {r["index"]: r["score"] for r in scored}
        out = []
        for r in ranking:
            i = r.get("index")
            if not isinstance(i, int):
                continue
            out.append({
                "index": i,
                "score": round(0.6 * _clamp(r.get("score", 5)) + 0.4 * measured.get(i, 5.0), 2),
                "why": str(r.get("why", ""))[:200],
            })
        out.sort(key=lambda r: -r["score"])
        return {
            "ok": True, "engine": "local-vlm", "model": ep.get("model", "local-vlm"),
            "ranking": out,
            "reject": [r for r in (parsed.get("reject") or []) if isinstance(r, dict)][:8],
            "queries": _string_list(parsed.get("queries"), 6),
            "note": "Short-prompt VLM ranking (60%) blended with measured pixel quality (40%); a 0.5B model contributes coarse visual preferences, not taste.",
        }
    except Exception as exc:
        base["note"] = f"VLM ranking failed ({type(exc).__name__}: {exc}); used measured pixel ranking."
        return base


def _probe_size(ffprobe, path):
    rc, out, _ = _run([
        ffprobe, "-v", "error", "-select_streams", "v:0",
        "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x", path,
    ], 20)
    try:
        w, h = out.decode().strip().split("x")[:2]
        return int(w), int(h)
    except Exception:
        return None


# ---------------------------------------------------------------------------
# Semantic recall: the offline caption-embeddings file (A8-4)
#
# BM25 finds the clips whose captions SAY the words; the 936,907 captions it
# never surfaces are invisible to CLIP. This file is the fix's offline half:
# one mobileclip-class unit vector per clip - the caption through the pair's
# text tower, a fetched clip's keyframe through the vision tower - built
# once by `embedbuild`, keyed by the index's own clip ids, and loaded by
# openvid.rs (`Embeddings::load`) on the first search that brings a query
# vector, which `embed` returns. The same MobileCLIP2-S0 pair the openvid
# rerank ranks by, so the two sides of every cosine are one model's idea of
# the words.
# ---------------------------------------------------------------------------

# The first eight bytes of the embeddings file, and the layout version this
# builder writes: magic, u32 version, u32 dimension, u32 count, then
# `count` rows of one i64 clip id and `dimension` f32s, little-endian, the
# ids ascending. The Rust side reads the same bytes and refuses anything
# that opens differently - so the two halves cannot drift apart silently.
EMBEDDINGS_MAGIC = b"OVIDEMB1"
EMBEDDINGS_VERSION = 1

# The wheels the pair needs, said the way rerank.py says it: the doors
# refuse honestly rather than pretending a zero vector is an embedding.
EMBED_PIP = "pip install onnxruntime numpy tokenizers  # transformers is a fallback"


class _Missing(Exception):
    """A refusal the embed doors answer with: what is absent, and the pip
    line that would install the rest. Never a crash, never a zero-filled
    vector pretending to be a reading."""


def _rerank_module():
    """The CLIP pair's own loaders, when they can be reached.

    Everything this builder needs - the two ONNX files' lookup, the CLIP
    BPE tokenizer, the session shapes - is rerank.py's, the same halves the
    openvid rerank ranks by; embedding the index with any other pair would
    put the captions and the queries in different spaces, and every cosine
    would be noise dressed as recall. rerank.py ships beside this file in
    the runtime the app unpacks, and a source checkout keeps it at
    analysis/rerank.py, five folders up. Neither being absent is a failure:
    the refusal says where it is.
    """
    try:
        import rerank
        return rerank, None
    except ImportError:
        pass
    candidate = Path(__file__).resolve().parents[4] / "analysis" / "rerank.py"
    if candidate.is_file():
        import importlib.util
        spec = importlib.util.spec_from_file_location("rerank", candidate)
        if spec and spec.loader:
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            return module, None
    return None, (
        "the rerank half is absent: it ships beside sense.py in the runtime the app "
        "unpacks, and in a checkout at analysis/rerank.py - the builder embeds with "
        "the same MobileCLIP2-S0 pair the openvid rerank ranks by"
    )


class _Pair:
    """The MobileCLIP2-S0 pair loaded once, through rerank.py's own loaders:
    the captions and the query go through the text tower, a fetched clip's
    keyframe through the vision tower - one space, so the cosines mean what
    they say. The wheels and the two ONNX files are the same ones the openvid
    rerank needs; a machine without them gets the refusal naming the pip
    line, never a vector invented to keep going."""

    def __init__(self, rerank_mod):
        self.rerank = rerank_mod
        try:
            import numpy as np
        except Exception as exc:
            raise _Missing(f"python extras missing: {exc}") from exc
        self.np = np
        vision_path, text_path = rerank_mod.find_models()
        if vision_path is None:
            raise _Missing(text_path)
        self.vision, self.text = rerank_mod._sessions(vision_path, text_path)
        self.tokenizer, self.kind = rerank_mod._tokenizer()
        shape = self.text.get_inputs()[0].shape
        self.length = shape[-1] if isinstance(shape[-1], int) else 77
        self.text_in = rerank_mod._input_name(self.text, ["token", "text", "word", "input"])
        self.text_out = rerank_mod._output_of(self.text)
        self.vision_in = rerank_mod._input_name(self.vision, ["image", "pixel", "visual", "input"])
        self.mean, self.std, self.side = rerank_mod._preprocess_config()
        self.dimension = None
        self.vision_out = None

    def texts(self, texts):
        """A batch of texts, one unit vector each, normalised the way the
        rerank normalises its own query."""
        ids = self.np.asarray(
            [self.rerank._ids_for(self.tokenizer, self.kind, text, self.length)
             for text in texts],
            dtype=self.np.int64,
        )
        rows = self.text.run([self.text_out], {self.text_in: ids})[0]
        vectors = []
        for row in rows:
            vector = self.rerank._normalise(row)
            if self.dimension is None:
                self.dimension = int(vector.shape[0])
                self.vision_out = self.rerank._output_of(self.vision, self.dimension)
            vectors.append([float(value) for value in vector])
        return vectors

    def frame(self, pixels):
        """One decoded frame, one unit vector through the vision tower. A
        pair whose towers disagree about an embedding's width is not one
        MobileCLIP2-S0 export, and the refusal says so - the same check the
        rerank makes, kept here so the builder cannot bake the disagreement
        into the file."""
        if self.vision_out is None:
            raise _Missing("the vision tower was never given the text tower's width")
        vector = self.rerank._normalise(
            self.vision.run(
                [self.vision_out],
                {self.vision_in: self.rerank._preprocess(pixels, self.mean, self.std, self.side)},
            )[0]
        )
        if int(vector.shape[0]) != self.dimension:
            raise _Missing(
                f"the two towers disagree ({int(vector.shape[0])} vs {self.dimension}); "
                "the ONNX pair is not one MobileCLIP2-S0 export"
            )
        return [float(value) for value in vector]


def _merge_vectors(one, two):
    """The bisector of two unit vectors, normalised: the caption and the
    keyframe, averaged inside the one space the pair shares."""
    summed = [a + b for a, b in zip(one, two)]
    norm = math.sqrt(sum(a * a for a in summed))
    if norm <= 0.0:
        return one
    return [a / norm for a in summed]


def embed(spec):
    """The query half of the semantic pool (A8-4): texts in, unit vectors
    out, through the same MobileCLIP2-S0 text tower the captions were
    embedded with. Hand one back to the search - openvid.rs's
    `search_semantic` takes it - and the caption-embeddings pool joins by
    cosine; without the embeddings file the search is today's keyword path,
    said as a note, never as a failure."""
    texts = spec.get("texts")
    if not isinstance(texts, list) or not texts:
        return {"ok": False, "error": "`texts` is the list of query texts to embed"}
    clean = []
    for text in texts:
        if isinstance(text, str) and text.strip():
            clean.append(text.strip()[:512])
        if len(clean) >= 64:
            break
    if not clean:
        return {"ok": False, "error": "`texts` carried nothing worth embedding"}
    rerank_mod, why = _rerank_module()
    if rerank_mod is None:
        return {"ok": False, "error": why, "pip": EMBED_PIP}
    try:
        pair = _Pair(rerank_mod)
    except _Missing as exc:
        return {"ok": False, "error": str(exc), "pip": getattr(rerank_mod, "PIP_LINE", EMBED_PIP)}
    vectors = pair.texts(clean)
    return {
        "ok": True,
        "engine": "mobileclip2-s0-text",
        "dimensions": pair.dimension,
        "count": len(vectors),
        "vectors": [[round(value, 6) for value in vector] for vector in vectors],
        "note": "One unit vector per text, the text tower's half of the pair the "
                "openvid rerank ranks by. A search that carries one joins the "
                "caption-embeddings pool by cosine; without the embeddings file the "
                "search keeps its keyword order, said as a note, never as a failure.",
    }


def embedbuild(spec):
    """Build the caption-embeddings file once, offline (A8-4):
    `openvid-embeddings.bin`, one mobileclip-class vector per clip, keyed by
    the index's own clip ids.

    Every caption goes through the pair's text tower; a clip already fetched
    to the clips dir has one keyframe read through the vision tower and
    averaged in - nothing is fetched and nothing is downloaded here, and no
    ffmpeg on the machine means caption-only vectors, said in the reply,
    never a bootstrap. A subset build (`limit`, the first N clip ids) is a
    valid pool: the file is keyed by ids, and the search only ever unions
    ids the index can name. The file lands by one atomic rename, so a build
    that dies halfway leaves yesterday's standing.
    """
    import time

    started = time.perf_counter()
    index = spec.get("index")
    if not isinstance(index, str) or not index.strip():
        return {"ok": False, "error": "`index` is the OpenVid index file to read captions from"}
    index = Path(index.strip())
    if not index.is_file():
        return {"ok": False, "error": f"no OpenVid index at {index}"}
    out = Path(str(spec.get("out") or index.with_name("openvid-embeddings.bin")))
    clips = Path(str(spec.get("clips") or index.with_name("clips")))
    try:
        limit = max(0, int(spec.get("limit") or 0))
        batch = min(1024, max(16, int(spec.get("batch") or 256)))
    except (TypeError, ValueError):
        return {"ok": False, "error": "`limit` and `batch` are integers"}
    keyframes = spec.get("keyframes", True)
    # The index is checked first - it needs no models, and a file that is not
    # the OpenVid index deserves its own refusal, not the pair's.
    import sqlite3

    try:
        connection = sqlite3.connect(f"file:{index}?mode=ro", uri=True)
        table = connection.execute(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'clips_fts'"
        ).fetchone()
        if not table or not table[0]:
            connection.close()
            return {"ok": False,
                    "error": f"{index} holds no clips_fts table; it is not the OpenVid index"}
    except sqlite3.Error as exc:
        return {"ok": False, "error": f"the index would not open read-only: {exc}"}
    rerank_mod, why = _rerank_module()
    if rerank_mod is None:
        connection.close()
        return {"ok": False, "error": why, "pip": EMBED_PIP}
    try:
        pair = _Pair(rerank_mod)
    except _Missing as exc:
        connection.close()
        return {"ok": False, "error": str(exc), "pip": getattr(rerank_mod, "PIP_LINE", EMBED_PIP)}

    ff = None
    dimension = None
    written = 0
    keyframed = 0
    tmp = out.with_name(out.name + ".partial")
    handle = None
    try:
        try:
            last = 0
            while True:
                rows = connection.execute(
                    "SELECT rowid, caption FROM clips_fts WHERE rowid > ? ORDER BY rowid LIMIT ?",
                    (last, batch),
                ).fetchall()
                if not rows:
                    break
                last = rows[-1][0]
                if limit and len(rows) > limit - written:
                    rows = rows[: limit - written]
                # An empty caption is not a reading: that id is simply
                # absent from the pool, never represented by a junk vector.
                with_caption = [
                    (rowid, str(caption or ""))
                    for rowid, caption in rows
                    if str(caption or "").strip()
                ]
                if not with_caption:
                    continue
                vectors = pair.texts([caption for _, caption in with_caption])
                if handle is None:
                    # The file opens only once the first batch has said what
                    # width the pair writes, so the header is written whole
                    # and the stream never seeks backwards under itself -
                    # a mid-stream patch overwrites the rows already there.
                    dimension = pair.dimension
                    handle = open(tmp, "wb")
                    handle.write(EMBEDDINGS_MAGIC)
                    handle.write(struct.pack("<III", EMBEDDINGS_VERSION, dimension, 0))
                for (rowid, _), vector in zip(with_caption, vectors):
                    if keyframes:
                        clip = clips / f"{rowid}.mp4"
                        if clip.is_file():
                            if ff is None:
                                # autoSetup off: the builder is offline, so it
                                # spends whatever ffmpeg is already on the
                                # machine and never downloads one.
                                ff, ffprobe = _tools({**spec, "autoSetup": False})
                            duration = probe_duration(ffprobe, str(clip))
                            at = 0.35 * duration if duration and duration > 1.2 else 0.0
                            side = pair.side
                            pixels, _ = extract_frame(ff, str(clip), at, side, side, cover=True)
                            if pixels is not None:
                                vector = _merge_vectors(vector, pair.frame(pixels))
                                keyframed += 1
                    handle.write(struct.pack("<q", int(rowid)))
                    for value in vector:
                        handle.write(struct.pack("<f", float(value)))
                    written += 1
            if handle is None or written == 0:
                raise _Missing("the index holds no captions to embed")
            # The count is the last write: the seek is safe because nothing
            # streams after it.
            handle.flush()
            handle.seek(16)
            handle.write(struct.pack("<I", written))
        finally:
            if handle is not None:
                handle.close()
    except _Missing as exc:
        if tmp.exists():
            os.remove(tmp)
        return {"ok": False, "error": str(exc), "pip": getattr(rerank_mod, "PIP_LINE", EMBED_PIP)}
    except Exception as exc:
        if tmp.exists():
            os.remove(tmp)
        return {"ok": False, "error": f"{type(exc).__name__}: {exc}"}
    finally:
        connection.close()
    os.replace(tmp, out)
    return {
        "ok": True,
        "engine": "mobileclip2-s0",
        "out": str(out),
        "count": written,
        "dimensions": dimension,
        "keyframed": keyframed,
        "seconds": round(time.perf_counter() - started, 1),
        "note": "One mobileclip-class unit vector per clip - the caption through the "
                "pair's text tower, averaged with a fetched clip's keyframe through "
                "the vision tower where the file was already on disk (nothing was "
                "fetched, nothing downloaded). openvid.rs loads this file beside the "
                "index and joins the nearest into a search's candidate pool by "
                "cosine: a linear scan, honest for a few thousand clips and about "
                "half a second for the full 937k x 512 in a release build - the "
                "upgrade path is an IVF or sqlite-vec index over the same rows, not "
                "a service. Rebuild it when the index's version changes; the ids "
                "are the index's own.",
    }


def _has_vaapi(ff):
    """Whether this ffmpeg carries the VAAPI encoder and the machine has
    the render node it needs. The device check is part of presence: an
    encoder with no /dev/dri node behind it is not a GPU this call can
    reach, and pretending otherwise is a failed encode dressed as a
    feature."""
    device = os.environ.get("FUNCUT_VAAPI_DEVICE", "/dev/dri/renderD128")
    if not os.path.exists(device):
        return False
    rc, out, _ = _run([ff, "-hide_banner", "-encoders"], 20)
    return rc == 0 and "h264_vaapi" in (out or b"").decode("utf-8", "replace")


def _pick_from(have_vaapi, spec, env=""):
    """The overlay's encoder, chosen from what the machine actually has.

    `gpu` in the spec is auto (the default), on or off; the environment
    FUNCUT_OVERLAY_ENCODER (auto, libx264, h264_vaapi) is the operator's
    pin. Off in the call wins over everything; the environment's
    libx264 beats the call's auto (the operator knows their machine);
    on with no VAAPI falls back to libx264 with a note that says so,
    because a clip that encodes beats a refusal that does not.
    """
    want = str(spec.get("gpu", "auto")).strip().lower()
    if want in ("true", "yes", "1"):
        want = "on"
    elif want in ("false", "no", "0"):
        want = "off"
    if want not in ("auto", "on", "off"):
        want = "auto"
    env = (env or "auto").strip().lower()
    if want == "off" or env == "libx264":
        return {"encoder": "libx264", "gpu": False, "note": ""}
    if have_vaapi:
        return {
            "encoder": "h264_vaapi",
            "gpu": True,
            "device": os.environ.get("FUNCUT_VAAPI_DEVICE", "/dev/dri/renderD128"),
            "note": "",
        }
    note = (
        "gpu was asked for but this machine has no VAAPI encoder or render "
        "node; encoded with libx264 instead"
        if want == "on"
        else ""
    )
    return {"encoder": "libx264", "gpu": False, "note": note}


def _encoder_pick(ff, spec):
    """[`_pick_from`], asking the machine what it has."""
    return _pick_from(_has_vaapi(ff), spec, os.environ.get("FUNCUT_OVERLAY_ENCODER", ""))


def _hw_init(pick):
    """The args that give the filter graph a VAAPI device to upload to,
    empty when the encode stays in software."""
    if not pick.get("gpu"):
        return []
    return ["-init_hw_device", f"vaapi=va:{pick['device']}", "-filter_hw_device", "va"]


def _codec_args(pick, crf):
    """The video codec tail. VAAPI takes a constant QP where libx264 takes
    a crf; the two scales are close enough that passing the number
    straight through is the honest mapping, and the reply says which
    encoder ran so the number can be read for what it is."""
    if pick.get("gpu"):
        return ["-c:v", "h264_vaapi", "-qp", str(crf)]
    return ["-c:v", "libx264", "-preset", "medium", "-crf", str(crf), "-pix_fmt", "yuv420p"]


def overlay(spec):
    """Composite an RGBA PNG bake over real footage (or a colour plate).

    This is the honest answer to the alpha problem: the app's sidecar
    encoders write opaque video, and FFmpeg's WebM muxer in the wild often
    drops VP9's AlphaMode. Rather than pretend, we honour the comp's
    transparency at the compositing step and hand back an opaque, correct
    piece of footage that plays anywhere. The original RGBA sequence is
    left untouched.

    The encode rides the machine's own GPU when it has one: h264_vaapi on
    every Linux box with a VAAPI driver, the frames uploaded once and the
    encoder fed in hardware. The compositing arithmetic itself stays in
    software - an overlay of two planes is trivial next to the encode,
    and keeping it in the filter graph keeps the path honest on the
    machines that have no GPU at all, which is half of what this fork is
    for.
    """
    import glob
    ff, fp = _tools(spec)
    pick = _encoder_pick(ff, spec)
    frames_dir = spec.get("frames") or spec.get("dir")
    out = spec.get("out")
    if not frames_dir or not out:
        return {"ok": False, "error": "overlay needs `frames` (the bake's frames/ dir) and `out`"}
    names = sorted(glob.glob(os.path.join(frames_dir, "[0-9][0-9][0-9][0-9].png")))
    if not names:
        return {"ok": False, "error": f"no 0001.png-style frames in {frames_dir}"}
    fps = max(1.0, min(120.0, float(spec.get("fps", 30))))
    count = len(names)
    duration = count / fps
    at = max(0.0, float(spec.get("at", 0.0)))
    crf = int(spec.get("crf", 18))
    plate = spec.get("plate")
    width = int(spec.get("width", 0) or 0)
    height = int(spec.get("height", 0) or 0)
    if plate:
        if not (width and height):
            size = _probe_size(fp, plate)
            if not size:
                return {"ok": False, "error": f"could not read the plate's frame size: {plate}"}
            width, height = size
        plate_duration = probe_duration(fp, plate)
    else:
        if not (width and height):
            return {"ok": False, "error": "without a `plate`, give `width` and `height`"}
        plate_duration = at + duration
    width = max(2, width // 2 * 2)
    height = max(2, height // 2 * 2)
    pattern = os.path.join(frames_dir, "%04d.png")
    shift = f"setpts=PTS+{at:.4f}/TB," if at > 0 else ""
    ov = (
        f"[1:v]{shift}scale={width}:{height}:force_original_aspect_ratio=decrease,"
        f"format=rgba,setsar=1[ov]"
    )
    place = (
        f"x={spec.get('x', '(W-w)/2')}:y={spec.get('y', '(H-h)/2')}:"
        f"enable='between(t,{at:.4f},{at + duration:.4f})'"
    )
    # The GPU door: the finished frame is uploaded to the VAAPI device
    # once, as nv12, and the encoder takes it from there. The software
    # path maps the same [v] the graph always ended with.
    if pick.get("gpu"):
        upload = ";[v]format=nv12,hwupload[vout]"
        sink = "[vout]"
    else:
        upload = ""
        sink = "[v]"
    if plate:
        fc = (
            f"[0:v]scale={width}:{height}:force_original_aspect_ratio=increase,"
            f"crop={width}:{height},setsar=1[base];{ov};"
            f"[base][ov]overlay={place}[v]{upload}"
        )
        cmd = [
            ff, "-v", "error", *_hw_init(pick), "-i", plate,
            "-framerate", f"{fps:.6f}",
            "-start_number", "1", "-i", pattern,
            "-filter_complex", fc, "-map", sink, "-map", "0:a?",
        ]
        if plate_duration > 0:
            cmd += ["-t", f"{plate_duration:.4f}"]
        cmd += ["-c:a", "aac", "-b:a", "192k"]
    else:
        colour = str(spec.get("background", "black")).lstrip("#")
        colour = "0x" + colour if all(c in "0123456789abcdefABCDEF" for c in colour) else colour
        fc = f"{ov};[0:v][ov]overlay={place}:shortest=1[v]{upload}"
        cmd = [
            ff, "-v", "error", *_hw_init(pick), "-f", "lavfi",
            "-i", f"color=c={colour}:s={width}x{height}:r={fps:.6f}:d={at + duration:.4f}",
            "-framerate", f"{fps:.6f}", "-start_number", "1", "-i", pattern,
            "-filter_complex", fc, "-map", sink,
        ]
    Path(out).parent.mkdir(parents=True, exist_ok=True)
    cmd += [*_codec_args(pick, crf), "-movflags", "+faststart", "-y", out]
    rc, _, err = _run(cmd, 900)
    if rc != 0:
        return {"ok": False, "error": (err.decode("utf-8", "replace") or "ffmpeg failed")[-1200:]}
    return {
        "ok": True,
        "file": out,
        "frames": count,
        "fps": fps,
        "duration": round(duration, 3),
        "width": width,
        "height": height,
        "plate": plate,
        "encoder": pick["encoder"],
        "gpu": pick["gpu"],
        "gpuNote": pick["note"] or None,
        "note": (
            "The RGBA bake was composited over the plate, so the comp's transparency "
            "was honoured and the result is an opaque H.264 clip ready for media_import "
            "and clip_add. The alpha sequence itself is untouched. VP9/prores alpha "
            "targets are deliberately not claimed: FFmpeg's WebM muxer does not reliably "
            "write AlphaMode, which is why this path exists. The encode ran on the "
            f"{pick['encoder']} encoder" + (" on the machine's GPU" if pick["gpu"] else "") + "."
        ),
    }


def vlm_command(spec):
    if local_vlm is None:
        return {"ok": False, "error": "vlm.py missing from sense runtime"}
    action = spec.get("action", "status")
    try:
        if action == "status":
            return {"ok": True, **local_vlm.status()}
        if action == "park":
            # Stop the loopback llama-server this app started, so a finished
            # run hands its half gigabyte back to the machine. A server an
            # operator configured (FUNCUT_VLM_ENDPOINT, the saved config) is
            # not this app's to stop: `park` in vlm.py only touches the one
            # its own pid file names.
            if not hasattr(local_vlm, "park"):
                return {"ok": True, "parked": {"stopped": False, "note": "this vlm.py has no park; update the sense runtime"}}
            return {"ok": True, "parked": local_vlm.park()}
        if action == "setup":
            p = spec.get("profile", "mini")
            if p not in local_vlm.PROFILES:
                return {"ok": False, "error": f"unknown profile {p}; choose from {list(local_vlm.PROFILES)}"}
            # `setup` rides the reply: the AUTO EDIT's preflight polls this
            # action until a reply carries the key, the same word vlm.py's
            # own setup command always answered with. A proxy that dropped
            # it left a healthy server and a preflight that looped on it.
            return {"ok": True, "setup": True, **local_vlm.start(p)}
        if action == "providers":
            return {
                "ok": True,
                "providers": {
                    name: {
                        "endpoint": p["base"],
                        "model": p["model"],
                        "keyEnv": p["key_env"],
                        "free": p["free"],
                        "keys": p["keys"],
                    }
                    for name, p in getattr(local_vlm, "PROVIDERS", {}).items()
                },
                "note": "every provider speaks the OpenAI dialect; configure one with action 'configure', "
                        "then verify with action 'status'. Model ids drift - check the provider's "
                        "console when scores look odd.",
            }
        if action == "configure":
            if not hasattr(local_vlm, "configure"):
                return {"ok": False, "error": "this vlm.py has no configure; update the sense runtime"}
            entry = local_vlm.configure(
                provider=spec.get("provider"),
                endpoint=spec.get("endpoint"),
                api_key=spec.get("apiKey"),
                model=spec.get("model"),
            )
            # the reply carries the masked key only; the real one stays in
            # vlm.json inside the app's own data dir
            return {"ok": True, "configured": entry}
        if action == "clear":
            removed = local_vlm.clear_config() if hasattr(local_vlm, "clear_config") else False
            return {"ok": True, "cleared": removed}
        return {"ok": False, "error": f"unknown vlm action {action}"}
    except Exception as exc:
        return {"ok": False, "error": f"{type(exc).__name__}: {exc}"}


def emotion_command(spec):
    """The emotion read of the voiceover, proxied to emotion.py: what each
    line FEELS like and what that feeling demands of every layer. Same
    degradation contract as vlm_command - a missing module is an honest
    error, never a crash."""
    if emotion_read is None:
        return {"ok": False, "error": "emotion.py missing from sense runtime"}
    action = str(spec.get("action", "extract"))
    try:
        if action == "template":
            return emotion_read.brand_template()
        if action == "selftest":
            return emotion_read.selftest()
        if action == "extract":
            return emotion_read.extract(spec)
        if action == "brand":
            return emotion_read.brand_apply(spec.get("brand") or {},
                                            spec.get("lines") or [])
        if action == "gate":
            return emotion_read.gate(spec)
        if action == "verify":
            return emotion_read.verify(spec)
        return {"ok": False,
                "error": "action is extract, brand, gate, verify, template or selftest"}
    except Exception as exc:
        return {"ok": False, "error": f"{type(exc).__name__}: {exc}"}


def voice_command(spec):
    """The voiceover read as a score, proxied to voice_signals.py: what each
    line IS as sound - loudness, pauses, rate, pitch, speakers, entities.
    Same degradation contract as emotion_command."""
    if voice_read is None:
        return {"ok": False, "error": "voice_signals.py missing from sense runtime"}
    return voice_read.command(spec)


# The five new families: one cmd each, the spec's `tool` naming the exact
# tool inside the module. Same degradation contract as voice_command.
_FAMILY = {
    "discourse": discourse_read,
    "voiceq": voiceq_read,
    "prosody": prosody_read,
    "audiorepair": audiorepair_read,
    "captions": captions_read,
    "sound": sound_read,
    "soundmodel": soundmodel_read,
    "visual": visual_read,
}


def family_command(cmd, spec):
    module = _FAMILY.get(cmd)
    if module is None:
        return {"ok": False, "error": f"{cmd}.py missing from sense runtime"}
    return module.command(spec)


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["sheet", "critique", "rank", "overlay", "loudness", "rhythm", "track", "vlm", "emotion", "voice", "discourse", "voiceq", "prosody", "audiorepair", "captions", "sound", "soundmodel", "visual", "embed", "embedbuild", "selftest"])
    ap.add_argument("--spec", default="{}")
    args = ap.parse_args()
    try:
        # `--spec -` reads the spec from standard input: a spec carrying real
        # frames is megabytes of base64, and Linux caps one argv string at
        # 128 KiB, so on exactly the content these commands exist for the
        # old argv form died with `Argument list too long`.
        raw = sys.stdin.read() if args.spec == "-" else args.spec
        spec = json.loads(raw)
        if not isinstance(spec, dict):
            raise ValueError("spec must be a JSON object")
        if args.cmd == "sheet":
            out = build_sheet(spec)
        elif args.cmd == "critique":
            out = critique(spec)
        elif args.cmd == "rank":
            out = rank(spec)
        elif args.cmd == "overlay":
            out = overlay(spec)
        elif args.cmd == "loudness":
            ff, _ = _tools(spec)
            # A named platform sets both numbers, unless the caller states
            # one: the mastering door already reads the platform, and a gate
            # that judged a podcast master against -14 failed the mix it was
            # built to deliver. An explicit number outranks the name.
            platform = _platform_target(spec.get("platform"))
            target_lufs = spec.get("targetLufs")
            target_peak = spec.get("targetTruePeakDbtp")
            if platform:
                if target_lufs is None:
                    target_lufs = platform[0]
                if target_peak is None:
                    target_peak = platform[1]
            result = loudness(
                ff,
                spec.get("path", ""),
                float(target_lufs if target_lufs is not None else -14.0),
                float(target_peak if target_peak is not None else -1.0),
            )
            out = result or {"ok": False, "error": "no loudness measurement (is there an audio stream?)"}
            if result:
                out["ok"] = True
        elif args.cmd == "rhythm":
            ff, _ = _tools(spec)
            result = rhythm(ff, spec.get("path", ""), int(spec.get("cuts", 12)), float(spec.get("minGap", 0.35)), spec.get("bpm"))
            out = result or {"ok": False, "error": "no audio to analyse"}
            if result:
                out["ok"] = True
        elif args.cmd == "track":
            out = track(spec)
        elif args.cmd == "vlm":
            out = vlm_command(spec)
        elif args.cmd == "emotion":
            out = emotion_command(spec)
        elif args.cmd == "voice":
            out = voice_command(spec)
        elif args.cmd in ("discourse", "voiceq", "prosody", "audiorepair", "captions",
                          "sound", "soundmodel", "visual"):
            # The family doors shell out to ffmpeg themselves (the repair
            # writers filter through it), and they resolve the binary from
            # FUNCUT_FFMPEG or PATH alone - neither of which carries the
            # pinned static build this process bootstraps for its own
            # loudness and rhythm work. A stock install has no ffmpeg CLI
            # at all, and its one-click repair used to warn out on every
            # take while the other stages worked. The bootstrapped binary
            # is exported before the family's own lookup runs.
            try:
                ff, _ = _tools(spec)
                if ff:
                    os.environ["FUNCUT_FFMPEG"] = ff
            except Exception:
                pass
            out = family_command(args.cmd, spec)
        elif args.cmd == "embed":
            out = embed(spec)
        elif args.cmd == "embedbuild":
            out = embedbuild(spec)
        else:
            # No external dependencies: generate a synthetic gradient sheet and
            # measure it. Proves ffmpeg, PNG encoding and metrics all work.
            tw, th = 64, 36
            buf = bytearray(tw * th * 3)
            for y in range(th):
                for x in range(tw):
                    i = (y * tw + x) * 3
                    buf[i] = int(255 * x / tw)
                    buf[i + 1] = int(255 * y / th)
                    buf[i + 2] = 128
            b64 = base64.b64encode(_png(tw, th, bytes(buf))).decode()
            out = build_sheet({"sources": [
                {"pngB64": b64, "at": 0, "label": "test A"},
                {"pngB64": b64, "at": 1, "label": "test B"},
            ]})
            # The overlay's GPU door, chosen without a GPU in the room: the
            # pick is a pure function of what the machine is said to have,
            # what the call asked for and what the operator pinned, and the
            # command builders are checked against both of its answers.
            gpu = _pick_from(True, {}, "")
            assert gpu["encoder"] == "h264_vaapi" and gpu["gpu"] is True, gpu
            assert _hw_init(gpu) == [
                "-init_hw_device", f"vaapi=va:{gpu['device']}",
                "-filter_hw_device", "va"], _hw_init(gpu)
            assert _codec_args(gpu, 18) == ["-c:v", "h264_vaapi", "-qp", "18"]
            soft = _pick_from(False, {}, "")
            assert soft["encoder"] == "libx264" and soft["gpu"] is False, soft
            assert _hw_init(soft) == [] and soft["note"] == ""
            assert _codec_args(soft, 20) == [
                "-c:v", "libx264", "-preset", "medium", "-crf", "20",
                "-pix_fmt", "yuv420p"]
            # The precedence: off in the call beats VAAPI in the machine,
            # the operator's libx264 beats the call's auto, and on with no
            # VAAPI falls back with the note that says so.
            assert _pick_from(True, {"gpu": "off"}, "h264_vaapi")["gpu"] is False
            assert _pick_from(True, {"gpu": "auto"}, "libx264")["gpu"] is False
            fell = _pick_from(False, {"gpu": "on"}, "")
            assert fell["gpu"] is False and "no VAAPI encoder" in fell["note"], fell
            # Booleans and the misspelled are read, not crashed on.
            assert _pick_from(True, {"gpu": True}, "")["gpu"] is True
            assert _pick_from(True, {"gpu": "nonsense"}, "")["gpu"] is True
            out["gpuPick"] = "ok"
            # The new measurements: per-tile saturation, the aggregate craft
            # fields, and the overexposure the blownFraction always measured
            # but nothing ever consumed.
            assert "saturation" in out["tiles"][0], out["tiles"][0].keys()
            assert "meanSaturation" in out["craft"] and "overexposedFrames" in out["craft"], out["craft"].keys()
            # The dHash must span the whole frame: two images identical in
            # the top rows but different below used to hash the same, and
            # duplicate detection was blind to the lower ~90% of every frame.
            top = bytearray(tw * th * 3)
            for y in range(th):
                for x in range(tw):
                    i = (y * tw + x) * 3
                    top[i] = 90 if y < 6 else (200 if (x // 4) % 2 == 0 else 40)
                    top[i + 1] = top[i]
                    top[i + 2] = top[i]
            below = bytearray(top)
            for y in range(6, th):  # the same stripes, inverted
                for x in range(tw):
                    i = (y * tw + x) * 3
                    below[i] = 40 if (x // 4) % 2 == 0 else 200
                    below[i + 1] = below[i]
                    below[i + 2] = below[i]
            ha = tile_metrics(bytes(top), tw, th)["hash"]
            hb = tile_metrics(bytes(below), tw, th)["hash"]
            assert ha != hb and _hamming(ha, hb) > 0, "the dHash is blind below the top rows again"
            # A pure-white frame is overexposed by the sheet's own rule and
            # carries no colour at all.
            white = bytes([255] * (tw * th * 3))
            wm = tile_metrics(white, tw, th)
            assert wm["blownFraction"] > 0.9 and wm["saturation"] == 0, wm
            wsheet = build_sheet({"sources": [
                {"pngB64": base64.b64encode(_png(tw, th, white)).decode(), "at": 0, "label": "white"},
            ]})
            assert wsheet["craft"]["overexposedFrames"] == 1, wsheet["craft"]
            # The opening-frame hook check: a first tile that is all black
            # costs the hook axis, wherever the rest of the sheet goes.
            black = bytes([6] * (tw * th * 3))
            b64_black = base64.b64encode(_png(tw, th, black)).decode()
            opening_sheet = build_sheet({"sources": [
                {"pngB64": b64_black, "at": 0, "label": "open"},
                {"pngB64": b64, "at": 1, "label": "body"},
            ]})
            clean = heuristic({}, {"craft": opening_sheet["craft"], "tiles": opening_sheet["tiles"]})
            no_opening_check = heuristic({}, {"craft": opening_sheet["craft"], "tiles": []})
            body_only = heuristic({}, {"craft": build_sheet({"sources": [
                {"pngB64": b64, "at": 0, "label": "body"},
                {"pngB64": b64, "at": 1, "label": "body"},
            ]})["craft"], "tiles": []})
            # same craft facts, tiles present or not: the difference IS the
            # opening-frame check, nothing else.
            assert clean["scores"]["hook"] < no_opening_check["scores"]["hook"], (clean["scores"], no_opening_check["scores"])
            assert no_opening_check["scores"]["hook"] < body_only["scores"]["hook"], (no_opening_check["scores"], body_only["scores"])
            # The VLM response parsers are the fragile seam: a tiny model
            # returns markdown fences, empty strings and degenerate scores.
            parsed = _parse_model_json('```json\\n{"hook": 5}\\n```', "test")
            assert parsed["hook"] == 5
            for bad in ("", "no json here", "[]"):
                try:
                    _parse_model_json(bad, "test")
                except ValueError:
                    pass
                else:
                    raise AssertionError(f"accepted a bad VLM response: {bad!r}")
            base_scores = {axis: 6.0 for axis in AXES}
            flags = {"blackFrames": True, "bars": True, "readableText": True,
                     "description": "black empty frame with text"}
            adjusted, reasons = _flag_adjustments(flags, base_scores)
            assert all(abs(adjusted[a] - 6.0) <= 1.0 for a in AXES), adjusted
            assert reasons
            # The loudness parser is only ever exercised against real ffmpeg
            # output in production, so it gets no second chance: feed it the
            # exact shape an ebur128 Summary prints, including the per-frame
            # I: lines an older build emits despite framelog=quiet.
            ebur = (
                "  I: -12.4 LUFS  LRA:  5.7 LU  Peak: -1.8 dBFS\n"
                "  I: -14.1 LUFS  LRA:  6.0 LU  Peak: -1.2 dBFS\n"
                "Summary:\n"
                "  I: -14.8 LUFS  LRA:  6.1 LU  Peak: -0.9 dBFS\n"
            )
            assert _parse_ebur128(ebur) == (-14.8, 6.1, -0.9), _parse_ebur128(ebur)
            assert _parse_ebur128("no summary at all") == (None, None, None)
            # The cut spread: one cut per span of the piece, not the loudest
            # chorus six times - a regression here quietly ruins every
            # beat-aligned edit.
            loud_chorus = [(0.9, t) for t in (10.0, 10.5, 11.0, 11.5, 12.0, 12.5)]
            quiet_elsewhere = [(strength, t) for strength, t in
                               ((0.3, 1.0), (0.2, 5.0), (0.2, 15.0), (0.2, 20.0), (0.2, 25.0), (0.4, 29.0))]
            spread = _pick_cuts(loud_chorus + quiet_elsewhere, 30.0, 6, 0.35)
            assert len(spread) == 6, spread
            assert spread[0] == 1.0 and spread[-1] == 29.0, spread
            assert 10.0 in spread, spread
            assert all(b - a >= 0.35 for a, b in zip(spread, spread[1:])), spread
            # A model reply that answers an array with a bare string must not
            # be iterated into its characters.
            assert _string_list("one note") == ["one note"]
            assert _string_list(["a", "b", ""]) == ["a", "b"]
            assert _string_list(7) == []
            assert _string_list(None) == []
            # The onset curve's first window has no predecessor: the old
            # wrap-around subtraction planted a phantom onset at t=0 for
            # every piece that ended louder than it began.
            assert _onset_curve([]) == []
            assert _onset_curve([0.9]) == [0.0]
            assert _onset_curve([0.2, 0.9, 0.1]) == [0.0, 0.7, 0.0]
            # Integers: 0.3 - 0.2 is 0.09999...8 in IEEE, and the curve
            # must not be tested against arithmetic the floats cannot do.
            assert _onset_curve([1, 2, 4, 2]) == [0.0, 1.0, 2.0, 0.0]
            # 59.97 is one second to midnight, not "00:60.0".
            assert _fmt_time(59.97) == "01:00.0", _fmt_time(59.97)
            assert _fmt_time(119.98) == "02:00.0", _fmt_time(119.98)
            assert _fmt_time(0.0) == "00:00.0"
            # An end-to-end of the beat path when a decoder exists: a click
            # track at 120 BPM must read ~120 BPM with cuts on the beats,
            # never in the silence between them.
            if shutil.which("ffmpeg"):
                import struct as _struct
                import tempfile as _tempfile
                import wave as _wave

                with _tempfile.TemporaryDirectory() as tmp:
                    click = os.path.join(tmp, "click.wav")
                    rate = 8000
                    with _wave.open(click, "w") as handle:
                        handle.setnchannels(1)
                        handle.setsampwidth(2)
                        handle.setframerate(rate)
                        frames = bytearray()
                        for i in range(rate * 8):  # eight seconds
                            phase = (i / rate) % 0.5
                            amp = (
                                int(20000 * max(0.0, 1.0 - phase / 0.03))
                                if phase < 0.03
                                else 100
                            )
                            frames += _struct.pack("<h", amp)
                        handle.writeframes(bytes(frames))
                    ff_bin, _ = _tools({"autoSetup": False})
                    beats = rhythm(ff_bin, click, cuts=8)
                    assert beats and beats["bpm"], beats
                    assert 110.0 <= beats["bpm"] <= 130.0, beats
                    assert beats["cutTimes"], beats
                    for t in beats["cutTimes"]:
                        assert min(t % 0.5, 0.5 - t % 0.5) < 0.1, beats
                out["beatTest"] = "ok"
            # The tracking path, no decoder needed: a bright blob crosses a
            # dark frame from left to right, vanishes for one sample (the
            # occlusion), and a second clip enters late. The path must
            # follow the blob, hold through the occlusion instead of
            # snapping to the centre, and enter from the centre.
            def _blob_frame(fw, fh, bx, by, value=220):
                frame = bytearray(fw * fh * 3)
                for y in range(fh):
                    for x in range(fw):
                        i = (y * fw + x) * 3
                        frame[i] = frame[i + 1] = frame[i + 2] = 30
                if bx is not None:
                    for y in range(max(0, by), min(fh, by + 6)):
                        for x in range(max(0, bx), min(fw, bx + 8)):
                            i = (y * fw + x) * 3
                            frame[i] = frame[i + 1] = frame[i + 2] = value
                return bytes(frame)

            fw, fh = 64, 36
            crossing = [
                {"at": 0.0, "x": 4, "y": 15},
                {"at": 1.0, "x": 16, "y": 15},
                {"at": 2.0, "x": 28, "y": 15},
                {"at": 3.0, "x": None, "y": 15},  # occluded: hold
                {"at": 4.0, "x": 44, "y": 15},
                {"at": 5.0, "x": 56, "y": 15},
            ]
            sources = [{"at": c["at"],
                        "pngB64": base64.b64encode(
                            _png(fw, fh, _blob_frame(fw, fh, c["x"], c["y"]))).decode()}
                       for c in crossing]
            tracked = track({"sources": sources})
            assert tracked.get("ok"), tracked
            assert tracked["moved"], tracked
            xs = [s["x"] for s in tracked["path"]]
            # follows the crossing: the first confident sample is left of
            # the last, and every confident step moves right
            assert xs[0] < -0.2 < 0.2 < xs[-1], xs
            steps = [(a, b) for a, b in zip(xs, xs[1:])]
            assert all(b >= a - 0.02 for a, b in steps), xs
            # the occluded sample holds the position before it, not centre
            assert abs(xs[3] - xs[2]) < 0.06, xs
            assert tracked["path"][3]["held"], tracked["path"][3]
            # keyframes: the first, the turns, the last - never every sample
            assert 2 <= len(tracked["keyframes"]) <= 12, tracked["keyframes"]
            assert tracked["keyframes"][0]["at"] == 0.0, tracked["keyframes"]
            assert tracked["keyframes"][-1]["at"] == 5.0, tracked["keyframes"]
            # a subject that enters late is entered upon from the centre
            late = [dict(s) for s in sources]
            late[0] = {"at": 0.0,
                       "pngB64": base64.b64encode(
                           _png(fw, fh, _blob_frame(fw, fh, None, 15))).decode()}
            entered = track({"sources": late})
            assert entered.get("ok") and entered["path"][0]["x"] == 0.0, entered
            assert entered["keyframes"][0]["x"] == 0.0, entered["keyframes"]
            assert entered["keyframes"][-1]["x"] > 0.2, entered["keyframes"]
            out["trackTest"] = "ok"
            # FALL-03: a hallucination wearing the schema's shape is
            # refused, not blended - non-numeric axes, one value repeated
            # across every axis, and all-zero/all-ten flattery each raise,
            # while a real spread passes.
            for degenerate in (
                {"hook": "8", "story": 7, "rhythm": 6, "shotChoice": 5, "design": 6, "sound": 7},
                {"hook": 7, "story": 7, "rhythm": 7, "shotChoice": 7, "design": 7, "sound": 7},
                {"hook": 0, "story": 0, "rhythm": 0, "shotChoice": 0, "design": 0, "sound": 0},
                {"hook": 10, "story": 10, "rhythm": 10, "shotChoice": 10, "design": 10, "sound": 10},
            ):
                try:
                    _model_scores(degenerate)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f"degenerate scores accepted: {degenerate}")
            honest = _model_scores(
                {"hook": 8, "story": 6, "rhythm": 7, "shotChoice": 5, "design": 6, "sound": 9}
            )
            assert honest["hook"] == 8 and honest["sound"] == 9, honest
            out["degenerateScores"] = "ok"
            # The emotion proxy is the seam between the MCP tool and the
            # reader: prove the wiring here too, not just in emotion.py's
            # own selftest (both run in CI, but only this one proves the
            # dispatch a Rust tool call actually takes).
            if emotion_read is not None:
                probe = emotion_command({"action": "extract",
                                         "script": "You won't believe this."})
                assert probe.get("ok") and probe["lines"][0]["emotion"] == "surprise", probe
                gate_probe = emotion_command({
                    "action": "gate",
                    "segment": {"emotion": "joy", "act": "reveal"},
                    "candidates": [{"index": 0, "caption": "sunlit meadow celebration"}],
                })
                assert gate_probe.get("ok") and gate_probe["order"] == [0], gate_probe
                out["emotionProxy"] = "ok"
            # The vlm setup proxy is the seam the AUTO EDIT's preflight
            # waits on: the spine re-asks `local_vlm setup` until a reply
            # carries `setup`, the word vlm.py's own command answers with.
            # A stubbed start pins the key without paying a server here -
            # the regression was a proxy that returned the start's own
            # shape and left the preflight polling a healthy server.
            if local_vlm is not None:
                real_start = local_vlm.start
                local_vlm.start = lambda *a, **k: {"reused": True}
                try:
                    vlm_probe = vlm_command({"action": "setup", "profile": "mini"})
                finally:
                    local_vlm.start = real_start
                assert vlm_probe.get("ok") and vlm_probe.get("setup") is True, vlm_probe
                out["vlmProxy"] = "ok"
            # The ffmpeg bootstrap is pinned: every asset it can name has
            # a digest, and the URL names one immutable release tag - never
            # a rolling pointer that changes under the bytes somebody
            # verified. An unpinned asset here is a binary the senses would
            # execute that nobody ever looked at.
            assert FFMPEG_BUILDS, "the bootstrap has no builds table"
            for _asset in set(FFMPEG_BUILDS.values()):
                assert _asset in FFMPEG_SHA256, f"unpinned bootstrap asset: {_asset}"
                assert len(FFMPEG_SHA256[_asset]) == 64, _asset
            assert "/releases/download/" in FFMPEG_URL_BASE, FFMPEG_URL_BASE
            assert "latest" not in FFMPEG_URL_BASE, FFMPEG_URL_BASE
            out["ffmpegPin"] = "ok"
            # The semantic-recall pool's file (A8-4): the format is the
            # contract with openvid.rs - its Embeddings::load reads these
            # exact bytes - so the builder proves the shape here. The
            # machinery is the same MobileCLIP2-S0 pair the openvid rerank
            # needs; a machine without the pair or the wheels still proves
            # the refusal is the honest, named one: never a crash, never a
            # zero-filled vector pretending to be an embedding.
            import sqlite3 as _sqlite3
            import tempfile as _tempfile
            with _tempfile.TemporaryDirectory() as _embed_dir:
                _mini = os.path.join(_embed_dir, "openvid-index.sqlite")
                _con = _sqlite3.connect(_mini)
                _con.executescript(
                    "CREATE VIRTUAL TABLE clips_fts USING fts5(caption);\n"
                    "INSERT INTO clips_fts (rowid, caption) VALUES"
                    " (1, 'ocean waves at sunset'), (2, 'city street at night');"
                )
                _con.commit()
                _con.close()
                _built = embedbuild({"index": _mini, "keyframes": False})
                if _built.get("ok"):
                    assert _built["count"] == 2 and _built["dimensions"] >= 1, _built
                    with open(_built["out"], "rb") as _head_file:
                        _head = _head_file.read(20)
                    assert _head[:8] == EMBEDDINGS_MAGIC, _head
                    _version, _dimension, _count = struct.unpack("<III", _head[8:])
                    assert (_version, _count) == (EMBEDDINGS_VERSION, 2), (
                        _version, _dimension, _count)
                    assert (os.path.getsize(_built["out"]) - 20
                            == _count * (8 + _dimension * 4)), _built
                else:
                    assert _built.get("error") and (
                        "rerank" in _built["error"]
                        or _built.get("pip")
                        or "MobileCLIP" in _built["error"]
                    ), _built
                _door = embed({"texts": ["ocean sunset"]})
                if _door.get("ok"):
                    assert (_door["vectors"]
                            and len(_door["vectors"][0]) == _door["dimensions"]), _door
                else:
                    assert _door.get("error") and (
                        "rerank" in _door["error"] or _door.get("pip")
                    ), _door
            out["embeddingsFormat"] = "ok"
            out["selftest"] = True
            out["decoder"] = "pure-python"
            out["vlmParsers"] = "ok"
            out["loudnessParser"] = "ok"
            out["cutSpread"] = "ok"
            out["colourMetrics"] = "ok"
            out["fullFrameHash"] = "ok"
            out["openingCheck"] = "ok"
    except Exception as exc:
        out = {"ok": False, "error": f"{type(exc).__name__}: {exc}"}
    print(json.dumps(out, ensure_ascii=False, separators=(",", ":")), flush=True)


if __name__ == "__main__":
    main()
