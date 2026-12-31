'use strict';
{
  const { kind, h, svg, t, text, icon, rows, circle, keys, hour, ring, ago, day, state, look, act, app, goTo } = lap;
  const today = () => lap.day();

  // ---- several tiles in one place
  kind('stack', {
    name: 'Stack', group: 'Everyday', weight: 2.8, about: 'Up to 12 tiles in one place. Swipe up or down, or let it turn by itself',
    options: { every: ['0', { 0: 'Only when swiped', 10: 'Every 10 seconds', 20: 'Every 20 seconds', 60: 'Every minute', 300: 'Every 5 minutes' }, 'Turn'], dots: [true, 'switch', 'Show which one is on'] },
    make(el, o, tile) {
      const inner = tile.inner, dots = h('div.pips', { 'aria-hidden': 'true' }); let at = 0, last = Date.now(), size, from;
      if (!inner.length) return { resize() { tile.none(t('Add tiles to this stack in the settings')); } };
      el.append(...inner.map((it) => it.el), ...(o.dots && inner.length > 1 ? [dots] : [])); dots.append(...inner.map(() => h('i')));
      const show = (to, down = true) => {
        const open = inner.map((it, i) => i).filter((i) => !inner[i].empty); if (!open.length) return tile.hide(true); tile.hide(false);
        const i = open.includes(to) ? to : open[0]; if (i !== at) last = Date.now(); at = i;
        inner.forEach((it, n) => { it.el.inert = n !== i; it.el.classList.toggle('gone', n !== i); it.el.style.setProperty('--from', n === i ? 0 : down ? '14%' : '-14%'); }); [...dots.children].forEach((d, n) => { d.className = n === i ? 'on' : ''; d.hidden = inner[n].empty; });
      };
      const step = (by) => { let i = at; do i = (i + by + inner.length) % inner.length; while (inner[i].empty && i !== at); show(i, by > 0); };
      el.addEventListener('pointerdown', (e) => { from = e.target.matches('input') ? null : [e.clientX, e.clientY]; }); el.addEventListener('pointercancel', () => { from = null; });
      el.addEventListener('pointerup', (e) => { if (!from) return; const [x, y] = [e.clientX - from[0], e.clientY - from[1]]; from = null; if (Math.abs(y) > 40 && Math.abs(y) > Math.abs(x) * 1.5) { last = Date.now() + 20000; step(y < 0 ? 1 : -1); } });
      show(0);
      return {
        /** Without a tile it only looks whether one came or went; with one, that one has news. */
        turn(it) { show(it ? inner.indexOf(it) : at); if (it) last = Date.now() + 30000; },
        resize(w, tall) { size = [w, tall]; for (const it of inner) it.part.resize?.(w, tall); },
        tick() { if (+o.every && Date.now() - last > o.every * 1000) { last = Date.now(); step(1); } },
      };
    },
  });
  kind('pages', {
    name: 'Page buttons', group: 'Everyday', weight: 1.8, look: 'flow', about: 'A button for each page, to jump there in one tap',
    make(el, o, tile) { el.append(tile.head()); const pad = keys(el); let shown; return { resize: pad.resize, tick() { const list = lapPanel.config.pages.map((page, n) => ({ id: n, page, title: page.name || `${t('Page')} ${n + 1}` })).filter(({ page }) => !page.hidden).map(({ id, page, title }) => ({ id, title, icon: page.icon || 'grid', on: id === lapPanel.pages[lapPanel.page]?.page.index, act: () => goTo(id) })), key = JSON.stringify(list); if (key !== shown) { shown = key; pad.draw(list); } } }; },
  });

  // ---- words
  kind('title', { name: 'Title', group: 'Everyday', weight: .7, look: 'flow', about: 'A line of large text, to give a page a heading', options: { words: ['LapControls', 'text', 'Text'] }, make(el, o) { el.classList.add('heading'); el.append(h('p', {}, o.words)); } });
  kind('note', {
    name: 'Note', group: 'Everyday', weight: 1.8, look: 'flow', about: 'A few words you want to keep seeing', options: { words: ['', 'lines', 'Text'], write: [false, 'switch', 'Write on the device too', { note: 'What is written there is kept on your Mac.' }] },
    make(el, o, tile) {
      if (!o.write) { el.classList.add('noted'); el.append(tile.head(), h('p.paper', {}, o.words || t('Write something in the settings'))); return {}; }
      const box = h('textarea.paper', { 'aria-label': tile.name, spellcheck: 'false', placeholder: t('Tap to write') }); let late; el.append(tile.head(), box);
      box.oninput = () => { clearTimeout(late); late = setTimeout(() => tile.keep(box.value), 700); };
      return { kept(k) { if (document.activeElement !== box) box.value = k ?? o.words; } };
    },
  });
  kind('checklist', {
    name: 'Checklist', group: 'Everyday', weight: 2.2, look: 'flow', about: 'Things to do, ticked with a tap. It can start fresh every day and count your streaks', find: 'todo habits',
    options: { items: ['Drink water\nStretch\nPlan tomorrow', 'lines', 'Things to do', { note: 'One on each line.' }], daily: [false, 'switch', 'Start fresh every day'], streak: [false, 'switch', 'Count days in a row', { when: (o) => o.daily }] },
    make(el, o, tile) {
      const count = h('span'); el.append(tile.head(count)); const draw = rows(el), items = o.items.split('\n').map((s) => s.trim()).filter(Boolean);
      // kept as { item: the last day it was ticked, or [that day, how many in a row] }
      const yesterday = () => { const d = new Date(); d.setDate(d.getDate() - 1); return day(d); };
      const show = () => {
        const k = tile.kept ?? {}, now = today(), before = yesterday(), is = (i) => (o.daily ? k[i]?.[0] === now : !!k[i]); text(count, `${items.filter(is).length} / ${items.length}`);
        draw(items.map((i) => { const on = is(i), days = [now, before].includes(k[i]?.[0]) ? k[i][1] : 0; return { title: i, icon: on ? 'check' : 'circle', dim: on, on, value: o.daily && o.streak && days > 1 ? `${days} ${t('days')}` : '', act: () => { const next = { ...tile.kept }; if (on) days > 1 ? next[i] = [before, days - 1] : delete next[i]; else next[i] = [now, k[i]?.[0] === before ? k[i][1] + 1 : 1]; tile.keep(next); } }; }));
      };
      return { kept: show, tick: show };
    },
  });
  kind('counter', {
    name: 'Counter', group: 'Everyday', weight: 1.4, look: 'flow', about: 'Counts whatever you like, up or down', options: { step: [1, [1, 1000], 'Step'], daily: [false, 'switch', 'Start from zero every day'] },
    make(el, o, tile) {
      const big = h('b'), now = () => (tile.kept && (!o.daily || tile.kept[1] === today()) ? tile.kept[0] : 0), add = (by) => () => tile.keep([now() + by, today()]); el.classList.add('counting');
      el.append(tile.head(), h('div.plusminus', {}, h('button.round', { 'aria-label': t('Less'), onclick: add(-o.step) }, icon('minus')), big, h('button.round', { 'aria-label': t('More'), onclick: add(o.step) }, icon('plus')))); const show = () => text(big, now());
      return { kept: show, tick: show };
    },
  });
  kind('water', {
    name: 'Water', group: 'Everyday', weight: 1.7, look: 'flow', about: 'How much you drank today, with a reminder', options: { goal: [2000, [500, 5000, 100], 'Goal in ml'], glass: [250, [50, 1000, 50], 'One tap adds (ml)'], remind: [0, [0, 240, 15], 'Remind after minutes', { note: '0 never reminds you.' }] },
    make(el, o, tile) {
      const big = h('b'), of = h('small'), turn = circle(el, h('p.big', {}, big, of)); el.prepend(tile.head()); let told = Date.now(); el.classList.add('sided');
      const now = () => (tile.kept?.day === today() ? tile.kept : { day: today(), ml: 0, at: 0 }), add = (ml) => () => { const k = now(); tile.keep({ day: k.day, ml: Math.max(0, k.ml + ml), at: Date.now() }); };
      el.append(h('div.presets', {}, h('button.round', { 'aria-label': t('Take one back'), onclick: add(-o.glass) }, icon('minus')), h('button.round.main', { 'aria-label': `${o.glass} ml`, onclick: add(o.glass) }, icon('cup'))));
      const show = () => { const k = now(); text(big, (k.ml / 1000).toFixed(k.ml % 100 ? 2 : 1)); text(of, t('of {1}', `${o.goal / 1000} L`)); turn(k.ml / o.goal); };
      return { kept: show, tick() { show(); const k = now(), since = Math.max(k.at, told); if (o.remind && k.ml < o.goal && Date.now() - since > o.remind * 60000) { told = Date.now(); ring('soft', 60); lap.toast(t('Time for a glass of water'), 8000); tile.news(); } } };
    },
  });
  const QUOTES = ['Well begun is half done — Aristotle', 'What we learn to do, we learn by doing — Aristotle', 'It does not matter how slowly you go as long as you do not stop — Confucius', 'He who has a why to live can bear almost any how — Friedrich Nietzsche', 'Fortune favours the bold — Virgil', 'The obstacle is the way — after Marcus Aurelius', 'Begin at once to live, and count each separate day as a separate life — Seneca', 'Simplicity is the ultimate sophistication — attributed to Leonardo da Vinci', 'No man ever steps in the same river twice — Heraclitus', 'Make haste slowly — Augustus', 'While we wait for life, life passes — Seneca', 'To improve is to change — Winston Churchill'];
  kind('quote', {
    name: 'Quote', group: 'Everyday', weight: 1.8, look: 'flow', about: 'A thought that changes now and then, from classics or your own list', options: { every: [60, [1, 1440], 'Change every (minutes)'], own: ['', 'lines', 'Your own', { note: 'One on each line: words — who said them.', hint: 'Stay curious — Me' }] },
    make(el, o) {
      const words = h('p'), who = h('small'), list = o.own.trim() ? o.own.split('\n').filter((s) => s.trim()) : QUOTES; let by = 0; el.classList.add('quoting'); el.append(h('button.plain', { 'aria-label': t('Another one'), onclick: () => { by++; show(); } }, words, who));
      const size = () => { if (el.clientHeight) lap.fit(words, el.clientWidth * .86, el.clientHeight - 40 - who.offsetHeight, Math.min(76, 16 + Math.sqrt(el.clientWidth * el.clientHeight) * .074) * lap.zoom(el)); };
      const show = () => { const [a, b = ''] = list[(Math.floor(Date.now() / 60000 / o.every) * 7 + by) % list.length].split(/\s+[—–-]\s+/); if (words.textContent === a && who.textContent === b) return; text(words, a); text(who, b); size(); };
      return { tick: show, resize: size };
    },
  });
  const BREATHS = { box: ['Box, 4-4-4-4', [['Breathe in', 4], ['Hold', 4], ['Breathe out', 4], ['Hold', 4]]], relax: ['Relax, 4-7-8', [['Breathe in', 4], ['Hold', 7], ['Breathe out', 8]]], calm: ['Calm, 5-5', [['Breathe in', 5], ['Breathe out', 5]]] };
  kind('breathe', {
    name: 'Breathe', group: 'Everyday', weight: 1.7, about: 'A circle to breathe along with', options: { way: ['box', Object.fromEntries(Object.entries(BREATHS).map(([k, [n]]) => [k, n])), 'Rhythm'] },
    make(el, o, tile) {
      const ball = h('i.ball'), words = h('b'), steps = BREATHS[o.way][1]; let from = 0, was; const go = h('button.plain', { onclick: () => { from = from ? 0 : Date.now(); was = null; show(); } }, ball, words); el.append(go);
      const show = () => {
        if (!from) { text(words, tile.title); ball.style.transform = ''; return; }
        let s = (Date.now() - from) / 1000 % steps.reduce((a, [, n]) => a + n, 0), i = 0; while (s >= steps[i][1]) s -= steps[i++][1]; const [say, long] = steps[i]; text(words, `${t(say)} ${Math.ceil(long - s)}`);
        if (was !== i) { was = i; if (say !== 'Hold') { ball.style.transition = `transform ${(long - s).toFixed(2)}s ease-in-out`; ball.style.transform = `scale(${say === 'Breathe in' ? 1 : .42})`; } }
      };
      return { tick: show };
    },
  });

  // ---- a companion that notices what is going on
  kind('pet', {
    name: 'Pet', group: 'Everyday', weight: 1.9, about: 'A small creature that dances to music, sweats when the Mac is busy and naps when it is quiet',
    options: { color: ['', 'color', 'Its colour'], nap: [10, [1, 120], 'Falls asleep after (minutes)'], sound: [false, 'switch', 'Makes sounds'] },
    make(el, o) {
      const eye = (x) => svg('g', { class: 'eye', transform: `translate(${x} 48)` }, svg('ellipse', { rx: 5, ry: 7.5 }), svg('circle', { cx: 1.5, cy: -2.5, r: 1.8, class: 'glint' })), mouth = svg('path', { class: 'mouth' }), mood = h('small');
      const body = svg('svg', { viewBox: '0 0 100 100', class: 'body', 'aria-hidden': 'true' }, svg('ellipse', { cx: 50, cy: 88, rx: 30, ry: 4, class: 'shadow' }), svg('g', { class: 'blob' }, svg('path', { d: 'M18 74C14 40 32 18 50 18S86 40 82 74C81 86 70 86 62 82 54 90 46 90 38 82 30 86 19 86 18 74z' }), eye(38), eye(62), mouth, svg('path', { class: 'sweat', d: 'M80 30c3 4 4 6 4 8a4 4 0 0 1-8 0c0-2 1-4 4-8z' })));
      const MOUTH = { happy: 'M42 60Q50 69 58 60', calm: 'M44 61Q50 65 56 61', busy: 'M43 64Q50 58 57 64', sleep: 'M47 62Q50 64 53 62', wow: 'M46 62a4 5 0 1 0 8 0 4 5 0 1 0-8 0' }, SAY = { happy: 'Dancing', calm: '', busy: 'Phew, hard at work', sleep: 'Zzz', wow: 'Hello!' };
      let tapped = 0, busy = 0, awake = Date.now(), was; if (o.color) el.style.setProperty('--pet', o.color); el.append(h('button.plain', { 'aria-label': t('Pet'), onclick: () => { tapped = awake = Date.now(); if (o.sound) ring('up', 40); } }, body, mood));
      return { data(d) { busy = d.busy ?? 0; if (d.event) awake = Date.now(); }, tick() {
        const on = state.media?.playing; if (on || busy > .75) awake = Date.now(); const m = Date.now() - tapped < 2500 ? 'wow' : busy > .75 ? 'busy' : on ? 'happy' : Date.now() - awake > o.nap * 60000 ? 'sleep' : 'calm';
        if (m !== was) { was = m; el.dataset.mood = m; mouth.setAttribute('d', MOUTH[m]); text(mood, t(SAY[m])); }
      } };
    }, demo: () => ({ busy: .2 }),
  });

  // ---- pictures and pages of the web
  const FIT = ['cover', { cover: 'Fill the tile', contain: 'Show all of it' }, 'Fit'];
  kind('image', {
    name: 'Image', group: 'Everyday', weight: 2, about: 'A picture from the web, loaded again as often as you like', options: { url: ['', 'text', 'Address', { hint: 'https://…', secret: true }], every: [0, [0, 1440], 'Load again after (minutes)', { note: '0 loads it once a day.' }], fit: FIT, words: ['', 'text', 'Caption'] },
    net: (o, s) => s.url && { every: o.every * 60 || 86400, get: { url: s.url, as: 'image' } }, demo: () => lap.cover(['#1b2420', '#3f5f55', '#7fa796', '#dde5e0']),
    make(el, o, tile) { const img = h('img.fill', { alt: o.words, style: `object-fit:${o.fit}` }); el.append(img, ...(o.words ? [h('p.when', {}, o.words)] : [])); tile.none(t('Set its address in the settings')); return { data(d) { img.src = d; } }; },
  });
  kind('photos', {
    name: 'Photo frame', group: 'Everyday', weight: 2.8, about: 'Your photos from a folder on the Mac, one after the other', options: { folder: ['~/Pictures', 'text', 'Folder', { secret: true, note: 'Pictures in it and in the folders inside.' }], every: [30, [5, 3600], 'Next one after (seconds)'], mix: [true, 'switch', 'In any order'], fit: FIT, names: [false, 'switch', 'Show the file name'] },
    demo: () => ({ picture: lap.cover(['#22242c', '#4d536b', '#8b93b3', '#e0e2ea']), name: 'Harbour' }),
    make(el, o, tile) {
      const name = h('p.when'); let old; if (o.names) el.append(name);
      if (lap.device) tile.none(t('Looking for pictures. Your Mac may be asking whether LapControls may open this folder'));
      return { data(d) { if (!d.picture) return tile.none(t('No pictures in this folder')); const img = h('img.fill.fresh', { src: d.picture, alt: '', style: `object-fit:${o.fit}` }); el.prepend(img); const gone = old; old = img; if (gone) setTimeout(() => gone.remove(), 50); if (o.names) text(name, d.name); } };
    },
  });
  kind('web', {
    name: 'Web page', group: 'Everyday', weight: 3.4, about: 'Any web page that allows it, live in a tile. The device loads it itself', find: 'browser site iframe', options: { url: ['', 'text', 'Address', { hint: 'https://…' }], every: [0, [0, 1440], 'Load again after (minutes)'], zoom: [100, [40, 200, 10], 'Size in %'], touch: [true, 'switch', 'Can be tapped'] },
    make(el, o, tile) {
      const url = /^https?:\/\//.test(o.url) ? o.url : o.url && `https://${o.url}`; if (!url) return void tile.none(t('Set its address in the settings'));
      const frame = h('iframe.fill', { src: url, title: tile.name, sandbox: 'allow-scripts allow-same-origin allow-forms allow-popups', referrerpolicy: 'no-referrer', allow: 'autoplay; fullscreen', style: `width:${1e4 / o.zoom}%;height:${1e4 / o.zoom}%;transform:scale(${o.zoom / 100});transform-origin:0 0;pointer-events:${o.touch ? 'auto' : 'none'}` }); el.append(frame);
      const again = o.every && setInterval(() => { frame.src = url; }, o.every * 60000); return { stop() { clearInterval(again); } };
    },
  });

  // ---- the device itself
  kind('controls', {
    name: 'Controls of this device', group: 'Everyday', weight: 3, look: 'flow', about: 'Always-on display, brightness, volume, light and rotation of the phone or tablet', find: 'aod brightness torch flashlight rotate screen',
    make(el, o, tile) {
      const { here, setHere } = lap, TURN = { auto: 'Automatic', wide: 'Wide', tall: 'Upright' }, box = h('div.controls'), level = h('i'), full = h('span'), charge = h('span.charge', { hidden: true }, full, h('span.cell', { 'aria-hidden': 'true' }, level)); el.append(tile.head(charge), box); const pad = lap.keys(box); let own = {}, loud = 50;
      const volume = (value) => { own.volume = value; app('volume', value); };
      const slides = lap.faders(box, (id, value) => (id === 'bright' ? setHere({ bright: Math.max(.02, value / 100) }) : volume(value)), (id, off) => { if (id === 'bright') setHere({ bright: null }); else { if (off) loud = own.volume; volume(off ? 0 : loud || 50); show(); } });
      const flip = (title, icon, key) => ({ title: t(title), icon, on: here[key], act: () => setHere({ [key]: !here[key] }) }), open = (title, icon, what) => ({ title: t(title), icon, act: () => app('settings', what) });
      const show = () => {
        if (!own) return tile.none(t('Shows the controls of the device')); tile.none('');
        pad.draw([flip('Always-on display', 'clock', 'always'), flip('Screen stays on', 'eye', 'awake'), ...(own.light == null ? [] : [{ title: t('Flashlight'), icon: 'bulb', on: own.light, act: () => app('light', !own.light) }]),
          { title: t('Rotation'), icon: 'restart', note: t(TURN[here.turn]), act: () => { const all = Object.keys(TURN); setHere({ turn: all[(all.indexOf(here.turn) + 1) % 3] }); } }, open('Wi-Fi', 'wifi', 'wifi'), open('Bluetooth', 'bluetooth', 'bluetooth'), open('Display', 'screen', 'display')]);
        slides([{ id: 'bright', title: t('Brightness'), icon: 'sun', label: t('Automatic'), value: here.bright == null ? own.bright ?? 50 : here.bright * 100, note: here.bright == null ? t('Automatic') : undefined }, { id: 'volume', title: t('Volume'), icon: own.volume ? 'volume' : 'mute', off: !own.volume, value: own.volume }]);
      };
      const device = (d) => { own = d?.own; show(); charge.hidden = d?.battery == null; if (charge.hidden) return; text(full, `${d.battery}%`); charge.title = t(d.charging ? 'Charging' : 'On battery'); charge.setAttribute('aria-label', `${t('Battery')} ${d.battery}%, ${charge.title}`); charge.dataset.is = d.charging ? 'charging' : d.battery < 20 ? 'low' : ''; level.style.width = `${d.battery}%`; }; device(state.device); return { resize: pad.resize, device };
    },
  });
  kind('device', {
    name: 'This device’s battery', group: 'Everyday', weight: 1.4, look: 'flow', about: 'How full the phone or tablet is, and whether it is charging', find: 'phone battery',
    make(el, o, tile) { el.append(tile.head()); const draw = lap.figure(el, 'ring'), show = (d) => { if (d?.battery == null) return tile.none(t('Shows the battery of the device')); tile.none(''); draw({ value: d.battery, unit: '%', top: 100, note: t(d.charging ? 'Charging' : 'On battery'), high: d.battery < 15 && !d.charging }); }; show(state.device); return { device: show }; },
  });
  kind('apps', {
    name: 'Apps of this device', group: 'Everyday', weight: 2.6, look: 'flow', about: 'Opens the apps of the phone or tablet, with a mark on those that have something new', options: { only: ['', 'text', 'Only these', { note: 'Names or parts of them, with commas between. Empty shows all.' }], marks: ['count', { none: 'Off', dot: 'A dot', count: 'How many' }, 'Something new'], names: [false, 'switch', 'Show their names'], ...lap.ICONS },
    make(el, o, tile) {
      const allow = h('button', { hidden: true, onclick: () => app('news') }, t('Show what’s new')); el.append(tile.head(allow)); const pad = keys(el, 0, null, o), only = o.only.toLowerCase().split(',').map((s) => s.trim()).filter(Boolean); el.classList.add('icons'); el.classList.toggle('nameless', !o.names);
      const show = (d) => { if (!d?.apps) return tile.none(t('Shows the apps of the device')); tile.none(''); allow.hidden = o.marks === 'none' || !!d.news; const place = (a) => only.findIndex((w) => a.name.toLowerCase().includes(w)); pad.draw(d.apps.filter((a) => !only.length || place(a) >= 0).sort((a, b) => place(a) - place(b)).map((a) => ({ id: a.id, title: o.names ? a.name : '', label: a.name, image: a.icon, note: o.marks !== 'none' && d.news?.[a.id] ? (o.marks === 'dot' ? '●' : `${d.news[a.id]}`) : '', act: () => app('open', a.id) }))); };
      if (!state.device?.apps) app('apps'); show(state.device); return { resize: pad.resize, device: show };
    },
  });
}
