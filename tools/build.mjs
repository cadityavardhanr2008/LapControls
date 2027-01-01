// Builds the website into dist/site.   node tools/build.mjs [--serve [port]]
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url)), done = process.env.LAPCONTROLS_OUT ?? join(root, 'dist/site'), out = mkdtempSync(join(tmpdir(), 'lap-site-')), apk = join(root, 'dist/LapControls.apk');
const { version, homepage } = JSON.parse(readFileSync(join(root, 'package.json')));
const address = (process.env.LAPCONTROLS_SITE ?? homepage ?? '').replace(/\/$/, ''); // where the site will be, like https://example.com: search engines and shared links need it in full
if (!address) console.warn('No address yet: put “homepage” into package.json. Until then the sitemap, the main addresses and the picture for shared links are left out');
const escape = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const has = existsSync(apk);
if (!has) console.warn('dist/LapControls.apk is missing: run tools/build-apk.sh first, or the download will not work');
const links = '<a href="./#demo">Demo</a><a href="./#tiles">Tiles</a><a href="connect.html">Guides</a><a href="./#progress">Progress</a><a href="./#download">Download</a>';
const GUIDES = { 'connect.html': 'Connect a device', 'pages.html': 'Your pages', 'films.html': 'Films', 'services.html': 'Services', 'permissions.html': 'Permissions' };
const guides = (page) => `<nav class="guides" aria-label="Guides">${Object.entries(GUIDES).map(([to, name]) => `<a href="${to}"${to === page ? ' aria-current="page"' : ''}>${name}</a>`).join('')}</nav>
<p class="tip">The computer apps aren’t ready to download yet. This is how they work.</p>`;
const bare = (page) => page.replace(/(^|\/)index\.html$/, '$1').replace(/\.html$/, ''); // Cloudflare Pages shows /connect.html as /connect, and sends the long one there
const at = (page) => `${address}/${bare(page)}`;
const GUARD = "frame-ancestors 'self'"; // no other website may show this one inside itself; a page can't say that about itself, only its host can
const head = (title, about, page) => `<!doctype html>
<html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; frame-src 'self'; connect-src 'self'; form-action 'none'; base-uri 'self'">
${page === '404.html' ? '<base href="/"><meta name="robots" content="noindex">' : ''}
<title>${title}</title><meta name="description" content="${about}">
<meta property="og:title" content="${title}"><meta property="og:description" content="${about}"><meta property="og:type" content="website"><meta property="og:site_name" content="LapControls">
${address && page !== '404.html' ? `<link rel="canonical" href="${at(page)}"><meta property="og:url" content="${at(page)}"><meta property="og:image" content="${address}/share.png"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="A tablet showing a LapControls page with music, a clock and keys"><meta name="twitter:card" content="summary_large_image">` : ''}
<meta name="theme-color" content="#141619"><link rel="icon" href="favicon.svg" type="image/svg+xml">
<link rel="preload" href="panel/archivo.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="site.css"></head>
<body><a class="skip" href="${page === 'index.html' ? '' : page}#main">Skip to content</a>
<header class="top in"><a class="logo" href="./"><img src="favicon.svg" alt="" width="34" height="34">LapControls</a>
<nav class="links" aria-label="Main">${links}</nav>
<details class="menu"><summary>Menu</summary><nav aria-label="Main">${links}</nav></details></header>`;
const foot = `<footer><div class="in"><span>© ${new Date().getFullYear()} C Aditya Vardhan Reddy</span><nav aria-label="Footer"><a href="./#download">Download</a><a href="connect.html">Guides</a><a href="privacy.html">Privacy</a><a href="licences.html">Licences</a></nav></div></footer><script src="menu.js"></script>`;
const app = `<script type="application/ld+json">${JSON.stringify({
  '@context': 'https://schema.org', '@type': 'SoftwareApplication', name: 'LapControls', softwareVersion: version, applicationCategory: 'UtilitiesApplication', operatingSystem: 'macOS 12 or newer, Android 10 or newer',
  description: 'A touch dashboard for your laptop on a phone or tablet: music, lyrics, keys, trackpad and readings.', offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, author: { '@type': 'Person', name: 'C Aditya Vardhan Reddy' },
  ...(address && { url: at('index.html'), image: `${address}/share.png` }),
})}</script>`;
const values = {
  app,
  foot, version, year: String(new Date().getFullYear()),
  size: has ? `${(statSync(apk).size / 1e6).toFixed(1)} MB` : 'not built',
  sha: has ? createHash('sha256').update(readFileSync(apk)).digest('hex') : 'not built',
  'font-licence': escape(readFileSync(join(root, 'panel/archivo-LICENSE.txt'), 'utf8')), 'font-owners': escape(readFileSync(join(root, 'panel/fonts/LICENSE.txt'), 'utf8').split('\n\n')[0]),
};

