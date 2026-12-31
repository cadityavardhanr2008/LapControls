// Prints the licences of everything inside the computer's app: every Rust library, and on a Mac the now-playing helper. Takes the kind of computer, such as x86_64-unknown-linux-gnu.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const target = process.argv[2] ?? 'aarch64-apple-darwin';
const desktop = fileURLToPath(new URL('../desktop', import.meta.url));
const run = (...args) => execFileSync('cargo', [...args, '--manifest-path', join(desktop, 'Cargo.toml'), '--locked'], { encoding: 'utf8', maxBuffer: 1e9 });
const used = new Set(run('tree', '--target', target, '-e', 'normal', '--prefix', 'none', '-f', '{p}').split('\n').map((l) => l.split(' ').slice(0, 2).join(' ')));
if (target.endsWith('darwin')) console.log(`mediaremote-adapter\n\n${readFileSync(join(desktop, 'vendor/mediaremote-adapter/LICENSE'), 'utf8')}`);
for (const p of JSON.parse(run('metadata', '--format-version', '1', '--filter-platform', target)).packages) {
  if (p.name === 'lapcontrols' || !used.has(`${p.name} v${p.version}`)) continue;
  const dir = dirname(p.manifest_path), files = readdirSync(dir, { withFileTypes: true }).filter((f) => f.isFile() && /^(licen[sc]e|copying|notice|unlicense)/i.test(f.name));
  const mit = readFileSync(join(desktop, 'vendor/mit.txt'), 'utf8').replace('{who}', p.authors.join(', ') || `the ${p.name} contributors`);
  if (!files.length && !/\bMIT\b/.test(p.license)) throw new Error(`${p.name} (${p.license}) has no licence file: add its text by hand`);
  console.log(`\n${'='.repeat(72)}\n${p.name} ${p.version} (${p.license})\n${p.repository ?? ''}\n\n${files.length ? files.map((f) => readFileSync(join(dir, f.name), 'utf8')).join('\n\n') : mit}`);
}
