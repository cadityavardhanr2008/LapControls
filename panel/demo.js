'use strict';
// Made-up songs and readings. link.js offers the same two things for a real Mac: start(onState) and send(action).
window.demoSource = (() => {
  const songs = [
    { title: 'Slow Tram Home', artist: 'Mira Vale', length: 192, colors: ['#1d2126', '#43607d', '#7099c0', '#d8dde3'], lyrics: [
      [0, 'Last light on the overhead wires'], [6, 'Somebody hums at the back'], [12, 'All of the shops pull their shutters'], [18, 'Rain keeps the time on the track'],
      [25, 'Take the slow tram home with me'], [31, 'Let the city wander by'], [37, 'Nothing here we need to be'], [43, 'Only you and window sky'],
      [52, 'Coffee gone cold in a paper cup'], [58, 'You draw a map in the steam'], [64, 'Three more stops and we give it up'], [70, 'Or ride to the end of the dream'],
      [78, 'Take the slow tram home with me'], [84, 'Let the city wander by'], [92, 'Slow tram, slow tram'], [100, 'Carry us home']] },
    { title: 'Ninth Floor Garden', artist: 'The Understudies', length: 214, colors: ['#1b2420', '#3f5f55', '#7fa796', '#dde5e0'], lyrics: [
      [0, 'Tomatoes on the fire escape'], [6, 'A kettle and a folding chair'], [13, 'You said the roof was out of shape'], [19, 'We planted something anyway'],
      [27, 'Ninth floor garden'], [31, 'Closer to the weather'], [37, 'Ninth floor garden'], [41, 'Growing up together'],
      [50, 'The neighbours lend a watering can'], [57, 'The pigeons hold a morning show'], [64, 'We never really had a plan'], [70, 'We only wanted things to grow']] },
    { title: 'Salt and Static', artist: 'Okonjo Park', length: 178, colors: ['#22242c', '#4d536b', '#8b93b3', '#e0e2ea'], lyrics: [
      [0, 'Radio on the harbour wall'], [5, 'Half a song and half the sea'], [11, 'I can make out nothing at all'], [16, 'But it sounds enough like me'],
      [23, 'Salt and static'], [27, 'Turn it up a little higher'], [33, 'Salt and static'], [37, 'Catch it on a copper wire'],
      [46, 'Every boat comes in with news'], [52, 'Every wave erases some'], [58, 'Tune it till the signal moves'], [64, 'Tell me when the chorus comes']] },
  ];
  let i = 0, playing = true, position = 24, at = Date.now(), volume = 48, emit = () => {};
  const where = () => position + (playing ? (Date.now() - at) / 1000 : 0);
  const mark = (p) => { position = p; at = Date.now(); };
  const media = () => ({ media: { ...songs[i], position: where(), playing, volume, out: { name: 'Mira’s headphones', icon: 'headphones', how: 'Bluetooth' } } });
  const go = (step) => { i = (i + step + songs.length) % songs.length; mark(0); };
  const data = (page = lapPanel.page) => ({ data: Object.fromEntries((lapPanel.pages[page]?.items ?? []).flatMap((it) => [it, ...it.inner]).filter(({ tile }) => lap.kinds[tile.kind].demo).map(({ tile }) => [tile.id, lap.kinds[tile.kind].demo({ ...lap.defaults(tile.kind), ...tile.options }, tile)])) });
  const kept = () => { try { return JSON.parse(localStorage.getItem('lap-kept')) ?? {}; } catch { return {}; } };
  const pages = [{ name: 'Home', tiles: ['music', 'lyrics', 'clock', 'timer', 'memory', 'storage'].map((kind) => ({ id: kind, kind })) }];
  let beat;
  return {
    start(onState) {
      emit = onState;
      emit({ status: 'Demo data, no laptop connected', config: { pages, ...(location.protocol === 'file:' ? {} : { look: { lang: 'en' } }) }, kept: kept(), ...media() });
      emit(data());
      clearInterval(beat); beat = setInterval(() => { if (playing && where() >= songs[i].length) { go(1); emit(media()); } emit(data()); }, 1000);
    },
    async send({ type, value, tile }) {
      if (type === 'keep') localStorage.setItem('lap-kept', JSON.stringify({ ...kept(), [tile]: value }));
      else if (type === 'page') emit(data(lapPanel.pages.findIndex((p) => p.page.index === value)));
      if (type === 'fetch') throw {};
      if (type === 'picture') return lap.cover(songs[[...value].reduce((a, c) => a + c.charCodeAt(0), 0) % songs.length].colors);
      if (tile || type === 'page') return;
      if (type === 'next') go(1);
      else if (type === 'previous') where() > 4 ? mark(0) : go(-1);
      else if (type === 'play' || type === 'pause') { mark(where()); playing = type === 'play'; }
      else if (type === 'seek') mark(value);
      else if (type === 'volume') volume = value;
      else throw new Error(`unknown action ${type}`);
      emit(media());
    },
  };
})();
