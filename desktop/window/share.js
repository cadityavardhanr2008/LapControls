'use strict';
// A whole set as a file: to give away, and to open one from somebody else. The same sieve is used both ways. What somebody
// keeps private never gets into a file, and what a stranger could have slipped into one never gets out of it.
const PHOTO = /^data:image\/(jpeg|png|webp);base64,[\w+/=]+$/, PROGRAM = /^\/(System\/)?Applications\/([^/]+\/)?[^/]+\.app$/;
const HARMLESS = ['media', 'volume', 'mic', 'sleep', 'bright', 'look', 'quiet', 'window', 'wait', 'night', 'page'];
/** What a key does goes along only if nothing bad can come of it. The rest stays empty, for its new owner to fill in. */
function harmless(s) {
  if (HARMLESS.includes(s?.do)) return Object.fromEntries(Object.entries(s).filter(([, v]) => typeof v === 'number' || (typeof v === 'string' && v.length < 40)));
  if (['open', 'quit'].includes(s?.do) && PROGRAM.test(s.app)) return { do: s.do, app: s.app };
  if (s?.do === 'press' && /^(?=.*[+])[\w+]{3,40}$/.test(s.keys)) return { do: 'press', keys: s.keys }; // one shortcut, never typing
}
const list = (all, one, most = 60) => (Array.isArray(all) ? all.slice(0, most).map(one).filter(Boolean) : []);
const words = (v, most = 80) => (typeof v === 'string' ? v.slice(0, most) : '');
const key = (k, deep = 0) => k && {
  title: words(k.title), kind: ['switch', 'hold', 'slide', 'cycle', 'folder'].includes(k.kind) ? k.kind : 'tap', icon: words(k.icon, 40), color: hue(k.color) ? k.color : '', twice: k.twice === true,
  ...Object.fromEntries(['steps', 'off', 'long', 'second'].map((part) => [part, list(k[part], harmless, 20)])), keys: deep < 3 ? list(k.keys, (k) => key(k, deep + 1)) : [],
};
const hue = (v) => /^#[0-9a-f]{3,8}$/i.test(v);
/** Goes through options by what they are. `typed` hears of everything somebody wrote, and says whether it may stay. */
function sieve(options, open, typed) {
  const out = {};
  for (const [k, [, type, , more]] of Object.entries(options)) {
    const v = open?.[k]; if (v == null || more?.secret) continue;
    const plain = Array.isArray(type) ? typeof v === 'number' && v >= type[0] && v <= type[1] : typeof type === 'object' ? (more?.many ? Array.isArray(v) && v.every((x) => Object.hasOwn(type, x)) : Object.hasOwn(type, v))
      : type === 'switch' ? typeof v === 'boolean' : type === 'color' ? v === '' || hue(v) : type === 'time' ? /^\d\d:\d\d$/.test(v) : type === 'icon' || type === 'zone' ? /^[\w/+ -]{0,60}$/.test(v) : type === 'font' ? typeof v === 'string' && v.length < 2000 && !v.startsWith('own-') : null;
    if (type === 'font' && plain) out[k] = v.startsWith('shuffle:') ? `shuffle:${v.slice(8).split('|').filter((f) => !f.startsWith('own-')).join('|')}` : v;
    else if (plain) out[k] = v;
    else if (plain === null && !['password', 'picture', 'place'].includes(type) && JSON.stringify(v).length < 20000 && typed(v)) out[k] = copy(v);
  }
  return out;
}
const spot = (v) => Array.isArray(v) && v.length === 4 && v.every((n) => Number.isInteger(n) && n >= 0 && n <= 24);
function piece(tile, typed) {
  const kind = Object.hasOwn(P.lap.kinds, tile?.kind) && P.lap.kinds[tile.kind], stack = tile?.kind === 'stack' && Array.isArray(tile.tiles); if (!kind && !stack) return null;
  return { kind: tile.kind, options: sieve(kind.options ?? {}, tile.options, typed), look: sieve({ ...P.lap.TILE, ...P.lap.OWN }, tile.look, typed), ...(tile.name && { name: words(tile.name) }), ...(tile.size >= .4 && tile.size <= 14 && { size: +tile.size }),
    ...(spot(tile.land) && { land: tile.land }), ...(spot(tile.port) && { port: tile.port }), ...(tile.kind === 'keys' && tile.secret?.keys && { secret: { keys: list(tile.secret.keys, (k) => key(k)) } }), ...(stack && { tiles: list(tile.tiles, (t) => (t?.kind === 'stack' ? null : piece(t, typed)), 12) }) };
}
/** `pictures` holds the ones that go along. A background whose picture stays behind is the usual one again. */
function sift({ name, look, pages, pictures = {} }, typed) {
  const kept = {}, dress = (options, open) => { const o = sieve(options, open, typed), id = `${open?.picture ?? ''}`; if (Object.hasOwn(pictures, id) && PHOTO.test(pictures[id])) { o.picture = id; kept[id] = pictures[id]; } else if (o.scene === 'picture') delete o.scene; return o; };
  const { fonts, lock, calls, glass, ...LOOK } = P.lap.LOOK; // those go for all sets of somebody
  return { name: words(name) || 'A shared set', look: { ...dress(LOOK, look), glass: look?.glass >= 0 && look.glass <= 1 ? look.glass : .6 }, pictures: kept,
    pages: list(pages, (p) => p && { name: words(p.name), ...dress(P.lap.PAGE, p), ...Object.fromEntries(['byHand', 'hidden'].filter((k) => p[k] === true).map((k) => [k, true])), tiles: list(p.tiles, (t) => piece(t, typed)) }, 40) };
}

