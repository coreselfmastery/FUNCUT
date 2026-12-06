#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
free_showcase — the all-frameworks compendium scene.

One video where every library on the vendored shelf does a segment of
real work: three.js GLSL background, React + Tailwind titles, GSAP
kinetic type, PixiJS particles, D3 data, p5.js flow fields, paper.js
vectors, anime.js stagger grids, opentype.js glyph work, a Tone.js
composition timeline, React Three Fiber + drei 3D, R3F + Rapier WASM
physics, curtains.gl shaders with matter-js 2D physics, and a
lottie + React outro - TypeScript, TSX and plain ESM side by side,
all deterministic, all one timeline.

Every module follows the seek law: a frame is a pure function of t.
`quick=True` squeezes it to a low-res 24fps slice for fast tests.
"""

import json


def _tr(at, duration, z, lang, frameworks, code, params=None):
    track = {"code": code, "lang": lang, "frameworks": frameworks,
             "at": at, "duration": duration, "z": z}
    if params:
        track["params"] = params
    return track


# --- three.js: a GLSL gradient-noise background, the whole video long ----
THREE_BG = r'''
import * as THREE from "three";
const renderer = new THREE.WebGLRenderer({ antialias: false });
renderer.setSize(ctx.W, ctx.H);
ctx.root.appendChild(renderer.domElement);
const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
const scene = new THREE.Scene();
const uniforms = { u_time: { value: 0 }, u_res: { value: new THREE.Vector2(ctx.W, ctx.H) } };
scene.add(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({
  uniforms,
  vertexShader: "void main(){ gl_Position = vec4(position, 1.0); }",
  fragmentShader: [
    "precision highp float;",
    "uniform float u_time; uniform vec2 u_res;",
    "vec3 pal(float t){ return 0.5 + 0.5 * cos(6.28318 * (t + vec3(0.0, 0.33, 0.67))); }",
    "float hash(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }",
    "void main(){",
    "  vec2 uv = gl_FragCoord.xy / u_res;",
    "  vec2 p = uv * 3.0;",
    "  float t = u_time * 0.22;",
    "  float v = 0.0;",
    "  for (int i = 0; i < 4; i++){",
    "    float fi = float(i) + 1.0;",
    "    v += sin(p.x * fi * 0.7 + t * fi + hash(vec2(fi, 1.0)) * 6.28) *",
    "         cos(p.y * fi * 0.9 - t * fi * 0.8);",
    "  }",
    "  v = v / 4.0;",
    "  vec3 col = pal(0.55 + v * 0.2 + uv.y * 0.07);",
    "  col *= 0.30 + 0.28 * v;",
    "  gl_FragColor = vec4(col, 1.0);",
    "}",
  ].join("\\n"),
})));
chromium.onFrame((t) => { uniforms.u_time.value = t; renderer.render(scene, camera); });
'''

# --- React + Tailwind: the title card, TSX -------------------------------
REACT_TITLE = r'''
import React, { useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";

const App: React.FC = () => {
  const kicker = useRef<HTMLDivElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const sub = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    chromium.onFrame((t: number) => {
      const pop = Math.min(1, t / 0.9);
      const ease = 1 - Math.pow(1 - pop, 3);
      if (title.current) {
        title.current.style.transform = "scale(" + (0.82 + 0.18 * ease) + ") translateY(" + ((1 - ease) * 40) + "px)";
        title.current.style.opacity = String(pop);
      }
      if (kicker.current) kicker.current.style.letterSpacing = (0.55 - 0.35 * ease) + "em";
      if (sub.current) sub.current.style.opacity = String(Math.max(0, Math.min(1, (t - 0.6) / 0.8)));
    });
  }, []);
  return (
    <div className="w-full h-full flex flex-col items-center justify-center gap-7 select-none">
      <div ref={kicker} className="text-cyan-300 font-mono text-2xl uppercase" style={{ letterSpacing: "0.55em" }}>FUNCUT x CHROMIUM</div>
      <h1 ref={title} className="text-white font-black text-center leading-none" style={{ fontSize: "7.2rem" }}>ALL FRAMEWORKS<br />ONE VIDEO</h1>
      <p ref={sub} className="text-slate-300 text-3xl opacity-0">22 libraries - one deterministic timeline</p>
    </div>
  );
};
const root = createRoot(ctx.root);
flushSync(() => root.render(<App />));
'''

# --- GSAP: kinetic type, seek-driven timeline ----------------------------
GSAP_KINETIC = r'''
const words = ["COMPOSE", "ANIMATE", "RENDER"];
const wrap = document.createElement("div");
wrap.style.cssText = "position:absolute;inset:0;display:flex;align-items:center;justify-content:center;flex-direction:column;gap:1.4vh;font-family:Montserrat,sans-serif;";
ctx.root.appendChild(wrap);
const lines = words.map((w, i) => {
  const d = document.createElement("div");
  d.textContent = w;
  d.style.cssText = "font-size:" + (ctx.H * 0.13) + "px;font-weight:900;letter-spacing:0.04em;color:" +
    ["#6ee7ff", "#a78bfa", "#f472b6"][i] + ";opacity:0;";
  wrap.appendChild(d);
  return d;
});
const tl = gsap.timeline({ paused: true });
lines.forEach((d, i) => {
  tl.fromTo(d, { opacity: 0, x: -140, skewX: -18 }, { opacity: 1, x: 0, skewX: 0, duration: 0.7, ease: "back.out(1.6)" }, i * 0.5);
  tl.to(d, { x: 160, opacity: 0, duration: 0.55, ease: "power2.in" }, 1.0 + i * 0.5);
});
chromium.onFrame((t) => { tl.time(Math.min(t, tl.duration()), true); });
'''

# --- PixiJS: an expanding spiral of circles ------------------------------
PIXI_SPIRAL = r'''
import { Application, Graphics } from "pixi.js";
const app = new Application();
// preference webgl: the WebGPU backend is not deterministic-safe under
// software raster, and requesting a swiftshader adapter can crash the
// headless renderer outright - webgl is the byte-stable road.
await app.init({ width: ctx.W, height: ctx.H, backgroundAlpha: 0, antialias: true, preference: "webgl" });
ctx.root.appendChild(app.canvas);
const g = new Graphics();
app.stage.addChild(g);
const N = 240;
chromium.onFrame((t) => {
  g.clear();
  const grow = Math.min(1, t / 1.4);
  for (let i = 0; i < N; i++) {
    const a = i * 0.128 + t * 1.05;
    const r = (18 + i * 2.05) * grow;
    const x = ctx.W / 2 + Math.cos(a) * r;
    const y = ctx.H / 2 + Math.sin(a) * r * 0.72;
    const s = (2.5 + 4.5 * (0.5 + 0.5 * Math.sin(i * 0.4 + t * 3))) * grow;
    g.circle(x, y, s).fill({ color: ["#6ee7ff", "#a78bfa", "#f472b6"][i % 3], alpha: 0.85 });
  }
});
'''

# --- D3: bars that grow on their own staggered clocks --------------------
D3_BARS = r'''
const data = [82, 134, 96, 178, 121, 155, 88, 143, 167, 104];
const svg = d3.create("svg").attr("width", ctx.W).attr("height", ctx.H);
ctx.root.appendChild(svg.node());
const bw = ctx.W * 0.06, gap = ctx.W * 0.018;
const totalW = data.length * (bw + gap) - gap;
const x0 = (ctx.W - totalW) / 2;
const bars = data.map((v, i) => {
  const grp = svg.append("g");
  grp.append("rect")
    .attr("x", x0 + i * (bw + gap)).attr("width", bw).attr("rx", bw / 3)
    .attr("fill", ["#6ee7ff", "#a78bfa", "#f472b6"][i % 3]).attr("opacity", 0.92);
  grp.append("text").text(v)
    .attr("x", x0 + i * (bw + gap) + bw / 2).attr("text-anchor", "middle")
    .attr("fill", "#e2e8f0").attr("font-size", ctx.H * 0.032)
    .attr("font-family", "Inter, sans-serif").attr("font-weight", "700");
  return grp;
});
svg.append("text").text("D3 - data, joined")
  .attr("x", ctx.W / 2).attr("y", ctx.H * 0.24).attr("text-anchor", "middle")
  .attr("fill", "#94a3b8").attr("font-size", ctx.H * 0.034).attr("font-family", "Inter, sans-serif");
chromium.onFrame((t) => {
  data.forEach((v, i) => {
    const grow = Math.min(1, Math.max(0, (t - i * 0.12) / 0.8));
    const e = 1 - Math.pow(1 - grow, 3);
    const h = (v / 178) * ctx.H * 0.44 * e;
    bars[i].select("rect").attr("y", ctx.H * 0.8 - h).attr("height", h);
    bars[i].select("text").attr("y", ctx.H * 0.8 - h - 16).attr("opacity", e);
  });
});
'''

# --- p5.js: a flow field drawn from the chromium clock ---------------------
P5_FLOW = r'''
let time = 0;
const p = new p5((sk) => {
  sk.setup = () => {
    const c = sk.createCanvas(ctx.W, ctx.H);
    c.style("position", "absolute");
    sk.noLoop();
    sk.colorMode(sk.HSB, 360, 100, 100, 1);
  };
  sk.draw = () => {
    sk.clear();
    sk.noFill();
    for (let i = 0; i < 80; i++) {
      sk.beginShape();
      let x = (i * 173.3) % ctx.W, y = -20;
      for (let s = 0; s < 46; s++) {
        const ang = Math.sin(x * 0.0026 + time * 0.9 + i * 0.07) * 2.6 + time * 0.35;
        x += Math.cos(ang) * 26;
        y += Math.sin(ang) * 26 + 7;
        if (y > ctx.H) break;
        sk.vertex(x, y);
      }
      sk.stroke((i * 4.5 + time * 40) % 360, 72, 95, 0.55);
      sk.strokeWeight(1.6);
      sk.endShape();
    }
  };
}, ctx.root);
chromium.onFrame((t) => { time = t; p.redraw(); });
'''

# --- paper.js: two waves of vector curves -------------------------------
PAPER_WAVE = r'''
const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.position = "absolute";
ctx.root.appendChild(canvas);
paper.setup(canvas);
const wave1 = new paper.Path({ strokeColor: "#6ee7ff", strokeWidth: 3 });
const wave2 = new paper.Path({ strokeColor: "#f472b6", strokeWidth: 2 });
const label = new paper.PointText({
  point: [ctx.W / 2, ctx.H * 0.18], content: "paper.js - vectors",
  fillColor: "#94a3b8", fontSize: ctx.H * 0.034, fontFamily: "Inter", justification: "center",
});
chromium.onFrame((t) => {
  wave1.removeSegments(); wave2.removeSegments();
  for (let i = 0; i <= 90; i++) {
    const x = (i / 90) * ctx.W;
    wave1.add(new paper.Point(x, ctx.H / 2 + Math.sin(i * 0.13 + t * 2.2) * ctx.H * 0.17 * Math.sin(i * 0.03 + t)));
    wave2.add(new paper.Point(x, ctx.H / 2 + Math.cos(i * 0.11 - t * 1.6) * ctx.H * 0.1));
  }
  wave1.smooth(); wave2.smooth();
  paper.view.draw();
});
'''

# --- anime.js: a stagger grid on a seek-driven timeline ------------------
ANIME_GRID = r'''
const cols = 14, rows = 7;
const grid = document.createElement("div");
grid.style.cssText = "position:absolute;inset:0;display:grid;grid-template-columns:repeat(" + cols + ",1fr);gap:10px;padding:9% 12%;";
ctx.root.appendChild(grid);
const cells = [];
for (let i = 0; i < cols * rows; i++) {
  const c = document.createElement("div");
  c.style.cssText = "border-radius:14px;background:#1e293b;";
  grid.appendChild(c);
  cells.push(c);
}
const tl = anime.timeline({ autoplay: false, easing: "easeOutElastic(1, .6)" });
tl.add({ targets: cells, scale: [0, 1], delay: anime.stagger(26, { grid: [cols, rows], from: "center" }), duration: 850 }, 0)
  .add({ targets: cells, backgroundColor: "#6ee7ff", delay: anime.stagger(20, { grid: [cols, rows], from: "last" }), duration: 650 }, 850)
  .add({ targets: cells, rotate: () => 45, delay: anime.stagger(16, { grid: [cols, rows], from: "index" }), duration: 750 }, 1450)
  .add({ targets: cells, scale: 0, delay: anime.stagger(11, { grid: [cols, rows], from: "center" }), duration: 550, easing: "easeInBack" }, 2350);
chromium.onFrame((t) => { tl.seek(Math.min(t * 1000, tl.duration)); });
'''

# --- opentype.js: live glyph outlines from a vendored font ---------------
OPENTYPE_GLYPHS = r'''
const res = await fetch("/gc-fonts/ArchivoBlack.ttf");
if (!res.ok) throw new Error("ArchivoBlack.ttf is not staged (run install.sh) - HTTP " + res.status);
const buf = await res.arrayBuffer();
const font = opentype.parse(buf);
const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.position = "absolute";
ctx.root.appendChild(canvas);
const g = canvas.getContext("2d");
const word = "TYPE";
chromium.onFrame((t) => {
  g.clearRect(0, 0, ctx.W, ctx.H);
  const size = ctx.H * 0.32;
  const total = word.length;
  const fade = Math.min(1, Math.max(0, (t - 0.2) / 0.5));
  g.globalAlpha = fade;
  word.split("").forEach((ch, i) => {
    const path = font.getPath(ch, ctx.W / 2 + (i - total / 2 + 0.5) * size * 0.78, ctx.H / 2 + size * 0.32, size);
    const wob = Math.sin(t * 2.4 + i * 1.2) * 0.06;
    g.save();
    g.translate(0, Math.sin(t * 2.4 + i) * 14);
    g.scale(1 + wob, 1 - wob);
    path.fill = ["#6ee7ff", "#a78bfa", "#f472b6", "#fbbf24"][i % 4];
    path.draw(g);
    g.restore();
  });
  g.globalAlpha = 1;
});
'''

# --- Tone.js: a composition timeline (piano roll on the Transport) -------
TONE_ROLL = r'''
const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.position = "absolute";
ctx.root.appendChild(canvas);
const g = canvas.getContext("2d");
const chords = [["C4", "E4", "G4"], ["A3", "C4", "E4"], ["F3", "A3", "C4"], ["G3", "B3", "D4"]];
const notes = [];
chords.forEach((ch, ci) => ch.forEach((n) => {
  notes.push({ midi: Tone.Frequency(n).toMidi(), at: ci * 1.0, dur: 0.9 });
}));
const span = 4.0;
chromium.onFrame((t) => {
  g.clearRect(0, 0, ctx.W, ctx.H);
  const laneW = ctx.W * 0.62, laneX = ctx.W * 0.06, laneTop = ctx.H * 0.24, laneH = ctx.H * 0.58;
  const px = laneW / span;
  g.fillStyle = "#33415588";
  for (let b = 0; b <= span; b++) g.fillRect(laneX + b * px, laneTop, 2, laneH);
  notes.forEach((n) => {
    const y = laneTop + ((84 - n.midi) / 36) * laneH;
    const noteX = laneX + (n.at - t + 1.2) * px;
    const w = n.dur * px - 6;
    const active = t >= n.at && t < n.at + n.dur;
    g.fillStyle = active ? "#fbbf24" : "#6ee7ff";
    g.globalAlpha = active ? 1 : 0.55;
    g.beginPath();
    g.roundRect(noteX, y - 9, Math.max(10, w), 18, 6);
    g.fill();
    g.globalAlpha = 1;
  });
  g.fillStyle = "#f472b6";
  g.fillRect(laneX + 1.2 * px, laneTop - 8, 3, laneH + 16);
  g.fillStyle = "#94a3b8";
  g.font = "700 " + Math.round(ctx.H * 0.034) + "px Inter, sans-serif";
  g.fillText("Tone.Transport @ " + t.toFixed(2) + "s - four chords, " + Tone.Time("4n").toSeconds() + "s per beat", laneX, ctx.H * 0.17);
});
'''

# --- React Three Fiber + drei: a 3D knot under a starfield, TSX ----------
# frameloop always: R3F's own loop rides the engine's virtualized rAF,
# owner-tagged to this track by the settle beat - one deterministic tick
# per frame, on this track's own clock.
R3F_DREI = r'''
import React, { useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { Canvas, useFrame } from "@react-three/fiber";
import { Stars } from "@react-three/drei";
import * as THREE from "three";

function Knot() {
  const ref = useRef<THREE.Mesh>(null);
  useFrame(() => {
    if (!ref.current) return;
    ref.current.rotation.x = chromium.time * 0.7;
    ref.current.rotation.y = chromium.time * 0.9;
    ref.current.position.y = Math.sin(chromium.time * 1.4) * 0.25;
  });
  return (
    <mesh ref={ref}>
      <torusKnotGeometry args={[1.05, 0.34, 180, 26]} />
      <meshStandardMaterial color="#a78bfa" metalness={0.65} roughness={0.25} />
    </mesh>
  );
}

const root = createRoot(ctx.root);
flushSync(() => root.render(
  <Canvas camera={{ position: [0, 0, 4.4], fov: 42 }} style={{ width: "100%", height: "100%" }}>
    <ambientLight intensity={0.5} />
    <pointLight position={[4, 4, 4]} intensity={90} color="#6ee7ff" />
    <Knot />
    <Stars radius={70} depth={40} count={2600} factor={3.4} fade speed={0} />
  </Canvas>
));
'''

# --- React Three Fiber + Rapier: deterministic WASM physics, TSX ---------
R3F_RAPIER = r'''
import React, { useLayoutEffect, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { Canvas } from "@react-three/fiber";
import { Physics, RigidBody } from "@react-three/rapier";

let readyResolve: (() => void) | null = null;
const ready = new Promise<void>((res) => { readyResolve = res; });

function Ready() {
  useLayoutEffect(() => { if (readyResolve) readyResolve(); }, []);
  return null;
}

const cubes = [];
for (let i = 0; i < 26; i++) {
  cubes.push({
    x: ((i * 97.13) % 100) / 100 * 7 - 3.5,
    y: 5 + (i % 5) * 1.35 + ((i * 37) % 11) / 10,
    rot: (i * 0.7) % 6.28,
    color: ["#6ee7ff", "#a78bfa", "#f472b6", "#fbbf24"][i % 4],
  });
}

function Rain() {
  return (
    <>
      {cubes.map((c, i) => (
        <RigidBody key={i} position={[c.x, c.y, 0]} rotation={[c.rot, c.rot * 0.6, 0]} restitution={0.55}>
          <mesh>
            <boxGeometry args={[0.52, 0.52, 0.52]} />
            <meshStandardMaterial color={c.color} metalness={0.3} roughness={0.4} />
          </mesh>
        </RigidBody>
      ))}
      <RigidBody type="fixed" position={[0, -3.2, 0]}>
        <mesh>
          <boxGeometry args={[14, 0.4, 6]} />
          <meshStandardMaterial color="#1e293b" />
        </mesh>
      </RigidBody>
    </>
  );
}

export default async function setup(c: any) {
  const root = createRoot(c.root);
  flushSync(() => root.render(
    <Canvas camera={{ position: [0, 1.2, 9], fov: 46 }} style={{ width: "100%", height: "100%" }}>
      <ambientLight intensity={0.6} />
      <directionalLight position={[5, 8, 4]} intensity={1.4} />
      <Suspense fallback={null}>
        <Physics gravity={[0, -7.2, 0]}>
          <Ready />
          <Rain />
        </Physics>
      </Suspense>
    </Canvas>
  ));
  await ready;
}
'''

# --- curtains.gl (GLSL plane) + matter-js (2D physics balls) -------------
CURTAINS_MATTER = r'''
const canvas = document.createElement("canvas");
canvas.width = ctx.W; canvas.height = ctx.H;
canvas.style.cssText = "position:absolute;inset:0;";
ctx.root.appendChild(canvas);
const g = canvas.getContext("2d");

const engine = Matter.Engine.create({ gravity: { x: 0, y: 1.1 } });
const balls = [];
for (let i = 0; i < 16; i++) {
  balls.push(Matter.Bodies.circle(
    ctx.W * (0.1 + 0.8 * (((i * 61.7) % 97) / 97)),
    ctx.H * (0.05 + 0.45 * (((i * 37) % 53) / 53)),
    22 + (i % 3) * 9,
    { restitution: 0.72 }
  ));
}
Matter.Composite.add(engine.world, balls);
Matter.Composite.add(engine.world, [
  Matter.Bodies.rectangle(ctx.W / 2, ctx.H + 40, ctx.W * 1.4, 80, { isStatic: true }),
  Matter.Bodies.rectangle(-40, ctx.H / 2, 80, ctx.H * 2, { isStatic: true }),
  Matter.Bodies.rectangle(ctx.W + 40, ctx.H / 2, 80, ctx.H * 2, { isStatic: true }),
]);

const titleHost = document.createElement("div");
titleHost.textContent = "PHYSICS FINALE";
titleHost.style.cssText = "position:absolute;left:10%;top:38%;width:80%;height:24%;display:flex;align-items:center;justify-content:center;font:900 " +
  Math.round(ctx.H * 0.1) + "px Montserrat, sans-serif;color:#fff;";
ctx.root.appendChild(titleHost);

const glCanvas = document.createElement("canvas");
glCanvas.width = ctx.W; glCanvas.height = ctx.H;
glCanvas.style.cssText = "position:absolute;inset:0;";
ctx.root.appendChild(glCanvas);
const shaderCurtains = new Curtains({ canvas: glCanvas, alpha: true, pixelRatio: 1, watchScroll: false });
const params = {
  vertexShader: "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
  fragmentShader: [
    "precision mediump float;",
    "uniform sampler2D uSampler; uniform vec2 uPlaneSize; uniform vec2 uMouse;",
    "varying vec2 vTextureCoord;",
    "void main() {",
    "  vec2 uv = vTextureCoord;",
    "  uv.x += sin((uv.y - 0.5) * 12.0 + uMouse.x * 8.0) * 0.012;",
    "  gl_FragColor = texture2D(uSampler, uv);",
    "}",
  ].join("\\n"),
  uniforms: {
    uMouse: { name: "uMouse", type: "2f", value: [0, 0] },
  },
};
shaderCurtains.onError(() => {});
let glPlane = null;
try { glPlane = new Plane(shaderCurtains, titleHost, params); } catch (e) { /* the plane is optional dressing */ }

let lastT = 0;
chromium.onFrame((t) => {
  // matter: replay fixed steps from 0 to t - pure function of t
  while (lastT + 1 / 60 <= t) {
    Matter.Engine.update(engine, 1000 / 60);
    lastT += 1 / 60;
  }
  g.clearRect(0, 0, ctx.W, ctx.H);
  balls.forEach((b, i) => {
    g.beginPath();
    g.arc(b.position.x, b.position.y, b.circleRadius, 0, Math.PI * 2);
    g.fillStyle = ["#6ee7ff", "#a78bfa", "#f472b6", "#fbbf24"][i % 4];
    g.globalAlpha = 0.92;
    g.fill();
    g.globalAlpha = 1;
  });
  if (glPlane && glPlane.uniforms && glPlane.uniforms.uMouse) {
    glPlane.uniforms.uMouse.value[0] = Math.sin(t * 1.1);
    glPlane.uniforms.uMouse.value[1] = Math.cos(t * 0.9);
  }
});
'''

# --- lottie + React: the outro badge, TSX --------------------------------
LOTTIE_OUTRO = r'''
import React, { useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";

const pulse = {
  v: "5.7.4", fr: 30, ip: 0, op: 90, w: 200, h: 200, nm: "pulse", ddd: 0, assets: [],
  layers: [{
    ddd: 0, ind: 1, ty: 4, nm: "c", sr: 1,
    ks: {
      o: { a: 0, k: 100 }, r: { a: 0, k: 0 },
      p: { a: 0, k: [100, 100, 0] }, a: { a: 0, k: [0, 0, 0] },
      s: { a: 1, k: [
        { t: 0, s: [70, 70, 100], o: { x: [0.4], y: [0] }, i: { x: [0.6], y: [1] } },
        { t: 45, s: [115, 115, 100] },
        { t: 90, s: [70, 70, 100] },
      ] },
    },
    ao: 0,
    shapes: [{
      ty: "gr",
      it: [
        { ty: "el", p: { a: 0, k: [0, 0] }, s: { a: 0, k: [120, 120] } },
        { ty: "fl", c: { a: 0, k: [0.43, 0.9, 1, 1] }, o: { a: 0, k: 100 } },
        { ty: "tr", p: { a: 0, k: [0, 0] }, a: { a: 0, k: [0, 0] }, s: { a: 0, k: [100, 100] }, r: { a: 0, k: 0 }, o: { a: 0, k: 100 } },
      ],
    }],
    ip: 0, op: 90, st: 0,
  }],
};

const Outro: React.FC = () => {
  const host = useRef<HTMLDivElement>(null);
  const line1 = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!host.current) return;
    const anim = lottie.loadAnimation({ container: host.current, animationData: pulse, autoplay: false, loop: true });
    chromium.onFrame((t: number) => {
      anim.goToAndStop(Math.max(0, t * 30), true);
      if (line1.current) line1.current.style.opacity = String(Math.min(1, Math.max(0, (t - 0.4) / 0.7)));
    });
  }, []);
  return (
    <div className="w-full h-full flex flex-col items-center justify-center gap-8 select-none">
      <div ref={host} style={{ width: "18vh", height: "18vh" }} />
      <div ref={line1} className="text-white font-black text-6xl opacity-0" style={{ fontFamily: "Inter, sans-serif" }}>DETERMINISTIC. ALL OF IT.</div>
      <div className="text-cyan-300 font-mono text-2xl">funcut - the chromium motion engine</div>
    </div>
  );
};
const root = createRoot(ctx.root);
flushSync(() => root.render(<Outro />));
'''


def free_showcase_scene(quick=False):
    """The compendium: every shelf library doing real work in one video."""
    if quick:
        width, height, fps = 640, 360, 24
        dur = 18.0
    else:
        width, height, fps = 1920, 1080, 30
        dur = 52.0

    def z(tr, scale):
        if not quick:
            return tr
        tr = dict(tr)
        tr["at"] = round(tr["at"] * scale, 3)
        tr["duration"] = round(tr["duration"] * scale, 3)
        return tr

    scale = 0.34 if quick else 1.0
    tracks = [
        z(_tr(0.0, dur, 0, "js", ["three"], THREE_BG), 1.0),
        z(_tr(0.5, 5.0, 10, "tsx", ["react", "tailwind"], REACT_TITLE), scale),
        z(_tr(5.0, 4.5, 10, "js", ["gsap", "gsap-text"], GSAP_KINETIC), scale),
        z(_tr(9.0, 4.5, 10, "js", ["pixi.js"], PIXI_SPIRAL), scale),
        z(_tr(13.0, 4.5, 10, "js", ["d3"], D3_BARS), scale),
        z(_tr(17.0, 4.5, 10, "js", ["p5"], P5_FLOW), scale),
        z(_tr(21.0, 4.5, 10, "js", ["paper"], PAPER_WAVE), scale),
        z(_tr(25.0, 4.5, 10, "js", ["animejs"], ANIME_GRID), scale),
        z(_tr(29.0, 4.5, 10, "js", ["opentype.js"], OPENTYPE_GLYPHS), scale),
        z(_tr(33.0, 4.5, 10, "js", ["tone"], TONE_ROLL), scale),
        z(_tr(37.0, 4.5, 10, "tsx", ["react", "r3f", "drei", "three"], R3F_DREI), scale),
        z(_tr(41.0, 4.5, 10, "tsx", ["react", "r3f", "rapier"], R3F_RAPIER), scale),
        z(_tr(45.0, 3.2, 10, "js", ["curtains", "matter-js"], CURTAINS_MATTER), scale),
        z(_tr(47.8, 4.2, 11, "tsx", ["react", "lottie-web"], LOTTIE_OUTRO), scale),
    ]
    return {
        "width": width, "height": height, "fps": fps, "duration": dur,
        "background": "#07070c", "crf": 18,
        "theme": {
            "colors": ["#6ee7ff", "#a78bfa", "#f472b6"],
            "font": "Inter", "text": "#f8fafc", "accent": "#6ee7ff",
        },
        "frameworksNote": "every track is real code composed against the vendored shelf",
        "tracks": tracks,
    }


if __name__ == "__main__":
    import sys
    out = sys.argv[1] if len(sys.argv) > 1 else "free-showcase.json"
    quick = "--quick" in sys.argv
    Path_ = __import__("pathlib").Path
    scene = free_showcase_scene(quick)
    Path_(out).write_text(json.dumps(scene, indent=2))
    libs = sorted({fw for t in scene["tracks"] for fw in (t.get("frameworks") or [])})
    print(json.dumps({"ok": True, "out": out, "tracks": len(scene["tracks"]), "libraries": libs}))
