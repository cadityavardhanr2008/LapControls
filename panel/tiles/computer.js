'use strict';
{
  const { kind, h, t, text, icon, figure, circle, rows, keys, graph, say1, ago, since, twice, ring, toast, cover } = lap, quietly = (p) => p?.catch(() => null);
  const GB = 2 ** 30, STYLE = { ring: 'Ring', number: 'Number', bar: 'Bar' };

  // ---- everything the Mac can measure: its name, its unit, and where it wanders in the demo [from, to, the most]
  const WHAT = {
    cpu: ['Processor', '%', 6, 58, 100], core: ['One core', '%', 2, 90, 100], load: ['Waiting work', '', 1, 7, 14], heat: ['Chip temperature', '°C', 44, 71, 110], sensor: ['A sensor', '°C', 31, 42, 110],
    gpu: ['Graphics', '%', 2, 44, 100], vram: ['Graphics memory', 'B', 1.1 * GB, 2.9 * GB], ram: ['Memory', 'B', 9 * GB, 14 * GB, 16 * GB], swap: ['Swapped memory', 'B', .4 * GB, .9 * GB, 2 * GB],
    disk: ['Disk', 'bytes', 318e9, 318e9, 494e9], read: ['Disk reading', 'B/s', 0, 90e6], write: ['Disk writing', 'B/s', 0, 40e6], down: ['Download', 'bit/s', 2e6, 96e6], up: ['Upload', 'bit/s', 3e5, 22e6],
    ping: ['Ping', 'ms', 9, 24, 200], loss: ['Lost packets', '%', 0, 0, 100], battery: ['Battery', '%', 72, 72, 100], watts: ['Power use', 'W', 9, 34, 100], fan: ['Fan', 'rpm', 1350, 2400, 5777], uptime: ['On since', 's', 268000, 268000],
  };
  const named = Object.fromEntries(Object.entries(WHAT).map(([k, [name]]) => [k, name])), { uptime, disk, loss, ...moving } = named;
  { const { core, sensor, uptime: up, ...rest } = named; lap.READINGS = rest; } // for rules
  const walks = {};
  /** A made-up reading that wanders, with the last two minutes of it. */
  function walk(what) {
    const [, , lo, hi, top] = WHAT[what], w = walks[what] ??= { v: (lo + hi) / 2, past: [] };
    do { w.v = Math.min(hi, Math.max(lo, w.v + (Math.random() - .5) * (hi - lo) * .3)); w.past.push(w.v); } while (w.past.length < 120);
    if (w.past.length > 120) w.past.shift();
    return { value: w.v, top, past: [...w.past] };
  }

  const power = (d) => (d.charging ? (d.left ? t('Full in {1}', ago(d.left)) : t('Charging')) : d.plugged ? t('Plugged in') : d.left ? t('{1} left', ago(d.left)) : t('On battery'));
  /** What the Mac says, made ready for a figure. */
  function shown(what, d, percent) {
    const unit = WHAT[what][1], part = d.top ? d.value / d.top : 0, size = d.top && ['B', 'bytes'].includes(unit);
    return {
      ...d, unit, part, high: what === 'battery' ? d.value < 15 && !d.charging : ['cpu', 'core', 'gpu', 'ram', 'disk', 'heat', 'loss'].includes(what) && part > .9, ...(percent && size ? { value: part * 100, unit: '%' } : {}),
      note: what === 'battery' ? power(d) : size ? (percent ? t('{1} of {2}', say1(d.value, unit), say1(d.top, unit)) : t('of {1}', say1(d.top, unit))) : d.name,
    };
  }
  const SIZES = ['ram', 'vram', 'swap', 'disk'], AS = { value: 'The amount', percent: 'Percent' }, SPAN = { 120: 'Two minutes', 600: 'Ten minutes', 3600: 'An hour' };
  kind('reading', {
    name: 'A reading', group: 'Computer', weight: 1.4, about: 'Any number the Mac can measure, as a ring, number, bar or chart', find: 'gauge sensor cpu gpu ram',
    title: (o) => (o.what === 'core' ? `${t('Core')} ${o.core}` : (o.what === 'sensor' && o.sensor) || (o.what === 'disk' && o.drive) || t(named[o.what])),
    options: {
      what: ['cpu', named, 'Shows'], core: [1, [1, 64], 'Which core', { when: (o) => o.what === 'core' }], drive: ['', 'list:drives', 'Which disk', { when: (o) => o.what === 'disk' }], sensor: ['', 'list:sensors', 'Which sensor', { when: (o) => o.what === 'sensor' }],
      style: ['ring', { ...STYLE, chart: 'Chart' }, 'Looks like'], span: ['120', SPAN, 'Shows the last', { when: (o) => o.style === 'chart' }], as: ['value', AS, 'Counts in', { when: (o) => SIZES.includes(o.what) }],
    },
    more: [
      ['Processor over time', 'How busy it has been lately', 'cpu', 'chart'], ['Graphics', 'How busy the graphics are', 'gpu'], ['Graphics memory', 'How much memory the graphics use', 'vram', 'number'], ['One core', 'A single core of the processor', 'core'], ['Waiting work', 'How much is in line for the processor', 'load'],
      ['Chip temperature', 'How warm the chip is', 'heat'], ['A sensor', 'Any temperature sensor in the Mac', 'sensor'], ['Fan', 'How fast the fan turns', 'fan'], ['Power use', 'What the whole Mac draws, in watts', 'watts'], ['Memory over time', 'How full the memory has been', 'ram', 'chart'], ['Swapped memory', 'What had to move from memory to the disk', 'swap', 'bar'],
      ['Disk activity', 'How fast the disk is read', 'read', 'chart'], ['Ping', 'How long the internet takes to answer', 'ping', 'chart'], ['Lost packets', 'How often the internet did not answer', 'loss', 'number'], ['On since', 'How long the Mac has been running', 'uptime', 'number'],
    ].map(([name, about, what, style = 'ring']) => ({ name, about, options: { what, style } })),
    demo: (o) => walk(o.what),
    make(el, o, tile) {
      el.append(tile.head()); const draw = figure(el, o.style), since = Date.now(); let got;
      return { data(d) { got = true; draw(shown(o.what, d, o.as === 'percent')); }, tick() { if (!got && Date.now() - since > 9000) { got = true; tile.none(t('This Mac doesn’t measure that')); } } };
    },
  });
  kind('chart', {
    name: 'Chart', group: 'Computer', weight: 2.6, look: 'flow', about: 'Up to four readings over time in one picture', find: 'graph history',
    options: { series: [['cpu', 'ram'], moving, 'Shows', { many: true, note: 'The first four are drawn.' }], span: ['120', SPAN, 'Shows the last'] },
    demo: (o) => ({ lines: o.series.map((what) => ({ what, ...walk(what) })) }),
    make(el, o, tile) {
      const legend = h('p.legend'), draw = graph(el); el.prepend(tile.head(), legend);
      return { data({ lines }) {
        const most = {}, unit = (l) => WHAT[l.what][1]; lines = lines.slice(0, 4);
        for (const l of lines) most[unit(l)] = Math.max(most[unit(l)] ?? 1e-9, ...(l.top ? [l.top] : l.past.map((v) => v * 1.1))); // what is measured alike is drawn alike
        legend.replaceChildren(...lines.map((l, i) => h(`span.c${i}`, {}, `${t(named[l.what])} `, h('b', {}, say1(l.value, unit(l))))));
        draw(lines.map((l) => l.past.map((v) => v / most[unit(l)])), 1);
      } };
    },
  });

  // ---- memory, disks, network
  const amount = { style: ['bar', STYLE, 'Looks like'], as: ['value', AS, 'Counts in'] };
  kind('memory', {
    name: 'Memory', group: 'Computer', weight: 1, about: 'How much of the Mac’s memory is in use', find: 'ram', options: amount, demo: () => ({ used: walk('ram').value, total: 16 * GB }),
    make(el, o, tile) { el.append(tile.head()); const draw = figure(el, o.style); return { data: (d) => draw(shown('ram', { value: d.used, top: d.total }, o.as === 'percent')) }; },
  });
  kind('storage', {
    name: 'Storage', group: 'Computer', weight: 1, about: 'How much room is left on a disk', find: 'disk drive', options: { ...amount, drive: ['', 'list:drives', 'Which disk'] }, demo: () => ({ value: 318e9, top: 494e9 }),
    make(el, o, tile) {
      el.append(tile.head()); const draw = figure(el, o.style);
      return { data(d) { const free = d.top - d.value, all = t('free of {1}', say1(d.top, 'bytes')), part = d.value / d.top; draw({ ...(o.as === 'percent' ? { value: 100 - part * 100, unit: '%' } : { value: free, unit: 'bytes' }), top: d.top, part, note: all, high: part > .95 }); } };
    },
  });
  kind('network', {
    name: 'Network', group: 'Computer', weight: 1.9, about: 'How fast the Mac is downloading and uploading', find: 'internet speed',
    demo() { const [down, up] = [walk('down'), walk('up')]; return { down: down.value, up: up.value, past: [down.past, up.past] }; },
    make(el, o, tile) {
      const fast = h('b'), slow = h('b'); el.append(tile.head()); const draw = graph(el); el.append(h('p', {}, fast, ` ${t('down')}`), h('p', {}, slow, ` ${t('up')}`));
      return { data(d) { text(fast, say1(d.down, 'bit/s')); text(slow, say1(d.up, 'bit/s')); draw(d.past, Math.max(2e7, ...d.past.flat()) * 1.1); } };
    },
  });
  kind('meters', {
    name: 'Memory and disks', group: 'Computer', weight: 2, look: 'flow', about: 'Memory, swapped memory and every disk with a bar', find: 'ram storage drives',
    demo: () => ({ memory: { used: walk('ram').value, total: 16 * GB, swap: .6 * GB, swapTotal: 2 * GB }, disks: [{ name: 'Macintosh HD', used: 318e9, total: 494e9 }, { name: 'Backup', used: 1.4e12, total: 2e12 }] }),
    make(el, o, tile) {
      el.append(tile.head()); const draw = rows(el), one = (icon, title, used, total, unit) => ({ icon, title, note: t('{1} of {2}', say1(used, unit), say1(total, unit)), value: `${Math.round(used / total * 100)}%`, bar: used / total, color: used / total > .93 ? '#ed7777' : '' });
      return { data: ({ memory: m, disks }) => draw([one('chip', t('Memory'), m.used, m.total, 'B'), ...(m.swap ? [one('layers', t('Swapped memory'), m.swap, m.swapTotal, 'B')] : []), ...disks.map((d) => one('server', d.name, d.used, d.total, 'bytes'))]) };
    },
  });

  // ---- processor and graphics
  const fact = (name, words, label) => h('span', { title: t(label) }, icon(name), words);
  kind('processor', {
    name: 'Processor in detail', group: 'Computer', weight: 2.3, look: 'flow', about: 'Every core, the temperature, the waiting work and how long the Mac has been on', find: 'cpu cores load uptime',
    demo() { const now = walk('cpu').value; return { load: now, name: 'Apple M4', slow: 6, cores: Array.from({ length: 10 }, (_, i) => Math.min(100, Math.max(1, now + (i < 6 ? 14 : -4) + Math.sin(Date.now() / 900 + i * 2) * 20))), busy: [2.4, 2.1, 1.9], heat: walk('heat').value, up: 268000 }; },
    make(el, o, tile) {
      const name = h('span'), big = h('b'), bars = h('div.cores'), facts = h('div.facts'); el.append(tile.head(name), h('p.big', {}, big, h('small', {}, '%')), bars, facts);
      return { data(d) {
        text(name, d.name); text(big, Math.round(d.load)); if (bars.children.length !== d.cores.length) bars.replaceChildren(...d.cores.map((_, i) => h(i < d.slow ? 'i.slow' : 'i', {}, h('u'))));
        d.cores.forEach((v, i) => { bars.children[i].firstChild.style.transform = `scaleY(${Math.max(.02, v / 100)})`; });
        facts.replaceChildren(...[d.heat != null && fact('heat', say1(d.heat, '°C'), 'Temperature'), d.busy && fact('list', d.busy.map((v) => v.toFixed(1)).join(', '), 'Waiting work in the last 1, 5 and 15 minutes'), d.up && fact('clock', ago(d.up), 'On since')].filter(Boolean));
      } };
    },
  });
  kind('graphics', {
    name: 'Graphics in detail', group: 'Computer', weight: 2, look: 'flow', about: 'How busy the graphics are, their memory and temperature', find: 'gpu',
    demo: () => ({ name: 'Apple M4', cores: 10, load: walk('gpu').value, used: walk('vram').value, heat: walk('heat').value }),
    make(el, o, tile) {
      const name = h('span'), big = h('b'), turn = circle(el, h('p.big', {}, big, h('small', {}, '%'))); el.prepend(tile.head(name)); el.classList.add('sided'); const draw = rows(el);
      return { data(d) { if (d?.load == null) return tile.none(t('This Mac doesn’t measure that')); text(name, d.name); text(big, Math.round(d.load)); turn(d.load / 100); draw([{ title: say1(d.used, 'B'), note: t('Memory in use') }, d.heat != null && { title: say1(d.heat, '°C'), note: t('Temperature') }, d.cores && { title: `${d.cores}`, note: t('Cores') }].filter(Boolean)); } };
    },
  });
  kind('processes', {
    name: 'Processes', group: 'Computer', weight: 2.6, look: 'flow', about: 'What keeps the Mac busy or fills its memory', find: 'task manager activity monitor',
    options: { sort: ['cpu', { cpu: 'Processor', memory: 'Memory' }, 'First comes what uses most'], group: [true, 'switch', 'One line for each app'], end: [false, 'switch', 'Can be ended from the device', { note: 'It asks for a second tap.' }] },
    demo: () => ({ count: 412, list: [['Browser', 34, 2.1, 14], ['Music', 12, .4, 2], ['Photos', 9, 1.2, 3], ['Mail', 3, .5, 1], ['Notes', 1, .2, 1], ['Calendar', 0, .2, 1]].map(([name, cpu, memory, count], i) => ({ pid: 100 + i, name, app: `/Applications/${name}.app`, count, cpu: Math.round(cpu * (.7 + Math.random() * .6)), memory: memory * GB })) }),
    make(el, o, tile) {
      const all = h('span'), draw = (el.append(tile.head(all)), rows(el, '', tile)), end = (p) => twice(() => tile.send({ type: 'end', value: { pid: p.pid, name: p.name, ...(o.group ? { app: p.app } : {}) } }).then(() => toast(`${p.name}: ${t('asked to quit')}`)).catch(() => {}));
      return { data(d) { text(all, `${d.count}`); draw(d.list.map((p) => ({ app: p.app, icon: 'terminal', title: p.name, note: p.count > 1 ? `${p.count} ${t('processes')}` : '', value: o.sort === 'memory' ? say1(p.memory, 'B') : `${Math.round(p.cpu)}%`, more: o.end ? [['cross', 'End it', end(p)]] : [] }))); } };
    },
  });

  // ---- power
  const battery = () => ({ ...walk('battery'), level: 72, charging: false, plugged: false, left: 14700, health: 96, cycles: 119 });
  kind('battery', {
    name: 'Battery', group: 'Computer', weight: 1.4, about: 'How full the Mac is and how long that lasts', options: { style: ['ring', STYLE, 'Looks like'] }, demo: battery,
    make(el, o, tile) { el.append(tile.head()); const draw = figure(el, o.style); return { data: (d) => draw(shown('battery', { ...d, value: d.level, top: 100 })) }; },
  });
  kind('care', {
    name: 'Battery care', group: 'Computer', weight: 1.8, look: 'flow', about: 'Says when to plug in and when to unplug, so that the battery lasts for years', find: 'charge health cycles',
    options: { low: [30, [10, 60, 5], 'Plug in below (%)'], high: [80, [60, 100, 5], 'Unplug above (%)'], sound: [true, 'switch', 'With a sound'] }, demo: battery,
    make(el, o, tile) {
      const big = h('b'), say = h('p.note'), bar = h('i'), facts = h('div.facts'), zone = h('u', { style: `left:${o.low}%;right:${100 - o.high}%` }); let told;
      el.append(tile.head(), h('p.big', {}, big, h('small', {}, '%')), say, h('div.gauge.zone', {}, zone, bar), facts); el.classList.add('care');
      return { data(d) {
        const now = d.plugged && d.level >= o.high ? 'Unplug it now' : !d.plugged && d.level <= o.low ? 'Plug it in now' : ''; text(big, d.level); bar.style.transform = `scaleX(${d.level / 100})`; text(say, now ? t(now) : power(d)); el.classList.toggle('late', !!now);
        facts.replaceChildren(...[d.health && fact('heart', `${d.health}%`, 'Health'), d.cycles && fact('repeat', `${d.cycles}`, 'Charging cycles')].filter(Boolean));
        if (now && now !== told) { if (told !== undefined || now) { if (o.sound) ring('soft', 70); toast(t(now), 6000); tile.news(); } } told = now;
      } };
    },
  });
  kind('batteries', {
    name: 'All batteries', group: 'Computer', weight: 1.9, look: 'flow', about: 'The Mac, its keyboard, mouse and headphones, this device and every Android phone on a cable', find: 'devices airpods bluetooth',
    demo: () => ({ list: [{ name: 'This Mac', icon: 'laptop', level: 72 }, { name: 'Tablet', icon: 'tablet', level: 88, charging: true }, { name: 'Headphones', icon: 'headphones', level: 45 }, { name: 'Mouse', icon: 'mouse', level: 12 }] }),
    make(el, o, tile) { el.append(tile.head()); const draw = rows(el); return { data: ({ list }) => (list.length ? draw(list.map((b) => ({ icon: b.icon, title: b.name, note: b.charging ? t('Charging') : b.case ? `${t('Case')} ${b.case}%` : '', value: `${b.level}%`, bar: b.level / 100, color: b.level < 20 && !b.charging ? '#ed7777' : '' }))) : tile.none(t('No batteries were found'))) }; },
  });
  for (const [id, show, name, weight, about, find] of [
    ['bluetooth', 'bluetooth', 'Bluetooth', 2.4, 'Your Bluetooth devices, their batteries and a switch. A tap connects or disconnects', 'headphones airpods keyboard mouse battery wireless connect toggle'],
    ['wifi', 'wifi', 'Wi-Fi', 2.4, 'Your saved networks, how good the connection is, and a switch. A tap connects or disconnects', 'wifi wlan wireless connect network internet toggle'],
    ['wireless', 'both', 'Bluetooth and Wi-Fi', 2.6, 'Your saved Bluetooth devices with their batteries and your saved networks in one tile. A tap connects or disconnects', 'headphones airpods keyboard mouse battery wireless connect network toggle'],
  ]) kind(id, {
    name, group: 'Computer', weight, look: 'flow', about, find,
    options: { all: [true, 'switch', 'Also those that are not connected', show === 'bluetooth' ? {} : { note: 'macOS hides the name of the current network from programs. LapControls knows it once you have joined it from here.' }] },
    demo: () => ({ bluetooth: { on: true, list: [{ name: 'Desk keyboard', icon: 'keyboard', on: true, level: 57 }, { name: 'Mira’s headphones', icon: 'headphones', on: true, level: 84 }, { name: 'Travel buds', icon: 'earbuds', on: false }, { name: 'Kitchen speaker', icon: 'speaker', on: false }] }, wifi: { on: true, signal: -52, rate: 866, band: '5 GHz', locked: true, name: 'Attic', saved: ['Attic', 'Corner Café', 'Library'] } }),
    make(el, o, tile) {
      const both = h('div.wireless-both'), part = (what, name, sign) => {
        const flip = h('button.flick', { role: 'switch', 'aria-checked': 'false', 'aria-label': t(name), onclick: () => (is(flip) ? off() : set(true)) }), body = h('div.wireless-list'), set = (on) => { mark(flip, on); wait[what] = [on, Date.now()]; tile.send({ type: what, value: on }).catch(() => { delete wait[what]; mark(flip, !on); }); }, off = twice(() => set(false)); // a keyboard or this device may hang on it
        both.append(h('section.wireless', { 'aria-label': t(name) }, h('div.wireless-head', {}, icon(sign), h('b', {}, t(name)), flip), body)); return { flip, draw: rows(body) };
      };
      const is = (b) => b.getAttribute('aria-checked') === 'true', mark = (b, on) => b.setAttribute('aria-checked', `${!!on}`), wait = {}, real = (what, on) => { const w = wait[what]; if (w && (w[0] === on || Date.now() - w[1] > 12000)) delete wait[what]; return wait[what]?.[0] ?? on; };
      el.append(both); el.classList.add(`show-${show}`);
      const blue = show !== 'wifi' && part('bluetooth', 'Bluetooth', 'bluetooth'), wifi = show !== 'bluetooth' && part('wifi', 'Wi-Fi', 'wifi'); let busy, asked = [], open, last;
      const tap = (type, name, words) => { if (busy) return; busy = name; toast(words); tile.send({ type, value: name }).catch(() => {}).finally(() => { busy = null; }); };
      // this device may hang on the same network, so that one is asked twice
      const sure = (what) => { const yes = asked[0] === what && Date.now() - asked[1] < 3000; asked = yes ? [] : [what, Date.now()]; if (!yes) toast(t('Tap again to confirm')); return yes; };
      const leave = () => sure('') && tap('leave', 'wifi', `${t('Disconnecting')}…`), join = (n) => sure(n) && tap('join', n, `${t('Connecting')} ${n}…`);
      const draw = (d) => { last = d;
        if (d.problem) return tile.none(d.problem);
        if (blue) {
          const on = real('bluetooth', d.bluetooth.on), all = d.bluetooth.list.filter((b) => b.on || o.all); mark(blue.flip, on);
          blue.draw(on ? all.map((b) => ({ icon: b.icon, title: b.name, on: b.on, note: busy === b.name ? t('One moment…') : b.on ? [b.charging && t('Charging'), b.case && `${t('Case')} ${b.case}%`].filter(Boolean).join(', ') : '', value: b.level != null ? `${b.level}%` : '', bar: b.level != null ? b.level / 100 : null, color: b.level < 20 && !b.charging ? '#ed7777' : '',
            act: () => tap(b.on ? 'disconnect' : 'connect', b.name, `${t(b.on ? 'Disconnecting' : 'Connecting')} ${b.name}…`) })) : [{ title: t('Bluetooth is off'), dim: true }]);
        }
        if (wifi) {
          const w = d.wifi ?? {}, on = real('wifi', !!w.on), here = w.signal != null; mark(wifi.flip, on);
          const now = here && { icon: 'wifi', on: true, title: w.name || t('This network'), note: w.signal > -72 ? '' : t('Weak connection'), mark: w.locked && 'lock', act: leave }, saved = o.all ? (w.saved ?? []).filter((n) => !here || n !== w.name) : [], shown = open ?? !here;
          const others = !shown ? [] : saved.map((n) => ({ icon: 'wifi', title: n, on: false, note: busy === n ? t('One moment…') : '', act: () => join(n) }));
          wifi.draw(!on ? [{ title: t('Wi-Fi is off'), dim: true }] : [{ title: t(here ? 'Known network' : 'Not connected'), dim: true }, ...(here ? [now] : []), ...(saved.length ? [{ title: t('Other networks'), dim: true, on: shown, mark: 'right', act: () => { open = !shown; draw(last); } }] : []), ...others]);
        }
        tile.none('');
      };
      return { data: draw };
    },
  });

  // ---- apps
  const APPS = ['Browser', 'Mail', 'Notes', 'Calendar', 'Music', 'Photos', 'Maps', 'Terminal'].map((name) => [`/Applications/${name}.app`, name]);
  const open = (tile, id) => () => tile.send({ type: 'open', value: id }).catch(() => {});
  kind('programs', {
    name: 'All apps', group: 'Apps', weight: 3, look: 'flow', about: 'Every app on the Mac, opened with a tap', find: 'launcher programs start', options: { only: ['', 'text', 'Only these', { note: 'Names or parts of them, with commas between. Empty shows all.' }], search: [true, 'switch', 'A field to search in'], names: [false, 'switch', 'Show their names'], ...lap.ICONS },
    demo: () => ({ all: APPS, on: [APPS[0][0], APPS[4][0]] }),
    make(el, o, tile) {
      const find = h('input.find', { type: 'search', placeholder: t('Search'), 'aria-label': t('Search'), oninput: () => show() }), pad = (el.append(tile.head(o.search ? find : null)), keys(el, 0, tile, o)), only = o.only.toLowerCase().split(',').map((s) => s.trim()).filter(Boolean); let all = [], on = []; el.classList.add('icons'); el.classList.toggle('nameless', !o.names);
      const place = ([, name]) => only.findIndex((w) => name.toLowerCase().includes(w));
      const show = () => { const words = find.value.trim().toLowerCase(); pad.draw((only.length ? all.filter((a) => place(a) >= 0).sort((a, b) => place(a) - place(b)) : all).filter(([, name]) => name.toLowerCase().includes(words)).map(([id, name]) => ({ app: id, title: o.names ? name : '', label: name, runs: on.includes(id), act: open(tile, id) }))); };
      return { resize: pad.resize, data(d) { ({ all, on } = d); show(); } };
    },
  });
  kind('dock', {
    name: 'Running apps', group: 'Apps', weight: 1.8, look: 'flow', about: 'The apps that are open. A tap brings one to the front', find: 'dock switch window', options: { names: [false, 'switch', 'Show their names'], quit: [false, 'switch', 'Holding one quits it'], ...lap.ICONS },
    demo: () => ({ on: APPS.slice(0, 5), front: APPS[0][0] }),
    make(el, o, tile) { el.append(tile.head()); const pad = keys(el, 0, tile, o); el.classList.add('icons'); el.classList.toggle('nameless', !o.names); return { resize: pad.resize, data: (d) => pad.draw(d.on.map(([id, name]) => ({ app: id, title: o.names ? name : '', label: name, on: id === d.front, act: open(tile, id), hold: o.quit && (() => tile.send({ type: 'quit', value: id }).then(() => toast(`${name}: ${t('asked to quit')}`)).catch(() => {})) }))) }; },
  });
  kind('usage', {
    name: 'Time per app', group: 'Apps', weight: 2.4, look: 'flow', about: 'How long each app was in front today, and the last seven days', find: 'screen time', options: { week: [true, 'switch', 'Show the last seven days'], names: [false, 'switch', 'Show their names'] },
    demo: () => ({ today: lap.day(), days: Array.from({ length: 7 }, (_, i) => { const d = new Date(); d.setDate(d.getDate() - 6 + i); const all = [5.2, 6.1, 4.4, 7, 2.1, 1.2, 3.6][i] * 3600; return { day: lap.day(d), all, apps: APPS.slice(0, 5).map(([id, name], n) => [id, name, Math.round(all * [.4, .25, .18, .1, .07][n])]) }; }) }),
    make(el, o, tile) {
      const sum = h('span'), week = h('div.bars'); el.append(tile.head(sum), ...(o.week ? [week] : [])); const draw = rows(el, '', tile); let before; el.classList.toggle('nameless', !o.names);
      return { data({ days, today }) {
        const now = days.find((d) => d.day === today), most = Math.max(1, ...days.map((d) => d.all)); text(sum, ago(now?.all ?? 0));
        const key = JSON.stringify(days.map((d) => [d.day, Math.round(d.all / most * 200)])); if (key !== before) before = key, week.replaceChildren(...days.map((d) => h('div', { title: ago(d.all) }, h('i', { style: `--n:${d.all / most}` }), h('small', {}, new Date(`${d.day}T12:00`).toLocaleDateString(lapWords.locale, { weekday: 'narrow' })))));
        now?.apps.length ? draw(now.apps.map(([app, name, s]) => ({ app, title: o.names ? name : '', label: name, value: ago(s), bar: s / now.apps[0][2] }))) : draw([{ title: t('Nothing yet today') }]);
      } };
    },
  });
  kind('clipboard', {
    name: 'Clipboard', group: 'Apps', weight: 2.2, look: 'flow', about: 'What was copied last. A tap copies it again', find: 'copy paste history', options: { private: [false, 'switch', 'Hide the text until it is tapped'] },
    demo: () => ({ list: ['https://example.com/tickets', 'Platform 4, 18:42', '#7099c0', 'Remember the charger'].map((text, i) => ({ n: 4 - i, text, at: Date.now() - i * 400000 })) }),
    make(el, o, tile) {
      el.append(tile.head()); el.style.setProperty('--lines', 2); const draw = rows(el), seen = new Set();
      const show = () => { const { list } = show.last; if (!list.length) return tile.none(t('Copy something on the Mac')); draw(list.map((c) => ({ title: o.private && !seen.has(c.n) ? '••••••••' : c.text, value: since(c.at), act: () => { if (o.private && !seen.has(c.n)) { seen.add(c.n); return show(); } tile.send({ type: 'copy', value: c.n }).then(() => toast(t('Copied'))).catch(() => {}); } }))); };
      return { data(d) { show.last = d; show(); }, tick() { if (show.last && Date.now() - (show.at ?? 0) > 20000) { show.at = Date.now(); show(); } } };
    },
  });
  kind('call', {
    name: 'Call', group: 'Apps', weight: 3, look: 'flow', about: 'Answer, hang up, and switch the microphone and the camera, in FaceTime, Zoom, Teams, WhatsApp, Meet and others', find: 'meeting phone facetime zoom teams meet whatsapp discord slack webex mute hang up answer decline',
    options: { hide: [false, 'switch', 'Only there during a call'], time: [true, 'switch', 'How long it has been going'] },
    demo: () => { const s = Math.floor(Date.now() / 1000) % 40; return s < 8 ? { is: 'rings', app: 'FaceTime', for: s, mic: true, camera: false, may: true } : { is: 'talks', app: 'FaceTime', for: s - 8, mic: true, camera: true, may: true }; },
    make(el, o, tile) {
      const time = h('span', { role: 'timer' }), words = h('h3'), app = h('p.soft'), foot = h('div.call-keys'); el.append(tile.head(time), h('div.call-now', {}, words, app), foot); let since = null, was;
      const tell = (type, value) => quietly(tile.send({ type, value })), key = (name, sign, act, cls = '', on) => h(`button${cls}`, { onclick: act, ...(on != null && { 'aria-pressed': `${on}` }) }, h('span.round', {}, icon(sign)), h('small', {}, t(name)));
      return {
        data({ is, app: who, for: s, mic, camera, may }) {
          since = is ? Date.now() - s * 1000 : null; el.classList.toggle('ringing', is === 'rings'); this.tick(); if (!is && o.hide) return tile.none(t('No call')); tile.none('');
          const now = [is, who, mic, camera, may].join(); if (now === was) return; was = now; if (is === 'rings') tile.news();
          text(words, t({ rings: 'Incoming call', talks: 'In a call' }[is] ?? 'No call')); text(app, is ? who : '');
          const sound = mic == null ? null : key(mic ? 'Microphone on' : 'Microphone off', mic ? 'mic' : 'mic off', () => tell('mic', !mic), '', mic);
          foot.replaceChildren(...[...(!may && is ? [h('button.allow', { onclick: () => tell('allow') }, t('Allow LapControls to press its buttons'))] : is === 'rings' ? [key('Answer', 'call', () => tell('answer'), '.yes'), key('Decline', 'hangup', () => tell('decline'), '.no')] : is ? [key(camera ? 'Camera on' : 'Camera off', 'camera', () => tell('camera'), '', camera), key('Hang up', 'hangup', () => tell('end'), '.no')] : []), sound].filter(Boolean).sort((a, b) => a.classList.contains('no') - b.classList.contains('no')));
        },
        tick() { text(time, o.time && since != null && !el.classList.contains('ringing') ? lap.clock((Date.now() - since) / 1000) : ''); },
      };
    },
  });
  kind('onair', {
    name: 'On air', group: 'Apps', weight: 1.2, about: 'Lights up while an app uses the microphone or the camera', find: 'microphone camera meeting recording', options: { words: ['On air', 'text', 'Words'], hide: [false, 'switch', 'Only there while it is on'] },
    demo: () => (Date.now() % 24000 < 12000 ? { mic: ['Meeting'], camera: true } : { mic: [], camera: false }),
    make(el, o, tile) {
      const words = h('b'), who = h('small'), signs = h('p'); el.append(h('div.sign', {}, signs, words, who));
      return { data({ mic, camera }) { const on = camera || mic.length; el.classList.toggle('live', !!on); if (!on && o.hide) return tile.none(t('Off air')); text(words, on ? o.words : t('Off air')); text(who, mic.filter(Boolean).join(', ')); signs.replaceChildren(...(on ? [mic.length && icon('mic'), camera && icon('camera')].filter(Boolean) : [icon('mic off')])); } };
    },
  });

  // ---- other programs
  kind('docker', {
    name: 'Docker', group: 'Apps', weight: 2.2, look: 'flow', about: 'Containers of Docker or Podman, and whether they run', find: 'podman containers compose', options: { running: [false, 'switch', 'Only those that run'], allow: [false, 'switch', 'Can be started and stopped from the device', { note: 'Stopping asks for a second tap.' }] },
    demo: () => [['web', 'shop', true, 'Up 3 hours'], ['database', 'shop', true, 'Up 3 hours'], ['worker', 'shop', false, 'Exited (0) 2 days ago']].map(([name, project, on, note]) => ({ name, project, on, note })),
    make(el, o, tile) {
      const sum = h('span'), draw = (el.append(tile.head(sum)), rows(el)), act = (type, name) => () => tile.send({ type, value: name }).catch(() => {});
      return { data(all) {
        const list = all.filter((c) => c.on || !o.running); text(sum, `${all.filter((c) => c.on).length} / ${all.length}`); if (!list.length) return tile.none(t('No containers'));
        draw(list.sort((a, b) => (a.project ?? '~').localeCompare(b.project ?? '~') || a.name.localeCompare(b.name)).map((c) => ({ color: c.on ? '#7fe0b0' : 'rgba(255,255,255,.4)', title: c.name, note: [c.project, c.note].filter(Boolean).join(', '), dim: !c.on, more: o.allow ? (c.on ? [['restart', 'Restart', act('restart', c.name)], ['stop', 'Stop', twice(act('stop', c.name))]] : [['play', 'Start', act('start', c.name)]]) : [] })));
      } };
    },
  });
  kind('command', {
    name: 'A command’s output', group: 'Apps', weight: 2, look: 'flow', about: 'Runs a command of yours now and then and shows what it prints', find: 'terminal shell script',
    options: { command: ['', 'lines', 'Command', { secret: true, hint: 'uptime', note: 'It runs on your Mac, in your own shell, for a minute at most.' }], every: [60, [1, 3600], 'Every (seconds)'], size: [14, [9, 40], 'Text size'], end: [false, 'switch', 'Keep the last line in sight'] },
    demo: () => ({ text: `$ uptime\n${new Date().toTimeString().slice(0, 5)}  up 3 days, 2:14, 1 user\n\n$ git log --oneline -3\n4c1e2aa Make the glass follow the page\n9b03d17 Round the corners\n17aa0c4 First light` }),
    make(el, o, tile) {
      const out = h('pre.term', { style: `font-size:${o.size}px` }); el.append(tile.head(h('button.round.small', { 'aria-label': t('Run it again'), onclick: () => tile.send({ type: 'again' }).catch(() => {}) }, icon('restart'))), out);
      return { data(d) { text(out, d.text.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '') || t('It printed nothing')); el.classList.toggle('late', !!d.failed); if (o.end) out.scrollTop = out.scrollHeight; } };
    },
  });
  kind('games', {
    name: 'Games', group: 'Apps', weight: 2.6, look: 'flow', about: 'Your games from Steam and the App Store with their covers', find: 'steam library play', options: { play: [true, 'switch', 'A tap starts the game'] },
    demo: () => ({ list: ['Orbit Garden', 'Tram Driver', 'Paper Lakes', 'Night Shift'].map((name, i) => ({ id: `steam:${i}`, name })) }),
    make(el, o, tile) { el.append(tile.head()); const pad = keys(el, 0, tile); el.classList.add('covers'); return { resize: pad.resize, data({ list }) { if (!list.length) return tile.none(t('No games were found')); pad.draw(list.map((g) => ({ app: g.id, title: g.name, act: o.play ? open(tile, g.id) : null }))); } }; },
  });
}
