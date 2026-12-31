'use strict';
// Tiles that work the Mac: keys and macros, sound, and a trackpad with its keyboard.
{
  const { kind, h, svg, t, text, icon, keys, faders, circle, clock, act, ring, toast, app, state, cover, twice } = lap;
  const { on } = lapWords;
  const quietly = (promise) => promise.catch(() => {}); // the panel has said why already

  // ---- what a key can do. The settings window makes its forms from this; keys.rs does it.
  const HOW = { toggle: 'Switch between on and off', on: 'Switch on', off: 'Switch off' };
  const PERCENT = (at, name) => ({ value: [at, [0, 100], name, { note: 'A key that slides uses its own value instead.' }] });
  const POSES = { full: 'The whole screen', centre: 'The middle', next: 'The next display', left: 'Left half', right: 'Right half', top: 'Top half', bottom: 'Bottom half', 'top left': 'Top left', 'top right': 'Top right', 'bottom left': 'Bottom left', 'bottom right': 'Bottom right', 'left third': 'Left third', 'middle third': 'Middle third', 'right third': 'Right third', 'left two thirds': 'Left two thirds', 'right two thirds': 'Right two thirds' };
  const DOES = {
    open: ['Open a program', { app: ['', 'list:apps', 'Program', { none: 'Choose one' }] }, 'window'],
    quit: ['Quit a program', { app: ['', 'list:apps', 'Program', { none: 'Choose one' }] }, 'cross'],
    address: ['Open a file, folder or website', { to: ['', 'text', 'What to open', { hint: 'https://… or ~/Documents' }] }, 'globe'],
    press: ['Press keys', { keys: ['', 'combo', 'Keys', { note: 'Click, then press them. Press again to add more.' }], app: ['', 'list:apps', 'Bring this program to the front first', { none: 'None' }] }, 'keyboard'],
    type: ['Type text', { text: ['', 'lines', 'Text'] }, 'pen'],
    media: ['Music', { what: ['toggle', { toggle: 'Play or pause', next: 'Next song', previous: 'Previous song', back: 'Back 15 seconds', forward: 'Forward 15 seconds', again: 'Start the song again', shuffle: 'Shuffle', repeat: 'Repeat' }, 'What'] }, 'music'],
    volume: ['Mac volume', { how: ['toggle', { toggle: 'Mute or unmute', up: 'Louder', down: 'Quieter', set: 'Set it to', mute: 'Mute', unmute: 'Unmute' }, 'What'], value: [50, [0, 100], 'How much', { when: (s) => ['up', 'down', 'set'].includes(s.how) }] }, 'volume'],
    app: ['Volume of one program', { app: ['', 'list:apps', 'Program', { none: 'Choose one' }], ...PERCENT(50, 'Volume') }, 'sliders'],
    mic: ['Microphone', { how: ['toggle', HOW, 'What'] }, 'mic'],
    output: ['Choose the speakers', { to: ['', 'list:outputs', 'Speakers', { none: 'Choose them' }] }, 'speaker'],
    input: ['Choose the microphone', { to: ['', 'list:inputs', 'Microphone', { none: 'Choose one' }] }, 'mic'],
    sound: ['Play a sound', { file: [on('Glass', 'Chimes', 'Bell'), 'list:sounds', 'Sound', { none: on('Glass', 'Chimes', 'Bell') }], path: ['', 'text', 'Or your own file', { hint: '~/Music/horn.mp3' }], loud: [100, [0, 100], 'Volume'] }, 'bell'],
    sleep: ['Stop the music later', { value: [30, [0, 180, 5], 'After so many minutes', { note: '0 calls it off.' }] }, 'moon'],
    bright: ['Screen brightness', PERCENT(70, 'Brightness'), 'sun'],
    look: ['Dark mode and Night Shift', { what: ['dark', { dark: 'Dark mode', warm: 'Night Shift' }, 'Which'], how: ['toggle', HOW, 'What'] }, 'moon'],
    power: ['Lock, sleep or shut down', { what: ['lock', { lock: 'Lock the screen', screen: 'Displays off', saver: 'Screen saver', sleep: 'Sleep', out: 'Log out', restart: 'Restart', off: 'Shut down' }, 'What'] }, 'power'],
    quiet: ['Do Not Disturb', {}, 'moon'],
    window: ['Place the window in front', { place: ['left', POSES, 'Where'] }, 'layers'],
    ...on({ shortcut: ['Run an Apple Shortcut', { name: ['', 'list:shortcuts', 'Shortcut', { none: 'Choose one' }] }, 'spark'] }, {}),
    command: ['Run a command', { command: ['', 'lines', 'Command', { note: 'Runs in your home folder, for a minute at most. {value} is where a sliding key stands.' }] }, 'terminal'],
    request: ['Call a web address', { url: ['', 'text', 'Address', { hint: 'https://…' }], method: ['GET', { GET: 'GET', POST: 'POST', PUT: 'PUT', PATCH: 'PATCH', DELETE: 'DELETE' }, 'Method'], headers: ['', 'lines', 'Headers', { hint: 'Authorization: Bearer …' }], body: ['', 'lines', 'Body', { when: (s) => s.method !== 'GET' }] }, 'cast'],
    page: ['Turn to a page here', { page: ['', 'list:pages', 'Page', { none: 'Choose one' }] }, 'grid'],
    set: ['Change to another set', { set: ['', 'list:sets', 'Set', { none: 'Choose one', note: 'For another use or another mood: its own pages, background and colours.' }] }, 'layers'],
    tell: ['Say something on this device', { text: ['', 'text', 'Words'], speak: [false, 'switch', 'Read them aloud'], ring: [false, 'switch', 'Ring'] }, 'chat'],
    say: ['Let the Mac speak', { text: ['', 'text', 'Words'] }, 'chat'],
    wake: ['Wake another computer', { mac: ['', 'text', 'Its network address', { hint: '3c:22:fb:01:02:03' }] }, 'plug'],
    midi: ['Send MIDI', { what: ['note', { note: 'A note', control: 'A control', program: 'A program change' }, 'What'], channel: [1, [1, 16], 'Channel'], note: [60, [0, 127], 'Number'], strong: [100, [0, 127], 'Value', { when: (s) => s.what !== 'program' }] }, 'sliders'],
    osc: ['Send OSC', { to: ['127.0.0.1:9000', 'text', 'Where'], path: ['/', 'text', 'Address'], value: ['1', 'text', 'Values', { hint: '1 0.5 {value}' }] }, 'cast'],
    wait: ['Wait', { seconds: [.5, [0, 60, .1], 'Seconds'] }, 'clock'],
    night: ['Night screen', { how: ['toggle', HOW, 'What'] }, 'moon'],
    home: ['Something in your home', { entity: ['', 'pick:home', 'Which one', { hint: 'light.kitchen', note: 'From Home Assistant. Set it up under Connections first.' }], how: ['toggle', { ...HOW, stop: 'Stop', set: 'Set it to' }, 'What'], value: [50, [0, 100], 'How far', { when: (s) => s.how === 'set', note: 'A key that slides uses its own value instead.' }] }, 'home'],
    mqtt: ['Send over MQTT', { topic: ['', 'pick:mqtt', 'Topic', { hint: 'home/lamp/set' }], text: ['', 'text', 'Message', { hint: 'ON', note: '{value} is where a sliding key stands.' }], keep: [false, 'switch', 'The broker keeps it for later'], state: ['', 'pick:mqtt', 'Topic that says how it is', { note: 'A switch or slider then always shows the truth.' }], field: ['', 'text', 'Part of it', { when: (s) => !!s.state }], top: [100, [1, 100000], 'What a full slider sends', { when: (s) => /\{value\}/.test(s.text) }] }, 'cast'],
    if: ['Only if…', (s) => ({
      ...condition(s, 'If', ['do', 'not', 'then', 'other']), then: [[], 'items', 'Then', { of: (s) => step(s), one: 'step', called: (s) => called(s) }], other: [[], 'items', 'Otherwise', { of: (s) => step(s), one: 'step', called: (s) => called(s) }],
    }), 'branch'],
    repeat: ['Repeat', { times: [2, [2, 100], 'How often'], steps: [[], 'items', 'Steps', { of: (s) => step(s), one: 'step', called: (s) => called(s) }] }, 'repeat'],
  };
  const MOVES = { ':next': 'the next one', ':previous': 'the one before', ':back': 'where you were' };
  // ---- what can be asked: by a step, and by a rule
  const IS = { runs: 'A program runs', front: 'A program is in front', plays: 'Music plays', muted: 'The Mac is muted', 'mic off': 'The microphone is off', 'mic used': 'The microphone is in use', camera: 'The camera is in use', rings: 'A call comes in', call: 'A call is going on', dark: 'Dark mode is on', away: 'The Mac is locked or asleep', plugged: 'The Mac is plugged in', device: 'A phone or tablet is connected', time: 'It is between two times', value: 'A value is high, low or something else' };
  const FROM = { hook: 'A webhook', mqtt: 'MQTT', home: 'Home Assistant' }, ALL = { all: 'All of them', any: 'Any of them' };
  const COMPARE = { on: 'Is on', above: 'Is above', below: 'Is below', is: 'Is exactly', 'is not': 'Is not', contains: 'Contains' };
  const WITH = {
    runs: { app: ['', 'list:apps', 'Program', { none: 'Choose one' }] }, device: { device: ['', 'list:devices', 'Which', { none: 'Any of them' }] },
    time: { from: ['09:00', 'time', 'From'], to: ['17:00', 'time', 'Until'], days: [[], { 1: 'Monday', 2: 'Tuesday', 3: 'Wednesday', 4: 'Thursday', 5: 'Friday', 6: 'Saturday', 0: 'Sunday' }, 'On these days', { many: true, note: 'None means every day.' }] },
  };
  WITH.front = WITH.runs;
  const condition = (s, name, kept, more) => ({
    is: ['runs', { ...IS, ...more }, name, { fresh: kept }], not: [false, 'switch', 'The opposite'], ...WITH[s.is],
    ...(s.is === 'arrives' ? { from: ['hook', FROM, 'Comes from'], name: ['', `pick:${s.from ?? 'hook'}`, 'Its name'] } : {}),
    ...(s.is === 'value' ? {
      from: ['mac', { mac: 'This Mac', ...FROM }, 'Of', { fresh: ['is', ...kept] }], name: s.from && s.from !== 'mac' ? ['', `pick:${s.from}`, 'Its name'] : ['cpu', lap.READINGS, 'Which'], ...(s.from && s.from !== 'mac' ? { field: ['', 'text', 'Part of it', { hint: 'temperature' }] } : {}),
      how: [s.from && s.from !== 'mac' ? 'on' : 'above', COMPARE, 'It'], value: ['', 'text', 'This', { hint: '80', note: s.from === 'mac' ? 'Memory and disks count in percent, the network in Mbit/s.' : '', when: (s) => s.how !== 'on' }],
    } : {}),
    ...(s.is === 'group' ? { all: ['any', ALL, 'It counts when true are'], when: [[], 'items', 'Conditions', CONDITIONS] } : {}),
  });
  /** A condition in a few words. */
  const said = (s) => {
    const all = { ...IS, arrives: 'Something new arrives', group: 'Several together' }, what = { runs: file(s.app ?? ''), front: file(s.app ?? ''), time: `${s.from} – ${s.to}`, arrives: s.name, value: `${s.from === 'mac' ? t(lap.READINGS[s.name]) : s.name || '…'} ${t(COMPARE[s.how] ?? '').toLowerCase()}${s.how === 'on' ? '' : ` ${s.value}`}` }[s.is];
    return `${s.not ? `${t('Not')}: ` : ''}${s.is === 'value' ? what : what ? `${t(all[s.is])}: ${what}` : t(all[s.is])}`;
  };
  const CONDITIONS = { of: (s) => condition(s, 'When', ['not'], { arrives: 'Something new arrives', group: 'Several together' }), one: 'condition', called: said };
  const step = (s) => ({ do: ['open', Object.fromEntries(Object.entries(DOES).map(([k, [name]]) => [k, name])), 'What it does', { fresh: true }], ...optionsOf(s) });
  const optionsOf = (s) => { const o = DOES[s.do ?? 'open']?.[1]; return typeof o === 'function' ? o(s) : o; };
  const file = (path) => `${path}`.split('/').pop().replace(/\.app$/, '');
  /** A step in a few words, for its line in the settings. */
  const called = (s) => {
    if (s.do === 'if') return `${t('Only if')}: ${said(s)}`;
    const [name, options = {}] = DOES[s.do] ?? DOES.open, [, choices] = options.what ?? options.how ?? options.is ?? options.place ?? [];
    const more = s.app ? file(s.app) : s.keys || s.text || s.command || s.name || s.url || MOVES[s.page] || s.page || s.path || s.entity || s.topic || t(choices?.[s.what ?? s.how ?? s.is ?? s.place]) || s.to || (s.do === 'wait' ? `${s.seconds} s` : '');
    return more ? `${t(name)}: ${more}` : t(name);
  };
  const STEPS = { of: step, one: 'step', called };
  // ---- rules: things that happen by themselves
  const arrives = (r) => JSON.stringify(r.when ?? []).includes('"is":"arrives"');
  lap.RULES = {
    one: 'rule', called: (r) => `${t(r.name) || (r.when?.[0] ? said(r.when[0]) : t('New rule'))}${r.on === false ? ` ${t('(off)')}` : ''}`,
    of: (r) => ({
      name: ['', 'text', 'Name'], on: [true, 'switch', 'Switched on'], when: [[], 'items', 'When', CONDITIONS], all: ['all', ALL, 'It counts when true are', { when: (r) => r.when?.length > 1 }],
      hold: [0, [0, 86400], 'And stays so for this many seconds', { when: (r) => !arrives(r) }], then: [[], 'items', 'Then', STEPS], after: [[], 'items', 'And when it is over', { ...STEPS, when: (r) => !arrives(r) }],
      device: ['', 'list:devices', 'On which device', { none: 'All of them', note: 'For steps that happen on a phone or tablet, such as turning a page.' }],
    }),
    ready: [
      { name: 'Lights out at night', about: 'Night screen from 23:00 until 07:00', when: [{ is: 'time', from: '23:00', to: '07:00' }], then: [{ do: 'night', how: 'on' }], after: [{ do: 'night', how: 'off' }] },
      { name: 'In a call', about: 'Pauses the music while the camera is in use, and plays it again afterwards', when: [{ is: 'camera' }], then: [{ do: 'media', what: 'pause' }], after: [{ do: 'media', what: 'play' }] },
      { name: 'Page for a program', about: 'Turns to a page while a program is in front, and back afterwards', when: [{ is: 'front', app: '' }], then: [{ do: 'page', page: '' }], after: [{ do: 'page', page: ':back' }] },
      { name: 'Battery is low', about: 'Says so on your devices below 15 percent', when: [{ is: 'value', from: 'mac', name: 'battery', how: 'below', value: '15' }, { is: 'plugged', not: true }], then: [{ do: 'tell', text: 'The Mac’s battery is almost empty', ring: true }] },
      { name: 'Working hard', about: 'Tells you when the processor is above 90 percent for a minute', when: [{ is: 'value', from: 'mac', name: 'cpu', how: 'above', value: '90' }], hold: 60, then: [{ do: 'tell', text: 'Something keeps the Mac busy' }] },
      { name: 'Doorbell', about: 'Rings on your devices when the webhook “doorbell” is called', when: [{ is: 'arrives', from: 'hook', name: 'doorbell' }], then: [{ do: 'tell', text: 'Somebody is at the door', ring: true }] },
      { name: 'Good night, Mac', about: 'Switches a light off when the Mac is locked', when: [{ is: 'away' }], then: [{ do: 'home', entity: '', how: 'off' }] },
    ],
  };
  const KINDS = { tap: 'A key to tap', switch: 'A switch, on or off', hold: 'A key to hold down', slide: 'A slider', cycle: 'One step per tap, in turn', folder: 'A folder with more keys' };
  const KEY = (k) => ({
    title: ['', 'text', 'Name'], kind: ['tap', KINDS, 'What it is'],
    keys: [[], 'items', 'Keys in this folder', { ...KEYS, when: (k) => k.kind === 'folder' }],
    steps: [[], 'items', { switch: 'When switched on', hold: 'While it is held', slide: 'What it changes', cycle: 'One of these per tap' }[k.kind] ?? 'What it does', { ...STEPS, when: (k) => k.kind !== 'folder' }],
    off: [[], 'items', k.kind === 'hold' ? 'When it is let go' : 'When switched off', { ...STEPS, when: (k) => ['switch', 'hold'].includes(k.kind) }],
    icon: ['', 'icon', 'Icon'], image: ['', 'image', 'Or a picture'], color: ['', 'color', 'Colour'],
    long: [[], 'items', 'When held for a moment', { ...STEPS, when: (k) => ['tap', 'switch', 'cycle'].includes(k.kind) }],
    second: [[], 'items', 'When tapped twice quickly', { ...STEPS, when: (k) => ['tap', 'switch', 'cycle'].includes(k.kind) && !k.twice }],
    twice: [false, 'switch', 'Ask for a second tap', { note: 'For what must not happen by mistake.', when: (k) => ['tap', 'switch', 'cycle'].includes(k.kind) && !k.second?.length }],
    only: ['', 'list:apps', 'Show it only in this program', { none: 'Always there' }],
  });
  const KEYS = { of: KEY, one: 'key', called: (k) => k.title || (k.kind === 'folder' ? 'Folder' : k.steps?.[0] ? called(k.steps[0]) : 'New key'), most: 60 };

  /** Whether any of these keys, or a step inside one, plays a sound. */
  const sounds = (all) => /"do":"sound"/.test(JSON.stringify(all ?? []));

  // ---- ready-made keys
  const key = (title, icon, steps, more) => ({ title, icon, steps: [steps].flat(), ...more }), press = (keys) => ({ do: 'press', keys });
  const deck = (name, about, all, options) => ({ name, about, options: options ?? {}, secret: { keys: all } });
  const site = (title, icon, to) => key(title, icon, { do: 'address', to });
  const DECKS = [
    deck('One big key', 'A single key that fills its tile. Give it anything to do', [key('Play or pause', 'music', { do: 'media', what: 'toggle' })]),
    deck('Window keys', 'Put the window in front into a half, a corner or a third', [['left', 'Left half', 'left'], ['full', 'Whole', 'window'], ['right', 'Right half', 'right'], ['top left', 'Top left'], ['centre', 'Middle'], ['top right', 'Top right'], ['bottom left', 'Bottom left'], ['next', 'Next display', 'screen'], ['bottom right', 'Bottom right']].map(([place, title, icon = 'window']) => key(title, icon, { do: 'window', place })), { columns: '3' }),
    deck('Desktops', 'Mission Control, and from one desktop to the next', [['Desktop left', 'left', on('ctrl+ArrowLeft', 'ctrl+win+ArrowLeft', 'win+PageUp')], ['All windows', 'grid', on('ctrl+ArrowUp', 'win+Tab', 'Meta')], ['This program', 'layers', on('ctrl+ArrowDown', '', 'alt+Backquote')], ['Desktop right', 'right', on('ctrl+ArrowRight', 'ctrl+win+ArrowRight', 'win+PageDown')]].filter((k) => k[2]).map(([title, icon, keys]) => key(title, icon, press(keys)))),
    deck('Meeting keys', 'Microphone, camera, hand and leaving, for Zoom, Teams, Meet and Discord. Only those of the program in front show', [
      key('Microphone', '', { do: 'mic', how: 'toggle' }, { kind: 'switch', off: [{ do: 'mic', how: 'toggle' }] }),
      ...[on(['/Applications/zoom.us.app', 'cmd+shift+KeyA', 'cmd+shift+KeyV', 'alt+KeyY', 'cmd+KeyW'], ['Zoom Workplace', 'alt+KeyA', 'alt+KeyV', 'alt+KeyY', 'alt+KeyQ']), ['/Applications/Microsoft Teams.app', 'cmd+shift+KeyM', 'cmd+shift+KeyO', 'cmd+shift+KeyK', 'cmd+shift+KeyH'], ['/Applications/Google Chrome.app', 'cmd+KeyD', 'cmd+KeyE', on('ctrl+cmd+KeyH', 'ctrl+alt+KeyH'), 'cmd+KeyW'], ['/Applications/Discord.app', 'cmd+shift+KeyM', on('cmd+shift+KeyV', ''), '', on('ctrl+shift+KeyH', '')]]
        .flatMap(([only, mute, camera, hand, leave]) => [['Mute in the call', 'mic off', mute], ['Camera', 'camera', camera], ['Raise hand', 'flag', hand], ['Leave', 'cross', leave, { color: '#a3261d', twice: true }]].filter((k) => k[2]).map(([title, icon, keys, more]) => key(title, icon, press(keys), { only, ...more }))),
    ]),
    deck('Presentation', 'Next and previous slide, black screen, and out again', [key('Back', 'left', press('ArrowLeft')), key('Next', 'right', press('ArrowRight')), key('Black', 'screen', press('KeyB')), key('End', 'cross', press('Escape'))], { columns: '2' }),
    deck('Editing keys', 'Copy, paste, undo and their friends', [['Copy', 'layers', 'cmd+KeyC'], ['Paste', 'clip', 'cmd+KeyV'], ['Cut', 'cross', 'cmd+KeyX'], ['Undo', 'left', 'cmd+KeyZ'], ['Redo', 'right', 'cmd+shift+KeyZ'], ['Save', 'download', 'cmd+KeyS'], ['Find', 'search', 'cmd+KeyF'], ['Screenshot', 'image', on('cmd+shift+Digit4', 'win+shift+KeyS', 'PrintScreen')]].map(([title, icon, keys]) => key(title, icon, press(keys)))),
    deck('Text snippets', 'Things you type often, in one tap', [key('Thanks', 'chat', { do: 'type', text: 'Thank you, I’ll look into it and get back to you.' }), key('On my way', 'chat', { do: 'type', text: 'On my way!' }), key('Shrug', 'pen', { do: 'type', text: '¯\\_(ツ)_/¯' })]),
    deck('Power keys', 'Lock, displays off, sleep, restart and shut down. The last two ask twice', [['lock', 'Lock', 'lock'], ['screen', 'Displays off', 'screen'], ['saver', 'Screen saver', 'star'], ['sleep', 'Sleep', 'moon'], ['restart', 'Restart', 'restart'], ['off', 'Shut down', 'power']].map(([what, title, icon]) => key(title, icon, { do: 'power', what }))),
    deck('Mac switches', 'Dark mode, Night Shift, mute, microphone and brightness', [key('Dark mode', 'moon', { do: 'look', what: 'dark', how: 'toggle' }), key('Night Shift', 'sun', { do: 'look', what: 'warm', how: 'toggle' }), key('Mute', 'mute', { do: 'volume', how: 'toggle' }), key('Microphone', 'mic', { do: 'mic', how: 'toggle' }), key('Brightness', 'sun', { do: 'bright', value: 70 }, { kind: 'slide' })]),
    deck('Soundboard', 'Short sounds for a call or a laugh. Add your own files', on(['Glass', 'Hero', 'Funk', 'Ping', 'Sosumi', 'Submarine', 'Basso', 'Frog'], ['Chimes', 'Chord', 'Ding', 'Notify', 'Tada', 'Ring01', 'Alarm01', 'Recycle'], ['Bell', 'Complete', 'Message', 'Service login', 'Phone incoming call', 'Camera shutter', 'Alarm clock elapsed', 'Trash empty']).map((name) => key(name, 'bell', { do: 'sound', file: name, loud: 100 }))),
    deck('Music keys', 'Everything a remote has: skip, 15 seconds, shuffle and repeat', [['previous', 'Previous', 'previous'], ['toggle', 'Play', 'play'], ['next', 'Next', 'next'], ['back', '15 s back', 'skip back'], ['again', 'Again', 'restart'], ['forward', '15 s on', 'skip on'], ['shuffle', 'Shuffle', 'shuffle'], ['repeat', 'Repeat', 'repeat']].map(([what, title, icon]) => key(title, icon, { do: 'media', what })), { columns: '3' }),
    deck('Sound scenes', 'One tap sets speakers, volume and microphone together', [key('Quiet work', 'headphones', [{ do: 'volume', how: 'set', value: 25 }, { do: 'mic', how: 'off' }]), key('In a call', 'mic', [{ do: 'media', what: 'pause' }, { do: 'volume', how: 'set', value: 55 }, { do: 'mic', how: 'on' }]), key('Loud', 'speaker', [{ do: 'volume', how: 'set', value: 80 }]), key('Night', 'moon', [{ do: 'volume', how: 'set', value: 12 }, { do: 'sleep', value: 30 }])]),
    deck('Focus macro', 'An example with several steps: opens your notes on the left, plays music and starts quietly', [key('Start work', 'spark', [{ do: 'open', app: on('/System/Applications/Notes.app', 'Notepad', 'Text Editor') }, { do: 'wait', seconds: 1 }, { do: 'window', place: 'left' }, { do: 'volume', how: 'set', value: 25 }, { do: 'if', is: 'plays', not: true, then: [{ do: 'media', what: 'play' }], other: [] }, { do: 'tell', text: 'Have a good session', speak: false, ring: false }])]),
    deck('MQTT keys', 'A switch and a slider for a lamp that listens to MQTT, to change to your own topics', [
      key('Lamp', 'bulb', { do: 'mqtt', topic: 'home/lamp/set', text: 'ON', state: 'home/lamp/state' }, { kind: 'switch', off: [{ do: 'mqtt', topic: 'home/lamp/set', text: 'OFF' }] }), key('Brightness', 'sun', { do: 'mqtt', topic: 'home/lamp/brightness/set', text: '{value}', state: 'home/lamp/brightness', top: 255 }, { kind: 'slide' })], { columns: '1' }),
    deck('Websites', 'Your favourite pages, opened on the Mac', [site('Mail', 'mail', 'https://mail.google.com'), site('Calendar', 'calendar', 'https://calendar.google.com'), site('GitHub', 'branch', 'https://github.com'), site('YouTube', 'play', 'https://www.youtube.com')]),
  ];

  // ---- keys
  const demoFace = (k, n) => ({ n, kind: k.kind ?? 'tap', title: k.title, icon: k.icon, app: k.steps?.[0]?.app, does: k.steps?.[0]?.do, value: 70, twice: k.twice, keys: k.keys?.map((x, i) => demoFace(x, `${n}.${i}`)) });
  const demoKeys = (_, tile) => ({ keys: tile?.secret?.keys?.filter((k) => !k.only || k.only === tile.secret.keys[0].only).map((k, i) => demoFace(k, `${i}`)) ?? [
    { n: '0', kind: 'tap', title: 'Play', icon: 'play', does: 'media', on: true }, { n: '1', kind: 'switch', title: 'Microphone', icon: 'mic', on: false }, { n: '2', kind: 'slide', title: 'Brightness', icon: 'sun', value: 70 },
    { n: '3', kind: 'tap', title: 'Left half', icon: 'left' }, { n: '4', kind: 'folder', title: 'More', icon: 'folder', keys: [{ n: '4.0', kind: 'tap', title: 'Copy', icon: 'layers' }, { n: '4.1', kind: 'tap', title: 'Paste', icon: 'clip' }] }, { n: '5', kind: 'tap', title: 'Lock', icon: 'lock', twice: true },
  ] });
  kind('keys', {
    name: 'Keys', group: 'Keys', weight: 3, look: 'flow', about: 'Keys that do what you want: open, press, type, run, or several things in a row', find: 'macro shortcut button deck launcher command hotkey', demo: demoKeys,
    options: {
      keys: [[], 'items', 'Keys', { ...KEYS, secret: true, note: 'What a key does stays on your Mac. The device only knows its name and picture.' }],
      out: [[], 'list:outputs', 'Play its sounds on', { many: true, secret: true, note: 'Tick one or several speakers and headphones: a sound then plays on all of them at once. With none ticked it plays where everything else does.', when: (o) => sounds(o.keys) }],
      columns: ['0', { 0: 'As it fits', 1: '1', 2: '2', 3: '3', 4: '4', 5: '5', 6: '6', 8: '8' }, 'Keys in a row'], icons: ['m', { s: 'Small', m: 'Medium', l: 'Large' }, 'Icons'], names: [true, 'switch', 'Show their names'], plain: [false, 'switch', 'Icons without a key around them'], head: [false, 'switch', 'Show the tile’s name'],
    },
    more: DECKS,
    make(el, o, tile) {
      el.classList.add(`icons-${o.icons}`); el.classList.toggle('nokeys', o.plain); if (o.head) el.append(tile.head());
      const pad = keys(el, +o.columns, tile), sure = new Map(); let data = [], open = '';
      const inside = (all, path) => path.split('.').filter(Boolean).reduce(([list, before], n) => { const f = list?.find((k) => k.n === before + n); return [f?.keys, `${before}${n}.`]; }, [all, ''])[0];
      const touch = (value) => quietly(tile.send({ type: 'key', value }));
      const face = (k) => {
        const it = { title: o.names ? t(k.title ?? '') : '', label: t(k.title ?? 'Key'), icon: k.icon || (k.app || k.image ? '' : k.kind === 'folder' ? 'folder' : DOES[k.does]?.[2] ?? 'dot'), image: k.image, app: k.icon || k.image ? null : k.app, color: k.color, on: k.on, runs: k.runs };
        if (k.kind === 'folder') it.act = () => { open = k.n; draw(); };
        else if (k.kind === 'hold') it.down = (down) => touch({ n: k.n, down });
        else if (k.kind === 'slide') Object.assign(it, { value: k.value ?? 0, slide: (value) => touch({ n: k.n, value }) });
        else {
          const go = () => touch({ n: k.n }); if (k.twice && !sure.has(k.n)) sure.set(k.n, twice(go));
          it.act = k.twice ? sure.get(k.n) : go; if (k.more) it.hold = () => touch({ n: k.n, long: true }); if (k.second) it.second = () => touch({ n: k.n, second: true });
        }
        return it;
      };
      const draw = () => {
        let list = inside(data, open); if (!list) { open = ''; list = data; }
        pad.draw([...(open ? [{ title: o.names ? t('Back') : '', label: t('Back'), icon: 'left', act: () => { open = open.split('.').slice(0, -1).join('.'); draw(); } }] : []), ...list.map(face)]);
      };
      return { resize: pad.resize, data(d) { data = d.keys ?? []; tile.none(data.length ? '' : t('Its keys show when their program is in front')); draw(); } };
    },
  });

  // ---- sound
  const MAY = 'LapControls needs to hear your Mac’s sound for this. Your Mac asks once.', NO = on('Allow LapControls on your Mac: System Settings, Privacy & Security, Screen & System Audio Recording', 'The sound of your computer can’t be heard right now');
  const PRESS = on('Your Mac has to let LapControls move the pointer and press keys. Tap Allow, then switch LapControls on in the settings it opens there.', 'Your computer asks once whether LapControls may move the pointer and press keys. Tap Allow, then agree on the computer.');
  /** A line that asks for a permission, for as long as it is missing. */
  function permit(el, tile, may = MAY, no = NO) {
    const words = h('small'), button = h('button', { onclick: () => quietly(tile.send({ type: 'allow' })) }, t('Allow')), strip = h('div.permit', { hidden: true }, words, button); el.append(strip);
    return (d) => { if (!('may' in d)) return; strip.hidden = d.may === true; button.hidden = d.may === false && !!no; text(words, t(d.may === false && no ? no : may)); };
  }
  const setVolume = (value) => act({ type: 'volume', value }, { volume: value });
  kind('mixer', {
    name: 'Mixer', group: 'Sound', weight: 3, look: 'flow', about: 'A volume for each program that plays, next to the Mac’s own', find: 'app volume per application',
    options: { mac: [true, 'switch', 'The Mac’s volume first'], upright: [false, 'switch', 'Upright faders'], boost: [false, 'switch', 'Up to 150 %', { note: 'Makes quiet programs louder than they are. Loud ones may crackle.' }] },
    demo: () => ({ may: true, volume: 48, apps: [{ id: '/Applications/Music.app', name: 'Music', value: 80, on: true }, { id: '/Applications/Browser.app', name: 'Browser', value: 45, on: true }, { id: '/Applications/Game.app', name: 'Game', value: 0 }] }),
    make(el, o, tile) {
      el.append(tile.head()); const may = permit(el, tile), set = (id, value) => (id === 'mac' ? setVolume(value) : quietly(tile.send({ type: 'set', value: { id, value } })));
      const before = {}, draw = faders(el, set, (id, off) => { if (id === 'mac') return setVolume(off ? 0 : before.mac || 50); set(id, off ? 0 : before[id] || 100); }, o.upright, tile);
      return { data(d) {
        may(d); const all = [...(o.mac ? [{ id: 'mac', title: t('This Mac'), icon: 'volume', value: d.volume }] : []), ...(d.apps ?? []).map((a) => ({ id: a.id, title: a.name, app: a.id, value: a.value, top: o.boost ? 150 : 100 }))];
        for (const a of all) { if (a.value) before[a.id] = a.value; a.off = a.value === 0; } draw(all);
      } };
    },
  });
  const BANDS = ['32', '64', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
  const CURVES = { Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], Bass: [7, 6, 4, 2, 0, 0, 0, 0, 0, 0], Voice: [-5, -4, -2, 1, 3, 4, 4, 3, 1, 0], Bright: [0, 0, 0, 0, 0, 1, 3, 4, 6, 6], Warm: [3, 3, 3, 2, 1, 0, -1, -2, -3, -4], Rock: [5, 4, 2, 0, -1, 0, 2, 3, 4, 4], Quiet: [6, 5, 3, 1, 0, 0, 1, 2, 4, 5] };
  kind('equalizer', {
    name: 'Equalizer', group: 'Sound', weight: 3.4, look: 'flow', about: 'Ten bands for everything the Mac plays, with ready-made curves', find: 'eq bass treble', options: { curves: [true, 'switch', 'Show the ready-made curves'] },
    demo: () => ({ may: true, bands: CURVES.Rock }),
    make(el, o, tile) {
      el.append(tile.head()); const may = permit(el, tile), draw = faders(el, (band, v) => quietly(tile.send({ type: 'set', value: { band, value: v - 12 } })), null, true); let last;
      const chips = Object.entries(CURVES).map(([name, curve]) => h('button', { onclick: () => { show(curve); quietly(tile.send({ type: 'set', value: curve })); } }, t(name)));
      const show = (bands) => { last = bands; draw(bands.map((db, id) => ({ id, title: BANDS[id], value: db + 12, top: 24, step: .5, note: `${db > 0 ? '+' : ''}${Math.round(db * 2) / 2}` }))); Object.values(CURVES).forEach((c, n) => chips[n].setAttribute('aria-pressed', c.join() === bands.join())); };
      if (o.curves) el.append(h('div.chips', {}, chips)); el.classList.add('eq');
      return { data(d) { if (d.why) return tile.none(t(d.why)); may(d); if (d.bands && d.bands.join() !== last?.join()) show(d.bands); } };
    },
  });
  kind('ducking', {
    name: 'Quieter while someone talks', group: 'Sound', weight: 1.3, look: 'flow', about: 'Turns the music down while a call or another program is heard', find: 'ducking voice call', options: { app: ['', 'list:apps', 'Program that goes first', { none: 'Choose one' }], left: [30, [0, 90, 5], 'How loud the others stay'] },
    demo: () => ({ may: true, voice: null }),
    make(el, o, tile) {
      el.append(tile.head()); const may = permit(el, tile), pad = keys(el, 1, tile); let on = false;
      const draw = () => pad.draw([{ title: o.app ? file(o.app) : t('Choose a program in the settings'), app: o.app || null, icon: 'headphones', on, note: on ? t('The others go down to {1} %', o.left) : t('Off'), act: () => { on = !on; draw(); quietly(tile.send({ type: 'set', value: on })); } }]);
      return { resize: pad.resize, data(d) { may(d); if ('voice' in d) on = !!o.app && d.voice === o.app; draw(); } };
    },
  });
  kind('outputs', {
    name: 'Speakers and microphones', group: 'Sound', weight: 2.2, look: 'flow', about: 'Choose where the Mac plays and what it hears with, and how loud each is', find: 'audio output input device switch headphones airpods',
    options: { side: ['out', { out: 'Speakers', in: 'Microphones', both: 'Both' }, 'Show'], style: ['keys', { keys: 'Keys to choose with', faders: 'With a fader for each' }, 'As'] },
    demo: () => ({ out: [{ id: 'a', name: 'MacBook Speakers', icon: 'laptop', on: true, level: 48 }, { id: 'b', name: 'Headphones', icon: 'headphones', level: 30 }, { id: 'c', name: 'Living room', icon: 'speaker', level: 60 }], in: [{ id: 'm', name: 'MacBook Microphone', icon: 'mic', on: true, level: 41 }] }),
    make(el, o, tile) {
      el.append(tile.head()); const choose = (id, way) => quietly(tile.send({ type: 'choose', value: { id, in: way } }));
      const list = (d) => [...(o.side !== 'in' ? (d.out ?? []).map((w) => [w, false]) : []), ...(o.side !== 'out' ? (d.in ?? []).map((w) => [w, true]) : [])], none = (all) => tile.none(all.length ? '' : t('Nothing is connected'));
      if (o.style === 'faders') {
        let all = []; const draw = faders(el, (key, value) => { const [w, way] = all[key]; quietly(tile.send({ type: 'set', value: { id: w.id, in: way, value } })); }, (key) => choose(all[key][0].id, all[key][1]));
        return { data(d) { all = list(d); none(all); draw(all.map(([w], id) => ({ id, title: w.name, icon: w.icon, value: w.level, off: !w.on, label: t('Use it') }))); } };
      }
      const pad = keys(el);
      return { resize: pad.resize, data(d) { const all = list(d); none(all); pad.draw(all.map(([w, way]) => ({ title: w.name, icon: w.icon, on: !!w.on, act: () => choose(w.id, way) }))); } };
    },
  });
  kind('mic', {
    name: 'Microphone', group: 'Sound', weight: 1.4, look: 'flow', about: 'One big key that mutes the Mac’s microphone everywhere, or opens it only while you hold it', find: 'mute push to talk',
    options: { style: ['toggle', { toggle: 'Tap to mute and unmute', talk: 'Hold to talk', mute: 'Hold to mute' }, 'How'] },
    more: [{ name: 'Push to talk', about: 'The microphone hears only while you hold this key', options: { style: 'talk' } }], demo: () => ({ off: false, used: true }),
    make(el, o, tile) {
      const pad = keys(el, 1), send = (action) => quietly(tile.send(action)); let off = false, used = false;
      const draw = () => pad.draw([{ title: t(off ? 'Microphone is off' : 'Microphone is on'), icon: off ? 'mic off' : 'mic', on: !off, runs: used && !off, note: t({ toggle: used ? 'A program is listening' : '', talk: 'Hold to talk', mute: 'Hold to mute' }[o.style]),
        ...(o.style === 'toggle' ? { act: () => { off = !off; draw(); send({ type: 'set', value: off }); } } : { down: (down) => { off = o.style === 'talk' ? !down : down; draw(); send(o.style === 'talk' ? { type: 'talk', value: down } : { type: 'set', value: down }); } }) }]);
      el.classList.add('onekey', 'icons-l');
      return { resize: pad.resize, data(d) { off = d.off; used = d.used; draw(); } };
    },
  });

  /** One value that fills its tile: a bar to push, or a dial. */
  const LEVELS = { volume: ['Mac volume', 'volume'], bright: ['Brightness', 'sun'], mic: ['Microphone level', 'mic'], balance: ['Left and right', 'headphones'], app: ['One program’s volume', 'sliders'] };
  kind('slider', {
    name: 'Slider', group: 'Keys', weight: 1.1, look: 'level', about: 'The Mac’s volume, brightness, microphone or balance as one big slider or dial', find: 'volume brightness knob dial', title: (o) => (o.what === 'app' && o.app ? file(o.app) : t(LEVELS[o.what][0])),
    options: { what: ['volume', Object.fromEntries(Object.entries(LEVELS).map(([k, [name]]) => [k, name])), 'What'], app: ['', 'list:apps', 'Program', { none: 'Choose one', when: (o) => o.what === 'app' }], style: ['bar', { bar: 'A bar that fills the tile', dial: 'A dial' }, 'As'] },
    more: [{ name: 'Brightness', about: 'How bright the Mac’s screen is', options: { what: 'bright' } }, { name: 'Volume dial', about: 'The Mac’s volume as a dial', options: { style: 'dial' } }], demo: (o) => ({ value: { bright: 70, balance: 50 }[o.what] ?? 48 }),
    make(el, o, tile) {
      const input = h('input', { type: 'range', min: 0, max: 100, step: 1, 'aria-label': tile.name }), value = h('b'), face = h('button.round', { 'aria-label': t('Mute') }, icon(LEVELS[o.what][1])), dial = o.style === 'dial'; let off = false, last = 0, wait;
      const words = (v) => (o.what === 'balance' ? (Math.abs(v - 50) < 1 ? t('Middle') : `${t(v < 50 ? 'Left' : 'Right')} ${Math.round(Math.abs(v - 50) * 2)}`) : `${Math.round(v)}`);
      const turn = dial ? circle(el, h('div', {}, value)) : null; if (!dial) el.append(h('i.level-fill'), value); el.append(h('h2', {}, tile.name), input, face); el.classList.toggle('dial', dial);
      const show = (v) => { el.style.setProperty('--at', v / 100); text(value, words(v)); turn?.(v / 100); };
      const send = () => { last = Date.now(); o.what === 'volume' ? setVolume(+input.value) : quietly(tile.send({ type: 'set', value: +input.value })); };
      input.oninput = () => { show(+input.value); if (Date.now() - last > 120) send(); }; input.onchange = send;
      // a swipe that turns the page also touches the slider: it waits a moment, and goes back when the page takes over
      let from = 0, down = 0; input.addEventListener('pointerdown', () => { from = +input.value; down = last = Date.now(); });
      input.addEventListener('pointercancel', () => { const sent = last > down; input.value = from; show(from); if (sent) send(); input.onchange = null; setTimeout(() => { input.value = from; show(from); input.onchange = send; }, 60); });
      const canMute = ['volume', 'mic'].includes(o.what); face.disabled = !canMute; face.onclick = () => { off = !off; el.classList.toggle('off', off); quietly(tile.send({ type: 'off', value: off })); };
      return {
        resize(w, tall) { el.classList.toggle('tall', !dial && tall > w * 1.15); },
        data(d) { off = !!d.off; el.classList.toggle('off', off); if (canMute) face.setAttribute('aria-pressed', off); clearTimeout(wait);
          if (!input.matches(':active') && Date.now() - last > 900) { input.value = d.value; show(d.value); } else wait = setTimeout(() => this.data(d), 950); }, // it may have been turned on the Mac since
      };
    },
  });

  // ---- the sound itself: seen, or heard on this device
  const PAINTS = { song: null, fire: ['#ffd36b', '#ff7a3c', '#d42a2a'], ice: ['#e9fbff', '#7fd4ff', '#3b7bff'], meter: ['#ff5b4d', '#ffd24a', '#4fd07a'], white: ['#fff', '#fff', '#fff'] };
  kind('spectrum', {
    name: 'Spectrum', group: 'Sound', weight: 2.4, look: 'waves-tile', about: 'The sound of the Mac as moving bars, a wave or a ring', find: 'visualizer equalizer bars music',
    options: { style: ['bars', { bars: 'Bars', lamps: 'Lamps', mirror: 'Bars from the middle', wave: 'A wave', ring: 'A ring' }, 'As'], count: ['32', { 12: '12', 20: '20', 32: '32', 48: '48' }, 'How many', { when: (o) => o.style !== 'wave' }], paint: ['look', { look: 'As in Look, Colours', song: 'The colours of the song’s cover', fire: 'Fire', ice: 'Ice', meter: 'Like a meter', white: 'White', own: 'My colours' }, 'Colours'], ...Object.fromEntries([['#d8dde3', 'Loud'], ['#7099c0', 'Middle'], ['#292f36', 'Quiet']].map(([c, name], i) => [`tone${i}`, [c, 'color', name, { when: (o) => o.paint === 'own' }]])), caps: [true, 'switch', 'Marks that fall slowly', { when: (o) => ['bars', 'lamps'].includes(o.style) }], fall: [6, [1, 12], 'How fast it falls'] },
    more: [{ name: 'Sound ring', about: 'The Mac’s sound as a ring', options: { style: 'ring', count: '48' } }, { name: 'Sound wave', about: 'The Mac’s sound as a wave', options: { style: 'wave' } }], demo: () => ({ may: true, play: true }),
    make(el, o, tile) {
      const canvas = h('canvas', { 'aria-hidden': 'true' }), g = canvas.getContext('2d'); el.append(canvas); const may = permit(el, tile), n = o.style === 'wave' ? 48 : +o.count;
      let goal = [], now = Array(n).fill(0), caps = Array(n).fill(0), w = 0, tall = 0, seen = 0, frame, before = 0, demo = false, paint;
      const colours = () => { const c = o.paint === 'own' ? [o.tone0, o.tone1, o.tone2] : o.paint === 'look' ? ['--glow2', '--glow', '--glow'].map((v) => getComputedStyle(el).getPropertyValue(v).trim()) : PAINTS[o.paint] ?? [3, 2, 1].map((i) => (state.colors ?? lapGlass.PLAIN)[i]), ring = o.style === 'ring', d = ring ? g.createRadialGradient(w / 2, tall / 2, Math.min(w, tall) * .22, w / 2, tall / 2, Math.min(w, tall) * .5) : g.createLinearGradient(0, 0, 0, tall); (ring ? c.toReversed() : c).forEach((x, i) => d.addColorStop(i / 2, x)); paint = d; };
      const loop = (time) => {
        if (time - before < 12) { frame = requestAnimationFrame(loop); return; } // 60 pictures a second are enough for bars, also on a screen that shows 144
        const part = Math.min(.1, (time - before) / 1000 || 0); before = time; let most = 0;
        if (demo) { const on = state.media?.playing ? 1 : 0; goal = now.map((_, i) => on * Math.max(0, 62 - i * 38 / n + Math.sin(time / 210 + i * 1.7) * 26 + Math.sin(time / 97 + i * .9) * 16)); }
        for (let i = 0; i < n; i++) {
          const v = (goal[Math.floor(i * goal.length / n)] ?? 0) / 100;
          now[i] = v > now[i] ? now[i] + (v - now[i]) * Math.min(1, part * 28) : Math.max(v, now[i] - part * o.fall / 5); caps[i] = Math.max(now[i], caps[i] - part * o.fall / 18); most = Math.max(most, now[i], caps[i]);
        }
        g.clearRect(0, 0, w, tall); g.fillStyle = g.strokeStyle = paint; const step = w / n, gap = Math.max(1, step * .22);
        if (o.style === 'wave') {
          g.beginPath(); g.moveTo(0, tall); for (let i = 0; i <= n; i++) { const x = i * step, y = tall - (now[Math.min(i, n - 1)] * .92 + .02) * tall, X = (i - .5) * step; i ? g.quadraticCurveTo((i - 1) * step, tall - (now[i - 1] * .92 + .02) * tall, X, (y + tall - (now[i - 1] * .92 + .02) * tall) / 2) : g.lineTo(0, y); } g.lineTo(w, tall); g.fill();
        } else if (o.style === 'ring') {
          const r = Math.min(w, tall) * .25, far = Math.min(w, tall) * .23; g.lineWidth = Math.max(2, 2 * Math.PI * r / n * .62); g.lineCap = 'round'; g.beginPath();
          for (let i = 0; i < n; i++) { const a = i / n * 2 * Math.PI - Math.PI / 2, v = now[i < n / 2 ? i * 2 : (n - 1 - i) * 2] ?? 0, [x, y] = [Math.cos(a), Math.sin(a)]; g.moveTo(w / 2 + x * r, tall / 2 + y * r); g.lineTo(w / 2 + x * (r + 1 + v * far), tall / 2 + y * (r + 1 + v * far)); } g.stroke();
        } else for (let i = 0; i < n; i++) {
          const x = i * step + gap / 2, high = Math.max(2, now[i] * tall * .96);
          if (o.style === 'mirror') { g.beginPath(); g.roundRect(x, (tall - high) / 2, step - gap, high, (step - gap) / 2); g.fill(); continue; }
          if (o.style === 'lamps') { const lamp = tall / 22; for (let y = 0; y < Math.round(now[i] * 22); y++) g.fillRect(x, tall - (y + 1) * lamp + 1, step - gap, lamp - 2); } else { g.beginPath(); g.roundRect(x, tall - high, step - gap, high, Math.min(6, (step - gap) / 2)); g.fill(); }
          if (o.caps) g.fillRect(x, tall - Math.max(4, caps[i] * tall * .96 + 5), step - gap, 2.5);
        }
        frame = (most > .002 || demo) && Date.now() - seen < 700 ? requestAnimationFrame(loop) : null; // nothing moves while nothing sounds or nobody looks
      };
      const go = () => { if (!frame && w) { before = performance.now(); frame = requestAnimationFrame(loop); } };
      return {
        resize(a, b) { const by = Math.min(2, devicePixelRatio || 1); w = canvas.clientWidth || a; tall = canvas.clientHeight || b; canvas.width = w * by; canvas.height = tall * by; g.scale(by, by); colours(); go(); },
        art() { if (w) { colours(); go(); } }, tick() { seen = Date.now(); if (demo) go(); }, stop() { cancelAnimationFrame(frame); },
        data(d) { may(d); demo = !!d.play; if (d.levels) { const quiet = !goal.some(Boolean); goal = d.levels; if (!quiet || goal.some(Boolean)) go(); } }, // silence is drawn once
      };
    },
  });
  // What the Mac plays arrives in small pieces, 16 bits for left and right in turn. It goes on while other pages show.
  const heard = { context: null, next: 0, last: 0, loud: 1, gain: null };
  const hearing = () => Date.now() - heard.last < 1500;
  function play({ rate, data }) {
    if (!heard.on) return;
    if (!heard.context) { heard.context = new AudioContext({ latencyHint: 'playback' }); heard.gain = heard.context.createGain(); heard.gain.connect(heard.context.destination); }
    const c = heard.context, bytes = Uint8Array.from(atob(data), (x) => x.charCodeAt(0)), all = new Int16Array(bytes.buffer, 0, bytes.length >> 1), n = all.length >> 1; if (!n) return;
    if (c.state === 'suspended') quietly(c.resume());
    const piece = c.createBuffer(2, n, rate); for (const side of [0, 1]) { const to = piece.getChannelData(side); for (let i = 0; i < n; i++) to[i] = all[i * 2 + side] / 32768; }
    heard.last = Date.now(); heard.gain.gain.value = heard.loud;
    if (heard.next < c.currentTime + .02) heard.next = c.currentTime + .16; // a little ahead, so that a late piece is not a gap
    if (heard.next > c.currentTime + .7) return; // too far behind the Mac: leaves one out
    const from = c.createBufferSource(); from.buffer = piece; from.connect(heard.gain); from.start(heard.next); heard.next += n / rate;
  }
  addEventListener('lap-state', ({ detail }) => { if (detail.sound) play(detail.sound); });
  kind('listen', {
    name: 'Listen here', group: 'Sound', weight: 1.6, look: 'flow', about: 'Hear the Mac’s sound on this device, through its speaker or your headphones', find: 'stream audio wireless headphones',
    options: { quiet: [false, 'switch', 'The Mac itself stays silent meanwhile'] }, demo: () => ({ may: true, on: false }),
    make(el, o, tile) {
      el.append(tile.head()); const may = permit(el, tile), pad = keys(el, 1), draw2 = faders(el, (_, v) => { heard.loud = v / 100; if (heard.gain) heard.gain.gain.value = heard.loud; draw(); }); el.classList.add('icons-l');
      const flip = async () => { heard.on = !heard.on; if (heard.on) heard.last = Date.now(); else { heard.context?.close(); heard.context = null; heard.next = 0; } draw(); try { await tile.send({ type: 'listen', value: heard.on }); } catch { heard.on = false; } draw(); };
      const draw = () => { pad.draw([{ title: t(heard.on ? 'Playing here' : 'Play here'), icon: 'headphones', on: !!heard.on, runs: !!heard.on && hearing(), act: flip }]); draw2(heard.on ? [{ id: 'loud', title: t('Volume here'), icon: 'speaker', value: heard.loud * 100 }] : []); };
      draw(); return { resize: pad.resize, data(d) { may(d); if (heard.on && !d.on && !hearing()) heard.on = false; draw(); } };
    },
  });

  // ---- radio
  const radio = { on: null, player: null, state: '' };
  const stationsOf = (o) => (o.stations ?? []).filter((s) => s.url);
  const STATION = () => ({ name: ['', 'text', 'Name'], url: ['', 'text', 'Address of its stream', { hint: 'https://…' }], logo: ['', 'text', 'Address of its picture'] });
  const found = (all) => all.map((s) => ({ name: s.name.trim(), url: s.url_resolved || s.url, logo: /^https?:/.test(s.favicon) ? s.favicon : '', note: [s.countrycode, s.codec, s.bitrate ? `${s.bitrate} kbit/s` : ''].filter(Boolean).join(', ') }));
  kind('radio', {
    name: 'Radio', group: 'Sound', weight: 2.4, look: 'flow', about: 'Internet radio, played by the Mac or by this device', find: 'station stream music news',
    options: {
      stations: [[{ name: 'Radio Paradise', url: 'https://stream.radioparadise.com/mp3-128', logo: '' }, { name: 'FIP', url: 'https://icecast.radiofrance.fr/fip-midfi.mp3', logo: '' }], 'items', 'Stations', { of: STATION, one: 'station', called: (s) => s.name || 'New station', most: 40, find: { hint: 'Find a station by its name', from: 'radio-browser.info, a free public list', url: (words) => `https://de1.api.radio-browser.info/json/stations/search?name=${encodeURIComponent(words)}&limit=12&hidebroken=true&order=clickcount&reverse=true`, read: found } }],
      where: ['mac', { mac: 'On the Mac', here: 'On this device' }, 'Play it'], loud: [80, [5, 100], 'Volume on this device', { when: (o) => o.where === 'here' }],
    },
    net: (o) => ({ every: 86400, allow: stationsOf(o).filter((s) => s.logo).map((s) => ({ start: s.logo, as: 'image' })) }), demo: () => ({}),
    make(el, o, tile) {
      const all = stationsOf(o), here = o.where === 'here', now = h('small'), logos = {}; let on, wait = 0; el.append(tile.head(now)); const pad = keys(el, 0, tile);
      const say = () => { on = here ? radio.on : on; text(now, on ? (radio.state || '') : ''); };
      const draw = () => { tile.none(all.length ? '' : t('Add stations in the settings')); pad.draw(all.map((s) => ({ title: s.name, image: logos[s.url], icon: logos[s.url] ? '' : 'live', on: on === s.url, runs: on === s.url && radio.state === '', act: () => tap(s.url) }))); };
      const stop = () => { radio.player?.pause(); radio.player?.removeAttribute('src'); radio.on = null; radio.state = ''; };
      const tap = async (url) => {
        const same = on === url; wait = Date.now() + 4000; on = same ? null : url; radio.state = same ? '' : t('Loading…');
        if (here) {
          stop(); if (!same) {
            radio.player ??= new Audio(); radio.on = url; radio.state = t('Loading…'); radio.player.src = url; radio.player.volume = o.loud / 100;
            radio.player.onplaying = () => { radio.state = ''; say(); draw(); }; radio.player.onerror = () => { if (radio.on !== url) return; stop(); toast(t('This station can’t be reached')); say(); draw(); }; quietly(radio.player.play());
          }
        } else quietly(tile.send(same ? { type: 'stop' } : { type: 'play', value: url }));
        say(); draw();
      };
      for (const s of all) if (s.logo) tile.fetch(s.logo).then((src) => { if (`${src}`.startsWith('data:image')) { logos[s.url] = src; draw(); } }, () => {});
      say(); draw();
      return { resize: pad.resize, data(d) {
        if (here || !('on' in d) || (Date.now() < wait && (d.on?.address ?? null) !== on)) return;
        if (on && !d.on && radio.state) toast(t('This station can’t be reached')); on = d.on?.address ?? null; radio.state = d.on && !d.on.heard ? t('Loading…') : ''; say(); draw();
      } };
    },
  });
  kind('sleep', {
    name: 'Sleep timer', group: 'Sound', weight: 1.4, look: 'flow', about: 'The music gets quieter and stops by itself, for falling asleep', find: 'stop music later bed', options: { minutes: ['15 30 45 60', 'text', 'Minutes to choose from'] }, demo: () => ({ left: 1520 }),
    make(el, o, tile) {
      const left = h('b.left'), note = h('p.note'), turn = circle(el, h('div', {}, left, note)), choices = `${o.minutes}`.match(/\d+/g)?.map(Number).filter(Boolean).slice(0, 6) ?? [30]; let end = 0, whole = 1;
      const set = (m) => { whole = m * 60; end = m ? Date.now() + m * 60000 : 0; draw(); quietly(tile.send({ type: 'set', value: m })); };
      const off = h('button', { onclick: () => set(0) }, t('Off')); el.classList.add('sleeping', 'focus'); el.append(h('div.chips', {}, choices.map((m) => h('button', { onclick: () => set(m) }, `${m}`)), off));
      const draw = () => { const s = Math.max(0, (end - Date.now()) / 1000); text(left, end ? clock(s) : t('Off')); text(note, end ? t('until it stops') : t('minutes')); turn(end ? s / whole : 0); off.hidden = !end; };
      return { tick: draw, data(d) { if (d.left == null) end = 0; else { const to = Date.now() + d.left * 1000; if (Math.abs(to - end) > 2500) end = to; whole = Math.max(whole, d.left); } draw(); } };
    },
  });

  // ---- trackpad, numbers and typing
  kind('trackpad', {
    name: 'Trackpad', group: 'Keys', weight: 4, look: 'pad', about: 'Moves the Mac’s pointer. Tap, tap with two fingers, scroll, and hold to drag', find: 'mouse touchpad pointer remote',
    options: { speed: [1.6, [.4, 4, .1], 'Pointer speed'], quick: [true, 'switch', 'Fast moves go further'], scroll: [1.2, [.3, 4, .1], 'Scroll speed'], natural: [true, 'switch', 'Content follows the fingers'], edge: ['right', { right: 'On the right', left: 'On the left', none: 'None' }, 'Strip to scroll with one finger'], three: ['desktops', { desktops: 'Changes desktops and shows all windows', none: 'Nothing' }, 'Swiping with three fingers'], buttons: [false, 'switch', 'Buttons below'], buzz: [true, 'switch', 'Feel a tap'] },
    make(el, o, tile) {
      const pad = h('div.pad-area', { 'aria-label': t('Trackpad') }, h('span', {}, t('Trackpad'))), strip = o.edge === 'none' ? null : h(`div.pad-edge.${o.edge}`, { 'aria-hidden': 'true' }); const may = permit(el, tile, PRESS, ''); el.append(pad); if (strip) pad.append(strip);
      const send = (type, value, quiet) => quietly(tile.send({ type, value }, quiet)), feel = () => o.buzz && app('vibrate', [12]);
      const fingers = new Map(); let most = 0, far = 0, start = 0, sum = [0, 0], kindOf = '', drag = false, held, frame, last = 0, speed = [0, 0], glide, tapped = 0, swipe = [0, 0], failed = false;
      const flush = () => { frame = null; const [x, y] = sum; if (!x && !y) return; sum = [0, 0]; quietly(tile.send({ type: kindOf === 'scroll' ? 'scroll' : 'move', value: [Math.round(x * 100) / 100, Math.round(y * 100) / 100] }, failed)).then(() => {}); failed = true; };
      const push = (x, y) => { sum[0] += x; sum[1] += y; frame ??= requestAnimationFrame(flush); };
      const stop = () => { cancelAnimationFrame(glide); glide = null; };
      const click = (what) => { feel(); send('click', what); };
      pad.onpointerdown = (e) => {
        e.preventDefault(); pad.setPointerCapture(e.pointerId); stop();
        if (!fingers.size) { most = far = 0; start = Date.now(); sum = [0, 0]; swipe = [0, 0]; failed = false; kindOf = strip && e.target === strip ? 'scroll' : 'move'; held = setTimeout(() => { if (far < 8 && fingers.size === 1 && kindOf === 'move') { drag = true; el.classList.add('dragging'); click('down'); } }, 420); }
        fingers.set(e.pointerId, [e.clientX, e.clientY]); most = Math.max(most, fingers.size); if (fingers.size > 1) clearTimeout(held);
        if (fingers.size === 2 && !drag) { flush(); kindOf = 'scroll'; } if (fingers.size === 3) { kindOf = 'swipe'; sum = [0, 0]; }
      };
      pad.onpointermove = (e) => {
        const from = fingers.get(e.pointerId); if (!from) return; let [dx, dy] = [e.clientX - from[0], e.clientY - from[1]]; fingers.set(e.pointerId, [e.clientX, e.clientY]); far += Math.hypot(dx, dy); if (far >= 8) clearTimeout(held);
        if (far < 4 && !drag) return; // a finger is never quite still
        const n = fingers.size, now = performance.now(), gap = Math.max(4, now - last); last = now;
        if (kindOf === 'swipe') { swipe[0] += dx / n; swipe[1] += dy / n; return; }
        if (kindOf === 'scroll') { const by = o.scroll * (o.natural ? 1 : -1) / n; dx *= by; dy *= by; speed = [speed[0] * .6 + dx / gap * .4, speed[1] * .6 + dy / gap * .4]; return push(dx, dy); }
        const v = Math.hypot(dx, dy) / gap, by = o.speed * (o.quick ? Math.min(3.2, .7 + v * .9) : 1); push(dx * by, dy * by);
      };
      const up = (e) => {
        if (!fingers.delete(e.pointerId) || fingers.size) return; clearTimeout(held); if (frame) { cancelAnimationFrame(frame); flush(); } const short = Date.now() - start < 260 && far < 10;
        if (drag) { drag = false; el.classList.remove('dragging'); return send('click', 'up'); }
        if (e.type === 'pointercancel') return;
        if (kindOf === 'swipe') { const [x, y] = swipe; if (o.three !== 'none' && Math.max(Math.abs(x), Math.abs(y)) > 45) send('press', `ctrl+Arrow${Math.abs(x) > Math.abs(y) ? (x < 0 ? 'Right' : 'Left') : y < 0 ? 'Up' : 'Down'}`); else if (short) click('middle'); return; }
        if (short) { if (most === 2) return click('right'); if (kindOf === 'scroll') return; const again = Date.now() - tapped < 320; tapped = again ? 0 : Date.now(); return click(again ? 'double' : 'left'); }
        if (kindOf === 'scroll' && performance.now() - last < 60 && Math.hypot(...speed) > .25) { let before = performance.now(); const roll = (now) => { const gap = Math.min(40, now - before); before = now; push(speed[0] * gap, speed[1] * gap); speed = speed.map((s) => s * .955 ** (gap / 16)); glide = Math.hypot(...speed) > .03 ? requestAnimationFrame(roll) : null; }; glide = requestAnimationFrame(roll); }
      };
      pad.onpointerup = pad.onpointercancel = up;
      if (o.buttons) { const b = (what, name) => h('button', { 'aria-label': t(name), onpointerdown: () => { feel(); if (what === 'left') send('click', 'down'); else send('click', 'right'); }, ...(what === 'left' ? { onpointerup: () => send('click', 'up'), onpointercancel: () => send('click', 'up') } : {}) }, t(name)); el.append(h('div.pad-buttons', {}, b('left', 'Left click'), b('right', 'Right click'))); }
      return { data: may, stop() { stop(); clearTimeout(held); if (drag) send('click', 'up', true); } };
    },
  });
  const PAD = [['7', 'Numpad7'], ['8', 'Numpad8'], ['9', 'Numpad9'], ['÷', 'NumpadDivide'], ['4', 'Numpad4'], ['5', 'Numpad5'], ['6', 'Numpad6'], ['×', 'NumpadMultiply'], ['1', 'Numpad1'], ['2', 'Numpad2'], ['3', 'Numpad3'], ['−', 'NumpadSubtract'], ['0', 'Numpad0'], [',', 'NumpadDecimal'], ['⌫', 'Backspace'], ['+', 'NumpadAdd'], ['Tab', 'Tab'], ['=', 'NumpadEqual'], ['Esc', 'Escape'], ['⏎', 'NumpadEnter']];
  const NAMES = { '÷': 'Divide', '×': 'Multiply', '−': 'Minus', '⌫': 'Delete', '+': 'Plus', '=': 'Equals', '⏎': 'Enter', ',': 'Decimal' };
  kind('numpad', {
    name: 'Number pad', group: 'Keys', weight: 2.4, look: 'flow', about: 'The number keys a laptop doesn’t have', find: 'numeric keypad digits', options: { buzz: [true, 'switch', 'Feel a tap'] },
    make(el, o, tile) { const may = permit(el, tile, PRESS, ''), pad = keys(el, 4); el.classList.add('digits'); pad.draw(PAD.map(([title, key]) => ({ title, label: t(NAMES[title] ?? title), act: () => { if (o.buzz) app('vibrate', [10]); quietly(tile.send({ type: 'press', value: key })); } }))); return { data: may, resize: pad.resize }; },
  });
  /** What to press and type so that `before` becomes `after`: only the end is typed again. */
  const change = (before, after) => { const a = [...before], b = [...after]; let same = 0; while (same < a.length && same < b.length && a[same] === b[same]) same++; return [a.length - same, b.slice(same).join('')]; };
  kind('typing', {
    name: 'Typing', group: 'Keys', weight: 1.8, look: 'flow', about: 'Type or dictate on this device, and it appears on the Mac', find: 'keyboard dictation voice text',
    options: { live: [true, 'switch', 'Letter by letter', { note: 'Otherwise the text is sent when you tap Send.' }], enter: [false, 'switch', 'Press Return after sending', { when: (o) => !o.live }], arrows: [true, 'switch', 'Show arrow keys'] },
    make(el, o, tile) {
      const area = h('textarea', { placeholder: t(o.live ? 'What you type here appears on your Mac' : 'Write here, then tap Send'), 'aria-label': t('Text for your Mac'), autocapitalize: 'sentences' }); let there = '', line = Promise.resolve(), late;
      const send = (type, value) => { line = line.then(() => tile.send({ type, value })).catch(() => {}); return line; }; // one after the other, or letters change places
      const follow = () => { clearTimeout(late); const [back, words] = change(there, area.value); there = area.value; for (let i = 0; i < back; i++) send('press', 'Backspace'); if (words) send('type', words); };
      area.oninput = (e) => { if (!o.live) return; clearTimeout(late); late = setTimeout(follow, e.isComposing ? 140 : 30); };
      const whole = async () => { if (o.live) { follow(); send('press', 'Enter'); } else { if (!area.value) return; send('type', area.value); if (o.enter) send('press', 'Enter'); } area.value = there = ''; };
      const small = (key, i, label) => h('button.round', { 'aria-label': t(label), onclick: () => send('press', key) }, icon(i));
      el.append(tile.head()); const may = permit(el, tile, PRESS, ''); el.append(area, h('div.pad-buttons.typing-keys', {}, o.arrows ? [small('ArrowLeft', 'left', 'Left'), small('ArrowUp', 'up', 'Up'), small('ArrowDown', 'down', 'Down'), small('ArrowRight', 'right', 'Right')] : [], h('button.send', { onclick: whole }, t(o.live ? 'Return' : 'Send')))); return { data: may };
    },
  });

  /** Something the Mac wants to say here: from a key, and later from rules. */
  window.lapNote = ({ text: words, speak, ring: tune }) => {
    if (words) toast(t(words), 6000); if (tune) ring(typeof tune === 'string' ? tune : 'soft');
    if (speak && words) location.protocol === 'file:' ? app('speak', { text: words }) : window.speechSynthesis?.speak(new SpeechSynthesisUtterance(words));
  };
  Object.assign(lap, { DOES, typed: change, permit, PRESS });
}
