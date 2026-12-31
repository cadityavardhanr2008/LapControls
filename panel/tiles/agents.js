'use strict';
// Tiles about the programs that write code by themselves: which sessions are open, and how many tokens they used.
{
  const { kind, h, t, text, rows, since, toast, ring, icon, ago, circle } = lap;
  const short = (n) => new Intl.NumberFormat(lapWords.locale, { notation: 'compact', maximumFractionDigits: 1 }).format(n ?? 0);
  const model = (id = '') => (id.startsWith('claude-') ? id.slice(7).replace(/-\d{8}$/, '').replace(/-(\d+)-(\d+)/, ' $1.$2').replace(/^./, (c) => c.toUpperCase()) : id);
  const now = () => Date.now() / 1000, STATE = { busy: ['Working', '#57b889'], idle: ['Ready', '#9fb4b6'] }; // anything else waits for the person

  // ---- each AI in the colour of its logo, unless other ones are chosen
  const LOGO = { 'Claude Code': '#d97757', Codex: '#10a37f', OpenCode: '#cfcecd' }, tones = (state) => ({ hue: ['logo', { logo: 'Each AI in the colour of its logo', ...(state && { state }), look: 'As in Look, Colours', own: 'My colours' }, 'Colours'], ...Object.fromEntries(Object.entries(LOGO).map(([name, c]) => [`tone ${name}`, [c, 'color', name, { when: (o) => o.hue === 'own' }]])) });
  /** The colour of an AI in this tile. `else_` is what it is when the colours tell something else. */
  const tone = (o, who, else_) => (o.hue === 'state' ? else_ : o.hue === 'look' ? 'var(--glow)' : (o.hue === 'own' && o[`tone ${who}`]) || LOGO[who] || else_);

  kind('sessions', {
    name: 'AI sessions', group: 'AI', weight: 3.4, look: 'flow', about: 'Every open session of Claude Code, Codex and OpenCode: whether it works or waits for you, its model, tokens and how full its memory is', find: 'claude code codex opencode cursor gemini agents ai coding',
    options: { names: [true, 'switch', 'Show their titles', { note: 'Switched off, only the folder is shown.' }], tell: [false, 'switch', 'Ring when one is done or needs you'], ...tones('By whether it works: green, amber, grey') },
    demo: () => ({ list: [{ id: 'a', who: 'Claude Code', name: 'Checkout page', folder: 'shop', state: 'waiting', since: now() - 40, model: 'claude-opus-5-6', tokens: 412000, full: 121000 }, { id: 'b', who: 'Claude Code', name: 'Faster search', folder: 'api', state: 'busy', since: now() - 310, model: 'claude-sonnet-5-6', tokens: 186000, full: 64000 }, { id: 'c', who: 'Codex', name: '', folder: 'website', state: 'idle', since: now() - 1900, model: 'gpt-6-luna', tokens: 85000, full: 100485, room: 258400 }] }),
    make(el, o, tile) {
      const count = h('span'); el.append(tile.head(count)); const draw = rows(el); let before;
      return { data({ list }) {
        const name = (s) => (o.names && s.name) || s.folder || s.who, state = (s) => STATE[s.state] ?? ['Needs you', '#e0ae65'];
        text(count, list.length ? t('{1} of {2} working', list.filter((s) => s.state === 'busy').length, list.length) : ''); tile.none(list.length ? '' : t('No session is open'));
        draw(list.map((s) => ({ title: name(s), color: tone(o, s.who, state(s)[1]), dim: o.hue !== 'state' && s.state === 'idle', value: t(state(s)[0]), bar: s.room ? s.full / s.room : null,
          note: [name(s) === s.folder ? s.who : s.folder, since(s.since * 1000), model(s.model), `${short(s.tokens)} ${t('tokens')}`, s.full ? t('{1} in memory', short(s.full)) : ''].filter(Boolean).join(', ') })));
        const done = before && list.find((s) => before[s.id] === 'busy' && s.state !== 'busy'); before = Object.fromEntries(list.map((s) => [s.id, s.state]));
        if (done && o.tell) { ring('soft', 70); toast(`${name(done)}: ${t(state(done)[0])}`, 7000); tile.news(); }
      } };
    },
  });

  const SPAN = { hours: 'The last 5 hours', day: 'Today', week: 'The last 7 days', month: 'The last 30 days' };
  kind('tokens', {
    name: 'AI tokens', group: 'AI', weight: 2, look: 'flow', about: 'How many tokens Claude Code, Codex and OpenCode used, over time or by model', find: 'claude code codex usage quota ai', title: (o) => `${t('Tokens')}: ${t(SPAN[o.span]).toLowerCase()}`,
    options: { span: ['day', SPAN, 'Show'], style: ['bars', { bars: 'Over time', models: 'By model', number: 'Only the number' }, 'Looks like'], who: ['', { '': 'All of them', 'Claude Code': 'Claude Code', Codex: 'Codex', OpenCode: 'OpenCode' }, 'Of'], ...tones() },
    more: [{ name: 'Tokens by model', about: 'Which model used how many tokens this week', options: { span: 'week', style: 'models' } }, { name: 'Tokens this month', about: 'A bar for each of the last 30 days', options: { span: 'month' } }],
    demo(o) { const [parts, step] = { hours: [10, 1800], day: [24, 3600], week: [7, 86400], month: [30, 86400] }[o.span], bars = Array.from({ length: parts }, (_, i) => Math.round((Math.sin(i * 1.7) + 1.15) * 90000)); return { new: 1240000, kept: 38600000, out: 212000, bars, step, from: new Date().setHours(0, 0, 0, 0) / 1000 - (step === 86400 ? (parts - 1) * step : 0), models: [{ model: 'claude-opus-5-6', who: 'Claude Code', tokens: 980000 }, { model: 'claude-haiku-5-5', who: 'Claude Code', tokens: 330000 }, { model: 'gpt-6-luna', who: 'Codex', tokens: 142000 }] }; },
    make(el, o, tile) {
      const big = h('b'), facts = h('div.facts'), bars = h('div.bars'); el.append(tile.head(), h('p.big', {}, big, h('small', {}, t('tokens')))); let shown;
      const draw = o.style === 'models' ? rows(el) : null; if (o.style === 'bars') el.append(bars); el.append(facts);
      return { data(d) {
        const key = JSON.stringify(d); if (key === shown) return; shown = key; const all = d.new + d.out; text(big, short(all)); el.style.setProperty('--tone', tone(o, o.who || d.models[0]?.who, 'var(--glow)')); // bars of several AIs together take the one that did most
        facts.replaceChildren(...[['Read', d.new], ['Written', d.out], ['Remembered', d.kept]].map(([name, n]) => h('span', {}, `${t(name)} `, h('b', {}, short(n)))));
        draw?.(d.models.map((m) => ({ title: model(m.model) || m.who, note: m.who, color: tone(o, m.who, 'var(--glow)'), value: short(m.tokens), bar: m.tokens / Math.max(1, d.models[0].tokens) })));
        const most = Math.max(1, ...d.bars), label = (at, i) => { const when = new Date(at * 1000), n = d.bars.length; return d.step === 86400 ? (n === 7 ? when.toLocaleDateString(lapWords.locale, { weekday: 'narrow' }) : i % 7 === n % 7 - 1 ? when.getDate() : '') : i % (n === 24 ? 6 : 3) ? '' : n === 24 ? when.getHours() : when.toLocaleTimeString(lapWords.locale, { hour: 'numeric', minute: '2-digit' }); };
        if (o.style === 'bars') bars.replaceChildren(...d.bars.map((n, i) => h('div', { title: short(n) }, h('i', { style: `--n:${n / most}` }), h('small', {}, `${label(d.from + i * d.step, i)}`))));
      } };
    },
  });

  // ---- answering from here
  kind('asks', {
    name: 'Answer Claude and Codex', group: 'AI', weight: 3, look: 'flow', about: 'When Claude Code or Codex asks for permission or has a question, answer it here. Switch it on under Connections, on the left', find: 'allow deny approve permission reply claude code codex hooks ai',
    options: { tell: [true, 'switch', 'Ring and show a message when something waits'], size: [14, [10, 28], 'Text size'], ...tones() },
    demo: () => ({ list: [{ n: 1, who: 'Claude Code', folder: 'shop', kind: 'allow', tool: 'Bash', words: 'npm run build && npm test', note: 'Builds the shop and runs its tests', at: now() - 12, until: now() + 48 }, { n: 2, who: 'Codex', folder: 'website', kind: 'done', words: 'The header now folds on small screens.', at: now() - 5, until: now() + 55 }] }),
    make(el, o, tile) {
      const left = h('span'), who = h('p.asker'), body = h('div.asked', { style: `font-size:${o.size}px` }), foot = h('div.answers'); el.append(tile.head(left), h('div.asking-all', {}, who, body, foot)); let one, shown, busy;
      const send = async (value) => { if (busy) return; busy = true; try { await tile.send({ type: 'answer', value: { n: one.n, ...value } }); one = shown = null; tile.none(t('Nothing waits for you')); } catch { /* the panel has said why */ } busy = false; };
      const button = (words, act, cls = '') => h(`button${cls}`, { onclick: act }, t(words)), skip = () => button('Answer on the computer', () => send({ skip: true }), '.quietly');
      const line = (hint, go) => { const box = h('input', { type: 'text', 'aria-label': t(hint), placeholder: t(hint), enterkeyhint: 'send' }), done = () => go(box.value.trim()); box.onkeydown = (e) => { if (e.key === 'Enter') done(); }; return [h('div.asking', {}, box, h('button.round', { 'aria-label': t('Send'), onclick: done }, icon('right'))), box]; };
      const draw = {
        allow() {
          const [box, words] = line('Or say what to do instead', (say) => say && send({ allow: false, say }));
          body.append(h('pre.term', {}, one.words || one.tool)); if (one.note) body.prepend(h('p', {}, one.note));
          foot.append(h('div.two', {}, button('Allow', () => send({ allow: true }), '.main'), button('Don’t allow', () => send({ allow: false, say: words.value.trim() || undefined })), skip()), box);
        },
        ask() {
          const answers = {}, go = button('Send', () => send({ answers }), '.main'); go.disabled = true;
          const ready = () => { go.disabled = !one.questions.every((q) => answers[q.question]); };
          for (const q of one.questions ?? []) {
            const picked = new Set(), all = (q.options ?? []).map((c) => h('button.choice', { 'aria-pressed': 'false', onclick: () => {
              if (!q.multiSelect) picked.clear(); picked.has(c.label) ? picked.delete(c.label) : picked.add(c.label);
              all.forEach((b, i) => b.setAttribute('aria-pressed', picked.has(q.options[i].label))); answers[q.question] = [...picked].join(', '); own.value = ''; ready();
            } }, h('b', {}, c.label), c.description ? h('small', {}, c.description) : null));
            const own = h('input', { type: 'text', 'aria-label': `${t('Something else')}: ${q.question}`, placeholder: t('Something else'), oninput: () => { picked.clear(); all.forEach((b) => b.setAttribute('aria-pressed', 'false')); answers[q.question] = own.value.trim(); ready(); } });
            body.append(h('p', {}, q.question), h('div.choices', {}, all), h('div.asking', {}, own));
          }
          foot.append(h('div.two', {}, go, skip()));
        },
        done() { body.append(h('p.said', {}, one.words || t('It has finished'))); foot.append(line('What should it do next?', (say) => say && send({ say }))[0], h('div.two', {}, button('Nothing more', () => send({}), '.quietly'))); },
      };
      const count = () => { if (one) text(left, `${Math.max(0, Math.round(one.until - now()))} ${t('s')}`); };
      return {
        data({ list }) {
          const first = list[0]; el.classList.toggle('waits', !!first); if (!first) { one = shown = null; text(left, ''); body.replaceChildren(); foot.replaceChildren(); text(who, ''); return tile.none(t('Nothing waits for you')); }
          tile.none(''); if (first.n === shown) return; shown = first.n; one = first; body.replaceChildren(); foot.replaceChildren(); tile.news();
          who.style.setProperty('--dot', tone(o, first.who, 'var(--glow)')); text(who, [first.who, first.folder, first.kind === 'allow' ? first.tool : first.kind === 'done' ? t('has finished') : '', list.length > 1 ? `+${list.length - 1}` : ''].filter(Boolean).join(', ')); draw[first.kind](); count();
        },
        tick: count,
      };
    },
  });

  // ---- how much of a plan is left
  const windowName = (s) => (s === 18000 ? '5 hours' : s === 604800 ? '7 days' : ago(s));
  kind('limits', {
    name: 'AI limits', group: 'AI', weight: 2.2, look: 'flow', about: 'How much of your Claude and Codex plan is used up, when it starts again, and whether it will last', find: 'quota usage rate limit claude codex subscription plan',
    options: { style: ['rows', { rows: 'A list', rings: 'Rings', cards: 'Big numbers' }, 'Looks like'], left: [false, 'switch', 'Show what is left instead of what is used'], pace: [true, 'switch', 'Say whether it will last'], ...tones('By how much is used: green, amber, red') },
    more: [{ name: 'AI limits as rings', about: 'A ring for each limit of your plan', options: { style: 'rings' } }],
    demo: () => ({ list: [{ who: 'Claude Code', window: 18000, used: 62, resets: now() + 5400, at: now() }, { who: 'Claude Code', window: 604800, used: 38, resets: now() + 302400, at: now() }, { who: 'Codex', window: 18000, used: 12, resets: now() + 12600, at: now() }, { who: 'Codex', window: 604800, used: 71, resets: now() + 172800, at: now() }] }),
    make(el, o, tile) {
      el.append(tile.head()); const list = o.style === 'rows' ? rows(el) : null, box = h(`div.limits.${o.style}`); let made = []; if (!list) el.append(box);
      /** At this speed, when is it used up? Early in a window that says little, so then nothing is said. */
      const forecast = (l) => { const gone = l.window - (l.resets - now()); if (l.used >= 100) return t('Used up'); if (gone < l.window * .1 || !l.used) return ''; const end = gone * 100 / l.used - gone; return end > l.resets - now() ? t('Will last') : t('Used up in {1}', ago(end)); };
      const color = (l) => tone(o, l.who, l.used >= 90 ? '#f08a8a' : l.used >= 70 ? '#e0ae65' : '#57b889');
      return { data(d) {
        const all = d.list.map((l) => (l.resets < now() ? { ...l, used: 0, over: true } : l)); tile.none(all.length ? '' : t('Nothing is known yet. Switch on Claude’s limits under Connections. Codex tells its own once it is used'));
        const number = (l) => `${Math.round(o.left ? 100 - l.used : l.used)}%`, back = (l) => (l.over ? t('A new one has begun') : t('New in {1}', ago(l.resets - now()))), say = (l) => [back(l), o.pace && !l.over ? forecast(l) : ''].filter(Boolean).join(', ');
        if (list) return list(all.map((l) => ({ title: `${l.who}, ${t(windowName(l.window))}`, note: say(l), value: number(l), bar: (o.left ? 100 - l.used : l.used) / 100, color: color(l) })));
        const names = all.map((l) => l.who + l.window).join(); if (names !== box.dataset.of) { box.dataset.of = names; made = all.map(() => { const card = h('div'), big = h('b'), name = h('small'), note = h('small'); const turn = o.style === 'rings' ? circle(card, big) : null; if (!turn) card.append(big); card.append(name, note); return { card, big, name, note, turn }; }); box.replaceChildren(...made.map((m) => m.card)); }
        all.forEach((l, i) => { const m = made[i]; text(m.big, number(l)); text(m.name, `${l.who}, ${t(windowName(l.window))}`); text(m.note, say(l)); m.turn?.((o.left ? 100 - l.used : l.used) / 100, color(l)); if (!m.turn) m.big.style.color = color(l); });
      } };
    },
  });
}
