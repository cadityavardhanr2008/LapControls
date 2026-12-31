'use strict';
// The look: where tiles go on any screen, how their glass bends the light, and the picture behind them.
window.lapGlass = (() => {
  const NS = 'http://www.w3.org/2000/svg';
  const root = document.documentElement;

  /** Fills the space with any set of tiles in their given order, keeping each one as close to square as it goes. */
  function arrange(items, x, y, w, h, out = []) {
    if (!items.length) return out;
    const scale = (w * h) / items.reduce((a, [, v]) => a + v, 0), side = Math.min(w, h);
    let n = 1, sum = items[0][1], best = Infinity;
    for (let k = 1, s = 0; k <= items.length; k++) {
      s += items[k - 1][1];
      const deep = (s * scale) / side;
      const worst = Math.max(...items.slice(0, k).map(([, v]) => { const long = (v * scale) / deep; return Math.max(long / deep, deep / long); }));
      if (worst > best) break;
      best = worst; n = k; sum = s;
    }
    const deep = (sum * scale) / side;
    let at = 0;
    for (const [name, v] of items.slice(0, n)) {
      const long = (v * scale) / deep;
      out.push(w >= h ? [name, x, y + at, deep, long] : [name, x + at, y, long, deep]);
      at += long;
    }
    return w >= h ? arrange(items.slice(n), x + deep, y, w - deep, h, out) : arrange(items.slice(n), x, y + deep, w, h - deep, out);
  }

  /** The same tiles stand next to each other wherever a page is shown: that is decided for the whole screen, W by H, and then fitted into the room that bars, notches and page buttons leave. */
  function spread(items, [W, H], w, h) {
    // a bar of a few points more or less must never put the tiles next to each other in another way, so only the usual shapes of screens count
    const long = Math.max(W, H), ratio = long / Math.max(1, Math.min(W, H)), usual = [1, 4 / 3, 1.6, 16 / 9, 2, 20 / 9, 2.8].reduce((a, b) => (Math.abs(b - ratio) < Math.abs(a - ratio) ? b : a)); W >= H ? H = long / usual : W = long / usual;
    W = Math.max(1, W - 16); H = Math.max(1, H - 32); // fixed, so that a wider gap never moves a tile to another place
    // on a phone big tiles give some of their room to small ones, until nothing is too narrow to read
    const small = Math.min(W, H) < 500, tight = (all) => Math.min(...all.map(([, , , a, b]) => Math.min(a / 150, b / 100)));
    const tries = (small ? [1, .7, .4, 0] : [1]).map((p) => () => arrange(items.map(([name, v]) => [name, v ** p]), 0, 0, W, H)); let best;
    for (const one of tries) { const all = one(); if (!best || tight(all) > tight(best)) best = all; if (tight(best) >= 1) break; }
    return best.map(([name, x, y, a, b]) => [name, x * w / W, y * h / H, a * w / W, b * h / H]);
  }

  /** Tiles that hide leave a gap. Those along one side of it grow into it, as few as can be, and every other tile stays exactly where it is. */
  function close(spots, hidden) {
    let left = spots.map((s) => [...s]), gaps = left.filter(([it]) => hidden(it)); left = left.filter(([it]) => !hidden(it)); const near = (a, b) => Math.abs(a - b) < 1;
    for (let again = true; again && gaps.length;) {
      again = false;
      for (const gap of gaps) {
        const [, x, y, w, h] = gap, inside = (from, long, start, all) => from > start - 1 && from + long < start + all + 1;
        const sides = [
          [left.filter((s) => near(s[1] + s[3], x) && inside(s[2], s[4], y, h)), 4, h, (s) => { s[3] += w; }], [left.filter((s) => near(s[1], x + w) && inside(s[2], s[4], y, h)), 4, h, (s) => { s[1] = x; s[3] += w; }],
          [left.filter((s) => near(s[2] + s[4], y) && inside(s[1], s[3], x, w)), 3, w, (s) => { s[4] += h; }], [left.filter((s) => near(s[2], y + h) && inside(s[1], s[3], x, w)), 3, w, (s) => { s[2] = y; s[4] += h; }],
        ].filter(([all, long, span]) => all.length && Math.abs(all.reduce((sum, s) => sum + s[long], 0) - span) < 1 + all.length).sort((a, b) => a[0].length - b[0].length);
        if (!sides[0]) continue; const [all, , , grow] = sides[0]; all.forEach(grow); gaps = gaps.filter((g) => g !== gap); again = true; break;
      }
    }
    return left;
  }

  // ---- the glass. The slow part, blurring what lies behind it, is done once for the whole screen. The graphics card then draws every
  // tile's glass from that, live. A browser's own backdrop filter blurs again for every tile in every frame, which no tablet does fast enough
  const feel = {};
  /** What the settings say about the glass, for the pictures and for the style sheet. */
  function tune(look, first) {
    for (const k of ['edge', 'soft', 'frost', 'vivid', 'shine', 'line', 'sun', 'shineThrough', 'touch', 'move']) feel[k] = +(look[k] ?? first[k][0]);
    const much = +(look.much ?? 100) / 100; // one bar for all of it: from flat, to what is set, to as strong as it gets
    for (const [k, most] of Object.entries({ edge: 40, shine: 95, shineThrough: 90, touch: 100, move: 100 })) feel[k] = much < 1 ? feel[k] * much : feel[k] + Math.max(0, most - feel[k]) * (much - 1);
    const css = { frost: `${feel.frost * .16}px`, vivid: feel.vivid / 100, shine: feel.shine / 100, line: `${feel.line}px`, sun: `${feel.sun}deg`, base: (100 - .66 * feel.shineThrough) / 100, touch: feel.touch / 100 };
    for (const [k, v] of Object.entries(css)) root.style.setProperty(`--${k}`, v);
  }
  const canvas = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) }), pen = (c) => c.getContext('2d', { willReadFrequently: true });
  /** Blurs in place: three running averages look like the bell curve of a real blur. */
  function blur(d, w, h, sigma) {
    const r = Math.round((Math.sqrt(4 * sigma * sigma + 1) - 1) / 2); if (r < 1) return;
    const line = new Float32Array(Math.max(w, h) * 3), size = 2 * r + 1;
    const along = (n, start, step) => {
      for (let i = 0, k = start; i < n; i++, k += step) for (let c = 0; c < 3; c++) line[i * 3 + c] = d[k + c];
      for (let c = 0; c < 3; c++) {
        let sum = 0; for (let i = -r; i <= r; i++) sum += line[Math.max(0, Math.min(n - 1, i)) * 3 + c];
        for (let i = 0, k = start + c; i < n; i++, k += step) { d[k] = sum / size; sum += line[Math.min(n - 1, i + r + 1) * 3 + c] - line[Math.max(0, i - r) * 3 + c]; }
      }
    };
    for (let n = 0; n < 3; n++) { for (let y = 0; y < h; y++) along(w, y * w * 4, 4); for (let x = 0; x < w; x++) along(h, x * 4, w * 4); }
  }
  const load = (url) => new Promise((yes, no) => { const img = new Image(); img.onload = () => yes(img); img.onerror = no; img.src = url; });
  const scenes = new Map();
  /** What is behind the glass, on the whole screen: once as blurred as in the middle of a tile, and once as near its rim. */
  function behind({ key, picture, black, bands }) {
    const [W, H] = [innerWidth, innerHeight], id = [W, H, feel.soft, feel.frost, feel.vivid, key.length, key.slice(-80)].join();
    if (scenes.has(id)) return scenes.get(id);
    if (scenes.size > 3) scenes.delete(scenes.keys().next().value);
    const made = (async () => {
      const near = canvas(W, H), g = pen(near); g.fillStyle = '#141619'; if (black) g.fillStyle = '#000'; g.fillRect(0, 0, W, H);
      if (!black) {
        const img = await load(picture || `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="${NS}" width="1200" height="800" viewBox="0 0 1200 800">${shapes(bands)}</svg>`)}`), by = Math.max(W / img.width, H / img.height);
        g.drawImage(img, (W - img.width * by) / 2, (H - img.height * by) / 2, img.width * by, img.height * by);
      }
      const all = g.getImageData(0, 0, W, H), d = all.data, v = feel.vivid / 100;
      if (v !== 1) for (let i = 0; i < d.length; i += 4) { const l = d[i] * .213 + d[i + 1] * .715 + d[i + 2] * .072; for (let c = 0; c < 3; c++) d[i + c] = l + (d[i + c] - l) * v; }
      g.putImageData(all, 0, 0);
      const small = canvas(W / 2, H / 2), s = pen(small); s.drawImage(near, 0, 0, small.width, small.height); // a strong blur needs no fine picture
      const half = s.getImageData(0, 0, small.width, small.height); blur(half.data, small.width, small.height, feel.frost * .08); s.putImageData(half, 0, 0);
      blur(d, W, H, feel.soft * .05);
      return { W, H, near: all, small };
    })();
    scenes.set(id, made); made.catch(() => scenes.delete(id)); return made;
  }
  // blurred in the middle, and clear but bent along the rim, as in thick glass
  const CORNERS = `attribute vec2 p; uniform vec4 box; uniform vec2 page; varying vec2 at; void main() { at = p * box.zw; vec2 c = (box.xy + at) / page * 2. - 1.; gl_Position = vec4(c.x, -c.y, 0, 1); }`;
  const GLASS = `precision highp float; varying vec2 at; uniform vec4 box; uniform vec2 from, full; uniform vec3 zoom; uniform float round, rim, far, fine, show; uniform sampler2D near, soft;
    void main() {
      vec2 d = at - clamp(at, vec2(round), box.zw - round), side = min(at, box.zw - at), n; float deep;
      if (d.x != 0. && d.y != 0.) { float l = length(d); deep = round - l; n = d / l; }
      else if (side.x < side.y) { deep = side.x; n = vec2(at.x < box.z * .5 ? -1. : 1., 0.); } else { deep = side.y; n = vec2(0., at.y < box.w * .5 ? -1. : 1.); }
      vec2 here = from + zoom.xy + (at - zoom.xy) / zoom.z; float push = pow(max(0., 1. - deep / rim), 2.) * far;
      vec3 c = mix(texture2D(soft, here / full).rgb, texture2D(near, (here - n * push) / full).rgb, clamp(1. - deep / (rim * .62), 0., 1.));
      gl_FragColor = vec4(c, 1.) * clamp(deep * fine + .5, 0., 1.) * show;
    }`;
  /** The canvas that draws all the glass on the screen. `lost` is told when the graphics card has dropped it. */
  function lens(lost) {
    const c = document.createElement('canvas'), gl = c.getContext('webgl', { antialias: false, depth: false }); if (!gl) return null;
    c.className = 'glass'; c.setAttribute('aria-hidden', 'true'); const prog = gl.createProgram(), at = {}, seen = new Map();
    for (const [kind, code] of [[gl.VERTEX_SHADER, CORNERS], [gl.FRAGMENT_SHADER, GLASS]]) { const part = gl.createShader(kind); gl.shaderSource(part, code); gl.compileShader(part); gl.attachShader(prog, part); }
    gl.bindAttribLocation(prog, 0, 'p'); gl.linkProgram(prog); if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { console.error('glass', gl.getProgramInfoLog(prog)); return null; }
    gl.useProgram(prog); for (const k of ['box', 'page', 'from', 'full', 'zoom', 'round', 'rim', 'far', 'fine', 'show', 'near', 'soft']) at[k] = gl.getUniformLocation(prog, k);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.uniform1i(at.near, 0); gl.uniform1i(at.soft, 1); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    const hold = (picture) => { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, picture); return t; };
    /** `views`: what is behind, each with how much it shows. `tiles`: [x, y, w, h, round, zoom], as they lie on the screen. */
    const draw = (w, h, views, tiles, strength) => {
      const fine = Math.min(devicePixelRatio, 1.5), W = Math.round(w * fine), H = Math.round(h * fine); if (c.width !== W || c.height !== H) { c.width = W; c.height = H; }
      for (const [scene, pair] of seen) if (!views.some(([v]) => v === scene)) { pair.forEach((t) => gl.deleteTexture(t)); seen.delete(scene); }
      gl.viewport(0, 0, W, H); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); gl.uniform2f(at.page, w, h); gl.uniform1f(at.fine, fine);
      for (const [scene, show] of views) {
        if (!seen.has(scene)) { gl.activeTexture(gl.TEXTURE0); seen.set(scene, [hold(scene.near), hold(scene.small)]); }
        seen.get(scene).forEach((t, n) => { gl.activeTexture(gl.TEXTURE0 + n); gl.bindTexture(gl.TEXTURE_2D, t); }); gl.uniform2f(at.full, scene.W, scene.H); gl.uniform1f(at.show, show);
        for (const [a, b, tw, th, round, zoom] of tiles) {
          gl.uniform4f(at.box, a, b, tw, th); gl.uniform2f(at.from, a, b); gl.uniform3f(at.zoom, ...zoom); gl.uniform1f(at.round, Math.max(.01, Math.min(round, tw / 2, th / 2)));
          gl.uniform1f(at.rim, Math.max(1, Math.min(feel.edge, tw / 3, th / 3))); gl.uniform1f(at.far, strength * feel.edge * 2.25); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); // so that nothing from further away than the edge is wide shows in it
        }
      }
    };
    c.addEventListener('webglcontextlost', () => { c.remove(); lost(); });
    return { c, draw };
  }

  /** Glass gives way where it is pressed: from 1 at the start to its most, a little past it on the way. */
  const give = (t) => 1 + .06 * feel.move / 100 * (t < 1 ? 1 + 2.7 * (t - 1) ** 3 + 1.7 * (t - 1) ** 2 : 1);

  const put = (el, x, y, w, h) => Object.assign(el.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` });

  // ---- the picture behind the glass, in four colours from dark to light
  const PLAIN = ['#141619', '#1d2126', '#292f36', '#7099c0'];
  const shapes = ([deep, mid, warm, light]) => `<rect width="1200" height="800" fill="${deep}"/><circle cx="905" cy="215" r="250" fill="${light}"/>
      <path d="M0 250C240 90 420 420 690 330S1010 330 1200 470V800H0z" fill="${warm}"/>
      <path d="M0 430C210 330 380 610 640 520S980 520 1200 640V800H0z" fill="${mid}"/>
      <path d="M0 640C260 560 470 770 760 690S1080 700 1200 750V800H0z" fill="${deep}"/>
      <path d="M0 330C230 190 420 500 700 410" stroke="${light}" stroke-width="26" fill="none" stroke-linecap="round"/>`;
  function scene(colors) {
    const at = document.getElementById('scene'), old = [...at.children], s = document.createElementNS(NS, 'svg');
    s.setAttribute('viewBox', '0 0 1200 800'); s.setAttribute('preserveAspectRatio', 'xMidYMid slice');
    s.innerHTML = shapes(colors);
    at.prepend(s);
    for (const one of old) if (!one.classList.contains('old')) { one.classList.add('old'); setTimeout(() => one.remove(), 1000); } // also one that came a moment ago, or it would stay on top
  }
  /** A made-up cover, for songs that come without one. */
  const cover = ([deep, mid, warm, light]) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="${NS}" viewBox="0 0 100 100"><rect width="100" height="100" fill="${warm}"/><circle cx="66" cy="36" r="21" fill="${light}"/><path d="M0 62C24 48 40 82 66 70S90 66 100 72V100H0z" fill="${mid}"/><path d="M0 82C30 74 52 96 100 86V100H0z" fill="${deep}"/></svg>`)}`;

  // four colours from a picture: the commonest ones that differ, from darkest to lightest
  const bright = ([r, g, b]) => (r * .3 + g * .59 + b * .11) / 255;
  const toward = (c, to, by) => c.map((v) => Math.round(v + (to - v) * by));
  function colors(d) {
    const seen = new Map();
    for (let i = 0; i < d.length; i += 4) {
      const c = [d[i], d[i + 1], d[i + 2]], k = c.map((v) => v >> 5).join(), s = seen.get(k) ?? [0, 0, 0, 0];
      c.forEach((v, j) => { s[j] += v; }); s[3]++; seen.set(k, s);
    }
    const all = [...seen.values()].map(([r, g, b, n]) => { const c = [r / n, g / n, b / n]; return [c, n * (.3 + (Math.max(...c) - Math.min(...c)) / 255)]; }).sort((a, b) => b[1] - a[1]);
    const out = [];
    for (const [c] of all) if (out.length < 4 && out.every((o) => Math.hypot(...c.map((v, i) => v - o[i])) > 60)) out.push(c);
    while (out.length < 4) out.push(toward(out[0], bright(out[0]) > .5 ? 0 : 255, .28 * out.length)); // a cover of one colour gets its shades
    out.sort((a, b) => bright(a) - bright(b));
    if (bright(out[0]) > .35) out[0] = toward(out[0], 0, .6);
    while (bright(out[3]) < .6) out[3] = toward(out[3], 255, .25); // bars and graphs use it on dark glass
    return out.map((c) => `#${c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`);
  }
  /** Resolves to the picture's colours, or fails when it is no picture. */
  const colorsOf = (url) => new Promise((yes, no) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement('canvas'); c.width = c.height = 24;
      const g = c.getContext('2d'); g.drawImage(img, 0, 0, 24, 24);
      yes(colors(g.getImageData(0, 0, 24, 24).data));
    };
    img.onerror = no; img.src = url;
  });

  return { arrange, spread, close, tune, put, behind, lens, give, scene, cover, colorsOf, PLAIN };
})();
