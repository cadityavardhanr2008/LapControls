'use strict';
// Weather from Open-Meteo, the rain radar from RainViewer. Sun, moon and prayer times are worked out right here.
{
  const { kind, h, svg, t, text, icon, rows, circle, hour, say1, look, ago } = lap;
  const GROUP = 'Weather and sky', PLACE = [null, 'place', 'Place', { note: 'Leave it empty for the place that all tiles share.' }];
  const placeOf = (o, shared = look) => o.place ?? shared.place ?? null, near = (v) => Math.round(v * 100) / 100; // a kilometre is close enough, and nobody learns the street
  const NO_PLACE = 'Choose your place in the settings';

  // ---- weather
  const hoursNow = 'temperature_2m,weather_code,precipitation_probability,is_day', now = 'temperature_2m,apparent_temperature,relative_humidity_2m,is_day,precipitation,weather_code,wind_speed_10m,uv_index';
  const forecast = (o, _, __, shared) => { const p = placeOf(o, shared); return p && { every: 900, get: `https://api.open-meteo.com/v1/forecast?latitude=${near(p.lat)}&longitude=${near(p.lon)}&current=${now}&hourly=${hoursNow}&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=7` }; };
  function sky(code, day = 1) {
    if (code <= 1) return [day ? 'sun' : 'moon', code ? 'Mostly clear' : 'Clear']; if (code === 2) return [day ? 'part sun' : 'part moon', 'Some clouds']; if (code === 3) return ['cloud', 'Cloudy'];
    if (code < 50) return ['fog', 'Fog']; if (code < 60) return ['rain', 'Drizzle']; if (code < 70) return ['rain', code >= 65 ? 'Heavy rain' : 'Rain']; if (code < 80) return ['snow', 'Snow'];
    if (code < 83) return ['rain', 'Showers']; if (code < 90) return ['snow', 'Snow showers']; return ['storm', 'Thunderstorm'];
  }
  function demo() {
    const base = new Date(); base.setMinutes(0, 0, 0); const local = (d) => new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16), midnight = new Date(base); midnight.setHours(0);
    const hrs = Array.from({ length: 168 }, (_, i) => new Date(+midnight + i * 36e5)), days = Array.from({ length: 7 }, (_, i) => new Date(+midnight + i * 864e5)), codes = [2, 1, 61, 3, 0, 80, 1], heat = (d) => 17 + 6 * Math.sin((d.getHours() - 9) / 24 * 2 * Math.PI) + codes[Math.floor((d - midnight) / 864e5) % 7] / 40;
    return { utc_offset_seconds: -base.getTimezoneOffset() * 60, current: { temperature_2m: heat(base), apparent_temperature: heat(base) - 1, relative_humidity_2m: 58, is_day: +(base.getHours() > 6 && base.getHours() < 20), weather_code: 2, wind_speed_10m: 11, uv_index: 3.4, precipitation: 0 },
      hourly: { time: hrs.map(local), temperature_2m: hrs.map(heat), weather_code: hrs.map((d) => codes[Math.floor((d - midnight) / 864e5)]), precipitation_probability: hrs.map((_, i) => i * 7 % 60), is_day: hrs.map((d) => +(d.getHours() > 6 && d.getHours() < 20)) },
      daily: { time: days.map((d) => local(d).slice(0, 10)), weather_code: codes, temperature_2m_max: [23, 24, 19, 20, 25, 21, 24], temperature_2m_min: [13, 14, 12, 11, 13, 14, 12], precipitation_probability_max: [10, 5, 80, 30, 0, 65, 10] } };
  }
  const deg = (v) => say1(v, '°C').replace(/[CF]$/, '');

  kind('weather', {
    name: 'Weather', group: GROUP, weight: 2.4, look: 'flow', about: 'What it is like outside right now', demo, net: forecast,
    options: { place: PLACE, more: [['feels', 'wind', 'humidity'], { feels: 'Feels like', wind: 'Wind', humidity: 'Humidity', uv: 'UV index', rain: 'Chance of rain' }, 'Also show', { many: true }] },
    make(el, o, tile) {
      const temp = h('b'), words = h('p.date'), face = h('div.skyface'), more = h('div.facts'), place = placeOf(o); el.classList.add('weather');
      el.append(tile.head(), h('div.skynow', {}, face, h('div', {}, h('p.big', {}, temp), words)), more); if (tile.name === t('Weather') && place) text(el.firstChild, place.name);
      if (!place && lap.device) tile.none(t(NO_PLACE)); let was;
      return { data(d) {
        const c = d.current, [i, w] = sky(c.weather_code, c.is_day), n = Math.max(0, hourIndex(d)); text(temp, deg(c.temperature_2m)); text(words, t(w)); if (was !== i) { was = i; face.replaceChildren(icon(i)); }
        const facts = { feels: ['heat', deg(c.apparent_temperature), 'Feels like'], wind: ['wind', look.fahrenheit ? `${Math.round(c.wind_speed_10m / 1.609)} mph` : `${Math.round(c.wind_speed_10m)} km/h`, 'Wind'], humidity: ['drop', `${c.relative_humidity_2m}%`, 'Humidity'], uv: ['sun', c.uv_index.toFixed(0), 'UV index'], rain: ['rain', `${d.hourly.precipitation_probability[n] ?? 0}%`, 'Chance of rain'] };
        more.replaceChildren(...o.more.map((k) => h('span', { 'aria-label': t(facts[k][2]), title: t(facts[k][2]) }, icon(facts[k][0]), facts[k][1])));
      } };
    },
  });
  /** Where "now" is in the hours, by the clock of that place. */
  const hourIndex = (d) => { const there = new Date(Date.now() + d.utc_offset_seconds * 1000).toISOString().slice(0, 13); return d.hourly.time.findIndex((x) => x.startsWith(there)); };
  kind('forecast', {
    name: 'Forecast', group: GROUP, weight: 2.6, look: 'flow', about: 'The next seven days', demo, net: forecast,
    more: [{ name: 'Next hours', about: 'Hour by hour, with the chance of rain', options: { span: 'hours' } }],
    options: { span: ['days', { days: 'The next days', hours: 'The next hours' }, 'Show'], count: [7, [3, 12], 'How many'], place: PLACE },
    make(el, o, tile) {
      const slots = h('div.slots'); el.append(tile.head(), slots); if (tile.name === t('Forecast') && o.span === 'hours') text(el.firstChild, t('Next hours')); if (!placeOf(o) && lap.device) tile.none(t(NO_PLACE));
      return { data(d) {
        const slot = (label, i, big, small, rain) => h('div.slot', {}, h('span', {}, label), icon(i), h('b', {}, big), small ? h('span', {}, small) : null, h('small', {}, rain >= 10 ? `${rain}%` : ''));
        if (o.span === 'hours') { const at = Math.max(0, hourIndex(d)); slots.replaceChildren(...Array.from({ length: o.count }, (_, i) => { const n = at + i, [ic] = sky(d.hourly.weather_code[n], d.hourly.is_day[n]); return slot(i ? hour(d.hourly.time[n]) : t('Now'), ic, deg(d.hourly.temperature_2m[n]), '', d.hourly.precipitation_probability[n]); })); }
        else slots.replaceChildren(...d.daily.time.slice(0, o.count).map((x, n) => slot(n ? new Date(`${x}T12:00`).toLocaleDateString(lapWords.locale, { weekday: 'short' }) : t('Today'), sky(d.daily.weather_code[n])[0], deg(d.daily.temperature_2m_max[n]), deg(d.daily.temperature_2m_min[n]), d.daily.precipitation_probability_max[n])));
      } };
    },
  });
  kind('air', {
    name: 'Air quality', group: GROUP, weight: 1.9, look: 'flow', about: 'How clean the air is, with fine dust, ozone and UV', demo: () => ({ current: { european_aqi: 34, us_aqi: 41, pm2_5: 7.2, pm10: 13.1, ozone: 61, nitrogen_dioxide: 14, uv_index: 3.4 } }),
    options: { scale: ['eu', { eu: 'European', us: 'American' }, 'Scale'], place: PLACE },
    net: (o, _, __, shared) => { const p = placeOf(o, shared); return p && { every: 1800, get: `https://air-quality-api.open-meteo.com/v1/air-quality?latitude=${near(p.lat)}&longitude=${near(p.lon)}&current=european_aqi,us_aqi,pm2_5,pm10,ozone,nitrogen_dioxide,uv_index&timezone=auto` }; },
    make(el, o, tile) {
      const big = h('b'), words = h('small'), turn = circle(el, h('p.big', {}, big, words)); el.prepend(tile.head()); const draw = rows(el); el.classList.add('sided'); if (!placeOf(o) && lap.device) tile.none(t(NO_PLACE));
      return { data({ current: c }) {
        const v = o.scale === 'us' ? c.us_aqi : c.european_aqi, step = o.scale === 'us' ? 50 : 20, n = Math.min(4, Math.floor(v / step)); text(big, Math.round(v)); text(words, t(['Good', 'Fair', 'Moderate', 'Poor', 'Very poor'][n])); turn(v / (step * 6), ['#7ee0a1', '#c7e07e', '#ffd166', '#ff9f68', '#ff7a7a'][n]);
        draw([['PM2.5', c.pm2_5, 'µg'], ['PM10', c.pm10, 'µg'], [t('Ozone'), c.ozone, 'µg'], ['NO₂', c.nitrogen_dioxide, 'µg'], ['UV', c.uv_index, '']].map(([title, x, u]) => ({ title, value: `${x == null ? '–' : +x.toFixed(x < 10 ? 1 : 0)} ${u}`.trim() })));
      } };
    },
  });

  // ---- radar: a map of small pictures, with the rain of the last two hours over it
  kind('radar', {
    name: 'Rain radar', group: GROUP, weight: 3, about: 'Where it rained in the last two hours, and where it is heading', demo: () => ({ demo: true }),
    options: { zoom: [6, [4, 7], 'Closeness'], place: PLACE },
    net: (o, _, __, shared) => placeOf(o, shared) && { every: 300, get: 'https://api.rainviewer.com/public/weather-maps.json', allow: [{ start: 'https://tilecache.rainviewer.com/v2/radar/', as: 'image' }, { start: 'https://tile.openstreetmap.org/', as: 'image' }] },
    make(el, o, tile) {
      const map = h('div.map'), when = h('p.when'), place = placeOf(o), dot = h('i.here'); el.append(map, dot, when, h('small.credit', {}, 'RainViewer · © OpenStreetMap contributors')); if (!place) { if (lap.device) tile.none(t(NO_PLACE)); return {}; }
      const n = 2 ** o.zoom, X = (place.lon + 180) / 360 * n, s = Math.sin(place.lat * Math.PI / 180), Y = (.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * n, pictures = new Map();
      let w = 0, tall = 0, frames = [], made = '', at = 0, timer;
      const picture = (url) => { if (!pictures.has(url)) pictures.set(url, tile.fetch(url).catch(() => { pictures.delete(url); return ''; })); return pictures.get(url); };
      async function layer(url, cls) {
        const box = h(`div.${cls}`); map.append(box);
        await Promise.all(spots().map(async ([x, y]) => { const src = await picture(url(((x % n) + n) % n, y)); if (src) box.append(h('img', { src, alt: '', style: `left:${(x - X) * 256 + w / 2}px;top:${(y - Y) * 256 + tall / 2}px` })); }));
        return box;
      }
      const spots = () => { const out = []; for (let x = Math.floor(X - w / 512); x <= X + w / 512; x++) for (let y = Math.floor(Y - tall / 512); y <= Y + tall / 512; y++) if (y >= 0 && y < n) out.push([x, y]); return out; };
      async function draw() {
        const key = [w, tall, frames.map((f) => f.path)].join(); if (!w || !frames.length || key === made) return; made = key; map.replaceChildren(); clearInterval(timer);
        layer((x, y) => `https://tile.openstreetmap.org/${o.zoom}/${x}/${y}.png`, 'ground');
        const rain = await Promise.all(frames.map((f) => layer((x, y) => `https://tilecache.rainviewer.com${f.path}/256/${o.zoom}/${x}/${y}/2/1_1.png`, 'rain'))); if (key !== made) return;
        const show = () => { at = (at + 1) % (frames.length + 3); const i = Math.min(at, frames.length - 1); rain.forEach((r, j) => { r.style.opacity = +(i === j); }); text(when, hour(frames[i].time * 1000)); }; at = frames.length - 2; show();
        if (!look.still) timer = setInterval(() => { if (lapPanel.pages[lapPanel.page]?.el.contains(el)) show(); }, 700);
      }
      return { resize(a, b) { w = a; tall = b; draw(); }, data(d) { if (d.demo) { text(when, hour(Date.now())); return; } frames = d.radar.past.slice(-9); draw(); }, stop() { clearInterval(timer); } };
    },
  });

  // ---- sun and moon
  const R = Math.PI / 180, { sin, cos, tan, asin, acos, atan, atan2, abs } = Math, daysSince2000 = (d) => d / 864e5 - 10957.5;
  function sunSpot(d) { const n = daysSince2000(d), M = (357.5291 + .98560028 * n) * R, L = M + (1.9148 * sin(M) + .02 * sin(2 * M) + .0003 * sin(3 * M) + 282.9372) * R; return { n, M, L, dec: asin(sin(L) * sin(23.4397 * R)), ra: atan2(sin(L) * cos(23.4397 * R), cos(L)) }; }
  /** How high the sun stands over a place, in degrees. */
  function sunHeight(d, { lat, lon }) { const { n, dec, ra } = sunSpot(d), H = (280.16 + 360.9856235 * n + lon) * R - ra; return asin(sin(lat * R) * sin(dec) + cos(lat * R) * cos(dec) * cos(H)) / R; }
  /** When the sun is highest on the day of `d` there. */
  function noon(d, { lon }) { const mid = new Date(d); mid.setHours(12, 0, 0, 0); let at = +mid; for (let i = 0; i < 4; i++) { const { n, ra } = sunSpot(at); let H = ((280.16 + 360.9856235 * n + lon) * R - ra) / R % 360; if (H > 180) H -= 360; if (H < -180) H += 360; at -= H / 360.9856 * 864e5; } return at; }
  /** When the sun passes a height, before or after noon. Null on days when it never does. */
  function sunWhen(d, place, height, before) {
    const mid = noon(d, place); let high = mid, low = mid + (before ? -1 : 1) * 432e5;
    if (sunHeight(high, place) < height || sunHeight(low, place) > height) return null;
    for (let i = 0; i < 26; i++) { const m = (high + low) / 2; sunHeight(m, place) > height ? high = m : low = m; }
    return high;
  }
  function moon(d) {
    const { n, M, L } = sunSpot(d), m = (134.963 + 13.064993 * n) * R, D = (297.850 + 12.190749 * n) * R;
    const lon = 218.316 + 13.176396 * n + 6.289 * sin(m) + 1.274 * sin(2 * D - m) + .658 * sin(2 * D) - .186 * sin(M) + .214 * sin(2 * m), age = (((lon - L / R) % 360) + 360) % 360; // 0 is new, 180 is full
    return { age, lit: (1 - cos(age * R)) / 2, name: ['New moon', 'Waxing crescent', 'First quarter', 'Waxing gibbous', 'Full moon', 'Waning gibbous', 'Last quarter', 'Waning crescent'][Math.round(age / 45) % 8] };
  }
  function nextFull(d) { let at = +d; for (let i = 0; i < 6; i++) { let left = (180 - moon(at).age + 360) % 360; if (i && left > 180) left -= 360; at += left / 12.190749 * 864e5; } return at; }
  Object.assign(lap, { sunHeight, sunWhen, moon, noon });
  const clockOr = (at) => (at ? hour(at) : '–');

  kind('sun', {
    name: 'Sun', group: GROUP, weight: 2, look: 'flow', about: 'Where the sun is now, and when it rises and sets', options: { place: PLACE },
    make(el, o, tile) {
      const place = placeOf(o) ?? { lat: 48.2, lon: -new Date().getTimezoneOffset() / 4, name: '' }, path = svg('path', { class: 'way' }), sun = svg('circle', { r: 3.4, class: 'sun' }), up = h('span'), long = h('span'), down = h('span'); let shown;
      el.append(tile.head(), svg('svg', { viewBox: '0 0 100 46', class: 'sunway', 'aria-hidden': 'true' }, svg('path', { d: 'M2 30H98', class: 'edge' }), path, sun), h('div.facts', {}, up, long, down)); el.classList.add('sunny');
      return { tick(now) {
        const m = Math.floor(now / 60000); if (m === shown) return; shown = m; if (!placeOf(o) && lap.device) return tile.none(t(NO_PLACE)); tile.none('');
        const mid = noon(now, place), y = (at) => 30 - sunHeight(at, place) / 90 * 28 * 1.5, x = (at) => 50 + (at - mid) / 432e5 * 48;
        path.setAttribute('d', `M${Array.from({ length: 49 }, (_, i) => mid - 432e5 + i * 18e5).map((a) => `${x(a).toFixed(1)} ${y(a).toFixed(1)}`).join('L')}`);
        const at = Math.max(mid - 432e5, Math.min(mid + 432e5, +now)); sun.setAttribute('cx', x(at)); sun.setAttribute('cy', y(at)); sun.classList.toggle('down', sunHeight(at, place) < -.833);
        const a = sunWhen(now, place, -.833, true), b = sunWhen(now, place, -.833, false); text(up, `${t('Rises')} ${clockOr(a)}`); text(long, a && b ? ago((b - a) / 1000) : ''); text(down, `${t('Sets')} ${clockOr(b)}`);
      } };
    },
  });
  kind('moon', {
    name: 'Moon', group: GROUP, weight: 1.7, look: 'flow', about: 'Its shape tonight, and the next full moon',
    make(el, o, tile) {
      const lit = svg('path', { class: 'lit' }), name = h('b'), next = h('small'); let shown; el.classList.add('moony');
      el.append(tile.head(), svg('svg', { viewBox: '-50 -50 100 100', class: 'moonface', 'aria-hidden': 'true' }, svg('circle', { r: 46, class: 'shade' }), lit, svg('circle', { cx: -14, cy: -12, r: 9, class: 'sea' }), svg('circle', { cx: 13, cy: 6, r: 13, class: 'sea' }), svg('circle', { cx: -8, cy: 22, r: 6, class: 'sea' })), h('p.moonwords', {}, name, next));
      return { tick(now) {
        const m = Math.floor(now / 6e5); if (m === shown) return; shown = m; const p = moon(now), a = p.age * R, r = 46, bulge = abs(cos(a)) * r, growing = p.age < 180, half = growing ? 1 : 0, wide = cos(a) < 0 ? half : 1 - half;
        lit.setAttribute('d', `M0 ${-r}A${r} ${r} 0 0 ${half} 0 ${r}A${bulge} ${r} 0 0 ${wide} 0 ${-r}z`); text(name, t(p.name)); text(next, `${Math.round(p.lit * 100)}% · ${t('Full moon')} ${new Date(nextFull(+now)).toLocaleDateString(lapWords.locale, { day: 'numeric', month: 'short' })}`);
      } };
    },
  });

  // ---- prayer times
  const METHODS = { mwl: ['Muslim World League', 18, 17], isna: ['ISNA', 15, 15], egypt: ['Egyptian Authority', 19.5, 17.5], makkah: ['Umm al-Qura', 18.5, '90'], diyanet: ['Diyanet', 18, 17], karachi: ['Karachi', 18, 18] };
  function prayers(d, place, o) {
    const [, dawn, dusk] = METHODS[o.method] ?? METHODS.mwl, rise = sunWhen(d, place, -.833, true), set = sunWhen(d, place, -.833, false), mid = noon(d, place);
    let fajr = sunWhen(d, place, -dawn, true), isha = typeof dusk === 'string' ? set && set + dusk * 60000 : sunWhen(d, place, -dusk, false);
    if (rise && set) { // far north the sky may never get dark enough: then a share of the night counts
      const night = 864e5 - (set - rise), share = (angle) => (o.high === 'half' ? night / 2 : night * angle / 60);
      if (!fajr || rise - fajr > share(dawn)) fajr = rise - share(dawn); if (typeof dusk === 'number' && (!isha || isha - set > share(dusk))) isha = set + share(dusk);
    }
    const shadow = atan(1 / ((o.asr === 'hanafi' ? 2 : 1) + tan(abs(place.lat * R - sunSpot(mid).dec)))) / R;
    return [['Fajr', fajr], ...(o.sunrise ? [['Sunrise', rise]] : []), ['Dhuhr', mid + 60000], ['Asr', sunWhen(d, place, shadow, false)], ['Maghrib', set], ['Isha', isha]];
  }
  lap.prayers = prayers;
  kind('prayer', {
    name: 'Prayer times', group: 'Time', weight: 2.3, look: 'flow', about: 'Today’s five prayers, worked out on the device itself', find: 'islam muslim salah',
    options: { method: ['mwl', Object.fromEntries(Object.entries(METHODS).map(([k, [n]]) => [k, n])), 'Calculation'], asr: ['standard', { standard: 'Shafi’i, Maliki, Hanbali', hanafi: 'Hanafi' }, 'Asr'], high: ['angle', { angle: 'By angle', half: 'Middle of the night' }, 'In the far north'], sunrise: [true, 'switch', 'Show sunrise'], place: PLACE },
    make(el, o, tile) {
      const left = h('span'); el.append(tile.head(left)); const draw = rows(el);
      return { tick(now) {
        const place = placeOf(o); if (!place) return tile.none(t(NO_PLACE)); tile.none('');
        const list = prayers(now, place, o); let next = list.findIndex(([n, at]) => at > now && n !== 'Sunrise'), at = list[next]?.[1]; if (next < 0) { next = 0; at = prayers(new Date(+now + 864e5), place, o)[0][1]; }
        text(left, at ? t('{1} in {2}', t(list[next][0]), ago(Math.ceil((at - now) / 60000) * 60)) : ''); draw(list.map(([n, x], i) => ({ title: t(n), value: clockOr(x), on: i === next })));
      } };
    },
  });
}
