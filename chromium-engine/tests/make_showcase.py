#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
Builds the FUNCUT x CHROMIUM showcase: the 60s scene document and its
procedural soundtrack. Needs numpy for the audio half.

    python3 make_showcase.py outdir/

Writes outdir/showcase.json and outdir/score.wav.
"""

import json
import math
import sys
import wave
from pathlib import Path

SR = 44100
BPM = 110.0
BEAT = 60.0 / BPM  # 0.545s
DUR = 60.0

# Section boundaries the motion and the music share.
SECTIONS = [0.0, 4.5, 8.5, 12.5, 16.5, 21.0, 25.0, 29.0, 33.5, 38.0, 42.0, 46.5, 51.0, 55.5, 60.0]

THEME = {
    "colors": ["#6ee7ff", "#a78bfa", "#f472b6", "#34d399"],
    "font": "SpaceGrotesk",
    "text": "#f8fafc",
    "accent": "#6ee7ff",
}


def scene():
    tracks = [
        # ---- ever-present layers
        {"template": "gradient-mesh", "at": 0, "duration": DUR, "z": 0, "params": {"speed": 0.22, "opacity": 0.9}},
        {"template": "particle-field", "at": 0, "duration": DUR, "z": 1, "params": {"count": 70, "speed": 0.5, "link": True, "linkDist": 170, "opacity": 0.8}},
        {"template": "film-grain", "at": 0, "duration": DUR, "z": 90, "params": {"opacity": 0.05}},
        {"template": "vignette", "at": 0, "duration": DUR, "z": 91, "params": {"strength": 0.5}},
        # ---- 1. the title
        {"template": "cinematic-title", "at": 0.2, "duration": 4.1, "z": 10,
         "params": {"kicker": "FUNCUT PRESENTS", "title": "CHROMIUM MOTION",
                    "subtitle": "the web platform - deterministic"}},
        # ---- 2. kinetic type, two waves
        {"template": "kinetic-type", "at": 4.5, "duration": 4.0, "z": 10,
         "params": {"words": ["HTML", "CSS", "JAVASCRIPT"]}},
        {"template": "kinetic-type", "at": 8.5, "duration": 4.0, "z": 10,
         "params": {"words": ["SVG", "CANVAS", "WEBGL"]}},
        # ---- 3. the numbers
        {"template": "stats-triptych", "at": 12.5, "duration": 4.0, "z": 10,
         "params": {"stats": [{"value": 117, "label": "MCP TOOLS", "suffix": ""},
                              {"value": 22, "label": "AUTO-EDIT STAGES", "suffix": ""},
                              {"value": 100, "label": "CSS SUPPORT", "suffix": "%"}]}},
        # ---- 4. the people
        {"template": "lower-third", "at": 16.5, "duration": 4.5, "z": 10,
         "params": {"name": "FUNCUT EDITOR", "role": "MOTION ENGINE UPGRADED"}},
        # ---- 5. chapter two
        {"template": "chapter-chip", "at": 21.0, "duration": 4.0, "z": 10,
         "params": {"number": "02", "label": "THE ENGINE"}},
        {"template": "barcode-scan", "at": 21.0, "duration": 4.0, "z": 9},
        # ---- 6. neon promise
        {"template": "neon-outline", "at": 25.0, "duration": 4.0, "z": 10,
         "params": {"text": "DETERMINISTIC"}},
        # ---- 7. the speed
        {"template": "stat-counter", "at": 29.0, "duration": 4.5, "z": 10,
         "params": {"label": "frames per second on a laptop", "to": 141, "suffix": ""}},
        {"template": "rhythm-bars", "at": 29.0, "duration": 4.5, "z": 9, "params": {"count": 24, "energy": 0.9}},
        # ---- 8. the words
        {"template": "quote-card", "at": 33.5, "duration": 4.5, "z": 10,
         "params": {"quote": "The best render engine is the whole web platform.",
                    "author": "- the funcut book"}},
        # ---- 9. the mark
        {"template": "logo-sting", "at": 38.0, "duration": 3.6, "z": 10, "params": {"text": "FC"}},
        {"template": "hud-frame", "at": 37.6, "duration": 6.9, "z": 95,
         "params": {"label": "FUNCUT://CHROMIUM-ENGINE"}},
        # ---- 10. the burst
        {"template": "bold-impact", "at": 42.0, "duration": 4.5, "z": 10, "params": {"text": "FULL POWER", "shake": 1}},
        {"template": "confetti-burst", "at": 42.35, "duration": 3.2, "z": 11, "params": {"count": 130, "at": 0.1}},
        {"template": "light-sweep", "at": 42.0, "duration": 4.5, "z": 12, "params": {"at": 0.45}},
        {"template": "rhythm-bars", "at": 42.0, "duration": 4.5, "z": 9, "params": {"count": 30, "energy": 1.2}},
        # ---- 11. the glitch
        {"template": "glitch-text", "at": 46.5, "duration": 4.5, "z": 10,
         "params": {"text": "ZERO COMPROMISES", "intensity": 1}},
        # ---- 12. the ticker
        {"template": "marquee-words", "at": 51.0, "duration": 4.5, "z": 8, "params": {"word": "MAX CREATIVITY ", "rows": 5}},
        {"template": "ticker", "at": 51.0, "duration": 4.5, "z": 10,
         "params": {"items": ["ONE CLICK", "ONE EDIT", "HTML + CSS + JS", "ZERO COMPROMISES"], "position": "bottom", "speed": 26}},
        # ---- 13. the close
        {"template": "cta-subscribe", "at": 55.5, "duration": 4.5, "z": 10,
         "params": {"text": "FUNCUT x CHROMIUM", "sub": "one click. one edit."}},
    ]
    return {
        "width": 1920, "height": 1080, "fps": 30, "duration": DUR,
        "background": "#05060c", "theme": THEME, "tracks": tracks,
    }


# ---------------------------------------------------------------- sound
def note_hz(semi):
    return 440.0 * (2.0 ** (semi / 12.0))


def synth():
    import numpy as np

    n = int(DUR * SR)
    t = np.arange(n) / SR
    pad = np.zeros(n)
    bass = np.zeros(n)
    lead = np.zeros(n)

    # Chords (semitones from A4): Am9, Fmaj7, Cmaj9, G6 — warm, open.
    chords = [
        [0, 3, 7, 14, 19],      # A C E B E
        [-4, 0, 4, 12, 16],     # F A C A E
        [3, 7, 14, 19, 22],     # C E B E G
        [-2, 2, 9, 14, 17],     # G B G B D
    ]
    bar = BEAT * 4
    chord_span = bar * 2  # 8 beats per chord

    # slow attack pad voice
    def voice(freq, at, dur, amp, attack=0.8):
        i0, i1 = int(at * SR), min(n, int((at + dur) * SR))
        if i1 <= i0:
            return
        tt = np.arange(i1 - i0) / SR
        env = np.minimum(1.0, tt / attack) * np.minimum(1.0, (dur - tt) / max(0.2, dur * 0.25))
        vib = 1.0 + 0.0025 * np.sin(2 * np.pi * 0.7 * tt + freq)
        wave_ = (np.sin(2 * np.pi * freq * tt * vib)
                 + 0.35 * np.sin(2 * np.pi * freq * 2 * tt + 0.7)
                 + 0.15 * np.sin(2 * np.pi * freq * 3 * tt + 1.4)) / 1.5
        pad[i0:i1] += amp * env * wave_

    at = 0.0
    ci = 0
    while at < DUR:
        chord = chords[ci % len(chords)]
        dur = min(chord_span, DUR - at)
        for k, semi in enumerate(chord):
            voice(note_hz(semi - 12), at, dur, 0.10 - 0.012 * k, attack=1.1)
        # sub bass: root, one octave down, gated by a slow pulse
        root = note_hz(chord[0] - 24)
        i0 = int(at * SR)
        i1 = min(n, int((at + dur) * SR))
        tt = np.arange(i1 - i0) / SR
        pulse = (np.sin(2 * np.pi * root * tt)
                 + 0.4 * np.sin(2 * np.pi * root * 2 * tt + 0.3))
        gate = 0.55 + 0.45 * np.sin(2 * np.pi * (BPM / 60.0 / 2) * tt - math.pi / 2)
        bass[i0:i1] += 0.16 * pulse * gate
        # lead shimmer: sparse arpeggio in the last half of the video
        if at > 25:
            for a, semi in enumerate(chord[1:]):
                la = at + a * BEAT + 0.5 * BEAT
                li0 = int(la * SR)
                li1 = min(n, li0 + int(0.9 * SR))
                if li1 <= li0:
                    continue
                lt = np.arange(li1 - li0) / SR
                lenv = np.exp(-lt * 5.5) * np.minimum(1.0, lt / 0.01)
                lead[li0:li1] += 0.045 * lenv * np.sin(2 * np.pi * note_hz(semi + 12) * lt)
        at += dur
        ci += 1

    # Kick: every beat, sidechain carrier.
    kick_env = np.zeros(n)
    kick = np.zeros(n)
    beat_i = 0
    at = 0.0
    while at < DUR - 0.1:
        i0 = int(at * SR)
        length = int(0.24 * SR)
        i1 = min(n, i0 + length)
        tt = np.arange(i1 - i0) / SR
        freq = 105 * np.exp(-tt * 22) + 44
        kick[i0:i1] += 0.62 * np.exp(-tt * 16) * np.sin(2 * np.pi * freq * tt)
        # exponential duck curve for the sidechain
        duck_end = min(n, i0 + int(0.42 * SR))
        dt = np.arange(duck_end - i0) / SR
        kick_env[i0:duck_end] = np.maximum(kick_env[i0:duck_end],
                                           np.exp(-dt * 6.5))
        beat_i += 1
        at = beat_i * BEAT

    # Hats on the offbeat eighths, soft.
    rng_state = [123456789]
    def rnd():
        rng_state[0] = (1103515245 * rng_state[0] + 12345) % (2 ** 31)
        return rng_state[0] / 2 ** 31
    noise = np.array([rnd() * 2 - 1 for _ in range(int(0.05 * SR))])
    hat = np.zeros(n)
    eighth = BEAT / 2
    k = 0
    at = eighth
    while at < DUR - 0.1:
        i0 = int(at * SR)
        i1 = min(n, i0 + len(noise))
        if i1 > i0:
            amp = 0.055 if k % 2 == 0 else 0.03
            hat[i0:i1] += amp * noise[: i1 - i0] * np.exp(-np.arange(i1 - i0) / SR * 70)
        k += 1
        at += eighth

    # Section accents: a soft rising whoosh into each boundary, an impact on it.
    accents = np.zeros(n)
    for b in SECTIONS[1:-1]:
        i0 = int((b - 0.65) * SR)
        i1 = int((b + 0.5) * SR)
        if i0 < 0:
            continue
        i1 = min(n, i1)
        tt = np.arange(i1 - i0) / SR
        sweep = np.sin(2 * np.pi * (220 + 900 * np.maximum(0, tt - 0.65) / 0.65) * tt) * 0.5
        env = np.where(tt < 0.65, (tt / 0.65) ** 2.4, np.exp(-(tt - 0.65) * 7))
        accents[i0:i1] += 0.05 * env * (sweep if tt.max() > 0 else 0)
    impacts = np.zeros(n)
    for b, amp in ((0.0, 0.5), (42.0, 0.42), (55.5, 0.55)):
        i0 = int(b * SR)
        i1 = min(n, i0 + int(1.4 * SR))
        tt = np.arange(i1 - i0) / SR
        boom = np.sin(2 * np.pi * (60 * np.exp(-tt * 3.5) + 38) * tt) * np.exp(-tt * 2.6)
        impacts[i0:i1] += amp * boom

    # Sidechain: duck everything but the kick at each beat.
    duck = 1.0 - 0.42 * kick_env
    mix = (pad * 1.0 + bass * 0.9 + lead * 1.0) * duck + kick * 1.0 + hat * duck + accents + impacts

    # Master: gentle soft clip, fades, and a final swell out.
    fade_in = np.minimum(1.0, t / 0.8)
    fade_out = np.minimum(1.0, (DUR - t) / 3.2)
    mix *= fade_in * fade_out
    mix = np.tanh(mix * 1.1) * 0.85

    # Stereo: hair of width via a 6ms Haas on the high shimmer.
    left = mix
    right = np.concatenate([np.zeros(int(0.006 * SR)), mix])[:n]
    stereo = np.stack([left, right], axis=1)
    peak = np.abs(stereo).max()
    if peak > 0.98:
        stereo *= 0.98 / peak

    return (stereo * 32767).astype("<i2")


def write_wav(path, stereo):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(stereo.tobytes())


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    out.mkdir(parents=True, exist_ok=True)
    doc = scene()
    (out / "showcase.json").write_text(json.dumps(doc, indent=2))
    print("scene:", out / "showcase.json", "-", len(doc["tracks"]), "tracks")
    try:
        stereo = synth()
        write_wav(out / "score.wav", stereo)
        print("score:", out / "score.wav", "-", round(DUR), "s")
    except ImportError:
        print("score: numpy missing - run pip install numpy for the soundtrack")


if __name__ == "__main__":
    main()
