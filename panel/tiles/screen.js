'use strict';
// The Mac's screen, live. The Mac sends H.264, and this device's own video chip turns it back into pictures. Fingers become the pointer.
{
  const { kind, h, t, text, icon, app, permit, PRESS, typed, busy } = lap;
  const quietly = (promise) => promise.catch(() => {});

  /** A made-up desktop, where there is no Mac to show: on the website and in the preview. */
  function pretend(canvas) {
    const g = Object.assign(canvas, { width: 1280, height: 800 }).getContext('2d'), box = (x, y, w, high, color, r = 12) => { g.fillStyle = color; g.beginPath(); g.roundRect(x, y, w, high, r); g.fill(); };
    box(0, 0, 1280, 800, '#43607d', 0); box(-200, 480, 1100, 900, '#364f69', 450); box(520, 380, 1200, 1100, '#2c4259', 550); box(0, 0, 1280, 30, 'rgba(20,24,28,.55)', 0);
    g.fillStyle = '#fff'; g.font = '600 15px Archivo, sans-serif'; g.fillText('Notes    File    Edit    View', 24, 20); g.fillText('18:30', 1216, 20);
    const pane = (x, y, w, high, title, color) => { box(x, y, w, high, color, 14); box(x + 16, y + 16, 12, 12, '#d96b62', 6); box(x + 36, y + 16, 12, 12, '#e0ae65', 6); box(x + 56, y + 16, 12, 12, '#57b889', 6); g.fillStyle = 'rgba(20,24,28,.7)'; g.fillText(title, x + 84, y + 27); };
    pane(110, 90, 620, 470, 'Packing list', '#f3f4f5'); ['Rain jacket', 'Tickets', 'Charger', 'Good book'].forEach((words, i) => { box(150, 160 + i * 64, 24, 24, i < 2 ? '#7099c0' : '#cfd6dc', 7); g.fillStyle = '#263748'; g.font = '500 22px Archivo, sans-serif'; g.fillText(words, 192, 180 + i * 64); });
    g.font = '600 15px Archivo, sans-serif'; pane(620, 250, 540, 380, 'Photos', '#dfe4e8'); ['#7fa796', '#7099c0', '#e0ae65', '#8b93b3', '#d8dde3', '#43607d'].forEach((c, i) => box(644 + (i % 3) * 168, 304 + Math.floor(i / 3) * 156, 152, 140, c, 10));
    box(390, 716, 500, 70, 'rgba(255,255,255,.28)', 22); ['#7099c0', '#57b889', '#e0ae65', '#d96b62', '#8b93b3', '#f3f4f5', '#263748'].forEach((c, i) => box(408 + i * 68, 728, 48, 46, c, 12));
  }

  const HELD = { mac: [['⌘', 'cmd', 'Command'], ['⌥', 'alt', 'Option'], ['⌃', 'ctrl', 'Control'], ['⇧', 'shift', 'Shift']], windows: [['Ctrl', 'cmd', 'Control'], ['Alt', 'alt', 'Alt'], ['Win', 'win', 'Windows'], ['⇧', 'shift', 'Shift']], linux: [['Ctrl', 'cmd', 'Control'], ['Alt', 'alt', 'Alt'], ['Super', 'win', 'Super'], ['⇧', 'shift', 'Shift']] }, MORE = [['Esc', 'Escape', 'Escape'], ['Tab', 'Tab', 'Tab'], ['←', 'ArrowLeft', 'Left'], ['↑', 'ArrowUp', 'Up'], ['↓', 'ArrowDown', 'Down'], ['→', 'ArrowRight', 'Right']];
  /** Where a key is, for a shortcut. */
  const place = (c) => (/^[a-z]$/i.test(c) ? `Key${c.toUpperCase()}` : /^\d$/.test(c) ? `Digit${c}` : { ' ': 'Space', ',': 'Comma', '.': 'Period', '-': 'Minus', '=': 'Equal', '+': 'Equal', '/': 'Slash', '\n': 'Enter' }[c]);
  const PAD = '        '; // something for the delete key to delete, or an empty field would keep it to itself

  /** An iPhone or iPad gives the quick decoder only to pages with a certificate, which no laptop at home has. But it plays films, so each piece becomes a moment of one. */
  const bytes = (...parts) => { const all = parts.flat(9).map((x) => (typeof x === 'number' ? [x] : typeof x === 'string' ? [...x].map((c) => c.charCodeAt(0)) : x)), out = new Uint8Array(all.reduce((n, x) => n + x.length, 0)); let at = 0; for (const x of all) { out.set(x, at); at += x.length; } return out; };
  const four = (n) => [n >>> 24 & 255, n >>> 16 & 255, n >>> 8 & 255, n & 255], two = (n) => [n >> 8 & 255, n & 255], none = (n) => new Uint8Array(n), box = (name, ...parts) => { const inside = bytes(...parts); return bytes(four(inside.length + 8), name, inside); };
  const SQUARE = [four(0x10000), none(12), four(0x10000), none(12), four(0x40000000)];
  /** What a film says about itself before it begins: one track of H.264, in thousandths of a second. */
  const opening = ([w, high], a, b) => bytes(box('ftyp', 'isom', four(1), 'isomavc1'), box('moov', box('mvhd', none(12), four(1000), none(4), four(0x10000), two(0x100), none(10), SQUARE, none(24), four(2)),
    box('trak', box('tkhd', four(7), none(8), four(1), none(24), SQUARE, two(w), none(2), two(high), none(2)), box('mdia', box('mdhd', none(12), four(1000), none(4), two(0x55c4), none(2)), box('hdlr', none(8), 'vide', none(13)),
      box('minf', box('vmhd', four(1), none(8)), box('dinf', box('dref', four(0), four(1), box('url ', four(1)))), box('stbl', box('stsd', four(0), four(1), box('avc1', none(6), two(1), none(16), two(w), two(high), four(0x480000), four(0x480000), none(4), two(1), none(32), two(24), two(0xffff),
        box('avcC', 1, a.subarray(1, 4), 0xff, 0xe1, two(a.length), a, 1, two(b.length), b))), box('stts', none(8)), box('stsc', none(8)), box('stsz', none(12)), box('stco', none(8)))))), box('mvex', box('trex', four(0), four(1), four(1), none(12)))));
  const moment = (n, at, long, whole, data) => { const head = (from) => box('moof', box('mfhd', four(0), four(n)), box('traf', box('tfhd', four(0x20000), four(1)), box('tfdt', four(0x1000000), none(4), four(at)), box('trun', four(0x701), four(1), four(from), four(long), four(data.length), four(whole ? 0x2000000 : 0x1010000)))); return bytes(head(head(0).length + 8), box('mdat', data)); };
  /** The parts of a piece, which begin with 0 0 1 or 0 0 0 1. */
  const cut = (d) => { const out = []; let from = -1; for (let i = 0; i + 2 < d.length; i++) if (!d[i] && !d[i + 1] && d[i + 2] === 1) { if (from >= 0) out.push(d.subarray(from, d[i - 1] ? i : i - 1)); from = i + 3; i += 2; } if (from >= 0) out.push(d.subarray(from)); return out; };
  class Reel {
    constructor(to) { Object.assign(this, { to, state: 'unconfigured', wait: [], n: 0, at: 0, whole: [], since: 0 }); }
    configure({ codec, size, long }) {
      const film = this.film = new (window.ManagedMediaSource ?? window.MediaSource)(), v = this.video = Object.assign(document.createElement('video'), { muted: true, playsInline: true, disableRemotePlayback: true, className: 'stage-reel' }); Object.assign(this, { size, long, state: 'configured' });
      film.onsourceopen = () => { try { this.into = film.addSourceBuffer(`video/mp4; codecs="${codec}"`); } catch { return this.fail(); } this.into.onupdateend = () => this.next(); this.into.onerror = () => this.fail(); this.next(); };
      v.onerror = () => this.fail(); document.body.append(v); v.src = URL.createObjectURL(film);
      const drawn = () => { if (this.state === 'closed') return; this.to.output({ displayWidth: v.videoWidth, displayHeight: v.videoHeight, film: v, close() {} }); v.requestVideoFrameCallback(drawn); }; v.requestVideoFrameCallback(drawn);
    }
    fail() { if (this.state !== 'closed') { this.close(); this.to.error(); } }
    decode({ type, data, timestamp }) {
      const parts = cut(data), a = parts.find((p) => (p[0] & 31) === 7), b = parts.find((p) => (p[0] & 31) === 8), whole = type === 'key'; if (whole && a && b && !this.begun) { this.begun = true; this.wait.push([opening(this.size, a, b)]); }
      if (whole) { this.whole.push(this.at / 1000); this.since = 0; } else if (++this.since > 900) { this.since = 0; this.to.stale(); } // only what is before a whole picture can be thrown away
      this.wait.push([moment(++this.n, this.at, this.long, whole, bytes(parts.filter((p) => ![7, 8, 9].includes(p[0] & 31)).map((p) => [four(p.length), p]))), timestamp]); this.at += this.long; this.next();
    }
    next() {
      const { into, video: v } = this; if (!into || into.updating || this.state === 'closed') return;
      if (v.buffered.length) { const end = v.buffered.end(v.buffered.length - 1), late = end - v.currentTime; if (late > 3 || v.currentTime < v.buffered.start(v.buffered.length - 1)) v.currentTime = end - .05; v.playbackRate = late > .25 ? 2 : late > .12 ? 1.25 : 1; if (v.paused) quietly(v.play()); }
      if (this.whole.length > 2 && v.currentTime > this.whole[1]) { this.whole.shift(); return into.remove(0, this.whole[0]); }
      const [data, n] = this.wait.shift() ?? []; if (!data) return; try { into.appendBuffer(data); } catch { return this.fail(); } if (n) this.to.taken(n);
    }
    close() { this.state = 'closed'; const { video: v } = this; if (v) { v.pause(); URL.revokeObjectURL(v.src); v.remove(); } }
  }
  const player = () => window.VideoDecoder ?? ((window.ManagedMediaSource ?? window.MediaSource) && Reel);
  const TINTS = { strong: 'contrast(1.4)', dim: 'brightness(.6)', warm: 'sepia(.45)', grey: 'grayscale(1)', other: 'invert(1) hue-rotate(180deg)' };

  kind('screen', {
    name: 'Mac screen', group: 'Keys', weight: 6, look: 'screen-tile', about: 'See your Mac’s screen here and work it with your fingers', find: 'mirror remote desktop display vnc monitor share live',
    options: {
      use: ['copy', { copy: 'What your Mac shows', more: 'One more screen for your Mac' }, 'This tile is', { note: 'One more screen gives you more room: drag windows onto it, as with a second monitor. It begins when it fills your device, and ends when you go back to the page. Its windows then go back to your Mac.' }],
      display: ['', 'list:displays', 'Which screen', { none: 'The main one', when: (o) => o.use !== 'more' }],
      side: ['', { '': 'Where I put it in the Mac’s own settings', right: 'To the right of the Mac', left: 'To the left of the Mac', above: 'Above the Mac', below: 'Below the Mac' }, 'It stands', { note: 'The pointer leaves your Mac’s screen on that side.', when: (o) => o.use === 'more' && lapWords.system === 'mac' }],
      room: ['2', { 2: 'The same shape as this device', '1280x720': '1280 × 720, 720p (16:9)', '1600x900': '1600 × 900 (16:9)', '1920x1080': '1920 × 1080, 1080p (16:9)', '2560x1440': '2560 × 1440, 1440p (16:9)', '1280x800': '1280 × 800 (16:10)', '1440x900': '1440 × 900 (16:10)', '1680x1050': '1680 × 1050 (16:10)', '1920x1200': '1920 × 1200 (16:10)', '2560x1600': '2560 × 1600 (16:10)', '1024x768': '1024 × 768 (4:3)', '1600x1200': '1600 × 1200 (4:3)', '2048x1536': '2048 × 1536 (4:3)' }, 'Resolution', { note: 'More pixels make more room, and smaller words.', when: (o) => o.use === 'more' }],
      sharp: ['fine', { light: '720p, for slow Wi-Fi', hd: '1080p', qhd: '1440p', fine: 'As many pixels as this device has, up to 4K', best: 'Up to 4K with twice the data, for the cable' }, 'Picture quality', { part: 'The picture' }],
      pace: ['30', { 15: '15 fps, saves battery', 30: '30 fps', 60: '60 fps' }, 'Frame rate', { note: 'It is sent only while this page is open, straight to your device and encrypted. Nothing is saved.' }],
      fit: ['whole', { whole: 'Show all of it', fill: 'Fill the tile and cut the edges' }, 'When it has another shape'], full: [false, 'switch', 'Fill the device when its page opens'],
      control: [true, 'switch', 'Fingers and keyboard work the Mac', { note: 'Off, you only watch.', part: 'Fingers' }],
      fingers: ['touch', { touch: 'Like a tablet: what you tap is clicked', pad: 'Like a trackpad: they move the pointer' }, 'Fingers work', { note: 'Tap to click, hold for a right click, hold and move to drag. Two fingers look closer. As a tablet one finger scrolls, as a trackpad two do.', when: (o) => o.control }],
      speed: [1.6, [.4, 4, .1], 'Pointer speed', { when: (o) => o.control && o.fingers === 'pad' }], scroll: [1, [.3, 4, .1], 'Scroll speed', { when: (o) => o.control }],
      zoom: [100, [100, 400, 10], 'How close it begins', { note: '100 is all of it.', part: 'Easier to see' }], tint: ['none', { none: 'As they are', strong: 'With more contrast', dim: 'Darker', warm: 'Warmer, for the evening', grey: 'Black and white', other: 'Turned around: dark becomes light' }, 'Colours'],
      pointer: [true, 'switch', 'Show the pointer'], tools: [true, 'switch', 'Show the buttons on the picture'],
    },
    demo: () => ({ may: true, press: true, demo: true }),
    make(el, o, tile) {
      const canvas = h('canvas', { role: 'img', 'aria-label': t('Your Mac’s screen') }), g = canvas.getContext('2d', { alpha: false }), note = h('p.stage-note', {}, t('Waiting for the picture…')), again = h('button.stage-again', { hidden: true, onclick: () => (more && !filled() ? whole(true) : ask()) }, t('Show it again'));
      const send = (type, value, quiet = true) => quietly(tile.send({ type, value }, quiet)); let decoder, codec, last = 0, asked = 0, wide = 0, open = false, settle, over = '', gone = false, demo = false, may = null;
      const more = o.use === 'more', filled = () => stage.classList.contains('whole'), most = { light: 1280, hd: 1920, qhd: 2560 }[o.sharp] ?? 3840;
      const say = (words, button) => { over = words; text(note, words); note.hidden = !words; again.hidden = !button; };

      // ---- the picture
      /** Asks for as many pixels as there is room for, and for a whole picture to begin with. */
      const ask = () => {
        if (gone || demo || (more && !filled())) return; asked = Date.now(); if (over) say(t('Waiting for the picture…'));
        tile.send({ type: 'look', value: { wide, room: [innerWidth, innerHeight].map((v) => Math.round(v * devicePixelRatio)) } }, true).then(() => { if (!player() && !demo) say(t('Update “Android System WebView” in the Play Store to see your Mac here.')); }, (e) => { if (e?.why) invent(); });
      };
      /** The preview in the Mac's window and the website have no Mac to look at. */
      const invent = () => { demo = true; pretend(canvas); say(''); size(); };
      const lost = () => { if (Date.now() - asked > 1000) ask(); };
      const taken = (stamp) => send('seen', Math.round(stamp / 1000)), show = (frame) => {
        if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) { canvas.width = frame.displayWidth; canvas.height = frame.displayHeight; begin(); fit(); }
        g.drawImage(frame.film ?? frame, 0, 0); const at = frame.timestamp; frame.close(); if (!note.hidden) say(''); if (at != null) taken(at);
      };
      const hear = ({ detail: { screen: m } }) => {
        const Player = player(); if (!m || m.tile !== tile.id || gone || !Player || (more && !filled())) return; if (m.over) { if (decoder && decoder.state !== 'closed') decoder.close(); decoder = null; return say(t(m.over), true); }
        if (m.whole && (!decoder || m.n === 1 || m.codec !== codec)) {
          if (decoder && decoder.state !== 'closed') decoder.close(); const mine = decoder = new Player({ taken, stale: () => ask(), output: (f) => (mine === decoder ? show(f) : f.close()), error: () => { if (mine === decoder) { decoder = null; lost(); } } });
          codec = m.codec; decoder.configure({ codec, optimizeForLatency: true, ...(Player === Reel && { size: m.size, long: Math.round(1000 / o.pace) }) });
        }
        if (!decoder || decoder.state === 'closed' || (!m.whole && m.n !== last + 1)) { lost(); if (!decoder || decoder.state === 'closed') return; } last = m.n;
        const piece = { type: m.whole ? 'key' : 'delta', timestamp: m.n * 1000, data: Uint8Array.fromBase64?.(m.data) ?? Uint8Array.from(atob(m.data), (c) => c.charCodeAt(0)) }; decoder.decode(Player === Reel ? piece : new EncodedVideoChunk(piece));
      };
      addEventListener('lap-state', hear);

      // ---- where it is: as large as it fits, or closer
      const view = { z: 1, x: 0, y: 0 }; let room = [1, 1];
      const base = () => { const [w, high] = room, sides = [w / canvas.width, high / canvas.height], s = o.fit === 'fill' && !stage.classList.contains('whole') ? Math.max(...sides) : Math.min(...sides); return [canvas.width * s, canvas.height * s]; };
      /** As close as the settings say, on the middle. */
      const begin = () => { const [w, high] = base(), z = o.zoom / 100; Object.assign(view, { z, x: (room[0] - w * z) / 2, y: (room[1] - high * z) / 2 }); };
      function fit() {
        const [w, high] = base(), hold = (v, size, all) => (size * view.z <= all ? (all - size * view.z) / 2 : Math.min(0, Math.max(all - size * view.z, v))); view.x = hold(view.x, w, room[0]); view.y = hold(view.y, high, room[1]);
        Object.assign(canvas.style, { width: `${w}px`, height: `${high}px`, transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})` });
        const need = Math.min(most, Math.ceil(w * view.z * devicePixelRatio / 160) * 160); clearTimeout(settle); if (need !== wide) settle = setTimeout(() => { wide = need; ask(); }, wide ? 500 : 0); // not for every step of a pinch
      }

      // ---- fingers
      const stage = h('div.stage', {}, canvas, note, again), fingers = new Map(), pad = o.fingers === 'pad', by = o.scroll; canvas.style.filter = TINTS[o.tint] ?? ''; let mode = '', two = [0, 0, 0], from, held, far = 0, tapped = 0, pinch, sum = [0, 0], frame, speed = [0, 0], moved = 0, glide;
      const at = ([x, y]) => { const r = canvas.getBoundingClientRect(); return [(x - r.left) / r.width, (y - r.top) / r.height].map((v) => Math.min(1, Math.max(0, v))); }, inside = ([x, y]) => { const r = canvas.getBoundingClientRect(); return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; };
      const click = (what, p) => { app('vibrate', [10]); send('click', { what, at: pad ? null : at(p) }, false); };
      const flush = () => { frame = null; if (mode === 'drag' && !pad) return send('at', { at: at(from) }); const [x, y] = sum; if (!x && !y) return; sum = [0, 0]; if (mode === 'drag' || mode === 'move') return send('move', [x * o.speed, y * o.speed].map((v) => Math.round(v * 100) / 100)); const r = canvas.getBoundingClientRect(); send('scroll', [x * by / r.width, y * by / r.height]); }, soon = () => { frame ??= requestAnimationFrame(flush); };
      const spread = () => { const [a, b] = [...fingers.values()]; return { d: Math.hypot(a[0] - b[0], a[1] - b[1]), x: (a[0] + b[0]) / 2, y: (a[1] + b[1]) / 2 }; };
      stage.onpointerdown = (e) => {
        if (e.target.closest('button, textarea') || (more && !filled()) || (!o.control && !stage.classList.contains('whole'))) return; e.preventDefault(); stage.setPointerCapture(e.pointerId); cancelAnimationFrame(glide); const p = [e.clientX, e.clientY]; fingers.set(e.pointerId, p); clearTimeout(held);
        if (fingers.size === 2 && mode !== 'drag') { if (mode === 'move') { cancelAnimationFrame(frame); flush(); } mode = pad ? 'two' : 'pinch'; two = [0, 0, 0]; pinch = spread(); return; } if (fingers.size > 1) return;
        mode = 'tap'; from = p; far = 0; speed = [0, 0]; if (o.control && (pad || inside(p))) held = setTimeout(() => { mode = 'hold'; app('vibrate', [25]); }, 450);
      };
      stage.onpointermove = (e) => {
        const before = fingers.get(e.pointerId); if (!before) return; const p = [e.clientX, e.clientY], dx = p[0] - before[0], dy = p[1] - before[1]; fingers.set(e.pointerId, p);
        if (mode === 'two' || (mode === 'scroll' && pad)) { // two fingers on a trackpad: apart is closer, together is scrolling
          if (fingers.size < 2) return; const now = spread(), [mx, my] = [now.x - pinch.x, now.y - pinch.y]; if (mode === 'two') { two = [two[0] + mx, two[1] + my, two[2] + now.d - pinch.d]; if (Math.abs(two[2]) > 30) mode = 'pinch'; else if (Math.hypot(two[0], two[1]) > 10) mode = 'scroll'; }
          if (mode === 'scroll') { roll([mx, my]); pinch = now; return; } if (mode === 'two') { pinch = now; return; }
        }
        if (mode === 'pinch') {
          if (fingers.size < 2) return; const now = spread(), r = stage.getBoundingClientRect(), z = Math.min(8, Math.max(1, view.z * now.d / (pinch.d || 1))), [x, y] = [pinch.x - r.left, pinch.y - r.top];
          view.x = now.x - r.left - (x - view.x) * z / view.z; view.y = now.y - r.top - (y - view.y) * z / view.z; view.z = z; pinch = now; return fit();
        }
        far += Math.hypot(dx, dy); if (far < 8) return; clearTimeout(held);
        if (!filled()) { if (pad) { mode = 'none'; return; } if (mode === 'tap') { const way = [Math.abs(p[0] - from[0]), Math.abs(p[1] - from[1])]; if (lapPanel.down ? way[1] >= way[0] : way[0] >= way[1]) return; } } // that way the pages turn
        if (mode === 'hold') { mode = 'drag'; send('click', { what: 'down', at: pad ? null : at(from) }, false); } if (mode === 'drag' || mode === 'move') { from = p; if (pad) { sum[0] += dx; sum[1] += dy; } return soon(); }
        if (mode === 'tap') { mode = !o.control ? 'pan' : pad ? 'move' : 'scroll'; if (mode === 'scroll') send('at', { at: at(from) }); } if (mode === 'pan') { view.x += dx; view.y += dy; return fit(); }
        if (mode === 'scroll') roll([dx, dy]);
      };
      const roll = ([dx, dy]) => { const now = performance.now(), gap = Math.max(4, now - moved); moved = now; speed = [speed[0] * .6 + dx / gap * .4, speed[1] * .6 + dy / gap * .4]; sum[0] += dx; sum[1] += dy; soon(); };
      stage.onpointerup = stage.onpointercancel = (e) => {
        if (!e.pointerId) fingers.clear(); else if (!fingers.delete(e.pointerId)) return; clearTimeout(held); const p = [e.clientX, e.clientY], was = mode; if (fingers.size) return; if (frame) { cancelAnimationFrame(frame); flush(); } mode = ''; // what is left of the way still counts
        if (was === 'drag') return send('click', { what: 'up', at: pad ? null : at(from) }); if (e.type === 'pointercancel' || !o.control || was === 'none') return; if (pad && !filled()) return whole(true);
        if (was === 'hold' || was === 'two') return click('right', p); if (was === 'tap' && (pad || inside(p))) { const twice = Date.now() - tapped < 320; tapped = twice ? 0 : Date.now(); return click(twice ? 'double' : 'left', p); }
        if (was === 'scroll' && performance.now() - moved < 60) { let before = performance.now(); const on = (now) => { const gap = Math.min(40, now - before); before = now; sum[0] += speed[0] * gap; sum[1] += speed[1] * gap; flush(); speed = speed.map((s) => s * .955 ** (gap / 16)); if (Math.hypot(...speed) > .03) glide = requestAnimationFrame(on); }; glide = requestAnimationFrame(on); }
      };
      stage.oncontextmenu = (e) => e.preventDefault();

      // ---- keyboard
      const area = h('textarea.stage-text', { 'aria-label': t('Text for your Mac'), autocapitalize: 'off', autocomplete: 'off', autocorrect: 'off', spellcheck: 'false', tabindex: '-1' }), down = new Set(); let there = PAD, line = Promise.resolve();
      const key = (type, value) => { line = line.then(() => tile.send({ type, value })).catch(() => {}); }, combo = (name) => { key('press', [...down, name].join('+')); down.clear(); mark(); }, clean = () => { area.value = there = PAD; area.setSelectionRange(PAD.length, PAD.length); };
      area.oninput = (e) => {
        const [back, words] = typed(there, area.value); there = area.value;
        if (down.size && !back && place(words)) { combo(place(words)); return clean(); }
        for (let i = 0; i < back; i++) key('press', 'Backspace'); if (words) key('type', words); if (!e.isComposing && (there.length < 4 || there.length > 200 || words.includes('\n'))) clean();
      };
      const signs = HELD[lapWords.system], row = h('div.stage-keys', { hidden: true }, signs.map(([sign, name, words]) => h('button', { 'aria-label': t(words), 'aria-pressed': false, onclick: (e) => { down.delete(name) || down.add(name); mark(); } }, sign)), MORE.map(([sign, name, words]) => h('button', { 'aria-label': t(words), onclick: () => combo(name) }, sign)));
      const mark = () => signs.forEach(([, name], i) => row.children[i].setAttribute('aria-pressed', down.has(name))); row.onpointerdown = (e) => e.preventDefault(); // the keyboard stays open
      area.onfocus = () => { clean(); row.hidden = false; size(); }; area.onblur = () => { row.hidden = true; down.clear(); mark(); size(); };

      // ---- the whole device for it
      const round = (name, label, act) => h('button.round', { 'aria-label': t(label), title: t(label), onclick: act }, icon(name));
      const whole = (on) => { stage.classList.toggle('whole', on); (on ? document.body : el).append(stage); grow.replaceChildren(icon(on ? 'cross' : 'expand')); const words = t(on ? 'Back to the page' : 'Fill this device'); grow.setAttribute('aria-label', words); grow.title = words; clearInterval(guard); if (on) guard = setInterval(() => { busy(); if (getComputedStyle(el).visibility === 'hidden') whole(false); }, 1000); if (more) { wide = 0; if (!on) { if (decoder && decoder.state !== 'closed') decoder.close(); decoder = null; send('look', { wide: 0 }); g.clearRect(0, 0, canvas.width, canvas.height); } idle(); } size(); begin(); fit(); };
      /** One more screen isn’t there before somebody wants to fill the device with it. */
      const idle = () => { const off = more && !filled() && !demo; stage.classList.toggle('idle', off); text(again, t(off ? 'Start' : 'Show it again')); if (off) say(t('One more screen for your Mac. It fills this device, and ends when you go back to the page.'), true); else if (more) say(t('Waiting for the picture…')); };
      const grow = round('expand', 'Fill this device', () => whole(!stage.classList.contains('whole'))); let guard;
      const size = () => { const high = stage.clientHeight - (row.hidden ? 0 : row.offsetHeight); if (stage.clientWidth) { room = [stage.clientWidth, Math.max(40, high)]; fit(); } };
      stage.append(area, h('div.stage-tools', { hidden: !o.tools }, o.control ? round('keyboard', 'Keyboard', () => { if (document.activeElement === area) return area.blur(); if (!stage.classList.contains('whole')) whole(true); area.focus(); }) : null, grow), row); const watch = new ResizeObserver(size); watch.observe(stage);
      const fill = () => { if (o.full && may && open && !stage.classList.contains('whole')) whole(true); }, came = new IntersectionObserver(([e]) => { open = e.isIntersecting; fill(); }); came.observe(el);
      const see = permit(el, tile, lapWords.on('Your Mac asks once whether LapControls may show its screen. Tap Allow, switch LapControls on in the settings that open there, and let the Mac reopen it.', 'Your computer asks once whether LapControls may show its screen. Tap Allow, then agree on the computer.'), ''), press = permit(el, tile, PRESS, ''); el.append(stage); press({ may: true });
      return {
        data(d) { if (demo) return; if (d.demo) return invent(); see(d); press({ may: !!d.press || !d.may || !o.control }); const new_ = d.may && !may; if (d.may && may === false && wide) ask(); may = d.may; if (!may) say(t('Your Mac’s screen appears here')); else if (new_) { if (more && !filled()) idle(); fill(); } },
        resize: size, stop() { if (more && filled()) send('look', { wide: 0 }); gone = true; clearInterval(guard); clearTimeout(settle); clearTimeout(held); watch.disconnect(); came.disconnect(); removeEventListener('lap-state', hear); if (decoder && decoder.state !== 'closed') decoder.close(); if (mode === 'drag') send('click', { what: 'up', at: pad ? null : at(from) }); stage.remove(); },
      };
    },
  });
}
