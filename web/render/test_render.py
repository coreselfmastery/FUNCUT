#!/usr/bin/env python3
"""End-to-end test for render_edl.py: generate media, build an EDL, render, verify."""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
WORK = HERE / "render-test"
MEDIA = WORK / "media"
MEDIA.mkdir(parents=True, exist_ok=True)


def sh(cmd, **kw):
    proc = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if proc.returncode != 0:
        print("CMD FAILED:", " ".join(map(str, cmd)))
        print(proc.stderr[-3000:])
        sys.exit(1)
    return proc


# 1. generate test media
vid1 = MEDIA / "a-clip.mp4"
sh(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error",
    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=6",
    "-f", "lavfi", "-i", "sine=frequency=440:duration=6",
    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", str(vid1)])
img1 = MEDIA / "a-still.png"
sh(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error",
    "-f", "lavfi", "-i", "gradients=size=640x360:duration=1", "-frames:v", "1", str(img1)])
print("media generated:", vid1.stat().st_size, "and", img1.stat().st_size, "bytes")

# 2. build the EDL (same schema the browser saves)
project = {
    "format": "funcut-web-project/1",
    "meta": {"name": "Cloud render selftest", "fps": 30, "width": 1280, "height": 720, "background": "#000000"},
    "tracks": [
        {"id": "t1", "kind": "overlay", "name": "Overlay", "muted": False, "hidden": False, "clips": [
            {
                "id": "c1", "type": "text", "name": "Title",
                "src": None, "start": 0.1, "duration": 2.2, "inPoint": 0,
                "x": 0, "y": 0, "scale": 1, "rotation": 0, "opacity": 1,
                "fx": {"brightness": 1, "contrast": 1, "saturate": 1, "hue": 0, "blur": 0, "grayscale": 0},
                "volume": 1, "muted": False, "inAnim": "pop", "outAnim": "fade", "animDur": 0.5,
                "text": {"content": "FUNCUT CLOUD RENDER\nself-test", "family": "sans", "weight": 900,
                         "size": 56, "color": "#ffffff", "bg": True, "bgColor": "#0568FD", "bgAlpha": 0.7,
                         "stroke": 0, "strokeColor": "#000000", "shadow": True, "align": "center",
                         "lineHeight": 1.25, "letterSpacing": 0, "width": 80},
            },
            {
                "id": "c2", "type": "text", "name": "Lower third",
                "src": None, "start": 2.6, "duration": 2.0, "inPoint": 0,
                "x": -0.18, "y": 0.3, "scale": 1, "rotation": 0, "opacity": 1,
                "fx": {"brightness": 1, "contrast": 1, "saturate": 1, "hue": 0, "blur": 0, "grayscale": 0},
                "volume": 1, "muted": False, "inAnim": "slide-left", "outAnim": "fade", "animDur": 0.4,
                "text": {"content": "slide-in lower third", "family": "sans", "weight": 700,
                         "size": 36, "color": "#ffffff", "bg": True, "bgColor": "#000000", "bgAlpha": 0.55,
                         "stroke": 0, "strokeColor": "#000000", "shadow": False, "align": "left",
                         "lineHeight": 1.2, "letterSpacing": 0, "width": 60},
            },
        ]},
        {"id": "t2", "kind": "video", "name": "Main", "muted": False, "hidden": False, "clips": [
            {
                "id": "c3", "type": "video", "name": "a-clip.mp4",
                "src": {"kind": "asset", "mediaId": "m1", "url": None, "name": "a-clip.mp4"},
                "start": 0, "duration": 3.0, "inPoint": 0.5,
                "x": 0, "y": 0, "scale": 1, "rotation": 0, "opacity": 1,
                "fx": {"brightness": 1.05, "contrast": 1.1, "saturate": 1.35, "hue": 10, "blur": 0, "grayscale": 0},
                "volume": 0.7, "muted": False, "inAnim": "fade", "outAnim": "none", "animDur": 0.4,
            },
            {
                "id": "c4", "type": "image", "name": "a-still.png",
                "src": {"kind": "asset", "mediaId": "m2", "url": None, "name": "a-still.png"},
                "start": 3.2, "duration": 1.8, "inPoint": 0,
                "x": 0, "y": 0, "scale": 0.8, "rotation": 0, "opacity": 0.95,
                "fx": {"brightness": 1, "contrast": 1, "saturate": 1, "hue": 0, "blur": 0, "grayscale": 0},
                "volume": 1, "muted": False, "inAnim": "fade", "outAnim": "fade", "animDur": 0.5,
            },
        ]},
        {"id": "t3", "kind": "audio", "name": "Audio", "muted": False, "hidden": False, "clips": [
            {
                "id": "c5", "type": "audio", "name": "bed",
                "src": {"kind": "asset", "mediaId": "m1", "url": None, "name": "a-clip.mp4"},
                "start": 0.2, "duration": 3.0, "inPoint": 2.0,
                "x": 0, "y": 0, "scale": 1, "rotation": 0, "opacity": 1,
                "fx": {"brightness": 1, "contrast": 1, "saturate": 1, "hue": 0, "blur": 0, "grayscale": 0},
                "volume": 0.4, "muted": False, "inAnim": "fade", "outAnim": "fade", "animDur": 0.5,
            },
        ]},
    ],
}
edl = WORK / "selftest.funcut.json"
edl.write_text(json.dumps(project, indent=1))

# 3. run the renderer (mp4, then webm, then gif)
for fmt in ("mp4", "webm", "gif"):
    out = WORK / f"out.{fmt}"
    proc = subprocess.run(
        [sys.executable, str(HERE / "render_edl.py"),
         "--project", str(edl), "--media-dir", str(MEDIA),
         "--format", fmt, "--quality", "draft", "--out", str(out)],
        capture_output=True, text=True)
    print(f"--- render_edl.py {fmt} rc={proc.returncode}")
    print((proc.stdout or "")[-1500:])
    if proc.returncode != 0:
        print((proc.stderr or "")[-3000:])
        sys.exit(1)
    if not out.exists() or out.stat().st_size < 2000:
        print(f"FAIL: {fmt} output too small"); sys.exit(1)
    probe = json.loads(sh(["ffprobe", "-v", "error", "-print_format", "json",
                           "-show_streams", "-show_format", str(out)]).stdout)
    v = next((s for s in probe["streams"] if s["codec_type"] == "video"), None)
    a = next((s for s in probe["streams"] if s["codec_type"] == "audio"), None)
    dur = float(probe["format"]["duration"])
    print(f"    {fmt}: {out.stat().st_size} bytes, {dur:.2f}s, video={v['codec_name']} {v['width']}x{v['height']}, audio={a['codec_name'] if a else None}")

# 4. sanity: frames at 1s and 4s differ from black
for t in ("1.0", "4.2"):
    frame = WORK / f"frame-{t}.png"
    sh(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error",
        "-ss", t, "-i", str(WORK / "out.mp4"), "-frames:v", "1", str(frame)])
    if frame.stat().st_size < 5000:
        print(f"FAIL: frame at {t}s looks blank ({frame.stat().st_size} bytes)"); sys.exit(1)
    print(f"frame at {t}s: {frame.stat().st_size} bytes (non-blank)")

print("ALL RENDER TESTS PASSED")
