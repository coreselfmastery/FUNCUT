// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//
// geneva-chromium scene templates — the creativity library.
//
// A scene document is plain JSON:
//   { width, height, fps, duration, background,
//     theme: { colors: [...], font, text, accent },
//     tracks: [ { template: "<id>", at, duration, z, params: {...} } ] }
//
// Each template builds DOM once and registers deterministic per-frame
// updates through geneva.onFrame(fn) — fn receives the track's local time
// in seconds. No wall clock is ever read; every value is a function of t.

(function () {
  'use strict';
  if (window.__GCS) return;

  var T = {};

  function reg(def) { T[def.id] = def; }

  // ---------------------------------------------------------------- utils
  function el(tag, css, parent) {
    var e = document.createElement(tag);
    if (css) for (var k in css) e.style.setProperty(k, css[k]);
    if (parent) parent.appendChild(e);
    return e;
  }
  function px(v) { return v + 'px'; }
  function clamp(v, a, b) { return v < a ? a : v > b ? b : v; }
  function lerp(a, b, u) { return a + (b - a) * u; }
  function append(root, node) { root.appendChild(node); return node; }

  // Easing library (t in [0,1])
  var E = {
    linear: function (u) { return u; },
    outCubic: function (u) { return 1 - Math.pow(1 - u, 3); },
    inCubic: function (u) { return u * u * u; },
    inOutCubic: function (u) { return u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2; },
    outExpo: function (u) { return u >= 1 ? 1 : 1 - Math.pow(2, -10 * u); },
    outBack: function (u) { var c = 1.70158; return 1 + (c + 1) * Math.pow(u - 1, 3) + c * Math.pow(u - 1, 2); },
    outElastic: function (u) {
      if (u <= 0) return 0; if (u >= 1) return 1;
      var c = (2 * Math.PI) / 3;
      return Math.pow(2, -10 * u) * Math.sin((u * 10 - 0.75) * c) + 1;
    },
    outBounce: function (u) {
      var n = 7.5625, d = 2.75;
      if (u < 1 / d) return n * u * u;
      if (u < 2 / d) return n * (u -= 1.5 / d) * u + 0.75;
      if (u < 2.5 / d) return n * (u -= 2.25 / d) * u + 0.9375;
      return n * (u -= 2.625 / d) * u + 0.984375;
    },
  };
  function seg(t, a, b) { return clamp((t - a) / Math.max(1e-9, b - a), 0, 1); }

  function themeFont(theme) {
    // The universal chain: the theme's own face, then every script shelf
    // the engine stages (per-glyph fallback walks the list and skips any
    // family without the glyph), then the Latin bases. A scene in Arabic,
    // Hindi, Bengali, Thai, Japanese, Korean or Chinese renders from the
    // same staged fonts on every machine.
    return "'" + (theme.font || 'Inter') + "', 'Noto Sans JP', 'Noto Sans KR', 'Noto Sans SC', " +
      "'Noto Sans Arabic', 'Noto Sans Hebrew', 'Noto Sans Devanagari', 'Noto Sans Bengali', " +
      "'Noto Sans Thai', 'Inter', 'Noto Sans', sans-serif";
  }
  function themeColors(theme) {
    return (theme && theme.colors && theme.colors.length) ? theme.colors : ['#6ee7ff', '#a78bfa', '#f472b6'];
  }

  // ============================================================ BACKGROUNDS

  reg({
    id: 'gradient-mesh', name: 'Gradient Mesh', tags: ['background'],
    params: { speed: 0.35, opacity: 1, colors: null },
    build: function (ctx) {
      var p = ctx.params, colors = p.colors || themeColors(ctx.theme);
      var canvas = el('canvas', { width: px(ctx.W), height: px(ctx.H), position: 'absolute', inset: '0' }, ctx.root);
      var g = canvas.getContext('2d');
      var blobs = [];
      for (var i = 0; i < 5; i++) {
        blobs.push({
          cx: 0.2 + 0.15 * i, cy: (i % 2 ? 0.3 : 0.7),
          ax: 0.18 + 0.08 * (i % 3), ay: 0.12 + 0.07 * (i % 2),
          fx: 0.05 + 0.06 * i, fy: 0.04 + 0.05 * ((i * 7) % 3),
          px: i * 1.7, py: i * 2.9, r: 0.42 + 0.1 * (i % 2),
          color: colors[i % colors.length],
        });
      }
      ctx.api.onFrame(function (t) {
        var w = ctx.W, h = ctx.H, s = t * (p.speed || 0.35);
        g.clearRect(0, 0, w, h);
        g.globalCompositeOperation = 'lighter';
        for (var i = 0; i < blobs.length; i++) {
          var b = blobs[i];
          var x = (b.cx + b.ax * Math.sin(s * b.fx + b.px)) * w;
          var y = (b.cy + b.ay * Math.cos(s * b.fy + b.py)) * h;
          var rad = b.r * Math.min(w, h);
          var grad = g.createRadialGradient(x, y, 0, x, y, rad);
          grad.addColorStop(0, b.color + 'cc');
          grad.addColorStop(1, b.color + '00');
          g.fillStyle = grad;
          g.fillRect(0, 0, w, h);
        }
      });
    },
  });

  reg({
    id: 'particle-field', name: 'Particle Field', tags: ['background'],
    params: { count: 90, speed: 1, size: 3, link: true, linkDist: 150, opacity: 1 },
    build: function (ctx) {
      var p = ctx.params;
      var count = Math.max(8, Math.min(400, p.count || 90));
      var canvas = el('canvas', { width: px(ctx.W), height: px(ctx.H), position: 'absolute', inset: '0', opacity: String(p.opacity || 1) }, ctx.root);
      var g = canvas.getContext('2d');
      var colors = themeColors(ctx.theme);
      var dots = [];
      for (var i = 0; i < count; i++) {
        dots.push({
          x: ((i * 97.13) % 997) / 997, y: ((i * 61.7) % 883) / 883,
          vx: (((i * 37) % 11) / 11 - 0.5) * 0.02, vy: (((i * 53) % 13) / 13 - 0.5) * 0.02,
          r: 1 + ((i * 17) % 3), c: colors[i % colors.length],
        });
      }
      ctx.api.onFrame(function (t) {
        var w = ctx.W, h = ctx.H;
        g.clearRect(0, 0, w, h);
        for (var i = 0; i < dots.length; i++) {
          var d = dots[i];
          var x = (((d.x + d.vx * t * (p.speed || 1)) % 1) + 1) % 1 * w;
          var y = (((d.y + d.vy * t * (p.speed || 1)) % 1) + 1) % 1 * h;
          d._x = x; d._y = y;
          g.fillStyle = d.c;
          g.beginPath();
          g.arc(x, y, d.r * (p.size || 3) / 3, 0, Math.PI * 2);
          g.fill();
        }
        if (p.link !== false) {
          g.strokeStyle = 'rgba(255,255,255,0.10)';
          g.lineWidth = 1;
          var ld = p.linkDist || 150;
          for (var a = 0; a < dots.length; a++) {
            for (var b = a + 1; b < dots.length; b++) {
              var dx = dots[a]._x - dots[b]._x, dy = dots[a]._y - dots[b]._y;
              var dist = Math.sqrt(dx * dx + dy * dy);
              if (dist < ld) {
                g.globalAlpha = 1 - dist / ld;
                g.beginPath();
                g.moveTo(dots[a]._x, dots[a]._y);
                g.lineTo(dots[b]._x, dots[b]._y);
                g.stroke();
              }
            }
          }
          g.globalAlpha = 1;
        }
      });
    },
  });

  reg({
    id: 'aurora', name: 'Aurora Waves', tags: ['background'],
    params: { speed: 0.5, opacity: 0.9 },
    build: function (ctx) {
      var p = ctx.params;
      var canvas = el('canvas', { width: px(ctx.W), height: px(ctx.H), position: 'absolute', inset: '0', opacity: String(p.opacity || 0.9) }, ctx.root);
      var g = canvas.getContext('2d');
      var colors = themeColors(ctx.theme);
      var bands = colors.length + 1;
      ctx.api.onFrame(function (t) {
        var w = ctx.W, h = ctx.H;
        g.clearRect(0, 0, w, h);
        g.globalCompositeOperation = 'lighter';
        for (var b = 0; b < bands; b++) {
          var base = h * (0.35 + 0.12 * b);
          var amp = h * (0.06 + 0.03 * ((b * 3) % 3));
          var speed = (p.speed || 0.5) * (0.6 + 0.2 * b);
          var phase = t * speed + b * 2.1;
          var grad = g.createLinearGradient(0, base - amp * 2, 0, base + amp * 2);
          var c = colors[b % colors.length];
          grad.addColorStop(0, c + '00');
          grad.addColorStop(0.5, c + '55');
          grad.addColorStop(1, c + '00');
          g.fillStyle = grad;
          g.beginPath();
          g.moveTo(0, h);
          for (var x = 0; x <= w; x += 16) {
            var y = base + Math.sin(x / w * Math.PI * 3 + phase) * amp
                  + Math.sin(x / w * Math.PI * 7 + phase * 1.7) * amp * 0.35;
            g.lineTo(x, y);
          }
          g.lineTo(w, h);
          g.closePath();
          g.fill();
        }
      });
    },
  });

  reg({
    id: 'starfield', name: 'Warp Starfield', tags: ['background'],
    params: { count: 220, speed: 0.8 },
    build: function (ctx) {
      var p = ctx.params;
      var canvas = el('canvas', { width: px(ctx.W), height: px(ctx.H), position: 'absolute', inset: '0' }, ctx.root);
      var g = canvas.getContext('2d');
      var stars = [];
      for (var i = 0; i < (p.count || 220); i++) {
        stars.push({ a: (i * 2.399963) % (Math.PI * 2), r: ((i * 41) % 100) / 100, s: 0.3 + ((i * 13) % 7) / 7 });
      }
      ctx.api.onFrame(function (t) {
        var w = ctx.W, h = ctx.H, cx = w / 2, cy = h / 2;
        g.fillStyle = 'rgba(4,4,10,0.35)';
        g.fillRect(0, 0, w, h);
        var reach = Math.sqrt(cx * cx + cy * cy);
        for (var i = 0; i < stars.length; i++) {
          var st = stars[i];
          var u = (st.r + t * 0.12 * st.s * (p.speed || 0.8)) % 1;
          var r = Math.pow(u, 2.2) * reach;
          var x = cx + Math.cos(st.a) * r, y = cy + Math.sin(st.a) * r;
          var size = Math.max(0.4, u * 3 * st.s);
          g.fillStyle = 'rgba(255,255,255,' + clamp(u * 1.2, 0, 1) + ')';
          g.fillRect(x, y, size, size);
        }
      });
    },
  });

  reg({
    id: 'grid-plexus', name: 'Grid Plexus', tags: ['background'],
    params: { step: 120, drift: 26, opacity: 0.7 },
    build: function (ctx) {
      var p = ctx.params;
      var canvas = el('canvas', { width: px(ctx.W), height: px(ctx.H), position: 'absolute', inset: '0', opacity: String(p.opacity || 0.7) }, ctx.root);
      var g = canvas.getContext('2d');
      var accent = (ctx.theme && ctx.theme.accent) || '#6ee7ff';
      ctx.api.onFrame(function (t) {
        var w = ctx.W, h = ctx.H, step = p.step || 120;
        g.clearRect(0, 0, w, h);
        g.strokeStyle = accent + '33';
        g.lineWidth = 1;
        var off = (t * 12) % step;
        for (var x = -step + off; x <= w + step; x += step) {
          g.beginPath(); g.moveTo(x, 0); g.lineTo(x + p.drift || x, h); g.stroke();
        }
        for (var y = -step + ((t * 8) % step); y <= h + step; y += step) {
          g.beginPath(); g.moveTo(0, y); g.lineTo(w, y - (p.drift || 26)); g.stroke();
        }
        var pulse = (Math.sin(t * 2) + 1) / 2;
        g.fillStyle = accent + String(Math.round(40 + 80 * pulse) >= 100 ? 99 : Math.round(40 + 80 * pulse)).toString(16).padStart(2, '0');
        for (var gx = -step + off; gx <= w + step; gx += step) {
          for (var gy = -step + ((t * 8) % step); gy <= h + step; gy += step) {
            g.beginPath(); g.arc(gx, gy - (p.drift || 26) * (gx / w), 2.4, 0, Math.PI * 2); g.fill();
          }
        }
      });
    },
  });

  reg({
    id: 'film-grain', name: 'Film Grain Overlay', tags: ['overlay'],
    params: { opacity: 0.07 },
    build: function (ctx) {
      var p = ctx.params;
      var canvas = el('canvas', { width: px(Math.ceil(ctx.W / 2)), height: px(Math.ceil(ctx.H / 2)), position: 'absolute', inset: '0', width: px(ctx.W), height: px(ctx.H), opacity: String(p.opacity || 0.07), 'mix-blend-mode': 'overlay' }, ctx.root);
      var g = canvas.getContext('2d');
      var img = g.createImageData(canvas.width, canvas.height);
      ctx.api.onFrame(function (t) {
        var d = img.data;
        var seed = Math.floor(t * 24);
        for (var i = 0; i < d.length; i += 4) {
          var n = ((seed * 1103515245 + i * 12345) >>> 16) & 255;
          d[i] = d[i + 1] = d[i + 2] = n; d[i + 3] = 255;
        }
        g.putImageData(img, 0, 0);
      });
    },
  });

  reg({
    id: 'vignette', name: 'Vignette', tags: ['overlay'],
    params: { strength: 0.55 },
    build: function (ctx) {
      var p = ctx.params;
      var s = clamp(p.strength === undefined ? 0.55 : p.strength, 0, 1);
      var layer = el('div', {
        position: 'absolute', inset: '0', 'pointer-events': 'none',
        background: 'radial-gradient(ellipse at center, transparent 45%, rgba(0,0,0,' + s + ') 100%)',
      }, ctx.root);
      layer.__hold = true;
    },
  });

  // ============================================================== TITLES

  reg({
    id: 'cinematic-title', name: 'Cinematic Title', tags: ['title'],
    params: { kicker: 'PRESENTS', title: 'THE TITLE', subtitle: '', duration: 5 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'flex-direction': 'column',
        'align-items': 'center', 'justify-content': 'center', 'text-align': 'center',
        'font-family': themeFont(ctx.theme), color: ctx.theme && ctx.theme.text || '#f8fafc',
      }, ctx.root);

      var kicker = el('div', {
        'font-size': px(ctx.H * 0.026), 'letter-spacing': '0.55em', 'text-transform': 'uppercase',
        color: colors[0], 'font-weight': '600', 'margin-bottom': px(ctx.H * 0.035),
      }, wrap);
      kicker.textContent = p.kicker || '';

      var titleBox = el('div', { position: 'relative' }, wrap);
      var title = el('div', {
        'font-size': px(ctx.H * 0.13), 'font-weight': '900', 'letter-spacing': '0.02em',
        'line-height': '1.04', 'text-transform': 'uppercase',
        'background-image': 'linear-gradient(105deg, #ffffff 20%, ' + colors[0] + ' 50%, #ffffff 80%)',
        '-webkit-background-clip': 'text', 'background-clip': 'text', color: 'transparent',
        'background-size': '220% 100%',
      }, titleBox);
      title.textContent = p.title || '';

      var subtitle = el('div', {
        'font-size': px(ctx.H * 0.032), 'font-weight': '500', 'letter-spacing': '0.24em',
        'text-transform': 'uppercase', color: 'rgba(248,250,252,0.72)', 'margin-top': px(ctx.H * 0.04),
      }, wrap);
      subtitle.textContent = p.subtitle || '';

      var bar = el('div', {
        height: px(3), 'border-radius': px(3), 'margin-top': px(ctx.H * 0.045),
        'background-image': 'linear-gradient(90deg, transparent, ' + colors[0] + ', ' + (colors[1] || colors[0]) + ', transparent)',
      }, wrap);

      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outExpo(seg(t, 0.15, 1.1));
        var outU = 1 - E.inCubic(seg(t, d - 0.7, d));
        wrap.style.opacity = String(outU);
        kicker.style.opacity = String(E.outCubic(seg(t, 0.25, 0.9)));
        kicker.style.letterSpacing = (0.85 - 0.3 * E.outCubic(seg(t, 0.25, 1.3))) + 'em';
        var reveal = E.outExpo(seg(t, 0.45, 1.5));
        title.style.clipPath = 'inset(0 ' + (100 - reveal * 100) + '% 0 0)';
        title.style.transform = 'translateX(' + lerp(ctx.W * 0.05, 0, reveal) + 'px)';
        title.style.backgroundPosition = ((t * 18) % 220 - 60) + '% 0';
        subtitle.style.opacity = String(E.outCubic(seg(t, 1.0, 1.7)));
        subtitle.style.transform = 'translateY(' + lerp(26, 0, E.outCubic(seg(t, 1.0, 1.8))) + 'px)';
        var bw = seg(t, 0.9, 2.0);
        bar.style.width = lerp(0, ctx.W * 0.4, E.outExpo(bw)) + 'px';
        bar.style.opacity = String(E.outCubic(seg(t, 0.9, 1.4)));
        wrap.style.transform = 'scale(' + lerp(1.045, 1, inU) + ')';
      });
    },
  });

  reg({
    id: 'kinetic-type', name: 'Kinetic Typography', tags: ['title', 'type'],
    params: { words: ['HTML', 'CSS', 'JS'], style: 'punch' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var words = p.words && p.words.length ? p.words : ['WORDS'];
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var slot = el('div', { 'font-weight': '900', 'font-size': px(ctx.H * 0.16), 'text-transform': 'uppercase', 'letter-spacing': '-0.01em', 'text-align': 'center' }, wrap);
      var glow = el('div', {
        position: 'absolute', 'font-weight': '900', 'font-size': px(ctx.H * 0.16), 'text-transform': 'uppercase',
        'filter': 'blur(38px)', opacity: '0.55', 'pointer-events': 'none', 'text-align': 'center',
      }, wrap);
      var per = Math.max(0.28, ctx.duration / (words.length + 0.6));
      var last = -1;
      ctx.api.onFrame(function (t) {
        var idx = clamp(Math.floor(t / per), 0, words.length - 1);
        var u = seg(t, idx * per, idx * per + per);
        if (idx !== last) {
          var c = colors[idx % colors.length];
          slot.textContent = words[idx];
          glow.textContent = words[idx];
          slot.style.color = c;
          glow.style.color = c;
          last = idx;
        }
        var pop = E.outBack(clamp(u * 2.4, 0, 1));
        var exit = 1 - E.inCubic(clamp((u - 0.86) / 0.14, 0, 1));
        var s = lerp(0.55, 1, pop) * (0.96 + 0.04 * Math.sin(t * 20));
        slot.style.transform = 'scale(' + s + ') rotate(' + lerp(-6, 0, pop) + 'deg)';
        slot.style.opacity = String(exit);
        glow.style.transform = slot.style.transform;
        glow.style.opacity = String(0.5 * exit);
      });
    },
  });

  reg({
    id: 'bold-impact', name: 'Bold Impact Words', tags: ['title', 'type'],
    params: { text: 'NO LIMITS', shake: 1 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var text = el('div', {
        'font-weight': '900', 'font-size': px(ctx.H * 0.2), 'text-transform': 'uppercase',
        color: '#ffffff', 'letter-spacing': '-0.02em', 'text-align': 'center',
        'text-shadow': '0 ' + px(ctx.H * 0.012) + ' ' + px(ctx.H * 0.05) + ' rgba(0,0,0,0.45)',
      }, wrap);
      text.textContent = p.text || '';
      var chip = el('div', {
        position: 'absolute', 'z-index': '-1', 'border-radius': px(14),
        'background-image': 'linear-gradient(90deg,' + colors.join(',') + ')',
      }, wrap);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outExpo(seg(t, 0, 0.55));
        var shake = (p.shake === undefined ? 1 : p.shake) * Math.exp(-t * 4) * Math.sin(t * 70);
        var outU = 1 - E.inCubic(seg(t, d - 0.4, d));
        text.style.transform = 'scale(' + lerp(2.2, 1, inU) + ') translate(' + shake * 8 + 'px,' + shake * 5 + 'px)';
        text.style.opacity = String(outU);
        var box = text.getBoundingClientRect();
        chip.style.left = px(box.left - 26); chip.style.top = px(box.top - 18);
        chip.style.width = px(box.width + 52); chip.style.height = px(box.height + 36);
        chip.style.transform = 'skewX(-8deg) scale(' + lerp(0.7, 1, E.outBack(seg(t, 0.08, 0.6))) + ')';
        chip.style.opacity = String(0.9 * outU);
      });
    },
  });

  reg({
    id: 'glitch-text', name: 'Glitch Text', tags: ['title', 'effect'],
    params: { text: 'GLITCH', intensity: 1 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', 'font-family': themeFont(ctx.theme), 'font-weight': '900',
        'font-size': px(ctx.H * 0.14), 'text-transform': 'uppercase',
      }, ctx.root);
      function layer(color, blend) {
        var e = el('div', { position: 'absolute', 'mix-blend-mode': blend, color: color }, wrap);
        e.textContent = p.text || '';
        return e;
      }
      var main = layer('#ffffff', 'normal');
      var red = layer(colors[0], 'screen');
      var cyan = layer(colors[1] || colors[0], 'screen');
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var k = p.intensity === undefined ? 1 : p.intensity;
        var g1 = Math.sin(t * 31) * Math.sin(t * 7.3);
        var g2 = Math.sin(t * 43 + 2) * Math.sin(t * 11.1);
        var cut = (Math.floor(t * 18) % 5 === 0) ? 1 : 0.25;
        var ox = g1 * 26 * k * cut, oy = g2 * 8 * k * cut;
        red.style.transform = 'translate(' + ox + 'px,' + oy + 'px)';
        cyan.style.transform = 'translate(' + -ox + 'px,' + -oy + 'px)';
        var slices = Math.floor(t * 9) % 3;
        main.style.clipPath = slices === 1 ? 'inset(12% 0 40% 0)' : slices === 2 ? 'inset(45% 0 8% 0)' : 'none';
        main.style.transform = 'translateX(' + (slices ? g2 * 18 * k : 0) + 'px)';
        wrap.style.opacity = String(1 - E.inCubic(seg(t, d - 0.35, d)));
      });
    },
  });

  reg({
    id: 'neon-outline', name: 'Neon Outline', tags: ['title', 'effect'],
    params: { text: 'NEON', color: null },
    build: function (ctx) {
      var p = ctx.params;
      var color = p.color || (ctx.theme && ctx.theme.accent) || themeColors(ctx.theme)[0];
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', 'font-family': themeFont(ctx.theme), 'font-weight': '800',
        'font-size': px(ctx.H * 0.15), 'text-transform': 'uppercase', 'letter-spacing': '0.08em',
        color: 'transparent', '-webkit-text-stroke': '2px ' + color,
        'text-shadow': '0 0 18px ' + color + 'cc, 0 0 60px ' + color + '66',
      }, ctx.root);
      wrap.textContent = p.text || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var pulse = 0.7 + 0.3 * Math.sin(t * 3.2);
        var inU = E.outExpo(seg(t, 0, 0.7));
        wrap.style.opacity = String(inU * (0.75 + 0.25 * pulse) * (1 - E.inCubic(seg(t, d - 0.4, d))));
        wrap.style.letterSpacing = lerp(0.4, 0.08, inU) + 'em';
      });
    },
  });

  reg({
    id: 'typewriter', name: 'Typewriter', tags: ['title', 'type'],
    params: { text: 'typed, one letter at a time', cps: 18, cursor: true },
    build: function (ctx) {
      var p = ctx.params;
      var wrap = el('div', {
        position: 'absolute', 'left': px(ctx.W * 0.12), 'top': px(ctx.H * 0.42),
        'font-family': themeFont(ctx.theme), 'font-size': px(ctx.H * 0.05),
        color: ctx.theme && ctx.theme.text || '#f8fafc', 'font-weight': '600',
      }, ctx.root);
      var text = el('span', {}, wrap);
      var cursor = el('span', {}, wrap);
      cursor.textContent = '▌';
      cursor.style.color = (ctx.theme && ctx.theme.accent) || '#6ee7ff';
      var full = p.text || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var n = Math.floor(clamp(t - 0.3, 0, 1e9) * (p.cps || 18));
        text.textContent = full.slice(0, n);
        cursor.style.opacity = String(Math.floor(t * 2.6) % 2 ? 1 : 0.15);
        wrap.style.opacity = String(1 - E.inCubic(seg(t, d - 0.3, d)));
      });
    },
  });

  // ============================================================== CAPTIONS

  reg({
    id: 'caption-pop', name: 'Caption Pop (karaoke)', tags: ['caption'],
    params: { words: [['WORD', 0, 0.4]], max_lines: 2, style: 'bold' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var accent = (ctx.theme && ctx.theme.accent) || colors[0];
      var clean = p.style === 'clean';
      var wrap = el('div', {
        position: 'absolute', left: px(ctx.W * 0.1), right: px(ctx.W * 0.1),
        bottom: px(ctx.H * 0.14), 'text-align': 'center', 'font-family': themeFont(ctx.theme),
        'font-weight': clean ? '700' : '900', 'font-size': px(ctx.H * (clean ? 0.054 : 0.062)), 'line-height': '1.35',
        color: '#ffffff', 'text-transform': clean ? 'none' : 'uppercase',
        'text-shadow': clean ? '0 2px 14px rgba(0,0,0,0.5)' : '0 4px 24px rgba(0,0,0,0.55)',
      }, ctx.root);
      if (!clean) {
        wrap.style.webkitTextStroke = '0.5px rgba(0,0,0,0.25)';
      }
      var words = (p.words && p.words.length) ? p.words : [['CAPTIONS', 0, ctx.duration]];
      var spans = words.map(function (w, i) {
        var s = el('span', { display: 'inline-block', margin: '0 0.24em' }, wrap);
        s.textContent = w[0];
        s.__s = w[1] || 0;
        s.__e = w[2] !== undefined ? w[2] : (words[i + 1] ? words[i + 1][1] : ctx.duration);
        return s;
      });
      // max_lines, honoured by real line detection: spans that share an
      // offsetTop share a rendered line (the fonts are settled before the
      // first frame, so the layout is deterministic). The visible window
      // is the current line plus the lines before it, up to max_lines -
      // the way broadcast karaoke captions roll.
      var maxLines = Math.max(1, p.max_lines || 1);
      var lineOf = null;
      function measureLines() {
        lineOf = spans.map(function (s) { return s.offsetTop; });
      }
      ctx.api.onFrame(function (t) {
        if (!lineOf) measureLines();
        // The distinct rendered lines, top to bottom, and the line the
        // playhead is on: the visible window is that line plus the
        // maxLines-1 lines above it, the way broadcast karaoke rolls.
        var tops = [];
        for (var i2 = 0; i2 < lineOf.length; i2++) {
          if (tops.indexOf(lineOf[i2]) < 0) tops.push(lineOf[i2]);
        }
        tops.sort(function (a, b) { return a - b; });
        var current = 0;
        for (var i = 0; i < spans.length; i++) {
          if (t >= spans[i].__s - 0.02) current = lineOf[i];
        }
        var at = tops.indexOf(current);
        if (at < 0) at = 0;
        var from = Math.max(0, at - (maxLines - 1));
        var visible = {};
        for (var v = from; v <= at; v++) visible[tops[v]] = true;
        for (var k = 0; k < spans.length; k++) {
          var s = spans[k];
          var on = t >= s.__s - 0.02 && t < s.__e;
          var enter = E.outBack(seg(t, s.__s, s.__s + 0.24));
          s.style.transform = on ? 'scale(' + lerp(0.4, 1, enter) + ' translateY(' + lerp(14, 0, enter) + 'px)' : 'scale(0.86)';
          s.style.opacity = on ? '1' : '0.22';
          s.style.color = on ? accent : '#ffffff';
          s.style.visibility = visible[lineOf[k]] ? 'visible' : 'hidden';
        }
      });
    },
  });

  reg({
    id: 'lower-third', name: 'Lower Third', tags: ['caption', 'title'],
    params: { name: 'JAREER ABDULLAH', role: 'CREATOR OF FUNCUT', side: 'left' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', { position: 'absolute', left: px(ctx.W * 0.07), bottom: px(ctx.H * 0.16), 'font-family': themeFont(ctx.theme) }, ctx.root);
      var bar = el('div', {
        position: 'relative', padding: px(ctx.H * 0.02) + ' ' + px(ctx.W * 0.02),
        'border-radius': px(14), 'backdrop-filter': 'blur(14px)',
        'background': 'linear-gradient(90deg, rgba(10,12,20,0.82), rgba(10,12,20,0.45))',
        'border-left': px(5) + ' solid ' + colors[0],
        'box-shadow': '0 18px 50px rgba(0,0,0,0.45)',
      }, wrap);
      var name = el('div', { 'font-size': px(ctx.H * 0.045), 'font-weight': '800', color: '#ffffff', 'letter-spacing': '0.04em' }, bar);
      name.textContent = p.name || '';
      var role = el('div', { 'font-size': px(ctx.H * 0.026), 'font-weight': '600', color: colors[0], 'letter-spacing': '0.22em', 'text-transform': 'uppercase', 'margin-top': px(6) }, bar);
      role.textContent = p.role || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outExpo(seg(t, 0.05, 0.7));
        var outU = 1 - E.inCubic(seg(t, d - 0.5, d));
        wrap.style.transform = 'translateX(' + lerp(-ctx.W * 0.4, 0, inU) + 'px)';
        wrap.style.opacity = String(outU);
        name.style.opacity = String(E.outCubic(seg(t, 0.4, 0.9)));
        role.style.opacity = String(E.outCubic(seg(t, 0.55, 1.05)));
      });
    },
  });

  reg({
    id: 'chapter-chip', name: 'Chapter Chip', tags: ['title'],
    params: { number: '01', label: 'THE SETUP' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', { position: 'absolute', left: px(ctx.W * 0.08), top: px(ctx.H * 0.14), display: 'flex', 'align-items': 'center', gap: px(ctx.W * 0.014), 'font-family': themeFont(ctx.theme) }, ctx.root);
      var num = el('div', {
        'font-size': px(ctx.H * 0.05), 'font-weight': '900', color: '#0b0d14',
        'background-image': 'linear-gradient(135deg,' + colors[0] + ',' + (colors[1] || colors[0]) + ')',
        padding: px(ctx.H * 0.008) + ' ' + px(ctx.W * 0.011), 'border-radius': px(12),
      }, wrap);
      num.textContent = p.number || '01';
      var line = el('div', { height: px(2), width: px(ctx.W * 0.03), background: colors[0] }, wrap);
      var label = el('div', { 'font-size': px(ctx.H * 0.04), 'font-weight': '700', color: '#f8fafc', 'letter-spacing': '0.3em', 'text-transform': 'uppercase' }, wrap);
      label.textContent = p.label || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outExpo(seg(t, 0, 0.6));
        var outU = 1 - E.inCubic(seg(t, d - 0.4, d));
        num.style.transform = 'scale(' + lerp(0, 1, E.outBack(seg(t, 0, 0.5))) + ')';
        line.style.width = lerp(0, ctx.W * 0.03, inU) + 'px';
        label.style.opacity = String(E.outCubic(seg(t, 0.25, 0.8)) * outU);
        label.style.letterSpacing = lerp(0.6, 0.3, inU) + 'em';
      });
    },
  });

  reg({
    id: 'quote-card', name: 'Quote Card', tags: ['title'],
    params: { quote: 'The best render engine is the whole web platform.', author: '— the funcut book' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'flex-direction': 'column',
        'align-items': 'center', 'justify-content': 'center', 'font-family': themeFont(ctx.theme),
        'text-align': 'center', padding: '0 ' + px(ctx.W * 0.14),
      }, ctx.root);
      var mark = el('div', { 'font-size': px(ctx.H * 0.16), 'font-weight': '900', color: colors[0], 'line-height': '0.6', 'font-family': 'Georgia, serif' }, wrap);
      mark.textContent = '\u201C';
      var quote = el('div', { 'font-size': px(ctx.H * 0.052), 'font-weight': '600', color: '#f8fafc', 'line-height': '1.4', 'font-style': 'italic', 'max-width': px(ctx.W * 0.72) }, wrap);
      quote.textContent = p.quote || '';
      var author = el('div', { 'font-size': px(ctx.H * 0.028), color: colors[0], 'letter-spacing': '0.2em', 'text-transform': 'uppercase', 'margin-top': px(ctx.H * 0.05), 'font-weight': '700' }, wrap);
      author.textContent = p.author || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var outU = 1 - E.inCubic(seg(t, d - 0.5, d));
        quote.style.opacity = String(E.outCubic(seg(t, 0.1, 0.8)) * outU);
        quote.style.transform = 'translateY(' + lerp(30, 0, E.outCubic(seg(t, 0.1, 0.9))) + 'px)';
        mark.style.opacity = String(E.outBack(seg(t, 0, 0.6)) * outU);
        mark.style.transform = 'scale(' + lerp(0.3, 1, E.outBack(seg(t, 0, 0.7))) + ')';
        author.style.opacity = String(E.outCubic(seg(t, 0.6, 1.2)) * outU);
      });
    },
  });

  // ============================================================== DATA

  reg({
    id: 'stat-counter', name: 'Stat Counter', tags: ['data'],
    params: { label: 'frames per second', from: 0, to: 141, suffix: '', prefix: '' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'flex-direction': 'column',
        'align-items': 'center', 'justify-content': 'center', 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var num = el('div', {
        'font-size': px(ctx.H * 0.24), 'font-weight': '900', 'line-height': '1',
        'background-image': 'linear-gradient(180deg,#ffffff,' + colors[0] + ')',
        '-webkit-background-clip': 'text', 'background-clip': 'text', color: 'transparent',
        'font-variant-numeric': 'tabular-nums',
      }, wrap);
      var label = el('div', { 'font-size': px(ctx.H * 0.032), color: 'rgba(248,250,252,0.7)', 'letter-spacing': '0.26em', 'text-transform': 'uppercase', 'margin-top': px(ctx.H * 0.03), 'font-weight': '600' }, wrap);
      label.textContent = p.label || '';
      var underline = el('div', { height: px(3), 'border-radius': px(3), 'background-image': 'linear-gradient(90deg,' + colors.join(',') + ')', 'margin-top': px(ctx.H * 0.035) }, wrap);
      var from = Number(p.from || 0), to = Number(p.to || 100);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var u = E.outExpo(seg(t, 0.4, d - 0.6));
        num.textContent = (p.prefix || '') + Math.round(lerp(from, to, u)).toLocaleString('en-US') + (p.suffix || '');
        num.style.transform = 'scale(' + lerp(0.8, 1, E.outBack(seg(t, 0.2, 0.9))) + ')';
        underline.style.width = lerp(0, ctx.W * 0.22, E.outExpo(seg(t, 0.6, 1.8))) + 'px';
        wrap.style.opacity = String(1 - E.inCubic(seg(t, d - 0.45, d)));
      });
    },
  });

  reg({
    id: 'progress-bar', name: 'Progress Bar', tags: ['data', 'overlay'],
    params: { label: 'RENDERING', position: 'top' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var top = p.position === 'bottom' ? null : 0;
      var wrap = el('div', {
        position: 'absolute', left: '0', right: '0', top: p.position === 'bottom' ? null : '0',
        bottom: p.position === 'bottom' ? '0' : null, 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var track = el('div', { height: px(6), background: 'rgba(255,255,255,0.10)' }, wrap);
      var fill = el('div', { height: '100%', width: '0%', 'background-image': 'linear-gradient(90deg,' + colors.join(',') + ')', 'box-shadow': '0 0 18px ' + colors[0] + '88' }, track);
      var tag = el('div', { position: 'absolute', right: px(ctx.W * 0.02), top: px(14), 'font-size': px(ctx.H * 0.024), 'letter-spacing': '0.3em', color: colors[0], 'font-weight': '700' }, wrap);
      tag.textContent = p.label || '';
      ctx.api.onFrame(function (t) {
        var u = clamp(t / Math.max(1e-9, ctx.duration - 0.3), 0, 1);
        fill.style.width = (u * 100).toFixed(2) + '%';
        tag.textContent = (p.label || '') + ' ' + Math.round(u * 100) + '%';
      });
    },
  });

  reg({
    id: 'stats-triptych', name: 'Stats Triptych', tags: ['data'],
    params: { stats: [{ value: 117, label: 'MCP TOOLS', suffix: '' }, { value: 22, label: 'AUTO EDIT STAGES', suffix: '' }, { value: 100, label: 'CSS SUPPORT', suffix: '%' }] },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', gap: px(ctx.W * 0.05), 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var stats = (p.stats && p.stats.length) ? p.stats.slice(0, 4) : [{ value: 42, label: 'STAT', suffix: '' }];
      var cards = stats.map(function (s, i) {
        var card = el('div', {
          'text-align': 'center', padding: px(ctx.H * 0.05) + ' ' + px(ctx.W * 0.026),
          'border-radius': px(20), 'background': 'rgba(255,255,255,0.045)',
          'border': '1px solid rgba(255,255,255,0.09)', 'backdrop-filter': 'blur(10px)',
        }, wrap);
        var v = el('div', { 'font-size': px(ctx.H * 0.09), 'font-weight': '900', color: colors[i % colors.length], 'font-variant-numeric': 'tabular-nums', 'line-height': '1' }, card);
        var l = el('div', { 'font-size': px(ctx.H * 0.022), 'letter-spacing': '0.22em', color: 'rgba(248,250,252,0.72)', 'margin-top': px(ctx.H * 0.02), 'font-weight': '700' }, card);
        l.textContent = s.label || '';
        card.__value = v; card.__stat = s;
        return card;
      });
      ctx.api.onFrame(function (t) {
        for (var i = 0; i < cards.length; i++) {
          var c = cards[i];
          var enter = E.outBack(seg(t, 0.15 + i * 0.18, 0.75 + i * 0.18));
          c.style.transform = 'translateY(' + lerp(70, 0, enter) + 'px) scale(' + lerp(0.85, 1, enter) + ')';
          c.style.opacity = String(clamp(enter * 1.4, 0, 1));
          var u = E.outExpo(seg(t, 0.5 + i * 0.18, ctx.duration - 0.5));
          c.__value.textContent = Math.round(Number(c.__stat.value || 0) * u).toLocaleString('en-US') + (c.__stat.suffix || '');
        }
      });
    },
  });

  reg({
    id: 'ticker', name: 'Ticker Strip', tags: ['data'],
    params: { items: ['HTML + CSS + JS', 'DETERMINISTIC', 'OPEN SOURCE'], position: 'bottom', speed: 22 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', left: '0', right: '0', bottom: p.position === 'top' ? null : '0',
        top: p.position === 'top' ? '0' : null, overflow: 'hidden',
        'background-image': 'linear-gradient(90deg,' + colors[0] + '22,' + (colors[1] || colors[0]) + '22)',
        'border-top': '1px solid ' + colors[0] + '44', 'border-bottom': '1px solid ' + colors[0] + '44',
        'backdrop-filter': 'blur(8px)', 'font-family': themeFont(ctx.theme),
        padding: px(ctx.H * 0.016) + ' 0',
      }, ctx.root);
      var strip = el('div', { display: 'flex', 'white-space': 'nowrap', 'font-weight': '800', 'font-size': px(ctx.H * 0.03), 'letter-spacing': '0.18em', 'text-transform': 'uppercase' }, wrap);
      var items = (p.items && p.items.length) ? p.items : ['TICKER'];
      var unit = null;
      function fill() {
        for (var r = 0; r < 3; r++) {
          for (var i = 0; i < items.length; i++) {
            var s = el('span', { padding: '0 ' + px(ctx.W * 0.022), color: i % 2 ? colors[0] : '#f8fafc' }, strip);
            s.textContent = items[i];
            var dot = el('span', { color: colors[1] || colors[0] }, strip);
            dot.textContent = ' ● ';
          }
        }
      }
      fill();
      ctx.api.onFrame(function (t) {
        if (unit === null) unit = strip.scrollWidth / 3 || 1;
        strip.style.transform = 'translateX(' + (-(t * (p.speed || 22)) % unit) + 'px)';
      });
    },
  });

  // ============================================================== TRANSITIONS + FX

  reg({
    id: 'shape-wipe', name: 'Shape Wipe', tags: ['transition'],
    params: { shape: 'circle', color: null },
    build: function (ctx) {
      var p = ctx.params;
      var color = p.color || themeColors(ctx.theme)[0];
      var cover = el('div', { position: 'absolute', inset: '0', overflow: 'hidden', 'pointer-events': 'none' }, ctx.root);
      var shape = el('div', { position: 'absolute', background: color }, cover);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var u = seg(t, 0, d);
        var coverU = E.inOutCubic(clamp(u / 0.5, 0, 1));
        var revealU = E.inOutCubic(clamp((u - 0.5) / 0.5, 0, 1));
        var open = coverU * (1 - revealU);
        if (p.shape === 'bars') {
          var bars = shape.__bars;
          if (!bars) {
            shape.remove();
            bars = [];
            for (var i = 0; i < 6; i++) {
              bars.push(el('div', { position: 'absolute', top: '0', bottom: '0', background: color, left: (i * 100 / 6) + '%', width: (100 / 6 + 0.5) + '%' }, cover));
            }
            shape.__bars = bars;
          }
          for (var b = 0; b < bars.length; b++) {
            bars[b].style.transform = 'scaleY(' + open + ')';
            bars[b].style.transformOrigin = b % 2 ? 'top' : 'bottom';
          }
        } else if (p.shape === 'diagonal') {
          shape.style.left = '0'; shape.style.top = '0';
          shape.style.width = '300%'; shape.style.height = '300%';
          shape.style.transform = 'translate(' + lerp(-310, -5, open) + '%,-50%) rotate(12deg)';
        } else {
          var r = Math.hypot(ctx.W, ctx.H) / 2;
          shape.style.left = '50%'; shape.style.top = '50%';
          shape.style.width = shape.style.height = px(r * 2.4);
          shape.style.borderRadius = '50%';
          shape.style.margin = px(-r * 1.2) + ' 0 0 ' + px(-r * 1.2);
          shape.style.transform = 'scale(' + open + ')';
        }
      });
    },
  });

  reg({
    id: 'zoom-punch', name: 'Zoom Punch', tags: ['transition', 'effect'],
    params: { power: 1 },
    build: function (ctx) {
      // Applies to the whole stage below: scale-burst overlay with flash.
      var p = ctx.params;
      var flash = el('div', { position: 'absolute', inset: '0', background: '#ffffff', opacity: '0', 'pointer-events': 'none' }, ctx.root);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var u = seg(t, 0, d);
        var hit = Math.exp(-Math.pow((u - 0.25) * 6, 2));
        flash.style.opacity = String(0.75 * hit);
        var scale = 1 + 0.10 * (p.power || 1) * Math.sin(clamp(u * 1.4, 0, 1) * Math.PI);
        // scale this overlay's own stack - the punch is a pulse of the
        // layer itself, composited over whatever runs beneath it
        ctx.root.style.transform = 'scale(' + scale + ')';
        ctx.root.style.transformOrigin = '50% 50%';
      });
    },
  });

  reg({
    id: 'light-sweep', name: 'Light Sweep', tags: ['effect'],
    params: { color: null, at: 0.5 },
    build: function (ctx) {
      var p = ctx.params;
      var color = p.color || 'rgba(255,255,255,0.16)';
      var sweep = el('div', {
        position: 'absolute', inset: '0', overflow: 'hidden', 'pointer-events': 'none',
      }, ctx.root);
      var band = el('div', {
        position: 'absolute', top: '-30%', bottom: '-30%', width: '34%',
        background: 'linear-gradient(100deg, transparent, ' + color + ', transparent)',
        'filter': 'blur(6px)', transform: 'skewX(-14deg)',
      }, sweep);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var u = E.inOutCubic(seg(t, (p.at || 0.5) * d - 0.5, (p.at || 0.5) * d + 0.9));
        band.style.left = lerp(-40, 115, u) + '%';
      });
    },
  });

  reg({
    id: 'confetti-burst', name: 'Confetti Burst', tags: ['effect'],
    params: { count: 90, at: 0.2 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme).concat(['#ffffff', '#fbbf24']);
      var wrap = el('div', { position: 'absolute', inset: '0', overflow: 'hidden', 'pointer-events': 'none' }, ctx.root);
      var N = Math.max(20, Math.min(240, p.count || 90));
      var pieces = [];
      for (var i = 0; i < N; i++) {
        var e = el('div', {
          position: 'absolute', width: px(6 + (i % 3) * 4), height: px(10 + (i % 4) * 5),
          background: colors[i % colors.length], 'border-radius': px(2), top: '0', left: '0',
        }, wrap);
        pieces.push({
          e: e,
          ang: ((i * 137.508) % 360) * Math.PI / 180,
          v: 0.35 + ((i * 29) % 40) / 40 * 0.65,
          x: ctx.W / 2, y: ctx.H * 0.62,
          rot: ((i * 53) % 360),
          rv: (((i * 17) % 10) - 5) * 60,
        });
      }
      var at = p.at || 0.2;
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var lt = t - at;
        for (var i = 0; i < pieces.length; i++) {
          var pc = pieces[i];
          if (lt < 0) { pc.e.style.opacity = '0'; continue; }
          var g = 1.9;
          var x = pc.x + Math.cos(pc.ang) * pc.v * lt * ctx.W * 0.55;
          var y = pc.y + Math.sin(pc.ang) * pc.v * lt * ctx.H * 0.8 + g * lt * lt * ctx.H * 0.12;
          pc.e.style.transform = 'translate(' + x + 'px,' + y + 'px) rotate(' + (pc.rot + pc.rv * lt) + 'deg)';
          pc.e.style.opacity = String(clamp(1 - lt / (d - at), 0, 1));
        }
      });
    },
  });

  reg({
    id: 'rhythm-bars', name: 'Rhythm Bars', tags: ['effect', 'data'],
    params: { count: 28, position: 'bottom', energy: 1 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', left: '0', right: '0', bottom: p.position === 'top' ? null : px(ctx.H * 0.05),
        top: p.position === 'top' ? px(ctx.H * 0.05) : null,
        display: 'flex', 'align-items': 'flex-end', 'justify-content': 'center',
        gap: px(ctx.W * 0.004), height: px(ctx.H * 0.16), 'pointer-events': 'none',
      }, ctx.root);
      var bars = [];
      var N = p.count || 28;
      for (var i = 0; i < N; i++) bars.push(el('div', {
        width: px(Math.max(4, ctx.W * 0.012)), 'border-radius': px(4), height: '4px',
        'background-image': 'linear-gradient(180deg,' + colors[i % colors.length] + ',' + colors[(i + 1) % colors.length] + ')',
      }, wrap));
      ctx.api.onFrame(function (t) {
        for (var i = 0; i < bars.length; i++) {
          var wave = Math.abs(Math.sin(t * 4.4 + i * 0.55) * 0.6 + Math.sin(t * 9.1 + i * 1.3) * 0.4);
          bars[i].style.height = px(6 + wave * ctx.H * 0.14 * (p.energy || 1));
        }
      });
    },
  });

  reg({
    id: 'split-bars', name: 'Split Bars Intro', tags: ['transition'],
    params: { count: 5, color: null },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', { position: 'absolute', inset: '0', 'pointer-events': 'none' }, ctx.root);
      var bars = [];
      var N = p.count || 5;
      for (var i = 0; i < N; i++) {
        bars.push(el('div', {
          position: 'absolute', left: (i * 100 / N) + '%', top: '0', bottom: '0',
          width: (100 / N + 0.4) + '%',
          'background-image': 'linear-gradient(160deg,' + colors[i % colors.length] + ',' + colors[(i + 2) % colors.length] + ')',
        }, wrap));
      }
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        for (var i = 0; i < bars.length; i++) {
          var u = E.inOutCubic(seg(t, i * 0.06, i * 0.06 + d * 0.4));
          var out = E.inOutCubic(seg(t, d * 0.55 + i * 0.07, d * 0.55 + i * 0.07 + d * 0.4));
          var open = u * (1 - out);
          bars[i].style.transform = 'scaleY(' + open + ')';
          bars[i].style.transformOrigin = i % 2 ? 'top' : 'bottom';
        }
      });
    },
  });

  reg({
    id: 'logo-sting', name: 'Logo Sting', tags: ['title'],
    params: { text: 'FC', ring: true },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'align-items': 'center',
        'justify-content': 'center', 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var disc = el('div', {
        position: 'relative', display: 'flex', 'align-items': 'center', 'justify-content': 'center',
        width: px(ctx.H * 0.34), height: px(ctx.H * 0.34), 'border-radius': '50%',
        'background-image': 'radial-gradient(circle at 32% 28%,' + colors[0] + ',' + (colors[1] || colors[0]) + ' 62%,#0b0d14)',
        'box-shadow': '0 ' + px(ctx.H * 0.03) + ' ' + px(ctx.H * 0.09) + ' rgba(0,0,0,0.5), 0 0 ' + px(ctx.H * 0.08) + ' ' + colors[0] + '55',
      }, wrap);
      var mark = el('div', { 'font-size': px(ctx.H * 0.13), 'font-weight': '900', color: '#0b0d14', 'letter-spacing': '-0.02em' }, disc);
      mark.textContent = p.text || 'FC';
      var ring = el('div', {
        position: 'absolute', inset: px(-ctx.H * 0.03), 'border-radius': '50%',
        border: px(2) + ' solid ' + colors[0], opacity: '0',
      }, disc);
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outBack(seg(t, 0.05, 0.7));
        disc.style.transform = 'scale(' + inU + ') rotate(' + lerp(-16, 0, inU) + 'deg)';
        mark.style.transform = 'scale(' + lerp(1.6, 1, E.outExpo(seg(t, 0.3, 1.0))) + ')';
        var ringU = seg(t, 0.45, d * 0.8);
        ring.style.transform = 'scale(' + lerp(0.8, 1.5, ringU) + ')';
        ring.style.opacity = String(0.8 * (1 - ringU));
        wrap.style.opacity = String(1 - E.inCubic(seg(t, d - 0.4, d)));
      });
    },
  });

  reg({
    id: 'cta-subscribe', name: 'CTA Card', tags: ['title'],
    params: { text: 'SUBSCRIBE', sub: 'one click. one edit.' },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'flex-direction': 'column',
        'align-items': 'center', 'justify-content': 'center', 'font-family': themeFont(ctx.theme),
      }, ctx.root);
      var button = el('div', {
        padding: px(ctx.H * 0.028) + ' ' + px(ctx.W * 0.045), 'border-radius': px(999),
        'background-image': 'linear-gradient(90deg,' + colors.join(',') + ')',
        'font-size': px(ctx.H * 0.05), 'font-weight': '900', color: '#0b0d14',
        'letter-spacing': '0.14em', 'text-transform': 'uppercase',
        'box-shadow': '0 ' + px(ctx.H * 0.02) + ' ' + px(ctx.H * 0.06) + ' rgba(0,0,0,0.45)',
      }, wrap);
      button.textContent = p.text || 'SUBSCRIBE';
      var sub = el('div', { 'margin-top': px(ctx.H * 0.035), 'font-size': px(ctx.H * 0.03), color: 'rgba(248,250,252,0.75)', 'letter-spacing': '0.2em', 'text-transform': 'uppercase', 'font-weight': '600' }, wrap);
      sub.textContent = p.sub || '';
      ctx.api.onFrame(function (t) {
        var d = ctx.duration;
        var inU = E.outBack(seg(t, 0.05, 0.65));
        var pulse = 1 + 0.035 * Math.sin(t * 6.2) * clamp(t - 0.6, 0, 1);
        button.style.transform = 'scale(' + inU * pulse + ')';
        button.style.boxShadow = '0 ' + px(ctx.H * 0.02) + ' ' + px(ctx.H * 0.06) + ' rgba(0,0,0,0.45), 0 0 ' + px(30 + 26 * Math.sin(t * 6.2)) + ' ' + colors[0] + '77';
        sub.style.opacity = String(E.outCubic(seg(t, 0.5, 1.1)));
        wrap.style.opacity = String(1 - E.inCubic(seg(t, d - 0.4, d)));
      });
    },
  });

  reg({
    id: 'marquee-words', name: 'Marquee Words', tags: ['background', 'type'],
    params: { word: 'DETERMINISTIC ', rows: 4 },
    build: function (ctx) {
      var p = ctx.params;
      var colors = themeColors(ctx.theme);
      var wrap = el('div', {
        position: 'absolute', inset: '0', display: 'flex', 'flex-direction': 'column',
        'justify-content': 'center', gap: px(ctx.H * 0.012), overflow: 'hidden',
        'font-family': themeFont(ctx.theme), 'pointer-events': 'none',
      }, ctx.root);
      var rows = [];
      var N = p.rows || 4;
      for (var i = 0; i < N; i++) {
        var row = el('div', {
          display: 'flex', 'white-space': 'nowrap', 'font-weight': '900',
          'font-size': px(ctx.H * (0.05 + 0.012 * (i % 2))), 'text-transform': 'uppercase',
          color: i % 2 ? colors[0] + '26' : 'rgba(248,250,252,0.10)',
          'letter-spacing': '0.08em',
        }, wrap);
        for (var r = 0; r < 8; r++) {
          var s = el('span', { padding: '0 ' + px(ctx.W * 0.015) }, row);
          s.textContent = p.word || 'FUNCUT ';
        }
        rows.push(row);
      }
      ctx.api.onFrame(function (t) {
        for (var i = 0; i < rows.length; i++) {
          var dir = i % 2 ? 1 : -1;
          var w = rows[i].scrollWidth / 2 || 1;
          rows[i].style.transform = 'translateX(' + dir * ((t * (34 + i * 9)) % w) + 'px)';
        }
      });
    },
  });

  reg({
    id: 'barcode-scan', name: 'Barcode Scan', tags: ['effect'],
    params: { color: null },
    build: function (ctx) {
      var p = ctx.params;
      var color = p.color || (ctx.theme && ctx.theme.accent) || '#6ee7ff';
      var wrap = el('div', { position: 'absolute', inset: '0', overflow: 'hidden', 'pointer-events': 'none' }, ctx.root);
      var bars = [];
      for (var i = 0; i < 46; i++) {
        bars.push(el('div', {
          position: 'absolute', top: '0', bottom: '0', background: color,
          opacity: String(0.06 + ((i * 37) % 10) / 34),
        }, wrap));
      }
      var scan = el('div', {
        position: 'absolute', left: '0', right: '0', height: px(3),
        'background': color, 'box-shadow': '0 0 22px 5px ' + color,
      }, wrap);
      ctx.api.onFrame(function (t) {
        for (var i = 0; i < bars.length; i++) {
          var x = ((i * 89.7 + Math.sin(t * 1.7 + i * 0.6) * 9) % 104) - 2;
          bars[i].style.left = (x / 100 * ctx.W) + 'px';
          bars[i].style.width = px(1 + ((i * 13) % 5));
        }
        scan.style.top = ((0.5 + 0.5 * Math.sin(t * 2.4)) * ctx.H) + 'px';
        scan.style.opacity = String(0.5 + 0.5 * Math.sin(t * 6.283));
      });
    },
  });

  reg({
    id: 'hud-frame', name: 'Sci-Fi HUD Frame', tags: ['overlay'],
    params: { color: null, label: 'FUNCUT://AUTO-EDIT' },
    build: function (ctx) {
      var p = ctx.params;
      var color = p.color || (ctx.theme && ctx.theme.accent) || '#6ee7ff';
      var m = ctx.W * 0.035;
      function corner(x, y, sx, sy) {
        return el('div', {
          position: 'absolute', left: px(x < 0 ? null : x), right: x < 0 ? px(-x * -1 - m) : null,
          top: y < 0 ? null : px(y), bottom: y < 0 ? px(-y) : null,
          width: px(ctx.W * 0.05), height: px(ctx.W * 0.05),
          'border-left': px(2) + ' solid ' + color, 'border-top': px(2) + ' solid ' + color,
          transform: 'scaleX(' + sx + ') scaleY(' + sy + ')',
          opacity: '0.85',
        }, ctx.root);
      }
      corner(m, m, 1, 1); corner(-m, m, -1, 1); corner(m, -m, 1, -1); corner(-m, -m, -1, -1);
      var label = el('div', {
        position: 'absolute', left: px(m + 14), top: px(m + 14), 'font-family': themeFont(ctx.theme),
        'font-size': px(ctx.H * 0.02), 'letter-spacing': '0.3em', color: color, 'font-weight': '700',
      }, ctx.root);
      label.textContent = p.label || '';
      var ring = el('div', {
        position: 'absolute', right: px(m + 14), bottom: px(m + 14), width: px(ctx.H * 0.06),
        height: px(ctx.H * 0.06), 'border-radius': '50%', border: px(2) + ' solid ' + color + '55',
        'border-top-color': color,
      }, ctx.root);
      ctx.api.onFrame(function (t) {
        ring.style.transform = 'rotate(' + (t * 140) + 'deg)';
        var dash = Math.floor(t * 2) % 2 ? '▮▮▮' : '▮▯▮';
        label.textContent = (p.label || '') + ' ' + dash;
      });
    },
  });

  // ---------------------------------------------------------------- scene
  var GC = window.__GC;

  window.__GCS = {
    build: function (sceneText, options) {
      options = options || {};
      var scene;
      try { scene = JSON.parse(sceneText); }
      catch (e) {
        return { ok: false, diagnostics: [{ code: 'E101', message: 'the scene is not valid JSON: ' + e.message }] };
      }
      var W = scene.width || 1920, H = scene.height || 1080;
      GC.reseedRandom();
      GC.width = W; GC.height = H;
      GC.fps = scene.fps || 30;
      GC.duration = scene.duration || 0;
      GC.errors = [];

      document.body.innerHTML = '';
      document.body.style.cssText = 'margin:0;padding:0;background:transparent;overflow:hidden;';
      var stage = el('div', {
        position: 'relative', width: px(W), height: px(H), overflow: 'hidden',
        'transform-origin': '0 0', background: scene.background || '#000000',
      });
      document.body.appendChild(stage);
      if (/00$/.test(scene.background || '')) stage.style.background = 'transparent';
      GC.stage = stage;

      var style = el('style', {}, document.head);
      // The same determinism law the timeline stage holds: grayscale AA
      // everywhere, so a glyph's raster never depends on the page's
      // render history (a first raster and a re-raster after display
      // toggles must be the same bytes).
      style.textContent = '.gc-stage, .gc-stage * { box-sizing: border-box; -webkit-font-smoothing: antialiased; }';

      if (options.fontFaces && options.fontFaces.length) {
        var fstyle = el('style', {}, document.head);
        fstyle.textContent = options.fontFaces.map(function (f) {
          var fmt = (f.url || '').indexOf('.woff2') >= 0 ? 'woff2' : 'truetype';
          return "@font-face{font-family:'" + f.family + "';src:url('" + f.url + "') format('" + fmt + "');font-display:block;}";
        }).join('\n');
      }

      var theme = scene.theme || {};
      var tracks = (scene.tracks || []).slice().sort(function (a, b) {
        return (a.z || 0) - (b.z || 0) || (a.at || 0) - (b.at || 0);
      });
      var diagnostics = [];
      var records = [];
      GC.moduleJobs = [];
      GC._moduleRecord = null;
      for (var i = 0; i < tracks.length; i++) {
        var track = tracks[i];

        // The free-composition track: not a template id but real code -
        // TypeScript, TSX, JSX or ESM - spent against the vendored
        // framework shelf. The AI (or a human in the GUI) composes with
        // any library in any combination; the engine compiles, imports
        // and drives it from the track's own clock.
        if (track.code) {
          var freeRoot = el('div', {
            position: 'absolute', inset: '0', 'pointer-events': 'none', 'z-index': String(track.z || 0),
          }, stage);
          var freeRecord = { frameHooks: [], at: track.at || 0 };
          var freeDuration = (track.duration || 0) <= 0 ? GC.duration : track.duration;
          var freeCtx = {
            root: freeRoot, params: track.params || {}, assets: scene.assets || {}, theme: theme,
            W: W, H: H, width: W, height: H, fps: GC.fps,
            duration: freeDuration, api: window.geneva,
          };
          var trackIndex = i;
          (function (idx, trk, rec, cxt) {
            GC.moduleJobs.push(function () {
              return window.__GCF.run({
                code: String(trk.code), lang: trk.lang || 'js',
                record: rec, ctx: cxt,
              }).then(function (r) {
                if (!r.ok) throw new Error('tracks[' + idx + '] module: ' + r.error);
              });
            });
          })(trackIndex, track, freeRecord, freeCtx);
          records.push({
            root: freeRoot, at: freeRecord.at, duration: freeDuration,
            hooks: freeRecord.frameHooks, record: freeRecord,
          });
          continue;
        }

        var def = T[track.template];
        if (!def) {
          diagnostics.push({ code: 'E101', message: 'unknown template ' + track.template, path: 'tracks[' + i + ']' });
          continue;
        }
        var root = el('div', {
          position: 'absolute', inset: '0', 'pointer-events': 'none', 'z-index': String(track.z || 0),
        }, stage);
        var params = {};
        for (var k in def.params) params[k] = def.params[k];
        for (var k2 in (track.params || {})) params[k2] = track.params[k2];
        var hooksBefore = GC.onFrameHooks.length;
        var ctx = {
          root: root, params: params, theme: theme, W: W, H: H,
          fps: GC.fps, duration: track.duration || GC.duration, api: window.geneva,
        };
        try {
          def.build(ctx);
        } catch (e) {
          diagnostics.push({ code: 'E504', message: 'template ' + track.template + ' failed: ' + (e && e.message) });
        }
        records.push({
          root: root, at: track.at || 0,
          duration: (track.duration || 0) <= 0 ? GC.duration : track.duration,
          hooks: GC.onFrameHooks.slice(hooksBefore),
        });
        GC.onFrameHooks.length = hooksBefore;
      }

      GC.built = true;
      GC.frame = function (t) {
        for (var i = 0; i < records.length; i++) {
          var rec = records[i];
          var local = t - rec.at;
          var visible = local >= -1e-9 && local < rec.duration;
          rec.root.style.display = visible ? '' : 'none';
          if (!visible) continue;
          // A code track owns a clock: its library's render loop (three,
          // pixi, R3F, p5) and its timers pump on the track's own local
          // time before its hooks draw.
          if (rec.record) {
            var lt = Math.max(0, local);
            GC.clock.t = lt;
            GC.pumpOwned(rec.record, lt);
          }
          for (var h = 0; h < rec.hooks.length; h++) {
            try { rec.hooks[h](local); } catch (e) { GC.errors.push(String(e && e.message || e)); }
          }
        }
        return { ok: GC.errors.length === 0, errors: GC.errors.slice(0, 8) };
      };
      var result = { ok: diagnostics.length === 0, diagnostics: diagnostics, tracks: records.length };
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
            diagnostics: [{ code: 'E504', message: 'a scene module failed: ' + (err && err.message || String(err)) }],
            tracks: records.length,
          };
        });
      }
      return result;
    },

    catalog: function () {
      return Object.keys(T).map(function (id) {
        return {
          id: id, name: T[id].name, tags: T[id].tags || [],
          params: T[id].params || {},
        };
      });
    },

    templates: T,
  };
})();
