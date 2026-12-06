// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//
// chromium-shell frameworks — the free-composition runtime.
//
// This is the layer that lets an author (a human in the GUI, a script on
// the CLI, or FUNCUT's AI in an auto-edit) compose motion with the whole
// JavaScript ecosystem instead of choosing from a template list: any of
// the vendored libraries - React, three.js, React Three Fiber + drei +
// Rapier, PixiJS, GSAP, anime.js, p5.js, paper.js, opentype.js, Tone.js,
// D3, curtains.gl, lottie, matter-js, Tailwind, TypeScript itself - in
// any combination, in one video, deterministically.
//
// The contract with the host (chromium_motion.py):
//   __GCF.compile(code, lang)        -> {ok, code, error}   (ts/tsx/jsx -> js)
//   __GCF.run({code, lang, record, ctx}) -> Promise<{ok, error, exports}>
//   __GCF.live()                     -> {globals, imported} (introspection)
//
// Determinism: a module runs once, at build time, against the frozen
// virtual clock. Its imports resolve through the engine's import map to
// locally vendored bytes - never the network. Anything it draws must be
// a function of the chromium.onFrame(t) calls the runtime makes per frame;
// the seek pattern (advance your own sim time to t) is the law the
// authoring guide teaches.

(function () {
  'use strict';
  if (window.__GCF) return;

  var GC = window.__GC;

  var TS_LANGS = { ts: true, tsx: true, jsx: true };

  function compile(code, lang) {
    lang = (lang || 'js').toLowerCase();
    if (!TS_LANGS[lang]) return { ok: true, code: code, lang: 'js' };
    if (typeof Babel === 'undefined') {
      return {
        ok: false,
        error: 'the lang is ' + lang + ' but @babel/standalone is not on the shelf - ' +
          'name "babel" in the frameworks the document needs (the host loads it into the shell)',
      };
    }
    try {
      var presets = [];
      if (lang === 'ts' || lang === 'tsx') {
        presets.push(['typescript', { isTSX: lang === 'tsx', allExtensions: true }]);
      }
      if (lang === 'tsx' || lang === 'jsx') {
        presets.push(['react', { runtime: 'classic' }]);
      }
      var out = Babel.transform(code, {
        presets: presets,
        filename: 'module.' + lang,
        sourceType: 'module',
        compact: false,
      });
      return { ok: true, code: out.code, lang: 'js' };
    } catch (e) {
      return { ok: false, error: 'the ' + lang + ' module does not compile: ' + (e && e.message || String(e)) };
    }
  }

  // Run one author module against one record. `record` is the clip or
  // track record whose frameHooks/raf/timers the module binds to; `ctx`
  // is what a setup() export receives. The module may also simply call
  // chromium.onFrame(fn) at its top level - the runtime binds the record
  // for the whole (async) life of the import.
  function run(job) {
    var code = job.code, lang = job.lang, record = job.record, ctx = job.ctx;
    var compiled = compile(code, lang);
    if (!compiled.ok) return Promise.resolve({ ok: false, error: compiled.error });

    var previousModuleRecord = GC._moduleRecord;
    var previousRaf = record && record.hooksStart ? record.hooksStart.raf : null;
    GC._moduleRecord = record || null;
    if (record && !record.hooksStart) {
      record.hooksStart = { raf: GC.raf.length, timers: GC.timers.length };
    }

    var blob = new Blob(["const ctx = window.__GCF.__ctx;\n" + compiled.code], { type: 'text/javascript' });
    var url = URL.createObjectURL(blob);
    window.__GCF.__ctx = ctx || null;

    // The settle pump: while this module settles, drive its one-shot
    // virtual timers on a real cadence. A WASM init (rapier) or a React
    // retry schedules virtual setTimeout calls that no frame pump has
    // fired yet - without the pump, the build deadlocks on a timer that
    // is waiting for frames that are waiting for the build.
    var settleHandle = null;
    var settleRecord = record || { frameHooks: [] };
    function startSettlePump() {
      if (!GC.realSetTimeout || !GC.realNow) return;
      var startedAt = GC.realNow();
      (function tick() {
        var now = (GC.realNow() - startedAt) / 1000;
        try { GC.settleTimers(settleRecord, now); } catch (e) { /* a bad timer never sinks the settle */ }
        settleHandle = GC.realSetTimeout(tick, 8);
      })();
    }
    function stopSettlePump() {
      if (settleHandle !== null && GC.realClearTimeout) GC.realClearTimeout(settleHandle);
      settleHandle = null;
    }
    startSettlePump();

    function settleBeat() {
      // The async-effects beat: React passive effects, a Canvas mount, a
      // library's own render loop - these register on the real event loop
      // milliseconds after the module body returns. Waiting one real beat
      // (never the virtual clock) inside the job keeps those registrations
      // owner-tagged to THIS record, so R3F's loop pumps on this track's
      // own clock and not on whichever module settled after it.
      if (!GC.realSetTimeout) return Promise.resolve(true);
      return new Promise(function (resolve) { GC.realSetTimeout(resolve, 60); });
    }

    return import(url).then(function (mod) {
      var settled = { ok: true, exports: mod };
      function finish() {
        return settleBeat().then(function () {
          stopSettlePump();
          GC._moduleRecord = previousModuleRecord;
          URL.revokeObjectURL(url);
          return settled;
        });
      }
      // A module may export setup(ctx) by name OR as the default export
      // (`export default async function setup(c)` - the export's name is
      // "default", and missing it meant the whole scene silently rendered
      // nothing while the build reported success).
      var setupFn = null;
      if (mod && typeof mod.setup === 'function') setupFn = mod.setup;
      else if (mod && mod.default && typeof mod.default === 'function') setupFn = mod.default;
      if (setupFn) {
        var gave = setupFn(ctx);
        if (gave && typeof gave.then === 'function') {
          return gave.then(finish, function (e) {
            stopSettlePump();
            GC._moduleRecord = previousModuleRecord;
            URL.revokeObjectURL(url);
            return { ok: false, error: 'setup() rejected: ' + (e && e.message || String(e)) };
          });
        }
      }
      return finish();
    }, function (e) {
      stopSettlePump();
      GC._moduleRecord = previousModuleRecord;
      URL.revokeObjectURL(url);
      return { ok: false, error: 'the module failed to import: ' + (e && e.message || String(e)) };
    }).catch(function (e) {
      stopSettlePump();
      GC._moduleRecord = previousModuleRecord;
      return { ok: false, error: String(e && e.message || e) };
    });
  }

  // Which globals and imports are actually live in this page - the probe
  // the `frameworks --probe` verb reports, and a handy assert for tests.
  function live() {
    var globals = {
      gsap: typeof gsap !== 'undefined',
      anime: typeof anime !== 'undefined',
      p5: typeof p5 !== 'undefined',
      paper: typeof paper !== 'undefined',
      opentype: typeof opentype !== 'undefined',
      Tone: typeof Tone !== 'undefined',
      d3: typeof d3 !== 'undefined',
      curtains: typeof Curtains !== 'undefined',
      lottie: typeof lottie !== 'undefined',
      Matter: typeof Matter !== 'undefined',
      Babel: typeof Babel !== 'undefined',
      React: typeof React !== 'undefined',
      tailwind: typeof tailwind !== 'undefined',
    };
    return {
      globals: globals,
      importmap: !!(document.querySelector('script[type="importmap"]')),
      webgl2: (function () {
        try {
          var c = document.createElement('canvas');
          return !!c.getContext('webgl2');
        } catch (e) { return false; }
      })(),
      webgpu: !!(navigator.gpu),
      audioContext: typeof AudioContext !== 'undefined',
    };
  }

  window.__GCF = { compile: compile, run: run, live: live, __ctx: null };
})();
