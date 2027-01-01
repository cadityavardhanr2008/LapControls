'use strict';
// The settings window. It works on a draft that only the preview shows. The devices get it when it is saved.
const ask = (m) => window.ipc.postMessage(JSON.stringify(m));
const copy = (v) => JSON.parse(JSON.stringify(v)), newId = () => Math.random().toString(36).slice(2, 10);
const P = $('preview').contentWindow; // the panel itself, so the preview is what the device shows
let settings, saved, live, info = { devices: [], media: { can: {} } }, section = 'tiles';
// `settings` is the draft, `saved` is it as text after the last step, and `live` is what the devices show
/** Every set of pages has a short id, and the first one the empty id. A device shows one of them. */
const setIds = () => ['', ...Object.keys(settings.own)], setName = (s = whose) => settings.names[s] || (s ? `Set ${s}` : 'Set 1'), setOf = (device) => { const s = settings.on[device] ?? settings.on['']; return settings.own[s] ? s : ''; };
const shownOn = (s = whose) => info.devices.filter((d) => d.state !== 'permission' && setOf(d.id) === s);
const undo = [], redo = [], tilesOf = (pages) => pages.flatMap((p) => p.tiles).flatMap((t) => [t, ...(t.tiles ?? [])]);
const everyTile = () => [...tilesOf(settings.pages), ...Object.values(settings.own).flatMap(tilesOf)];

/** What a tile asks the internet for, worked out here so that the Mac app needs to know nothing about any website. */
function prepare(tile) {
  const kind = P.lap.kinds[tile.kind];
  for (const [key, [, type, , more]] of Object.entries(kind?.options ?? {})) if (type === 'items') for (const it of (more.secret ? tile.secret : tile.options)?.[key] ?? []) fillOne(more, it);
  const net = kind?.net?.({ ...first(kind.options), ...tile.options }, tile.secret ?? {}, settings.accounts, settings.look);
  if (net) tile.net = { every: 60, ...net, get: [net.get ?? []].flat().map((g) => (typeof g === 'string' ? { url: g } : g)) }; else delete tile.net;
}
/** `done` is false while a slider still moves: then only the preview follows. */
function changed(done = true) {
  if (done) {
    everyTile().forEach(prepare);
    const now = JSON.stringify(settings);
    if (now !== saved) { remember(undo); redo.length = 0; saved = now; tell(); }
  }
  window.redraw?.(done);
}
/** Each step remembers where it was made, so that undoing it shows what comes back. */
const remember = (list, place = { section, whose, at, picked, tab }) => { list.push({ ...place, was: saved }); if (list.length > 100) list.shift(); };
function step(from, to) {
  const one = from.pop(); if (!one) return;
  remember(to, one); put(one.was); ({ section, whose, at, picked, tab } = one);
  if (tab === 'tile' && !everyTile().some((t) => t.id === picked)) { tab = 'page'; picked = null; }
  tell(); ask({ do: 'page', device: whose, value: at }); showSection(); if (section === 'tiles') side(); // its fields still held on to what was there before
}
const put = (text) => { settings = JSON.parse(text); saved = text; };

