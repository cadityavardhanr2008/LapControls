'use strict';
// The panel: pages of tiles. What a tile shows is in tiles/*.js. What drives it all is a Mac (link.js) or the demo (demo.js).
(() => {
  const { spread, close, tune, put, behind, lens, give, scene, cover, colorsOf, PLAIN } = window.lapGlass;
  const $ = (id) => document.getElementById(id), board = $('tiles'), root = document.documentElement;
  const web = 'mac' in root.dataset, device = web || location.protocol === 'file:'; // a browser that got the panel from the Mac; a real device rather than the website
  const kinds = {}, state = {}, config = { glass: .6, pages: [] }, look = {};
  let arrived = 0, source, pages = [], at = 0, sub = null; // sub: a page that only a key opens, and after which one it stands: [its index, that index]

  // ---- small tools for the tiles
  const { t } = window.lapWords;
  const text = (el, v) => { v = String(v ?? ''); if (el.textContent !== v) el.textContent = v; };
  const clock = (s) => {
    s = Math.max(0, Math.floor(s)); const two = (n) => String(n).padStart(2, '0'), min = Math.floor(s / 60);
    return min < 600 ? `${min}:${two(s % 60)}` : `${Math.floor(min / 60)}:${two(min % 60)}:${two(s % 60)}`;
  };
  /** h('button.big', { onclick }, 'words', another) makes an element. Words are only ever text, never page code. */
  const make = (el, props, inside) => {
    for (const [k, v] of Object.entries(props ?? {})) k.startsWith('on') ? el[k] = v : v !== false && el.setAttribute(k, v === true && !k.startsWith('aria') ? '' : v);
    el.append(...inside.flat().filter((x) => x != null)); return el;
  };
  function h(what, props, ...inside) {
    const [tag, ...classes] = what.split('.'), el = document.createElement(tag || 'div');
    if (classes.length) el.className = classes.join(' ');
    return make(el, props, inside);
  }
  const svg = (tag, props, ...inside) => make(document.createElementNS('http://www.w3.org/2000/svg', tag), props, inside);
  function icon(name) {
    const { fill, line } = window.lapIcons;
    return svg('svg', { viewBox: '0 0 24 24', 'aria-hidden': 'true', class: fill[name] ? 'icon' : 'icon line' }, svg('path', { d: fill[name] ?? line[name] ?? line.dot }));
  }
  /** A slider that keeps still while a finger is on it. */
  function slide(el, value, max) {
    if (el.matches(':active')) return;
    if (max && +el.max !== max) el.max = max; // writing the same again would draw the screen again
    const at = `${(value / el.max) * 100}%`; if (+el.value === +value && el.style.getPropertyValue('--at') === at) return;
    el.value = value; el.style.setProperty('--at', at);
  }

  // ---- tiles
  const OPENS = ['mac', { mac: 'On the Mac', here: 'On this device', ask: 'Ask me each time' }, 'A tap opens it', { part: 'When you tap a line' }];
  /** Opens an address where the settings say. Only addresses of the web: they come from the internet. */
  function follow(url, where, mac) {
    if (!/^https?:\/\//.test(url ?? '')) return; const here = () => (location.protocol === 'file:' ? app('browse', url) : window.open(url, '_blank', 'noopener')); if (where !== 'ask') return where === 'here' ? here() : mac();
    const box = h('dialog.where', { onclick: (e) => { if (e.target === box) box.close(); }, onclose: () => box.remove() }, h('p', {}, new URL(url).host), [['laptop', 'On the Mac', mac], ['tablet', 'On this device', here]].map(([i, words, go]) => h('button.row', { onclick: () => { box.close(); go(); } }, icon(i), t(words)))); document.body.append(box); box.showModal();
  }
  /** What a tile is called: the name it was given, or what it shows. */
  const nameOf = (tile) => { const kind = kinds[tile.kind]; return t(tile.name) || (kind?.title?.({ ...defaults(tile.kind), ...tile.options }) ?? t(kind?.name ?? tile.kind)); };
  const defaults = (kind) => Object.fromEntries(Object.entries(kinds[kind].options ?? {}).map(([k, [v]]) => [k, v]));
  /** One tile with a mistake in it must not take the others down. */
  function safely(it, what, ...values) {
    try { return it.part[what]?.(...values); } catch (e) { console.error(it.tile.kind, what, e); it.none(t('This tile has a problem')); }
  }
  /** A tile gets what the Mac says about it, or the reason why there is nothing. */
  function hand(it, value) { it.none(value?.problem ? t(value.problem) : ''); if (!value?.problem) safely(it, 'data', value); }

  function build(tile, parent) {
    const kind = kinds[tile.kind], own = tile.look ?? {}, name = nameOf(tile);
    const el = h(`section.tile.${kind.look ?? tile.kind}${own.bare ? '.bare' : ''}${own.quiet ? '.quiet' : ''}${parent ? '.inner' : ''}`, { 'data-tile': tile.kind, 'aria-label': name });
    letter(el, tile); if (own.ink) el.style.color = own.ink;
    if (own.song) { el.style.setProperty('--glow', 'var(--song)'); el.style.setProperty('--glow2', 'var(--song2)'); } if (own.tint) el.style.setProperty('--card', own.tint); if (own.text) el.style.setProperty('--own', own.text / 100);
    const it = { tile, el, parent, key: JSON.stringify(tile), weight: tile.size ?? kind.weight, empty: false, part: {} }, o = { ...defaults(tile.kind), ...tile.options };
    const say = h('p.say'), hide = (on) => { on = !!on; if (on !== it.empty) { it.empty = on; parent ? safely(parent, 'turn') : layout(); } };
    /** Nothing to show: says so, or gets out of the way if that is what the person wants. */
    it.none = (why) => { hide(!!why && !!o.hide); text(say, why); el.classList.toggle('none', !!why); if (why && !say.parentNode) el.append(say); };
    it.inner = (tile.tiles ?? []).filter((x) => kinds[x.kind] && x.kind !== 'stack').map((x) => build(x, it));
    const send = (action, quiet) => source.send({ tile: tile.id, ...action }).catch((e) => { if (!quiet) failed(e); throw e; });
    try {
      it.part = kind.make(el, o, {
        id: tile.id, name, title: own.quiet ? '' : name, inner: it.inner, none: it.none, hide, send,
        head: (...extra) => h('h2', {}, h('span', {}, name), ...extra),
        /** What this tile remembers: the Mac stores it, and every device shows the same. */
        keep(value) { (state.kept ??= {})[tile.id] = value; safely(it, 'kept', value); source.send({ tile: tile.id, type: 'keep', value }).catch(failed); },
        get kept() { return state.kept?.[tile.id]; },
        /** Asks through the Mac, from places this tile may ask. `call` does one of the things its options allow. */
        fetch: (url) => send({ type: 'fetch', value: url }, true), open: (url) => follow(url, tile.options?.opens ?? kind.options?.opens?.[0], () => send({ type: 'link', value: url }).catch(() => {})), call: (what, value) => send({ type: 'call', name: what, value }),
        /** Something happened that is worth turning a stack for. */
        news: () => parent && safely(parent, 'turn', it),
      }) ?? {};
    } catch (e) { console.error(tile.kind, e); it.none(t('This tile has a problem')); }
    return it;
  }
  const withInner = (items) => items.flatMap((it) => [it, ...it.inner]), all = () => withInner(pages.flatMap((p) => p.items));
  const tell = (what, ...values) => { for (const it of all()) safely(it, what, ...values); };
  function catchUp(it) {
    if (state.media) safely(it, 'media', state.media); if (state.colors) safely(it, 'art', state.colors, state.art);
    if (state.status !== undefined) safely(it, 'status', state.status); safely(it, 'kept', state.kept?.[it.tile.id]); if (state.device) safely(it, 'device', state.device);
    if (state.data?.[it.tile.id] !== undefined) hand(it, state.data[it.tile.id]);
  }

  function rebuild() {
    settle();
    const old = new Map(pages.flatMap((p) => p.items).map((it) => [it.tile.id, it])), was = pages;
    const shown = config.pages.map((page, index) => ({ ...page, index })).filter((page) => !page.hidden && !page.sub);
    if (shown.length && state.device?.own && look.controls !== false) shown.push({ name: t('Controls'), icon: 'phone', tiles: [{ id: ':controls', kind: 'controls' }], index: config.pages.length }); // the last page is the device’s own
    if (sub && config.pages[sub[0]]?.sub) shown.splice(shown.findIndex((p) => p.index === sub[1]) + 1, 0, { ...config.pages[sub[0]], index: sub[0] }); else sub = null;
    pages = shown.map((page, n) => {
      const el = was[n]?.el ?? h('div.page');
      const items = page.tiles.filter((tile) => kinds[tile.kind]).map((tile) => {
        const same = old.get(tile.id);
        if (same?.key === JSON.stringify(tile)) { old.delete(tile.id); return same; } // keeps what it was doing
        const it = build(tile); withInner([it]).forEach(catchUp); return it;
      });
      const now = items.map((it) => it.el);
      if (now.length !== el.children.length || now.some((e, i) => e !== el.children[i])) el.replaceChildren(...now);
      page.tint ? el.style.setProperty('--card', page.tint) : el.style.removeProperty('--card');
      el.style.transform = ''; return { el, items, page };
    });
    for (const it of old.values()) withInner([it]).forEach((x) => safely(x, 'stop'));
    const els = pages.map((p) => p.el);
    if (els.length !== board.children.length || els.some((e, i) => e !== board.children[i])) board.replaceChildren(...els);
    at = Math.min(at, Math.max(0, pages.length - 1)); if (!pages[heading]) heading = at; bar();
    $('empty').hidden = !config.pages.length || pages.some((p) => p.items.length);
  }
  /** Another language: every tile is made anew. */
  const pageName = (n) => t(pages[n].page.name) || `${t('Page')} ${n + 1}`;

  // ---- the page buttons: dots, or every page with its sign and name. When those don't fit they get shorter
  function bar() {
    const kind = look.bar ?? 'dots', on = pages.length > 1 && kind !== 'none', nav = $('dots'), all = kind !== 'dots';
    document.body.classList.toggle('paged', on); document.body.classList.toggle('named', on && all); nav.className = ''; nav.replaceChildren(); if (!on) return mark();
    const strip = h(all ? 'div.strip' : 'div'), sign = ({ page }, n) => (page.icon ? icon(page.icon) : h('i.letter', { 'aria-hidden': 'true' }, [...pageName(n)][0]));
    strip.append(...pages.map((p, n) => h('button', { 'aria-label': pageName(n), onclick: () => go(n) }, all ? [sign(p, n), h('span', {}, pageName(n))] : []))); nav.append(strip);
    if (all) { if (kind === 'icons' || strip.offsetWidth > nav.clientWidth) strip.classList.add('short'); if (strip.offsetWidth > nav.clientWidth) strip.classList.add('tight'); }
    mark();
  }
  function mark() { pages.forEach((p, n) => p.el.classList.toggle('in-front', n === at)); // the pages beside this one are ready, but nothing moves on them
    [...$('dots').querySelectorAll('button')].forEach((d, n) => d.setAttribute('aria-current', n === at)); }

  /** The screen, as the Mac’s preview draws it. An app that only has a part of it goes by that part; a bar that comes and goes is no part. */
  const shape = () => { const { width: W, height: H } = screen; /* while the device turns, the one is new and the other still old */ return location.protocol === 'file:' && innerWidth > W * .85 && innerHeight > H * .85 ? [W, H] : [document.documentElement.clientWidth, document.documentElement.clientHeight]; }; // not innerWidth: a phone's browser counts what sticks out of the page
  function place(p) {
    const { el, items, page } = p;
    const gap = +(look.gap ?? 5), w = el.clientWidth, tall = el.clientHeight, some = items.some((it) => !it.empty), shown = items.filter((it) => !some || !it.empty), wide = w >= tall, [across, down] = wide ? [24, 16] : [16, 24], by = wide ? 'land' : 'port';
    if (!w) return; p.placed = true;
    for (const it of items) it.el.hidden = !shown.includes(it); // a page with nothing to show says so, rather than being bare
    const spots = page.byHand && items.every((it) => it.tile[by]) ? items.map((it) => { const [x, y, a, b] = it.tile[by]; return [it, x * w / across, y * tall / down, a * w / across, b * tall / down]; })
      : spread(items.map((it) => [it, it.weight]), shape(), w, tall);
    for (const [it, x, y, a, b] of close(spots, (it) => !shown.includes(it))) {
      const W = Math.round(a - gap * 2), H = Math.round(b - gap * 2);
      put(it.el, x + gap, y + gap, W, H); it.box = [x + gap, y + gap, W, H]; safely(it, 'resize', W, H);
    }
    glaze(p);
  }
  /** Works out what will be behind this page, so that it is there when somebody turns to it. */
  function glaze(p) { const n = pages.indexOf(p) * span(); p.off = down() ? [p.el.offsetLeft, p.el.offsetTop - n] : [p.el.offsetLeft - n, p.el.offsetTop]; if (!look.contrast) behind(sceneOf(p.page)).then(() => {}, () => {}); if (p === pages[at]) reveal(sceneOf(p.page)); live(); }
  // Pages are moved here and not by the browser's own scrolling: that runs by itself, and the glass drawn from it was always a moment late.
  // Now the page and its glass move in the same frame. At rest there are no frames at all
  let frame, views = [], fading = 0, x = 0, spring = null, glass, retry = 0;
  /** Pages lie next to each other, or one below the other: then `x` is how far down they are. */
  const down = () => look.way === 'down', span = () => (down() ? board.clientHeight : board.clientWidth);
  const live = () => { frame ??= requestAnimationFrame(draw); };
  // The pages are a ring, unless that is switched off: beside the last one lies the first. So `x` may run past the ends, and each page moves to the side it is needed on
  const round = () => look.loop !== false && pages.length > 1, real = (n) => (round() ? ((n % pages.length) + pages.length) % pages.length : Math.max(0, Math.min(pages.length - 1, n)));
  /** How many times round page n lies nearest. When both ways are as long it stays. */
  const rounds = (n) => { const d = (x / (span() || 1) - n) / pages.length; return !round() || Math.abs(d) <= .5 ? 0 : Math.round(d); }, seat = (n) => n + rounds(n) * pages.length;
  /** Counts from the first page again. Nothing moves on the screen. */
  function settle() { const by = (Math.round(x / (span() || 1)) - real(Math.round(x / (span() || 1)))) * span(); if (!by || !round()) return; x -= by; if (spring) { spring.from -= by; spring.to -= by; } }
  function draw(now) {
    frame = null; const wide = span(); if (!wide) return; let more = false;
    if (spring) { // it comes to rest like a weight on a spring that doesn't swing past
      spring.at ??= now - 8; const t = now - spring.at, a = spring.from - spring.to; x = spring.to + (a + (spring.speed + .013 * a) * t) * Math.exp(-.013 * t);
      if (Math.abs(x - spring.to) < .3) { x = spring.to; spring = null; settle(); } else more = true;
    }
    board.style.transform = down() ? `translate3d(0, ${-x}px, 0)` : `translate3d(${-x}px, 0, 0)`; passed(wide);
    const fade = fading ? Math.min(1, (now - fading) / 900) : 1; if (fade < 1) more = true; else if (views.length > 1) views = views.slice(-1);
    const tiles = [];
    if (!look.contrast) pages.forEach((p, n) => {
      const far = seat(n) * wide - x; if (!p.off || Math.abs(far) >= wide) return; const [left, top] = down() ? [p.off[0], p.off[1] + far] : [p.off[0] + far, p.off[1]];
      for (const it of p.items) {
        const [a, b, w, h] = it.box ?? []; if (it.el.hidden || it.tile.look?.bare || !(w > 0 && h > 0)) continue; let zoom = [w / 2, h / 2, 1];
        if (it.pressed) { const { x, y, at, up } = it.pressed, t = (now - (up ?? at)) / 400; zoom = [x, y, up ? 1 + (give(1) - 1) * Math.max(0, 1 - t) ** 3 : give(Math.max(0, t))]; if (t < 1) more = true; else if (up) it.pressed = null; }
        tiles.push([left + a, top + b, w, h, +(look.round ?? 28), zoom]);
      }
    });
    if (!glass && now > retry) { retry = now + 2000; glass = lens(() => { glass = null; live(); }); if (glass) board.before(glass.c); }
    glass?.draw(innerWidth, innerHeight, views.map((v, n) => [v, n === views.length - 1 ? fade : 1]), tiles, strength());
    if (more) live();
  }
  const strength = () => config.glass;
  /** Something else lies behind the glass now. It fades in as slowly as the picture itself does. */
  function reveal(from, slow) { const mine = reveal.last = {}; behind(from).then((v) => { if (reveal.last !== mine) return; if (views.at(-1) !== v) { views = slow && views.length ? [views.at(-1), v] : [v]; fading = views.length > 1 ? performance.now() : 0; } live(); }, (e) => console.error('glass', e)); }
  /** The page on the screen first, the others when there is a moment. */
  function layout() {
    document.body.style.setProperty('--gap-half', `${+(look.gap ?? 5)}px`);
    const done = pages[at]; pages.forEach((p) => { p.placed = false; }); if (done) place(done);
    clearTimeout(layout.rest); layout.rest = setTimeout(() => { for (const p of pages) if (!p.placed) place(p); }, 80); // also when another page was turned to in the meantime
  }

  // ---- pages: a swipe follows the finger, and the glass bends what it passes
  const calm = () => look.still || matchMedia('(prefers-reduced-motion: reduce)').matches;
  function go(n, quick, to = quick ? n : seat(n)) { toward(real(n)); land(round() ? to : real(n), 0, quick || calm()); }
  /** Lets the page run out, from the speed the finger gave it, in pixels a millisecond. */
  function land(n, speed, now) { const to = n * span(), a = x - to; if (now) { x = to; spring = null; settle(); } else spring = { from: x, to, speed: a > 0 ? Math.max(speed, -.013 * a) : Math.min(speed, -.013 * a) }; live(); }
  /** Where the turning leads. Its tiles are filled before they come into sight, not when they have arrived. */
  let heading = 0; const toward = (n) => { if (n === heading || !pages[n]) return; heading = n; if (!pages[n].placed) place(pages[n]); tick(n); report(n); };
  /** The page has moved. */
  function passed(wide) {
    const far = x / wide - seat(at); if (Math.abs(far) < 1) toward(real(at + (Math.abs(far) < .02 ? 0 : Math.sign(far))));
    pages.forEach((p, n) => { const by = rounds(n) * pages.length * wide, to = by ? `translate${down() ? 'Y' : 'X'}(${by}px)` : '', gone = Math.abs(seat(n) * wide - x) > wide * 1.02; if (p.to !== to) { p.to = to; p.el.style.transform = to; } if (p.gone !== gone) { p.gone = gone; p.el.style.visibility = gone ? 'hidden' : ''; } }); // the pages beside this one stay ready
    const n = real(Math.round(x / wide)); if (n === at || !pages[n]) return;
    before = pages[at]?.page.index; at = n; mark(); backdrop(); if (!pages[n].placed) place(pages[n]); tick(); if (heading !== n) { heading = n; report(); }
    if (sub && pages[n].page.index !== sub[0]) { clearTimeout(shut.soon); shut.soon = setTimeout(shut, 500); }
  }
  let before = 0; // the page that was open before this one
  /** One page on or back. After the last one it starts over, unless that is switched off. */
  const turn = (by) => { const n = Math.round((spring?.to ?? x) / (span() || 1)) + by; if (round() || pages[n]) go(real(n), false, n); };
  /** A page that a key opened goes away again once it was left. */
  function shut() { const here = pages[at]?.page.index; if (!sub || here === sub[0]) return; sub = null; rebuild(); at = Math.max(0, pages.findIndex((p) => p.page.index === here)); go(at, true); mark(); layout(); }
  /** The Mac only works out what the page on the screen shows. */
  const report = (n = at) => source?.send({ type: 'page', value: pages[n]?.page.index ?? 0 }).catch(() => {});
  /** By its name or number, for buttons and rules. */
  const goTo = (page) => {
    if (page === ':next' || page === ':previous') return turn(page === ':next' ? 1 : -1);
    if (page === ':back') page = before;
    const find = () => pages.findIndex((p) => p.page.name === page || p.page.index === page), index = config.pages.findIndex((p, i) => p.sub && !p.hidden && (p.name === page || i === page));
    if (find() < 0 && index >= 0) { sub = [index, pages[at]?.page.index]; rebuild(); layout(); }
    const n = find(); if (n >= 0) go(n);
  };
  function overview(on) {
    $('overview').hidden = !on; if (!on) return;
    const sets = config.sets ?? [], pick = ([id, name]) => h('button', { 'aria-pressed': id === config.set, onclick: () => { overview(false); if (id !== config.set) act({ type: 'set', value: id || ':first' }); } }, name);
    $('overview').replaceChildren(...(sets.length > 1 ? [h('div.sets', { role: 'group', 'aria-label': t('Sets') }, sets.map(pick))] : []), ...pages.map(({ page, items }, n) => h('button', { 'aria-current': n === at, onclick: () => { overview(false); go(n); } }, icon(page.icon || 'grid'), h('b', {}, pageName(n)), h('small', {}, items.map((it) => nameOf(it.tile)).slice(0, 4).join(', ')))));
  }
  $('overview').onclick = (e) => { if (e.target === e.currentTarget) overview(false); };
  { // holding the dots shows all pages, and a swipe turns them
    let held; const dots = $('dots');
    dots.addEventListener('pointerdown', () => { held = setTimeout(overview, 450, true); }); for (const e of ['pointerup', 'pointerleave', 'pointercancel']) dots.addEventListener(e, () => clearTimeout(held));
    // the style sheet leaves sideways fingers to this. What needs them itself has touch-action none, or can be scrolled sideways
    const mine = (el) => { for (; el && el !== board; el = el.parentElement) { const { touchAction: a, overflowX, overflowY } = getComputedStyle(el); if (a === 'none' || (down() && a === 'pan-x')) return false; if (el.matches('input, textarea, select, iframe') && !/pan-x$/.test(a)) return el.matches('select'); if (down() ? /auto|scroll/.test(overflowY) && el.scrollHeight > el.clientHeight + 1 : /auto|scroll/.test(overflowX) && el.scrollWidth > el.clientWidth + 1) return false; } return true; };
    const fixed = () => look.swipe === false && look.bar !== 'none'; let finger = null;
    board.addEventListener('touchstart', (e) => { const [t] = e.touches; finger = e.touches.length === 1 && !fixed() && mine(e.target) ? { x: t.clientX, y: t.clientY, start: null, past: [[e.timeStamp, down() ? t.clientY : t.clientX]] } : null; }, { passive: true });
    board.addEventListener('touchmove', (e) => {
      if (!finger) return; const [t] = e.touches, dx = t.clientX - finger.x, dy = t.clientY - finger.y, wide = span(), axis = down() ? 'clientY' : 'clientX', [along, aside] = down() ? [dy, dx] : [dx, dy];
      if (finger.start === null) { if (Math.hypot(dx, dy) < 8) return; if (Math.abs(aside) > Math.abs(along)) { finger = null; return; } finger.page = Math.round((spring?.to ?? x) / wide); finger.start = x; finger.from = t[axis]; spring = null; e.target.dispatchEvent(new PointerEvent('pointercancel', { bubbles: true })); } // a key under the finger is not being held
      if (e.cancelable) e.preventDefault(); const to = finger.start + finger.from - t[axis], end = (pages.length - 1) * wide; x = round() ? to : to < 0 ? to * .3 : to > end ? end + (to - end) * .3 : to; // past the ends it gives way, but less
      finger.past.push([e.timeStamp, t[axis]]); if (finger.past.length > 12) finger.past.shift(); live();
    }, { passive: false });
    const lift = (e) => {
      const f = finger; finger = null; if (!f || f.start === null) return; const wide = span(), now = e.timeStamp, last = f.past.at(-1), first = f.past.find(([at]) => now - at < 90) ?? last, speed = last[0] > first[0] ? -(last[1] - first[1]) / (last[0] - first[0]) : 0;
      const n = Math.abs(speed) > .25 ? f.page + Math.sign(speed) : Math.round(x / wide); toward(real(n)); land(round() ? n : real(n), speed, calm());
    };
    for (const e of ['touchend', 'touchcancel']) board.addEventListener(e, lift, { passive: true });
    let rolled = 0, quiet; board.addEventListener('wheel', (e) => { const [by, not] = down() ? [e.deltaY, e.deltaX] : [e.deltaX, e.deltaY]; if (Math.abs(by) <= Math.abs(not) || fixed() || !mine(e.target)) return; clearTimeout(quiet); quiet = setTimeout(() => { rolled = 0; }, 140); if (rolled === null) return; rolled += by; if (Math.abs(rolled) > 50) { turn(Math.sign(rolled)); rolled = null; } }, { passive: true }); // a trackpad: one page for one push
  }
  { // a finger on the glass: it gives way there, and its rim catches the light
    let free = () => {};
    board.addEventListener('pointerdown', (e) => {
      free(); const el = e.target.closest('.tile:not(.inner)'); if (!el || calm() || e.target.closest('.pad-area, .holds')) return;
      const r = el.getBoundingClientRect(); el.style.setProperty('--lx', `${e.clientX - r.left}px`); el.style.setProperty('--ly', `${e.clientY - r.top}px`); el.classList.add('lit');
      const it = pages[at]?.items.find((it) => it.el === el); if (it) { it.pressed = { x: e.clientX - r.left, y: e.clientY - r.top, at: performance.now() }; live(); } free = () => { el.classList.remove('lit'); if (it?.pressed) { it.pressed.up = performance.now(); live(); } free = () => {}; };
    }, { passive: true });
    for (const e of ['pointerup', 'pointercancel']) addEventListener(e, () => free());
  }

  // ---- the song that is playing
  const position = () => { const m = state.media, p = m.position + (m.playing ? (performance.now() - arrived) / 1000 * (m.rate ?? 1) : 0); return m.length ? Math.min(m.length, p) : p; };
  function drawMedia() {
    const m = state.media;
    if (m.colors && m.colors !== state.colors) paint(m.colors);
    document.body.classList.toggle('playing', m.playing);
    tell('media', m); tick(); if (JSON.stringify([look, config.pages]).includes('"shuffle')) letters();
  }
  function paint(colors, art) { state.colors = colors; backdrop(); tell('art', colors, art); }
  let artOff;
  function drawArt(art) {
    clearTimeout(artOff); state.art = art;
    if (!art) { artOff = setTimeout(paint, 900, PLAIN); return; } // the next song's cover often arrives a moment later
    colorsOf(art).then((colors) => { if (state.art === art) paint(colors, art); }, () => { if (state.art === art) paint(PLAIN); });
  }

  // ---- the look that was chosen
  const own = (from) => ['deep', 'mid', 'warm', 'light'].map((k, i) => from[k] || PLAIN[i]);
  let drawn;
  /** What is behind a page, which can have its own. */
  function sceneOf(page) {
    const from = page?.scene ? page : look, what = from.scene ?? 'graphite', black = what === 'black', picture = what === 'picture' && (state.kept?.[`:picture-${from.picture}`] ?? state.kept?.[':picture']) || what === 'mac' && state.kept?.[':wallpaper'];
    const colors = what === 'own' ? own(from) : what === 'song' ? state.colors ?? PLAIN : PLAIN, bands = colors === PLAIN ? [...PLAIN.slice(0, 3), '#2b3b4c'] : colors; // the accent is for what matters, not for a shape behind it
    return { what, black, picture, colors, key: black ? 'black' : picture || bands.join(), bands };
  }
  /** The colours of a background picture. Until they are known, the plain ones. */
  const seenIn = new Map(); function shades(picture) {
    if (!seenIn.has(picture)) { if (seenIn.size > 8) seenIn.clear(); seenIn.set(picture, PLAIN); colorsOf(picture).then((c) => { seenIn.set(picture, c); backdrop(); if (state.colors) tell('art', state.colors, state.art); }, () => {}); }
    return seenIn.get(picture);
  }
  function backdrop() {
    const { what, black, picture, colors, key, bands } = sceneOf(pages[at]?.page);
    const accent = look.accent ?? 'auto', fits = accent === 'song' || (accent === 'auto' && what === 'song') ? state.colors ?? PLAIN : accent === 'auto' && what === 'own' ? colors : accent === 'auto' && picture ? shades(picture) : PLAIN;
    root.style.setProperty('--glow', accent === 'own' ? look.accent1 || PLAIN[3] : fits[3]); root.style.setProperty('--glow2', look.accent2 || (accent === 'song' ? fits[2] : '#d8dde3')); const cover = state.colors ?? PLAIN; root.style.setProperty('--song', cover[3]); root.style.setProperty('--song2', cover[2]);
    if (key === drawn) return; drawn = key;
    $('scene').style.background = picture ? `center/cover url("${picture}")` : ''; $('scene').classList.toggle('off', !!picture || black);
    scene(bands); for (const p of pages) if (p.placed) glaze(p); reveal(sceneOf(pages[at]?.page), !picture && !black);
  }
  // ---- fonts: ones that every device has, and files that were uploaded. Those come with what is kept, like pictures do
  // `LATIN` and `INDIC` are in fonts.css; a letter that one of them lacks comes from the device
  const KINDS = {
    'Phonk': ['Pirata One', 'Grenze Gotisch', 'Rubik Glitch', 'Blaka', 'Rubik Distressed', 'Climate Crisis'],
    'Rock and metal': ['Metal Mania', 'New Rocker', 'Road Rage', 'Rubik Dirt', 'Black Ops One', 'Faster One', 'Frijole', 'Anton'],
    'Graffiti and street': ['Rubik Spray Paint', 'Sedgwick Ave Display', 'Rubik Wet Paint', 'Protest Revolution', 'Barrio', 'Rubik Burned', 'Finger Paint', 'Bungee'],
    'Horror': ['Creepster', 'Nosifer', 'Eater', 'Butcherman'],
    'Comic and playful': ['Bangers', 'Titan One', 'Rubik Bubbles', 'Londrina Solid', 'Chango', 'Kablammo', 'Gochi Hand', 'Comfortaa', 'Quicksand'],
    'Retro and disco': ['Monoton', 'Shrikhand', 'Righteous', 'Bungee Shade', 'Rubik 80s Fade', 'Fascinate', 'Limelight', 'Rye', 'Sancreek', 'Pacifico'],
    'Games and future': ['Press Start 2P', 'Silkscreen', 'Pixelify Sans', 'Orbitron', 'Audiowide', 'Wallpoet', 'Tourney', 'Unbounded', 'Syne'],
    'Neon signs': ['Tilt Neon', 'Neonderthaw'],
    'Old and gothic': ['UnifrakturMaguntia', 'MedievalSharp', 'Uncial Antiqua', 'Cinzel Decorative'],
    'By hand': ['Reenie Beanie', 'Covered By Your Grace', 'Zeyada', 'Caveat', 'Shadows Into Light', 'Dancing Script', 'Great Vibes'],
    'Computer and typewriter': ['VT323', 'Cutive Mono', 'JetBrains Mono', 'Space Mono'],
    'Elegant': ['Playfair Display', 'Abril Fatface', 'DM Serif Display', 'Fraunces', 'Cormorant', 'Lora'],
    'Plain': ['Bebas Neue', 'Oswald', 'Montserrat', 'Poppins', 'Outfit', 'Nunito', 'Space Grotesk'],
  }, LATIN = Object.values(KINDS).flat();
  const INDIC = { Anek: 'te hi ta kn ml', Baloo: 'te hi ta kn ml', Tiro: 'te hi ta kn ml', Akaya: 'te kn', 'Ravi Prakash': 'te', 'Lakki Reddy': 'te', Gidugu: 'te', Peddana: 'te', Ramabhadra: 'te', Dhurjati: 'te', Timmana: 'te', Suranna: 'te', Ramaraja: 'te', Poppins: 'hi', Jaini: 'hi', Amita: 'hi', Kalam: 'hi', 'Rozha One': 'hi', 'Yatra One': 'hi', Modak: 'hi', Coiny: 'ta', Arima: 'ta ml', Kavivanar: 'ta', Hubballi: 'kn', Benne: 'kn', Gayathri: 'ml', Chilanka: 'ml', Manjari: 'ml' };
  const SCRIPTS = { te: 'తెలుగు', hi: 'हिन्दी', ta: 'தமிழ்', kn: 'ಕನ್ನಡ', ml: 'മലയാളം' };
  const LETTERS = { te: /[\u0c00-\u0c7f]/, hi: /[\u0900-\u097f]/, ta: /[\u0b80-\u0bff]/, kn: /[\u0c80-\u0cff]/, ml: /[\u0d00-\u0d7f]/ }, named = (font) => `${font} (${INDIC[font].split(' ').map((l) => SCRIPTS[l]).join(', ')})`;
  const FONTS = { shuffle: 'Shuffle: any font, another one for each song', archivo: 'Archivo', narrow: 'Archivo, narrow', wide: 'Archivo, wide', system: 'The device’s own', serif: 'With serifs', mono: 'Like a typewriter', hand: 'Like handwriting', ...Object.fromEntries([...LATIN.map((f) => [f, INDIC[f] ? named(f) : f]), ...Object.keys(INDIC).filter((f) => !LATIN.includes(f)).map((f) => [f, named(f)])]) };
  const FAMILY = { system: 'system-ui, sans-serif', serif: '"Noto Serif", Georgia, serif', mono: 'ui-monospace, Menlo, "Roboto Mono", monospace', hand: '"Dancing Script", "Snell Roundhand", cursive' }, WIDTH = { narrow: '70%', wide: '122%' };
  const loaded = new Set();
  const songs = new WeakMap(); // what each text wears for which song
  /** A font for this song that has the letters of these words, and never the same twice in a row. */
  function another(el, words, chosen) {
    const m = state.media ?? {}, script = Object.keys(LETTERS).find((l) => LETTERS[l].test(words)), song = [m.title, m.artist, script, chosen].join('\n'), was = songs.get(el); if (was?.song === song) return was.font;
    const every = script ? Object.keys(INDIC).filter((f) => INDIC[f].includes(script)) : LATIN, some = chosen.split('|').filter((f) => f && (f.startsWith('own-') ? look.fonts?.[f.slice(4)] : script ? every.includes(f) : !(f in INDIC) || LATIN.includes(f)));
    // when none of the chosen ones has these letters, any that does will do
    const fit = some.length ? some : every; let n = 7; for (const c of song) n = (n * 31 + c.codePointAt(0)) % 1e9;
    const font = fit[n % fit.length] === was?.font ? fit[(n + 1) % fit.length] : fit[n % fit.length]; songs.set(el, { song, font }); return font;
  }
  function wear(el, font, all) {
    if (font?.startsWith('shuffle')) font = another(el, el.dataset.tile ? el.textContent : '', font.slice(8)); // “shuffle” alone, or “shuffle:this|that”
    const own = font?.startsWith('own-') && font.slice(4), family = own ? `"lap-${own}", Archivo, sans-serif` : LATIN.includes(font) || font in INDIC ? `"${font}", Archivo, sans-serif` : FAMILY[font] ?? 'Archivo, system-ui, sans-serif'; if (own) load(own);
    el.style.setProperty('--show', family); el.style.setProperty('--show-wide', WIDTH[font] ?? '100%'); el.style.setProperty('--font', all ? family : 'Archivo, system-ui, sans-serif'); el.style.setProperty('--wide', all ? WIDTH[font] ?? '100%' : '100%');
  }
  // every kind of text can have its own font: what the tile says itself, else what its kind has, else the one of the whole panel
  const roleOf = (kind) => ({ clock: 'clock', zones: 'clock', lyrics: 'lyrics', quote: 'quote', note: 'quote', music: 'song' })[kind] ?? { Time: 'time', Computer: 'computer', AI: 'computer', 'Weather and sky': 'weather' }[kinds[kind].group];
  function letter(el, tile) {
    const font = tile.look?.font || look[`font_${roleOf(tile.kind)}`];
    if (font) wear(el, font, true); else for (const v of ['--show', '--show-wide', '--font', '--wide']) el.style.removeProperty(v);
  }
  const letters = () => { wear(root, look.font, look.letters !== 'show'); wear($('night'), look.font_night || look.font, true); for (const it of all()) letter(it.el, it.tile); };
  async function load(id) {
    const file = state.kept?.[`:font-${id}`]; if (!file || loaded.has(id)) return; loaded.add(id);
    try { document.fonts.add(await new FontFace(`lap-${id}`, Uint8Array.from(atob(file.slice(file.indexOf(',') + 1)), (c) => c.charCodeAt(0))).load()); layout(); } catch (e) { console.error('font', e); }
  }
  function dress() {
    lapWords.system = config.system ?? lapWords.system; tune(config.look ?? {}, LOOK);
    for (const k of Object.keys(look)) delete look[k]; Object.assign(look, config.look); letters();
    root.style.setProperty('--tint', (look.tint ?? 74) / 100); root.style.setProperty('--round', `${look.round ?? 28}px`); root.style.setProperty('--size', (look.size ?? 100) / 100);
    document.body.classList.toggle('contrast', !!look.contrast); document.body.classList.toggle('down', look.way === 'down'); document.body.classList.toggle('stuck', look.swipe === false && look.bar !== 'none'); document.body.classList.toggle('still', !!look.still || !!look.contrast);
    backdrop();
  }
  const hours = () => (look.hours === '12' ? { hour12: true } : { hourCycle: 'h23' });

  // ---- the few things that are set on the device itself. `bright` is null while Android decides
  const here = { always: false, awake: true, bright: null, turn: 'auto' }, HERE = 'lap-here';
  try { Object.assign(here, JSON.parse(localStorage.getItem(HERE))); } catch { /* a preview may not store anything */ }
  function setHere(change) {
    Object.assign(here, change); try { localStorage.setItem(HERE, JSON.stringify(here)); } catch { /* then only until it closes */ }
    if ('turn' in change) app('turn', here.turn); if ('always' in change) woken = 0; stay(); rest(); tell('device', state.device);
  }
  const stay = () => app('keep', here.always || (here.awake && !(look.sleep && state.away)));
  let shine; const glow = (v) => { if (v !== shine) { shine = v; app('brightness', v); } };

  // ---- what happens when nobody touches it
  let touched = Date.now(), woken = 0, turned = Date.now(), nudge = 0;
  addEventListener('pointerdown', () => { touched = turned = Date.now(); if (Date.now() - woken < 30000) woken = Date.now(); }, true); // awake for as long as it is used
  $('night').onclick = () => { woken = Date.now(); rest(); }; // not at the first touch, or the rest of the tap would press what is behind
  // the Mac's lock is the lock of every device: only the clock is seen, or a call that comes in, and no touch does anything
  const locked = () => !!state.locked && look.lock !== false, inert = [board, $('dots'), $('overview')], mind = () => toast(t('Unlock your Mac first'));
  function gate() {
    const on = locked(); if ($('lock').hidden === on) { $('lock').hidden = !on; for (const el of inert) el.inert = on; if (on) { document.activeElement?.blur(); document.querySelectorAll('dialog[open]').forEach((d) => d.close()); } else touched = woken = Date.now(); stay(); }
    rest();
  }
  $('lock').onpointerdown = mind;
  const minutes = (hhmm) => { const [a, b] = `${hhmm}`.split(':'); return a * 60 + +b; };
  function isNight(now) {
    const m = now.getHours() * 60 + now.getMinutes(), from = minutes(look.from ?? '22:30'), to = minutes(look.to ?? '07:00'), inside = from <= to ? m >= from && m < to : m >= from || m < to;
    return state.night || ((look.night === 'time' || look.night === 'both') && inside) || ((look.night === 'away' || look.night === 'both') && !!state.away);
  }
  function rest(now = new Date()) {
    const idle = (Date.now() - touched) / 1000, dark = isNight(now), night = locked() ? !state.call : (dark || here.always) && Date.now() - woken > 30000;
    $('night').hidden = !night; glow(!night ? here.bright ?? -1 : dark ? .02 : .15);
    if (night) {
      text($('night-now'), new Intl.DateTimeFormat(lapWords.locale, { hour: 'numeric', minute: '2-digit', ...hours() }).formatToParts(now).filter((p) => p.type !== 'dayPeriod').map((p) => p.value).join('').trim()); text($('night-date'), now.toLocaleDateString(lapWords.locale, { weekday: 'long', day: 'numeric', month: 'long' }));
      const song = state.media, { battery, charging } = state.device ?? {}; text($('night-more'), [battery != null && `${battery}%${charging ? ' ⚡\ufe0e' : ''}`, song?.playing && song.title].filter(Boolean).join('  ·  '));
      $('night').style.color = dark ? look.dark || '#c2452d' : '#d8dde3'; const m = now.getMinutes(); $('night').firstElementChild.style.transform = `translate(${(m % 7 - 3) * 14}px, ${(m % 5 - 2) * 16}px)`; // never in the same place for long
    }
    const home = +(pages[at]?.page.home || look.home); if (home && idle > home && at) go(0);
    if (+look.turn && idle > 20 && Date.now() - turned > look.turn * 1000) { turned = Date.now(); go((at + 1) % (pages.length - (pages.at(-1)?.page.index === config.pages.length) || 1)); } // passes by the device’s own page
    $('dim').style.opacity = +look.dim && idle > look.dim * 60 ? .72 : 0;
    const by = +(look.shift ?? 2), n = Math.floor(Date.now() / 120000) % 4;
    if (`${by} ${n}` !== nudge) { nudge = `${by} ${n}`; document.body.style.transform = by ? `translate(${[0, by, by, 0][n]}px, ${[0, 0, by, by][n]}px)` : ''; }
  }
  /** Things only the Android app around the panel can do. It listens for these addresses and never opens them. */
  const orders = []; let sending;
  const app = (what, value = null) => {
    if (location.protocol !== 'file:') return; orders.push(`lap:${what}?${encodeURIComponent(JSON.stringify(value))}`);
    sending ??= setInterval(() => { const next = orders.shift(); if (next) location.href = next; else { clearInterval(sending); sending = null; } }, 30); // one at a time, or the browser only takes the last
  };
  /** What the Android app says about its device: battery, charging, heat, alarm, apps. The computer hears of the battery, the size of the screen and which build of the app this is. */
  window.lapDevice = (facts) => { state.device = { ...state.device, ...facts }; if ('own' in facts && !pages.some((p) => p.page.index === config.pages.length)) { rebuild(); layout(); } tell('device', state.device); if ('battery' in facts) introduce(); };
  const introduce = () => { const { battery, charging, heat, app } = state.device ?? {}; if (battery != null || web) source?.send({ type: 'device', value: { battery, charging, heat, app, screen: shape() } }).catch(() => {}); };
  /** The device's volume keys arrive here. True means that they were used up. */
  window.lapKey = (up) => {
    if (locked()) { mind(); return true; }
    touched = Date.now();
    if (look.keys === 'own') return false;
    if (look.keys === 'pages') { turn(up ? -1 : 1); return true; }
    const v = state.media?.volume; if (v == null) return false;
    const value = Math.max(0, Math.min(100, Math.round(v / 6.25 + (up ? 1 : -1)) * 6.25)); act({ type: 'volume', value }, { volume: value }); return true;
  };

  // ---- taps: the panel changes at once, then the computer; when that fails the panel goes back and says so
  let toastOff;
  function toast(say, long = 3500) { text($('toast'), say); $('toast').classList.add('on'); clearTimeout(toastOff); toastOff = setTimeout(() => $('toast').classList.remove('on'), long); }
  /** The Mac says why when it knows; otherwise the tap never arrived. */
  const failed = (e) => toast(e?.why ? t(e.why) : t('That didn’t reach your Mac. Try again.'));
  async function act(action, change = {}) {
    if (!state.media) return;
    const before = { ...state.media, position: position() }, then = performance.now();
    state.media = { ...before, ...change }; arrived = performance.now(); drawMedia();
    const mine = state.media;
    window.dispatchEvent(new CustomEvent('lap-action', { detail: action }));
    try { await source.send(action); } catch (e) {
      if (state.media === mine) { state.media = before; arrived = then; drawMedia(); }
      failed(e);
    }
  }

  // sounds need a tap first, or the browser stays silent (the Android app allows them without)
  let sound;
  addEventListener('click', () => { setTimeout(() => { sound ??= new AudioContext(); }, 400); }, { once: true }); // waking it takes a tenth of a second, so never while a finger turns the page
  const TUNES = { bell: [660, 880, 660, 880, 660, 880], soft: [523, 659, 784], low: [330, 262], tick: [1200], up: [440, 554, 659, 880] };
  function ring(tune = 'bell', loud = 100) {
    if (location.protocol === 'file:') sound ??= new AudioContext();
    if (!sound || !loud) return;
    TUNES[tune]?.forEach((pitch, i) => {
      const o = sound.createOscillator(), g = sound.createGain(), when = sound.currentTime + i * (tune === 'bell' ? .4 : .18);
      o.frequency.value = pitch; g.gain.setValueAtTime(.25 * loud / 100, when); g.gain.exponentialRampToValueAtTime(.001, when + .35);
      o.connect(g).connect(sound.destination); o.start(when); o.stop(when + .36);
    });
  }

  function tick(n = at) { const now = new Date(); for (const it of withInner(pages[n]?.items ?? [])) if (!it.parent || !it.el.inert) safely(it, 'tick', now); rest(now); }

  /** Options of the whole panel, of a page and of any tile, for the settings window. Each: [at first, kind, name, more]. */
  const LOOK = {
    much: [100, [0, 200, 5], 'Glass effect', { note: 'For every page and tile at once: bending, reflections, glow and movement. At 0 the tiles are flat, at 100 they are as set under “Glass”, at 200 the effect is strongest.' }],
    scene: ['graphite', { graphite: 'Graphite', song: 'The colours of the song', own: 'My colours', mac: 'The Mac’s wallpaper', picture: 'A picture', black: 'Black' }, 'Background', { part: 'Background', note: 'With “The Mac’s wallpaper” your devices show what is behind the windows of your Mac, and follow when you change it.' }],
    deep: [PLAIN[0], 'color', 'Darkest', { when: (o) => o.scene === 'own' }], mid: [PLAIN[1], 'color', 'Middle', { when: (o) => o.scene === 'own' }], warm: [PLAIN[2], 'color', 'Accent', { when: (o) => o.scene === 'own' }], light: [PLAIN[3], 'color', 'Lightest', { when: (o) => o.scene === 'own' }],
    picture: ['', 'picture', 'Picture', { when: (o) => o.scene === 'picture' }],
    accent: ['auto', { auto: 'Fits the background', song: 'From the song’s cover', own: 'My colour' }, 'Colour of bars, marks and moving words', { part: 'Colours', note: 'This is for every page. One tile alone can also take the colours of the song’s cover: see its own look.' }], accent1: [PLAIN[3], 'color', 'My colour', { when: (o) => o.accent === 'own' }], accent2: ['#d8dde3', 'color', 'Second colour, where two blend'],
    tint: [74, [15, 100], 'Darkness of the tiles', { part: 'Glass' }],
    glass: [60, [0, 100], 'How far the edge bends the light', {}], edge: [14, [2, 44], 'How wide that edge is'], soft: [40, [0, 100, 5], 'How blurred that edge is'],
    frost: [50, [0, 100, 5], 'Blur behind the tiles'], vivid: [110, [0, 200, 5], 'Strength of the colours behind them'],
    shine: [35, [0, 100, 5], 'Reflection along the rim'], line: [1, [.5, 4, .5], 'How thick the reflection is', { when: (o) => +o.shine > 0 }], sun: ['135', { 180: 'Above', 135: 'Top left', 225: 'Top right', 0: 'Below' }, 'Its light comes from', { when: (o) => +o.shine > 0 }],
    shineThrough: [0, [0, 100, 5], 'Glow along the edge'], touch: [35, [0, 100, 5], 'Light under a finger'], move: [35, [0, 100, 5], 'Movement of the light', { note: 'When a page turns and where a finger presses.' }],
    round: [28, [0, 48], 'Round corners', { part: 'Shape of the tiles' }], gap: [5, [0, 14], 'Space between tiles'],
    size: [100, [70, 150, 5], 'Text size', { part: 'Text' }], font: ['archivo', 'font', 'Font', { note: 'Your own can be a .ttf, .otf, .woff or .woff2 file. Clocks, lyrics, quotes and more can each have another one, below.' }], letters: ['all', { all: 'All text', show: 'Clocks, numbers, quotes and lyrics' }, 'Use this font for', { when: (o) => o.font !== 'archivo' }],
    ...Object.fromEntries(Object.entries({ clock: 'Clocks', night: 'Clock of the always-on display and the night screen', lyrics: 'Lyrics', song: 'Song and artist', quote: 'Quotes and notes', time: 'Timers, calendar and alarms', computer: 'Memory, storage and other readings', weather: 'Weather' }).map(([k, words], i) => [`font_${k}`, ['', 'font', words, { none: 'Like the rest', ...(i ? {} : { part: 'Separate fonts', note: 'One tile alone can have its own too: choose the tile, then “Its font”.' }) }]])),
    hours: ['24', { 24: '18:30', 12: '6:30 PM' }, 'Time', { part: 'Units' }], fahrenheit: [false, 'switch', 'Temperatures in °F'],
    way: ['side', { side: 'Next to each other', down: 'One below the other' }, 'The pages lie', { part: 'Turning pages', note: 'You swipe sideways, or up and down. A list that can be scrolled still scrolls.' }],
    bar: ['dots', { dots: 'Dots', names: 'Icons and names', icons: 'Icons', none: 'Nothing' }, 'Show pages as', { note: 'Hold one to see all pages at once, and to change to another set.' }],
    swipe: [true, 'switch', 'Swipe to turn the page', { when: (o) => o.bar !== 'none' }], loop: [true, 'switch', 'Start over after the last page', { note: 'Switched off, the first and the last page are the ends.' }],
    keys: ['mac', { mac: 'Change the Mac’s volume', pages: 'Turn pages', own: 'Change the device’s volume' }, 'Volume keys on the device'],
    home: ['0', { 0: 'Never', 30: 'After 30 seconds', 60: 'After a minute', 300: 'After 5 minutes', 900: 'After 15 minutes' }, 'Go back to the first page'],
    turn: ['0', { 0: 'Never', 10: 'Every 10 seconds', 30: 'Every 30 seconds', 60: 'Every minute', 300: 'Every 5 minutes' }, 'Turn pages by themselves'],
    controls: [true, 'switch', 'Page with the device’s own controls', { note: 'The last page on the phone or tablet: always-on display, brightness, volume, light and rotation. This preview leaves it out.' }],
    lock: [true, 'switch', 'Locked together with the Mac', { part: 'While the Mac is locked', note: 'Your devices then show only the always-on display, and touching them does nothing until you unlock your Mac. A call still appears.' }],
    calls: [true, 'switch', 'Show the call controls during a call', { part: 'Calls', note: 'They open by themselves when a call comes in or begins: answer, hang up, microphone, camera and volume. Afterwards your device goes back to the page from before. A page of your own that opens for calls comes first.' }],
    dim: ['0', { 0: 'Never', 1: 'After a minute', 5: 'After 5 minutes', 15: 'After 15 minutes', 60: 'After an hour' }, 'Dim when nobody touches it', { part: 'Night, and when nobody is there' }],
    night: ['never', { never: 'Never', time: 'Between two times', away: 'While the Mac is locked or asleep', both: 'Both' }, 'Night screen', { note: 'Only a dim clock on black. A tap wakes the panel for half a minute.' }],
    sleep: [false, 'switch', 'The screen sleeps with the Mac', { note: 'While the Mac is locked or asleep the device’s screen may turn off. It comes back with the Mac.' }],
    from: ['22:30', 'time', 'From', { when: (o) => ['time', 'both'].includes(o.night) }], to: ['07:00', 'time', 'Until', { when: (o) => ['time', 'both'].includes(o.night) }], dark: ['#c2452d', 'color', 'Colour of the clock at night', { when: (o) => o.night !== 'never' }],
    shift: ['2', { 0: 'Off', 2: 'A little', 4: 'More', 8: 'Most' }, 'Move everything slightly', { note: 'Protects screens that would burn in.' }],
    contrast: [false, 'switch', 'High contrast', { part: 'Easier to see and use', note: 'Black tiles without glass, also for e-ink screens.' }], still: [false, 'switch', 'No animations'],
  };
  // kinds of glass to start from: what differs from the first values
  const GLASS = { Natural: {}, Clear: { frost: 10, soft: 0, edge: 18, shine: 50, shineThrough: 20 }, Frosted: { frost: 100, soft: 100, edge: 8, shine: 20, vivid: 100 }, Strong: { glass: 90, edge: 36, soft: 10, frost: 45, vivid: 140, shine: 85, line: 1.5, shineThrough: 90, touch: 100, move: 100 }, Flat: { glass: 0, soft: 0, shine: 0, touch: 0, move: 0 } };
  const mine = Object.fromEntries(['deep', 'mid', 'warm', 'light', 'picture'].map((k) => [k, LOOK[k]]));
  tune({}, LOOK); // the first picture is drawn before any settings arrive
  const PAGE = {
    icon: ['', 'icon', 'Icon'], tint: ['', 'color', 'Colour of its tiles'], scene: ['', { '': 'Like the other pages', ...LOOK.scene[1] }, 'Background'], ...mine,
    sub: [false, 'switch', 'Only a key opens it', { note: 'Swiping passes it by. Give a key the step “Turn to a page here”. A swipe back closes it.' }],
    calls: ['', { '': 'No', ring: 'When a call comes in', talk: 'When a call comes in, or one begins' }, 'Open this page by itself', { note: 'When the call is over, your device goes back to the page from before.' }],
    home: ['', { '': 'Like the other pages', 30: 'After 30 seconds', 60: 'After a minute', 120: 'After 2 minutes', 300: 'After 5 minutes', 900: 'After 15 minutes', 3600: 'After an hour', 9999999: 'Never' }, 'Go back to the first page'],
  };
  const TILE = { song: [false, 'switch', 'Colours from the song’s cover', { note: 'Off, its bars, marks and moving words fit the background.' }], ink: ['', 'color', 'Colour of its text', { song: true }], bare: [false, 'switch', 'No background'], tint: ['', 'color', 'Its colour'], text: [100, [60, 180, 5], 'Its text size'] };
  const PAGES = []; // filled by tiles/pages.js

  const OWN = { font: ['', 'font', 'Its font', { none: 'Like every page' }] }; // stands by itself in the settings, so that nobody has to look for it
  KINDS['Telugu, Hindi, Tamil, Kannada, Malayalam'] = Object.keys(INDIC);
  window.lap = { device, OWN, FONT_KINDS: KINDS, FAMILY, busy: () => { touched = Date.now(); }, LOOK, GLASS, PAGE, PAGES, TILE, FONTS, kinds, kind: (name, what) => { if (what.links) what.options = { ...what.options, opens: OPENS }; kinds[name] = what; }, defaults, nameOf, t, h, svg, text, icon, slide, clock, position, act, ring, toast, go, goTo, turn, state, look, hours, cover, app, here, setHere, send: (action) => source.send(action).catch((e) => { failed(e); throw e; }) };

  // ---- what the computer (or the website's demo) drives
  window.lapPanel = {
    get media() { return state.media; }, get page() { return at; }, get pages() { return pages; }, get down() { return down(); }, config, act, go, rest,
    configure({ tiles, ...change }) {
      if (tiles) change.pages = [{ tiles: tiles.map((tile) => (typeof tile === 'string' ? { id: tile, kind: tile } : tile)) }];
      const other = 'set' in change && 'set' in config && change.set !== config.set; Object.assign(config, change);
      dress(); rebuild(); if (other) go(0, true); backdrop(); layout(); tick(); // another set begins with its first page
    },
    connect(from) {
      source = from;
      source.start((change) => {
        if (source !== from) return; // the demo, after a Mac took over
        const { config: new_, data, art, kept, ...rest } = change;
        Object.assign(state, rest); if (kept) state.kept = { ...state.kept, ...kept };
        if (new_) { lapPanel.configure(new_); report(); introduce(); }
        if (change.away !== undefined && look.sleep) { stay(); if (!change.away) app('wake'); }
        if (art !== undefined) drawArt(art);
        if (change.media) { arrived = performance.now(); drawMedia(); }
        if (data) { state.data = { ...state.data, ...data }; for (const it of all()) if (data[it.tile.id] !== undefined) hand(it, data[it.tile.id]); }
        if (kept) { for (const it of all()) if (it.tile.id in kept) safely(it, 'kept', kept[it.tile.id]); if (Object.keys(kept).some((k) => k.startsWith(':picture') || k === ':wallpaper')) backdrop(); if (Object.keys(kept).some((k) => k.startsWith(':font'))) for (const it of [{ tile: { look } }, ...all()]) for (const [, own] of (it.tile.look?.font ?? '').matchAll(/own-(\w+)/g)) load(own); }
        if (change.icons) lap.renew(change.icons);
        if (change.status !== undefined) tell('status', change.status); if (change.device) tell('device', change.device);
        if (change.call) { woken = Date.now(); stay(); } if (change.page !== undefined && (change.call !== false || pages[at]?.page.calls)) goTo(change.page); /* after a call only from its own page, not from where somebody went meanwhile */ if (change.note) window.lapNote?.(change.note);
        if ('locked' in change || 'call' in change || new_) gate();
        window.dispatchEvent(new CustomEvent('lap-state', { detail: change }));
      });
    },
  };

  addEventListener('DOMContentLoaded', () => { // the tiles are known by then
    paint(PLAIN); // until something says otherwise
    if (here.always) woken = Date.now(); stay(); app('turn', here.turn);
    if (!device) lapPanel.connect(window.demoSource); // on a device, link.js decides
    setInterval(tick, 250); document.fonts.addEventListener('loadingdone', () => layout()); // what was measured with another font is measured again
    addEventListener('click', (e) => { if (!look.still) e.target.closest('button:not(.plain, .row)')?.animate({ transform: ['scale(.93)', 'none'] }, { duration: 200, easing: 'ease-out' }); }, true); // a quick tap is over before “:active” shows
    let settle; new ResizeObserver(() => { clearTimeout(settle); settle = setTimeout(() => { bar(); layout(); go(heading, true); tick(); }, 60); }).observe(board);
  });
})();
