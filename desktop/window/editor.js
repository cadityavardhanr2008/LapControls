'use strict';
// The pages: a live preview to drag tiles in, a gallery to add them from, and the options of whatever is picked.
let whose = '', at = 0, picked = null, tab = 'add', way = 'land', size = [1152, 720], chosen = false, find = '', group = '', into = null, instead = false;
const GRID = { land: [24, 16], port: [16, 24] };
const pages = () => settings.own[whose] ?? settings.pages, page = () => pages()[at];
const tileOf = (id) => tilesOf(pages()).find((t) => t.id === id), stackOf = (id) => page().tiles.find((t) => t.tiles?.some((i) => i.id === id));
const nameOf = (t) => P.lap.nameOf(t);
const items = () => (P.lapPanel.pages[at]?.items ?? []).map((it) => ({ el: it.el, tile: { ...it.tile, id: realId(it.tile.id) } }));

function start() {
  showSection();
  const go = () => {
    P.lapPanel.connect({ start: (on) => { window.feed = on; redraw(true); }, send: async (action) => { if (action.type !== 'page') return request({ do: 'act', action }); } });
    everyTile().forEach(prepare); saved = JSON.stringify(settings); if (live !== saved) { live = saved; ask({ do: 'settings', settings }); } // a new version may ask differently
    learn();
    if (info.draft) { put(JSON.stringify({ names: {}, on: {}, looks: {}, ...info.draft }).replace(/("id":"[^"]+)~"/g, '$1"')); everyTile().forEach(prepare); saved = JSON.stringify(settings); tell(); } // from the last time
    bar();
    turnTo(0);
  };
  P.lapPanel && P.document.readyState === 'complete' ? go() : $('preview').addEventListener('load', go);
}
function turnTo(n) { at = Math.max(0, Math.min(pages().length - 1, n)); picked = null; ask({ do: 'page', device: whose, value: at }); redraw(true); }

window.redraw = (done) => {
  if (section !== 'tiles' || !P.lapPanel || !settings) return;
  if (whose && !settings.own[whose]) whose = ''; // undone, or taken away
  at = Math.min(at, pages().length - 1);
  const [long, short] = size, [w, h] = way === 'land' ? [long, short] : [short, long], room = $('stage');
  const scale = Math.min(1, (room.clientWidth - 50) / w, (room.clientHeight - 50) / h);
  Object.assign($('device').style, { width: `${w}px`, height: `${h}px`, transform: `scale(${scale})`, margin: `${(h * scale - h) / 2}px ${(w * scale - w) / 2}px` });
  P.lapPanel.configure({ pages: trials(copy(pages())).map((p) => ({ ...p, hidden: false, sub: false })), glass: look().glass / 100, look: { ...look(), dim: 0, night: 'never' } }); // nobody touches the preview itself, so it would go dark
  P.lapPanel.go(at, true);
  if (done) { header(); if (!$('side').contains(document.activeElement) || !document.activeElement.matches('input:not([type=checkbox]):not([type=range]), textarea')) side(); }
  setTimeout(cover, 90); // the panel has placed its tiles by then
};
new ResizeObserver(() => redraw(false)).observe($('stage'));
addEventListener('focus', () => ask({ do: 'page', device: whose, value: at })); // the window may have been closed and opened again

const drawing = (name) => (P.lap ? document.importNode(P.lap.icon(name), true) : null);
function header() {
  if (sorting) return; // it is drawn anew once the page has settled
  $('pages').replaceChildren(...pages().map((p, n) => el(`button${p.hidden || p.sub ? '.off' : ''}`, { role: 'tab', ariaSelected: section === 'tiles' && tab !== 'new' && n === at, title: 'Drag to change the order', onpointerdown: (e) => sortPage(e, n),
    onclick: () => { if (section !== 'tiles') { section = 'tiles'; showSection(); } turnTo(n); if (tab !== 'add' && tab !== 'look') tab = 'page'; side(); } }, drawing(p.icon || 'grid'), el('span', {}, p.name || `Page ${n + 1}`), p.hidden ? el('small', {}, 'Hidden') : null)));
  $('more').ariaCurrent = section === 'tiles' && tab === 'new';
  if (whose && !settings.own[whose]) whose = '';
  const known = info.devices.filter((d) => d.state !== 'permission');
  $('sets').replaceChildren(...setIds().map((s) => el('button', { ariaPressed: s === whose, onclick: () => openSet(s) }, setName(s))), el('button', { ariaLabel: 'New set', title: 'A new set, with one empty page and a look of its own', onclick: () => newSet([{ name: 'Home', tiles: [] }]) }, '+'));
  const here = shownOn(), all = here.length === known.length;
  $('shown').replaceChildren(...[known.length && el('small', {}, all ? 'All your devices show this set.' : here.length ? `Shown on ${here.map((d) => d.name).join(', ')}.` : 'No device shows this set.'),
    known.length && !all && el('button', { onclick: () => { settings.on = { '': whose }; changed(); header(); } }, 'Show it on all devices'), el('button', { title: 'All its pages, its background and every setting, as a new set', onclick: () => newSet(pages(), `${setName()} copy`) }, 'Copy this set')].filter(Boolean));
  bar();
  shapes();
  for (const b of $('shapes').children) b.ariaPressed = b.dataset.size === size.join();
  for (const b of $('ways').children) b.ariaPressed = b.dataset.way === way;
}
/** The screens of the devices that showed themselves, and two usual ones. The first device's is taken until somebody chooses. */
function shapes() {
  const real = info.devices.filter((d) => d.screen), first = real.find((d) => setOf(d.id) === whose) ?? real[0], sorted = ([a, b]) => [Math.max(a, b), Math.min(a, b)];
  if (first && !chosen) { chosen = true; size = sorted(first.screen); way = first.screen[0] < first.screen[1] ? 'port' : 'land'; setTimeout(redraw, 0, true); }
  $('shapes').replaceChildren(...[...real.map((d) => [d.name, sorted(d.screen)]), ['Tablet', [1152, 720]], ['Phone', [915, 412]]].filter(([, s], n, all) => all.findIndex(([, o]) => `${o}` === `${s}`) === n).map(([name, s]) => { const b = el('button', {}, name); b.dataset.size = s; return b; }));
}
function newPage() { section = 'tiles'; tab = 'new'; instead = false; showSection(); side(); }
$('more').onclick = newPage;
$('shapes').onclick = (e) => { if (e.target.dataset.size) { chosen = true; size = e.target.dataset.size.split(',').map(Number); redraw(true); } };
$('ways').onclick = (e) => { if (e.target.dataset.way) { chosen = true; way = e.target.dataset.way; redraw(true); } };
const fresh = (tile) => ({ ...copy(tile), id: newId(), ...(tile.tiles ? { tiles: tile.tiles.map(fresh) } : {}) });
function openSet(s) { whose = s; if (section !== 'tiles') { section = 'tiles'; showSection(); } if (tab === 'tile') tab = 'page'; turnTo(0); side(); }
/** Nothing is shared with the set the pages came from. */
function newSet(from, name, look = copy(ownLook())) {
  const id = `${Math.max(1, ...Object.keys(settings.own).map(Number)) + 1}`; settings.own[id] = from.map((p) => ({ ...copy(p), tiles: p.tiles.map(fresh) })); settings.names[id] = name || `Set ${id}`; settings.looks[id] = look;
  const was = whose; changed(); undo.at(-1).whose = was; tab = from.some((p) => p.tiles.length) ? 'page' : 'add'; openSet(id);
}

/** Follows a finger or mouse that moves something. `move` and `drop` hear where it is; a press that stays put is still a click. */
function carry(e, move, drop) {
  if (e.button) return; const [x, y] = [e.clientX, e.clientY]; let moved = false;
  const on = (e) => { if (moved ||= Math.hypot(e.clientX - x, e.clientY - y) > 6) move(e); };
  const end = (e) => { removeEventListener('pointermove', on); removeEventListener('pointerup', end); removeEventListener('pointercancel', end); if (!moved) return; addEventListener('click', (c) => { c.stopPropagation(); c.preventDefault(); }, { capture: true, once: true, signal: AbortSignal.timeout(60) }); drop(e.type === 'pointerup' ? e : null); };
  addEventListener('pointermove', on); addEventListener('pointerup', end); addEventListener('pointercancel', end);
}
/** The page follows the hand, the others make room, and it settles where it was let go. */
let sorting = false;
function sortPage(e, from) {
  const list = $('pages'), tabs = [...list.children], me = tabs[from], step = tabs.length > 1 ? tabs[1].offsetTop - tabs[0].offsetTop : 0, start = e.clientY + list.scrollTop; let y = e.clientY, to = from, beat;
  const place = () => {
    const by = Math.max(-from * step, Math.min((tabs.length - 1 - from) * step, y + list.scrollTop - start)); to = from + Math.round(by / step); me.style.transform = `translateY(${by}px) scale(1.03)`;
    tabs.forEach((b, n) => { if (n !== from) b.style.transform = `translateY(${n > from && n <= to ? -step : n < from && n >= to ? step : 0}px)`; });
  };
  const roll = () => { const r = list.getBoundingClientRect(), by = y < r.top + 24 ? -5 : y > r.bottom - 24 ? 5 : 0, was = list.scrollTop; if (by) { list.scrollTop += by; if (list.scrollTop !== was) place(); } beat = requestAnimationFrame(roll); }; // on through a long list
  carry(e, (e) => { if (!step) return; y = e.clientY; if (!sorting) { sorting = true; list.classList.add('sorting'); me.classList.add('lifted'); roll(); } place(); }, (e) => {
    cancelAnimationFrame(beat); if (!sorting) return; if (!e) { to = from; tabs.forEach((b) => { if (b !== me) b.style.transform = ''; }); } me.classList.remove('lifted'); me.style.transform = `translateY(${(to - from) * step}px)`;
    setTimeout(() => { sorting = false; list.classList.remove('sorting'); if (to !== from) { const open = page(); move(pages(), from, to); at = pages().indexOf(open); changed(); } header(); }, 170);
  });
}

// ---- places: worked out by the panel, or by hand on a fine grid
const hits = (a, b) => a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
function handPlaces(p = page()) { // starts from what the panel had arranged itself
  for (const w of ['land', 'port']) {
    const [X, Y] = GRID[w], [long, short] = size, [W, H] = w === 'land' ? [long, short] : [short, long], r = Math.round;
    for (const [t, x, y, a, b] of P.lapGlass.spread(p.tiles.map((t) => [t, t.size ?? P.lap.kinds[t.kind]?.weight ?? 1]), [W, H], W, H)) {
      const x0 = r(x / W * X), y0 = r(y / H * Y); t[w] ??= [x0, y0, Math.max(1, r((x + a) / W * X) - x0), Math.max(1, r((y + b) / H * Y) - y0)];
    }
  }
}
/** A tile dropped here from the gallery: on the grid where it was let go, or before the tile it was let go on. */
function dropTile(tile, x, y) {
  const c = $('cover').getBoundingClientRect(), [px, py] = [(x - c.left) / c.width, (y - c.top) / c.height]; if (px < 0 || py < 0 || px > 1 || py > 1) return false;
  const p = page(), under = items().find((i) => { const b = i.el.getBoundingClientRect(); return !i.el.hidden && px * $('cover').offsetWidth >= b.left && px * $('cover').offsetWidth <= b.right && py * $('cover').offsetHeight >= b.top && py * $('cover').offsetHeight <= b.bottom; });
  const n = under ? p.tiles.findIndex((t) => t.id === under.tile.id) : p.tiles.length; p.tiles.splice(n, 0, tile); if (!p.byHand) return true;
  findRoom(tile); const [X, Y] = GRID[way], free = (s) => !p.tiles.some((t) => t !== tile && t[way] && hits(s, t[way]));
  for (const [a, b] of [[8, 8], [6, 5], [4, 4]]) { const s = [Math.max(0, Math.min(X - a, Math.round(px * X - a / 2))), Math.max(0, Math.min(Y - b, Math.round(py * Y - b / 2))), a, b]; if (free(s)) { tile[way] = s; break; } }
  return true;
}
function findRoom(tile) { // the first free place, or half of the biggest tile's
  for (const w of ['land', 'port']) {
    const others = page().tiles.filter((t) => t !== tile && t[w]), [X, Y] = GRID[w];
    let spot;
    for (const [a, b] of [[8, 8], [6, 5], [4, 4]]) for (let y = 0; y + b <= Y && !spot; y++) for (let x = 0; x + a <= X && !spot; x++) if (!others.some((t) => hits([x, y, a, b], t[w]))) spot = [x, y, a, b];
    if (!spot) {
      const big = others.sort((a, b) => b[w][2] * b[w][3] - a[w][2] * a[w][3])[0]; if (!big) continue;
      const [x, y, a, b] = big[w], wide = a >= b, half = Math.max(1, Math.floor((wide ? a : b) / 2));
      big[w] = wide ? [x, y, a - half, b] : [x, y, a, b - half]; spot = wide ? [x + a - half, y, half, b] : [x, y + b - half, a, half];
    }
    tile[w] = spot;
  }
}

// ---- dragging, on a clear cover over the preview
const boxOf = (it) => { const r = it.el.getBoundingClientRect(); return { left: r.left, top: r.top, width: r.width, height: r.height }; };
/** Tiles of this page that got out of the way, as they do on the device. */
const unseen = () => items().filter((i) => i.el.hidden).map((i) => tileOf(i.tile.id));
window.looked = looked;
let away = '';
function looked() { const now = items().map((i) => +i.el.hidden).join(''); if (now === away) return; away = now; cover(); if (tab === 'page' || tab === 'tile') side(); }
const px = (b) => Object.fromEntries(Object.entries(b).map(([k, v]) => [k, `${v}px`]));
const box = (cls, b) => { const e = el(`div.${cls}`); Object.assign(e.style, px(b)); return e; };
function cover() {
  const it = items().find((i) => i.tile.id === (stackOf(picked)?.id ?? picked));
  const pick = it && !it.el.hidden ? box('pick', boxOf(it)) : null;
  if (pick) { // the corner everybody knows from windows. Its words are there until somebody has used it once
    pick.style.setProperty('--s', $('cover').offsetWidth / $('cover').getBoundingClientRect().width);
    const corner = (P.lap.svg('svg', { viewBox: '0 0 24 24', class: 'icon line', 'aria-hidden': 'true' }, P.lap.svg('path', { d: 'M8 8l8 8M7 13V7h6M17 11v6h-6' })));
    pick.append(el('i', { title: 'Drag to resize' }, document.importNode(corner, true)), localStorage.getItem('resized') ? '' : el('b', {}, 'Drag to resize'));
  }
  $('cover').replaceChildren(...(pick ? [pick] : []));
}
$('cover').onpointerdown = (e) => {
  const c = $('cover'), scale = c.getBoundingClientRect().width / c.offsetWidth, spot = (e) => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) / scale, (e.clientY - r.top) / scale]; };
  const under = ([x, y], not) => items().find((i) => { const b = boxOf(i); return !i.el.hidden && i.el !== not?.el && x >= b.left && x <= b.left + b.width && y >= b.top && y <= b.top + b.height; });
  const from = spot(e), growing = !!e.target.closest('.pick i, .pick b'), it = growing ? items().find((i) => i.tile.id === (stackOf(picked)?.id ?? picked)) : under(from);
  if (!it) { picked = null; tab = 'page'; side(); cover(); return; }
  if (!growing) { picked = it.tile.id; tab = 'tile'; side(); cover(); }
  const tile = tileOf(it.tile.id), b = boxOf(it), byHand = page().byHand, [X, Y] = GRID[way], cell = [c.offsetWidth / X, c.offsetHeight / Y];
  const start = copy(tile[way] ?? null), weight = tile.size ?? P.lap.kinds[tile.kind].weight, others = page().tiles.filter((t) => t !== tile);
  let moved = false, over = null;
  c.setPointerCapture(e.pointerId);
  c.onpointermove = (e) => {
    const [x, y] = spot(e), dx = x - from[0], dy = y - from[1];
    if (!moved && Math.hypot(dx, dy) < 6) return;
    moved = true;
    if (growing) localStorage.setItem('resized', 1);
    if (growing && byHand && start) {
      const [gx, gy] = [Math.round(dx / cell[0]), Math.round(dy / cell[1])];
      let next = [start[0], start[1], Math.min(X - start[0], Math.max(2, start[2] + gx)), Math.min(Y - start[1], Math.max(2, start[3] + gy))];
      for (const t of others) if (t[way] && hits(next, t[way])) { const o = t[way]; next = o[0] >= start[0] + start[2] ? [next[0], next[1], o[0] - next[0], next[3]] : [next[0], next[1], next[2], o[1] - next[1]]; }
      tile[way] = next; changed(false);
    } else if (growing) {
      tile.size = Math.round(Math.min(14, Math.max(.4, weight * Math.max(.05, 1 + dx / b.width) * Math.max(.05, 1 + dy / b.height))) * 10) / 10; changed(false);
    } else {
      over = under([x, y], it);
      $('cover').replaceChildren(...(over ? [box('over', boxOf(over))] : []), box('dragged', { ...b, left: b.left + dx, top: b.top + dy }));
    }
  };
  c.onpointerup = c.onpointercancel = (e) => {
    c.onpointermove = c.onpointerup = c.onpointercancel = null;
    if (!moved) return;
    if (!growing && byHand && start) {
      const [x, y] = spot(e), next = [Math.min(X - start[2], Math.max(0, start[0] + Math.round((x - from[0]) / cell[0]))), Math.min(Y - start[3], Math.max(0, start[1] + Math.round((y - from[1]) / cell[1]))), start[2], start[3]];
      if (!others.some((t) => t[way] && hits(next, t[way]))) tile[way] = next;
      else if (over) { const o = tileOf(over.tile.id); [tile[way], o[way]] = [o[way], start]; }
    } else if (!growing && over) {
      const list = page().tiles, a = list.indexOf(tile), z = list.findIndex((t) => t.id === over.tile.id);
      [list[a], list[z]] = [list[z], list[a]]; [tile.size, list[a].size] = [list[a].size ?? P.lap.kinds[list[a].kind].weight, weight]; // they swap places, so they swap sizes
    }
    changed(); cover();
  };
};