// ---- the draft and what the devices show
let known = new Map(); // the devices' tiles, as text
const learn = () => { known = new Map([...tilesOf(JSON.parse(live).pages), ...Object.values(JSON.parse(live).own).flatMap(tilesOf)].map((t) => [t.id, JSON.stringify(t)])); };
/** A tile that differs from the devices' goes by another name until it is saved, so that what it reads isn't mixed up with theirs. */
const trial = (t) => (known.get(t.id) === JSON.stringify(t) ? t : { ...t, id: `${t.id}~`, ...(t.tiles ? { tiles: t.tiles.map(trial) } : {}) });
const trials = (pages) => pages.map((p) => ({ ...p, tiles: p.tiles.map(trial) })), realId = (id) => id.replace(/~$/, '');
function tell() {
  ask({ do: 'draft', settings: saved === live ? null : { ...settings, pages: trials(settings.pages), own: Object.fromEntries(Object.entries(settings.own).map(([d, p]) => [d, trials(p)])) } }); bar();
}
/** The chosen language, for this window. The preview hears of it with its settings, and shares the words. */
/** A device with another build of the app than this one. It may draw the same pages differently. */
const behind = () => info.devices.find((d) => !d.fresh && ['missing', 'refused'].includes(d.state)) ?? info.devices.find((d) => d.old && ['connected', 'wifi'].includes(d.state));
function bar() {
  const same = saved === live; $('undo').disabled = !undo.length; $('redo').disabled = !redo.length; $('save').disabled = $('discard').disabled = same;
  $('bar').classList.toggle('open', !same); const late = same && behind(); $('update').hidden = !late || late.state === 'wifi'; $('update').onclick = () => ask({ do: 'install', id: late.id });
  $('bar').firstElementChild.textContent = late ? `${t(`${late.name} has another version of LapControls, so it may look different from the preview.`)}${late.state === 'wifi' ? ` ${t('Plug in its cable to update it, or scan the code under Devices.')}` : ''}` : t(same ? (!shownOn().length && known.size && info.devices.length ? `Everything is saved. Your devices show another set than “${setName()}”.` : 'Everything is saved. Your devices show this.') : 'Not saved yet. Only the preview shows your changes.');
}
function save() { document.activeElement?.blur(); if (saved === live) return bar(); live = saved; learn(); ask({ do: 'settings', settings }); bar(); window.redraw?.(true); }
function discard() { remember(undo); redo.length = 0; put(live); tell(); showSection(); if (section === 'tiles') side(); }
$('undo').onclick = () => step(undo, redo); $('redo').onclick = () => step(redo, undo); $('save').onclick = save; $('discard').onclick = discard;
addEventListener('input', (e) => { if (e.target.closest('.field')) $('save').disabled = $('discard').disabled = false; }); // a click on a grey button would not end the typing
addEventListener('keydown', (e) => {
  if (!(e.metaKey || e.ctrlKey)) return; const key = e.key.toLowerCase();
  if (key === 's') { e.preventDefault(); save(); }
  if ((key !== 'z' && key !== 'y') || e.target.matches('textarea, input:not([type=checkbox], [type=range], [type=color], [type=file])')) return; // in a field it is about the words
  e.preventDefault(); e.shiftKey || key === 'y' ? step(redo, undo) : step(undo, redo);
});

