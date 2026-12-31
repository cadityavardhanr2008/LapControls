'use strict';
// OBS Studio and Spotify.
{
  const { kind, h, t, text, rows, faders, clock, listing, twice, icon } = lap, quietly = (p) => p?.catch(() => null);

  kind('obs', {
    name: 'OBS Studio', group: 'Sound', weight: 4, look: 'flow', about: 'Scenes, sound, streaming and recording in OBS', find: 'stream twitch youtube record scene broadcast live',
    options: { scenes: [true, 'switch', 'Scenes', { note: 'In OBS, switch on the server under Tools, WebSocket Server Settings. Its password goes into LapControls under Connections.' }], sounds: [true, 'switch', 'Loudness of every sound'], hidden: ['', 'lines', 'Without these sounds', { note: 'One name in a line.', when: (o) => o.sounds }], keys: [true, 'switch', 'Recording, replay and virtual camera'], stream: [false, 'switch', 'Start and stop the stream from the device', { note: 'It asks once more before it does.' }], turn: [false, 'switch', 'Choose the transition'] },
    more: [{ name: 'OBS scenes', about: 'Only the scenes, as large keys', options: { sounds: false, keys: false } }],
    demo: () => ({ on: true, scenes: ['Starting soon', 'Talk', 'Screen', 'Break'], scene: 'Talk', sounds: { Microphone: { muted: false, db: -4 }, 'Desktop sound': { muted: true, db: -12 } }, transitions: ['Cut', 'Fade'], transition: 'Fade', stream: { on: true, ms: 1860000 }, record: { on: false }, replay: { on: false }, camera: { on: false } }),
    make(el, o, tile) {
      const live = h('span'), scenes = h('div.scenes', { hidden: !o.scenes }), turns = h('div.chips', { hidden: !o.turn }), foot = h('div.chips.obs-keys'); el.append(tile.head(live), scenes, turns); const lines = lap.lines(o.hidden); let is = {}, at = 0, sent;
      const send = (type, value = null) => quietly(tile.send({ type, value })), draw = o.sounds ? faders(el, (name, v) => { is.sounds[name].db = db(v); send('volume', { name, db: db(v) }); }, (name, off) => { is.sounds[name].muted = off; show(); send('mute', { name, on: off }); }) : null; el.append(foot);
      const db = (v) => (v <= 0 ? -100 : 60 * (v / 100) ** .6 - 60), part = (d) => (d <= -60 ? 0 : ((d + 60) / 60) ** (1 / .6) * 100); // half the way is about half as loud
      const time = (x) => (x?.on ? clock(((x.ms ?? 0) + (x.paused ? 0 : performance.now() - at)) / 1000) : ''), tick = () => { const [on, words] = is.stream?.on ? [is.stream, 'Live'] : [is.record, is.record?.paused ? 'Paused' : 'Recording']; text(live, on?.on ? `${t(words)} ${time(on)}` : ''); live.classList.toggle('onair', !!on?.on); };
      const key = (words, on, act) => h('button', { 'aria-pressed': !!on, onclick: act }, t(words)), switched = (what, words, act = () => send(what)) => is[what] && key(words, is[what].on, () => { act(); });
      const show = () => {
        const now = JSON.stringify([is.scenes, is.scene, is.transition, is.transitions, ...['stream', 'record', 'replay', 'camera'].map((w) => [is[w]?.on, is[w]?.paused])]); tick();
        if (now !== sent) { sent = now;
          scenes.replaceChildren(...(is.scenes ?? []).map((name) => h('button', { 'aria-pressed': name === is.scene, onclick: () => { is.scene = name; show(); send('scene', { name }); } }, h('span', {}, name)))); turns.replaceChildren(...(is.transitions ?? []).map((name) => key(name, name === is.transition, () => { is.transition = name; show(); send('transition', { name }); })));
          foot.replaceChildren(...[o.stream && is.stream && key(is.stream.on ? 'End the stream' : 'Go live', is.stream.on, twice(() => send('stream'))), o.keys && switched('record', is.record?.on ? 'Stop recording' : 'Record'), o.keys && is.record?.on && key(is.record.paused ? 'Go on' : 'Pause', is.record.paused, () => send('pause')), o.keys && switched('replay', 'Replay'), o.keys && is.replay?.on && key('Save the replay', false, () => send('clip')), o.keys && switched('camera', 'Virtual camera')].filter(Boolean)); foot.hidden = !foot.childElementCount;
        }
        draw?.(Object.entries(is.sounds ?? {}).filter(([name]) => !lines.includes(name)).map(([name, s]) => ({ id: name, title: name, icon: s.muted ? 'mute' : 'volume', value: part(s.db ?? 0), off: !!s.muted, note: s.db <= -60 ? '−∞ dB' : `${(s.db ?? 0).toFixed(0)} dB` })));
      };
      return { data(d) { if (el.querySelector('input:active')) return; is = structuredClone(d); at = performance.now(); show(); }, tick };
    },
  });

  // ---- Spotify
  const API = 'https://api.spotify.com/v1/', ask = (path, more = {}) => ({ url: API + path, auth: 'spotify', ...more }), who = (x) => (x.artists ?? []).map((a) => a.name).join(', ') || x.owner?.display_name || x.show?.name || '', song = (name, artist, i) => ({ name, uri: `spotify:track:${i}`, artists: [{ name: artist }], duration_ms: 201000 }), SONGS = [song('Paper Lanterns', 'Night Ferry', 1), song('Copper Sky', 'The Field Notes', 2), song('Slow Harbour', 'Mira Vale', 3)];
  const SHOW = { playlists: 'My playlists', queue: 'What comes next', liked: 'Songs I like', devices: 'Where it plays', search: 'Search' }, PATH = { playlists: 'me/playlists?limit=50', queue: 'me/player/queue', liked: 'me/tracks?limit=50', devices: 'me/player/devices', search: '' };
  const KIND = { Computer: 'laptop', Smartphone: 'phone', Tablet: 'tablet', Speaker: 'speaker', TV: 'screen' };
  kind('spotify', {
    name: 'Spotify', group: 'Sound', weight: 2.8, look: 'flow', about: 'Your playlists, what comes next, the songs you like, where it plays, and search. Needs Spotify Premium', find: 'music playlist queue songs search liked',
    options: { show: ['playlists', SHOW, 'Show', { note: 'Sign in first, under Connections on the left. To start something, Spotify must be open somewhere.' }] }, title: (o) => (o.show === 'playlists' ? 'Spotify' : `Spotify: ${t(SHOW[o.show]).toLowerCase()}`),
    more: [{ name: 'Spotify queue', about: 'What comes next, and a heart for the song that plays', options: { show: 'queue' } }, { name: 'Spotify devices', about: 'Move the music to another speaker or phone', options: { show: 'devices' } }, { name: 'Spotify search', about: 'Find a song and play it', options: { show: 'search' } }],
    net: (o) => ({ every: { queue: 15, devices: 20, playlists: 600, liked: 300, search: 3600 }[o.show], get: PATH[o.show] ? [ask(PATH[o.show])] : [], calls: {
      open: ask('me/player/play', { method: 'PUT', body: { context_uri: '{value}' } }), play: ask('me/player/play', { method: 'PUT', body: { uris: '{value}' } }), move: ask('me/player', { method: 'PUT', body: { device_ids: ['{value}'], play: true } }), next: ask('me/player/queue?uri={value}', { method: 'POST', body: '' }), like: ask('me/library?uris={value}', { method: 'PUT', body: '' }), find: ask('search?type=track%2Cplaylist&limit=10&q={value}', { asks: true }),
    } }),
    demo: (o) => ({ playlists: { items: ['Morning coffee', 'Long drives', 'Focus'].map((name, i) => ({ name, uri: `spotify:playlist:${i}`, owner: { display_name: 'Mira' }, items: { total: 24 + i * 17 } })) }, queue: { currently_playing: SONGS[0], queue: SONGS.slice(1) }, liked: { items: SONGS.map((track) => ({ track })) }, devices: { devices: [{ id: 'a', name: 'Studio Mac', type: 'Computer', is_active: true, volume_percent: 60 }, { id: 'b', name: 'Kitchen', type: 'Speaker', volume_percent: 35 }] }, search: { tracks: { items: SONGS } } })[o.show],
    make(el, o, tile) {
      const count = h('span'), box = h('input', { type: 'search', 'aria-label': t('Find a song'), placeholder: t('Find a song'), enterkeyhint: 'search' }), note = h('p.soft'); el.append(tile.head(count)); if (o.show === 'search') el.append(h('div.asking', {}, box)); const draw = rows(el); let late;
      const call = (what, value, words) => quietly(tile.call(what, value).then(() => words && lap.toast(t(words)))), queue = (x) => ['plus', 'Play it next', () => call('next', x.uri, 'It comes next')], one = (x, i, all) => ({ title: x.name, note: who(x), value: x.duration_ms ? clock(x.duration_ms / 1000) : '', act: () => call('play', all.slice(i, i + 50).map((y) => y.uri)), more: [queue(x)] });
      const show = (d) => {
        let all = [];
        if (o.show === 'playlists') all = (d.items ?? []).filter(Boolean).map((p) => ({ title: p.name, note: `${p.items?.total ?? p.tracks?.total ?? ''} ${t('songs')}`, icon: 'music', act: () => call('open', p.uri) }));
        if (o.show === 'liked') { const songs = (d.items ?? []).map((i) => i.track).filter(Boolean); all = songs.map(one); }
        if (o.show === 'queue') { const now = d.currently_playing, next = (d.queue ?? []).slice(0, 20); all = [...(now ? [{ title: now.name, note: who(now), icon: 'play', on: true, act: () => tile.open(now.external_urls?.spotify), more: [['heart', 'I like this song', () => call('like', now.uri, 'Added to the songs you like')]] }] : []), ...next.map((x) => ({ title: x.name, note: who(x), value: x.duration_ms ? clock(x.duration_ms / 1000) : '' }))]; }
        if (o.show === 'devices') all = (d.devices ?? []).map((x) => ({ title: x.name, note: x.is_active ? t('Plays here') : '', icon: KIND[x.type] ?? 'cast', on: !!x.is_active, value: x.volume_percent == null ? '' : `${x.volume_percent}%`, act: () => call('move', x.id) }));
        if (o.show === 'search') { const songs = d.tracks?.items ?? []; all = [...songs.map(one), ...(d.playlists?.items ?? []).filter(Boolean).map((p) => ({ title: p.name, note: t('Playlist'), icon: 'list', act: () => call('open', p.uri) }))]; }
        draw(all); if (o.show !== 'search') tile.none(all.length ? '' : t({ queue: 'Nothing is playing in Spotify', devices: 'Spotify isn’t open anywhere' }[o.show] ?? 'Nothing is here yet'));
      };
      box.oninput = () => { clearTimeout(late); late = setTimeout(async () => { const words = box.value.trim(); if (!words) return show({}); const d = await quietly(tile.call('find', words)); if (d && box.value.trim() === words) show(d); }, 450); };
      return { data: show, stop() { clearTimeout(late); } };
    },
  });
}