// ---- the side: gallery, tile, page, look
function add(kind, options, secret, name, spot) {
  const tile = { id: newId(), kind, options: options ?? {}, ...(secret && { secret, name }) }, stack = into && tileOf(into);
  if (spot) { if (!dropTile(tile, ...spot)) return; } else if (stack) (stack.tiles ??= []).push(tile);
  else { page().tiles.push(tile); if (page().byHand) findRoom(tile); }
  picked = tile.id; tab = 'tile'; changed(); side();
}
/** Every page of every set, for a tile to be copied to. */
const copyTo = () => Object.fromEntries(setIds().flatMap((s) => (settings.own[s] ?? settings.pages).map((p, n) => [`${s}/${n}`, `${setIds().length > 1 ? `${t(setName(s))}: ` : ''}${t(p.name || `Page ${n + 1}`)}${s === whose && n === at ? ` ${t('(this page)')}` : ''}`])));
const buttons = (...all) => el('div.buttons', {}, all);
const move = (list, from, to) => { if (to >= 0 && to < list.length) list.splice(to, 0, ...list.splice(from, 1)); };
/** A page as a small picture of its layout. */
function sketch(p) {
  const box = el('span.sketch', { ariaHidden: 'true' });
  for (const [t, x, y, a, b] of P.lapGlass.arrange(p.tiles.map((t) => [t, t.size ?? P.lap.kinds[t.kind]?.weight ?? 1]), 0, 0, 84, 54)) box.append(Object.assign(el('i'), { style: `left:${x + 1}px;top:${y + 1}px;width:${a - 2}px;height:${b - 2}px${t.look?.bare ? ';opacity:.35' : ''}` }));
  return box;
}
/** Every set looks its own way. The first one's look has an older place in the settings, and a set from before they had one follows it until something is changed. Where somebody is, the fonts they brought, the lock and the calls go for all. */
const ownLook = () => { if (whose && settings.looks[whose]) return settings.looks[whose]; const { place, fonts, lock, calls, ...rest } = settings.look; return { ...copy(rest), glass: settings.glass }; };
function look() {
  if (!whose) return firstLook(); const mine = ownLook(), own = () => (settings.looks[whose] = mine), all = ['place', 'fonts', 'lock', 'calls'];
  return new Proxy({ ...mine, ...Object.fromEntries(all.filter((k) => settings.look[k] != null).map((k) => [k, settings.look[k]])), glass: Math.round((mine.glass ?? .6) * 100) }, {
    set: (o, k, v) => { o[k] = v; all.includes(k) ? settings.look[k] = v : own()[k] = k === 'glass' ? v / 100 : v; return true; }, deleteProperty: (o, k) => { delete o[k]; if (k === 'glass') o[k] = 60; delete (all.includes(k) ? settings.look : own())[k]; return true; } });
}
/** The strength of the glass has its own place in the settings. */
const firstLook = () => new Proxy({ ...settings.look, glass: 60 }, { get: (o, k) => (k === 'glass' ? Math.round(settings.glass * 100) : settings.look[k]), set: (o, k, v) => { o[k] = v; if (k === 'glass') settings.glass = v / 100; else settings.look[k] = v; return true; }, deleteProperty: (o, k) => { if (k === 'glass') settings.glass = .6; else { delete o[k]; delete settings.look[k]; } return true; } });
/** Whole kinds of glass to start from, above its own settings. */
function glasses(all) {
  const now = look(), { LOOK, GLASS } = P.lap, is = (kind) => Object.keys(GLASS.Strong).every((k) => (now[k] ?? LOOK[k][0]) === (GLASS[kind][k] ?? LOOK[k][0]));
  const wear = (kind) => () => { for (const k of Object.keys(GLASS.Strong)) if (k in GLASS[kind]) now[k] = GLASS[kind][k]; else delete now[k]; changed(); side(); };
  all.find((e) => e.firstChild.textContent === t('Glass')).firstChild.after(el('div.chips', { role: 'group', ariaLabel: 'Kind of glass' }, Object.keys(GLASS).map((kind) => el('button', { type: 'button', ariaPressed: is(kind), onclick: wear(kind) }, kind)))); return all;
}
/** What was copied: a whole tile, or only the settings of one. Kept until the window closes, as it may hold passwords. */
let copied = null;
const SETTINGS = ['options', 'secret', 'look'];
const wear = (to, keys = SETTINGS) => { for (const k of keys) if (copied.tile[k]) to[k] = copy(copied.tile[k]); else delete to[k]; };
function paste() {
  const t = fresh(copied.tile), to = into && tileOf(into); delete t.land; delete t.port;
  if (to && t.kind !== 'stack') { if ((to.tiles?.length ?? 0) >= 12) return; (to.tiles ??= []).push(t); } else { page().tiles.push(t); if (page().byHand) findRoom(t); }
  picked = t.id; tab = 'tile'; changed(); side();
}
/** The tiles that all of the copied settings fit, in every set, with where they are. */
const kin = () => setIds().flatMap((s) => (settings.own[s] ?? settings.pages).flatMap((p, n) => tilesOf([p]).filter((t) => t.kind === copied.tile.kind && t.id !== copied.tile.id).map((t) => [t, `${setIds().length > 1 ? `${lapWords.t(setName(s))}, ` : ''}${lapWords.t(p.name || `Page ${n + 1}`)}: ${nameOf(t)}`])));
/** Says what was copied, and where it can be pasted. */
function clip() {
  if (!copied || tab === 'new') return null; const { tile, only } = copied, name = nameOf(tile), forget = el('button', { ariaLabel: 'Forget the copy', onclick: () => { copied = null; side(); } }, '✕');
  if (!only) return el('div.copied', {}, el('span.grow', {}, `“${name}” copied`), el('button.main', { onclick: paste }, 'Paste it here'), forget);
  const to = tab === 'tile' ? tileOf(picked) : null, other = to && to.id !== tile.id, same = other && to.kind === tile.kind, all = kin(), kind = P.lap.kinds[tile.kind]?.name ?? tile.kind;
  const put = (list, keys) => { list.forEach((t) => wear(t, keys)); copied.said = { on: picked, words: list.length > 1 ? `Pasted onto ${list.length} tiles` : 'Pasted' }; changed(); side(); };
  return el('div.copied', {}, el('span.grow', {}, `Settings of “${name}” copied`, el('small', { role: 'status' }, copied.said?.on === picked ? copied.said.words : other && !same ? `This is no “${kind}” tile, so only colours, letters and glass fit it.` : all.length ? '' : `There is no other “${kind}” tile yet. Add one, then paste them there.`)), forget,
    same ? el('button.main', { onclick: () => put([to]) }, 'Paste them here') : other ? el('button', { disabled: !Object.keys(tile.look ?? {}).length, title: tile.look ? '' : 'Nothing about its look was changed', onclick: () => put([to], ['look']) }, 'Paste its look here') : null,
    all.length ? field([null, { ...(all.length > 1 ? { all: `All of these ${all.length}` } : {}), ...Object.fromEntries(all.map(([t, where]) => [t.id, where])) }, `Paste them onto another “${kind}” tile`, { none: 'Choose a tile…' }], '', (id) => id && put(id === 'all' ? all.map(([t]) => t) : [tileOfAny(id)])) : null);
}
const tileOfAny = (id) => everyTile().find((t) => t.id === id);
/** Kinds that never write their name anywhere. */
const NAMELESS = ['music', 'watching', 'lyrics', 'title', 'onair', 'mic', 'spectrum', 'sleep', 'trackpad', 'numpad', 'stack', 'quote', 'pet', 'image', 'photos', 'radar', 'month'];
const FORMS = {
  add() {
    const list = el('div', { id: 'kinds' }), stack = into && tileOf(into);
    const fill = () => {
      const words = find.toLowerCase().split(/\s+/).filter(Boolean), groups = {};
      for (const [id, k] of Object.entries(P.lap.kinds)) for (const one of [{}, ...(k.more ?? [])]) {
        const it = { group: k.group, name: k.name, about: k.about, ...one, id };
        if (stack && id === 'stack') continue; if (!words.length && group && it.group !== group) continue;
        if (words.every((w) => `${it.name} ${it.about} ${it.group} ${k.find ?? ''} ${t(it.name)} ${t(it.about)} ${t(it.group)}`.toLowerCase().includes(w))) (groups[it.group] ??= []).push(it);
      }
      const parts = Object.entries(groups).flatMap(([g, all]) => [el('h3', {}, g), ...all.map((k) => {
        const put = (spot) => add(k.id, copy(one(k) || {}), k.secret && copy(k.secret), k.name, spot), here = has(page().tiles, k), there = pages().filter((p) => p !== page() && has(p.tiles, k)).length;
        let ghost; const drag = (e) => carry(e, (e) => { ghost ??= document.body.appendChild(el('div.ghost', {}, k.name)); ghost.style.transform = `translate(${e.clientX}px, ${e.clientY}px)`; }, (e) => { ghost?.remove(); if (e) put([e.clientX, e.clientY]); });
        return el('button', { onclick: () => put(), onpointerdown: (e) => stack || drag(e) }, el('span.row', {}, el('span.grow', {}, k.name), here ? el('i.mark', {}, 'On this page') : there ? el('i.mark', {}, there === 1 ? 'On 1 page' : `On ${there} pages`) : null), el('small', {}, k.about));
      })]);
      list.replaceChildren(...(parts.length ? parts : [el('small', {}, 'Nothing found. Try another word.')]));
    };
    const has = (tiles, k) => tiles.flatMap((t) => [t, ...(t.tiles ?? [])]).some((t) => t.kind === k.id && (k.secret ? t.name === k.name : Object.entries(one(k) ?? {}).every(([o, v]) => t.options?.[o] === v)));
    const groups = [...new Set(Object.values(P.lap.kinds).map((k) => k.group))], count = (g) => Object.values(P.lap.kinds).filter((k) => k.group === g).reduce((n, k) => n + 1 + (k.more?.length ?? 0), 0);
    const chips = el('div.chips', {}, ['', ...groups].map((g) => el('button', { type: 'button', ariaPressed: g === group, onclick: () => { group = g; find = ''; side(); } }, g || 'All', g ? ' ' : null, g ? el('small', {}, `${count(g)}`) : null)));
    const one = (k) => (P.lap.kinds[k.id].options === k.options ? null : k.options);
    fill();
    return [stack ? el('div.row', {}, el('small.grow', {}, `Adding to the stack “${nameOf(stack)}”`), el('button', { onclick: () => { picked = into; into = null; tab = 'tile'; side(); } }, 'Done')) : null,
      el('input', { type: 'search', placeholder: 'Find a tile', ariaLabel: 'Find a tile', value: find, oninput: (e) => { find = e.target.value; fill(); } }), chips, stack ? null : el('small', {}, 'Click one, or drag it to its place.'), list];
  },
  tile() {
    const tile = tileOf(picked); if (!tile) return [el('small', {}, 'Click a tile in the preview to change it.')];
    const kind = P.lap.kinds[tile.kind], stack = stackOf(tile.id), list = stack?.tiles ?? page().tiles, n = list.indexOf(tile); tile.options ??= {};
    const secret = { ...tile.secret }, look = { ...tile.look };
    const again = (done) => { if (Object.keys(secret).length) tile.secret = secret; else delete tile.secret; changed(done); if (done) side(); };
    const dressed = (done) => { if (Object.keys(look).length) tile.look = look; else delete tile.look; changed(done); if (done) side(); };
    return [stack ? el('button', { onclick: () => { picked = stack.id; side(); } }, `‹ ${nameOf(stack)}`) : null, unseen().includes(tile) ? el('p.state.wait', {}, 'It has nothing to show right now, so it is hidden here and on your device.') : null, el('h2', {}, kind ? nameOf({ ...tile, name: '' }) : tile.kind), kind ? null : el('small', {}, 'This version of LapControls doesn’t know this tile.'),
      field(['', 'text', 'Its name', { hint: nameOf({ ...tile, name: '' }) }], tile.name, (v) => { v ? tile.name = v : delete tile.name; changed(); }),
      NAMELESS.includes(tile.kind) ? null : field([true, 'switch', 'Show the name on the tile'], !tile.look?.quiet, (v) => { const { quiet, ...rest } = tile.look ?? {}; tile.look = v ? rest : { ...rest, quiet: true }; if (!Object.keys(tile.look).length) delete tile.look; changed(); side(); }),
      ...form(P.lap.OWN, look, {}, dressed),
      tile.kind === 'lyrics' && !settings.lyrics ? toggle('lyrics', ...ONLINE) : null,
      ...form(kind?.options, tile.options, secret, again),
      tile.kind === 'stack' ? el('div.field', {}, el('label', {}, 'Tiles in this stack'), el('div.list', {}, (tile.tiles ?? []).map((t, i) => el('div.row', {}, el('b.grow', {}, nameOf(t)), el('button', { ariaLabel: 'Earlier', disabled: !i, onclick: () => { move(tile.tiles, i, i - 1); changed(); side(); } }, '↑'), el('button', { onclick: () => { picked = t.id; side(); } }, 'Change')))),
        (tile.tiles?.length ?? 0) < 12 ? buttons(el('button', { onclick: () => { into = tile.id; tab = 'add'; side(); } }, 'Add a tile to it')) : null) : null,
      stack || page().byHand ? null : field([kind?.weight ?? 1, [.4, 14, .1], 'Size'], tile.size, (v, done) => { tile.size = v; changed(done); }),
      ((part) => { part.append(...form(P.lap.TILE, look, {}, dressed)); return part; })(fold('Look of this tile')),
      el('div.field', {}, el('label', {}, 'Copy'), buttons(el('button', { title: 'As it is, to paste on any page or set', onclick: () => { copied = { tile: copy(tile) }; side(); } }, 'The whole tile'), el('button', { title: 'To paste on another tile of the same kind', onclick: () => { copied = { tile: copy(tile), only: true }; side(); } }, 'Only its settings')), el('small', {}, 'Then paste it with the bar at the top.')),
      field([null, copyTo(), 'Put a copy on a page', { none: 'Choose a page…' }], '', (to) => { const [s, n] = to.split('/'); const t = fresh(tile); delete t.land; delete t.port; whose = s; at = +n; page().tiles.push(t); if (page().byHand) findRoom(t); changed(); turnTo(at); picked = t.id; tab = 'tile'; side(); }),
      buttons(el('button.bad', { onclick: () => { list.splice(n, 1); picked = stack?.id ?? null; tab = stack ? 'tile' : 'add'; changed(); side(); } }, 'Remove'))];
  },
  page() {
    const p = page(), all = pages(), set = (key) => (v) => { v ? p[key] = v : delete p[key]; changed(); };
    return [el('h2', {}, 'This page'), field(['', 'text', 'Name'], p.name, set('name')),
      unseen().length ? el('div.field', {}, el('label', {}, 'Hidden right now, with nothing to show'), buttons(...unseen().map((t) => el('button', { onclick: () => { picked = t.id; tab = 'tile'; side(); } }, nameOf(t))))) : null,
      field([false, 'switch', 'Place tiles by hand', { note: 'Normally the tiles share the whole screen by themselves, on every device. By hand, you decide where each one goes.' }], p.byHand, (v) => { if (v) handPlaces(); set('byHand')(v); }),
      field([false, 'switch', 'Hide this page'], p.hidden, set('hidden')),
      ...form(P.lap.PAGE, p, {}, changed),
      buttons(el('button', { disabled: !at, onclick: () => { move(all, at, at - 1); at--; changed(); } }, 'Move up'), el('button', { disabled: at === all.length - 1, onclick: () => { move(all, at, at + 1); at++; changed(); } }, 'Move down'),
        el('button', { onclick: () => { all.splice(at + 1, 0, { ...copy(p), name: `${p.name || 'Page'} 2`, tiles: p.tiles.map(fresh) }); changed(); turnTo(at + 1); } }, 'Copy it'),
        el('button', { disabled: !at, onclick: () => { move(all, at, 0); at = 0; changed(); } }, 'Make it the first page'),
        el('button', { onclick: () => { tab = 'new'; instead = true; side(); } }, 'Replace it…'),
        el('button', { title: 'For somebody else. Passwords and what keys do are left out.', onclick: () => ask({ do: 'export', name: p.name || 'Page', page: { ...copy(p), tiles: p.tiles.map(clean) } }) }, 'Save to a file'),
        el('button', { disabled: !p.tiles.length, onclick: () => { p.tiles = []; changed(); side(); } }, 'Empty it'),
        el('button.bad', { disabled: all.length < 2, onclick: () => { all.splice(at, 1); changed(); turnTo(at); } }, 'Remove')),
      ((part) => { part.append(field(['', 'text', 'Name of the set', { hint: setName() }], settings.names[whose], (v) => { v ? settings.names[whose] = v : delete settings.names[whose]; changed(); }), el('small', {}, 'All its pages together, with their own background and look. In Devices you choose which device shows which set. On the device, hold the dots at the bottom to change it, or make a key for it.'),
        whose ? buttons(el('button.bad', { onclick: () => { delete settings.own[whose]; delete settings.names[whose]; delete settings.looks[whose]; for (const d in settings.on) if (settings.on[d] === whose) delete settings.on[d]; changed(); openSet(''); } }, 'Remove this set')) : ''); return part; })(fold('This set'))];
  },
  look: () => [el('h2', {}, setIds().length > 1 ? `Every page of “${setName()}”` : 'Every page'), setIds().length > 1 ? el('small', {}, 'Each set has its own background, colours and glass.') : '', ...glasses(form(P.lap.LOOK, look(), {}, (done) => { changed(done); if (done) side(); }))],
  new() {
    const make = (...all) => { const n = instead ? at : at + 1; pages().splice(n, instead ? 1 : 0, ...all.map((p) => ({ ...p, tiles: p.tiles.map(fresh) }))); instead = false; changed(); turnTo(n); tab = all[0].tiles.length ? 'page' : 'add'; side(); };
    const file = el('input', { type: 'file', accept: '.json', hidden: true, onchange: async () => { try { const p = JSON.parse(await file.files[0].text()); const all = p.pages ?? [p]; if (!all.length || !all.every((p) => Array.isArray(p.tiles) && p.tiles.every((t) => typeof t.kind === 'string'))) throw 0;
      const sure = el('div.field', { role: 'alert' }, el('b', {}, 'This backup has keys that can run commands on your Mac, or passwords.'), el('small', {}, 'Open it only if you made it yourself.'), buttons(el('button.bad', { onclick: () => make(...all) }, 'It’s mine, open all of it'), el('button', { onclick: () => make(...all.map((p) => ({ ...p, tiles: p.tiles.map(clean) }))) }, 'Open without them')));
      JSON.stringify(all).includes('"secret"') ? file.after(sure) : make(...all.map((p) => ({ ...p, tiles: p.tiles.map(clean) }))); } catch { file.after(el('small', {}, 'This file isn’t a LapControls page.')); } } });
    return [el('h2', {}, instead ? `Instead of “${page().name || `Page ${at + 1}`}”` : 'A new page'), buttons(el('button.main', { onclick: () => make({ name: 'New page', tiles: [] }) }, 'Empty page'), el('button', { onclick: () => file.click() }, 'From a file…'), el('button', { title: 'Every page with everything in it, also what keys do. For yourself.', onclick: () => ask({ do: 'export', name: 'LapControls pages', page: { pages: pages() } }) }, 'Back up all pages')), file, el('h3', {}, 'Ready-made'),
      el('div', { id: 'kinds' }, P.lap.PAGES.map((p) => el('button.model', { onclick: () => make(copy(p)) }, sketch(p), el('span.grow', {}, p.name, el('small', {}, p.tiles.map(nameOf).join(', '))))))];
  },
};
/** Nothing private, and nothing a stranger could have slipped in, goes to or comes from a file. */
const clean = ({ secret, net, ...tile }) => ({ ...tile, ...(tile.tiles ? { tiles: tile.tiles.map(clean) } : {}) });
function side() {
  if (busy(side)) return;
  if (tab !== 'add') into = tab === 'tile' ? null : into;
  for (const b of $('tabs').children) b.ariaPressed = b.dataset.tab === tab;
  $('more').ariaCurrent = tab === 'new'; [...$('pages').children].forEach((b, n) => { b.ariaSelected = tab !== 'new' && n === at; }); refill($('form'), `${tab}${picked}`, FORMS[tab]()); $('clip').replaceChildren(...[clip()].filter(Boolean));
}
$('tabs').onclick = (e) => { if (e.target.dataset.tab) { tab = e.target.dataset.tab; into = null; side(); } };
