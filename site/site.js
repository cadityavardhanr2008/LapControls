'use strict';
const $ = (id) => document.getElementById(id);
const frame = $('panel'), cable = $('cable');

function pulse(way) { cable.className = 'cable'; void cable.offsetWidth; cable.classList.add(way); }

function shape(button) {
  for (const b of $('shapes').children) b.setAttribute('aria-pressed', b === button);
  $('tablet').style.setProperty('--w', button.dataset.w); $('tablet').style.setProperty('--h', button.dataset.h);
}
$('shapes').onclick = (e) => { if (e.target.dataset.w) { shape(e.target); pulse('out'); } };
if (matchMedia('(max-width: 640px)').matches) shape($('shapes').lastElementChild); // a tablet this small could not be tapped

function ready() {
  const panel = frame.contentWindow.lapPanel;
  if (!panel) return;
  const show = () => {
    const m = panel.media; if (!m) return;
    $('m-title').textContent = m.title; $('m-artist').textContent = m.artist;
    $('m-play').setAttribute('aria-label', m.playing ? 'Pause' : 'Play');
    $('m-play').querySelector('path').setAttribute('d', m.playing ? 'M7 4.5h3.4v15H7zM13.6 4.5H17v15h-3.4z' : 'M7 4.9v14.2a.9.9 0 0 0 1.38.76l11.2-7.1a.9.9 0 0 0 0-1.52L8.38 4.14A.9.9 0 0 0 7 4.9z');
  };
  let fromMac = false;
  const mac = (action, change) => { fromMac = true; panel.act(action, change); fromMac = false; };
  frame.contentWindow.addEventListener('lap-state', (e) => { if (e.detail.media) show(); });
  frame.contentWindow.addEventListener('lap-action', () => { pulse(fromMac ? 'out' : 'back'); show(); });
  $('m-play').onclick = () => { const on = panel.media.playing; mac({ type: on ? 'pause' : 'play' }, { playing: !on }); };
  $('m-next').onclick = () => mac({ type: 'next' });
  const configure = () => { panel.configure({ tiles: [...$('switches').querySelectorAll(':checked')].map((c) => c.value), glass: $('strength').value / 100 }); pulse('out'); };
  $('switches').onchange = $('strength').onchange = configure;
  show();
}
frame.contentDocument?.readyState === 'complete' && frame.contentWindow.lapPanel ? ready() : frame.addEventListener('load', ready);

// the second tablet shows one ready-made page at a time
const shelf = $('shelf'), OURS = {
  Player: [['music', 6, { record: 'deck', vinyl: 'splash' }], ['clock', 2], ['timer', 1.6], ['slider', 1]],
  Singalong: [['lyrics', 6, { paint: 'two', move: 'fill', far: 'soft', large: 120 }], ['music', 3.4, { record: 'whole', vinyl: 'song' }]],
};
function browse(name) {
  const { lap, lapPanel } = shelf.contentWindow; if (!lapPanel) return;
  const tiles = OURS[name]?.map(([kind, size, options]) => ({ kind, size, options })) ?? lap.PAGES.find((p) => p.name === name).tiles;
  lapPanel.configure({ pages: [{ name, tiles: tiles.map((tile, n) => ({ options: {}, ...tile, id: `${name}${n}` })) }] });
}
const chosen = () => $('choices').querySelector('[aria-pressed=true]').dataset.page;
$('choices').onclick = (e) => { const b = e.target.closest('button'); if (!b) return; for (const x of $('choices').children) x.setAttribute('aria-pressed', x === b); browse(b.dataset.page); };
shelf.addEventListener('load', () => browse(chosen())); if (shelf.contentDocument?.readyState === 'complete') browse(chosen());

$('apk').onclick = async (e) => {
  e.preventDefault();
  const link = e.currentTarget, say = (words, bad) => { $('msg').textContent = words; $('msg').classList.toggle('bad', !!bad); };
  say('Checking the download…');
  const ok = await fetch(link.href, { method: 'HEAD' }).then((r) => r.ok, () => false);
  if (!ok) return say('The download isn’t available right now. Check your connection and try again.', true);
  const a = Object.assign(document.createElement('a'), { href: link.href, download: 'LapControls.apk' });
  document.body.append(a); a.click(); a.remove(); // not link.click(): that would run this again
  say('Download started. Open LapControls.apk on your Android device to install it.');
};
