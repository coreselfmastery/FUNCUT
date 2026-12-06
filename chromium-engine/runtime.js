// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//
// chromium-shell runtime — the in-page interpreter for FUNCUT timeline
// documents (chromium timeline v1.1) and scene documents.
//
// Contract with the host (chromium_motion.py):
//   __GC.build(timelineJsonText, options)   -> {ok, diagnostics, layers}
//   __GC.ready()                            -> Promise<bool> (fonts + images settled)
//   __GC.frame(tSeconds)                    -> {ok, errors}
//   __GC.scale(factor)                      -> void (frame verb downscale)
//   __GCS.build(sceneJsonText, options)     -> {ok, diagnostics, tracks}
//
// Determinism: the page never advances wall-clock time. Date.now,
// performance.now, requestAnimationFrame, setTimeout and setInterval are
// frozen to a virtual clock that only __GC.frame advances. CSS animations
// are paused and sought with negative delays, so a frame at time t is a
// pure function of the document and t.

(function () {
  'use strict';
  if (window.__GC) return;

  var GC = window.__GC = {
    built: false,
    stage: null,
    fps: 30,
    width: 1920,
    height: 1080,
    duration: 0,
    layers: [],          // flattened layer records
    htmlClips: [],       // clips carrying scripts / css animations
    onFrameHooks: [],
    raf: [],
    timers: [],
    timerId: 0,
    errors: [],
    moduleJobs: [],      // free-composition modules settling at build (frameworks.js)
    _moduleRecord: null, // the record a module's chromium.onFrame calls bind to
  };

  // ---------------------------------------------------------------- clock
  var V = { t: 0 };
  GC.clock = V;

  Date.now = function () { return Math.round(V.t * 1000); };
  if (window.performance) {
    performance.now = function () { return V.t * 1000; };
  }

  // The audio clock rides the virtual clock too. A library that schedules
  // by AudioContext.currentTime (Tone.js above all) then draws what it
  // scheduled must see the same time the frame does - the wall clock
  // never runs inside a render. Real playback is muted headless anyway;
  // what the module draws is a function of t, like everything else.
  try {
    if (window.AudioContext) {
      var realNow = Object.getOwnPropertyDescriptor(AudioContext.prototype, 'currentTime');
      Object.defineProperty(AudioContext.prototype, 'currentTime', {
        get: function () {
          if (window.__GC) return V.t;
          return realNow && realNow.get ? realNow.get.call(this) : 0;
        },
        configurable: true,
      });
    }
  } catch (e) { /* a context that will not yield its clock keeps the real one */ }
  // The real, unvirtualized setTimeout/clearTimeout/now - kept for the
  // engine's own coordination (module settle pumps and beats), never for
  // author code.
  var realSetTimeout = window.setTimeout ? window.setTimeout.bind(window) : null;
  var realClearTimeout = window.clearTimeout ? window.clearTimeout.bind(window) : null;
  var realNow = (function () { var d = window.Date; return d && d.now ? d.now.bind(d) : null; })();
  GC.realSetTimeout = realSetTimeout;
  GC.realClearTimeout = realClearTimeout;
  GC.realNow = realNow;

  // Deterministic Math.random: a seeded PRNG reset at every build, so
  // unseeded library randomness (drei's starfields, particle systems,
  // noise fields) draws the SAME values in every worker and every run -
  // a frame is a pure function of the document and t. Same document,
  // same stars.
  function mulberry32(a) {
    return function () {
      a |= 0; a = (a + 0x6D2B79F5) | 0;
      var t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  Math.random = mulberry32(0x2f6e2b1);
  GC.reseedRandom = function () { Math.random = mulberry32(0x2f6e2b1); };

  // Fire a record's due ONE-SHOT timers at a settle-time "now". While a
  // module settles (its imports, its async setup, a WASM init scheduling a
  // virtual setTimeout), no frame pump runs yet - a virtual timer would
  // deadlock the build forever. The settle pump drives one-shot timers on
  // a real cadence; recurring timers stay virtual (they are render-time
  // animation, and firing them here would make builds nondeterministic).
  GC.settleTimers = function (record, now) {
    var due = [];
    for (var i = GC.timers.length - 1; i >= 0; i--) {
      var tm = GC.timers[i];
      if (tm.every > 0) continue;
      if (tm.owner !== record && tm.owner !== null) continue;
      if (tm.at <= now + 1e-9) {
        due.push(tm);
        GC.timers.splice(i, 1);
      }
    }
    for (var j = 0; j < due.length; j++) {
      try { due[j].cb.apply(null, due[j].args); } catch (e) { GC.errors.push(String(e && e.message || e)); }
    }
  };

  window.requestAnimationFrame = function (cb) {
    // Every raf is tagged with the record that asked for it (a timeline
    // html clip or a scene code track), so a library's render loop -
    // three, pixi, R3F, p5 - pumps on its OWN track's local clock, and a
    // loop that re-requests inside its callback keeps its owner.
    GC.raf.push({ cb: cb, owner: GC._moduleRecord || GC._currentHtmlClip || null });
    return GC.raf.length;
  };
  window.cancelAnimationFrame = function (id) {
    if (GC.raf[id - 1]) GC.raf[id - 1] = null;
  };
  window.setTimeout = function (cb, ms) {
    var args = Array.prototype.slice.call(arguments, 2);
    GC.timers.push({ id: ++GC.timerId, at: V.t + (Number(ms) || 0) / 1000, cb: cb, args: args, every: null, owner: GC._moduleRecord || GC._currentHtmlClip || null });
    return GC.timerId;
  };
  window.setInterval = function (cb, ms) {
    var args = Array.prototype.slice.call(arguments, 2);
    GC.timers.push({ id: ++GC.timerId, at: V.t + (Number(ms) || 0) / 1000, cb: cb, args: args, every: (Number(ms) || 0) / 1000, owner: GC._moduleRecord || GC._currentHtmlClip || null });
    return GC.timerId;
  };
  window.clearTimeout = window.clearInterval = function (id) {
    for (var i = GC.timers.length - 1; i >= 0; i--) if (GC.timers[i].id === id) GC.timers.splice(i, 1);
  };

  function runTimers(now, owner) {
    var due = [];
    for (var i = GC.timers.length - 1; i >= 0; i--) {
      var tm = GC.timers[i];
      if (tm.owner !== owner && tm.owner !== null) continue;
      if (tm.at <= now + 1e-9) {
        due.push(tm);
        if (tm.every > 0) tm.at += tm.every; else GC.timers.splice(i, 1);
      }
    }
    for (var j = 0; j < due.length; j++) {
      try { due[j].cb.apply(null, due[j].args); } catch (e) { GC.errors.push(String(e && e.message || e)); }
    }
  }

  // Pump one record's own raf callbacks and timers at its local time.
  // Used by the scene frame path, where several code tracks each own a
  // library's render loop.
  GC.pumpOwned = function (record, now) {
    // Snapshot the queue length first: a library's render loop (pixi's
    // ticker, anything self-re-requesting) appends its next tick while we
    // drain; those appended ticks belong to the NEXT frame, not this one,
    // and chasing them live would spin the pump forever.
    var n = GC.raf.length;
    for (var i = 0; i < n; i++) {
      var slot = GC.raf[i];
      if (!slot || (slot.owner !== record && slot.owner !== null)) continue;
      GC.raf[i] = null;
      try { slot.cb(now * 1000); } catch (e) { GC.errors.push(String(e && e.message || e)); }
    }
    runTimers(now, record);
    // compact the drained head so the array does not grow forever
    while (GC.raf.length && GC.raf[0] === null) GC.raf.shift();
  };

  // The authoring API every html <script> source sees. Times are the
  // clip's own local time, exactly like the css-animation seek below.
  window.chromium = {
    get time() { return V.t; },
    get frame() { return Math.round(V.t * GC.fps); },
    get duration() { return GC.duration; },
    get fps() { return GC.fps; },
    get width() { return GC.width; },
    get height() { return GC.height; },
    params: {},
    assets: {},
    onFrame: function (fn) { return fn; }, // rebound below per-clip
  };

  // ---------------------------------------------------------------- parse
  function seconds(value, fallback) {
    if (typeof value === 'number' && isFinite(value)) return value;
    if (typeof value === 'string') {
      var m = /^\s*(-?\d+(?:\.\d+)?)\s*s\s*$/.exec(value);
      if (m) return parseFloat(m[1]);
      var n = parseFloat(value);
      if (isFinite(n)) return n;
    }
    return fallback === undefined ? 0 : fallback;
  }
  GC.seconds = seconds;

  function isKeyframes(value) {
    return !!value && typeof value === 'object' && !Array.isArray(value) && Array.isArray(value.keyframes);
  }

  function compileKeyframes(kf) {
    var raw = kf.keyframes || [];
    var keys = [];
    for (var i = 0; i < raw.length; i++) {
      var entry = raw[i];
      if (!Array.isArray(entry) || entry.length < 2) continue;
      keys.push({ t: seconds(entry[0]), v: entry[1], ease: entry.length > 2 ? easeOf(entry[2]) : null });
    }
    keys.sort(function (a, b) { return a.t - b.t; });
    return { keys: keys };
  }

  function prop(value) {
    if (isKeyframes(value)) return { track: compileKeyframes(value) };
    return { constant: value };
  }

  function valueAt(p, t) {
    if ('constant' in p) return p.constant;
    var keys = p.track.keys;
    if (!keys.length) return 0;
    if (t <= keys[0].t) return keys[0].v;
    var last = keys[keys.length - 1];
    if (t >= last.t) return last.v;
    for (var i = 0; i < keys.length - 1; i++) {
      var a = keys[i], b = keys[i + 1];
      if (t >= a.t && t <= b.t) {
        var span = b.t - a.t;
        var u = span > 1e-9 ? (t - a.t) / span : 1;
        if (a.ease) u = a.ease(u);
        if (Array.isArray(a.v) && Array.isArray(b.v)) {
          return [a.v[0] + (b.v[0] - a.v[0]) * u, a.v[1] + (b.v[1] - a.v[1]) * u];
        }
        return a.v + (b.v - a.v) * u;
      }
    }
    return last.v;
  }
  GC.valueAt = valueAt;

  // ---------------------------------------------------------------- easing
  function easeOf(ease) {
    if (!ease) return null;
    if (typeof ease === 'string') {
      if (ease === 'linear') return null;
      var named = { 'ease': [0.25, 0.1, 0.25, 1], 'ease-in': [0.42, 0, 1, 1], 'ease-out': [0, 0, 0.58, 1], 'ease-in-out': [0.42, 0, 0.58, 1] };
      if (named[ease]) return cubicBezier.apply(null, named[ease]);
      return null;
    }
    if (ease['cubic-bezier']) {
      var b = ease['cubic-bezier'];
      return cubicBezier(b[0], b[1], b[2], b[3]);
    }
    if (ease.steps) {
      var n = Math.max(1, ease.steps[0] | 0), pos = ease.steps[1] || 'jump-end';
      return function (u) {
        if (u <= 0) return 0;
        if (u >= 1) return 1;
        var step;
        if (pos === 'jump-start') step = Math.ceil(u * n);
        else if (pos === 'jump-both') step = Math.floor(u * n) + 1;
        else if (pos === 'jump-none') step = Math.floor(u * n);
        else step = Math.floor(u * n);
        return Math.min(1, step / n);
      };
    }
    if (ease.linear) {
      var pts = ease.linear.filter(function (p) { return Array.isArray(p) && p.length >= 2; });
      if (!pts.length) return null;
      return function (u) {
        if (u <= pts[0][0]) return pts[0][1];
        for (var i = 0; i < pts.length - 1; i++) {
          if (u >= pts[i][0] && u <= pts[i + 1][0]) {
            var span = pts[i + 1][0] - pts[i][0];
            var f = span > 1e-9 ? (u - pts[i][0]) / span : 1;
            return pts[i][1] + (pts[i + 1][1] - pts[i][1]) * f;
          }
        }
        return pts[pts.length - 1][1];
      };
    }
    if (ease.spring) return spring(ease.spring.stiffness, ease.spring.damping, ease.spring.mass);
    return null;
  }

  function cubicBezier(x1, y1, x2, y2) {
    function curveX(t) { return 3 * (1 - t) * (1 - t) * t * x1 + 3 * (1 - t) * t * t * x2 + t * t * t; }
    function curveY(t) { return 3 * (1 - t) * (1 - t) * t * y1 + 3 * (1 - t) * t * t * y2 + t * t * t; }
    function dx(t) { return 3 * (1 - t) * (1 - t) * x1 + 6 * (1 - t) * t * (x2 - x1) + 3 * t * t * (1 - x2); }
    return function (u) {
      if (u <= 0) return 0;
      if (u >= 1) return 1;
      var t = u, i, d;
      for (i = 0; i < 24; i++) {
        d = curveX(t) - u;
        if (Math.abs(d) < 1e-7) break;
        var slope = dx(t);
        if (Math.abs(slope) < 1e-6) break;
        t -= d / slope;
      }
      if (t < 0) t = 0; if (t > 1) t = 1;
      return curveY(t);
    };
  }

  // A normalized spring step response from 0 to 1 over the key segment.
  function spring(stiffness, damping, mass) {
    var k = Math.max(1e-6, stiffness || 100);
    var c = Math.max(0, damping || 10);
    var m = Math.max(1e-6, mass || 1);
    var w0 = Math.sqrt(k / m);
    var zeta = c / (2 * Math.sqrt(k * m));
    return function (u) {
      if (u <= 0) return 0;
      var t = u;
      if (zeta < 1 - 1e-6) {
        var wd = w0 * Math.sqrt(1 - zeta * zeta);
        return 1 - Math.exp(-zeta * w0 * t) * (Math.cos(wd * t) + (zeta * w0 / wd) * Math.sin(wd * t));
      } else if (zeta > 1 + 1e-6) {
        var s1 = -w0 * (zeta - Math.sqrt(zeta * zeta - 1));
        var s2 = -w0 * (zeta + Math.sqrt(zeta * zeta - 1));
        var A = -s2 / (s2 - s1), B = -s1 / (s2 - s1);
        return 1 - (A * Math.exp(s1 * t) + B * Math.exp(s2 * t));
      }
      return 1 - Math.exp(-w0 * t) * (1 + w0 * t);
    };
  }

  // ---------------------------------------------------------------- dom
  function el(tag, cls, styles) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (styles) for (var k in styles) e.style.setProperty(k, styles[k]);
    return e;
  }
  function px(v) { return v + 'px'; }

  function runScripts(root) {
    // innerHTML does not execute scripts; re-create them so markup sources
    // can register frame callbacks through the chromium API.
    var scripts = root.querySelectorAll('script');
    for (var i = 0; i < scripts.length; i++) {
      var s = scripts[i];
      var n = document.createElement('script');
      if (s.src) n.src = s.src; else n.textContent = s.textContent;
      s.parentNode.replaceChild(n, s);
    }
  }

  function captureAnimations(root, clip) {
    // Take ownership of every css animation: pause it through the Web
    // Animations API and seek it per frame by setting currentTime. The
    // negative-delay trick is not exact; currentTime is.
    var anims = root.getAnimations({ subtree: true });
    var owned = [];
    for (var i = 0; i < anims.length; i++) {
      try {
        anims[i].pause();
        owned.push(anims[i]);
      } catch (e) { /* an animation that cannot be paused cannot be seeked */ }
    }
    if (owned.length) clip.anims = owned;
  }

  // ---------------------------------------------------------------- build
  GC.build = function (timelineText, options) {
    options = options || {};
    GC.errors = [];
    GC.reseedRandom();
    var doc;
    try { doc = JSON.parse(timelineText); }
    catch (e) { return { ok: false, diagnostics: [{ severity: 'error', code: 'E101', message: 'the timeline is not valid JSON: ' + e.message }] }; }

    var out = (doc && doc.output) || {};
    GC.width = out.width || 1920;
    GC.height = out.height || 1080;
    GC.fps = out.fps || 30;
    GC.duration = seconds(out.duration, 0);
    var assets = (doc.assets || {});
    var compositions = (doc.compositions || {});
    GC.layers = [];
    GC.htmlClips = [];
    GC.clipSeq = 0;
    GC.onFrameHooks = [];
    GC.moduleJobs = [];
    GC._moduleRecord = null;
    GC._currentHtmlClip = null;

    document.body.innerHTML = '';
    document.body.style.cssText = 'margin:0;padding:0;background:transparent;overflow:hidden;';
    document.documentElement.style.background = 'transparent';

    var bg = out.background || '#00000000';
    var stage = el('div', 'gc-stage', {
      position: 'relative', width: px(GC.width), height: px(GC.height),
      'transform-origin': '0 0', background: bg, overflow: 'hidden',
    });
    if (/#([0-9a-fA-F]{2})$/i.test(bg) && bg.slice(-2) === '00') {
      stage.style.background = 'transparent';
    }
    document.body.appendChild(stage);
    GC.stage = stage;

    var style = el('style');
    style.textContent =
      // Grayscale AA everywhere: a page's first raster and a re-raster after
      // display toggles can otherwise pick different antialiasing paths, and
      // frame bytes must never depend on render history.
      '.gc-stage, .gc-stage * { box-sizing: border-box; -webkit-font-smoothing: antialiased; }' +
      '.gc-anim { animation-play-state: paused !important; }' +
      '.gc-layer { position: absolute; left: 0; top: 0; width: 100%; height: 100%; pointer-events: none; }' +
      // No will-change: promoting every clip to its own composited layer
      // lets Chromium's text rasterizer pick different AA paths depending
      // on when a layer was (re)created; a flat paint order renders text
      // the same way on every frame.
      '.gc-clip { position: absolute; left: 0; top: 0; }' +
      '.gc-text { white-space: pre-wrap; }' +
      '.gc-w { display: inline-block; }';
    document.head.appendChild(style);

    if (options.fontFaces && options.fontFaces.length) {
      var fstyle = el('style');
      fstyle.textContent = options.fontFaces.map(function (f) {
        var fmt = (f.url || '').indexOf('.woff2') >= 0 ? 'woff2' : 'truetype';
        return "@font-face{font-family:'" + f.family + "';src:url('" + f.url + "') format('" + fmt + "');font-display:block;}";
      }).join('\n');
      document.head.appendChild(fstyle);
    }

    var layers = (doc.layers || []);
    for (var i = 0; i < layers.length; i++) {
      var layer = layers[i];
      var clips = (layer && layer.clips) || [];
      for (var c = 0; c < clips.length; c++) {
        buildClip(stage, clips[c], assets, compositions, null);
      }
    }

    // Capture css animations once, after every markup source is in the DOM.
    for (var h = 0; h < GC.htmlClips.length; h++) {
      captureAnimations(GC.htmlClips[h].htmlRoot, GC.htmlClips[h]);
    }
    GC._currentHtmlClip = null;

    GC.built = true;
    var result = { ok: true, diagnostics: [], layers: layers.length };

    // Free-composition modules settle asynchronously (their imports resolve
    // through the engine's import map). When there are any, the build itself
    // is a promise - and a module that fails to compile, import or set up is
    // a build failure the render dies on, not a silent blank layer. Modules
    // settle in document order: each one's top-level code runs after the
    // last, which keeps every library's loop registration deterministic.
    if (GC.moduleJobs.length) {
      var chain = Promise.resolve();
      GC.moduleJobs.forEach(function (job) {
        chain = chain.then(function () { return job(); });
      });
      return chain.then(function () {
        return result;
      }, function (err) {
        return {
          ok: false,
          diagnostics: [{ severity: 'error', code: 'E504', message: 'a module failed: ' + (err && err.message || String(err)) }],
          layers: layers.length,
        };
      });
    }
    return result;
  };

  function buildClip(parent, clip, assets, compositions, nested) {
    if (!clip || !clip.source) return;
    var src = clip.source;
    var start = seconds(clip.start, 0);
    var dur = seconds(clip.duration, 0);
    var node = el('div', 'gc-clip');
    parent.appendChild(node);

    var record = {
      node: node, start: start, duration: dur,
      transform: null, opacity: null, blur: null, blend: null,
      anims: null, frameHooks: null, nested: null, htmlRoot: null,
      hooksStart: null, wordBox: null,
    };

    // --- transform / animated properties
    var tr = clip.transform || {};
    var position = tr.position === undefined ? null : prop(tr.position);
    var scale = tr.scale === undefined ? null : prop(tr.scale);
    var rotation = tr.rotation === undefined ? null : prop(tr.rotation);
    var anchorX = 50, anchorY = 50;
    if (Array.isArray(tr.anchor)) {
      anchorX = parseFloat(tr.anchor[0]) || 0;
      anchorY = parseFloat(tr.anchor[1]) || 0;
    }
    record.transform = {
      position: position, scale: scale, rotation: rotation,
      anchorX: anchorX, anchorY: anchorY,
    };
    record.opacity = clip.opacity === undefined ? null : prop(clip.opacity);
    if (clip.blend) record.blend = clip.blend;
    var effects = clip.effects || [];
    for (var e = 0; e < effects.length; e++) {
      if (effects[e] && effects[e].kind === 'blur') record.blur = prop(effects[e].radius);
    }
    if (clip.mask) record.mask = clip.mask;

    // --- content by source kind
    if (src.kind === 'shape') {
      var shape = el('div', null, { width: lengthCss(src.width, GC.width), height: lengthCss(src.height, GC.height) });
      if (src.shape === 'ellipse') {
        shape.style.borderRadius = '50%';
      } else if (src.radius) {
        shape.style.borderRadius = lengthCss(src.radius, GC.width);
      }
      var fill = src.fill || '#ffffffff';
      if (/gradient\(/.test(fill)) {
        shape.style.backgroundImage = fill; // Chromium bonus: real gradients on shapes.
      } else {
        shape.style.background = fill;
      }
      node.appendChild(shape);
    } else if (src.kind === 'image') {
      // An image clip's own box is the frame, and the picture is fitted
      // inside it: cover fills (cropping), contain letterboxes. Left to
      // its natural size the clip's div shrink-wrapped the img instead -
      // a 256x256 grain tile rendered as a 256x256 corner of the frame
      // and every sub-frame-sized asset stopped covering the stage it
      // was pinned over. The fit is the picture's relation to the frame,
      // so the node carries the frame's size and the img the fit.
      node.style.width = '100%';
      node.style.height = '100%';
      var asset = assets[src.asset];
      var img = el('img', 'gc-img');
      if (asset) img.src = asset.__url || asset.src;
      img.style.width = '100%'; img.style.height = '100%';
      img.style.objectFit = ({ contain: 'contain', cover: 'cover', fill: 'fill', none: 'none' })[clip.fit] || 'contain';
      img.draggable = false;
      node.appendChild(img);
    } else if (src.kind === 'text') {
      var textBox = buildText(src);
      node.appendChild(textBox);
      record.wordBox = textBox;
    } else if (src.kind === 'html') {
      var box = el('div', 'gc-html');
      box.style.width = lengthCss(src.width, GC.width);
      box.style.height = lengthCss(src.height, GC.height);
      box.innerHTML = src.html || src.markup || '';
      if (src.css) {
        // The page is one flat document: two comp nodes that each say
        // `.funcut-grade` in their own stylesheet would otherwise let the
        // later rule restyle the earlier node's box - a reel's cold scene
        // wearing its warm scene's grade, one rule beating another that
        // never named it. @scope pins each clip's stylesheet to its own
        // subtree, so a clip's words style only its own markup, and two
        // same-named classes from two comps coexist as two grades.
        var scopeClass = 'gc-scope-' + (GC.clipSeq++);
        box.className += ' ' + scopeClass;
        var st = el('style');
        st.textContent = '@scope (.' + scopeClass + ') { ' + src.css + ' }';
        box.appendChild(st);
      }
      node.appendChild(box);
      record.htmlRoot = box;
      // scripts run now, at local time 0, against the frozen clock, and
      // chromium.onFrame binds to this clip.
      GC._currentHtmlClip = record;
      record.hooksStart = { raf: GC.raf.length, timers: GC.timers.length };
      runScripts(box);
      GC._currentHtmlClip = null;
      GC.htmlClips.push(record);
      // The free-composition door: a module source is real TypeScript / TSX /
      // JSX / ESM that the engine compiles and imports against the vendored
      // framework shelf - React, three, fiber, drei, rapier, pixi, gsap, d3,
      // p5, paper, tone, anime, opentype, curtains, lottie, matter - with
      // every import resolving to local bytes. The module binds to this
      // clip's clock exactly like an inline script would.
      if (src.module) {
        var moduleCtx = {
          root: box,
          params: src.params || {},
          assets: assets || {},
          theme: null,
          W: GC.width, H: GC.height, width: GC.width, height: GC.height,
          fps: GC.fps, duration: dur,
          api: window.chromium,
        };
        var clipIndex = GC.layers.length;
        (function (idx) {
          GC.moduleJobs.push(function () {
            return window.__GCF.run({
              code: String(src.module), lang: src.lang || 'js',
              record: record, ctx: moduleCtx,
            }).then(function (r) {
              if (!r.ok) throw new Error('html clip ' + idx + ' module: ' + r.error);
            });
          });
        })(clipIndex);
      }
    } else if (src.kind === 'composition') {
      var comp = compositions[src.composition];
      if (comp) {
        var inner = el('div', 'gc-layer');
        node.appendChild(inner);
        var sub = { node: inner, layers: [] };
        var compLayers = comp.layers || [];
        for (var i = 0; i < compLayers.length; i++) {
          var lclips = compLayers[i] && compLayers[i].clips;
          if (!lclips) continue;
          for (var k = 0; k < lclips.length; k++) {
            buildClip(inner, lclips[k], assets, compositions, sub);
          }
        }
        record.nested = sub;
      }
    }

    if (record.mask) applyMask(record);
    GC.layers.push(record);
    if (nested) nested.layers.push(record);
  }

  function lengthCss(value, base) {
    if (typeof value === 'number' && isFinite(value)) return px(value);
    if (typeof value === 'string') {
      if (value === 'auto') return 'auto';
      var m = /^\s*([\d.]+)\s*%\s*$/.exec(value);
      if (m) return (parseFloat(m[1]) / 100 * base) + 'px';
      return value;
    }
    return 'auto';
  }

  // Per-script font fallback: the requested family first, then exactly
  // the script fonts the text needs - Kana, Hangul, Han, Arabic, Hebrew,
  // Devanagari, Bengali, Thai - then the Latin base, the CJK catch-all
  // and the generic. Chromium walks the list per glyph, so a family that
  // lacks the glyph costs nothing and a stage without the download falls
  // to the machine's own fonts, never tofu.
  var SCRIPT_FAMILIES = [
    { re: /[\u3040-\u30ff]/, family: "'Noto Sans JP'" },
    { re: /[\uac00-\ud7af\u1100-\u11ff]/, family: "'Noto Sans KR'" },
    { re: /[\u2e80-\u2eff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]/, family: "'Noto Sans SC'" },
    { re: /[\u0600-\u06ff\u0750-\u077f]/, family: "'Noto Sans Arabic'" },
    { re: /[\u0590-\u05ff]/, family: "'Noto Sans Hebrew'" },
    { re: /[\u0900-\u097f]/, family: "'Noto Sans Devanagari'" },
    { re: /[\u0980-\u09ff]/, family: "'Noto Sans Bengali'" },
    { re: /[\u0e00-\u0e7f]/, family: "'Noto Sans Thai'" }
  ];
  function fontStack(requested, text) {
    var stack = [];
    if (requested) stack.push("'" + requested + "'");
    for (var i = 0; i < SCRIPT_FAMILIES.length; i++) {
      if (SCRIPT_FAMILIES[i].re.test(text || '')) stack.push(SCRIPT_FAMILIES[i].family);
    }
    stack.push("'Inter'", "'Noto Sans SC'", "'Noto Sans'", 'sans-serif');
    return stack.join(', ');
  }

  function buildText(src) {
    var box = el('div', 'gc-text');
    var s = box.style;
    var textForFonts = Array.isArray(src.words) && src.words.length
      ? src.words.map(function (w) { return w[0]; }).join(' ')
      : (src.text || '');
    s.fontFamily = fontStack(src.font, textForFonts);
    s.fontSize = px(src.size || 48);
    s.fontWeight = String(src.weight || 400);
    if (src.italic) s.fontStyle = 'italic';
    if (src.letter_spacing) s.letterSpacing = px(src.letter_spacing);
    s.lineHeight = String(src.line_height || 1.2);
    s.textAlign = src.align || 'center';
    if (src.max_width) { s.maxWidth = px(src.max_width); s.width = px(src.max_width); }
    if (src.padding) { s.padding = px(src.padding); }
    // A background the author wrote as fully transparent (alpha 00 on a
    // 6+2 or 3+1 digit hex) is the author saying "no plate"; honour it
    // instead of painting an invisible box the compositor still shades.
    if (src.background && !/#[0-9a-fA-F]{6}00$/.test(src.background) && !/#[0-9a-fA-F]{3}0$/.test(src.background)) { s.background = src.background; }
    if (src.radius) s.borderRadius = px(src.radius);
    if (src.fill) {
      s.backgroundImage = src.fill;
      s.webkitBackgroundClip = 'text';
      s.backgroundClip = 'text';
      s.color = 'transparent';
    } else {
      s.color = src.color || '#ffffffff';
    }
    if (src.outline) {
      s.webkitTextStroke = px(src.outline.width || 2) + ' ' + (src.outline.color || '#000000ff');
    }
    if (src.shadow) {
      var sh = src.shadow;
      s.textShadow = [px(sh.x || 0), px(sh.y || 0), px(sh.blur || 0), sh.color || '#00000099'].join(' ');
    }
    var words = src.words;
    if (Array.isArray(words) && words.length) {
      box.__words = [];
      for (var i = 0; i < words.length; i++) {
        var w = words[i];
        var span = el('span', 'gc-w');
        span.textContent = w[0];
        var start = seconds(w[1], 0), end = w.length > 2 ? seconds(w[2], start + 0.1) : null;
        span.__s = start; span.__e = end;
        box.appendChild(span);
        if (i < words.length - 1) box.appendChild(document.createTextNode(' '));
        box.__words.push(span);
      }
      if (src.highlight) {
        box.__highlight = src.highlight;
        box.__baseColor = s.color;
        box.__baseWeight = String(src.weight || 400);
      }
    } else {
      box.textContent = src.text || '';
    }
    prewarmFonts(s.fontFamily, src);
    return box;
  }

  // Word highlighting swaps font-weight mid-render; a page that has not
  // loaded the heavier face yet would raster it differently from one that
  // has. Prewarm every weight the text can flip to, so frame bytes depend
  // only on the document and t, never on render history.
  function prewarmFonts(family, src) {
    if (!document.fonts || !document.fonts.load) return;
    var size = src.size || 48;
    var weights = {};
    weights[String(src.weight || 400)] = true;
    weights['400'] = true; weights['700'] = true; weights['900'] = true;
    if (src.highlight && src.highlight.weight) weights[String(src.highlight.weight)] = true;
    var italic = src.italic ? 'italic ' : '';
    GC.fontLoads = GC.fontLoads || [];
    for (var weight in weights) {
      try {
        GC.fontLoads.push(document.fonts.load(italic + weight + ' ' + size + 'px ' + family).catch(function () {}));
      } catch (e) { /* a face the system cannot name resolves to nothing */ }
    }
  }

  function applyMask(record) {
    // A mask as a self-contained data-uri svg stretched over the element.
    // Fragment-referenced svg masks (mask: url(#id)) paint raw mask pixels
    // in chromium; an alpha mask image is exact, cheap and history-free.
    var mask = record.mask;
    var node = record.node;
    var w = node.offsetWidth || 1, h = node.offsetHeight || 1;
    var feather = Math.max(0, Number(mask.feather) || 0);
    var blur = feather > 0 ? "<filter id='f' x='-20%' y='-20%' width='140%' height='140%'>" +
      "<feGaussianBlur stdDeviation='" + (feather / 2 * (100 / Math.max(w, h))).toFixed(3) + "'/></filter>" : '';
    var shape;
    var r = Math.max(0, Number(mask.radius) || 0) * (100 / Math.max(w, h));
    if (mask.shape === 'ellipse') {
      shape = "<ellipse cx='50' cy='50' rx='50' ry='50' fill='#000'" + (feather > 0 ? " filter='url(#f)'" : '') + "/>";
    } else {
      shape = "<rect x='0' y='0' width='100' height='100' rx='" + r.toFixed(3) + "' ry='" + r.toFixed(3) + "' fill='#000'" + (feather > 0 ? " filter='url(#f)'" : '') + "/>";
    }
    var body = mask.invert
      ? "<rect width='100' height='100' fill='#000'/>" + shape.replace("fill='#000'", "fill='#fff'")
      : shape;
    var svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100' preserveAspectRatio='none'>" +
      (feather > 0 ? "<defs>" + blur + "</defs>" : '') + body + "</svg>";
    var uri = "data:image/svg+xml;utf8," + encodeURIComponent(svg);
    node.style.webkitMaskImage = "url('" + uri + "')";
    node.style.maskImage = "url('" + uri + "')";
    node.style.webkitMaskSize = '100% 100%';
    node.style.maskSize = '100% 100%';
    node.style.webkitMaskRepeat = 'no-repeat';
    node.style.maskRepeat = 'no-repeat';
  }

  // ---------------------------------------------------------------- frame
  function updateRecord(record, t, depth) {
    var local = t - record.start;
    var visible = local >= -1e-9 && (record.duration <= 0 || local < record.duration);
    var node = record.node;
    // Clips are never unmounted: display toggling would destroy and
    // recreate composited layers mid-render, and a layer reborn after a
    // toggle rasterizes its text through a different path than one that
    // lived since build. visibility keeps every layer alive from the
    // first frame, so bytes depend only on the document and t.
    if (!visible) {
      node.style.visibility = 'hidden';
      if (record.nested) {
        for (var n0 = 0; n0 < record.nested.layers.length; n0++) {
          record.nested.layers[n0].node.style.visibility = 'hidden';
        }
      }
      return;
    }
    node.style.visibility = 'visible';

    var tr = record.transform;
    var x = 0, y = 0, sx = 1, sy = 1, rot = 0;
    if (tr.position) { var p = valueAt(tr.position, local); if (Array.isArray(p)) { x = p[0]; y = p[1]; } else { x = p; y = 0; } }
    if (tr.scale !== null && tr.scale !== undefined) {
      var sv = valueAt(tr.scale, local);
      if (Array.isArray(sv)) { sx = sv[0]; sy = sv[1]; } else { sx = sv; sy = sv; }
    }
    if (tr.rotation) rot = valueAt(tr.rotation, local);
    // A clip without a position stays at its natural placement - laid
    // out by the document itself (a stage-covering image, an html box at
    // its own coordinates). The translate that pins the anchor point of
    // a POSITIONED clip at (x, y) is only for a clip that carries one:\n    // writing it unconditionally translated every positioned-less clip
    // by minus half its own size, which parked the full-frame plate in
    // the top-left quadrant and shrank the card into its corner.
    var has_position = tr.position !== null && tr.position !== undefined;
    var transform = '';
    if (has_position) {
      transform += 'translate(calc(' + x + 'px - ' + tr.anchorX + '%), calc(' + y + 'px - ' + tr.anchorY + '%))';
    }
    if (rot) {
      transform += (transform ? ' ' : '') + 'rotate(' + rot + 'deg)';
    }
    if ((Math.abs(sx - 1) > 1e-9 || Math.abs(sy - 1) > 1e-9)) {
      transform += (transform ? ' ' : '') + 'scale(' + sx + ',' + sy + ')';
    }
    node.style.transformOrigin = tr.anchorX + '% ' + tr.anchorY + '%';
    node.style.transform = transform || 'none';

    if (record.opacity) {
      var o = Number(valueAt(record.opacity, local)) || 0;
      node.style.opacity = String(Math.max(0, Math.min(1, o)));
    }
    if (record.blur) {
      var b = Number(valueAt(record.blur, local)) || 0;
      node.style.filter = b > 0 ? 'blur(' + b + 'px)' : '';
    }
    if (record.blend) node.style.mixBlendMode = record.blend;

    // word-timed text highlight (karaoke)
    if (record.wordBox && record.wordBox.__words) {
      var wb = record.wordBox;
      var hl = wb.__highlight || {};
      var words = wb.__words;
      for (var wi = 0; wi < words.length; wi++) {
        var w = words[wi];
        var on = local >= w.__s - 1e-9 && (w.__e === null || local < w.__e);
        var nextColor = on && hl.color ? hl.color : (wb.__baseColor || '');
        var nextWeight = on && hl.weight ? String(hl.weight) : wb.__baseWeight;
        if (w.__lastOn !== on || w.__lastColor !== nextColor) {
          w.style.color = nextColor;
          w.style.fontWeight = nextWeight;
          w.__lastOn = on; w.__lastColor = nextColor;
        }
      }
    }

    // html content: local clock — scripts, raf, timers, css animation seek
    if (record.htmlRoot) {
      var lt = Math.max(0, local);
      V.t = lt;
      var from = record.hooksStart;
      // Snapshot: a self-re-requesting rAF loop (pixi's ticker, any render
      // loop) appends its next tick during the drain; the appended ticks
      // belong to the next frame, and chasing them live would never end.
      var rafUntil = GC.raf.length;
      for (var i = from.raf; i < rafUntil; i++) {
        var slot = GC.raf[i];
        if (!slot) continue;
        // an owner-tagged raf fires on its own record's clock; a legacy
        // null-owner raf (an inline script's) fires on this clip's update
        // exactly as it always did, from its registration index upward.
        if (slot.owner && slot.owner !== record) continue;
        GC.raf[i] = null;
        try { slot.cb(lt * 1000); } catch (e) { GC.errors.push(String(e)); }
      }
      runTimers(lt, record);
      var hooks = record.frameHooks;
      if (hooks) for (var h = 0; h < hooks.length; h++) { try { hooks[h](lt); } catch (e) { GC.errors.push(String(e && e.message || e)); } }
      if (record.anims) {
        for (var a = 0; a < record.anims.length; a++) {
          try { record.anims[a].currentTime = lt * 1000; } catch (e) { /* seeked past its end */ }
        }
      }
    }

    if (record.nested) {
      var sub = record.nested;
      for (var n = 0; n < sub.layers.length; n++) updateRecord(sub.layers[n], local, (depth || 0) + 1);
    }
  }

  GC.frame = function (t) {
    if (!GC.built) return { ok: false, errors: ['not built'] };
    V.t = t;
    for (var i = 0; i < GC.layers.length; i++) updateRecord(GC.layers[i], t, 0);
    return { ok: GC.errors.length === 0, errors: GC.errors.slice(0, 8) };
  };

  GC.scale = function (factor) {
    if (GC.stage) {
      GC.stage.style.transform = 'scale(' + factor + ')';
      GC.stage.style.transformOrigin = '0 0';
    }
  };

  GC.ready = function () {
    var imgs = Array.prototype.slice.call(document.images);
    var waits = [];
    if (document.fonts && document.fonts.ready) waits.push(document.fonts.ready);
    (GC.fontLoads || []).forEach(function (load) { waits.push(load); });
    // A build that carried free-composition modules settles them before
    // its own promise resolves, but a caller that skipped awaiting the
    // build still gets the truth here: the modules must land before any
    // frame is drawn. (Module jobs are thunks the build's own chain has
    // already run by now; only thenable stragglers would wait.)
    (GC.moduleJobs || []).forEach(function (job) {
      if (job && typeof job.then === 'function') waits.push(job.catch(function () { return true; }));
    });
    return Promise.all(waits).then(function () {
      return new Promise(function (resolve) {
        var waited = 0;
        // The retry rides the REAL timer, not the virtual one: the
        // virtual clock only advances inside __GC.frame, so a virtual
        // setTimeout here would schedule the next check at a "now" that
        // never comes - an image still in flight at the first check
        // would hang ready() until the CDP timeout, the page rebuilt,
        // and the same hang again. (frameworks.js' settle pump learned
        // this the same way.)
        var later = GC.realSetTimeout || setTimeout;
        function check() {
          var ok = true;
          for (var i = 0; i < imgs.length; i++) {
            if (!imgs[i].complete) { ok = false; break; }
          }
          if (ok) return resolve(true);
          if (waited > 15000) return resolve(false);
          waited += 50;
          later(check, 50);
        }
        check();
      });
    });
  };

  // chromium.onFrame binds to the html clip being built (its local clock) -
  // or, while a free-composition module is settling, to that module's
  // record, which can be a timeline clip or a scene track.
  var currentHtmlClip = null;
  Object.defineProperty(GC, '_currentHtmlClip', {
    get: function () { return currentHtmlClip; },
    set: function (v) { currentHtmlClip = v; },
  });
  window.chromium.onFrame = function (fn) {
    if (typeof fn !== 'function') return fn;
    var target = GC._moduleRecord || currentHtmlClip;
    if (target) {
      target.frameHooks = target.frameHooks || [];
      target.frameHooks.push(fn);
    } else {
      GC.onFrameHooks.push(fn);
    }
    return fn;
  };
})();