// ---- sections
const row = (name, note, ...right) => el('div.row', {}, el('div.grow', {}, el('b', {}, name), note ? el('small', {}, note) : null), right);
const toggle = (key, name, note) => field([false, 'switch', name, { note }], settings[key], (v) => { settings[key] = v; changed(); });
const ONLINE = ['Find lyrics online', 'Sends the song’s title, artist, album and length to lrclib.net, and nothing about you. Videos without an album are never sent.'];
const STATES = {
  permission: ['Unlock it and allow USB debugging'], connecting: ['Opening LapControls on it', 'open', 'Try again'], connected: ['Connected by cable'], wifi: ['Connected over Wi-Fi', 'forget', 'Forget'], away: ['Not connected', 'forget', 'Forget'],
  missing: ['It needs the latest LapControls app', 'install', 'Update it'], installing: ['Installing. Check the device in case it asks you to allow this'],
  refused: ['The install didn’t finish. Check the device’s screen, then try again', 'install', 'Try again'], problem: ['Couldn’t connect. Unplug the cable and plug it in again', 'open', 'Try again'],
};
/** An option of one of the connections. */
const account = (name, key, option) => field(option, settings.accounts[name]?.[key], (v) => {
  const all = (settings.accounts[name] ??= {}); v === option[0] ? delete all[key] : all[key] = v; if (!Object.keys(all).length) delete settings.accounts[name]; changed(); showSection();
});
const BACK = 'http://127.0.0.1:8797/spotify';
/** Never a grey button here: a click on one doesn't end the typing, so a pasted ID would not even be kept. */
function spotify() {
  document.activeElement?.blur();
  const app = (settings.accounts.spotify?.app ?? '').trim(), turn = spotify.turn = (spotify.turn ?? 0) + 1, say = (words) => { if (turn === spotify.turn) { spotify.said = words; if (section === 'connections') showSection(); } };
  if (!/^[0-9a-f]{32}$/i.test(app)) return say(app ? 'That isn’t a client ID. It has 32 letters and digits, and it is on your app’s page at Spotify.' : 'Paste the client ID into the field first.');
  say('Go on in your browser. If Spotify shows an error there, check the redirect URI and the client ID, then press Sign in again.'); request({ do: 'spotify', app }).then(() => say(''), (e) => say(e.why));
}
spotify.said = '';
/** How a connection is doing, in words. It only begins once it is saved. */
function doing(name, set) {
  const is = info.links?.[name] ?? '', same = JSON.stringify(settings.accounts[name]) === JSON.stringify(JSON.parse(live).accounts[name]);
  const [cls, words] = !set ? ['', 'Not set up'] : !same ? ['.wait', 'Save to connect'] : is === 'on' ? ['.good', 'Connected'] : is ? ['.bad', is] : ['.wait', 'Connecting…'];
  return el(`p.state${cls}`, { role: 'status' }, words);
}
/** The code that a device without a cable scans. `invited.id` is the device it stands for. */
let invited = null;
function invite(device = '') { invited = { wait: true }; wireless(); showSection(); request({ do: 'invite', device }).then((v) => { invited = v; }, (e) => { invited = { why: e.why }; }).finally(() => { if (section === 'devices') showSection(); }); }
function scan() {
  const { id, name, address, why } = invited ?? {}, come = info.devices.find((d) => d.id === id && d.state === 'wifi');
  return el('section', {}, el('h2', {}, 'Connect a device without a cable'), !id ? el('small', {}, 'For any phone or tablet in the same Wi-Fi. An Android device opens the LapControls app, or gets it from here if it isn’t there yet. An iPhone or iPad shows your pages in Safari, because Apple allows apps only from its own store.')
    : come ? el('p.state.good', { role: 'status' }, `${come.name} is connected.`) : el('div.scan', {}, el('img', { src: qrPicture(name), alt: 'Code to scan', width: 196, height: 196 }), el('ol', {}, ['Open the camera on it and point it at this code. It has to be in the same Wi-Fi as this Mac.', 'Tap the link that appears.', 'On Android tap “Open LapControls”. If the app isn’t there yet, the page gets it and shows you how. On iPhone and iPad allow Safari to find devices on your network, if it asks.'].map((s) => el('li', {}, s)))),
    why ? el('p.state.bad', { role: 'alert' }, why) : null,
    id ? el('small', {}, 'On iPhone and iPad, to have it like an app without Safari’s bars: tap Share, then “Add to Home Screen”. For a screen that stays on, choose Never under Settings, Display & Brightness, Auto-Lock.') : null,
    el('div.buttons', {}, el(id ? 'button' : 'button.main', { disabled: !!invited?.wait, onclick: () => invite() }, id ? 'Add another one' : 'Show the code'), id ? el('button', { onclick: () => { invited = null; showSection(); } }, 'Done') : null),
    id && !come ? el('small', {}, 'Whoever scans this code can use your pages, so show it only to your own devices. The page and the app first come to the device unencrypted, so do this only in a Wi-Fi you trust, like the one at home. What is sent afterwards is encrypted.') : null,
    id && !come && address ? el('details', {}, el('summary', {}, 'It doesn’t open'), el('div.scan', {}, el('img', { src: qrPicture(address), alt: 'Another code to scan', width: 196, height: 196 }), el('small', {}, 'Some networks don’t know your Mac by its name. This code has its number instead, and works until that changes. If this one doesn’t open either, the Wi-Fi keeps its devices apart, as many do for guests.'))) : null);
}
const newKey = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(24)))).replace(/[+/=]/g, '');
const PRESSES = /"(kind|do)":"(screen|trackpad|numpad|typing|press|type|window|call|quiet)"|"press":true/; // what macOS asks a permission for
/** What the computer asks for before LapControls may do all it can: what for, and what to do when its question is there. */
const PERMITS = {
  press: ['Move the pointer and press keys', lapWords.on('For the trackpad, keys, calls and touching the screen. Switch LapControls on in the list that opens.', 'For the trackpad, keys and showing the screen. Agree to the question that comes up.')],
  bluetooth: ['Switch Bluetooth and connect headphones', 'Press Allow in the question that comes up.'],
  send: ['Lock, restart and shut down', 'macOS calls this “System Events”. Press Allow in the question that comes up.'],
  hear: ['Hear what plays', 'For the moving bars, the volume of each app and the equalizer. Nothing is recorded. Press Allow in the question that comes up.'],
  see: ['Show the screen on your device', 'Switch LapControls on in the list that opens. macOS then wants to start LapControls again: press “Quit & Reopen”.'],
};
/** The welcome: `doing` is the one being asked for now, `later` those that were passed over, `without` those that were missing when it was closed. One that gets lost after that brings it back. */
const setup = { doing: '', all: false, later: new Set(), without: null, get shut() { return !!this.without && lacks().every((id) => this.without.includes(id)); } }; try { setup.without = JSON.parse(localStorage.getItem('welcomed')); } catch { /* then it shows each time */ }
if (!Array.isArray(setup.without)) setup.without = null;
function without(ids) { setup.without = ids; try { localStorage.setItem('welcomed', JSON.stringify(ids)); } catch { /* it comes back next time */ } }
const lacks = () => (info.permits ?? []).filter(([, has]) => !has).map(([id]) => id);
function nextPermit() {
  setup.doing = lacks().find((id) => !setup.later.has(id)) ?? '';
  // the network comes last, so that its question doesn't lie over another one
  if (setup.doing) ask({ do: 'allow', id: setup.doing }); else if (setup.all) { setup.all = false; wireless(); } showSection();
}
function welcomed() { without(lacks()); setup.doing = ''; setup.all = false; showSection(); }
const line = (done, now, name, note, ...right) => el(`div.row${now ? '.now' : ''}`, {}, el('span.tick', { ariaHidden: 'true' }, done ? '✓' : ''), el('div.grow', {}, el('b', {}, name), el('small', {}, note)), done ? el('small', {}, 'Allowed') : right);
const permitLines = () => (info.permits ?? []).map(([id, has]) => line(has, id === setup.doing, ...(PERMITS[id] ?? [id, '']), id === setup.doing ? el('button', { onclick: () => { setup.later.add(id); nextPermit(); } }, 'Skip') : el('button', { onclick: () => { setup.doing = id; setup.later.delete(id); ask({ do: 'allow', id }); showSection(); } }, 'Allow')));
function welcome() {
  const left = lacks(), more = left.some((id) => !setup.later.has(id)); if (setup.shut || (!left.length && settings.wifi)) return null;
  return el('section.welcome', {}, el('h2', {}, left.length ? 'Allow everything once, then it just works' : 'Almost there'),
    el('p.soft', {}, lapWords.on('Press the button and answer your Mac’s questions, one after the other. It takes about a minute. Everything stays on your Mac, and you can take each one back in System Settings.', 'Press the button and answer what your computer asks. Everything stays on this computer.')),
    el('div.list', {}, permitLines(),
      line(settings.wifi, false, 'Reach your devices without a cable', 'Over your own Wi-Fi, encrypted. Your computer may ask about devices on your network: allow it.', el('button', { onclick: () => { wireless(); showSection(); } }, 'Switch on'))),
    el('div.buttons', {}, setup.doing ? el('small', { role: 'status' }, 'Waiting for your answer. The next one comes by itself.') : more || !settings.wifi ? el('button.main', { onclick: () => { setup.all = true; nextPermit(); } }, 'Set everything up') : null,
      el('button', { onclick: welcomed }, left.length ? 'Not now' : 'Done')));
}
/** Wi-Fi alone goes live at once: what else is not saved yet stays so. */
function wireless() {
  if (settings.wifi) return; const now = (text) => JSON.stringify({ ...JSON.parse(text), wifi: true }), same = saved === live;
  settings.wifi = true; saved = JSON.stringify(settings); live = same ? saved : now(live); for (const s of [...undo, ...redo]) s.was = now(s.was); ask({ do: 'settings', settings: JSON.parse(live) }); header();
}
/** What the tile for films needs from the browser on a Mac. Only the person can switch it on. */
const films = () => el('section', {}, el('h2', {}, 'Films and series in your browser'), el('p.soft', {}, 'For the tile “Watching” on the binge page: which episode is on, the time, next and previous, subtitles, and tapping an episode. Do it once for each browser you watch in.'),
  el('ol', {}, [['In the tile’s settings', 'switch on “Find episodes and details online”, “Find what is on in my browser” and “Move the video inside its page”.'],
    ['Play something', 'macOS asks whether LapControls may control the browser: press Allow. If you said no once, switch it on in System Settings, Privacy & Security, Automation, LapControls.'],
    ['In Safari', 'open Settings, Advanced, and switch on “Show features for web developers”. Then choose Develop, Developer Settings in the menu bar and switch on “Allow JavaScript from Apple Events”.'],
    ['In Chrome, Edge, Brave or Vivaldi', 'choose View, Developer in the menu bar and switch on “Allow JavaScript from Apple Events”.']].map(([where, what]) => el('li', {}, el('b', {}, where), ': ', what))),
  el('small', {}, 'While that switch is on, any program you let control the browser can act inside your pages, not only LapControls. LapControls uses it only in the tab with the video, and saves nothing.'));
