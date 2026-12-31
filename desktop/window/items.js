'use strict';
// Lists of things that have a form of their own, such as the keys of a tile and the steps of a key, and the fields only they use.

/** Fills in what is not chosen yet, all the way down, so that the Mac app needs to know no defaults. */
function fill(options, open) {
  for (const [key, [at, kind, , more = {}]] of Object.entries(options)) {
    if (more.when && !more.when(open)) continue;
    open[key] ??= copy(at);
    if (kind === 'items') for (const it of open[key]) fillOne(more, it);
  }
}
/** What `it` is may depend on what was just filled in, so its options are asked for again. */
const fillOne = (more, it) => { fill(more.of(it), it); fill(more.of(it), it); return it; };

const unfolded = new WeakSet(); // which ones are open
/** A list of forms: each can be opened, moved, copied and removed. The side is drawn anew after every change, so nothing is drawn again here. */
function several(name, note, list, more, set) {
  const most = more.most ?? 40, add = (it) => { if (list.length >= most) return; const made = fillOne(more, it); unfolded.add(made); list.push(made); set(list, true); };
  const line = (it, n) => {
    const box = el('details.item', { open: unfolded.has(it) }), title = el('b.grow', {}, more.called(it));
    const tool = (say, sign, act, disabled) => el('button', { type: 'button', ariaLabel: `${t(say)}: ${t(more.called(it))}`, title: say, disabled: !!disabled, onclick: (e) => { e.preventDefault(); act(); set(list, true); } }, sign);
    const inside = () => (box.open && !box.querySelector('.inside') ? box.append(el('div.inside', {}, forms(more.of(it), it, (key, value, done) => {
      const fresh = more.of(it)[key][3]?.fresh; if (fresh && it[key] !== value) for (const k of Object.keys(it)) if (!fresh.includes?.(k)) delete it[k]; // something else altogether, but for what it names
      it[key] = value; fillOne(more, it); title.textContent = t(more.called(it)); set(list, done);
    }), more.extra?.(it))) : null);
    box.append(el('summary.row', {}, title, tool('Earlier', '↑', () => move(list, n, n - 1), !n), tool('Copy', '⧉', () => list.splice(n + 1, 0, copy(it)), list.length >= most), tool('Remove', '✕', () => list.splice(n, 1))));
    box.ontoggle = () => { box.open ? unfolded.add(it) : unfolded.delete(it); inside(); }; inside();
    return box;
  };
  return el('div.field', { role: 'group', ariaLabel: name }, el('label', {}, name), el('div.list', {}, list.map(line)), more.find ? finder(more.find, add) : null,
    el('div.buttons', {}, el('button', { type: 'button', disabled: list.length >= most, onclick: () => add({}) }, `Add a ${more.one}`)), note);
}
const forms = (options, open, set) => Object.entries(options).filter(([, o]) => !o[3]?.when || o[3].when(open)).map(([key, o]) => field(o, open[key], (value, done) => set(key, value, done), open));

/** Looks things up on the internet to add them to the list. */
function finder(how, add) {
  const found = el('div.list');
  const input = el('input', { type: 'search', placeholder: how.hint, ariaLabel: how.hint, onchange: async () => {
    const words = input.value.trim(); if (!words) return found.replaceChildren();
    found.replaceChildren(el('small', {}, 'Looking…'));
    try { const all = how.read(await request({ do: 'fetch', request: { url: how.url(words) } })); found.replaceChildren(...(all.length ? all.map(({ note, ...it }) => el('div.row', {}, el('div.grow', {}, el('b', {}, it.name), el('small', {}, note)), el('button', { type: 'button', onclick: () => add(it) }, 'Add'))) : [el('small', {}, 'Nothing was found.')])); } catch (e) { found.replaceChildren(el('small', {}, e.why ?? 'The search didn’t work.')); }
  } });
  return el('div.field', {}, input, el('small', {}, `Searches ${how.from}.`), found);
}

/** Keys are pressed, not written: ⌘ ⇧ S. What is Ctrl elsewhere is kept as cmd, which is the same key's work on a Mac, so that shared sets fit both. */
const MAC = lapWords.system === 'mac', SIGNS = { ...(MAC ? { cmd: '⌘', ctrl: '⌃', alt: '⌥', shift: '⇧', win: '⌘' } : { cmd: 'Ctrl', ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', win: lapWords.system === 'windows' ? 'Win' : 'Super', Meta: lapWords.system === 'windows' ? 'Win' : 'Super' }), ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓', Enter: '⏎', Backspace: '⌫', Escape: 'esc', Space: 'space', Tab: '⇥' };
const signs = (keys) => keys.split(' ').filter(Boolean).map((one) => one.split('+').map((k) => SIGNS[k] ?? k.replace(/^(Key|Digit)/, '')).join(MAC ? ' ' : '+')).join(t(', then '));
function combo(id, value, set) {
  let all = value ?? ''; const button = el('button.combo', { id, type: 'button' }), draw = () => { button.textContent = document.activeElement === button ? (all ? `${signs(all)} …` : t('Press the keys now…')) : signs(all) || t('Click, then press the keys'); };
  button.onfocus = button.onblur = draw;
  button.onkeydown = (e) => {
    e.preventDefault(); e.stopPropagation(); if (e.repeat || /^(Meta|Control|Alt|Shift|CapsLock|Fn)/.test(e.key) || !e.code) return;
    all = `${all} ${[e.ctrlKey && (MAC ? 'ctrl' : 'cmd'), e.altKey && 'alt', e.shiftKey && 'shift', e.metaKey && (MAC ? 'cmd' : 'win'), e.code].filter(Boolean).join('+')}`.trim(); draw(); set(all, false);
  };
  button.onclick = () => { button.focus(); draw(); }; // Safari's engine doesn't focus a button by itself
  button.addEventListener('blur', () => { if (all !== (value ?? '')) set(all, true); }); draw();
  return el('span.row', {}, button, el('button', { type: 'button', onclick: () => { all = ''; set('', true); draw(); } }, 'Clear'));
}

/** A small picture that is kept with the settings. */
function image(id, value, set) {
  const pick = el('input', { id, type: 'file', accept: 'image/*', onchange: async () => {
    const img = await createImageBitmap(pick.files[0]).catch(() => null); if (!img) return pick.after(el('small', {}, 'This picture can’t be read.'));
    const by = Math.min(1, 160 / Math.max(img.width, img.height)), c = el('canvas', { width: img.width * by, height: img.height * by }); c.getContext('2d').drawImage(img, 0, 0, c.width, c.height); set(c.toDataURL('image/webp', .85), true);
  } });
  return el('span.row', {}, value ? el('img.small', { src: value, alt: '' }) : null, pick, value ? el('button', { type: 'button', onclick: () => set('', true) }, 'Remove') : null);
}
