'use strict';
// Things at home that answer over the network: websites, the router, storage, printers, lamps, film servers, cameras and photos.
{
  const { kind, h, t, text, rows, graph, circle, faders, since, ago, short, lines, base, listing, twice, icon } = lap, GROUP = 'Computer', HOME = 'Connections', GOOD = '#57b889', BAD = '#f08a8a', WAIT = '#e0ae65', quietly = (p) => p?.catch(() => null);
  const size = (bytes) => { const [n, unit] = bytes >= 1e12 ? [bytes / 1e12, 'TB'] : bytes >= 1e9 ? [bytes / 1e9, 'GB'] : [bytes / 1e6, 'MB']; return `${n.toFixed(n < 10 ? 1 : 0)} ${unit}`; }, host = (url) => { try { return new URL(base(url)).host.replace(/^www\./, ''); } catch { return url; } };
  const OWN = [false, 'switch', 'It has a certificate it made itself', { secret: true, note: 'Then nobody vouches that it really is this computer. Only for one in your own home.' }], URL_ = (hint, more = {}) => ['', 'text', 'Address', { secret: true, hint, ...more }], TOKEN = (name, note, more = {}) => ['', 'password', name, { secret: true, note, ...more }], CONTROL = (words) => [false, 'switch', words];
  const MISSING = { problem: 'Add its address and its key in this tile’s settings' };

  // ---- websites
  listing('sites', {
    links: true, name: 'Websites', group: HOME, about: 'Whether websites and servers answer, and how fast', find: 'uptime status monitor ping server down', empty: 'Nothing was found',
    options: { urls: ['https://example.com', 'lines', 'Addresses', { hint: 'https://example.com', note: 'One in a line, up to 12. Your Mac opens each of them every minute.' }], ring: [false, 'switch', 'Ring when one stops answering'] },
    net: (o) => { const all = lines(o.urls).slice(0, 12); return all.length ? { every: 60, get: all.map((url) => ({ url: base(url), as: 'status' })) } : { problem: 'Write down the addresses in the settings' }; },
    demo: (o) => lines(o.urls).map((_, i) => ({ status: 200, ms: 84 + i * 31 })),
    list(d, o, tile) {
      const all = [d].flat(), names = lines(o.urls), good = (s) => s.status >= 200 && s.status < 400, down = all.filter((s) => !good(s)).length;
      if (o.ring && tile.down != null && down > tile.down) { lap.ring('soft', 70); tile.news(); } tile.down = down;
      return Object.assign(all.map((s, i) => ({ title: host(names[i] ?? ''), note: good(s) ? t('Answers') : s.status ? `${t('Error')} ${s.status}` : t('Doesn’t answer'), value: good(s) ? `${s.ms} ms` : '', color: good(s) ? s.ms > 1500 ? WAIT : GOOD : BAD, act: () => tile.open(base(names[i])) })), { count: down ? `${down} ${t('down')}` : '' });
    },
  });

  // ---- the router
  const SOAP = (path, service, action) => ({ path, headers: { 'content-type': 'text/xml; charset="utf-8"', soapaction: `urn:schemas-upnp-org:service:${service}:1#${action}` }, method: 'POST', as: 'text', body: `<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:${action} xmlns:u="urn:schemas-upnp-org:service:${service}:1"/></s:Body></s:Envelope>` });
  kind('router', {
    name: 'FRITZ!Box', group: HOME, weight: 2, look: 'flow', about: 'How much your FRITZ!Box sends and receives, and how long it has been online', find: 'router internet speed wifi network avm',
    options: { url: ['http://fritz.box:49000', 'text', 'Address', { secret: true, note: 'In the FRITZ!Box, under Home Network, Network Settings, “Transmit status information over UPnP” must be on. It needs no password.' }] },
    net(o, s) { const at = base(s.url || 'http://fritz.box:49000'), ask = ({ path, ...r }) => ({ url: `${at}/igdupnp/control/${path}`, ...r }); return { every: 3, get: [ask(SOAP('WANCommonIFC1', 'WANCommonInterfaceConfig', 'GetAddonInfos')), ask(SOAP('WANCommonIFC1', 'WANCommonInterfaceConfig', 'GetCommonLinkProperties')), ask(SOAP('WANIPConn1', 'WANIPConnection', 'GetStatusInfo'))] }; },
    demo: () => ['<NewByteReceiveRate>5400000</NewByteReceiveRate><NewByteSendRate>640000</NewByteSendRate>', '<NewLayer1DownstreamMaxBitRate>250000000</NewLayer1DownstreamMaxBitRate>', '<NewConnectionStatus>Connected</NewConnectionStatus><NewUptime>412000</NewUptime>'],
    make(el, o, tile) {
      const down = h('b'), up = h('b'), foot = h('span'), past = [[], []]; el.append(tile.head(foot)); const draw = graph(el); el.append(h('div.speeds', {}, h('p', {}, down, ` ${t('down')}`), h('p', {}, up, ` ${t('up')}`)));
      return { data(d) {
        const words = [d].flat().filter((x) => typeof x === 'string').join(''), of = (name) => new RegExp(`<${name}>([^<]*)`).exec(words)?.[1], rate = [+of('NewByteReceiveRate') || 0, +of('NewByteSendRate') || 0]; if (!words) return tile.none([d].flat()[0]?.problem ?? t('Nothing was found'));
        tile.none(''); rate.forEach((r, i) => { past[i].push(r); if (past[i].length > 60) past[i].shift(); }); if (past[0].length === 1) past.forEach((p) => p.unshift(p[0])); const speed = (r) => `${(r * 8 / 1e6).toFixed(r > 1.25e6 ? 0 : 1)} Mbit/s`;
        text(down, speed(rate[0])); text(up, speed(rate[1])); draw(past, Math.max(125000, ...past.flat()) * 1.15); const on = of('NewConnectionStatus') === 'Connected'; text(foot, on ? t('Online for {1}', ago(+of('NewUptime'))) : t('Offline'));
      } };
    },
  });

  // ---- storage and servers
  const UNRAID = '{ array { state capacity { kilobytes { used total } } disks { name temp status } } docker { containers { names state } } }';
  kind('nas', {
    name: 'Home server', group: HOME, weight: 2.4, look: 'flow', about: 'TrueNAS, Unraid or Proxmox: its storage, its disks and what runs on it', find: 'nas truenas unraid proxmox storage disks vm server',
    options: { from: ['proxmox', { proxmox: 'Proxmox', truenas: 'TrueNAS', unraid: 'Unraid' }, 'It runs'], url: URL_('https://192.168.1.10:8006'), token: TOKEN('API key', 'Proxmox: “user@pam!name=secret”, from Datacenter, Permissions, API Tokens. TrueNAS: from the menu of your user. Unraid: from Settings, Management Access. A key that may only read is enough to look.'), own: OWN, allow: [false, 'switch', 'Start and shut down machines from the device', { when: (o) => o.from === 'proxmox' }] },
    net(o, s) {
      if (!s.url || !s.token) return MISSING; const at = base(s.url), own = !!s.own;
      if (o.from === 'unraid') return { every: 15, get: { url: `${at}/graphql`, method: 'POST', headers: { 'x-api-key': s.token }, body: { query: UNRAID }, own } };
      if (o.from === 'truenas') return { every: 30, get: ['pool', 'alert/list'].map((w) => ({ url: `${at}/api/v2.0/${w}`, headers: { authorization: `Bearer ${s.token}` }, own })) };
      const headers = { authorization: `PVEAPIToken=${s.token}` }; return { every: 10, get: { url: `${at}/api2/json/cluster/resources`, headers, own }, calls: o.allow ? Object.fromEntries(['start', 'shutdown'].map((w) => [w, { url: `${at}/api2/json/nodes/{node}/{type}/{vmid}/status/${w}`, method: 'POST', headers, own }])) : {} };
    },
    demo: (o) => (o.from === 'truenas' ? [[{ name: 'tank', size: 16e12, allocated: 9.4e12, status: 'ONLINE', healthy: true }], []] : o.from === 'unraid' ? { data: { array: { state: 'STARTED', capacity: { kilobytes: { used: 8.2e9, total: 12e9 } }, disks: [{ name: 'disk1', temp: 34, status: 'DISK_OK' }, { name: 'disk2', temp: 36, status: 'DISK_OK' }] }, docker: { containers: [{ names: ['/library'], state: 'RUNNING' }] } } } : { data: [{ type: 'node', node: 'attic', status: 'online', cpu: .18, mem: 21e9, maxmem: 64e9 }, { type: 'qemu', vmid: 101, node: 'attic', name: 'home', status: 'running', cpu: .06, mem: 3e9, maxmem: 4e9 }, { type: 'lxc', vmid: 102, node: 'attic', name: 'books', status: 'stopped', maxmem: 1e9 }, { type: 'storage', storage: 'fast', node: 'attic', status: 'available', disk: 4e11, maxdisk: 1e12 }] }),
    make(el, o, tile) {
      const count = h('span'), draw = (el.append(tile.head(count)), rows(el));
      return { data(d) {
        let all; const full = (used, of) => ({ bar: of ? used / of : 0, note: t('{1} of {2}', size(used), size(of)), color: used / of > .9 ? BAD : used / of > .8 ? WAIT : GOOD });
        if (o.from === 'truenas') { const [pools, alerts] = d; if (!Array.isArray(pools)) return tile.none(pools?.problem ?? t('Nothing was found')); all = [...pools.map((p) => ({ title: p.name, value: p.healthy ? t('Healthy') : p.status, ...full(p.allocated ?? 0, p.size ?? 0), ...(!p.healthy && { color: BAD }) })), ...(Array.isArray(alerts) ? alerts : []).filter((a) => !a.dismissed).map((a) => ({ title: a.formatted ?? a.text, icon: 'bell' }))]; }
        else if (o.from === 'unraid') { const a = d.data?.array; if (!a) return tile.none(d.errors?.[0]?.message ?? t('Nothing was found')); const k = a.capacity.kilobytes; all = [{ title: t('Storage'), value: a.state === 'STARTED' ? t('Running') : a.state, ...full(k.used * 1024, k.total * 1024) }, ...a.disks.map((x) => ({ title: x.name, note: x.temp ? `${x.temp} °C` : '', value: x.status === 'DISK_OK' ? '' : x.status, color: x.status === 'DISK_OK' ? GOOD : BAD })), ...(d.data.docker?.containers ?? []).map((c) => ({ title: c.names[0]?.replace(/^\//, ''), value: c.state === 'RUNNING' ? t('Running') : t('Stopped'), dim: c.state !== 'RUNNING', icon: 'layers' }))]; }
        else {
          const rank = { node: 0, qemu: 1, lxc: 1, storage: 2 }, on = (x) => x.status === 'running' || x.status === 'online'; all = (d.data ?? []).filter((x) => x.type in rank && !x.template).sort((a, b) => rank[a.type] - rank[b.type] || on(b) - on(a)).map((x) => (x.type === 'storage' ? { title: x.storage, ...full(x.disk ?? 0, x.maxdisk ?? 0) } : {
            title: x.name ?? x.node, color: on(x) ? GOOD : '#858e98', dim: !on(x), value: on(x) ? `${Math.round((x.cpu ?? 0) * 100)}%` : t('Stopped'), note: on(x) ? t('{1} of {2}', size(x.mem ?? 0), size(x.maxmem ?? 0)) : x.node, bar: on(x) ? x.cpu ?? 0 : null,
            more: o.allow && x.vmid ? [on(x) ? ['power', 'Shut down', twice(() => quietly(tile.call('shutdown', { node: x.node, type: x.type, vmid: x.vmid })))] : ['play', 'Start', () => quietly(tile.call('start', { node: x.node, type: x.type, vmid: x.vmid }))]] : [],
          }));
        }
        tile.none(all.length ? '' : t('Nothing was found')); draw(all);
      } };
    },
  });

  // ---- the 3D printer
  kind('printer', {
    name: '3D printer', group: HOME, weight: 2.4, look: 'flow', about: 'How far a print is, how long it still takes and how hot it is. For Klipper with Moonraker, and OctoPrint', find: 'klipper moonraker octoprint mainsail fluidd print',
    options: { from: ['moonraker', { moonraker: 'Klipper (Moonraker)', octoprint: 'OctoPrint' }, 'It runs'], url: URL_('http://printer.local'), token: TOKEN('API key', 'Klipper in your own home mostly needs none.'), allow: CONTROL('Pause and stop a print from the device') },
    net(o, s) {
      if (!s.url || (o.from === 'octoprint' && !s.token)) return MISSING; const at = base(s.url), headers = s.token ? { 'x-api-key': s.token } : {};
      if (o.from === 'octoprint') return { every: 4, get: ['job', 'printer'].map((w) => ({ url: `${at}/api/${w}`, headers })), calls: o.allow ? { pause: { url: `${at}/api/job`, method: 'POST', headers, body: { command: 'pause', action: 'pause' } }, resume: { url: `${at}/api/job`, method: 'POST', headers, body: { command: 'pause', action: 'resume' } }, cancel: { url: `${at}/api/job`, method: 'POST', headers, body: { command: 'cancel' } } } : {} };
      return { every: 4, get: { url: `${at}/printer/objects/query?print_stats&display_status&extruder&heater_bed`, headers }, calls: o.allow ? Object.fromEntries(['pause', 'resume', 'cancel'].map((w) => [w, { url: `${at}/printer/print/${w}`, method: 'POST', headers }])) : {} };
    },
    demo: (o) => (o.from === 'octoprint' ? [{ state: 'Printing', job: { file: { name: 'lighthouse.gcode' } }, progress: { completion: 42, printTimeLeft: 5100 } }, { temperature: { tool0: { actual: 211, target: 210 }, bed: { actual: 60, target: 60 } } }] : { result: { status: { print_stats: { state: 'printing', filename: 'lighthouse.gcode', print_duration: 3700 }, display_status: { progress: .42 }, extruder: { temperature: 211, target: 210 }, heater_bed: { temperature: 60, target: 60 } } } }),
    make(el, o, tile) {
      const part = h('b'), left = h('small'), name = h('p.file'), heat = h('div.facts'), foot = h('div.answers', { hidden: !o.allow }), state = h('span'); el.append(tile.head(state)); const turn = circle(el, h('div.inside', {}, part, left)); el.append(name, heat, foot); el.classList.add('printing'); let was;
      const read = (d) => {
        if (o.from === 'octoprint') { const [job, p] = d, on = /print|paus/i.test(job.state ?? ''); return job.problem ? job : { state: /paus/i.test(job.state) ? 'paused' : on ? 'printing' : 'ready', file: job.job?.file?.name, part: (job.progress?.completion ?? 0) / 100, left: job.progress?.printTimeLeft, heat: [p.temperature?.tool0, p.temperature?.bed].map((x) => x && [x.actual, x.target]) }; }
        const s = d.result?.status; if (!s) return { problem: t('Nothing was found') }; const p = s.display_status?.progress ?? 0, spent = s.print_stats?.print_duration ?? 0; return { state: { printing: 'printing', paused: 'paused' }[s.print_stats?.state] ?? (s.print_stats?.state === 'complete' ? 'done' : 'ready'), file: s.print_stats?.filename, part: p, left: p > .02 ? spent / p - spent : null, heat: [s.extruder, s.heater_bed].map((x) => x && [x.temperature, x.target]) };
      };
      return { data(d) {
        const p = read(d); if (p.problem) return tile.none(t(p.problem)); tile.none(''); const busy = ['printing', 'paused'].includes(p.state);
        text(state, t({ printing: 'Printing', paused: 'Paused', done: 'Done', ready: 'Ready' }[p.state])); text(part, busy ? `${Math.round(p.part * 100)}%` : p.state === 'done' ? '100%' : '–'); text(left, busy && p.left ? t('{1} left', ago(p.left)) : ''); turn(busy ? p.part : p.state === 'done' ? 1 : 0, p.state === 'paused' ? WAIT : ''); text(name, busy || p.state === 'done' ? p.file?.replace(/\.gcode$/i, '') ?? '' : '');
        heat.replaceChildren(...['Nozzle', 'Bed'].map((n, i) => p.heat[i] && h('span', {}, `${t(n)} `, h('b', {}, `${Math.round(p.heat[i][0])}°`), p.heat[i][1] ? ` / ${Math.round(p.heat[i][1])}°` : '')).filter(Boolean));
        if (o.allow && was !== p.state) foot.replaceChildren(...(busy ? [h('div.two', {}, p.state === 'paused' ? h('button.main', { onclick: () => quietly(tile.call('resume')) }, t('Go on')) : h('button', { onclick: () => quietly(tile.call('pause')) }, t('Pause')), h('button', { onclick: twice(() => quietly(tile.call('cancel'))) }, t('Stop the print')))] : []));
        if (was === 'printing' && p.state !== 'paused' && p.state !== 'printing') tile.news(); was = p.state;
      } };
    },
  });

  // ---- lamps without a hub program
  kind('lamps', {
    name: 'Lamps', group: HOME, weight: 2, look: 'flow', about: 'Elgato key lights and Philips Hue lamps, directly. With Home Assistant, use “My home” instead', find: 'elgato key light hue philips brightness',
    options: { from: ['elgato', { elgato: 'Elgato lights', hue: 'Philips Hue' }, 'Which'], lights: ['', 'lines', 'Their addresses', { secret: true, hint: '192.168.1.40', note: 'One in a line. The Elgato Control Center shows them.', when: (o) => o.from === 'elgato' }], url: ['', 'text', 'Address of the bridge', { secret: true, hint: '192.168.1.2', when: (o) => o.from === 'hue' }], token: TOKEN('User name of the bridge', 'The bridge makes one: see “Get started” at developers.meethue.com.', { when: (o) => o.from === 'hue' }) },
    net(o, s) {
      if (o.from === 'hue') return s.url && s.token ? { every: 5, get: `${base(s.url)}/api/${encodeURIComponent(s.token)}/lights`, calls: { set: { url: `${base(s.url)}/api/${encodeURIComponent(s.token)}/lights/{id}/state`, method: 'PUT', body: '{state}' } } } : MISSING;
      const all = lines(s.lights ?? '').slice(0, 8).map((a) => `${base(/:\d+$/.test(a) ? a : `${a}:9123`)}/elgato/lights`); return all.length ? { every: 5, get: all, calls: Object.fromEntries(all.map((url, i) => [`set${i}`, { url, method: 'PUT', body: { numberOfLights: 1, lights: ['{value}'] } }])) } : MISSING;
    },
    demo: (o) => (o.from === 'hue' ? { 1: { name: 'Desk', state: { on: true, bri: 180, reachable: true } }, 2: { name: 'Shelf', state: { on: false, bri: 90, reachable: true } } } : [{ lights: [{ on: 1, brightness: 34, temperature: 213 }] }, { lights: [{ on: 0, brightness: 20, temperature: 250 }] }]),
    make(el, o, tile) {
      let all = []; el.append(tile.head());
      const change = (id, new_) => { const l = all.find((x) => x.id === id); if (!l) return; Object.assign(l, new_); show(); quietly(o.from === 'hue' ? tile.call('set', { id, state: { on: l.on, ...(l.on && { bri: Math.max(1, Math.round(l.level * 2.54)) }) } }) : tile.call(`set${id}`, { on: +l.on, brightness: Math.max(3, Math.round(l.level)) })); };
      const draw = faders(el, (id, value) => change(id, { level: value, on: value > 0 }), (id, off) => change(id, { on: !off })), show = () => draw(all.map((l) => ({ id: l.id, title: l.name, icon: 'bulb', value: l.gone ? null : l.on ? l.level : 0, off: !l.on, label: t(l.on ? 'Turn off' : 'Turn on'), note: l.gone ? t('Doesn’t answer') : l.on ? `${Math.round(l.level)}%` : t('Off') })));
      return { data(d) {
        if (d?.[0]?.error) return tile.none(d[0].error.description); if (el.querySelector('input:active')) return; // not under the finger
        all = o.from === 'hue' ? Object.entries(d).map(([id, l]) => ({ id, name: l.name, on: l.state.on, level: (l.state.bri ?? 254) / 2.54, gone: !l.state.reachable })) : [d].flat().map((l, i) => ({ id: `${i}`, name: `${t('Light')} ${i + 1}`, on: !!l.lights?.[0]?.on, level: l.lights?.[0]?.brightness ?? 0, gone: !l.lights })); tile.none(all.length ? '' : t('Nothing was found')); show();
      } };
    },
  });

  // ---- who watches what
  listing('mediaserver', {
    name: 'Film server', group: HOME, weight: 2, about: 'What is being watched on your Jellyfin or Plex server', find: 'jellyfin plex emby movies streaming', empty: 'Nobody is watching',
    options: { from: ['jellyfin', { jellyfin: 'Jellyfin', plex: 'Plex' }, 'It runs'], url: URL_('http://192.168.1.10:8096'), token: TOKEN('API key', 'Jellyfin: Dashboard, API Keys. Plex: see “Finding an authentication token” in its support pages.'), own: OWN, allow: [false, 'switch', 'Pause from the device', { when: (o) => o.from === 'jellyfin' }] },
    net(o, s) { if (!s.url || !s.token) return MISSING; const at = base(s.url), own = !!s.own, headers = o.from === 'plex' ? { 'x-plex-token': s.token, accept: 'application/json' } : { authorization: `MediaBrowser Token="${s.token}"` }; return { every: 10, get: { url: at + (o.from === 'plex' ? '/status/sessions' : '/Sessions?activeWithinSeconds=600'), headers, own }, calls: o.allow && o.from === 'jellyfin' ? { pause: { url: `${at}/Sessions/{value}/Playing/PlayPause`, method: 'POST', headers, own } } : {} }; },
    demo: (o) => (o.from === 'plex' ? { MediaContainer: { Metadata: [{ title: 'Low Tide', grandparentTitle: 'The Lighthouse Shift', duration: 2.6e6, viewOffset: 9e5, User: { title: 'Mira' }, Player: { title: 'TV', state: 'playing' } }] } } : [{ Id: 'a', UserName: 'Mira', DeviceName: 'TV', NowPlayingItem: { Name: 'Low Tide', SeriesName: 'The Lighthouse Shift', RunTimeTicks: 2.6e10 }, PlayState: { PositionTicks: 9e9, IsPaused: false } }]),
    list: (d, o, tile) => (o.from === 'plex' ? (d.MediaContainer?.Metadata ?? []).map((m) => ({ title: [m.grandparentTitle, m.title].filter(Boolean).join(': '), note: [m.User?.title, m.Player?.title].filter(Boolean).join(', '), value: m.Player?.state === 'paused' ? t('Paused') : '', bar: m.duration ? m.viewOffset / m.duration : 0, icon: 'play' }))
      : (Array.isArray(d) ? d : []).filter((s) => s.NowPlayingItem).map((s) => ({ title: [s.NowPlayingItem.SeriesName, s.NowPlayingItem.Name].filter(Boolean).join(': '), note: [s.UserName, s.DeviceName].filter(Boolean).join(', '), value: s.PlayState?.IsPaused ? t('Paused') : '', bar: s.NowPlayingItem.RunTimeTicks ? (s.PlayState?.PositionTicks ?? 0) / s.NowPlayingItem.RunTimeTicks : 0, icon: 'play', more: o.allow ? [[s.PlayState?.IsPaused ? 'play' : 'pause', s.PlayState?.IsPaused ? 'Play' : 'Pause', () => quietly(tile.call('pause', s.Id))]] : [] }))),
  });

  // ---- pictures from cameras and albums
  kind('cameras', {
    name: 'Cameras', group: HOME, weight: 3, look: 'cameras', about: 'Still pictures from cameras in your home, renewed every few seconds', find: 'webcam security door snapshot',
    options: { cameras: [[], 'items', 'Cameras', { secret: true, one: 'camera', most: 6, called: (c) => c.name || 'New camera', of: () => ({ name: ['', 'text', 'Name'], url: ['', 'text', 'Address of its still picture', { hint: 'http://192.168.1.30/snapshot.jpg' }], user: ['', 'text', 'Name to sign in, if it asks for one'], password: ['', 'password', 'Password'] }) }], every: [5, [1, 60], 'A new picture every (seconds)'], fill: [true, 'switch', 'Fill the tile'] },
    net(o, s) { const all = (s.cameras ?? []).filter((c) => c.url); return all.length ? { every: o.every, get: all.map((c) => ({ url: base(c.url), as: 'image', headers: c.user ? { authorization: `Basic ${btoa(unescape(encodeURIComponent(`${c.user}:${c.password ?? ''}`)))}` } : {} })) } : { problem: 'Add a camera in this tile’s settings' }; },
    demo: () => ['#31576a', '#4a5a45'].map((c) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 90"><rect width="160" height="90" fill="${c}"/><path d="M0 70 50 45 90 62 130 40 160 55V90H0z" fill="#0008"/></svg>`)}`),
    make(el, o, tile) { const box = h('div.shots'); el.append(box); return { data(d) { const all = [d].flat(); box.style.setProperty('--fit', o.fill ? 'cover' : 'contain'); box.dataset.n = all.length; while (box.children.length > all.length) box.lastChild.remove(); all.forEach((x, i) => { let f = box.children[i]; if (!f) box.append(f = h('figure', {}, h('img', { alt: '' }), h('figcaption'))); const good = typeof x === 'string'; f.firstChild.hidden = !good; if (good && f.firstChild.src !== x) f.firstChild.src = x; text(f.lastChild, good ? '' : x?.problem ?? ''); }); } }; },
  });
  kind('immich', {
    name: 'Immich photos', group: 'Everyday', weight: 3, look: 'cameras', about: 'Photos from your own Immich server, one after the other', find: 'pictures album gallery self hosted',
    options: { url: URL_('http://192.168.1.10:2283'), token: TOKEN('API key', 'In Immich, under Account Settings, API Keys. It needs asset.read and asset.view. The photos only go from your server through this Mac to your device.'), album: ['', 'text', 'Only this album', { hint: 'https://…/albums/…', note: 'Its address in the browser.' }], every: [20, [5, 300, 5], 'A new one every (seconds)'], fill: [true, 'switch', 'Fill the tile'], when: [true, 'switch', 'Say when and where it was'] },
    net(o, s) { if (!s.url || !s.token) return MISSING; const at = `${base(s.url)}/api/`, headers = { 'x-api-key': s.token }, album = /[0-9a-f-]{36}/.exec(o.album)?.[0]; return { every: 1800, get: { url: `${at}search/random`, method: 'POST', headers, body: { size: 100, type: 'IMAGE', withExif: true, ...(album && { albumIds: [album] }) } }, calls: { photo: { asks: true, url: `${at}assets/{value}/thumbnail?size=preview`, headers, as: 'image' } } }; },
    demo: () => [{ id: 'demo', localDateTime: '2025-08-14T10:00:00Z', exifInfo: { city: 'Harbour Town' } }],
    make(el, o, tile) {
      const img = h('img', { alt: '' }), said = h('figcaption'), box = h('div.shots', { 'data-n': 1 }, h('figure', {}, img, said)); el.append(box); box.style.setProperty('--fit', o.fill ? 'cover' : 'contain'); let all = [], n = -1, last = 0;
      const next = async () => { if (!all.length) return; last = Date.now(); const a = all[n = (n + 1) % all.length], src = a.id === 'demo' ? lap.cover(['#22242c', '#4d536b', '#8b93b3', '#e0e2ea']) : await quietly(tile.send({ type: 'call', name: 'photo', value: a.id }, true)); if (!src) return; img.src = src; text(said, o.when ? [a.exifInfo?.city, new Date(a.localDateTime).toLocaleDateString(lapWords.locale, { month: 'long', year: 'numeric', timeZone: 'UTC' })].filter(Boolean).join(', ') : ''); };
      box.onclick = next; return { data(d) { all = (Array.isArray(d) ? d : d.assets?.items) ?? []; n = -1; tile.none(all.length ? '' : t('No photos were found')); next(); }, tick() { if (Date.now() - last > o.every * 1000) next(); } }; // only while somebody looks
    },
  });
}
