'use strict';
// Tiles for what comes from elsewhere: webhooks, MQTT and Home Assistant.
{
  const { kind, h, t, text, icon, rows, keys, faders, figure, since, twice } = lap;
  const quietly = (promise) => promise.catch(() => {}); // the panel has said why already

  // ---- one value, whoever sends it
  const say = { hook: 'A webhook', mqtt: 'MQTT', home: 'Home Assistant' }, number = (v) => (v === '' || v == null || Number.isNaN(+v) ? null : +v);
  kind('value', {
    name: 'A value from elsewhere', group: 'Connections', weight: 1.4, about: 'Anything another program, a sensor or your home sends, as a number, ring, chart, list or words', find: 'webhook mqtt home assistant sensor api custom json number',
    title: (o) => (o.name ? o.name.split(/[/.]/).pop().replace(/_/g, ' ') : t('A value')),
    options: {
      from: ['hook', say, 'Comes from', { note: 'Set these up under Connections, on the left.' }], name: ['', (o) => `pick:${o.from ?? 'hook'}`, 'Which one', { note: 'The name it is sent under, its topic, or the thing in your home.' }],
      field: ['', 'text', 'Part of it', { hint: 'temperature', note: 'Only if it is made of several parts, such as “rooms.0.temperature”.' }],
      style: ['number', { number: 'Number or word', ring: 'Ring', bar: 'Bar', chart: 'Chart', list: 'List', text: 'Text' }, 'Looks like'],
      unit: ['', 'text', 'Unit', { hint: '°C', when: (o) => !['list', 'text'].includes(o.style) }], top: ['', 'text', 'Its highest value', { hint: '100', when: (o) => ['ring', 'bar', 'chart'].includes(o.style) }],
      high: ['', 'text', 'Turns red above', { when: (o) => !['list', 'text'].includes(o.style) }], low: ['', 'text', 'Turns red below', { when: (o) => !['list', 'text'].includes(o.style) }],
    },
    more: [['MQTT sensor', 'A value from a topic, over time', 'mqtt', 'chart'], ['Sensor of your home', 'A reading from Home Assistant as a ring', 'home', 'ring'], ['List from a webhook', 'Lines that a program of yours sends', 'hook', 'list'], ['Text from a webhook', 'Words that a program of yours sends', 'hook', 'text']].map(([name, about, from, style]) => ({ name, about, options: { from, style } })),
    demo: (o) => ({ value: o.style === 'text' ? 'The parcel is on its way and arrives today.' : 21.5, unit: '°C', top: 40, at: Date.now() / 1000 - 90, past: [19, 19.4, 20.1, 20, 20.8, 21.2, 21.5], items: [{ title: 'Front door', value: 'closed' }, { title: 'Washing machine', value: '12 min' }, { title: 'Parcel', value: 'today' }] }),
    make(el, o, tile) {
      const head = tile.head(), high = number(o.high), low = number(o.low); el.append(head);
      if (o.style === 'text') { const words = h('p.paper'); el.append(words); el.classList.add('flow', 'noted'); return { data(d) { text(words, d.value == null ? '' : typeof d.value === 'object' ? JSON.stringify(d.value) : `${d.value}`); } }; }
      if (o.style === 'list') {
        const draw = rows(el); el.classList.add('flow');
        return { data(d) { const all = Array.isArray(d.items) ? d.items : Array.isArray(d.value) ? d.value : []; tile.none(all.length ? '' : t('This value isn’t a list')); draw(all.slice(0, 60).map((it) => (it && typeof it === 'object' ? { title: `${it.title ?? it.name ?? ''}`, note: it.note ? `${it.note}` : '', value: it.value == null ? '' : `${it.value}` } : { title: `${it}` }))); } };
      }
      const draw = figure(el, o.style);
      return { data(d) {
        const v = d.value !== null && typeof d.value === 'object' ? JSON.stringify(d.value) : d.value, n = typeof v === 'number' ? v : null;
        draw({ value: v, unit: o.unit || d.unit || '', top: number(o.top) ?? d.top ?? (o.style === 'chart' ? 0 : 100), note: d.note || (d.at ? since(d.at * 1000) : ''), past: d.past ?? [], high: n != null && ((high != null && n > high) || (low != null && n < low)) });
      } };
    },
  });

  // ---- things of the home
  const SIGN = { light: 'bulb', switch: 'plug', input_boolean: 'power', fan: 'fan', cover: 'window', lock: 'lock', climate: 'heat', water_heater: 'heat', media_player: 'speaker', scene: 'star', script: 'play', automation: 'spark', button: 'record', input_button: 'record', vacuum: 'home', person: 'user', weather: 'part sun', camera: 'camera', humidifier: 'drop' };
  const STILL = ['sensor', 'binary_sensor', 'person', 'weather', 'sun', 'camera', 'device_tracker', 'zone', 'calendar', 'event', 'update']; // these only say something
  const RISKY = ['lock', 'alarm_control_panel'], thing = () => ({ entity: ['', 'pick:home', 'Which one', { hint: 'light.kitchen' }], name: ['', 'text', 'Its name here', { hint: 'As in Home Assistant' }], icon: ['', 'icon', 'Icon'] });
  kind('house', {
    name: 'Things of your home', group: 'Connections', weight: 3, look: 'flow', about: 'Lights, blinds, heating, locks and sensors from Home Assistant, to tap or to slide', find: 'home assistant smart light switch cover climate',
    options: { items: [[], 'items', 'Things', { of: thing, one: 'thing', called: (s) => s.name || s.entity || 'New thing', most: 40, note: 'Set up Home Assistant under Connections first.' }], style: ['keys', { keys: 'Keys to tap', faders: 'Sliders', list: 'A list' }, 'Looks like'] },
    more: [{ name: 'Dimmers and blinds', about: 'Lights, blinds and fans of your home with a slider for each', options: { style: 'faders' } }],
    demo: () => ({ items: [{ id: 'light.kitchen', name: 'Kitchen', state: 'on', on: true, level: 70 }, { id: 'light.desk', name: 'Desk lamp', state: 'off', on: false, level: 0 }, { id: 'cover.blinds', name: 'Blinds', state: 'open', on: true, level: 45 }, { id: 'lock.door', name: 'Front door', state: 'locked', on: false }, { id: 'climate.living', name: 'Living room', state: 'heat', on: true, level: 21 }, { id: 'sensor.outside', name: 'Outside', state: '14.2', unit: '°C' }] }),
    make(el, o, tile) {
      el.append(tile.head()); let all = []; const what = (id) => id.split('.')[0], sure = new Map(), warm = (it) => ['climate', 'water_heater'].includes(what(it.id));
      const mine = (it) => o.items.find((i) => i.entity === it.id) ?? {}, name = (it) => mine(it).name || it.name || it.id, sign = (it) => mine(it).icon || SIGN[what(it.id)] || 'dot';
      const says = (it) => (it.state == null ? t('Not found') : it.level != null && (it.on || warm(it)) ? `${Math.round(it.level)}${warm(it) ? '°' : ' %'}` : it.unit ? `${it.state} ${it.unit}` : t(`${it.state}`.replace(/_/g, ' ').replace(/^./, (c) => c.toUpperCase())));
      const flip = (it) => { const now = all.find((i) => i.id === it.id); if (now) { now.on = !now.on; show(); } quietly(tile.send({ type: 'set', value: { id: it.id } })); };
      const tap = (it) => { if (STILL.includes(what(it.id)) || it.state == null) return undefined; if (!RISKY.includes(what(it.id))) return () => flip(it); if (!sure.has(it.id)) sure.set(it.id, twice(() => flip(it))); return sure.get(it.id); };
      const pad = o.style === 'keys' ? keys(el) : null;
      const draw = pad ? (list) => pad.draw(list.map((it) => ({ title: name(it), icon: sign(it), on: !!it.on, note: says(it), act: tap(it) })))
        : o.style === 'list' ? ((lines) => (list) => lines(list.map((it) => ({ title: name(it), icon: sign(it), value: says(it), on: it.on ?? null, act: tap(it) }))))(rows(el))
        : ((slide) => (list) => slide(list.map((it) => ({ id: it.id, title: name(it), icon: sign(it), value: it.level ?? null, top: warm(it) ? 35 : 100, off: !it.on, label: t(it.on ? 'Turn off' : 'Turn on'), note: says(it) }))))(faders(el, (id, value) => { const it = all.find((i) => i.id === id); if (it) Object.assign(it, { level: value, on: value > 0 }); quietly(tile.send({ type: 'set', value: { id, value } })); }, (id) => tap(all.find((i) => i.id === id) ?? { id })?.()));
      const show = () => draw(all);
      return { resize: pad?.resize, data(d) { all = (d.items ?? []).map((it) => ({ ...it })); show(); } };
    },
  });

  kind('assist', {
    name: 'Ask your home', group: 'Connections', weight: 2, look: 'flow', about: 'Tell Home Assistant what to do in plain words, typed or with the microphone of your keyboard', find: 'home assistant voice assistant chat',
    make(el, o, tile) {
      const said = h('p.paper', { role: 'status' }, t('Such as “Turn off the lights in the kitchen”')), box = h('input', { type: 'text', 'aria-label': t('What should happen?'), placeholder: t('What should happen?'), enterkeyhint: 'send' });
      const go = async () => { const words = box.value.trim(); if (!words) return; box.value = ''; text(said, '…'); try { text(said, (await tile.send({ type: 'ask', value: words })) ?? ''); } catch { text(said, words); box.value = words; } };
      box.onkeydown = (e) => { if (e.key === 'Enter') go(); };
      el.append(tile.head(), said, h('div.asking', {}, box, h('button.round', { 'aria-label': t('Send'), onclick: go }, icon('right'))));
    },
  });
}