mkdirSync(join(out, 'downloads'), { recursive: true });
cpSync(join(root, 'panel'), join(out, 'panel'), { recursive: true });
if (has) cpSync(apk, join(out, 'downloads/LapControls.apk'));
for (const name of readdirSync(join(root, 'site'))) {
  if (!name.endsWith('.html')) { cpSync(join(root, 'site', name), join(out, name), { recursive: true }); continue; }
  const html = readFileSync(join(root, 'site', name), 'utf8')
    .replace(/{{head\|(.+?)\|(.+?)}}/, (_, title, about) => head(title, about, name))
    .replace('{{guides}}', guides(name))
    .replace(/{{([\w-]+)}}/g, (_, key) => { if (!(key in values)) throw new Error(`${name}: unknown {{${key}}}`); return values[key]; })
    .replace(/(href|src)="((?:[\w-]+\/)*[\w-]+\.html)/g, (_, what, to) => `${what}="${bare(to) || './'}`);
  writeFileSync(join(out, name), html);
}
writeFileSync(join(out, '_headers'), `/*\n  Content-Security-Policy: ${GUARD}\n`);
writeFileSync(join(out, 'robots.txt'), `User-agent: *\nAllow: /\n${address && `\nSitemap: ${address}/sitemap.xml\n`}`);
if (address) writeFileSync(join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${readdirSync(out).filter((f) => f.endsWith('.html') && f !== '404.html').map((f) => `<url><loc>${at(f)}</loc></url>`).join('\n')}\n</urlset>\n`);
// written over the old one, not deleted first: a synced Desktop would keep every deleted file as “name 2”
cpSync(out, done, { recursive: true }); for (const name of readdirSync(done, { recursive: true })) if (!existsSync(join(out, name))) rmSync(join(done, name), { recursive: true, force: true });
rmSync(out, { recursive: true });
console.log(`website built: ${done}`);

if (process.argv.includes('--serve')) {
  const port = Number(process.argv[process.argv.indexOf('--serve') + 1]) || 8790;
  const types = { '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.svg': 'image/svg+xml', '.png': 'image/png', '.xml': 'application/xml', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.apk': 'application/vnd.android.package-archive' };
  createServer((req, res) => { // answers like Cloudflare Pages
    let path; try { path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)); } catch { path = '/missing'; }
    if (path.endsWith('/')) path += 'index.html';
    const is = (f) => f.startsWith(done) && existsSync(f) && statSync(f).isFile(), asked = new URL(req.url, 'http://x');
    if (asked.pathname.endsWith('.html') && is(join(done, path))) { res.writeHead(308, { location: bare(path) + asked.search }); res.end(); return; }
    const file = is(join(done, path)) ? join(done, path) : join(done, `${path}.html`), found = is(file) && !path.startsWith('/_headers');
    res.writeHead(found ? 200 : 404, { 'content-security-policy': GUARD, 'content-type': found ? types[extname(file)] ?? 'application/octet-stream' : types['.html'] });
    res.end(req.method === 'HEAD' ? undefined : readFileSync(found ? file : join(done, '404.html')));
  }).listen(port, '127.0.0.1', () => console.log(`http://127.0.0.1:${port}/`));
}
