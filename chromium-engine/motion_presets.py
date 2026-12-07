#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
motion_presets — the framework-backed motion preset library.

The scene templates (templates.js) are the plain-JSON creativity surface;
this file is the shelf-backed half: ready-made free-composition modules —
real code, spending the vendored libraries - that the AI director or a
human can drop into a scene document (a track's `code`) or a timeline
html clip (a source's `module`) verbatim. Every preset follows the seek
law the authoring guide teaches: a frame is a pure function of t.

    scene presets                 -> the catalog (id, frameworks, params)
    scene preset <id>             -> the ready-to-paste JSON, both doors

The presets, one per capability:

    three-dolly      three.js camera dolly + orbit over depth layers
    gsap-text-path   GSAP TextPlugin typing + MotionPathPlugin flight
    d3-beat-chart    d3 bars that pulse on the timeline's emphasis beats
    matter-stickers  matter-js sticker chips released on the beat grid
    curtains-shot    curtains.gl displacement/blur transition between shots
    tone-emphasis    Tone.js beat grid + the duck curve emphasis would draw

Beat and emphasis times arrive as params (seconds, from the editor's own
beat/emphasis readings) - never via the wall clock, so every preset stays
byte-deterministic under the frozen virtual clock.
"""

import json

# --- three.js: camera dolly + orbit over layered depth planes ------------
THREE_DOLLY = r'''
import * as THREE from "three";
// the camera move: a slow dolly-in with an orbiting eye over layered
// depth planes - the classic parallax B-roll move, a pure function of t.
const renderer = new THREE.WebGLRenderer({ antialias: false });
renderer.setSize(ctx.W, ctx.H);
renderer.setPixelRatio(1);
ctx.root.appendChild(renderer.domElement);
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(50, ctx.W / ctx.H, 0.1, 100);
const p = ctx.params || {};
const layers = Math.max(2, Math.min(6, p.layers || 4));
const colors = (p.colors && p.colors.length) ? p.colors : ["#6ee7ff", "#a78bfa", "#f472b6"];
for (let i = 0; i < layers; i++) {
  // each layer is its own gradient skyline - a B-roll stand-in the shelf
  // renders identically everywhere; a stage with real plates points
  // params.plates at image assets instead
  const canvas = document.createElement("canvas");
  canvas.width = 1024; canvas.height = 512;
  const g = canvas.getContext("2d");
  const grad = g.createLinearGradient(0, 0, 0, 512);
  grad.addColorStop(0, colors[i % colors.length] + "18");
  grad.addColorStop(1, colors[i % colors.length] + "00");
  g.fillStyle = grad;
  g.fillRect(0, 0, 1024, 512);
  g.fillStyle = colors[(i + 1) % colors.length];
  for (let b = 0; b < 14; b++) {
    const bw = 46 + (b * 53 % 97);
    const bh = 60 + (b * 97 % 211);
    g.globalAlpha = 0.10 + 0.14 * (1 - i / layers);
    g.fillRect(b * 76 + (i * 31 % 40), 512 - bh, bw, bh);
  }
  const mesh = new THREE.Mesh(
    new THREE.PlaneGeometry(14 * (1 + i * 0.55), 7 * (1 + i * 0.55)),
    new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(canvas), transparent: true })
  );
  mesh.position.set((i % 2 ? -0.6 : 0.6) * i, 0, -1.2 - i * 2.2);
  scene.add(mesh);
}
geneva.onFrame((t) => {
  const enter = Math.min(1, Math.max(0, (t - 0.3) / 1.2));
  const ease = 1 - Math.pow(1 - enter, 3);
  camera.position.z = 3.6 - 1.5 * ease + Math.sin(t * 0.32) * 0.22; // dolly
  camera.position.x = Math.sin(t * 0.21) * 0.85;                     // orbit
  camera.position.y = 0.25 + Math.cos(t * 0.17) * 0.3;
  camera.lookAt(0, 0, -3);
  renderer.render(scene, camera);
});
'''

# --- GSAP: TextPlugin typing + MotionPathPlugin flight -------------------
GSAP_TEXT_PATH = r'''
// gsap owns the timing: one paused timeline that types the headline on
// (TextPlugin) and flies a token along a motion path (MotionPathPlugin);
// every frame seeks the timeline to t - it never plays.
const wrap = document.createElement("div");
wrap.style.cssText = "position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;font-family:Montserrat,sans-serif;";
ctx.root.appendChild(wrap);
const title = document.createElement("div");
title.style.cssText = "font-size:" + Math.round(ctx.H * 0.12) + "px;font-weight:900;letter-spacing:0.02em;color:#f8fafc;";
wrap.appendChild(title);
const sub = document.createElement("div");
sub.style.cssText = "font-size:" + Math.round(ctx.H * 0.028) + "px;font-weight:700;letter-spacing:0.4em;color:#6ee7ff;margin-top:2.4vh;";
sub.textContent = "GSAP - TYPED AND FLOWN";
wrap.appendChild(sub);
const lane = document.createElement("div");
lane.style.cssText = "position:absolute;left:8%;right:8%;top:12%;height:70%;pointer-events:none;";
ctx.root.appendChild(lane);
const token = document.createElement("div");
token.textContent = "\u27A4";
token.style.cssText = "position:absolute;font-size:" + Math.round(ctx.H * 0.05) + "px;color:#f472b6;";
lane.appendChild(token);

const tl = gsap.timeline({ paused: true });
tl.to(title, { text: { text: "MOTION, TYPED", delimiter: "" }, duration: 1.6, ease: "none" }, 0.3);
tl.fromTo(token, { opacity: 0 }, { opacity: 1, duration: 0.2 }, 0.4);
tl.to(token, {
  // the flight: one cubic bezier across the lane's own box
  motionPath: {
    path: [
      { x: 0.05, y: 0.7 }, { x: 0.3, y: 0.1 }, { x: 0.6, y: 0.85 }, { x: 0.95, y: 0.25 },
    ].map((pt) => ({ x: pt.x * lane.offsetWidth, y: pt.y * lane.offsetHeight })),
    type: "cubic",
  },
  duration: Math.max(0.6, ctx.duration - 0.8), ease: "power1.inOut",
}, 0.5);
geneva.onFrame((t) => { tl.time(Math.min(t, tl.duration()), true); });
'''

# --- d3: bars that pulse on the timeline's emphasis beats ----------------
D3_BEAT_CHART = r'''
// d3 joins data to marks; the emphasis beats (params.beats, seconds - or
// a bpm grid) lift every bar exactly when the timeline's markers land.
const p = ctx.params || {};
const data = (p.rows && p.rows.length ? p.rows : [
  { label: "HTML", value: 82 }, { label: "CSS", value: 64 }, { label: "JS", value: 96 },
  { label: "SVG", value: 71 }, { label: "GLSL", value: 58 }, { label: "WASM", value: 88 },
]).slice(0, 10);
const beatGrid = (times) => {
  if (times && times.length) return times.map(Number);
  const bpm = Number(p.bpm) || 110;
  const out = [];
  for (let t = 0; t < (ctx.duration || 5) + 1e-9; t += 60 / bpm) out.push(t);
  return out;
};
const beats = beatGrid(p.beats);
const svg = d3.create("svg").attr("width", ctx.W).attr("height", ctx.H);
ctx.root.appendChild(svg.node());
const margin = { top: ctx.H * 0.22, right: ctx.W * 0.08, bottom: ctx.H * 0.12, left: ctx.W * 0.1 };
const x = d3.scaleBand().domain(data.map((d) => d.label))
  .range([margin.left, ctx.W - margin.right]).padding(0.34);
const y = d3.scaleLinear().domain([0, 100]).range([ctx.H - margin.bottom, margin.top]);
const axis = svg.append("g").attr("transform", "translate(0," + (ctx.H - margin.bottom) + ")")
  .call(d3.axisBottom(x).tickSize(0).tickPadding(14));
axis.select(".domain").attr("stroke", "rgba(255,255,255,0.18)");
axis.selectAll("text").attr("fill", "rgba(248,250,252,0.75)")
  .attr("font-size", ctx.H * 0.026).attr("font-weight", "700");
svg.append("text").attr("x", margin.left).attr("y", ctx.H * 0.12)
  .attr("fill", "#94a3b8").attr("font-size", ctx.H * 0.03).attr("letter-spacing", "0.25em")
  .text((p.label || "D3 - BEAT SYNCED").toUpperCase());
const bars = svg.append("g").selectAll("rect").data(data).join("rect")
  .attr("x", (d) => x(d.label)).attr("width", x.bandwidth()).attr("rx", x.bandwidth() / 3)
  .attr("fill", (d, i) => ["#6ee7ff", "#a78bfa", "#f472b6"][i % 3]);
const labels = svg.append("g").selectAll("text.val").data(data).join("text")
  .attr("text-anchor", "middle").attr("font-size", ctx.H * 0.026).attr("font-weight", "800")
  .attr("fill", "#e2e8f0");
geneva.onFrame((t) => {
  // the emphasis envelope: decaying pulses summed over every past beat
  let env = 0;
  for (const b of beats) if (t >= b) env += Math.exp(-6 * (t - b));
  env = Math.min(1, env);
  data.forEach((d, i) => {
    const grow = Math.min(1, Math.max(0, (t - i * 0.08) / 1.0));
    const eased = 1 - Math.pow(1 - grow, 3);
    const v = Math.min(100, d.value * (0.72 + 0.08 * env) * eased);
    bars.filter((_, j) => j === i).attr("y", y(v)).attr("height", ctx.H - margin.bottom - y(v));
    labels.filter((_, j) => j === i).attr("x", x(d.label) + x.bandwidth() / 2)
      .attr("y", y(v) - 10).attr("opacity", eased).text(Math.round(d.value * eased));
  });
});
'''

# --- matter-js: sticker chips released on the beat grid ------------------
MATTER_STICKERS = r'''
// matter-js 2D physics: sticker chips released exactly on the emphasis
// beats, replayed from zero every frame at a fixed dt - the seek law.
const p = ctx.params || {};
const words = (p.stickers && p.stickers.length ? p.stickers : ["BOOM", "WOW", "NICE", "GO!", "YES!"]).slice(0, 12);
const beats = (p.beats && p.beats.length ? p.beats.map(Number) : [0.15]);
const engine = Matter.Engine.create({ gravity: { x: 0, y: 1.4 } });
const W = ctx.W, H = ctx.H;
const floor = Matter.Bodies.rectangle(W / 2, H + 30, W * 1.6, 60, { isStatic: true });
const walls = [
  Matter.Bodies.rectangle(-30, H / 2, 60, H * 2, { isStatic: true }),
  Matter.Bodies.rectangle(W + 30, H / 2, 60, H * 2, { isStatic: true }),
];
const chips = words.map((word, i) => {
  const w = Math.max(60, word.length * H * 0.030 + H * 0.05);
  const h = H * 0.075;
  const body = Matter.Bodies.rectangle(
    W * (0.12 + 0.76 * (((i * 61.7) % 97) / 97)), -H * (0.2 + 0.5 * (((i * 37) % 53) / 53)),
    w, h, { restitution: 0.52, friction: 0.05, isStatic: true }
  );
  return {
    word, w, h, body,
    home: { x: body.position.x, y: body.position.y, angle: (((i * 29) % 30) - 15) * Math.PI / 180 },
    rel: beats.length > 1 ? beats[i % beats.length] : beats[0] + i * 0.2,
    released: false,
  };
});
for (const c of chips) Matter.Body.setAngle(c.body, c.home.angle);
Matter.Composite.add(engine.world, [floor].concat(walls).concat(chips.map((c) => c.body)));
// the DOM mirrors the bodies: a chip renders exactly where physics put it
const nodes = chips.map((c, i) => {
  const d = document.createElement("div");
  d.textContent = c.word;
  d.style.cssText = "position:absolute;left:0;top:0;padding:" + H * 0.014 + "px " + H * 0.026 + "px;" +
    "border-radius:" + H * 0.018 + "px;font:900 " + Math.round(H * 0.036) + "px Montserrat, sans-serif;" +
    "color:#0b0d14;white-space:nowrap;opacity:0;transform-origin:50% 50%;" +
    "background:linear-gradient(135deg," + ["#6ee7ff", "#a78bfa", "#f472b6", "#fbbf24"][i % 4] + ",#ffffff);" +
    "box-shadow:0 " + H * 0.01 + "px " + H * 0.026 + "px rgba(0,0,0,0.4);";
  ctx.root.appendChild(d);
  return d;
});
function resetSim() {
  chips.forEach((c) => {
    Matter.Body.setStatic(c.body, true);
    Matter.Body.setPosition(c.body, { x: c.home.x, y: c.home.y });
    Matter.Body.setAngle(c.body, c.home.angle);
    Matter.Body.setVelocity(c.body, { x: 0, y: 0 });
    Matter.Body.setAngularVelocity(c.body, 0);
    c.released = false;
  });
}
const dt = 1 / 60;
geneva.onFrame((t) => {
  // replay from zero at a fixed dt: any frame, any order, the same bounce
  resetSim();
  let now = 0;
  while (now + dt <= t + 1e-9) {
    now += dt;
    chips.forEach((c) => {
      if (!c.released && now >= c.rel) { c.released = true; Matter.Body.setStatic(c.body, false); }
    });
    Matter.Engine.update(engine, dt * 1000);
  }
  chips.forEach((c, i) => {
    nodes[i].style.opacity = c.released ? "1" : "0";
    nodes[i].style.transform =
      "translate(" + (c.body.position.x - c.w / 2) + "px," + (c.body.position.y - c.h / 2) + "px)" +
      " rotate(" + (c.body.angle * 180 / Math.PI) + "deg)";
  });
});
'''

# --- curtains.gl: displacement/blur transition between two shots ----------
CURTAINS_SHOT = r'''
// curtains.gl: a WebGL displacement + directional blur transition
// between two shots. Each shot is a plane; the fragment shader bends and
// smears its own pixels exactly while the transition is hot - progress
// is a pure function of t, never the wall clock.
const p = ctx.params || {};
const box = "position:absolute;left:8%;top:24%;width:84%;height:52%;display:flex;align-items:center;justify-content:center;" +
  "font:900 " + Math.round(ctx.H * 0.08) + "px Montserrat, sans-serif;color:#fff;border-radius:" + ctx.H * 0.03 + "px;";
const shotA = document.createElement("div");
shotA.textContent = p.labelA || "SHOT A";
shotA.style.cssText = box + "background:linear-gradient(120deg,#0ea5e9,#6366f1);";
ctx.root.appendChild(shotA);
const shotB = document.createElement("div");
shotB.textContent = p.labelB || "SHOT B";
shotB.style.cssText = box + "background:linear-gradient(120deg,#f472b6,#f59e0b);";
ctx.root.appendChild(shotB);

const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.cssText = "position:absolute;inset:0;";
ctx.root.appendChild(canvas);
const curtains = new Curtains({ canvas, alpha: true, pixelRatio: 1, watchScroll: false });
curtains.onError(() => {});
const VS = "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }";
const FS = [
  "precision mediump float;",
  "uniform sampler2D uSampler; uniform float uProgress; uniform float uAlpha; uniform float uDir;",
  "varying vec2 vTextureCoord;",
  "void main() {",
  "  vec2 uv = vTextureCoord;",
  "  float s = 4.0 * uProgress * (1.0 - uProgress);",   // strength peaks mid
  "  float n = sin(uv.y * 21.0 + uProgress * 6.28) * 0.5 + sin(uv.x * 17.0 - uProgress * 4.0) * 0.5;",
  "  uv.x += n * s * uDir * 0.055;",
  "  vec4 color = vec4(0.0); float total = 0.0;",
  "  for (int i = 0; i < 5; i++) {",                    // the directional smear
  "    float f = (float(i) - 2.0) / 2.0;",
  "    float w = 1.0 - abs(f) * 0.4;",
  "    color += texture2D(uSampler, uv + vec2(f * s * uDir * 0.02, 0.0)) * w;",
  "    total += w;",
  "  }",
  "  gl_FragColor = vec4(color.rgb / total, uAlpha);",
  "}",
].join("\n");
function shotPlane(host, dir) {
  return new Plane(curtains, host, {
    vertexShader: VS, fragmentShader: FS, transparent: true,
    uniforms: {
      uProgress: { name: "uProgress", type: "1f", value: 0 },
      uAlpha: { name: "uAlpha", type: "1f", value: 1 },
      uDir: { name: "uDir", type: "1f", value: dir },
    },
  });
}
const planeB = shotPlane(shotB, -1);   // under: the incoming shot
const planeA = shotPlane(shotA, 1);    // over: the outgoing shot
const t0 = Number(p.at) || 0.4;
const span = Math.max(0.6, Number(p.span) || 1.4);
geneva.onFrame((t) => {
  const u = Math.min(1, Math.max(0, (t - t0) / span));
  const eased = u * u * (3 - 2 * u);   // smoothstep, in-shader hot at mid
  planeA.uniforms.uProgress.value = eased;
  planeA.uniforms.uAlpha.value = 1 - eased;
  planeB.uniforms.uProgress.value = eased;
  planeB.uniforms.uAlpha.value = eased;
});
'''

# --- Tone.js: the beat grid + the emphasis duck curve --------------------
TONE_EMPHASIS = r'''
// Tone.js owns the grid: the Transport carries the bpm, Tone.Time turns
// note names into seconds, and the emphasis markers (params.emphasis)
// mark the beats that matter. What you see is what would be heard: the
// duck curve a sidechain would draw over the track.
const p = ctx.params || {};
Tone.Transport.bpm.value = Number(p.bpm) || 110;
const beat = Tone.Time("4n").toSeconds();
const emphasis = (p.emphasis && p.emphasis.length ? p.emphasis : [0.5, 1.5, 2.4, 3.2]).map(Number);
const span = Math.max(2, Number(p.span) || 4);
const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.cssText = "position:absolute;inset:0;";
ctx.root.appendChild(canvas);
const g = canvas.getContext("2d");
const laneX = ctx.W * 0.08, laneW = ctx.W * 0.84;
const laneTop = ctx.H * 0.3, laneH = ctx.H * 0.5;
const lookahead = 1.2;                       // seconds of grid ahead of the playhead
const duckAt = (tt) => {                     // the duck curve at time tt
  let v = 0;
  for (let b = 0; b + 1e-9 <= tt + span; b += beat) {
    if (tt >= b) v += Math.exp(-5 * (tt - b));
  }
  emphasis.forEach((e) => { if (tt >= e) v += 1.4 * Math.exp(-4 * (tt - e)); });
  return Math.min(1, v);
};
geneva.onFrame((t) => {
  g.clearRect(0, 0, ctx.W, ctx.H);
  // the lane: seconds to pixels, playhead pinned at 1/3
  const px = laneW / (span + lookahead);
  const xOf = (tt) => laneX + (tt - t + lookahead) * px;
  g.fillStyle = "#94a3b8";
  g.font = "700 " + Math.round(ctx.H * 0.03) + "px Inter, sans-serif";
  g.fillText("TONE " + Tone.Transport.bpm.value + " BPM - 4n = " + beat.toFixed(3) + "s - " +
    "emphasis at " + emphasis.join("s, ") + "s", laneX, ctx.H * 0.16);
  // beats in the window; emphasized ones stand taller
  for (let b = Math.max(0, Math.floor((t - lookahead) / beat) * beat); b <= t + span; b += beat) {
    const x = xOf(b);
    const emph = emphasis.some((e) => Math.abs(e - b) < beat * 0.25);
    const hot = emph && t >= b && t < b + beat;
    g.fillStyle = hot ? "#fbbf24" : emph ? "#f472b6" : "rgba(148,163,184,0.55)";
    g.fillRect(x - 1.5, laneTop + laneH * 0.5, 3, laneH * (emph ? 0.5 : 0.3));
  }
  // the duck curve: drawn across the window from the emphasis math
  g.strokeStyle = "#6ee7ff";
  g.lineWidth = 3;
  g.beginPath();
  for (let s = 0; s <= span + lookahead; s += 1 / 30) {
    const tt = t - lookahead + s;
    if (tt < 0) continue;
    const x = laneX + s * px;
    const y = laneTop + laneH - duckAt(tt) * laneH * 0.72;
    g.lineTo(x, y);
  }
  g.stroke();
  // the playhead
  g.fillStyle = "#f8fafc";
  g.fillRect(laneX + lookahead * px, laneTop - ctx.H * 0.03, 3, laneH + ctx.H * 0.06);
  const nowDuck = duckAt(t);
  g.fillStyle = "rgba(110,231,255,0.14)";
  g.fillRect(laneX, laneTop + laneH - nowDuck * laneH * 0.72, lookahead * px, nowDuck * laneH * 0.72);
});
'''


PRESETS = [
    {
        "id": "three-dolly",
        "name": "Three.js Camera Dolly",
        "tags": ["camera", "background", "3d"],
        "lang": "js",
        "frameworks": ["three"],
        "description": "a three.js camera dolly-in with a slow orbit over layered depth planes - the parallax B-roll move",
        "params": {"layers": 4, "colors": None},
        "code": THREE_DOLLY,
    },
    {
        "id": "gsap-text-path",
        "name": "GSAP Typed + Flowing Text",
        "tags": ["title", "type"],
        "lang": "js",
        "frameworks": ["gsap", "gsap-text", "gsap-motionpath"],
        "description": "GSAP TextPlugin types a headline on while MotionPathPlugin flies a token along a cubic bezier - one paused timeline, seeked",
        "params": {},
        "code": GSAP_TEXT_PATH,
    },
    {
        "id": "d3-beat-chart",
        "name": "D3 Beat-Synced Bars",
        "tags": ["data", "chart"],
        "lang": "js",
        "frameworks": ["d3"],
        "description": "a d3 bar chart whose bars grow, count up and pulse exactly on the timeline's emphasis beats",
        "params": {"rows": None, "beats": None, "bpm": 110, "label": None},
        "code": D3_BEAT_CHART,
    },
    {
        "id": "matter-stickers",
        "name": "Matter.js Sticker Drop",
        "tags": ["physics", "effect"],
        "lang": "js",
        "frameworks": ["matter-js"],
        "description": "matter-js sticker chips released on the beat grid, bouncing off walls and floor - replayed from zero every frame",
        "params": {"stickers": None, "beats": None},
        "code": MATTER_STICKERS,
    },
    {
        "id": "curtains-shot",
        "name": "Curtains.gl Shot Transition",
        "tags": ["transition", "webgl", "shader"],
        "lang": "js",
        "frameworks": ["curtains"],
        "description": "a WebGL displacement + directional-blur transition between two B-roll shots, hot exactly mid-transition",
        "params": {"labelA": "SHOT A", "labelB": "SHOT B", "at": 0.4, "span": 1.4},
        "code": CURTAINS_SHOT,
    },
    {
        "id": "tone-emphasis",
        "name": "Tone.js Emphasis Grid",
        "tags": ["audio", "data"],
        "lang": "js",
        "frameworks": ["tone"],
        "description": "Tone.js carries the bpm; the beat grid and the sidechain duck curve the emphasis markers would draw",
        "params": {"bpm": 110, "emphasis": [0.5, 1.5, 2.4, 3.2], "span": 4},
        "code": TONE_EMPHASIS,
    },
]

_BY_ID = {p["id"]: p for p in PRESETS}
PRESET_IDS = frozenset(_BY_ID)


def preset_catalog():
    """The shelf rows of the preset library (code excluded - the catalog is for choosing)."""
    return [
        {
            "id": p["id"], "name": p["name"], "tags": p["tags"],
            "frameworks": p["frameworks"], "lang": p["lang"],
            "description": p["description"], "params": p["params"],
        }
        for p in PRESETS
    ]


def preset_track(preset_id, at=0.0, duration=5.0, z=10, params=None):
    """One ready-to-paste scene track for a preset (the `code` door)."""
    preset = _BY_ID.get(preset_id)
    if preset is None:
        raise KeyError("unknown preset %r - the shelf: %s" % (preset_id, ", ".join(_BY_ID)))
    merged = dict(preset["params"])
    if params:
        merged.update(params)
    track = {
        "code": preset["code"], "lang": preset["lang"], "frameworks": list(preset["frameworks"]),
        "at": at, "duration": duration, "z": z,
    }
    if merged:
        track["params"] = merged
    return track


def preset_timeline_clip(preset_id, at=0.0, duration=5.0, params=None):
    """One ready-to-paste timeline html clip for a preset (the `module` door).

    The geneva-protocol integration: the same code the scene spends, riding
    a timeline clip - width/height 100% so the module owns the frame.
    """
    preset = _BY_ID.get(preset_id)
    if preset is None:
        raise KeyError("unknown preset %r" % preset_id)
    merged = dict(preset["params"])
    if params:
        merged.update(params)
    source = {
        "kind": "html", "width": "100%", "height": "100%",
        "module": preset["code"], "lang": preset["lang"],
        "frameworks": list(preset["frameworks"]),
    }
    if merged:
        source["params"] = merged
    return {
        "start": "%gs" % at, "duration": "%gs" % duration,
        "source": source,
    }


def preset_scene(preset_id, width=640, height=360, fps=24, duration=3.2):
    """A tiny standalone demo scene carrying one preset - the test shape."""
    return {
        "width": width, "height": height, "fps": fps, "duration": duration,
        "background": "#07070c",
        "theme": {
            "colors": ["#6ee7ff", "#a78bfa", "#f472b6"],
            "font": "Inter", "text": "#f8fafc", "accent": "#6ee7ff",
        },
        "tracks": [preset_track(preset_id, at=0.0, duration=duration, z=10)],
    }


if __name__ == "__main__":
    import sys
    out = sys.argv[1] if len(sys.argv) > 1 else "motion-presets.json"
    Path_ = __import__("pathlib").Path
    Path_(out).write_text(json.dumps({"ok": True, "presets": preset_catalog()}, indent=2))
    print(json.dumps({"ok": True, "out": out, "presets": len(PRESETS)}))
