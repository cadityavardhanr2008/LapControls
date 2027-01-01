'use strict';
// What many tiles are made of: lists, figures, graphs, faders and grids of keys.
{
  const { h, t, text, icon, slide, svg } = lap;

  // ---- numbers in words
  const short = (v) => (Math.abs(v) >= 100 ? Math.round(v) : Math.abs(v) >= 10 ? +v.toFixed(1) : +v.toFixed(1)).toLocaleString(lapWords.locale);
  const steps = (v, by, units) => { let i = 0; while (Math.abs(v) >= by && i < units.length - 1) { v /= by; i++; } return [short(v), units[i]]; };
  /** say(1536, 'B') gives ['1.5', 'KB']. Units a person reads, from what the computer measures. */
  function say(v, unit) {
    if (v == null || Number.isNaN(v)) return ['–', ''];
    switch (unit) {
      case 'B': return steps(v, 1024, ['B', 'KB', 'MB', 'GB', 'TB']);
      case 'bytes': return steps(v, 1000, ['B', 'KB', 'MB', 'GB', 'TB']);
      case 'B/s': return steps(v, 1000, ['B/s', 'KB/s', 'MB/s', 'GB/s']);
      case 'bit/s': return steps(v, 1000, ['b/s', 'kb/s', 'Mb/s', 'Gb/s']);
      case 'Hz': return steps(v, 1000, ['Hz', 'kHz', 'MHz', 'GHz']);
      case '°C': return lap.look.fahrenheit ? [`${Math.round(v * 1.8 + 32)}`, '°F'] : [`${Math.round(v)}`, '°C'];
      case 's': return [ago(v), ''];
      case '%': case 'rpm': case 'ms': return [Math.round(v).toLocaleString(lapWords.locale), unit];
      default: return [typeof v === 'number' ? short(v) : `${v}`, unit ?? ''];
    }
  }
  const say1 = (v, unit) => { const [n, u] = say(v, unit); return u && !'%°'.includes(u[0]) ? `${n} ${u}` : n + u; };
  /** 3725 seconds are "1 h 2 min". */
  function ago(s) {
    s = Math.max(0, Math.round(s)); const [d, hr, m] = [Math.floor(s / 86400), Math.floor(s / 3600) % 24, Math.floor(s / 60) % 60];
    return d ? `${d} ${t('d')}${hr && d < 10 ? ` ${hr} ${t('h')}` : ''}` : hr ? `${hr} ${t('h')}${m ? ` ${m} ${t('min')}` : ''}` : m ? `${m} ${t('min')}` : `${s} ${t('s')}`;
  }
  const since = (when) => { const s = (Date.now() - new Date(when)) / 1000; return s < 60 ? t('now') : ago(s).split(' ').slice(0, 2).join(' '); };
  /** The hour of a moment, the way the person likes it. */
  const hour = (d, zone) => new Date(d).toLocaleTimeString(lapWords.locale, { hour: 'numeric', minute: '2-digit', timeZone: zone || undefined, ...lap.hours() });

  // ---- the icons of apps and the covers of games: asked for when they come into sight, a few at a time, and only once
  const known = new Map(), waiting = new WeakMap(), queue = []; let asking = 0;
  const sight = new IntersectionObserver((all) => { for (const { isIntersecting, target } of all) if (isIntersecting) { sight.unobserve(target); waiting.get(target)(); } }, { rootMargin: '120px' });
  const ask = () => { while (asking < 5 && queue.length) { asking++; queue.shift()().finally(() => { asking--; ask(); }); } };
  function picture(tile, id) {
    const img = h('img', { alt: '', draggable: 'false' }), plain = icon('window'); img.dataset.app = id; let gap = 1000;
    const load = () => {
      if (!known.has(id)) known.set(id, new Promise((done) => { queue.push(() => tile.send({ type: 'picture', value: id }, true).then(done, () => { known.delete(id); done(); })); ask(); }));
      known.get(id).then((src) => {
        if (src) { img.src = src; plain.replaceWith(img); return; }
        // the computer was busy, asleep or out of reach: a plain icon stands in, and as long as somebody looks at it, it asks again
        if (!img.src) img.replaceWith(plain);
        gap = Math.min(gap * 2, 60000); setTimeout(() => sight.observe(img.src ? img : plain), gap);
      });
    };
    waiting.set(img, load); waiting.set(plain, load); if (known.has(id)) load(); else sight.observe(img);
    return img;
  }
  /** These programs, or all of them, may have another icon now. One that is shown stays until the new one is here. */
  function renew(ids) {
    for (const id of ids === true ? [...known.keys()] : ids) known.delete(id);
    for (const img of document.querySelectorAll('img[data-app]')) if (img.src && (ids === true || ids.includes(img.dataset.app))) waiting.get(img)();
  }

  // ---- lists
  /** No line is cut in two at the lower edge: those that fit share the room, the others come when somebody scrolls. Gives the function to call when the lines have changed. */
  function whole(list) {
    const fit = () => {
      list.style.setProperty('--more', '0px'); list.classList.remove('bare'); const room = list.clientHeight - (list.matches('.rows') ? 12 : 5), all = [...list.children]; if (room <= 0 || list.scrollHeight <= list.clientHeight + 2) return;
      const ends = all.map((x) => x.offsetTop + x.offsetHeight - all[0].offsetTop), n = ends.filter((end) => end <= room).length;
      if (n) list.style.setProperty('--more', `${Math.floor((room - ends[n - 1]) / n)}px`); else list.classList.add('bare');
    };
    new ResizeObserver(fit).observe(list); return fit;
  }
  /** rows(el) gives a function that shows items: { title, label, note, value, icon, image, app, color, on, dim, bar, act, more: [[icon, label, act]] }. `app` needs the tile.
   *  A line that only says something new stays the same element, so its bar can move and a finger on it is not lost. */
  function rows(el, cls = '', tile) {
    const list = h(`ul.rows${cls}`), fit = whole(list); el.append(list); let before;
    return (items) => {
      const key = JSON.stringify(items); if (key === before) return items.forEach((it, n) => { list.children[n].it = it; }); before = key; // the same words may lead somewhere else now
      items.forEach((it, n) => {
        const has = (v) => v != null && v !== '', shape = JSON.stringify([it.app, it.image, it.icon, !!it.color, !!it.note, has(it.value), it.bar != null, it.mark, !!it.act, it.on != null, it.label, (it.more ?? []).map(([i, label]) => [i, label])]);
        let li = list.children[n];
        if (li?.shape !== shape) {
          const inside = [it.app ? picture(tile, it.app) : it.image ? h('img', { src: it.image, alt: '' }) : it.icon ? icon(it.icon) : it.color ? h('i.dot') : null,
            h('span.words', {}, h('b'), it.note ? h('small') : null), has(it.value) ? h('span.value') : null, it.bar != null ? h('i.part') : null, it.mark ? icon(it.mark) : null];
          const made = h('li', {}, it.act ? h('button.row', { 'aria-label': it.label || false, onclick: () => made.it.act() }, inside) : h('div.row', it.label ? { role: 'group', 'aria-label': it.label } : {}, inside), (it.more ?? []).map(([i, label], m) => h('button.round', { 'aria-label': t(label), onclick: () => made.it.more[m][2]() }, icon(i))));
          made.shape = shape; made.parts = ['.words b', '.words small', '.value', '.part'].map((s) => made.querySelector(s)); li ? li.replaceWith(made) : list.append(made); li = made;
        }
        const [title, note, value, bar] = li.parts; li.it = it;
        text(title, it.title); if (note) text(note, it.note); if (value) text(value, it.value); if (bar) bar.style.transform = `scaleX(${Math.min(1, Math.max(0, it.bar))})`;
        li.classList.toggle('on', !!it.on); li.classList.toggle('dim', !!it.dim); it.color ? li.style.setProperty('--dot', it.color) : li.style.removeProperty('--dot'); if (it.on != null) li.firstChild.setAttribute('aria-pressed', !!it.on);
      });
      while (list.children.length > items.length) list.lastChild.remove();
      fit();
    };
  }

  // ---- figures
  function circle(el, inside) {
    const track = svg('circle', { cx: 50, cy: 50, r: 43 }), arc = svg('circle', { cx: 50, cy: 50, r: 43, pathLength: 100, 'stroke-dasharray': '0 100', class: 'arc' });
    const s = svg('svg', { viewBox: '0 0 100 100', class: 'ring', 'aria-hidden': 'true' }, track, arc);
    el.append(h('div.round-box', {}, s, inside));
    return (part, color) => { arc.setAttribute('stroke-dasharray', `${Math.round(Math.max(0, Math.min(1, part || 0)) * 100)} 100`); arc.style.stroke = color ?? ''; };
  }
  /** Lines over time. draw([[1, 2, 3], [2, 3, 4]], top) shows two of them. */
  function graph(el) {
    const s = svg('svg', { class: 'graph', viewBox: '0 0 100 40', preserveAspectRatio: 'none', 'aria-hidden': 'true' }); el.append(s); let paths = [];
    return (lines, top) => {
      const most = top || Math.max(1e-9, ...lines.flat()) * 1.1, long = Math.max(2, ...lines.map((l) => l.length));
      if (paths.length !== lines.length) s.replaceChildren(...(paths = lines.map((_, i) => svg('path', { class: `line${i}` }))));
      lines.forEach((l, i) => {
        const at = (v, n) => `${(100 - (l.length - 1 - n) * 100 / (long - 1)).toFixed(1)} ${(40 - Math.max(0, Math.min(1, v / most)) * 38).toFixed(1)}`;
        if (l.length > 1) paths[i].setAttribute('d', `M${l.map(at).join('L')}${i ? '' : `L100 41L${at(0, 0).split(' ')[0]} 41z`}`);
      });
    };
  }
  /** One reading as a number, ring, bar or chart: draw({ value, unit, top, note, past }). */
  function figure(el, style) {
    const big = h('b'), unit = h('small'), note = h('p.note'), value = h('p.big', {}, big, unit); let turn, line, bar;
    if (style === 'ring') turn = circle(el, h('div', {}, value)); else el.append(value);
    if (style === 'chart') line = graph(el);
    if (style === 'bar') el.append(h('div.gauge', {}, bar = h('i')));
    el.append(note); el.classList.add('figure', style);
    return (d) => {
      const [n, u] = say(d.value, d.unit), part = d.part ?? (d.top ? d.value / d.top : 0);
      text(big, n); big.style.setProperty('--n', n.length); text(unit, u); text(note, d.note ?? ''); el.classList.toggle('high', !!d.high);
      turn?.(part); if (bar) bar.style.transform = `scaleX(${Math.round(Math.min(1, part) * 100) / 100})`; line?.([d.past ?? []], d.top);
    };
  }

  // ---- faders and keys
  /** Sliders by name: draw([{ id, title, value, icon, image, off, note }]). `set(id, value)` hears where one is let go, `flip(id, off)` a tap on its icon. */
  function faders(el, set, flip, upright, tile) {
    const box = h(`div.faders${upright ? '.upright' : ''}`), made = new Map(), fit = upright ? null : whole(box); el.append(box); let many;
    return (items) => {
      for (const [id, f] of made) if (!items.some((it) => it.id === id)) { f.el.remove(); made.delete(id); }
      items.forEach((it, n) => {
        let f = made.get(it.id);
        if (!f) {
          f = { input: h('input', { type: 'range', min: 0, max: it.top ?? 100, step: it.step ?? 1 }), name: h('b'), note: h('small'), face: h('button.round') };
          f.el = h('div.fader', {}, f.face, h('div.track', {}, h('p', {}, f.name, f.note), f.input));
          let last = 0;
          f.input.oninput = () => { f.input.style.setProperty('--at', `${f.input.value / f.input.max * 100}%`); if (Date.now() - last > 120) { last = Date.now(); set(it.id, +f.input.value); } }; // it follows the finger
          f.input.onchange = () => set(it.id, +f.input.value);
          f.face.onclick = () => flip?.(it.id, !f.off); f.face.disabled = !flip;
          made.set(it.id, f);
        }
        if (f.look !== (it.app ?? it.image ?? it.icon)) { f.look = it.app ?? it.image ?? it.icon; f.face.replaceChildren(it.app ? picture(tile, it.app) : it.image ? h('img', { src: it.image, alt: '' }) : icon(it.icon ?? 'volume')); }
        f.off = !!it.off; f.el.classList.toggle('off', f.off); f.face.setAttribute('aria-label', `${it.label ?? t(f.off ? 'Turn on' : 'Mute')} ${it.title}`); f.input.setAttribute('aria-label', it.title);
        text(f.name, it.title); text(f.note, it.note ?? (it.value == null ? '' : `${Math.round(it.value)}`)); f.input.disabled = it.value == null; slide(f.input, it.value ?? 0);
        if (it.level != null) f.el.style.setProperty('--level', it.level);
        if (box.children[n] !== f.el) box.insertBefore(f.el, box.children[n] ?? null);
      });
      if (many !== items.length) { many = items.length; fit?.(); }
    };
  }
  /** Buttons that fill the tile, as square as they can be: draw([{ title, label, icon, image, app, color, on, runs, note, act, hold, down, value, slide }]). `app` needs the tile.
   *  `second` is for two quick taps, and only a key that has it waits for the second one. `down(true)` and `down(false)` follow a finger, `slide(value)` makes the key a slider. A key stays the same element for as long as it is the same key, so a finger on it is not lost. */
  function keys(el, columns, tile, apps) {
    const box = h('div.keypad'); el.append(box); let before, n = 0, last = [1, 1];
    /** Icons of apps: all in sight if they can be, with the same space around them as between them. Somebody may also choose the distance; then what is left is the same on opposite sides. */
    const spread = () => {
      const [w, tall] = last, least = 10, own = apps.spread ? 0 : +apps.space, words = apps.names ? 5 + 1.15 * Math.min(18, Math.max(13, Math.min(el.clientWidth, el.clientHeight) * .044)) * lap.zoom(el) : 0, wide = (s) => Math.max(s, words * 3); let best;
      const left = (c, r, s) => apps.spread ? [(w - c * wide(s)) / (c + 1), (tall - r * (s + words)) / (r + 1)] : [(w - c * wide(s) - (c - 1) * own) / 2, (tall - r * (s + words) - (r - 1) * own) / 2];
      for (let c = 1; c <= n; c++) {
        const r = Math.ceil(n / c);
        for (let s = 44; s <= 128; s += 2) { const [x, y] = left(c, r, s); if (Math.min(x, y) < least) break; const bad = Math.abs(x - y) - s * .8 + (c * r - n) * 14; if (!best || bad < best.bad) best = { bad, c, s, x, y }; }
      }
      const all = !!best;
      if (!all) { const s = 56, c = Math.max(1, Math.floor((w - (own || least)) / (wide(s) + (own || least)))), x = left(c, 1, s)[0]; best = { c, s, x, y: apps.spread ? x : 16 }; } // too many to see at once: they scroll
      const { c, s, x, y } = best; el.style.setProperty('--icon', `${s}px`);
      Object.assign(box.style, { gridTemplateColumns: `repeat(${c}, ${wide(s)}px)`, gap: apps.spread ? `${y}px ${x}px` : `${own}px`, padding: `${y}px ${x}px`, justifyContent: 'center', alignContent: all ? 'center' : 'start' });
    };
    const fit = () => {
      if (apps) return spread(); const [w, tall] = last; let best = 1, most = 0;
      for (let c = 1; c <= Math.min(n, Math.max(1, Math.floor(w / 74))); c++) { const side = Math.min(w / c, tall / Math.ceil(n / c) * 1.25); if (side > most) { most = side; best = c; } }
      const c = Math.min(n || 1, columns && tall / Math.ceil(n / columns) >= 44 ? columns : best); box.style.gridTemplateColumns = `repeat(${c}, 1fr)`;
      // no word is cut in two: all names of these keys get as small as the longest word needs
      const word = Math.max(1, ...[...box.querySelectorAll('span')].flatMap((e) => e.textContent.split(/[\s-]+/)).map((s) => s.length)); box.style.setProperty('--fit', `${Math.max(10, ((w - 24 - 7 * (c - 1)) / c - 12) / word / .6).toFixed(1)}px`);
    };
    const face = (it) => [it.app ? picture(tile, it.app) : it.image ? h('img', { src: it.image, alt: '' }) : it.icon ? icon(it.icon) : null, it.title ? h('span', {}, it.title) : null, h('small')];
    function make(it) { // `b.it` is what the key is at the moment
      if (it.slide) {
        const input = h('input', { type: 'range', min: 0, max: 100, 'aria-label': it.label || it.title }); let last = 0;
        const set = () => { last = Date.now(); b.it.slide(+input.value); };
        input.oninput = () => { b.style.setProperty('--at', `${input.value}%`); text(b.querySelector('small'), input.value); if (Date.now() - last > 120) set(); }; input.onchange = set;
        const b = h('div.key.slides', {}, face(it), input); return b;
      }
      const label = { disabled: !!it.disabled, 'aria-label': it.label || false }; let held, long, first = 0;
      if (it.down) { // down with the finger, up with it, whatever ends it
        let on = false; const go = (down) => { if (down !== on) { on = down; b.classList.toggle('held', down); b.it.down(down); } }, off = () => go(false), key = (down) => (e) => { if (['Enter', ' '].includes(e.key) && !e.repeat) { e.preventDefault(); go(down); } };
        const b = h('button.key.holds', { ...label, onpointerdown: (e) => { b.setPointerCapture(e.pointerId); go(true); }, onpointerup: off, onpointercancel: off, onlostpointercapture: off, onblur: off, onkeydown: key(true), onkeyup: key(false), oncontextmenu: (e) => e.preventDefault() }, face(it)); return b;
      }
      const stop = () => clearTimeout(held);
      const b = h('button.key', { ...label, onclick: () => { if (long) { long = false; return; } if (!b.it.second) return b.it.act?.(); if (first) { clearTimeout(first); first = 0; b.it.second(); } else first = setTimeout(() => { first = 0; b.it.act?.(); }, 280); },
        ...(it.hold ? { onpointerdown: () => { long = false; held = setTimeout(() => { long = true; b.it.hold(); }, 600); }, onpointerup: stop, onpointerleave: stop, onpointercancel: stop, oncontextmenu: (e) => e.preventDefault() } : {}) }, face(it)); return b;
    }
    return {
      resize(w, tall) { last = [box.clientWidth || w, box.clientHeight || tall]; fit(); },
      draw(items) {
        const key = JSON.stringify(items); if (key === before) { items.forEach((it, i) => { box.children[i].it = it; }); return; } before = key;
        const was = [...box.children], all = items.map(({ on, runs, note, value, ...it }, i) => { // a key that only moved keeps its element, so its picture doesn't blink
          const shape = JSON.stringify([it, !!it.hold, !!it.second, !!it.down, !!it.slide]), at = was.findIndex((b) => b.shape === shape), b = at < 0 ? make(items[i]) : was.splice(at, 1)[0]; b.shape = shape; b.it = items[i]; return b;
        });
        if (all.length !== box.children.length || all.some((b, i) => b !== box.children[i])) { box.replaceChildren(...all); n = all.length; fit(); }
        items.forEach((it, i) => {
          const b = box.children[i], input = b.querySelector('input'); if (it.color) b.style.setProperty('--key', it.color); b.classList.toggle('on', !!it.on); b.classList.toggle('runs', !!it.runs);
          if (input) { if (!input.matches(':active')) { input.value = it.value; b.style.setProperty('--at', `${it.value}%`); text(b.querySelector('small'), Math.round(it.value)); } return; }
          it.on == null ? b.removeAttribute('aria-pressed') : b.setAttribute('aria-pressed', !!it.on); text(b.querySelector('small'), it.note ?? '');
        });
      },
    };
  }
  /** Something risky happens on the second tap. */
  const twice = (act) => { let first = 0; return () => { if (Date.now() - first < 3000) { first = 0; act(); } else { first = Date.now(); lap.toast(t('Tap again to confirm')); } }; };

  /** The size at which the words of `el` just fit into a width and a height, whatever font they are in. */
  function fit(el, width, height, most = 999, least = 11) {
    let low = least, high = Math.max(least, most);
    while (high - low > .5) { const size = (low + high) / 2; el.style.fontSize = `${size}px`; el.scrollWidth > width + 1 || el.offsetHeight > height ? high = size : low = size; }
    el.style.fontSize = `${low}px`; return low;
  }
  const zoom = (el) => +getComputedStyle(el).getPropertyValue('--size') * (+getComputedStyle(el).getPropertyValue('--own') || 1) || 1;
  /** How the icons of apps stand, for every tile that has some. */
  const ICONS = { spread: [true, 'switch', 'Space the icons by themselves', { part: 'The icons' }], space: [16, [0, 80, 2], 'Distance between the icons', { when: (o) => !o.spread }] };
  /** A tile that is a list: `list(data, o, tile)` gives its lines, and `empty` says why there are none. */
  const listing = (id, { list, empty, ...about }) => lap.kind(id, { look: 'flow', weight: 2.4, ...about, make(el, o, tile) {
    const count = h('span'), draw = (el.append(tile.head(count)), rows(el, '', tile)); let last;
    const show = () => { const all = list(last, o, tile); text(count, all.count ?? (all.length ? `${all.length}` : '')); tile.none(all.length ? '' : t(empty)); draw(all); };
    return { data(d) { last = d; show(); } };
  } });
  Object.assign(lap, { listing, ICONS, fit, zoom, picture, renew, say, say1, ago, since, hour, rows, circle, graph, figure, faders, keys, twice, short });
}