const SECTIONS = {
  devices: ['Devices', () => [
    welcome(),
    everyTile().length && settings.look.place && info.devices.some((d) => ['connected', 'wifi', 'away'].includes(d.state)) ? null : el('section', {}, el('h2', {}, 'First steps'), el('div.list', {},
      row([info.devices.some((d) => ['connected', 'wifi', 'away'].includes(d.state)) ? '✓ ' : '', 'Connect your phone or tablet'], 'Scan the code below with it, or plug an Android device in with a USB cable.'),
      el('div.row', {}, el('div.grow', {}, el('b', {}, settings.look.place ? '✓ ' : '', 'Say where you are'), field([null, 'place', 'For the weather, the sun and prayer times'], settings.look.place, (p) => { settings.look.place = p; changed(); showSection(); }))),
      toggle('lyrics', ...ONLINE),
      row('Choose your pages', `There are ${P.lap?.PAGES.length ?? 'many'} ready-made ones to start from.`, el('button', { onclick: newPage }, 'Show them')))),
    el('section', {}, el('h2', {}, 'Your devices'), el('div.list', { id: 'devices' }, info.devices.length ? info.devices.map((d) => {
      const [say, action, name] = d.fresh && d.state === 'missing' ? ['LapControls isn’t on it yet. Install puts it there over the cable, and later keeps it up to date', 'install', 'Install'] : STATES[d.state] ?? [d.state];
      return row(d.name, say, setIds().length > 1 && d.state !== 'permission' ? el('select', { ariaLabel: `Set on ${d.name}`, style: 'width:auto', onchange: (e) => { settings.on[d.id] = e.target.value; changed(); } }, setIds().map((s) => el('option', { value: s, selected: s === setOf(d.id) }, setName(s)))) : null, d.id.startsWith('web-') && d.state === 'away' ? el('button', { onclick: () => invite(d.id) }, 'Show its code') : null, action ? el('button', { onclick: () => ask({ do: action, id: d.id }) }, name) : null);
    }) : el('small', {}, info.noAdb
      ? ['To talk to your device over the cable, your Mac needs a small free tool from Google (Android SDK Platform-Tools). Getting it means that you accept Google’s terms for it: developer.android.com/studio/terms', info.links?.adb ? el('p', { role: 'status' }, info.links.adb) : '', el('div.buttons', {}, el('button.main', { disabled: /^Getting/.test(info.links?.adb ?? ''), onclick: () => ask({ do: 'adb' }) }, 'Get it from Google'))]
      : 'Plug in your phone or tablet with a USB cable. LapControls puts its app on it, so there is nothing else to install.')),
      el('details', {}, el('summary', {}, 'My device doesn’t show up'), el('small', {}, 'Your device has to allow it once, under “USB debugging”:'), el('ol', {}, ['Open Settings on it, then About phone or About tablet.', 'Tap “Build number” seven times. If you can’t find it, search the settings for it. Some devices call it “OS version” or keep it under “Software information”.', 'Go back, open Developer options and switch on USB debugging. If there is a switch called “Install via USB”, switch that on too.', 'Plug in the cable and tap Allow on the device.'].map((s) => el('li', {}, s))))),
    scan(),
    (setup.shut || !info.permits?.some(([id]) => id === 'press')) && info.mayPress === false && everyTile().some((t) => PRESSES.test(JSON.stringify(t))) ? el('section', {}, el('h2', {}, 'One permission is missing'), row('Let your device work the pointer and the keyboard', lapWords.on('Allow opens the right list in System Settings. Switch LapControls on there. This line goes away once it works.', 'Your computer asks you once, right after you press Allow. This line goes away once it works.'), el('button', { onclick: () => ask({ do: 'allow' }) }, 'Allow'))) : null,
    el('section', {}, toggle('wifi', 'Connect over Wi-Fi', info.wifiProblem ? `Wi-Fi couldn’t start: ${info.wifiProblem}` : 'Your devices have to be in the same Wi-Fi. What is sent is encrypted.'),
      toggle('login', 'Open when I log in', 'LapControls then starts by itself, without this window, and your devices connect on their own.')),
  ]],
  music: ['Music', () => [
    el('section', {}, el('h2', {}, 'Playing on this Mac'), row(info.media.title || 'Nothing is playing', info.media.artist,
      el('button', { disabled: !info.media.can.play, onclick: () => ask({ do: 'act', action: { type: info.media.playing ? 'pause' : 'play' } }) }, info.media.playing ? 'Pause' : 'Play'),
      el('button', { disabled: !info.media.can.next, onclick: () => ask({ do: 'act', action: { type: 'next' } }) }, 'Next'))),
    el('section', {}, el('h2', {}, 'Lyrics'), toggle('lyrics', ...ONLINE),
      field(['', 'text', 'Your own lyrics', { hint: '~/Music/Lyrics', note: 'A folder with .lrc files, named “Artist - Title.lrc”. They come first.' }], settings.lyrics_folder, (v) => { settings.lyrics_folder = v; changed(); }),
      field(['', 'text', 'Another lyrics server', { hint: 'https://lrclib.net', note: 'For a server of your own that works like lrclib.net.' }], settings.lyrics_server, (v) => { settings.lyrics_server = v; changed(); })),
  ]],
  connections: ['Connections', () => {
    const { home = {}, mqtt = {}, hooks = {}, agents = {}, github = {} } = settings.accounts, port = hooks.port ?? 8799, at = `http://${hooks.network ? 'this-mac.local' : '127.0.0.1'}:${port}`;
    return [
      el('section', {}, el('h2', {}, 'Home Assistant'), doing('home', home.url && home.token), el('p.soft', {}, 'Lights, blinds, heating and sensors of your home, on tiles, keys and in rules.'),
        account('home', 'url', ['', 'text', 'Its address', { hint: 'http://homeassistant.local:8123' }]),
        account('home', 'token', ['', 'password', 'Its access token', { note: 'In Home Assistant, open your profile, then Security, and create a long-lived access token. It stays on this Mac.' }])),
      el('section', {}, el('h2', {}, 'MQTT'), doing('mqtt', mqtt.url), el('p.soft', {}, 'Values from sensors and small devices that talk through a broker, and messages back to them.'),
        account('mqtt', 'url', ['', 'text', 'Address of the broker', { hint: 'mqtt://192.168.1.10', note: 'Starts with mqtts:// if the broker is encrypted.' }]),
        account('mqtt', 'user', ['', 'text', 'Name, if it asks for one']), account('mqtt', 'password', ['', 'password', 'Password'])),
      el('section', {}, el('h2', {}, 'Webhooks'), hooks.on ? doing('hooks', true) : null,
        field([false, 'switch', 'Let other programs send values here', { note: 'A script, a website’s automation or another computer can then show a number on a tile, or a message on your device.' }], hooks.on, (v) => { settings.accounts.hooks = { ...hooks, key: hooks.key ?? newKey() }; if (v) settings.accounts.hooks.on = true; else delete settings.accounts.hooks.on; changed(); showSection(); }),
        ...(hooks.on ? [
          account('hooks', 'network', [false, 'switch', 'Also from other computers in your network', { note: 'This is not encrypted, so use it only in a network you trust.' }]),
          account('hooks', 'port', [8799, 'number', 'Port']),
          el('div.field', {}, el('label', {}, 'Key'), el('div.row', {}, el('code.grow', {}, hooks.key ?? ''), el('button', { title: 'The old one stops working', onclick: () => { settings.accounts.hooks = { ...hooks, key: newKey() }; changed(); showSection(); } }, 'New key')), el('small', {}, 'Whoever has this key can send values and messages to your devices. Nothing is accepted without it.')),
          el('details', {}, el('summary', {}, 'How to use it'), ...[['Set a value named “visitors”, for a tile', `curl -H "Authorization: Bearer ${hooks.key}" -d 42 ${at}/value/visitors`], ['Show a message and ring', `curl -H "Authorization: Bearer ${hooks.key}" -H "Content-Type: application/json" -d '{"text": "Dinner!", "ring": true}' ${at}/note`], ['Where no header can be sent, put the key into the address', `${at}/value/visitors?value=42&key=${hooks.key}`]].map(([say, code]) => el('div.field', {}, el('small', {}, say), el('code', {}, code))),
            hooks.network ? el('small', {}, 'Put this Mac’s own address in place of “this-mac.local”.') : null)] : [])),
      el('section', {}, el('h2', {}, 'Claude Code and Codex'), doing('agents', agents.on || agents.limits), el('p.soft', {}, 'Answer them from your device. The sessions and the tokens are shown without any of this.'),
        ...[['on', 'Allow and refuse from the device', 'When you save, LapControls adds itself to the hooks of Claude Code (~/.claude/settings.json) and Codex (~/.codex/hooks.json). It keeps a copy of the file from before, and takes itself out again when you switch this off. In Codex, type /hooks once and trust it.'], ['reply', 'Also tell them what to do next', 'Each time one has finished, it then waits for your next words until the time below is over.'], ['limits', 'Show how much of the Claude plan is used', 'Uses Claude Code’s status line. If you have one of your own, it stays, and this does nothing.']].filter(([key]) => key !== 'reply' || agents.on).map(([key, words, note]) => field([false, 'switch', words, { note }], agents[key], (v) => { const now = { ...agents, key: agents.key ?? newKey() }; if (v) now[key] = true; else delete now[key]; if (now.on || now.limits) settings.accounts.agents = now; else delete settings.accounts.agents; changed(); showSection(); })),
        agents.on ? account('agents', 'wait', [60, [10, 590, 10], 'Waits for you (seconds)', { note: 'After that it asks on the computer, as always.' }]) : null),
      el('section', {}, el('h2', {}, 'GitHub'), el('p.soft', {}, 'Reviews, issues, failed checks and your year, on GitHub tiles.'),
        account('github', 'token', ['', 'password', 'Your token', { note: 'At github.com, Settings, Developer settings, Personal access tokens. A token that may only read is enough, unless you want to run failed checks again. It stays on this Mac, and only github.com gets it.' }])),
      el('section', {}, el('h2', {}, 'OBS Studio'), doing('obs', everyTile().some((t) => t.kind === 'obs')), el('p.soft', {}, 'In OBS: Tools, WebSocket Server Settings, enable the server and show the password. It connects as soon as a page has an OBS tile.'),
        account('obs', 'password', ['', 'password', 'Password of its server']), account('obs', 'url', ['', 'text', 'Address', { hint: '127.0.0.1:4455', note: 'Only if OBS runs on another computer.' }])),
      el('section', {}, el('h2', {}, 'Spotify'), el(`p.state${info.links?.spotify === 'on' ? '.good' : ''}`, { role: 'status' }, info.links?.spotify === 'on' ? 'Signed in' : 'Not signed in'), el('p.soft', {}, 'Your playlists, the queue and search. The account that makes the app needs Spotify Premium. The music tile works without any of this.'),
        ...(info.links?.spotify === 'on' ? [el('div.buttons', {}, el('button', { onclick: () => ask({ do: 'spotify-out' }) }, 'Sign out'))] : [
          el('ol', {}, el('li', {}, 'Spotify wants everyone to make a free “app” of their own there, once. Open its page and sign in: ', el('button', { onclick: () => ask({ do: 'spotify-page' }) }, 'Open Spotify’s page')),
            el('li', {}, 'Give it any name and description. As its redirect URI, add exactly this, and tick “Web API”:', el('div.row', {}, el('code.grow', {}, BACK), el('button', { onclick: (e) => { const all = getSelection(); all.selectAllChildren(e.target.previousSibling); e.target.textContent = t(document.execCommand('copy') ? 'Copied' : 'Press ⌘C'); } }, 'Copy'))),
            el('li', {}, 'Save it there. In its settings, open User Management and add your own name and the email of your Spotify account.'),
            el('li', {}, 'Copy its client ID (not the client secret) into the field below, and press Sign in.')),
          account('spotify', 'app', ['', 'text', 'Its client ID', { hint: '32 letters and digits' }]),
          el('div.buttons', {}, el('button.main', { onclick: spotify }, 'Sign in'), el('small', { role: 'status' }, spotify.said))])),
    ];
  }],
  share: ['Share', () => sharing()],
  rules: ['Rules', () => {
    const { ready, ...more } = P.lap.RULES, failed = info.links?.rules;
    const extra = (rule) => { const said = el('small', { role: 'status' }); return el('div.buttons', {}, el('button', { type: 'button', onclick: () => { said.textContent = t('Doing its steps…'); request({ do: 'try', rule }).then(() => { said.textContent = t('All its steps worked.'); }, (e) => { said.textContent = t(e.why); }); } }, 'Try its steps now'), said); };
    const save = (all, done = true) => { settings.rules = all; changed(done); if (done) showSection(); }, all = settings.rules ?? [];
    return [
      el('section', {}, el('h2', {}, 'Rules'), el('p.soft', {}, 'Things that happen by themselves: when something becomes true, the steps are done.'), failed ? el('p.state.bad', { role: 'status' }, failed) : null, field([[], 'items', 'Your rules', { ...more, extra }], all, save)),
      el('section', {}, el('h2', {}, 'Ready-made'), el('div.list', {}, ready.map(({ about, ...rule }) => row(rule.name, about, el('button', { ariaLabel: `Add: ${rule.name}`, onclick: () => { const made = fillOne(more, copy(rule)); unfolded.add(made); save([...all, made]); } }, 'Add'))))),
    ];
  }],
  permissions: ['Permissions', () => [el('section.welcome', {}, el('h2', {}, 'What a connected device may do'),
    el('p.soft', {}, info.permits?.length ? lapWords.on('Your Mac asks for each of these once and then remembers it, for every phone and tablet you connect. You can take one back in System Settings, under Privacy & Security.', 'Your computer asks once. It counts for every phone and tablet you connect.') : 'This computer asks for nothing. A connected phone or tablet can use everything on your pages.'),
    el('div.list', {}, permitLines())),
    lapWords.system === 'mac' ? films() : el('section', {}, el('h2', {}, 'Films and series in your browser'), doing('browser', true), el('p.soft', {}, 'For the binge page: which film or episode plays on Netflix, YouTube and other such sites, and moving it. The add-on is LapControls’ own. It sees only sites for films and videos, and talks only to this computer.'),
      el('ol', {}, ['Press the button below. A folder with the add-on opens.', 'In Chrome, Edge, Brave or Vivaldi, open the page of extensions: write chrome://extensions into the address line.', 'Switch on “Developer mode” there, choose “Load unpacked” and pick the folder “Browser add-on”.', 'In the binge page’s tile, switch on “Find what is on in my browser” and “Move the video inside its page”.'].map((s) => el('li', {}, s))),
      el('small', {}, 'In Firefox, open about:debugging, “This Firefox”, “Load Temporary Add-on”, and pick manifest.json in the folder. Firefox forgets it when it closes.'),
      el('div.buttons', {}, el('button.main', { onclick: () => ask({ do: 'browser' }) }, 'Make the add-on')))]],
};
// ---- drawing anew, without taking away what somebody is using
let pressing = false; const waiting = new Set();
addEventListener('pointerdown', () => { pressing = true; }, true);
const released = () => setTimeout(() => { pressing = false; const all = [...waiting]; waiting.clear(); for (const draw of all) draw(); }, 0);
for (const e of ['click', 'pointercancel', 'pointerup']) addEventListener(e, released, true);
// the Mac's own menu of a drop-down keeps the release to itself: a choice, or a pointer that moves with nothing pressed, says it instead
addEventListener('change', released, true); addEventListener('pointermove', (e) => { if (pressing && !e.buttons) released(); }, true);
/** A field is left by pressing a button, and that button must still be there for the click. So drawing waits for it. */
const busy = (draw) => { if (pressing) waiting.add(draw); return pressing; };
/** New contents for a box, with the focus and the place it was scrolled to kept. */
function refill(box, name, all) {
  const y = box.dataset.tab === name ? box.scrollTop : 0, spots = () => [...box.querySelectorAll('input, select, textarea, button')], before = spots(), was = before.indexOf(document.activeElement);
  box.replaceChildren(...all.filter(Boolean)); if (was >= 0 && spots().length === before.length) spots()[was].focus({ preventScroll: true });
  box.dataset.tab = name; box.scrollTop = y;
}
function showSection() {
  $('sections').replaceChildren(...Object.entries(SECTIONS).map(([id, [name]]) => el('button', { ariaCurrent: id === section, onclick: () => { section = id; showSection(); } }, name)));
  $('plain').hidden = section === 'tiles'; $('editor').hidden = $('side').hidden = section !== 'tiles'; header();
  section === 'tiles' ? window.redraw?.(true) : plain();
}
function plain() { if (section !== 'tiles' && !busy(plain)) refill($('plain'), section, SECTIONS[section][1]()); }
const typing = () => $('plain').contains(document.activeElement) && document.activeElement.matches('input:not([type=checkbox]), textarea, select');

