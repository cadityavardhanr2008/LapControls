'use strict';
/** A text as a QR code (ISO 18004): bytes, correction level M, up to 213 of them. Gives rows of dark (true) and light squares. */
function qr(text) {
  const data = [...new TextEncoder().encode(text)], ALL = [26, 44, 70, 100, 134, 172, 196, 242, 292, 346], EACH = [10, 16, 26, 18, 24, 16, 18, 22, 22, 26], BLOCKS = [1, 1, 1, 2, 2, 4, 4, 4, 5, 5];
  const room = (i) => ALL[i] - EACH[i] * BLOCKS[i], i = ALL.findIndex((_, i) => room(i) >= data.length + (i < 9 ? 2 : 3)), v = i + 1, n = 17 + 4 * v; if (i < 0) throw new Error('too long for a code');
  // what it says: kind, length, the bytes, then filling
  let bits = `0100${data.length.toString(2).padStart(v < 10 ? 8 : 16, '0')}${data.map((b) => b.toString(2).padStart(8, '0')).join('')}0000`; bits = bits.slice(0, room(i) * 8); bits += '0'.repeat(-bits.length & 7);
  const said = bits.match(/.{8}/g).map((b) => parseInt(b, 2)); for (let k = 0; said.length < room(i); k++) said.push(k % 2 ? 0x11 : 0xec);
  // Reed-Solomon: each block gets bytes that let a camera repair it
  const times = (a, b) => { let r = 0; for (; b; b >>= 1, a = a << 1 ^ (a > 127 ? 0x11d : 0)) if (b & 1) r ^= a; return r; };
  let by = [1]; for (let k = 0, root = 1; k < EACH[i]; k++, root = times(root, 2)) { const next = [...by, 0]; by.forEach((c, j) => { next[j + 1] ^= times(c, root); }); by = next; }
  const short = Math.floor(room(i) / BLOCKS[i]), long = room(i) % BLOCKS[i]; let from = 0;
  const parts = Array.from({ length: BLOCKS[i] }, (_, k) => said.slice(from, from += short + (k >= BLOCKS[i] - long)));
  const extra = parts.map((part) => { const left = [...part, ...Array(EACH[i]).fill(0)]; for (let k = 0; k < part.length; k++) { const c = left[k]; by.forEach((b, j) => { left[k + j] ^= times(b, c); }); } return left.slice(part.length); });
  const mixed = (list) => Array.from({ length: Math.max(...list.map((p) => p.length)) }, (_, k) => list.map((p) => p[k]).filter((b) => b != null)).flat();
  const stream = [...mixed(parts), ...mixed(extra)].map((b) => b.toString(2).padStart(8, '0')).join('');
  // the fixed squares: corners, rulers, small marks, and what the reader has to know
  const rows = Array.from({ length: n }, () => Array(n)), put = (x, y, dark) => { if (x >= 0 && y >= 0 && x < n && y < n) rows[y][x] = !!dark; };
  for (let k = 0; k < n; k++) { put(6, k, k % 2 === 0); put(k, 6, k % 2 === 0); }
  const marks = v < 2 ? [] : v < 7 ? [6, n - 7] : [6, (n - 1) / 2, n - 7];
  for (const x of marks) for (const y of marks) if (!((x === 6 && (y === 6 || y === n - 7)) || (x === n - 7 && y === 6))) for (let a = -2; a < 3; a++) for (let b = -2; b < 3; b++) put(x + a, y + b, Math.max(Math.abs(a), Math.abs(b)) !== 1);
  for (const [x, y] of [[3, 3], [n - 4, 3], [3, n - 4]]) for (let a = -4; a < 5; a++) for (let b = -4; b < 5; b++) put(x + a, y + b, ![2, 4].includes(Math.max(Math.abs(a), Math.abs(b))));
  const form = 0b101010000010010, f = (k) => form >> k & 1; // level M with the pattern below
  for (let k = 0; k < 6; k++) put(8, k, f(k)); put(8, 7, f(6)); put(8, 8, f(7)); put(7, 8, f(8)); for (let k = 9; k < 15; k++) put(14 - k, 8, f(k));
  for (let k = 0; k < 8; k++) put(n - 1 - k, 8, f(k)); for (let k = 8; k < 15; k++) put(8, n - 15 + k, f(k)); put(8, n - 8, 1);
  if (v > 6) { let rest = v; for (let k = 0; k < 12; k++) rest = rest << 1 ^ (rest >>> 11) * 0x1f25; const all = v << 12 | rest; for (let k = 0; k < 18; k++) { const a = n - 11 + k % 3, b = Math.floor(k / 3); put(a, b, all >> k & 1); put(b, a, all >> k & 1); } }
  // the bytes go up and down in pairs of columns, and every other square is turned over so that no large areas form
  let at = 0; for (let right = n - 1; right > 0; right -= 2) { if (right === 6) right = 5; for (let k = 0; k < n; k++) for (const x of [right, right - 1]) { const y = (right + 1) & 2 ? k : n - 1 - k; if (rows[y][x] === undefined) rows[y][x] = (stream[at++] === '1') !== ((x + y) % 2 === 0); } }
  return rows;
}
/** As a picture, with the empty edge that cameras need. */
function qrPicture(text) {
  const rows = qr(text), size = rows.length + 8, path = rows.flatMap((row, y) => row.map((dark, x) => (dark ? `M${x + 4} ${y + 4}h1v1h-1z` : ''))).join('');
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges"><path fill="#fff" d="M0 0h${size}v${size}H0z"/><path d="${path}"/></svg>`)}`;
}
