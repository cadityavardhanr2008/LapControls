'use strict';
{
  const { kind, h, svg, t, text, icon, slide, clock, position, act, cover, state, look } = lap;

  /** What a record is pressed from. Splashes and marble are drawn once as a picture, so turning them costs nothing. */
  function pressing(vinyl, own, [deep, mid, warm, light]) {
    const picture = (inner) => `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400">${inner}</svg>`)}")`;
    if (vinyl === 'splash') {
      let seed = 7; const any = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
      return picture(`<rect width="400" height="400" fill="${light}"/>${Array.from({ length: 230 }, () => { const far = 40 + any() * 165, wide = 1 + any() * any() * 8; return `<ellipse cx="${200 + far}" cy="200" rx="${wide * (1.5 + any() * 4)}" ry="${wide}" fill="${[deep, mid, warm][Math.floor(any() * 3)]}" transform="rotate(${any() * 360} 200 200)"/>`; }).join('')}`);
    }
    if (vinyl === 'marble') return picture(`<filter id="m" x="0" y="0" width="1" height="1"><feTurbulence type="fractalNoise" baseFrequency=".006 .014" numOctaves="4" seed="4"/><feColorMatrix values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 7 0 0 0 -3.1"/><feComposite in="SourceGraphic" operator="in"/></filter><rect width="400" height="400" fill="${mid}"/><rect width="400" height="400" fill="${warm}" filter="url(#m)"/><g transform="rotate(130 200 200)"><rect x="-60" y="-60" width="520" height="520" fill="${light}" opacity=".7" filter="url(#m)"/></g>`);
    const plain = { black: '#121417', white: '#efece6', song: warm, own: own || '#7099c0' }[vinyl];
    return { half: `linear-gradient(90deg, ${warm} 50%, ${mid} 50%)`, clear: 'linear-gradient(rgba(255,255,255,.16), rgba(255,255,255,.16))' }[vinyl] ?? `linear-gradient(${plain}, ${plain})`;
  }

  // ---- a record player. The arm turns about P, its needle is LONG away from there, and the record's middle is C. All in hundredths of the record.
  const P = [112, 16], C = [50, 50], LONG = 68, FAR = Math.hypot(P[0] - C[0], P[1] - C[1]), EDGE = 47, LABEL = 21.5, REST = 3, deg = (a) => a * 180 / Math.PI, TO_C = deg(Math.atan2(P[0] - C[0], C[1] - P[1]));
  /** How far the arm is turned when its needle is `r` away from the middle, and the other way round. A song begins at the edge and ends at the label. */
  const turned = (r) => TO_C - deg(Math.acos((FAR ** 2 + LONG ** 2 - r ** 2) / (2 * FAR * LONG))), reach = (angle) => Math.sqrt(Math.max(0, FAR ** 2 + LONG ** 2 - 2 * FAR * LONG * Math.cos((TO_C - angle) / 180 * Math.PI)));
  const groove = (part) => turned(EDGE - (EDGE - LABEL) * Math.min(1, Math.max(0, part))), partOf = (angle) => Math.min(1, Math.max(0, (EDGE - reach(angle)) / (EDGE - LABEL)));
  function player(el) {
    const s = (tag, props, ...inside) => svg(tag, props, ...inside), fade = (id, stops, more = {}) => s('linearGradient', { id, ...more }, ...stops.map(([at, c]) => s('stop', { offset: at, 'stop-color': c }))), ball = (id, stops) => s('radialGradient', { id, cx: .36, cy: .3, r: .8 }, ...stops.map(([at, c]) => s('stop', { offset: at, 'stop-color': c })));
    const TUBE = 'M0 -9V30C0 40 4.6 44 4.6 51.5L3.7 57', HEAD = { transform: 'translate(3.7 56.5) rotate(17.8)' }, shell = 'M-2.1 0H2.1L3 2.2V9.5a1.4 1.4 0 0 1-1.4 1.4H-1.6A1.4 1.4 0 0 1-3 9.5V2.2Z';
    const picture = s('svg', { viewBox: '0 0 124 100' },
      s('defs', {}, fade('lap-weight', [[0, '#2b3035'], [.22, '#9aa5ac'], [.42, '#eef2f4'], [.62, '#87929a'], [1, '#23282c']]), fade('lap-shell', [[0, '#15181b'], [.4, '#59626a'], [1, '#1b1f23']]), ball('lap-base', [[0, '#7d8790'], [.5, '#3b4249'], [1, '#1a1e22']]), ball('lap-knob', [[0, '#ffffff'], [.45, '#aab4ba'], [1, '#4c555c']])),
      s('g', { class: 'stand' }, s('circle', { cx: P[0], cy: P[1], r: 10.8, fill: 'url(#lap-base)' }), s('circle', { cx: P[0], cy: P[1], r: 8.2, fill: 'none', stroke: '#0f1214', 'stroke-width': .7 }), s('path', { d: 'M115.5 51.5v8.5', stroke: '#0f1214', 'stroke-width': 4.2, 'stroke-linecap': 'round' }), s('path', { d: 'M115 51.5v8.5', stroke: '#78828a', 'stroke-width': 1.7, 'stroke-linecap': 'round' })),
      s('g', { transform: `translate(${P})` },
        s('g', { class: 'shade' }, s('path', { d: TUBE }), s('path', { d: 'M0 -13.5v6', 'stroke-width': 8 }), s('g', HEAD, s('path', { d: shell, 'stroke-width': .5, fill: '#000' }))),
        s('g', { class: 'arm' },
          s('path', { d: TUBE, stroke: '#4d565d', 'stroke-width': 3.1 }), s('path', { d: TUBE, stroke: '#b9c3c9', 'stroke-width': 2.2 }), s('path', { d: TUBE, stroke: '#fff', 'stroke-width': .7, transform: 'translate(-.45 0)' }),
          s('rect', { x: -4.5, y: -15, width: 9, height: 8.5, rx: 1.3, fill: 'url(#lap-weight)' }), ...[-13, -11.2, -9.4].map((y) => s('path', { d: `M-4.5 ${y}h9`, stroke: 'rgba(0,0,0,.28)', 'stroke-width': .4 })), s('rect', { x: -2.6, y: -6.5, width: 5.2, height: 2, rx: .6, fill: 'url(#lap-weight)' }),
          s('g', HEAD, s('path', { d: 'M2.6 5.5c3 .2 4.3 1.2 5.1 3.2', stroke: '#c9d2d7', 'stroke-width': 1 }), s('path', { d: shell, fill: 'url(#lap-shell)', stroke: '#8c979e', 'stroke-width': .35 }), s('path', { d: 'M-1.7 3.4h3.4M-1.7 8.2h3.4', stroke: '#c9d2d7', 'stroke-width': .7, 'stroke-linecap': 'round' }), s('rect', { x: -1.9, y: 9.4, width: 3.8, height: 2.6, rx: .5, fill: '#b8493f' })),
          s('circle', { r: 4.8, fill: 'url(#lap-knob)', stroke: '#2b3035', 'stroke-width': .5 }), s('circle', { r: 1.7, fill: '#2b3035' }),
          s('path', { class: 'grip', d: `${TUBE}L0 72` }))));
    const arm = picture.querySelector('.arm'), grip = picture.querySelector('.grip'), put = (angle) => el.style.setProperty('--arm', `${angle.toFixed(2)}deg`); let held = null;
    const of = () => (state.media?.length ? position() / state.media.length : 0), can = () => state.media?.can?.seek !== false && state.media?.length > 0;
    const at = (e) => { const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(picture.getScreenCTM().inverse()); return deg(Math.atan2(P[0] - p.x, p.y - P[1])); };
    grip.onpointerdown = (e) => { if (!state.media?.title || e.button) return; e.preventDefault(); e.stopPropagation(); grip.setPointerCapture(e.pointerId); held = { off: parseFloat(el.style.getPropertyValue('--arm')) - at(e), from: at(e), moved: false }; el.classList.add('lifted'); };
    grip.onpointermove = (e) => {
      if (!held) return; const now = at(e); if (!held.moved && Math.abs(now - held.from) < 1.5) return;
      if (!held.moved) { held.moved = true; if (state.media.playing) act({ type: 'pause' }, { playing: false }); } // a lifted needle is silent
      held.angle = Math.min(turned(LABEL), Math.max(-4, now + held.off)); held.over = reach(held.angle) < EDGE + 2.5; put(held.angle); el.dispatchEvent(new CustomEvent('needle', { detail: held.over && can() ? partOf(held.angle) : null }));
    };
    const drop = (e) => {
      if (!held) return; const { moved, over, angle } = held; held = null; el.classList.remove('lifted'); if (e.type === 'pointercancel') { el.dispatchEvent(new CustomEvent('needle', { detail: null })); return me.follow(); }
      if (!moved) touch(); // only touched: on with it, or back to its rest
      else if (over) { const to = Math.max(0, Math.min(partOf(angle) * state.media.length, state.media.length - 5)); /* never right onto the end */ (can() ? act({ type: 'seek', value: to }, { position: to }) : Promise.resolve()).then(() => act({ type: 'play' }, { playing: true })); }
      el.dispatchEvent(new CustomEvent('needle', { detail: null })); me.follow();
    };
    const touch = () => { if (state.media?.title) act({ type: state.media.playing ? 'pause' : 'play' }, { playing: !state.media.playing }); };
    grip.onpointerup = grip.onpointercancel = drop;
    const me = { picture, touch, get held() { return !!held?.moved; }, follow() { if (!held) put(state.media?.playing ? groove(of()) : REST); } }; put(REST); return me;
  }

  kind('slim', {
    name: 'Music strip', group: 'Sound', weight: .8, about: 'One low row: previous, play, next, where the song is, and the volume', find: 'mini player small transport bar controls',
    options: { song: [true, 'switch', 'Name of the song'], time: [true, 'switch', 'Where the song is'], volume: [true, 'switch', 'Volume'] },
    make(el, o, tile) {
      const key = (i, label, press) => h('button.round', { 'aria-label': t(label), onclick: press }, icon(i)), range = (label, max) => h('input', { type: 'range', min: 0, max, step: 1, 'aria-label': t(label) }), fill = (s) => s.style.setProperty('--at', `${s.value / s.max * 100}%`);
      const play = key('play', 'Play', () => { const on = state.media?.playing; act({ type: on ? 'pause' : 'play' }, { playing: !on }); }), title = h('b'), seek = range('Song position', 1), at = h('span'), volume = range('Mac volume', 100); let last = 0;
      const loud = () => { last = Date.now(); act({ type: 'volume', value: +volume.value }, { volume: +volume.value }); }; volume.oninput = () => { fill(volume); if (Date.now() - last > 60) loud(); }; volume.onchange = loud;
      seek.oninput = () => { fill(seek); text(at, clock(+seek.value)); }; seek.onchange = () => act({ type: 'seek', value: +seek.value }, { position: +seek.value });
      el.classList.add('slim'); el.append(h('div.slim-row', {}, h('div.slim-keys', {}, key('previous', 'Previous song', () => act({ type: 'previous' })), play, key('next', 'Next song', () => act({ type: 'next' }))),
        o.song || o.time ? h('div.slim-song', {}, o.song ? title : null, o.time ? h('div', {}, seek, at) : null) : null, o.volume ? h('label.slim-volume', {}, icon('volume'), volume) : null));
      return {
        media(m) { tile.none(m?.title ? '' : t('Nothing is playing')); if (!m) return; text(title, m.title); play.replaceChildren(icon(m.playing ? 'pause' : 'play')); play.setAttribute('aria-label', t(m.playing ? 'Pause' : 'Play')); if (m.volume != null) slide(volume, m.volume, 100); seek.disabled = !(m.length > 0 && m.can?.seek !== false); },
        tick() { const m = state.media; if (!m || seek.matches(':active')) return; const p = position(); text(at, clock(p)); slide(seek, Math.floor(p), Math.floor(m.length) || 1); },
      };
    },
  });

  const WAYS = { Bluetooth: 'bluetooth', Cable: 'cable', USB: 'usb', AirPlay: 'wifi' };
  kind('music', {
    name: 'Music', group: 'Sound', weight: 5.2, about: 'What is playing, with its cover, controls and volume',
    options: {
      record: ['sleeve', { sleeve: 'Cover and vinyl', cover: 'Only the cover', whole: 'Only the vinyl', deck: 'A record player with an arm you can lift', picture: 'The cover printed on the vinyl', none: 'Neither, only the song’s name' }, 'Show', { part: 'Cover and vinyl' }],
      vinyl: ['black', { black: 'Black', song: 'In the colour of the song', half: 'Half and half', marble: 'Marble', splash: 'Splashes', clear: 'Clear', white: 'White', own: 'My colour' }, 'Pressed in', { when: (o) => !['picture', 'cover', 'none'].includes(o.record) }], ink: ['', 'color', 'My colour', { when: (o) => o.vinyl === 'own' && !['picture', 'cover', 'none'].includes(o.record) }],
      speed: ['slow', { slow: 'Slowly', 33: '33 times a minute, like an album', 45: '45 times a minute, like a single', still: 'Not at all' }, 'It turns', { when: (o) => !['cover', 'none'].includes(o.record) }],
      waves: ['bars', { bars: 'Bars from the middle', floor: 'Bars from below', fine: 'Fine lines', dots: 'Jumping dots', ribbon: 'A flowing wave', pulse: 'Rings', none: 'Nothing' }, 'Under the artist', { part: 'The bars in the middle' }],
      hue: ['one', { one: 'One colour', two: 'Two colours that blend', song: 'The colours of the song’s cover', rainbow: 'A rainbow' }, 'They have', { when: (o) => o.waves !== 'none' }],
      lit: ['', 'color', 'Their colour', { none: 'As in Look, Colours', song: true, when: (o) => o.waves !== 'none' && ['one', 'two'].includes(o.hue) }], lit2: ['', 'color', 'Their second colour', { none: 'As in Look, Colours', song: true, when: (o) => o.waves !== 'none' && o.hue === 'two' }],
      many: [9, [3, 48], 'How many', { when: (o) => !['none', 'ribbon', 'pulse'].includes(o.waves) }], high: [30, [5, 100, 5], 'How big', { note: 'A part of the room under the artist, so it grows and shrinks with the tile. 100 fills all of it.', when: (o) => o.waves !== 'none' }], wide: [100, [50, 400, 10], 'How wide', { note: '100 keeps its shape.', when: (o) => !['none', 'pulse'].includes(o.waves) }], pace: [100, [30, 250, 10], 'How fast', { when: (o) => o.waves !== 'none' }],
      out: [true, 'switch', 'Show where it plays', { note: 'The name of your headphones or speakers, and whether they are on Bluetooth or on a cable.', part: 'Where it plays' }],
      skip: [false, 'switch', 'Keys for 15 seconds back and forward', { part: 'Keys' }], modes: [false, 'switch', 'Keys for shuffle and repeat'],
    },
    make(el, o) {
      el.classList.add(`as-${o.record}`, `press-${o.vinyl}`, `turns-${o.speed}`);
      const plate = h('div.plate', {}, h('i')), deck = o.record === 'deck' ? player(el) : null;
      let ramp; const turn = (to) => { // a platter is heavy: it takes a moment to get going, and to stop
        cancelAnimationFrame(ramp); el.classList.add('turning'); const spin = plate.getAnimations()[0], from = to ? 0 : 1, began = performance.now(); if (!spin) return el.classList.toggle('turning', !!to);
        (function step() { const p = Math.min(1, (performance.now() - began) / 900); spin.playbackRate = from + (to - from) * p * (2 - p) || .001; if (p < 1 && el.isConnected) ramp = requestAnimationFrame(step); else if (!to) el.classList.remove('turning'); })();
      };
      const RAINBOW = ['#ff5f6d', '#ffb84d', '#f7f06b', '#5be37d', '#4dc9ff', '#b48cff', '#ff7ad9'], lit = o.lit || 'var(--glow)', across = (at) => (o.hue === 'two' ? `color-mix(in srgb, ${o.lit2 || 'var(--glow2)'} ${at * 100}%, ${lit})` : o.hue === 'song' ? `color-mix(in oklab, var(--song2) ${Math.abs(at * 2 - 1) * 100}%, var(--song))` : o.hue === 'rainbow' ? RAINBOW[Math.round(at * 6)] : lit);
      const count = { ribbon: 3, pulse: 3, none: 0 }[o.waves] ?? o.many, bars = Array.from({ length: count }, (_, n) => { const i = o.waves === 'ribbon' ? svg('svg', { viewBox: '0 0 200 20', preserveAspectRatio: 'none' }, svg('path', { d: 'M0 10q12.5-18 25 0t25 0 25 0 25 0 25 0 25 0 25 0 25 0' })) : h('i'); i.style.setProperty('--hue', across(count > 1 ? n / (count - 1) : 0)); i.style.setProperty('--n', n); return i; });
      const waves = h(`div.waves.w-${o.waves}`, { 'aria-hidden': 'true' }, bars); waves.style.setProperty('--pace', 100 / o.pace);
      // `tall` is from before, in hundredths of 26 pixels. Its look stays until somebody moves the new slider
      const high = o.tall && o.high === 30 ? Math.min(100, o.tall * .15) : o.high, between = { fine: 2, dots: .7 }[o.waves] ?? 1, shape = { ribbon: 10, pulse: 1, fine: count * .23, dots: count * .4 }[o.waves] ?? count * .31;
      waves.style.setProperty('--high', high / 100); waves.style.setProperty('--shape', shape * (o.waves === 'pulse' ? 1 : o.wide / 100)); waves.style.setProperty('--gap', `${100 * between / Math.max(1, count * (1 + between) - between)}%`); waves.style.setProperty('--dot', `${100 / Math.max(1, count * 1.7 - .7)}cqw`);
      const sleeve = h('div.sleeve'), title = h('h2.title'), artist = h('p.artist'), where = h('span'), out = h('p.out', { hidden: true }), elapsed = h('span.elapsed'), length = h('span.length');
      const song = h('div.song', {}, title, artist, out, waves);
      const seek = h('input.seek', { type: 'range', min: 0, max: 1, step: 1, 'aria-label': t('Song position') });
      const volume = h('input', { type: 'range', min: 0, max: 100, 'aria-label': t('Mac volume') });
      const key = (name, label, onclick, big) => h(`button.${name}${big ? '.big' : ''}`, { 'aria-label': t(label), onclick }, icon(name));
      const previous = key('previous', 'Previous song', () => act({ type: 'previous' })), next = key('next', 'Next song', () => act({ type: 'next' }));
      const play = h('button.play.big', { onclick: () => { const on = state.media?.playing; act({ type: on ? 'pause' : 'play' }, { playing: !on }); } });
      const filled = (s) => s.style.setProperty('--at', `${(s.value / s.max) * 100}%`); let last = 0;
      seek.oninput = () => filled(seek); volume.oninput = () => { filled(volume); if (Date.now() - last > 60) loud(); }; // it is heard while the finger moves
      const jump = (by, i, label) => h('button.extra', { 'aria-label': t(label), onclick: () => { const to = Math.max(0, position() + by); act({ type: 'seek', value: to }, { position: to }); } }, icon(i)), back = jump(-15, 'skip back', 'Back 15 seconds'), on = jump(15, 'skip on', 'Forward 15 seconds');
      const mode = (type, label) => h('button.extra', { 'aria-label': t(label), onclick: () => act({ type }) }, icon(type)), shuffle = mode('shuffle', 'Shuffle'), repeat = mode('repeat', 'Repeat');
      seek.onchange = () => act({ type: 'seek', value: +seek.value }, { position: +seek.value });
      const loud = volume.onchange = () => { last = Date.now(); act({ type: 'volume', value: +volume.value }, { volume: +volume.value }); };
      el.append(
        h('div.record', { 'aria-hidden': 'true' }, h('div.disc', deck ? { onclick: deck.touch } : {}, plate), sleeve, deck?.picture),
        song,
        h('div.time', {}, seek, elapsed, length),
        h('div.keys', {}, o.modes ? shuffle : null, previous, o.skip ? back : null, play, o.skip ? on : null, next, o.modes ? repeat : null, h('label.volume', {}, icon('volume'), volume)));
      let shown, playing = false, plays, needle = null; el.addEventListener('needle', ({ detail }) => { needle = detail; if (detail == null) return; const p = detail * state.media.length; text(elapsed, clock(p)); slide(seek, Math.floor(p), Math.floor(state.media.length)); }); // where it would go on, while the arm is held
      const fit = () => { // a long title shrinks instead of being cut off, and never pushes the artist onto the bar below
        title.style.fontSize = title.style.overflowWrap = title.style.webkitLineClamp = ''; out.style.display = '';
        const full = () => [title, artist, out].reduce((sum, x) => sum + (x.offsetHeight && x.offsetHeight + parseFloat(getComputedStyle(x).marginTop)), 0) > song.clientHeight + 1;
        for (let size = parseFloat(getComputedStyle(title).fontSize); (title.scrollWidth > title.clientWidth || title.scrollHeight > title.clientHeight + 1 || full()) && size > 15; size *= .92) title.style.fontSize = `${size}px`;
        title.style.overflowWrap = 'anywhere';
        for (const lines of [2, 1]) if (full()) title.style.webkitLineClamp = lines;
        if (full()) out.style.display = 'none';
      };
      return {
        resize: fit,
        art(colors, url) { const art = `url("${url ?? cover(colors)}")`; sleeve.style.backgroundImage = art; el.style.setProperty('--art', art); el.style.setProperty('--press', o.record === 'picture' ? art : pressing(o.vinyl, o.ink, colors)); },
        media(m) {
          const can = m.can ?? { play: true, next: true, previous: true, seek: true }, key = `${m.title}\n${m.artist}`;
          if (shown !== key) { shown = key; text(title, m.title || t('Nothing is playing')); text(artist, m.artist); fit(); }
          if (playing !== !!m.playing) { playing = !!m.playing; turn(+playing); }
          text(length, m.length ? clock(m.length) : '');
          const way = o.out && m.title && m.out ? [m.out.icon, m.out.how, m.out.name].join('\n') : ''; if (plays !== way) { // on a cable or through the air, with a picture for each
            plays = way; out.hidden = !way; if (way) { const by = WAYS[m.out.how]; text(where, m.out.name); out.setAttribute('aria-label', [t('Plays on'), m.out.name, by && t(m.out.how)].filter(Boolean).join(' ')); out.replaceChildren(icon(m.out.icon), where, by ? icon(by) : ''); } fit();
          }
          if (play.dataset.on !== `${m.playing}`) { play.dataset.on = m.playing; play.setAttribute('aria-label', t(m.playing ? 'Pause' : 'Play')); play.replaceChildren(icon(m.playing ? 'pause' : 'play')); }
          play.disabled = !can.play; next.disabled = !can.next; previous.disabled = !can.previous;
          for (const b of [back, on]) b.disabled = !can.seek; for (const [b, v] of [[shuffle, m.shuffle], [repeat, m.repeat]]) { b.hidden = !v; b.setAttribute('aria-pressed', v > 1); }
          seek.disabled = !can.seek || !m.length;
          volume.disabled = m.volume == null; slide(volume, m.volume ?? 0);
        },
        tick() { if (!state.media) return; const p = position(); deck?.follow(); if (needle != null) return; text(elapsed, clock(p)); slide(seek, Math.floor(p), Math.floor(state.media.length) || 1); },
      };
    },
  });

  kind('lyrics', {
    name: 'Lyrics', group: 'Sound', weight: 3.3, about: 'The words, moving with the song. Tap a line to hear the song from there',
    options: { style: ['list', { list: 'Lines that move up', big: 'One big line', chat: 'Like a chat', float: 'Lines that float around', deep: 'Coming from far away' }, 'Style'],
      edge: [50, [0, 100, 5], 'Vignette', { note: 'The tile gets darker towards its edges, so the middle stands out. 0 is without.' }],
      early: [0, [-5, 10, .1], 'Seconds ahead of the song', { note: 'To sing along: each line comes this much earlier, so you can read it before you sing it. 1.5 is a good start. Below 0 the words come later.' }],
      hindi: ['telugu', { telugu: 'Telugu letters', latin: 'English letters', own: 'Hindi letters' }, 'Hindi songs are written in', { part: 'Letters', note: 'As they sound. Nothing is translated.' }], latin: [false, 'switch', 'Other songs in English letters', { note: 'Telugu, Tamil, Japanese and so on. Off, they stay in their own letters.' }], hide: [true, 'switch', 'Hide this tile when there are no lyrics', { part: 'When there are none', note: 'The other tiles take its place until a song has some.' }],
      paint: ['one', { one: 'One colour', two: 'Two colours that blend', song: 'The colours of the song’s cover', rainbow: 'A moving rainbow' }, 'The line being sung has', { part: 'The line being sung' }],
      lit: ['', 'color', 'Its colour', { none: 'As in Look, Colours', song: true, when: (o) => !['rainbow', 'song'].includes(o.paint) }], lit2: ['', 'color', 'Its second colour', { none: 'As in Look, Colours', song: true, when: (o) => o.paint === 'two' }],
      dress: ['plain', { plain: 'Plain', neon: 'Like a neon sign', outline: 'Only an outline', shadow: 'With a shadow', raised: 'Raised' }, 'Its letters are', { when: (o) => o.style !== 'chat' && o.mark !== 'box' }],
      shine: [0, [0, 100, 5], 'Glow', { note: 'Goes with every colour and every movement. 0 is without.' }],
      grow: [130, [100, 200, 5], 'How big it gets', { note: '100 is as big as the other lines.', when: (o) => o.style === 'list' }],
      mark: ['none', { none: 'Nothing', box: 'A box behind it', line: 'A line under it' }, 'Also gets', { when: (o) => o.style !== 'chat' }],
      move: ['none', { none: 'It is simply there', rise: 'Words fly in', slide: 'Slides in from the side', scatter: 'Words gather from everywhere', hop: 'Words hop', type: 'Like a typewriter', pop: 'Pops up', track: 'Letters move together', focus: 'Comes into focus', glitch: 'Flickers like an old screen' }, 'How it comes in', { part: 'Movement' }],
      live: ['none', { none: 'Nothing', fill: 'Fills with colour as it is sung', words: 'Lights up word by word', pulse: 'Its glow comes and goes', beat: 'Breathes', flicker: 'Flickers like a neon sign' }, 'While it is sung', { note: 'Goes with every way of coming in. Songs tell the time of each line, not of each word, so the words are spread evenly.' }],
      far: ['clear', { clear: 'Stay clear', soft: 'Go out of focus', wheel: 'Turn away like a wheel' }, 'Above and below', { part: 'The other lines', when: (o) => o.style !== 'big' }],
      rest: ['', 'color', 'Their colour', { none: 'White', song: true }], dim: [60, [20, 100, 5], 'How bright they are', { when: (o) => o.style !== 'big' }],
      large: [100, [60, 200, 5], 'Size of the words', { part: 'All the words' }], thick: [650, [100, 900, 50], 'How thick'], side: ['left', { left: 'On the left', center: 'In the middle', right: 'On the right' }, 'The words stand', { when: (o) => o.style !== 'chat' }] },
    make(el, o, tile) {
      el.classList.add(`words-${o.style}`, `mark-${o.style === 'chat' ? 'none' : o.mark}`, `side-${o.side}`, `paint-${o.paint === 'song' ? 'two' : o.paint}`, `move-${o.move}`, `live-${o.live}`, `far-${o.style === 'big' ? 'clear' : o.far}`); const css = (name, v) => el.style.setProperty(name, v);
      css('--dim', o.dim / 100); css('--edge', o.edge / 100); css('--grow', o.grow / 100); css('--large', o.large / 100); css('--thick', o.thick); if (o.lit2 && o.paint !== 'song') css('--glow2', o.lit2); if (o.rest) css('--rest', o.rest);
      const boxed = o.style === 'chat' || o.mark === 'box', dress = boxed ? 'plain' : o.dress, shine = Math.max(o.shine, dress === 'neon' ? 80 : 0, o.live === 'pulse' ? 70 : 0) / 100;
      el.classList.add(`dress-${dress}`); el.classList.toggle('glows', shine > 0); css('--shine', shine); el.classList.toggle('cut', !boxed && (o.live === 'fill' || o.paint !== 'one' && dress !== 'outline')); // cut: the colours are seen through the letters
      if (o.paint === 'song') { css('--glow', 'var(--song)'); css('--glow2', 'var(--song2)'); css('--ink', '#141619'); } else if (o.paint === 'rainbow') css('--glow', '#ffd9f2'); else if (o.lit.startsWith('var')) { css('--glow', o.lit); css('--ink', '#141619'); } else if (o.lit) { css('--glow', o.lit); css('--ink', parseInt(o.lit.slice(1, 3), 16) * .3 + parseInt(o.lit.slice(3, 5), 16) * .59 + parseInt(o.lit.slice(5), 16) * .11 > 120 ? '#141619' : '#fff'); }
      const list = h('ol.lines'); el.append(list, h('i.vignette'));
      const placed = ['float', 'deep'].includes(o.style), apart = o.live === 'words' || ['rise', 'hop', 'scatter', 'type'].includes(o.move), sung = (words) => (apart ? words.split(/(?<=\s)/) : [words]).map((w, n) => h(apart ? 'span.w.syl' : 'span.w', o.move === 'scatter' ? { style: `--fx:${(Math.sin(n * 91.7 + words.length) * 2.6).toFixed(2)}em;--fy:${(Math.cos(n * 47.3 + words.length) * 2.2).toFixed(2)}em;--fr:${Math.round(Math.sin(n * 13.1) * 50)}deg` } : {}, w));
      /** Where the lines around the one being sung are. Only these are drawn, however long the song is. */
      const SPOTS = [[26, 0], [74, 1], [74, 0], [26, 1], [50, 0], [50, 1]], around = (on) => {
        const far = el.clientHeight < 300 ? 1 : 2; [...list.children].forEach((li, n) => {
          const d = n - on, near = o.style === 'deep' ? d >= -1 && d <= 3 : d >= -far && d <= far + 1; li.classList.toggle('near', near); if (!near) return; li.style.setProperty('--d', d);
        });
        if (o.style === 'float') float(on);
      };
      /** Every line keeps its corner for as long as it is there. Above and below the one being sung there are two corners, and a row of its own at the edge if there is room for it. */
      const float = (on) => {
        const H = el.clientHeight, W = el.clientWidth, pad = 6 + H * .028, now = list.children[on], big = now ? Math.min(1.25, (W - 24) / now.offsetWidth) : 1, room = (H - (now?.offsetHeight ?? 0) * big) / 2 - pad;
        if (now) { now.style.setProperty('--y', `${H / 2}px`); now.style.setProperty('--big', big); }
        for (const side of [0, 1]) {
          const all = [...list.children].map((li, n) => ({ li, n, x: SPOTS[n % 6][0], tall: li.offsetHeight * .72 })).filter(({ li, n }) => n !== on && SPOTS[n % 6][1] === side && li.classList.contains('near'));
          const row = all.find((l) => l.x === 50), corners = all.filter((l) => l !== row), most = Math.max(0, ...corners.map((l) => l.tall)), edge = row && row.tall + pad + most <= room ? row.tall + pad : 0, left = room - edge;
          for (const l of all) {
            const own = l === row, space = own && edge ? row.tall : left, small = Math.min(1, space / l.tall, (own ? W - 24 : W / 2 - 8) / (l.li.offsetWidth * .72)), y = own && edge ? pad / 2 + row.tall / 2 : edge + pad / 2 + left / 2;
            l.li.classList.toggle('near', small > .6 && (!own || !!edge || !corners.length)); l.li.style.setProperty('--x', l.x); l.li.style.setProperty('--y', `${side ? H - y : y}px`); l.li.style.setProperty('--small', small); l.li.style.setProperty('--n', l.n % 6);
          }
        }
      };
      let shown, line = null, free = false, touched = 0, soon;
      for (const e of ['pointerdown', 'touchmove', 'wheel']) list.addEventListener(e, () => { touched = Date.now(); }, { passive: true }); // somebody reads on by themselves: it waits a moment before it follows the song again
      const jump = (at) => { const to = Math.max(0, at - o.early); touched = 0; act({ type: 'seek', value: to }, { position: to }); me.tick(); };
      const me = {
        resize() { line = null; },
        media(m) {
          if (!m.searching) tile.hide(o.hide && !m.lyrics.length); // while looking it stays as it was, so nothing jumps
          const key = [m.title, m.artist, m.length, m.lyrics.length, !!m.searching].join('\n');
          if (key === shown) return;
          shown = key; line = null; free = m.lyrics[0]?.[0] < 0; el.classList.toggle('free', free); list.scrollTop = 0;
          const lines = m.lyrics.length ? m.lyrics.map(([, words, latin, telugu]) => (telugu ? { telugu, latin }[o.hindi] : o.latin && latin) || words) : [t(m.searching ? 'Looking for the lyrics…' : m.title ? 'No lyrics for this song' : 'Lyrics show here when a song plays')], can = m.lyrics.length && !free && m.can?.seek !== false;
          list.replaceChildren(...lines.map((words, n) => h('li', {}, can ? h('button', { onclick: () => jump(m.lyrics[n][0]) }, ...sung(words || '♪')) : h('span.line', {}, ...(m.lyrics.length && !free ? sung(words || '♪') : [h('span.w', {}, words)])))));
        },
        tick() {
          if (!state.media || free) return; // without times the words only scroll
          el.classList.toggle('paused', !state.media.playing); const { lyrics, playing } = state.media, p = position() + +o.early, on = lyrics.findLastIndex(([at]) => at <= p), li = list.children[Math.max(0, on)], wait = lyrics[on + 1]?.[0] - p;
          clearTimeout(soon); if (playing && wait < .25) soon = setTimeout(me.tick, wait * 1000 + 5); // on the beat, not at the next look
          if (li && on >= 0) { // how much of the line is sung: the next line begins a little after its last word
            const part = Math.min(1, (p - lyrics[on][0]) / Math.max(.4, (lyrics[on + 1]?.[0] ?? lyrics[on][0] + 5) - lyrics[on][0]) / .88);
            if (o.live === 'fill') li.style.setProperty('--sung', `${part * 100}%`); if (apart) { const all = li.querySelectorAll('.w'); all.forEach((w, n) => { w.classList.toggle('sung', n / all.length <= part); if (o.live === 'fill') w.style.setProperty('--sung', `${Math.max(0, Math.min(1, part * all.length - n)) * 100}%`); }); }
          }
          if (!li || on === line) return;
          list.querySelector('.on')?.classList.remove('on'); if (on >= 0 || !state.media.lyrics.length) li.classList.add('on'); if (placed) around(on);
          if (Date.now() - touched < 4000) return; // `line` stays, so it catches up afterwards
          const first = line === null; line = on;
          if (!placed) list.scrollTo({ top: li.offsetTop + li.offsetHeight / 2 - el.clientHeight * .42, behavior: first || look.still ? 'instant' : 'smooth' });
        },
        stop() { clearTimeout(soon); },
      };
      return me;
    },
  });
}
