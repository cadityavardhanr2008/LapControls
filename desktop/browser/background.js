'use strict';
// LapControls in the browser, on Windows and Linux. It hears only the LapControls on this very computer, sees only the sites in manifest.json, and does only what pages.js has.
// pages.js is written by LapControls: the keys of this computer, how a film's address looks, and the scripts.
if (typeof LAP === 'undefined') importScripts('pages.js');
let line, sure = false;

function connect() {
  if (line && line.readyState < 2) return;
  sure = false; const one = line = new WebSocket(`ws://127.0.0.1:${LAP.port}/`);
  one.onopen = () => one.send(LAP.mine);
  one.onmessage = async ({ data }) => {
    if (!sure) { sure = data === LAP.theirs; if (!sure) one.close(); return; } // another program could sit on that port
    const wish = JSON.parse(data); if (!wish.n) return one.send('{}'); // stays awake
    let said; try { said = await answer(wish); } catch { said = 'none'; } if (one.readyState === 1) one.send(JSON.stringify({ n: wish.n, said }));
  };
}

const wait = (ms) => new Promise((done) => { setTimeout(done, ms); });
/** The tabs of other sites come without an address and without a title. */
async function tabs(title) {
  const all = (await chrome.tabs.query({})).filter((t) => t.url), named = LAP.named(title), first = (some) => some.find((t) => t.audible) || some[0];
  return { films: all.filter((t) => LAP.film.test(t.url)), known: all.filter((t) => named(t.title)), first };
}

async function answer({ do: what, title, url, page, with: values }) {
  const { films, known, first } = await tabs(title), mine = known.filter((t) => LAP.tube.test(t.url) || LAP.film.test(t.url));
  if (what === 'find') {
    if (mine.length) return JSON.stringify([(mine.find((t) => /[?&]list=/.test(t.url)) || first(mine)).url]);
    const loud = films.filter((t) => t.audible), one = loud.length ? loud : films; return JSON.stringify(one.length === 1 ? [one[0].url] : []);
  }
  const tab = first(mine) || first(films); if (!tab) return 'gone';
  if (url === 'front') { await chrome.tabs.update(tab.id, { active: true }); await chrome.windows.update(tab.windowId, { focused: true }); return 'done'; }
  if (url) { if (!/^https:\/\/www\.(youtube|netflix)\.com\/watch/.test(url)) return 'none'; await chrome.tabs.update(tab.id, { url }); return 'done'; }
  if (!Object.hasOwn(LAP.pages, page)) return 'none';
  // Netflix's own player is only there for scripts of the page itself
  const ask = async () => (await chrome.scripting.executeScript({ target: { tabId: tab.id }, world: 'MAIN', func: LAP.pages[page], args: values }))[0]?.result;
  if (page !== 'pick') return (await ask()) || 'none';
  for (let n = 0; n < 70; n++) { // between two pages there is nobody to ask
    let said; try { said = await ask(); } catch (e) { if (!n) throw e; } if (said && said !== 'wait') return said; await wait(300);
  }
  return 'missing';
}

chrome.alarms.create('connect', { periodInMinutes: .5 }); chrome.alarms.onAlarm.addListener(connect);
chrome.runtime.onStartup.addListener(connect); chrome.runtime.onInstalled.addListener(connect); chrome.tabs.onUpdated.addListener((id, change) => { if (change.audible) connect(); });
connect();
