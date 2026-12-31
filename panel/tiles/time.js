'use strict';
{
  const { kind, h, svg, t, text, fit, zoom, clock, ring, rows, circle, hour, hours, ago, icon, state, look } = lap;
  const TUNE = ['bell', { bell: 'Bell', soft: 'Soft', low: 'Low', none: 'No sound' }, 'Sound'], LOUD = [100, [10, 100, 10], 'How loud'];
  const chime = (o) => o.tune !== 'none' && ring(o.tune, o.loud);
  const day = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const inZone = (d, zone) => { try { return new Date(d.toLocaleString('en-US', { timeZone: zone })); } catch { return null; } };
  lap.day = day;

  // ---- clocks
  const ONES = 'twelve one two three four five six seven eight nine ten eleven twelve'.split(' '), FIVES = ['', 'five', 'ten', 'quarter', 'twenty', 'twenty-five', 'half'];
  /** Every five minutes in words: "It’s twenty-five to ten". */
  function inWords(d) {
    const n = Math.round(d.getMinutes() / 5) % 12, late = d.getMinutes() > 32, hr = ONES[(d.getHours() + (late ? 1 : 0)) % 12];
    return n ? `${FIVES[late ? 12 - n : n]} ${late ? 'to' : 'past'} ${hr}` : `${hr} o’clock`;
  }
  function face(o) {
    const hand = (cls, y, w) => svg('line', { class: cls, x1: 0, y1: 8, x2: 0, y2: -y, 'stroke-width': w });
    const hr = hand('hr', 24, 4.4), min = hand('min', 38, 3), sec = o.seconds ? hand('sec', 41, 1.2) : null;
    const s = svg('svg', { viewBox: '-50 -50 100 100', class: 'face', 'aria-hidden': 'true' },
      Array.from({ length: 60 }, (_, i) => (o.numbers && i % 15 === 0 ? svg('text', { x: 40 * Math.sin(i * Math.PI / 30), y: -40 * Math.cos(i * Math.PI / 30) + 3.6 }, `${i / 5 || 12}`) : svg('line', { class: i % 5 ? 'tick' : 'tick five', x1: 0, x2: 0, y1: -46, y2: i % 5 ? -44.5 : -41, transform: `rotate(${i * 6})` }))), hr, min, sec, svg('circle', { r: 2.6 }));
    const turn = (el, deg) => el?.setAttribute('transform', `rotate(${deg})`);
    return [s, (d) => { const m = d.getMinutes() + d.getSeconds() / 60; turn(hr, (d.getHours() % 12 + m / 60) * 30); turn(min, m * 6); turn(sec, d.getSeconds() * 6); }];
  }
  kind('clock', {
    name: 'Clock', group: 'Time', weight: 2.5, about: 'The time, large enough to read from across the desk',
    more: [{ name: 'Analog clock', about: 'A round face with hands', options: { face: 'hands' } }, { name: 'Clock in words', about: 'Twenty past nine, written out', options: { face: 'words' } }],
    options: {
      face: ['digits', { digits: 'Digits', hands: 'Hands', words: 'Words (English)' }, 'Face'], thick: [300, [100, 900, 50], 'How thick', { when: (o) => o.face !== 'hands', note: 'For fonts that come in more than one.' }], middle: [false, 'switch', 'In the middle', { when: (o) => o.face !== 'hands' }], seconds: [false, 'switch', 'Seconds', { when: (o) => o.face !== 'words' }], numbers: [false, 'switch', 'Numbers', { when: (o) => o.face === 'hands' }],
      date: [true, 'switch', 'Date'], line: [true, 'switch', 'Say when it is connected over Wi-Fi', { when: (o) => o.face === 'digits' }], zone: ['', 'zone', 'Time zone', { hint: 'The device’s own' }],
    },
    make(el, o, tile) {
      const now = h(o.face === 'words' ? 'p.words-now' : 'time.now'), date = o.date ? h('p.date') : null, status = o.line && o.face === 'digits' ? h('p.status') : null;
      const [round, turn] = o.face === 'hands' ? face(o) : []; el.classList.add(o.face); el.classList.toggle('middle', o.middle); now.style.fontWeight = o.thick;
      const title = tile.name !== t('Clock') && tile.title ? h('p.date', {}, tile.name) : null, around = [title, date, status].filter(Boolean); el.append(...[title, round ?? now, date, status].filter(Boolean));
      const time = (d) => new Intl.DateTimeFormat(lapWords.locale, { hour: 'numeric', minute: '2-digit', ...(o.seconds ? { second: '2-digit' } : {}), ...hours() }).formatToParts(d); let was;
      // digits stand in places of equal width, so that they keep still in any font; AM and PM are smaller
      const write = (parts) => { const key = parts.map((p) => p.value).join(''); if (key === was) return; was = key; now.replaceChildren(...parts.flatMap((p) => (p.type === 'dayPeriod' ? [h('small', {}, `\u00a0${p.value}`)] : [...(p.type === 'literal' ? p.value.trim() || '' : p.value)].map((c) => (/\d/.test(c) ? h('i', {}, c) : c))))); };
      const today = (d) => date && text(date, d.toLocaleDateString(lapWords.locale, { weekday: 'long', day: 'numeric', month: 'long' }));
      function size() {
        if (round || !el.clientHeight) return; today(new Date());
        const wide = el.clientWidth * .85, tall = el.clientHeight * .9; for (const p of around) p.hidden = p === status && !p.textContent;
        const left = () => tall - around.reduce((sum, p) => sum + (p.hidden || !p.offsetHeight ? 0 : p.offsetHeight + parseFloat(getComputedStyle(p).marginTop)), 0);
        for (const p of [status, date]) if (p && left() < el.clientHeight * .42) p.hidden = true; // the time comes first
        if (o.face === 'words') { if (!now.textContent) text(now, inWords(new Date())); return void fit(now, wide, left(), Math.min(150, el.clientHeight * .5) * zoom(el)); }
        now.style.fontSize = '100px'; now.style.setProperty('--digit', 'auto');
        now.replaceChildren(...[...'0123456789'].map((c) => h('i', {}, c))); now.style.setProperty('--digit', `${Math.max(...[...now.children].map((i) => i.getBoundingClientRect().width)) / 100}em`);
        was = ''; write(time(new Date(2026, 9, 28, 22, 58, 58))); now.style.fontSize = `${Math.min(wide / now.getBoundingClientRect().width, left() / now.offsetHeight, 9) * 100 * Math.min(1, zoom(el))}px`; me.tick(new Date());
      }
      const me = {
        resize: size,
        status(words) { if (!status) return; const was = !status.textContent; text(status, words); if (was !== !words) size(); },
        tick(d) {
          if (o.zone) d = inZone(d, o.zone) ?? d;
          if (turn) turn(d); else if (o.face === 'words') { const n = inWords(d); if (now.textContent !== n) { text(now, n); size(); } } else write(time(d));
          today(d);
        },
      };
      return me;
    },
  });
  kind('zones', {
    name: 'World clocks', group: 'Time', weight: 2.2, look: 'flow', about: 'What time it is elsewhere', find: 'time zone city',
    options: { zones: ['London=Europe/London\nNew York=America/New_York\nTokyo=Asia/Tokyo', 'lines', 'Places', { note: 'One on each line. Give it your own name with Name=Zone.', hint: 'Europe/London' }] },
    make(el, o, tile) {
      el.append(tile.head()); const draw = rows(el);
      const list = o.zones.split('\n').map((l) => l.trim()).filter(Boolean).map((l) => { const [a, b] = l.split('='); const zone = (b ?? a).trim(); return [b ? a.trim() : zone.split('/').pop().replaceAll('_', ' '), zone]; });
      return { tick(d) { draw(list.map(([title, zone]) => { const there = inZone(d, zone), days = there && Math.round((new Date(day(there)) - new Date(day(d))) / 864e5); return { title, value: there ? hour(d, zone) : '?', note: !there ? t('Unknown time zone') : days ? t(days > 0 ? 'Tomorrow' : 'Yesterday') : t('Today'), dim: there && (there.getHours() < 7 || there.getHours() > 21) }; })); } };
    },
  });

  // ---- dates
  kind('month', {
    name: 'Calendar', group: 'Time', weight: 2.6, look: 'flow', about: 'The month at a glance. Tap the arrows for others', options: { weeks: [false, 'switch', 'Week numbers'] },
    make(el, o) {
      let off = 0, shown; const title = h('span'), grid = h('div.month'), arrow = (by, name, label) => h('button.round', { 'aria-label': t(label), onclick: () => { off += by; draw(new Date()); } }, icon(name));
      el.append(h('div.monthbar', {}, arrow(-1, 'left', 'Month before'), h('button', { onclick: () => { off = 0; draw(new Date()); } }, title), arrow(1, 'right', 'Month after')), grid);
      const first = (() => { try { const l = new Intl.Locale(navigator.language); return (l.getWeekInfo?.() ?? l.weekInfo).firstDay % 7; } catch { return 1; } })();
      function week(d) { const x = new Date(d); x.setDate(x.getDate() + 4 - (x.getDay() || 7)); return Math.ceil(((x - new Date(x.getFullYear(), 0, 1)) / 864e5 + 1) / 7); }
      function draw(now) {
        const key = `${day(now)} ${off}`; if (key === shown) return; shown = key;
        const m = new Date(now.getFullYear(), now.getMonth() + off, 1), at = new Date(m); at.setDate(1 - (m.getDay() - first + 7) % 7);
        text(title, m.toLocaleDateString(lapWords.locale, { month: 'long', year: 'numeric' })); const cells = o.weeks ? [h('b')] : [];
        for (let i = 0; i < 7; i++) { const d = new Date(at); d.setDate(d.getDate() + i); cells.push(h('b', {}, d.toLocaleDateString(lapWords.locale, { weekday: 'narrow' }))); }
        do { if (o.weeks) cells.push(h('i', {}, `${week(at)}`)); for (let i = 0; i < 7; i++) { cells.push(h(`span${at.getMonth() !== m.getMonth() ? '.other' : ''}${day(at) === day(now) ? '.today' : ''}`, {}, `${at.getDate()}`)); at.setDate(at.getDate() + 1); } } while (at.getMonth() === m.getMonth());
        grid.style.gridTemplateColumns = `repeat(${o.weeks ? 8 : 7}, 1fr)`; grid.replaceChildren(...cells);
      }
      return { tick: draw };
    },
  });
  kind('passing', {
    name: 'Time passing', group: 'Time', weight: 1.9, look: 'flow', about: 'How much of the day, week, month and year is over', find: 'progress',
    options: { show: [['day', 'week', 'month', 'year'], { day: 'Day', week: 'Week', month: 'Month', year: 'Year' }, 'Show', { many: true }] },
    make(el, o, tile) {
      el.append(tile.head()); const draw = rows(el);
      return { tick(d) {
        const y = d.getFullYear(), m = d.getMonth(), monday = new Date(y, m, d.getDate() - (d.getDay() + 6) % 7), spans = { day: [new Date(y, m, d.getDate()), new Date(y, m, d.getDate() + 1), t('Day')], week: [monday, new Date(+monday + 6048e5), t('Week')], month: [new Date(y, m, 1), new Date(y, m + 1, 1), d.toLocaleDateString(lapWords.locale, { month: 'long' })], year: [new Date(y, 0, 1), new Date(y + 1, 0, 1), `${y}`] };
        draw(['day', 'week', 'month', 'year'].filter((k) => o.show.includes(k)).map((k) => { const [a, b, title] = spans[k], part = (d - a) / (b - a); return { title, value: `${Math.floor(part * 100)}%`, bar: Math.floor(part * 500) / 500 }; }));
      } };
    },
  });
  kind('countdown', {
    name: 'Countdown', group: 'Time', weight: 1.7, look: 'flow', about: 'The days until something you look forward to', options: { date: ['', 'date', 'Until'], yearly: [false, 'switch', 'Every year again'] },
    make(el, o, tile) {
      const big = h('b'), unit = h('small'), rest = h('p.note'); el.classList.add('figure'); el.append(tile.head(), h('p.big', {}, big, unit), rest);
      return { tick(now) {
        let to = new Date(o.date); if (!o.date || Number.isNaN(+to)) return tile.none(t('Choose a date in the settings'));
        tile.none(''); if (o.yearly) while (to < now) to = new Date(to.getFullYear() + 1, to.getMonth(), to.getDate(), to.getHours(), to.getMinutes());
        const s = Math.abs(to - now) / 1000, days = Math.floor(s / 86400);
        text(big, days || clock(s)); text(unit, days ? t(days === 1 ? 'day' : 'days') : ''); const date = to.toLocaleDateString(lapWords.locale, { day: 'numeric', month: 'long', year: 'numeric' }); text(rest, to < now ? t('since {1}', date) : `${days && days < 100 ? `${clock(s % 86400)} · ` : ''}${date}`);
      } };
    },
  });

  // ---- counting
  kind('timer', {
    name: 'Timer', group: 'Time', weight: 1.6, about: 'A countdown in one tap. It keeps counting if the screen goes off', options: { minutes: ['5 10 25', 'text', 'Minutes on the buttons', { hint: '5 10 25' }], tune: TUNE, loud: LOUD },
    make(el, o, tile) {
      const left = h('p.left', { role: 'timer' }), stop = h('button', { onclick: () => tile.keep({}) }), list = o.minutes.split(/[\s,]+/).map(Number).filter((m) => m > 0 && m < 6000).slice(0, 8);
      const presets = h('div.presets', {}, list.map((min) => h('button', { onclick: () => tile.keep({ end: Date.now() + min * 60000 }) }, h('b', {}, `${min}`), t('min'))));
      el.append(left, presets, stop);
      let end = 0, rang;
      const draw = () => { // kept as the moment it ends, so a restart or a sleeping screen does not lose it
        const s = (end - Date.now()) / 1000;
        el.classList.toggle('running', end > 0); el.classList.toggle('done', end > 0 && s <= 0);
        if (presets.hidden !== end > 0) presets.hidden = end > 0; if (stop.hidden !== !end) stop.hidden = !end;
        text(left, !end ? tile.title : s > 0 ? clock(Math.ceil(s)) : t('Time’s up')); text(stop, t(s > 0 ? 'Cancel' : 'Done'));
        if (end && s <= 0 && rang !== end) { rang = end; if (s > -60) chime(o); tile.news(); }
      };
      return { kept(k) { end = k?.end ?? 0; draw(); }, tick: draw };
    },
  });

  /** "25 focus, 5 break" as [[25, 'focus'], [5, 'break']]. */
  const plan = (o) => {
    const own = o.steps.split(/[,\n]+/).map((s) => s.trim().match(/^(\d+(?:\.\d+)?)\s*(?:min)?\s*(.*)$/)).filter(Boolean).map(([, m, w]) => [+m, w || 'focus']);
    if (own.length) return own;
    const list = []; for (let i = 1; i <= Math.max(1, o.every); i++) list.push([o.focus, 'focus'], i === o.every ? [o.long, 'long break'] : [o.rest, 'break']);
    return list;
  };
  const works = (name) => !/break|rest|pause/i.test(name);
  kind('focus', {
    name: 'Focus timer', group: 'Time', weight: 2.2, look: 'flow', about: 'Work and breaks in turn, in lengths you choose', find: 'pomodoro',
    options: {
      focus: [25, [1, 180], 'Focus minutes'], rest: [5, [1, 60], 'Break minutes'], every: [4, [0, 12], 'Long break after this many', { note: '0 means never.' }], long: [15, [1, 90], 'Long break minutes', { when: (o) => o.every > 0 }],
      steps: ['', 'text', 'Or your own order', { hint: '50 focus, 10 break, 25 focus, 30 long break' }], times: [0, [0, 20], 'Repeat', { note: '0 keeps going until you stop it.' }], wait: [false, 'switch', 'Start each step with a tap'], tune: TUNE, loud: LOUD,
    },
    make(el, o, tile) {
      const steps = plan(o), left = h('p.left', { role: 'timer' }), what = h('p.note'), play = h('button.round.main'), skip = h('button.round', { 'aria-label': t('Next step'), onclick: () => step(true) }, icon('next')), stop = h('button.round', { 'aria-label': t('Stop'), onclick: () => tile.keep({ done: k.done }) }, icon('stop'));
      const box = h('div', {}, what, left), turn = circle(el, box); el.append(h('div.presets', {}, stop, play, skip)); el.classList.add('focus');
      let k = {}, rang, face;
      // kept as { n: which step, end: when it is over, or left: the seconds it still had when paused }
      play.onclick = () => tile.keep(k.end ? { ...k, end: 0, left: Math.max(1, (k.end - Date.now()) / 1000) } : { ...k, n: k.n ?? 0, end: Date.now() + (k.left ?? steps[0][0] * 60) * 1000, left: undefined });
      function step(tapped) {
        const n = k.n ?? 0, [min, name] = steps[n % steps.length], from = tapped ? Date.now() : k.end, done = { ...k.done };
        if (works(name)) { const spent = tapped && k.end ? min - (k.end - Date.now()) / 60000 : tapped ? 0 : min, d = day(); done[d] = Math.round((done[d] ?? 0) + spent); for (const old of Object.keys(done).sort().slice(0, -60)) delete done[old]; }
        if (o.times && n + 1 >= steps.length * o.times) return tile.keep({ done });
        const next = steps[(n + 1) % steps.length][0] * 60;
        tile.keep(o.wait && !tapped ? { n: n + 1, left: next, done } : { n: n + 1, end: from + next * 1000, done });
      }
      const draw = () => {
        const on = k.n != null, [min, name] = steps[(k.n ?? 0) % steps.length], s = k.end ? (k.end - Date.now()) / 1000 : k.left ?? min * 60;
        if (k.end && s <= 0) { if (rang !== k.end) { rang = k.end; if (s > -60) { chime(o); tile.news(); } step(false); } return; }
        text(left, clock(Math.ceil(s))); text(what, on ? t(name[0].toUpperCase() + name.slice(1)) : tile.title); turn(on ? 1 - s / (min * 60) : 0); el.classList.toggle('resting', on && !works(name));
        const now = k.end ? 'pause' : 'play'; if (now !== face) { face = now; play.replaceChildren(icon(now)); play.setAttribute('aria-label', t(k.end ? 'Pause' : 'Start')); } skip.disabled = stop.disabled = !on;
      };
      return { kept(v) { k = v ?? {}; draw(); }, tick: draw };
    },
  });
  kind('focus-days', {
    name: 'Focus history', group: 'Time', weight: 1.8, look: 'flow', about: 'How long you focused on each of the last days', options: { days: [7, [5, 30], 'Days'] },
    make(el, o, tile) {
      const total = h('span'), bars = h('div.bars'); el.append(tile.head(total), bars); let shown;
      return { tick(now) {
        const sum = {}; for (const k of Object.values(state.kept ?? {})) for (const [d, m] of Object.entries(k?.done ?? {})) sum[d] = (sum[d] ?? 0) + m;
        const list = Array.from({ length: o.days }, (_, i) => { const d = new Date(now); d.setDate(d.getDate() - o.days + 1 + i); return [d, sum[day(d)] ?? 0]; }), key = JSON.stringify(list.map(([d, m]) => [day(d), m])); if (key === shown) return; shown = key;
        const most = Math.max(60, ...list.map(([, m]) => m)); text(total, ago(list.reduce((a, [, m]) => a + m, 0) * 60));
        bars.replaceChildren(...list.map(([d, m]) => h('div', { title: ago(m * 60) }, h('i', { style: `--n:${m / most}` }), h('small', {}, d.toLocaleDateString(lapWords.locale, { weekday: 'narrow' })))));
      } };
    },
  });
  kind('stopwatch', {
    name: 'Stopwatch', group: 'Time', weight: 1.9, look: 'flow', about: 'Counts up, with laps',
    make(el, o, tile) {
      const left = h('p.left', { role: 'timer' }), go = h('button', { onclick: () => tile.keep(k.from ? { ...k, had: passed(), from: 0 } : { ...k, from: Date.now() }) }), other = h('button', { onclick: () => tile.keep(k.from ? { ...k, laps: [passed(), ...(k.laps ?? [])].slice(0, 30) } : {}) });
      el.append(h('div.watch', {}, left, h('div.presets', {}, other, go))); const draw = rows(el); let k = {};
      const passed = () => (k.had ?? 0) + (k.from ? Date.now() - k.from : 0), tenth = (ms) => `${clock(ms / 1000)}.${Math.floor(ms / 100) % 10}`;
      const show = () => { text(left, tenth(passed())); text(go, t(k.from ? 'Stop' : 'Start')); text(other, t(k.from ? 'Lap' : 'Reset')); other.disabled = !passed(); };
      setTimeout(function fast() { if (!el.isConnected) return; if (k.from) show(); setTimeout(fast, k.from ? 100 : 400); }, 400);
      return { kept(v) { k = v ?? {}; show(); const laps = k.laps ?? []; draw(laps.map((ms, i) => ({ title: `${t('Lap')} ${laps.length - i}`, value: tenth(ms - (laps[i + 1] ?? 0)) }))); el.classList.toggle('laps', !!laps.length); } };
    },
  });
  kind('meeting-time', {
    name: 'Meeting timer', group: 'Time', weight: 1.7, look: 'flow', about: 'How long this meeting has been going, and when it runs over', options: { minutes: [30, [5, 240, 5], 'Planned minutes'], tune: TUNE, loud: LOUD },
    make(el, o, tile) {
      const left = h('p.left', { role: 'timer' }), note = h('p.note'), go = h('button', { onclick: () => tile.keep(from ? {} : { from: Date.now() }) }); let from = 0, rang; el.classList.add('watchface'); el.append(tile.head(), left, note, go);
      const draw = () => { const s = from ? (Date.now() - from) / 1000 : 0, over = s - o.minutes * 60; text(left, clock(s)); text(note, over > 0 ? t('{1} over time', clock(over)) : t('of {1}', `${o.minutes} ${t('min')}`)); text(go, t(from ? 'End' : 'Start')); el.classList.toggle('late', over > 0); if (over > 0 && rang !== from) { rang = from; if (over < 60) chime(o); tile.news(); } };
      return { kept(k) { from = k?.from ?? 0; draw(); }, tick: draw };
    },
  });
  kind('alarm', {
    name: 'Next alarm', group: 'Time', weight: 1.3, look: 'flow', about: 'When this device will ring next', device: true, options: { left: [true, 'switch', 'How long until then'], hide: [false, 'switch', 'Hide while no alarm is set'] },
    make(el, o, tile) {
      const big = h('b'), note = h('p.note'); let at; el.classList.add('figure'); el.append(tile.head(), h('p.big', {}, big), note);
      const draw = () => { if (!at || at < Date.now()) return tile.none(t(state.device ? 'No alarm is set' : 'Shows the alarm of the device')); tile.none(''); text(big, hour(at)); const d = new Date(at); text(note, `${d.toLocaleDateString(lapWords.locale, { weekday: 'long' })}${o.left ? ` · ${ago((at - Date.now()) / 1000)}` : ''}`); };
      return { device(d) { at = d.alarm; draw(); }, tick: draw };
    },
  });
}