const give = { typed: false, photo: false }, got = { name: '', typed: true };
const photos = {}; // the pictures behind the pages, as the Mac app tells them
function giveAway() {
  const pages = settings.own[whose] ?? settings.pages;
  ask({ do: 'export', name: `LapControls preset ${setName()}`, page: { lapcontrols: 'preset', ...sift({ name: setName(), look: ownLook(), pages, pictures: give.photo ? photos : {} }, () => give.typed) } });
}
/** Takes a file in, or says why not. Nothing changes until it is added. */
async function takeIn(file) {
  delete got.set; got.said = '';
  try {
    if (!file || file.size > 3e7) throw 0; const all = JSON.parse(await file.text()), written = [];
    const set = sift({ ...all, name: all.name || file.name?.replace(/\.json$/i, ''), pages: all.pages ?? [all] }, (v) => written.push(...[v].flat(3).map((x) => (typeof x === 'object' ? x?.url || x?.name : x)).filter(Boolean)));
    if (!set.pages.some((p) => p.tiles.length)) throw 0; Object.assign(got, { set, raw: all, written: [...new Set(written.map(String))], name: set.name, typed: true });
  } catch { got.said = 'This file isn’t a LapControls preset.'; }
  section = 'share'; showSection();
}
function addIt() {
  const { look, pages, pictures } = got.typed ? got.set : sift({ ...got.raw, pages: got.raw.pages ?? [got.raw] }, () => false), now = Date.now(), ids = Object.keys(pictures);
  const renamed = (o) => { if (o.picture) o.picture = `${now + ids.indexOf(o.picture)}`; }; ids.forEach((id, n) => { photos[now + n] = pictures[id]; ask({ do: 'keep', id: `:picture-${now + n}`, value: pictures[id] }); }); [look, ...pages].forEach(renamed);
  const name = got.name.trim() || got.set.name; delete got.set; tab = 'page'; newSet(pages, name, look);
}
function sharing() {
  const pages = settings.own[whose] ?? settings.pages, pick = el('input', { type: 'file', accept: '.json', hidden: true, onchange: () => takeIn(pick.files[0]) }), set = got.set;
  const written = []; sift({ pages, look: ownLook() }, (v) => written.push(v)); const photo = [ownLook(), ...pages].some((o) => o.scene === 'picture' && photos[o.picture]);
  const small = (pages) => el('div', { className: 'shared' }, pages.map((p, n) => el('span', {}, sketch(p), el('small', {}, p.name || `Page ${n + 1}`))));
  return [
    el('section', {}, el('h2', {}, 'Share a set'), el('small', {}, 'Makes one file of all its pages, with their tiles, sizes, colours, glass and fonts. Send it to anybody who has LapControls.'),
      setIds().length > 1 ? field(['', Object.fromEntries(setIds().map((s) => [s || ':', setName(s)])), 'Which set'], whose || ':', (v) => { whose = v === ':' ? '' : v; at = 0; showSection(); }) : null, small(pages),
      el('div.list', {}, written.length ? field([false, 'switch', 'Also what I typed into tiles', { note: 'Notes, lists, web addresses, cities’ names, shares, feeds. Look through them first.' }], give.typed, (v) => { give.typed = v; }) : null,
        photo ? field([false, 'switch', 'Also my background picture', { note: 'Everybody who gets the file can see it.' }], give.photo, (v) => { give.photo = v; }) : null),
      el('div.buttons', {}, el('button.main', { onclick: giveAway }, 'Save as a file')),
      el('small', {}, 'It goes to your Downloads folder and nowhere else. Never in it: passwords, sign-ins, where you are, your devices, your own fonts, and commands or texts that keys send. The names of pages, tiles and keys are in it.')),
    el('section', {}, el('h2', {}, 'Open a shared set'), ...(set ? [
      field(['', 'text', 'Name'], got.name, (v) => { got.name = v; }), small(set.pages),
      got.written.length ? field([true, 'switch', 'With the texts and addresses in it', { note: 'Your Mac loads from these addresses. Switch this off if you don’t know who made it.' }], got.typed, (v) => { got.typed = v; }) : null,
      got.written.length ? el('details', {}, el('summary', {}, 'Show them'), el('ul', {}, got.written.slice(0, 200).map((v) => el('li', {}, v.slice(0, 300))))) : null,
      el('div.buttons', {}, el('button.main', { onclick: addIt }, 'Add it as a new set'), el('button', { onclick: () => { delete got.set; showSection(); } }, 'Don’t add it')), el('small', {}, 'Your own sets stay as they are. Keys that run commands or send text come empty.'),
    ] : [el('small', {}, 'Choose the file somebody sent you, drop it here, or copy it in Finder and press ⌘V. You see what is in it before anything changes.'),
      el('div.buttons', {}, el('button.main', { onclick: () => pick.click() }, 'Choose a file…')), got.said ? el('p.state.bad', { role: 'alert' }, got.said) : null, pick])),
  ];
}
for (const [name, from] of [['paste', 'clipboardData'], ['drop', 'dataTransfer']]) addEventListener(name, (e) => { const file = e[from]?.files[0]; if (section !== 'share' || !file) return; e.preventDefault(); takeIn(file); });
addEventListener('dragover', (e) => { if (section === 'share') e.preventDefault(); });
