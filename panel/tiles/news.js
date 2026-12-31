'use strict';
// Money, news and the calendar.
{
  const { kind, h, t, text, rows, graph, since, hour, ago, lines, listing } = lap, NEWS = 'News and money', UP = '#57b889', DOWN = '#f08a8a';
  const money = (v, currency) => { const more = Math.abs(v) < 1 ? 4 : 2; try { return new Intl.NumberFormat(lapWords.locale, { style: 'currency', currency, currencyDisplay: 'narrowSymbol', minimumFractionDigits: 2, maximumFractionDigits: more }).format(v); } catch { return v.toFixed(more); } };

  // ---- prices
  const quote = (d) => { const r = d?.chart?.result?.[0]; if (!r) return null; const m = r.meta, past = (r.indicators?.quote?.[0]?.close ?? []).filter((v) => v != null), first = m.range === '1d' || !past.length ? m.chartPreviousClose ?? m.previousClose : past[0], now = m.regularMarketPrice; return { id: m.symbol, name: m.shortName ?? m.longName ?? m.symbol, now, past, change: first ? (now / first - 1) * 100 : 0, currency: m.currency }; };
  const made = (symbol, shortName, price, change, currency = 'USD') => ({ chart: { result: [{ meta: { symbol, shortName, currency, regularMarketPrice: price, chartPreviousClose: price / (1 + change / 100), range: '1d' }, indicators: { quote: [{ close: Array.from({ length: 40 }, (_, i) => price * (1 - change / 100 * (39 - i) / 39 + Math.sin(i * 1.7) * .002)) }] } }] } });
  kind('markets', {
    links: true, name: 'Markets', group: NEWS, weight: 2.4, look: 'flow', about: 'Prices of shares, indexes, crypto and currencies, with how they moved. Only to look at', find: 'stocks shares bitcoin crypto nifty nasdaq finance prices chart',
    options: { symbols: ['^GSPC\nAAPL\nBTC-USD', 'lines', 'Which', { hint: 'AAPL', note: 'The short name of each on Yahoo Finance, one in a line. Such as TCS.NS, ^NSEI, BTC-USD, EURUSD=X. Up to 12.' }], span: ['1d', { '1d': 'Today', '5d': 'Five days', '1mo': 'A month', '1y': 'A year' }, 'Over'], style: ['list', { list: 'A list', chart: 'Cards with charts' }, 'Looks like'] },
    more: [{ name: 'Crypto', about: 'Bitcoin, Ether and others', options: { symbols: 'BTC-USD\nETH-USD\nSOL-USD', style: 'chart' } }, { name: 'Indian shares', about: 'Nifty, Sensex and a few well-known companies', options: { symbols: '^NSEI\n^BSESN\nRELIANCE.NS\nTCS.NS' } }],
    net: (o) => { const all = lines(o.symbols).slice(0, 12); return all.length ? { every: 120, get: all.map((s) => `https://query1.finance.yahoo.com/v8/finance/chart/${encodeURIComponent(s.toUpperCase())}?range=${o.span}&interval=${{ '1d': '5m', '5d': '30m', '1mo': '1d', '1y': '1wk' }[o.span]}`) } : { problem: 'Write down what to follow in the settings' }; },
    demo: () => [made('^GSPC', 'S&P 500', 7012.4, .42), made('AAPL', 'Apple Inc.', 342.83, -.27), made('BTC-USD', 'Bitcoin USD', 118240, 1.9)],
    make(el, o, tile) {
      el.append(tile.head()); const draw = o.style === 'list' ? rows(el) : null, box = h('div.quotes'), cards = new Map(); if (!draw) el.append(box);
      return { data(d) {
        const all = [d].flat().map(quote).filter(Boolean), change = (q) => `${q.change >= 0 ? '+' : '−'}${Math.abs(q.change).toFixed(2)}%`; tile.none(all.length ? '' : t('Nothing was found under these names'));
        if (draw) return draw(all.map((q) => ({ title: q.name, note: `${q.id}, ${change(q)}`, value: money(q.now, q.currency), color: q.change >= 0 ? UP : DOWN, act: () => tile.open(`https://finance.yahoo.com/quote/${encodeURIComponent(q.id)}`), label: `${q.name} ${money(q.now, q.currency)} ${change(q)}` })));
        for (const [id, c] of cards) if (!all.some((q) => q.id === id)) { c.el.remove(); cards.delete(id); }
        for (const q of all) { let c = cards.get(q.id); if (!c) { c = { name: h('span'), now: h('b'), by: h('small') }; c.el = h('div', {}, c.name, c.now, c.by); c.line = graph(c.el); box.append(c.el); cards.set(q.id, c); } text(c.name, q.name); text(c.now, money(q.now, q.currency)); text(c.by, change(q)); c.el.style.setProperty('--glow', q.change >= 0 ? UP : DOWN); const low = Math.min(...q.past), high = Math.max(...q.past); c.line([q.past.map((v) => v - low + (high - low) * .15)], (high - low) * 1.25 || 1); }
      } };
    },
  });
  const CODES = (words) => [...new Set(`${words}`.toUpperCase().match(/[A-Z]{3}/g) ?? [])];
  listing('rates', {
    name: 'Exchange rates', group: NEWS, weight: 1.8, about: 'What your money is worth in other currencies, from the European Central Bank', find: 'currency dollar euro rupee convert', empty: 'No rates were found', options: { base: ['USD', 'text', 'From', { hint: 'USD' }], to: ['EUR, INR, GBP', 'text', 'To', { hint: 'EUR, INR' }], amount: [1, 'number', 'How much'] },
    net: (o) => { const base = CODES(o.base)[0], to = CODES(o.to).filter((c) => c !== base); return base && to.length ? { every: 3600, get: `https://api.frankfurter.dev/v1/latest?base=${base}&symbols=${to}` } : { problem: 'Write the currencies as three letters, such as USD' }; },
    demo: () => ({ base: 'USD', date: '2026-12-29', rates: { EUR: .938, INR: 93.57, GBP: .789 } }), list: (d, o) => Object.assign(Object.entries(d.rates ?? {}).map(([code, v]) => ({ title: new Intl.DisplayNames(lapWords.locale, { type: 'currency' }).of(code), note: `${o.amount} ${d.base}`, value: money(v * o.amount, code), icon: 'coin' })), { count: d.date ? new Date(`${d.date}T12:00`).toLocaleDateString(lapWords.locale, { day: 'numeric', month: 'short' }) : '' }),
  });

  // ---- news
  listing('hackernews', {
    links: true, name: 'Hacker News', group: NEWS, about: 'What programmers read right now. A tap opens it on your Mac', find: 'hn ycombinator news', empty: 'Nothing new', options: { what: ['front_page', { front_page: 'The front page', show_hn: 'Things people made', ask_hn: 'Questions' }, 'Show'], open: ['story', { story: 'What it is about', talk: 'What people say about it' }, 'A tap opens'] },
    net: (o) => ({ every: 300, get: `https://hn.algolia.com/api/v1/${o.what === 'front_page' ? 'search' : 'search_by_date'}?tags=${o.what}&hitsPerPage=30` }), demo: () => ({ hits: [['A tiny database in one file', 412, 180], ['Why old maps look the way they do', 265, 74], ['Show HN: I made a clock out of relays', 198, 51]].map(([title, points, num_comments], i) => ({ objectID: `${i}`, title, points, num_comments, url: 'https://example.com', created_at: new Date(Date.now() - (i + 2) * 5e6).toISOString() })) }),
    list: (d, o, tile) => (d.hits ?? []).map((s) => ({ title: s.title, note: [`${s.points ?? 0} ${t('points')}`, `${s.num_comments ?? 0} ${t('comments')}`, since(s.created_at)].join(', '), act: () => tile.open(o.open === 'story' && s.url || `https://news.ycombinator.com/item?id=${s.objectID}`) })),
  });
  /** What stands in a feed, whether it is RSS or Atom. */
  function feed(words) {
    if (typeof words !== 'string') return []; const doc = new DOMParser().parseFromString(words.trim(), 'text/xml'), of = (e, ...names) => { for (const n of names) { const x = [...e.children].find((c) => c.localName === n); if (x?.textContent.trim()) return x.textContent.trim(); } return ''; };
    const top = doc.querySelector('channel, feed'), plain = (w) => (/[<&]/.test(w) ? new DOMParser().parseFromString(w, 'text/html').body.textContent : w).trim(); if (!top) return [];
    return [...doc.querySelectorAll('item, entry')].map((e) => { const links = [...e.children].filter((c) => c.localName === 'link'), link = links.find((l) => (l.getAttribute('rel') ?? 'alternate') === 'alternate') ?? links[0]; return { title: plain(of(e, 'title')), url: link?.getAttribute('href') || link?.textContent.trim() || '', at: Date.parse(of(e, 'pubDate', 'published', 'updated', 'date')) || 0, from: plain(of(top, 'title')) }; }).filter((x) => x.title);
  }
  Object.assign(lap, { feed });
  listing('feeds', {
    links: true, name: 'News feeds', group: NEWS, weight: 2.6, about: 'The latest from newspapers, blogs and podcasts you follow. A tap opens it on your Mac', find: 'rss atom opml news blog podcast reader', empty: 'Nothing was found in these feeds',
    options: { urls: ['https://feeds.bbci.co.uk/news/world/rss.xml', 'feeds', 'Addresses of the feeds', { hint: 'https://…/rss', note: 'One in a line, up to 20. The list of another reader can be brought along as an OPML file.' }], count: [30, [5, 100, 5], 'How many'], ring: [false, 'switch', 'Ring when there is something new'] },
    net: (o) => { const all = lines(o.urls).filter((u) => /^https?:\/\//.test(u)).slice(0, 20); return all.length ? { every: 600, get: all.map((url) => ({ url, as: 'text' })) } : { problem: 'Write down the addresses of your feeds in the settings' }; },
    demo: () => ['City', 'Garden'].map((n, f) => `<rss><channel><title>${n} News</title>${[['Trams run all night from Monday', 'A bridge opens a year early'], ['What to plant in January', 'The oldest tree in the park']][f].map((x, i) => `<item><title>${x}</title><link>https://example.com</link><pubDate>${new Date(Date.now() - (i * 3 + f + 1) * 36e5).toUTCString()}</pubDate></item>`).join('')}</channel></rss>`),
    list(d, o, tile) { const all = [d].flat().flatMap(feed).sort((a, b) => b.at - a.at).slice(0, o.count), top = Math.max(0, ...all.map((x) => x.at)); if (o.ring && tile.newest && top > tile.newest) { lap.ring('soft', 70); tile.news(); } tile.newest = top; return all.map((x) => ({ title: x.title, note: [x.from, x.at ? since(x.at) : ''].filter(Boolean).join(', '), act: () => tile.open(x.url) })); },
  });

  // ---- the calendar
  const DAY = 864e5, DAYS = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];
  /** The time on a clock in some place, as a moment. What the clock shows is kept as if it were in UTC, so that days can be counted without summer time in the way. */
  function moment(wall, zone) {
    if (zone === 'UTC') return wall; const d = new Date(wall), here = +new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate(), d.getUTCHours(), d.getUTCMinutes(), d.getUTCSeconds()); if (!zone) return here;
    try { const f = new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }), off = (at) => { const p = Object.fromEntries(f.formatToParts(at).map(({ type, value }) => [type, +value])); return Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second) - at; }; const first = wall - off(wall); return wall - off(first); } catch { return here; } // Outlook writes names of its own: taken as the time here
  }
  /** Whether a rule like "every second Tuesday of the month" falls on a day. Both days are midnights in UTC. */
  function falls(r, day, start) {
    const d = new Date(day), s = new Date(start), every = +r.INTERVAL || 1, m = d.getUTCMonth(), y = d.getUTCFullYear(), by = r.BYDAY?.split(',').map((x) => /^([+-]?\d+)?(\w\w)$/.exec(x)).filter(Boolean).map(([, n, w]) => [+n || 0, DAYS.indexOf(w)]);
    if (r.BYMONTH && !r.BYMONTH.split(',').includes(`${m + 1}`)) return false;
    if (r.FREQ === 'DAILY') return Math.round((day - start) / DAY) % every === 0 && (!by || by.some(([, w]) => w === d.getUTCDay()));
    if (r.FREQ === 'WEEKLY') { const week = (x) => Math.floor((x / DAY + 3) / 7); return (week(day) - week(start)) % every === 0 && (by ? by.some(([, w]) => w === d.getUTCDay()) : d.getUTCDay() === s.getUTCDay()); }
    const long = new Date(Date.UTC(y, m + 1, 0)).getUTCDate(), months = (y - s.getUTCFullYear()) * 12 + m - s.getUTCMonth(); if (!['MONTHLY', 'YEARLY'].includes(r.FREQ) || (r.FREQ === 'MONTHLY' ? months % every : (y - s.getUTCFullYear()) % every || (!r.BYMONTH && m !== s.getUTCMonth()))) return false;
    const fits = (n) => { if (r.BYMONTHDAY && !r.BYMONTHDAY.split(',').some((x) => (+x < 0 ? long + +x + 1 : +x) === n)) return false; if (!by) return r.BYMONTHDAY ? true : n === s.getUTCDate(); const w = new Date(Date.UTC(y, m, n)).getUTCDay(); return by.some(([nth, x]) => x === w && (!nth || (nth > 0 ? Math.ceil(n / 7) === nth : Math.ceil((long - n + 1) / 7) === -nth))); };
    if (!fits(d.getUTCDate())) return false; if (!r.BYSETPOS) return true;
    const set = Array.from({ length: long }, (_, i) => i + 1).filter(fits), at = set.indexOf(d.getUTCDate()); return r.BYSETPOS.split(',').some((p) => (+p < 0 ? set.length + +p : +p - 1) === at);
  }
  /** Everything between two moments in the words of a calendar file, repeated as often as it says. */
  function calendar(words, from, to) {
    if (typeof words !== 'string') return []; const all = [], changed = new Map();
    const time = ([v, p]) => { const [, y, m, d, hr = 0, min = 0, sec = 0] = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d))?/.exec(v) ?? []; return { wall: Date.UTC(y, m - 1, d, hr, min, sec), zone: v.endsWith('Z') ? 'UTC' : /TZID="?([^";:]+)/.exec(p)?.[1], day: !v.includes('T') }; }, real = (x) => moment(x.wall, x.zone), clean = (v = '') => v.replace(/\\n/gi, ' ').replace(/\\([,;\\])/g, '$1');
    for (const part of words.replace(/\r?\n[ \t]/g, '').split('BEGIN:VEVENT').slice(1)) {
      const e = { out: [] }; for (const line of part.split('END:VEVENT')[0].split(/\r?\n/)) { const [, name, p, v] = /^([A-Z-]+)((?:;(?:[^:"]|"[^"]*")*)?):(.*)$/.exec(line) ?? []; if (name === 'EXDATE') e.out.push(...v.split(',').map((x) => real(time([x, p])))); else if (name && !e[name]) e[name] = [v, p]; }
      if (!e.DTSTART || e.STATUS?.[0] === 'CANCELLED' && !e['RECURRENCE-ID']) continue; const begin = time(e.DTSTART), [, sign, w, d, hr, min, sec] = /^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(e.DURATION?.[0] ?? '') ?? [];
      const long = Math.max(0, e.DTEND ? real(time(e.DTEND)) - real(begin) : e.DURATION && !sign ? ((+w || 0) * 7 + (+d || 0)) * DAY + ((+hr || 0) * 3600 + (+min || 0) * 60 + (+sec || 0)) * 1000 : begin.day ? DAY : 0);
      if (e['RECURRENCE-ID']) { const id = `${e.UID?.[0]} ${real(time(e['RECURRENCE-ID']))}`; changed.set(id, true); if (e.STATUS?.[0] === 'CANCELLED') continue; }
      const add = (wall) => { const at = moment(wall, begin.zone); if (at + Math.max(long, 1) > from && at < to && !e.out.includes(at)) all.push({ title: clean(e.SUMMARY?.[0]) || '–', where: clean(e.LOCATION?.[0]), at, end: at + long, day: begin.day, id: e['RECURRENCE-ID'] ? '' : `${e.UID?.[0]} ${at}` }); };
      const r = e.RRULE && Object.fromEntries(e.RRULE[0].split(';').map((x) => x.split('='))); if (!r) { add(begin.wall); continue; }
      const midnight = Math.floor(begin.wall / DAY) * DAY, within = begin.wall - midnight, end = r.UNTIL ? time([r.UNTIL, '']) : null, until = end ? moment(end.wall + (end.day ? DAY - 1 : 0), end.zone ?? begin.zone) : Infinity; let left = +r.COUNT || Infinity;
      for (let day = r.COUNT ? midnight : Math.max(midnight, Math.floor((from - long) / DAY) * DAY - DAY); day <= to + DAY && left > 0; day += DAY) if (day === midnight || falls(r, day, midnight)) { left--; if (moment(day + within, begin.zone) <= until) add(day + within); }
    }
    return all.filter((x) => !changed.has(x.id)).sort((a, b) => a.at - b.at);
  }
  Object.assign(lap, { calendar });
  kind('agenda', {
    name: 'Agenda', group: 'Time', weight: 2.4, look: 'flow', about: 'What is next in your Google, iCloud or Outlook calendar', find: 'calendar events meetings appointments ics ical google outlook',
    options: { calendars: [[], 'items', 'Calendars', { secret: true, one: 'calendar', most: 10, called: (c) => c.name || 'New calendar', of: () => ({ name: ['', 'text', 'Name'], url: ['', 'text', 'Its private address', { hint: 'https://…/basic.ics', note: 'Google: Settings of the calendar, “Secret address in iCal format”. Outlook: Publish a calendar, ICS. iCloud: share it as a public calendar.' }], color: ['#7099c0', 'color', 'Colour'] }), note: 'The addresses stay on this Mac. The device only gets the events.' }], days: [7, [1, 60], 'Days ahead'], style: ['list', { list: 'A list', next: 'Only the next one, large' }, 'Looks like'], day: [true, 'switch', 'Also what lasts all day'] },
    net(o, s) { const all = (s.calendars ?? []).filter((c) => c.url); return all.length ? { every: 600, get: all.map((c) => ({ url: c.url.replace(/^webcal:/, 'https:'), as: 'calendar', mark: `COLOR:${c.color || '#7099c0'}` })) } : { problem: 'Add the address of your calendar in this tile’s settings' }; },
    demo: () => { const at = (min) => new Date(Date.now() + min * 6e4).toISOString().replace(/[-:]|\.\d+/g, ''); return [['Lunch with Jonas', 40, 60, 'Corner Café'], ['Plan the week', 190, 45, ''], ['Dentist', 1500, 30, 'Mill Street 4'], ['Choir', 2900, 90, 'Town hall']].map(([name, from, long, where], i) => `BEGIN:VEVENT\nUID:${i}\nDTSTART:${at(from)}\nDTEND:${at(from + long)}\nSUMMARY:${name}\nLOCATION:${where}\nEND:VEVENT`).join('\n'); },
    make(el, o, tile) {
      const count = h('span'), big = h('b'), note = h('p.note'), left = h('p.soft'); let data = []; el.append(tile.head(count)); const draw = o.style === 'list' ? rows(el) : null; if (!draw) { el.append(h('div.nextup', {}, left, big, note)); }
      const when = (x) => { const d = new Date(x.at), n = Math.round((new Date(d).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / DAY), day = n <= 0 ? t('Today') : n === 1 ? t('Tomorrow') : d.toLocaleDateString(lapWords.locale, n < 7 ? { weekday: 'long' } : { weekday: 'short', day: 'numeric', month: 'short' }); return x.day ? day : `${day} ${hour(x.at)}${x.end > x.at ? `–${hour(x.end)}` : ''}`; };
      const until = (x) => (x.day ? '' : x.at <= Date.now() ? t('Now') : x.at - Date.now() < DAY / 2 ? t('in {1}', ago((x.at - Date.now()) / 1000)) : '');
      const show = () => {
        const now = Date.now(), all = data.flatMap((words) => calendar(words, now, now + o.days * DAY).map((x) => ({ ...x, color: /^COLOR:(#\w+)/.exec(words)?.[1] ?? '#7099c0' }))).filter((x) => o.day || !x.day).sort((a, b) => a.at - b.at); tile.none(all.length ? '' : t('Nothing is planned')); text(count, all.length ? `${all.length}` : '');
        if (draw) return draw(all.slice(0, 60).map((x) => ({ title: x.title, note: [when(x), x.where].filter(Boolean).join(', '), value: until(x), color: x.color, on: x.at <= now && !x.day || undefined })));
        const x = all.find((e) => !e.day) ?? all[0]; if (x) { text(big, x.title); text(left, until(x) || when(x)); text(note, [until(x) && when(x), x.where].filter(Boolean).join(', ')); }
      };
      let minute = 0; return { data(d) { data = [d].flat(); show(); }, tick() { const m = Math.floor(Date.now() / 6e4); if (m !== minute && data.length) { minute = m; show(); } } };
    },
  });
}
