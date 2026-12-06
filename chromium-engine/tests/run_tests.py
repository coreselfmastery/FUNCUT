#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
The chromium engine's own conformance suite.

Checks the geneva CLI protocol contract end to end, on the same timeline
shapes concat-motion emits. Run from anywhere:

    python3 tests/run_tests.py

Every check prints PASS/FAIL; the exit code is nonzero when any failed.
"""

import json
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ENGINE = HERE.parent / "geneva-chromium"

FAILURES = []


def check(name, ok, detail=""):
    print("%-58s %s%s" % (name, "PASS" if ok else "FAIL", (" - " + detail) if detail and not ok else ""))
    if not ok:
        FAILURES.append(name)


def run(*args, cwd=None):
    """Run the engine once; a child killed by a signal gets one retry -
    sandbox and CI environments sometimes reap rapid process churn, and a
    reaped child says nothing about the engine itself."""
    for attempt in (1, 2):
        proc = subprocess.run([str(ENGINE)] + list(args), capture_output=True, text=True,
                              cwd=str(cwd) if cwd else None, timeout=600)
        if proc.returncode >= 0:
            return proc
        print("     (child killed by signal %d, retrying)" % -proc.returncode)
    return proc


def report_ok(proc):
    try:
        return json.loads(proc.stdout.strip()).get("ok", False)
    except Exception:
        return False


def png_color_type(path):
    data = Path(path).read_bytes()
    return struct.unpack(">B", data[25:26])[0]


def main():
    work = Path(tempfile.mkdtemp(prefix="gc-tests-"))
    timeline = json.loads((HERE / "timeline_protocol.json").read_text())

    # --version: first digit token must start with major 1
    proc = run("--version")
    tokens = proc.stdout.split()
    version = next((t for t in tokens if t[0].isdigit()), "")
    check("version reports a major-1 semver", version.startswith("1."), proc.stdout)

    # validate with probe
    proc = run("--format", "json", "validate", "timeline_protocol.json", "--probe", cwd=HERE)
    check("validate --probe passes", report_ok(proc) and proc.returncode == 0, proc.stdout[:200])

    # validate catches a broken timeline
    broken = work / "broken.json"
    broken.write_text(json.dumps({"geneva": "1.1", "output": {"width": 10}}))
    proc = run("--format", "json", "validate", "broken.json", cwd=work)
    check("validate refuses a broken document", not report_ok(proc), proc.stdout[:200])

    # full PNG sequence: 90 frames, 1-based names, RGBA
    out = work / "seq"
    proc = run("--format", "json", "render", "timeline_protocol.json", "-o", str(out / "%04d.png"), cwd=HERE)
    frames = sorted(out.glob("*.png")) if out.is_dir() else []
    check("render writes a 1-based png sequence", len(frames) == 90 and frames[0].name == "0001.png",
          "%d frames" % len(frames))
    check("frames carry an alpha channel", frames and png_color_type(frames[0]) == 6,
          "color type %s" % (png_color_type(frames[0]) if frames else "?"))

    # partial range render (the incremental seam's --frames a..b)
    part = work / "part"
    proc = run("--format", "json", "render", "timeline_protocol.json", "-o", str(part / "%04d.png"),
               "--frames", "10..20", cwd=HERE)
    pframes = sorted(part.glob("*.png")) if part.is_dir() else []
    check("partial --frames honors the range", len(pframes) == 10 and pframes[0].name == "0011.png",
          "%d frames, first %s" % (len(pframes), pframes[0].name if pframes else "-"))

    # frame verb matches the sequence at the same t (same-history determinism)
    fresh = work / "fresh.png"
    run("--format", "json", "frame", "timeline_protocol.json", "-o", str(fresh), "--at", "1s", cwd=HERE)
    check("frame verb answers at a time", fresh.is_file() and fresh.stat().st_size > 1000)
    # determinism: the same fresh render twice is byte-identical
    fresh2 = work / "fresh2.png"
    run("--format", "json", "frame", "timeline_protocol.json", "-o", str(fresh2), "--at", "1s", cwd=HERE)
    check("same-history renders are byte-identical", fresh.read_bytes() == fresh2.read_bytes())

    # plan verb: parts with 0-based exclusive ranges, every part >= 2s, audio only when beds exist
    proc = run("--format", "json", "plan", "timeline_protocol.json", "--parts", "3", "--output", "reel.mp4", cwd=HERE)
    plan = json.loads(proc.stdout or "{}")
    parts = plan.get("parts", [])
    ok = (plan.get("ok") and parts and parts[0]["frames"][0] == 0
          and parts[-1]["frames"][1] == 90
          and all(p["frames"][1] - p["frames"][0] >= 60 for p in parts)
          and "audio" not in plan)
    check("plan splits into 2s-minimum parts", ok, proc.stdout[:200])

    # reel timeline with audio: render a video part, an audio part, and join
    reel = json.loads(json.dumps(timeline))
    reel["output"]["duration"] = "2s"
    reel["output"]["encode"] = {"container": "mp4", "video": {"codec": "h264", "crf": 20}}
    reel["assets"] = {"score": {"src": "assets/score.wav", "kind": "audio"}}
    reel["audio"] = [{"id": "bed.score", "clips": [{"asset": "score", "start": "0s", "duration": "2s",
                                                    "gain_db": -6, "fade_in": "0.2s", "fade_out": "0.3s"}]}]
    reel_dir = work / "reel"
    (reel_dir / "assets").mkdir(parents=True)
    (reel_dir / "timeline.json").write_text(json.dumps(reel))
    # a 2s 440hz tone as the bed asset
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i",
                    "sine=frequency=440:duration=2", "-c:a", "pcm_s16le", str(reel_dir / "assets/score.wav")],
                   check=True, capture_output=True)
    proc = run("--format", "json", "plan", "timeline.json", "--parts", "2", "--output", "reel.mp4", cwd=reel_dir)
    plan = json.loads(proc.stdout or "{}")
    check("plan names the audio part when beds exist", plan.get("audio", {}).get("output") == "audio.mp4", proc.stdout[:200])
    p1, p2 = work / "p1.mp4", work / "p2.mp4"
    r1 = run("--format", "json", "render", "timeline.json", "-o", str(p1), "--frames", "0..30", cwd=reel_dir)
    r2 = run("--format", "json", "render", "timeline.json", "-o", str(p2), "--frames", "30..60", cwd=reel_dir)
    check("farm video parts render", p1.is_file() and p2.is_file() and report_ok(r1) and report_ok(r2),
          (r1.stderr or "")[-200:])
    audio = work / "audio.mp4"
    ra = run("--format", "json", "render", "timeline.json", "-o", str(audio), "--audio-only", cwd=reel_dir)
    check("audio-only part renders", audio.is_file() and report_ok(ra), (ra.stderr or "")[-200:])
    joined = work / "joined.mp4"
    rj = run("--format", "json", "join", "timeline.json", str(p1), str(p2), "--audio", str(audio),
             "-o", str(joined), cwd=reel_dir)
    check("join stitches parts with audio", joined.is_file() and report_ok(rj), (rj.stderr or "")[-200:])
    probe = subprocess.run(["ffprobe", "-v", "quiet", "-print_format", "json", "-show_streams", str(joined)],
                           capture_output=True, text=True)
    if probe.returncode == 0:
        streams = json.loads(probe.stdout or "{}").get("streams", [])
        kinds = sorted(s.get("codec_type") for s in streams)
        check("joined file has video and audio streams", kinds == ["audio", "video"], str(kinds))
    else:
        # ffprobe is not everywhere; ask ffmpeg itself what the file holds.
        info = subprocess.run(["ffmpeg", "-hide_banner", "-i", str(joined)], capture_output=True, text=True)
        text = info.stderr
        has_video = "Video:" in text
        has_audio = "Audio:" in text
        check("joined file has video and audio streams", has_video and has_audio, text[-300:])

    # full reel render (video+audio in one go)
    full = work / "full.mp4"
    rf = run("--format", "json", "render", "timeline.json", "-o", str(full), cwd=reel_dir)
    check("full reel render muxes audio", full.is_file() and report_ok(rf), (rf.stderr or "")[-200:])

    # scene system
    proc = run("scene", "list")
    catalog = json.loads(proc.stdout or "{}").get("templates", [])
    check("scene catalog lists templates", len(catalog) >= 44, "%d templates" % len(catalog))
    # the newer families must all be present - the catalog is the contract
    # the AI director prompts from, so an id that went missing matters
    ids = {t.get("id") for t in catalog}
    newer = {"word-cascade", "split-flap", "glyph-wave", "bar-race", "line-draw", "radial-gauge",
             "contour-lines", "hex-plexus", "bokeh-drift", "dot-wave", "bounce-stickers", "beat-pulse",
             "parallax-depth", "orbit-cards", "write-on", "morph-blob"}
    check("catalog carries the newer template families", newer <= ids, "missing: %s" % sorted(newer - ids))

    # the clip door: `scene clip <id>` resolves any template AND any
    # framework preset into the ready timeline html clip the Rust side
    # bakes - the seam the auto edit pipeline drives. The reply needs no
    # browser, the module must be valid JSON-embedded JS, and an unknown
    # id is the honest refusal.
    clip = run("scene", "clip", "cinematic-title", "--duration", "4",
               "--params", '{"title": "CLIP DOOR", "kicker": "FUNCUT"}')
    clip_doc = json.loads(clip.stdout or "{}")
    clip_ok = (
        clip_doc.get("ok")
        and clip_doc.get("kind") == "template"
        and clip_doc["timelineClip"]["source"]["module"]
        and clip_doc["timelineClip"]["source"]["params"]["title"] == "CLIP DOOR"
    )
    check("scene clip resolves a template to a timeline clip", clip_ok, (clip.stderr or "")[-200:])
    preset_clip = run("scene", "clip", "three-dolly", "--duration", "3")
    preset_doc = json.loads(preset_clip.stdout or "{}")
    check("scene clip resolves a framework preset",
          preset_doc.get("ok") and preset_doc.get("kind") == "preset"
          and preset_doc["timelineClip"]["source"]["frameworks"],
          (preset_clip.stderr or "")[-200:])
    unknown = run("scene", "clip", "no-such-scene")
    check("scene clip refuses an unknown id", not report_ok(unknown), "")

    # the clip a template resolves to must RENDER through the timeline
    # door: the module instantiates the template inside an ordinary html
    # clip, so the director's bake path is proven end to end.
    clip_doc2 = json.loads(run("scene", "clip", "typewriter", "--duration", "2",
                               "--params", '{"text": "the clip door renders"}').stdout or "{}")
    timeline = {
        "geneva": "1.1",
        "output": {"width": 640, "height": 360, "fps": 24, "duration": "2s",
                    "background": "#00000000"},
        "layers": [{"id": "scene", "clips": [clip_doc2["timelineClip"]]}],
    }
    scene_clip_dir = work / "clipdoor"
    scene_clip_dir.mkdir()
    (scene_clip_dir / "timeline.json").write_text(json.dumps(timeline))
    pngs = scene_clip_dir / "frames"
    rc = run("--format", "json", "render", "timeline.json", "-o", str(pngs / "%04d.png"),
             cwd=scene_clip_dir)
    frames = sorted(pngs.glob("*.png")) if pngs.exists() else []
    check("the scene clip renders through the timeline door",
          len(frames) == 48 and report_ok(rc), (rc.stderr or "")[-300:])

    demo = work / "demo.json"
    run("scene", "demo", "-o", str(demo))
    # a compact 4s slice of the demo keeps the suite fast on slow machines
    demo_doc = json.loads(demo.read_text())
    demo_doc["duration"] = 4
    demo_doc["width"], demo_doc["height"] = 1280, 720
    demo_doc["tracks"] = [t for t in demo_doc["tracks"] if (t["at"] or 0) < 4]
    demo.write_text(json.dumps(demo_doc))
    scene_video = work / "demo.mp4"
    rs = run("scene", "render", str(demo), "-o", str(scene_video))
    check("scene demo renders to video", scene_video.is_file() and report_ok(rs), (rs.stderr or "")[-300:])

    # explain + guide
    check("explain answers a code", "keyframe" in run("explain", "E303").stdout)
    check("guide answers a topic", "keyframes" in run("guide", "keyframes").stdout)

    # -- the free-composition layer (the framework shelf) ------------------
    manifest = ENGINE.parent / "vendor" / "manifest.json"
    if manifest.is_file():
        proc = run("frameworks")
        try:
            shelf = json.loads(proc.stdout or "{}")
            libs = shelf.get("libraryCount", 0)
        except Exception:
            libs = 0
        check("frameworks verb lists the shelf", libs >= 20, "%d libraries" % libs)

        proc = run("frameworks", "--probe")
        try:
            probe = json.loads(proc.stdout or "{}")
            ok_imports = probe.get("summary", {}).get("importsOk", 0)
            total_imports = probe.get("summary", {}).get("importsTotal", 0)
            page = (probe.get("probe") or {}).get("page") or {}
        except Exception:
            ok_imports = total_imports = 0
            page = {}
        check("every shelf import loads in a live page",
              total_imports > 0 and ok_imports == total_imports,
              "%d/%d imports" % (ok_imports, total_imports))
        check("the probe reports WebGL2", bool(page.get("webgl2")), str(page)[:120])

        # the all-frameworks compendium, squeezed for speed
        free = work / "free.json"
        run("scene", "demo", "--free", "--quick", "-o", str(free))
        free_doc = json.loads(free.read_text())
        code_tracks = sum(1 for t in free_doc["tracks"] if t.get("code"))
        libs_used = {fw for t in free_doc["tracks"] for fw in (t.get("frameworks") or [])}
        check("the free demo composes 14 code tracks", code_tracks == 14, "%d tracks" % code_tracks)
        check("the free demo spends 18+ shelf libraries", len(libs_used) >= 18, "%d libraries" % len(libs_used))
        free_doc["duration"] = 3.2  # a fast slice: the first three segments
        free_doc["tracks"] = [t for t in free_doc["tracks"] if (t["at"] or 0) < 3.2]
        free.write_text(json.dumps(free_doc))
        free_video = work / "free.mp4"
        rf = run("scene", "render", str(free), "-o", str(free_video))
        check("the free scene renders to video", free_video.is_file() and report_ok(rf), (rf.stderr or "")[-300:])

        # a module clip on a geneva timeline (the protocol door)
        mod_timeline = {
            "output": {"width": 320, "height": 180, "fps": 12, "duration": "1.5s"},
            "layers": [{"clips": [{
                "start": "0s", "duration": "1.5s",
                "source": {"kind": "html", "width": "100%", "height": "100%",
                           "module": "const d = document.createElement('div');"
                                     "d.textContent = 'TS ' + (ctx.W) + 'x' + (ctx.H) + ' t=' + (0).toFixed(1);"
                                     "d.style.cssText = 'position:absolute;left:20px;top:20px;color:#0ff;font:bold 28px monospace';"
                                     "ctx.root.appendChild(d);"
                                     "geneva.onFrame((t) => { d.textContent = 'TS ' + ctx.W + 'x' + ctx.H + ' t=' + t.toFixed(1); });",
                           "lang": "ts", "frameworks": []},
            }]}],
        }
        mod_dir = work / "module-timeline"
        mod_dir.mkdir()
        (mod_dir / "timeline.json").write_text(json.dumps(mod_timeline))
        mod_png = work / "module-frame.png"
        rm1 = run("--format", "json", "frame", "timeline.json", "-o", str(mod_png), "--at", "1s", cwd=mod_dir)
        check("a timeline html module clip renders", mod_png.is_file() and mod_png.stat().st_size > 400 and report_ok(rm1),
              (rm1.stderr or "")[-200:])

        # a broken module must refuse loudly, not render a silent blank
        bad = dict(mod_timeline)
        bad["layers"] = [{"clips": [{
            "start": "0s", "duration": "1s",
            "source": {"kind": "html", "width": "100%", "height": "100%",
                       "module": "const x: number = 'this is not a number' + undeclaredThing;",
                       "lang": "ts", "frameworks": []},
        }]}]
        (mod_dir / "timeline.json").write_text(json.dumps(bad))
        rb = run("--format", "json", "frame", "timeline.json", "-o", str(work / "bad.png"), "--at", "0.5s", cwd=mod_dir)
        check("a broken module fails the build loudly",
              rb.returncode != 0 and "module" in (rb.stdout + rb.stderr),
              (rb.stdout or "")[:160])
    else:
        print("framework shelf not pinned on this machine - skipping the free-composition checks")

    print()
    if FAILURES:
        print("FAILED:", len(FAILURES))
        for name in FAILURES:
            print("  -", name)
        return 1
    print("all checks passed")
    shutil.rmtree(work, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
