'use strict';
// For a device that comes without a cable: its browser got this page from the computer over Wi-Fi (web.rs). On Android the page
// hands over to the app, or gets it first. Everywhere else, such as on an iPhone or an iPad, the page is the dashboard itself.
// The key is behind the # of the address, which a browser never sends. Safari has no cipher for pages that come without
// a certificate, so here is one: ChaCha20-Poly1305, as RFC 8439 describes it.
{
  const words = (bytes) => new Uint32Array(bytes.slice().buffer);
  function stream(key, nonce, count, data) {
    const start = new Uint32Array(16), x = new Uint32Array(16), pad = new Uint8Array(x.buffer), out = new Uint8Array(data.length);
    start.set([0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]); start.set(words(key), 4); start[12] = count; start.set(words(nonce), 13);
    const mix = (a, b, c, d) => {
      let v;
      x[a] += x[b]; v = x[d] ^ x[a]; x[d] = v << 16 | v >>> 16; x[c] += x[d]; v = x[b] ^ x[c]; x[b] = v << 12 | v >>> 20;
      x[a] += x[b]; v = x[d] ^ x[a]; x[d] = v << 8 | v >>> 24; x[c] += x[d]; v = x[b] ^ x[c]; x[b] = v << 7 | v >>> 25;
    };
    for (let at = 0; at < data.length; at += 64, start[12]++) {
      x.set(start);
      for (let n = 0; n < 10; n++) { mix(0, 4, 8, 12); mix(1, 5, 9, 13); mix(2, 6, 10, 14); mix(3, 7, 11, 15); mix(0, 5, 10, 15); mix(1, 6, 11, 12); mix(2, 7, 8, 13); mix(3, 4, 9, 14); }
      for (let n = 0; n < 16; n++) x[n] += start[n];
      for (let n = Math.min(64, data.length - at); n--;) out[at + n] = data[at + n] ^ pad[n];
    }
    return out;
  }
  /** Poly1305 of whole blocks of 16 bytes. Six parts of 22 bits: their products still fit into a number. */
  function sum(key, data) {
    const big = (bytes) => bytes.reduceRight((all, b) => all << 8n | BigInt(b), 0n), r = big(key.subarray(0, 16)) & 0x0ffffffc0ffffffc0ffffffc0fffffffn;
    const [r0, r1, r2, r3, r4, r5] = [0n, 22n, 44n, 66n, 88n, 110n].map((n) => Number(r >> n & 0x3fffffn)), t = words(data), M = 0x3fffff, W = 0x400000;
    let a = 0, b = 0, c = 0, d = 0, e = 0, f = 0;
    for (let n = 0; n < t.length; n += 4) {
      const p = t[n], q = t[n + 1], u = t[n + 2], v = t[n + 3];
      a += p & M; b += (p >>> 22 | q << 10) & M; c += (q >>> 12 | u << 20) & M; d += u >>> 2 & M; e += (u >>> 24 | v << 8) & M; f += v >>> 14 | 1 << 18;
      // what goes past 132 bits comes back 20 times, because 2¹³⁰ counts as 5 here
      let A = a * r0 + 20 * (b * r5 + c * r4 + d * r3 + e * r2 + f * r1), B = a * r1 + b * r0 + 20 * (c * r5 + d * r4 + e * r3 + f * r2), C = a * r2 + b * r1 + c * r0 + 20 * (d * r5 + e * r4 + f * r3);
      let D = a * r3 + b * r2 + c * r1 + d * r0 + 20 * (e * r5 + f * r4), E = a * r4 + b * r3 + c * r2 + d * r1 + e * r0 + 20 * f * r5, F = a * r5 + b * r4 + c * r3 + d * r2 + e * r1 + f * r0, o;
      o = Math.floor(A / W); a = A - o * W; B += o; o = Math.floor(B / W); b = B - o * W; C += o; o = Math.floor(C / W); c = C - o * W; D += o;
      o = Math.floor(D / W); d = D - o * W; E += o; o = Math.floor(E / W); e = E - o * W; F += o; o = Math.floor(F / W); f = F - o * W; a += o * 20;
      o = Math.floor(a / W); a -= o * W; b += o;
    }
    const all = [a, b, c, d, e, f].reduceRight((h, n) => (h << 22n) + BigInt(n), 0n) % ((1n << 130n) - 5n) + big(key.subarray(16, 32));
    return Uint8Array.from({ length: 16 }, (_, n) => Number(all >> BigInt(8 * n) & 255n));
  }
  function tag(key, nonce, sealed, more) {
    const up = (n) => Math.ceil(n / 16) * 16, all = new Uint8Array(up(more.length) + up(sealed.length) + 16), sizes = new DataView(all.buffer, all.length - 16);
    all.set(more); all.set(sealed, up(more.length)); sizes.setUint32(0, more.length, true); sizes.setUint32(8, sealed.length, true);
    return sum(stream(key, nonce, 0, new Uint8Array(32)), all);
  }
  const none = new Uint8Array(0), join = (a, b) => { const all = new Uint8Array(a.length + b.length); all.set(a); all.set(b, a.length); return all; };
  const seal = (key, nonce, data, more = none) => { const sealed = stream(key, nonce, 1, data); return join(sealed, tag(key, nonce, sealed, more)); };
  function open(key, nonce, data, more = none) {
    if (data.length < 16) return null;
    const sealed = data.subarray(0, -16), right = tag(key, nonce, sealed, more);
    return data.subarray(-16).reduce((all, b, n) => all | b ^ right[n], 0) ? null : stream(key, nonce, 1, sealed);
  }
  const turn = (key, salt) => seal(key, salt, new Uint8Array(32)).subarray(0, 32); // a fresh key out of a key and a salt
  const count = (who) => { let n = 0; return () => { const nonce = new Uint8Array(12), at = new DataView(nonce.buffer); nonce[0] = who; at.setUint32(4, n, true); at.setUint32(8, n / 2 ** 32, true); n++; return nonce; }; };
  window.lapSeal = { seal, open };

  const mac = document.documentElement.dataset.mac, KEY = 'lap-code', CODE = /^#?([0-9a-f]{8})\.([0-9a-f]{64})$/;
  if (mac) {
    let code = location.hash.match(CODE);
    try { code ? localStorage.setItem(KEY, code[0]) : code = localStorage.getItem(KEY)?.match(CODE); } catch { /* then the address alone has it */ }
    if (code) history.replaceState(null, '', `#${code[1]}.${code[2]}`); // it stays there: “Add to Home Screen” takes the address as it is
    addEventListener('hashchange', () => location.reload()); // another code was scanned
    const { userAgent: is, maxTouchPoints: fingers } = navigator, name = /iPhone/.test(is) ? 'iPhone' : /iPad/.test(is) || (/Macintosh/.test(is) && fingers > 1) ? 'iPad' : 'Browser';
    document.querySelector('meta[name=viewport]').content += ', maximum-scale=1'; for (const e of ['gesturestart', 'dblclick']) addEventListener(e, (e) => e.preventDefault(), { passive: false }); // Safari would zoom in
    /** What opens the app on Android and tells it about this computer. A browser that finds no app comes back here with “?get”. */
    const [address, called, port, cert] = document.documentElement.dataset.app?.split('/') ?? [], APP = 'lap-app';
    const intent = () => `intent://connect#Intent;scheme=lapcontrols;package=app.lapcontrols;S.key=${code[2]};S.cert=${cert};S.name=${called};S.address=${address};i.port=${port};S.browser_fallback_url=${encodeURIComponent(`${location.origin}/?get#${code[1]}.${code[2]}`)};end`;
    const here = () => { try { return localStorage.getItem(APP) === 'no'; } catch { return false; } }; // the person chose the browser before
    if (code && cert && /Android/.test(is) && !(here() && !location.search)) {
      const get = location.search === '?get', wait = document.getElementById('wait'), make = (kind, more) => Object.assign(document.createElement(kind), more);
      const open = make('a', { href: intent(), textContent: 'Open LapControls' }), load = make('a', { href: 'LapControls.apk', download: 'LapControls.apk', textContent: get ? 'Get the app' : 'I don’t have the app yet' });
      const stay = make('button', { className: 'plain', textContent: 'Use this browser instead', onclick() { try { localStorage.setItem(APP, 'no'); } catch { /* then it asks again */ } location.href = `/#${code[1]}.${code[2]}`; if (!location.search) location.reload(); } });
      const steps = make('ol', { hidden: !get }); for (const words of ['Tap “Get the app”. The file comes from your own computer, not from the internet. If the browser says that it can’t be downloaded securely, tap Keep.', 'Open the file and tap Install. Android asks once whether this browser may install apps: allow it. Google may offer to scan the app, which sends it to Google. That is up to you.', 'Come back to this page and tap “Open LapControls”.']) steps.append(make('li', { textContent: words }));
      load.onclick = () => { steps.hidden = false; load.textContent = 'Get the app'; };
      window.lapOffer = () => { wait.querySelector('h1').textContent = 'Connect this device'; wait.querySelector('p').textContent = 'LapControls shows your pages here, over your Wi-Fi.'; wait.querySelector('p').after(steps, ...(get ? [load, open] : [open, load]), stay); (get ? load : open).className = 'main'; };
    }
    /** A connection that looks like a WebSocket to link.js. Everything after the first two messages is sealed. */
    window.lapDial = code && (() => {
      const socket = new WebSocket(`ws://${location.host}/ws`), salt = crypto.getRandomValues(new Uint8Array(12)), to = count(0), from = count(1), text = new TextDecoder(), bytes = new TextEncoder(); let key;
      const me = { get readyState() { return key ? socket.readyState : WebSocket.CONNECTING; }, send: (words) => socket.send(seal(key, to(), bytes.encode(words))), close: () => socket.close() };
      socket.binaryType = 'arraybuffer'; socket.onopen = () => socket.send(join(bytes.encode(code[1]), salt)); socket.onclose = () => me.onclose?.();
      socket.onmessage = ({ data }) => {
        data = new Uint8Array(data);
        if (key) { const plain = open(key, from(), data); return plain ? me.onmessage?.({ data: text.decode(plain) }) : socket.close(); }
        if (text.decode(data.subarray(12)) !== mac) return location.reload(); // LapControls on the Mac was updated, and with it this page
        key = turn(turn(Uint8Array.from(code[2].match(/../g), (two) => parseInt(two, 16)), salt), data.subarray(0, 12));
        me.send(JSON.stringify({ name })); me.onopen?.();
      };
      return me;
    });
  }
}
