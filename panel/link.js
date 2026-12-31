'use strict';
// In the app: it knows the way to the computer, by cable or Wi-Fi (Route.kt), and hands over a port and a key. In a browser that got
// this page from the computer, web.js dials instead of a port. Everything else comes from the computer.
{
  const wait = document.getElementById('wait'), tiles = document.getElementById('tiles');
  const waiting = (on) => { wait.hidden = !on; tiles.style.visibility = on ? 'hidden' : ''; };
  const say = (title, words) => { wait.querySelector('h1').textContent = lapWords.t(title); wait.querySelector('p').textContent = lapWords.t(words); };
  const web = 'mac' in document.documentElement.dataset;
  const looking = () => say('Looking for your computer', web ? 'Open LapControls on your computer, with “Connect over Wi-Fi” switched on. This device has to be in the same Wi-Fi.' : 'Open LapControls on your computer. Plug in the cable, or use the same Wi-Fi with “Connect over Wi-Fi” switched on.');
  let leave, retry, live, fading, asked = 0, answers = new Map();

  window.lapLink = (port, key, gap = 1000) => {
    clearTimeout(retry); leave ? leave() : looking();
    const socket = typeof port === 'number' ? new WebSocket(`ws://127.0.0.1:${port}/`) : port();
    let emit, reached, quiet;
    leave = () => { clearTimeout(quiet); socket.onclose = null; socket.close(); };
    const lost = () => {
      leave();
      // from cable to Wi-Fi takes a moment, and nobody needs to see that
      // while the computer sleeps the panel stays: a clock, the weather and the night screen need no Mac
      // but no song goes on without it
      if (live) fading ??= setTimeout(() => { if (lap.state.away) return emit?.({ media: { ...lap.state.media, title: '', artist: '', playing: false, position: 0, length: 0, lyrics: [], searching: false }, art: null }); live = false; waiting(true); }, 1500);
      if (reached && !emit) say('Connect to your computer', web ? 'Your computer no longer knows this device. Add it again there: in LapControls under Devices, then scan the new code.' : 'Your computer no longer knows this device. Scan the code under Devices there, or plug in the USB cable once.');
      // longer and longer gaps: after many failures the browser holds back even a good connection for seconds
      retry = setTimeout(lapLink, emit ? 300 : gap, port, key, emit ? 1000 : Math.min(gap * 2, 16000));
    };
    const hear = () => { clearTimeout(quiet); quiet = setTimeout(lost, 10000); }; // the computer sends something every second
    socket.onopen = () => { reached = true; if (key) socket.send(JSON.stringify({ key, ...window.lapMe })); };
    socket.onmessage = ({ data }) => {
      hear();
      const m = JSON.parse(data);
      if ('answer' in m) { answers.get(m.answer)?.(m); return; }
      if (!emit) {
        lapPanel.connect({
          start(onState) { emit = onState; },
          send: (action) => new Promise((yes, no) => {
            const id = ++asked, end = (m) => { clearTimeout(late); answers.delete(id); m.done ? yes(m.value) : no({ why: m.why }); };
            const late = setTimeout(end, ['fetch', 'call', 'go'].includes(action.type) ? 25000 : 4000, {});
            answers.set(id, end);
            socket.readyState === WebSocket.OPEN ? socket.send(JSON.stringify({ id, ...action })) : end({});
          }),
        });
        waiting(false); looking(); live = true; clearTimeout(fading); fading = null;
      }
      emit(m);
    };
    socket.onclose = lost;
  };

  if (web) {
    waiting(true); document.getElementById('demo').hidden = true;
    if (window.lapOffer) lapOffer(); else if (window.lapDial) lapLink(lapDial); else say('Connect to your computer', 'Open LapControls on your computer, go to Devices and scan the code there with the camera of this device.');
  }
  if (location.protocol === 'file:') {
    waiting(true); say('Connect to your computer', 'Open LapControls on your computer. Under Devices there, scan the code with this device’s camera, or plug in the USB cable. If you just got this app from your browser, go back there and tap “Open LapControls”.');
    document.getElementById('demo').onclick = () => { lapPanel.connect(window.demoSource); waiting(false); };
  }
}