// ---- from the Mac app
let drawn;
const met = new Set(); // devices that LapControls was offered to
/** A device was changed to another set, on the device itself. That is no change of this window, and nothing here may take it back. */
function showing(on) {
  const words = (o) => JSON.stringify(Object.entries(o).sort()), before = JSON.parse(live); if (words(on) === words(before.on ?? {})) return;
  const same = saved === live, now = (text) => JSON.stringify({ ...JSON.parse(text), on }); settings.on = { ...on }; saved = JSON.stringify(settings); live = same ? saved : now(live);
  for (const s of [...undo, ...redo]) s.was = now(s.was); header();
}
window.show = (now) => {
  info = now;
  if (!settings) { settings = { names: {}, on: {}, looks: {}, ...copy(now.settings) }; live = saved = JSON.stringify(settings); if (!setup.shut && lacks().length) section = 'devices'; start(); return; }
  if (info.permits && setup.without?.some((id) => !lacks().includes(id))) without(setup.without.filter((id) => lacks().includes(id)));
  if (setup.doing && !lacks().includes(setup.doing)) nextPermit(); else if (!setup.shut && lacks().length && drawn == null) section = 'devices';
  showing(now.settings.on ?? {});
  if (now.devices.some((d) => d.fresh && d.state === 'missing' && !met.has(d.id))) { now.devices.forEach((d) => met.add(d.id)); section = 'devices'; showSection(); }
  const key = JSON.stringify([now.devices, now.noAdb, now.wifiProblem, now.links, now.mayPress, now.permits, ...(section === 'tiles' ? [] : [now.media.title, now.media.playing, now.media.can])]);
  if (key !== drawn) { drawn = key; header(); if (!typing()) plain(); }
};
const answers = new Map(); let asked = 0;
/** Asks the Mac app for something and waits for the answer. */
const request = (m) => new Promise((yes, no) => { const id = ++asked; answers.set(id, (a) => { answers.delete(id); a.done ? yes(a.value) : no({ why: a.why }); }); ask(m.do === 'act' ? { ...m, action: { ...m.action, id } } : { ...m, id }); });
/** Everything the Mac tells a panel arrives here for the preview too. Its settings come from this window, though. */
window.heard = ({ config, ...rest }) => { for (const [id, v] of Object.entries(rest.kept ?? {})) if (id.startsWith(':picture-')) photos[id.slice(9)] = v; if ('answer' in rest) answers.get(rest.answer)?.(rest); else window.feed?.(rest.kept ? { ...rest, kept: Object.fromEntries(Object.entries(rest.kept).flatMap(([id, v]) => [[id, v], [`${id}~`, v]])) } : rest); if (section === 'tiles') window.looked?.(); };
ask({ do: 'state' });
