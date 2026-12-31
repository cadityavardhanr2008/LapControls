'use strict';
// Turns a list of options into a form. An option is [what it is at first, its kind, its name, more].
const $ = (id) => document.getElementById(id), { t } = window.lapWords;
/** el('div.row', { onclick }, 'words', another). */
function el(what, props, ...inside) {
  const [tag, ...classes] = what.split('.'), e = document.createElement(tag || 'div');
  if (classes.length) e.className = classes.join(' ');
  for (let [k, v] of Object.entries(props ?? {})) { if (['title', 'placeholder', 'ariaLabel'].includes(k)) v = t(v); k.startsWith('on') || (k in e && k !== 'list') ? e[k] = v : e.setAttribute(k, v); }
  e.append(...inside.flat().filter((x) => x != null).map((x) => (typeof x === 'string' ? t(x) : x))); return e;
}
for (const e of document.querySelectorAll('[title], option')) if (e.title) e.title = t(e.title); else if (!e.children.length) e.textContent = t(e.textContent);
let fields = 0, trying = {}; // which list of fonts is open, so that several can be tried one after the other

/** One option. `set(value, done)` hears of every change; `done` is false while a slider still moves. */
function field([first, kind, name, more = {}], value, set, all) {
  value ??= first;
  const id = `f${++fields}`, note = more.note ? el('small', {}, more.note) : null, label = el('label', { htmlFor: id }, name);
  const wide = (input) => el('div.field', {}, label, input, note);
  if (typeof kind === 'function') kind = kind(all) ?? {};
  if (kind === 'items') return several(name, note, value === first ? copy(first) : value, more, set); // changed in place, so that it stays open
  if (kind === 'combo') return wide(combo(id, value, set));
  if (kind === 'image') return wide(image(id, value, set));
  if (Array.isArray(kind)) {
    const [min, max, step = 1] = kind;
    if ((max - min) / step > 300) return wide(el('input', { id, type: 'number', min, max, step, value, onchange: (e) => set(Math.min(max, Math.max(min, +e.target.value || 0)), true) }));
    const shown = el('output', {}, `${value}`);
    label.append(' ', shown); shown.className = 'soft';
    const input = el('input', { id, type: 'range', min, max, step });
    input.value = value; input.oninput = () => { shown.textContent = input.value; set(+input.value, false); }; input.onchange = () => set(+input.value, true);
    return wide(input);
  }
  if (typeof kind === 'object') {
    if (more.many) { // several of them, in the order they were ticked
      const now = Array.isArray(value) ? value : [];
      const boxes = Object.entries(kind).map(([v, words]) => el('div.row', {}, el('label.grow', { htmlFor: `${id}-${v}` }, words), el('input', { id: `${id}-${v}`, type: 'checkbox', checked: now.includes(v), onchange: (e) => set(e.target.checked ? [...now, v] : now.filter((x) => x !== v), true) })));
      return el('div.field', { role: 'group', ariaLabel: name }, el('label', {}, name), el('div.list', {}, boxes), note);
    }
    const input = el('select', { id }, Object.entries(kind).map(([v, words]) => el('option', { value: v }, words)));
    if (!(value in kind) && first && first in kind) value = first; // a choice that is gone
    if (!(value in kind)) input.prepend(el('option', { value }, value ? `${value}` : more.none ?? '–'));
    input.value = value; input.onchange = () => set(input.value, true);
    return wide(input);
  }
  if (kind === 'switch') return el('div.field', {}, el('div.row', {}, label, el('input', { id, type: 'checkbox', checked: !!value, onchange: (e) => set(e.target.checked, true) })), note);
  if (kind === 'lines') return wide(el('textarea', { id, value: value ?? '', placeholder: more.hint ?? '', spellcheck: false, onchange: (e) => set(e.target.value, true) }));
  if (kind === 'feeds') { // one address in a line, or all of them out of the file another feed reader wrote
    const pick = el('input', { type: 'file', accept: '.opml,.xml', onchange: async () => {
      const doc = new DOMParser().parseFromString(await pick.files[0].text(), 'text/xml'), found = [...doc.querySelectorAll('outline')].map((o) => o.getAttribute('xmlUrl')).filter((u) => /^https?:/.test(u ?? ''));
      found.length ? set([...new Set([...`${value ?? ''}`.split('\n').filter(Boolean), ...found])].join('\n'), true) : pick.after(el('small', {}, 'There are no feeds in this file.'));
    } });
    return wide(el('div', {}, el('textarea', { id, value: value ?? '', placeholder: more.hint ?? '', spellcheck: false, onchange: (e) => set(e.target.value, true) }), el('label', {}, 'Or take them from an OPML file ', pick)));
  }
  if (kind === 'color') return el('div.field', {}, el('div.row', {}, label, more.song ? el('button', { type: 'button', ariaPressed: value === 'var(--song)', onclick: () => set('var(--song)', true) }, 'Song’s cover') : null, el('input', { id, type: 'color', value: /^#/.test(value) ? value : '#7099c0', onchange: (e) => set(e.target.value, true) }), value ? el('button', { onclick: () => set('', true) }, 'Reset') : el('small', {}, more?.none ?? 'Automatic')), note);
  if (`${kind}`.startsWith('list:') && more.many) { // what is ticked but away now stays in the list
    const box = el('div.list'), now = Array.isArray(value) ? value : [];
    const fill = (all) => box.replaceChildren(...[...all, ...now.filter((v) => !all.some(([a]) => a === v)).map((v) => [v, 'Not connected now'])].map(([v, words], n) => el('div.row', {}, el('label.grow', { htmlFor: `${id}-${n}` }, words ?? v), el('input', { id: `${id}-${n}`, type: 'checkbox', checked: now.includes(v), onchange: (e) => set(e.target.checked ? [...now, v] : now.filter((x) => x !== v), true) }))));
    fill([]); listOf(kind.slice(5)).then(fill); return el('div.field', { role: 'group', ariaLabel: name }, el('label', {}, name), box, note);
  }
  if (`${kind}`.startsWith('list:')) {
    const input = el('select', { id, onchange: () => set(input.value, true) });
    const fill = (all) => { input.replaceChildren(el('option', { value: '' }, more.none ?? 'The first one'), ...[...(value && !all.some(([v]) => v === value) ? [[value]] : []), ...all].map(([v, words]) => el('option', { value: v }, words ?? v))); input.value = value; };
    fill([]); listOf(kind.slice(5)).then(fill); return wide(input);
  }
  if (kind === 'place') return place(id, label, note, value, set);
  if (kind === 'zone' || `${kind}`.startsWith('pick:')) { // written, with what is known to choose from
    const known = el('datalist', { id: `${id}l` }), offer = (all) => known.replaceChildren(...all.map(([v, words]) => el('option', { value: v }, words ?? '')));
    kind === 'zone' ? offer(Intl.supportedValuesOf('timeZone').map((z) => [z])) : listOf(kind.slice(5)).then(offer);
    return wide(el('span', {}, el('input', { id, value: value ?? '', placeholder: more.hint ?? '', autocomplete: 'off', spellcheck: false, list: `${id}l`, onchange: (e) => set(e.target.value.trim(), true) }), known));
  }
  if (kind === 'icon') {
    const button = (name) => { const b = el('button', { type: 'button', title: name || 'None', ariaPressed: value === name, onclick: () => set(name, true) }); if (name) { const i = P.lap.icon(name); b.append(document.importNode(i, true)); } else b.append('–'); return b; };
    return el('div.field', { role: 'group', ariaLabel: name }, el('label', {}, name), el('div.icons', {}, ['', ...Object.keys(P.lapIcons.line), ...Object.keys(P.lapIcons.fill)].map(button)), note);
  }
  if (kind === 'picture') { // made smaller here, and kept apart from the settings
    const pick = el('input', { id, type: 'file', accept: 'image/*', onchange: async () => {
      const img = await createImageBitmap(pick.files[0]).catch(() => null); if (!img) return pick.after(el('small', {}, 'This picture can’t be read.'));
      const by = Math.min(1, 1920 / Math.max(img.width, img.height)), c = el('canvas', { width: img.width * by, height: img.height * by }); c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
      const now = `${Date.now()}`; ask({ do: 'keep', id: `:picture-${now}`, value: c.toDataURL('image/jpeg', .82) }); set(now, true); // the one before stays for Undo, until nothing uses it
    } });
    return wide(pick);
  }
  if (kind === 'font') {
    const mine = settings.look.fonts ?? {}, { FONTS, FONT_KINDS, FAMILY } = P.lap, { shuffle, ...plain } = FONTS, names = { ...(first === '' && more.none ? { '': more.none } : {}), shuffle, 'shuffle:': 'Shuffle: only the fonts I choose', ...plain, ...Object.fromEntries(Object.entries(mine).map(([k, v]) => [`own-${k}`, v])) };
    const sorted = new Set(Object.values(FONT_KINDS).flat()), drawn = (f) => ({ style: sorted.has(f) ? `font-family: "${f}", system-ui` : FAMILY[f] ? `font-family: ${FAMILY[f]}` : '' });
    // while choosing, a click adds a font to the shuffle or takes it out
    const choosing = value.startsWith('shuffle:'), chosen = choosing ? value.slice(8).split('|').filter(Boolean) : [], way = (f) => f === '' || f.startsWith('shuffle'), is = choosing ? 'shuffle:' : value;
    const said = choosing ? `${t(names[is])}${chosen.length ? ` (${chosen.length})` : ''}` : names[value] ?? value;
    const next = (f) => (!choosing || way(f) ? f : `shuffle:${(chosen.includes(f) ? chosen.filter((c) => c !== f) : [...chosen, f]).join('|')}`);
    const one = (f) => el('button', { type: 'button', ariaPressed: is === f || chosen.includes(f), ...drawn(f), onclick: () => { trying.top = all.scrollTop; set(is === 'shuffle:' && is === f ? first : next(f), true); } }, choosing && !way(f) ? `${chosen.includes(f) ? '✓' : '+'} ${names[f]}` : names[f]);
    const all = el('div.fonts', {}, el('div', {}, Object.keys(names).filter((f) => !sorted.has(f)).map(one)), Object.entries(FONT_KINDS).map(([k, list]) => el('div', { role: 'group', ariaLabel: k }, el('small', {}, k), list.map(one))));
    const input = el('details.pick', { open: trying.name === name, ontoggle: () => { if (input.open) { trying.name === name ? all.scrollTop = trying.top : trying = { name, top: 0 }; } else if (trying.name === name) trying = {}; } }, el('summary', { id, ariaLabel: `${t(name)}: ${t(said)}`, ...drawn(value) }, said), all);
    const pick = el('input', { type: 'file', hidden: true, accept: '.ttf,.otf,.woff,.woff2', onchange: async () => {
      const file = pick.files[0], bytes = await file.arrayBuffer(), say = (words) => pick.after(el('small', { role: 'alert' }, words));
      if (bytes.byteLength > 8e6) return say('This font is larger than 8 MB.');
      if (!await new FontFace('trial', bytes).load().catch(() => null)) return say('This file isn’t a font that can be shown.');
      const now = `${Date.now()}`, read = new FileReader(); read.onload = () => { ask({ do: 'keep', id: `:font-${now}`, value: read.result }); settings.look.fonts = { ...mine, [now]: file.name.replace(/\.\w+$/, '') }; set(`own-${now}`, true); }; read.readAsDataURL(file);
    } });
    const own = value.startsWith('own-') && mine[value.slice(4)];
    return el('div.field', {}, label, input, el('div.buttons', {}, el('button', { onclick: () => pick.click() }, 'Upload…'), own ? el('button.bad', { title: 'Takes this font off the list', onclick: () => { delete settings.look.fonts[value.slice(4)]; set('', true); } }, 'Remove') : null), choosing ? el('small', {}, chosen.length ? 'Each song gets one of the fonts with a tick. A click takes one out or adds it. To stop, click “Shuffle: only the fonts I choose” again.' : 'Click the fonts in the list that should take turns. Until then, all of them do.') : null, pick, note);
  }
  const type = { password: 'password', date: 'datetime-local', number: 'number', time: 'time' }[kind] ?? 'text';
  return wide(el('input', { id, type, value: value ?? '', placeholder: more.hint ?? '', autocomplete: 'off', spellcheck: false, onchange: (e) => set(kind === 'number' ? +e.target.value : e.target.value.trim(), true) }));
}

/** Choices that only the Mac knows, such as its disks. */
const lists = {};
const listOf = (what) => (lists[what] ??= request({ do: 'list', what }).then((all) => { setTimeout(() => delete lists[what], 20000); return all; }, () => { delete lists[what]; return []; }));

/** A town, looked up by its name. The first one chosen is used by every tile that has no place of its own. */
function place(id, label, note, value, set) {
  const found = el('div.list'), pick = (p) => { settings.look.place ??= p; set(p, true); };
  const input = el('input', { id, value: value?.name ?? '', placeholder: settings.look.place?.name ?? 'Town', autocomplete: 'off', onchange: async () => {
    const name = input.value.trim(); if (!name) return set(null, true);
    found.replaceChildren(el('small', {}, 'Looking…'));
    try {
      const { results = [] } = await request({ do: 'fetch', request: { url: `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(name)}&count=6&language=en` } });
      found.replaceChildren(...(results.length ? results.map((r) => el('div.row', {}, el('div.grow', {}, el('b', {}, r.name), el('small', {}, [r.admin1, r.country].filter(Boolean).join(', '))), el('button', { onclick: () => pick({ name: r.name, lat: r.latitude, lon: r.longitude }) }, 'Choose'))) : [el('small', {}, 'No such town was found.')]));
    } catch (e) { found.replaceChildren(el('small', {}, e.why ?? 'The search didn’t work.')); }
  } });
  return el('div.field', {}, label, input, found, note);
}

/** All options of something. Those marked secret are kept in `secret`, which never leaves the Mac. A long list comes in parts that fold. */
function form(options, open, secret, changed) {
  const all = []; let part;
  for (const [key, o] of Object.entries(options ?? {})) {
    if (o[3]?.when && !o[3].when({ ...first(options), ...open, ...secret })) continue;
    if (o[3]?.part) all.push(part = fold(o[3].part));
    const place = o[3]?.secret ? secret : open, one = field(o, place[key], (value, done) => { JSON.stringify(value) === JSON.stringify(o[0]) ? delete place[key] : place[key] = value; changed(done); }, open);
    part ? part.append(one) : all.push(one);
  }
  return all;
}
const folds = new Set(['Background', 'Glass', 'The line being sung', 'Letters', 'When there are none', 'Cover and vinyl', 'The bars in the middle', 'The icons']); // the open ones
const fold = (name) => { const box = el('details.fold', { open: folds.has(name) }, el('summary', {}, name)); box.ontoggle = () => (box.open ? folds.add(name) : folds.delete(name)); return box; };
const first = (options) => Object.fromEntries(Object.entries(options ?? {}).map(([k, [v]]) => [k, v]));
