'use strict';
// A remote for films and series: what is on, its keys, and the episodes with what happens in them.
{
  const { kind, h, t, text, icon, slide, clock, position, act, state } = lap;
  const MAZE = 'https://api.tvmaze.com/', WIKI = 'https://en.wikipedia.org/w/api.php?', FLIX = 'https://www.netflix.com/title/', quietly = (promise) => promise.catch(() => null);
  const NAMES = String.raw`(?:netflix|prime video|amazon prime video|amazon prime|jiohotstar|hotstar|disney\+?(?: hotstar)?|jiocinema|sonyliv|zee5|aha|hulu|max|hbo max|apple tv\+?|youtube|mx player|crunchyroll|peacock|paramount\+?|vlc|iina|quicktime player|sun nxt|discovery\+?|mubi|twitch|vimeo|eros now|hoichoi|lionsgate play|altt|dailymotion|plex|jellyfin|tubi(?: tv)?|pluto tv|the roku channel|fandango at home|rakuten viki|viki|viu|iqiyi|iq\.com|wetv|bilibili|youku|hidive|curiositystream|nebula|bbc iplayer|iplayer|itvx|channel 4|10 play|9now|7plus|sbs on demand|abc iview|cbc gem|sky go|canal\+|arte(?:\.tv)?|ard mediathek|zdf(?:mediathek)?|joyn|rtl\+|france\.tv|raiplay|rtve play|svt play|shahid|starzplay|starz|amc\+|britbox|acorn tv|shudder|dazn|fancode|espn\+?|ted|internet archive|kick)`, SITES = new RegExp(`^${NAMES}$`, 'i'), FIRST = new RegExp(`^${NAMES}\\s*:\\s*`, 'i'), LAST = new RegExp(`^(watch .+?)(?: online)? on ${NAMES}$`, 'i'), DOOR = new RegExp(`^${NAMES}\\s*[-–—|:]\\s*watch\\b`, 'i');
  const plain = (words = '') => words.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/&/g, 'and').replace(/[^\p{L}\p{N}]+/gu, ' ').trim(), bare = (html) => new DOMParser().parseFromString(html ?? '', 'text/html').body.textContent.trim();
  const site = (words = '') => words.split(/\s+[|•·–—-]\s+/).map((p) => p.trim()).find((p) => SITES.test(p)), tidy = (words) => words.replace(/^\(\d+\+?\)\s+(?=.* - YouTube$)/, '').replace(FIRST, '').replace(LAST, '$1').split(/\s+[|•·–—-]\s+/).filter((p) => !SITES.test(p.trim())).join(' - ').replace(/^watch\s+/i, '').replace(/\.(mkv|mp4|avi|mov|webm)$/i, '').replace(/[\s:,.|(\[–—-]+$/, '').trim();

  /** The pages of a site where one chooses. The trailers that play there by themselves are called like the page, as in “Home - Netflix”, and the page is no series. */
  const PAGE = String.raw`(?:home ?page|home|start|browse|discover|explore|search|categories|genres?|languages|browse by languages?|tv|live(?: tv)?|(?:tv |web )?(?:shows|series)|movies|films|specials|originals|sports?|cricket|football|news|kids|anime|new|popular|latest|trending|new & hot|top 10|free|for you|games|my (?:list|stuff|space|netflix|shows)|watch ?list|history|library|subscriptions|downloads|profiles|who['’]s watching\??|account|settings|coming soon)`, PAGES = new RegExp(`^${PAGE}(?:(?:\\s*[,&/|+]\\s*|\\s+(?:and|-)\\s+|\\s+)+${PAGE})*$`, 'i');
  const choosing = (words = '') => (!!site(words) || FIRST.test(words)) && PAGES.test(tidy(words));

  const TUBE = 'https://www.youtube.com/watch?v=', FEED = 'https://www.youtube.com/feeds/videos.xml?playlist_id=', listOf = (url) => /(?:[?&]list=|^)([\w-]{12,})/.exec(url.trim())?.[1];
  /** The videos of a YouTube playlist in the shape of a series, so that everything shows them the same way. The page of one of its videos knows them all, mixes too; its feed knows 15. */
  async function playlist(tile, id, video) {
    const words = video ? null : await quietly(tile.fetch(FEED + id)), doc = words && new DOMParser().parseFromString(words, 'text/xml'), of = (e, n) => e.getElementsByTagName(n)[0]?.textContent, all = [...doc?.querySelectorAll('entry') ?? []]; video ??= all[0] && of(all[0], 'yt:videoId');
    const page = video && await quietly(tile.fetch(`${TUBE}${video}&list=${id}`)); if (video && !words && !page?.videos?.length && id.length > 12) return playlist(tile, id); const videos = page?.videos?.length ? page.videos : all.map((e, i) => ({ id: of(e, 'yt:videoId'), name: of(e, 'title'), number: i + 1, summary: of(e, 'media:description') }));
    return videos.length ? series(id, page?.name || doc?.querySelector('feed > title')?.textContent, videos.map((v) => ({ ...v, summary: v.id === video && page?.about || v.summary })), page?.total) : null;
  }
  const series = (id, name, videos, total) => ({ id: `list ${id}`, name: name || 'YouTube', total, _embedded: { episodes: videos.map((v) => ({ ...v, season: 1, image: `https://i.ytimg.com/vi/${v.id}/mqdefault.jpg`, watch: `${TUBE}${v.id}&list=${id}` })) } });
  /** What is on, from the few words a player or a website says about it: { name, season, episode }. */
  function guess({ title = '', artist = '', album = '' }) {
    if (DOOR.test(title.trim()) || choosing(title)) return null; // the words of a site's front door
    const all = [title, album, artist].map((w) => w.trim());
    for (const words of all) {
      const both = /\bs(?:eason|eries)?[\s.]*(\d{1,2})[\s:,.|–—-]*(?:e|ep|episode)[\s.]*(\d{1,3})\b/i.exec(words) ?? /\b(?:staffel|temporada|saison|stagione)[\s.]*(\d{1,2})\D{1,4}(?:folge|episodio|cap[ií]tulo|[eé]pisode)[\s.]*(\d{1,3})\b/i.exec(words) ?? /\b(\d{1,2})x(\d{2})\b/.exec(words), one = both ? null : /\b(?:episode|episodio|folge|ep)[\s.]*(\d{1,3})\b/i.exec(words) ?? /[|–—-]\s*e(\d{1,3})\b/i.exec(words), found = both ?? one; if (!found) continue;
      const name = tidy(words.slice(0, found.index).replace(/[._]/g, ' ')) || all.filter((w) => w !== words).map(tidy).find(Boolean); if (!name) continue;
      return { name, season: both ? +both[1] : +(/season\s*(\d+)/i.exec(all.join(' '))?.[1] ?? 1), episode: +(both ? both[2] : one[1]) };
    }
    const name = tidy(title), part = /^(.+?)[\s:,–—-]+season\s*(\d{1,2})$/i.exec(name); return part ? { name: part[1], season: +part[2] } : name ? { name } : null;
  }
  lap.guess = guess;
  const BLANK = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180"><path fill="#39424c" d="M0 0h320v180H0z"/><g fill="none" stroke="#d8dde3" stroke-width="5" stroke-linejoin="round" opacity=".7"><rect x="122" y="62" width="76" height="56" rx="9"/><path d="M151 78v24l20-12z"/></g></svg>')}`;
  const WAIT = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180"/>')}`; // see-through, so that the light behind it is seen
  /** What the address of a site says, filled up with what the player says. */
  function fromSite(seen, words, big) {
    const name = seen && big((seen.film || seen.name) && seen.name) || words?.name; if (!seen || !name || seen.video != null) return words;
    return { name, part: seen.part, film: seen.film, ...(seen.film ? {} : { season: seen.season ?? words?.season ?? (seen.episode ? 1 : undefined), episode: seen.episode ?? words?.episode }) };
  }

  /** What a film has in the place of episodes and seasons. */
  const TRAILERS = 'Trailers & more', LIKE = 'More like this';

  kind('watching', {
    name: 'Watching', group: 'Sound', weight: 4, look: 'flow', about: 'A remote for films, series and YouTube on your Mac: 10 seconds back or on, play, next, and the episodes or the playlist', find: 'video movie film series ott netflix prime hotstar youtube episodes tv',
    options: {
      step: ['10', { 5: '5 seconds', 10: '10 seconds', 15: '15 seconds', 30: '30 seconds' }, 'The keys jump by', { part: 'Buttons' }], big: [100, [70, 170, 10], 'How big they are'], skip: [true, 'switch', 'Previous and next'], again: [false, 'switch', 'From the beginning'], left: [true, 'switch', 'Show how much time is left', { note: 'Off, it shows how long the whole film is.' }], volume: [true, 'switch', 'Volume'],
      press: [false, 'switch', 'Full screen and subtitles', { note: 'Brings the player to the front and presses F or C there. YouTube and most players know these keys. Netflix has no key for subtitles, so there they need “Move the video inside its page”. Needs the permission to press keys.' }],
      steer: [false, 'switch', 'Move the video inside its page', { note: 'For Netflix, and for sites where the jumps do nothing. Your Mac then moves the video inside the page itself, so nothing appears on its screen. It can then also press the page’s own keys for the next and the previous episode, turn subtitles on and off, open the episode you tap on JioHotstar, by way of the page of its series, and read there which episode is on and, on YouTube, the playlist, for sites whose address doesn’t say it. Without it, Netflix can’t be moved from here. ' + lapWords.on('Your browser has to allow it once: LapControls shows how, under Permissions.', 'It needs LapControls’ own add-on in your browser: see Permissions. It only ever does these things.') }],
      look: ['side', { side: 'At the side', none: 'No picture' }, 'Its picture', { part: 'What it shows' }], story: [true, 'switch', 'What it is about'], out: [true, 'switch', 'Where it plays'], list: ['cards', { cards: 'As cards with pictures', list: 'As a list', next: 'Only the next one', none: 'Not at all' }, 'Episodes and playlist'],
      online: [false, 'switch', 'Find episodes and details online', { part: 'Episodes and details', note: 'Sends only the title of what is playing, or what you search for, to tvmaze.com, and for films to wikipedia.org. Pictures come from there, from YouTube and from Netflix. Nothing about you.' }],
      spoil: [true, 'switch', 'Show what happens in an episode', { note: 'Off, the stories of episodes you haven’t reached stay hidden.', when: (o) => o.online }],
      tabs: [false, 'switch', 'Find what is on in my browser', { part: 'In the browser', note: 'Netflix never tells its titles, and YouTube not its playlist. With this, your Mac looks through the open tabs of the browser that plays, for the one tab with the video, and drops every other address at once. It only looks at sites for films, series and videos: YouTube, Netflix, JioHotstar, Prime Video, Disney+, ZEE5, SonyLIV, Crunchyroll and some 80 more. Of the address it uses only the names and numbers of the film, the episode or the video. For Netflix and YouTube, the public page of that video is then asked, without your account. Nothing is saved. Next, previous and a tap on an episode then stay in the same tab. ' + lapWords.on('Works with Safari, Chrome, Edge, Brave, Arc and Vivaldi. macOS asks you once for each browser: see Permissions.', 'It needs LapControls’ own add-on in your browser: see Permissions. The add-on can’t even see your other tabs.'), when: (o) => o.online }],
      lists: ['', 'lines', 'Your YouTube playlists', { hint: 'https://www.youtube.com/playlist?list=…', part: 'YouTube', note: 'One in a line. While a video from one of them plays, the tile shows that playlist instead of episodes. Only youtube.com is asked for them, and they must be public or unlisted.', when: (o) => o.online }],
    },
    more: [{ name: 'YouTube', about: 'What plays on YouTube, with your playlist as cards', options: { online: true } }, { name: 'Film remote', about: 'Only large keys, for watching from the sofa', options: { big: 150, look: 'none', story: false, list: 'none' } }],
    net: (o) => (o.online ? { get: [], allow: [{ start: MAZE }, { start: FLIX, as: 'netflix' }, { start: WIKI }, { start: TUBE, as: 'tube' }, { start: FEED, as: 'text' }, { start: 'https://static.tvmaze.com/', as: 'image' }, { start: 'https://upload.wikimedia.org/', as: 'image' }, { start: 'https://thumb.wikimedia.org/', as: 'image' }, { start: 'https://i.ytimg.com/', as: 'image' }, { start: 'https://occ.a.nflxso.net/', as: 'image' }] } : null),
    demo: () => ({ show: { id: 1, name: 'The Lighthouse Shift', rating: { average: 8.1 }, premiered: '2024-03-01', genres: ['Drama', 'Mystery'], summary: 'Two keepers, one lamp, and a ship that should not be there.', _embedded: { episodes: [['Fog', 1, 1], ['The Logbook', 1, 2], ['A Second Light', 1, 3], ['Low Tide', 2, 1], ['The Other Keeper', 2, 2]].map(([name, season, number], i) => ({ id: i, name, season, number, runtime: 44, airdate: `2024-0${3 + i}-01`, rating: { average: 7.8 + i / 10 }, summary: 'The lamp goes out for eleven minutes, and nobody agrees on what they saw.' })) } }, season: 1, episode: 2 }),
    make(el, o, tile) {
      const by = +o.step, cards = o.list === 'cards', poster = h('img.poster', { alt: '', hidden: true }), out = h('p.out', { hidden: true }), title = h('h3'), sub = h('p.soft'), story = h('p.story'), facts = h('p.soft.dated'), other = h('div.other'), chips = h('div.chips.seasons'), list = h('ol.episodes'), more = h('div.watching-more', { hidden: true }, chips, list);
      const seek = h('input', { type: 'range', min: 0, max: 1, step: 1, 'aria-label': t('Position') }), past = h('span'), all = h('span');
      /** Netflix stops with an error when it is moved the usual way, so the Mac has another one for it. */
      /** What is on. Where one still chooses, that is nothing yet, unless the address says that a series is really called so. */
      const media = () => (choosing(state.media?.title) && tube?.title !== state.media.title ? { volume: state.media.volume, can: {} } : state.media ?? {});
      const flix = () => /^netflix$/i.test(state.media?.title?.trim() ?? '') || (!!tube?.netflix && tube.title === state.media?.title);
      const move = (to, by) => act(o.steer || flix() ? { tile: tile.id, type: 'jump', value: { by, to } } : { type: 'seek', value: to }, { position: to }), jump = (s) => () => move(Math.max(0, Math.min(state.media?.length || Infinity, position() + s)), s);
      const key = (i, label, press, cls = '') => h(`button.round${cls}`, { 'aria-label': t(label), onclick: press }, i), less = key(`−${by}`, `Back ${by} seconds`, jump(-by), '.by'), on = key(`+${by}`, `Forward ${by} seconds`, jump(by), '.by');
      const previous = key(icon('previous'), 'Previous', () => step(-1, 'previous')), next = key(icon('next'), 'Next', () => step(1, 'next')), play = key(icon('play'), 'Play', () => { const is = state.media?.playing; act({ type: is ? 'pause' : 'play' }, { playing: !is }); }, '.main');
      const again = key(icon('restart'), 'From the beginning', () => move(0)), press = (value) => quietly(tile.send({ type: 'press', value }));
      const volume = h('input', { type: 'range', min: 0, max: 100, step: 1, 'aria-label': t('Volume') }), loud = (v = +volume.value) => act({ type: 'volume', value: v }, { volume: v }), quiet = key(icon('volume'), 'Mute', () => { const v = state.media?.volume; if (v) before = v; loud(v ? 0 : before); }, '.small'); let before = 50, spoke = 0;
      volume.oninput = () => { volume.style.setProperty('--at', `${volume.value}%`); if (Date.now() - spoke > 60) { spoke = Date.now(); loud(); } }; volume.onchange = () => loud();
      /** Where an episode or a video can be played, if that is known. */
      const twin = (e) => (e && !e.watch ? places.find((p) => plain(p.name) === plain(e.name)) ?? places.find((p) => p.season === e.season && p.number === e.number) : null), place = (e) => { if (typeof e?.season === 'string') return e.watch ?? null; const same = twin(e); return e?.watch ?? (same ? `https://www.netflix.com/watch/${same.id}` : e && o.steer && picks && !places.length ? `S${e.season}E${e.number} ${e.name}` : null); }, mark = (seen) => `${seen?.netflix ?? seen?.video ?? [seen?.season, seen?.episode, seen?.part]}`, go = async (e) => { going = { from: mark(tube), titles: ['', state.media?.title, e.name], any: picks }; clearTimeout(gone); gone = setTimeout(() => { going = null; if (alive) look(); }, going.any ? 30000 : 20000); try { if (!e.watch && twin(e)?.unsure && plain((await tile.fetch(FLIX + twin(e).id))?.name) !== plain(told?.name)) { places = places.filter((p) => !p.unsure); going = null; return draw(); } const to = place(e), was = at; at = { season: e.season, episode: e.number }; open = null; season = undefined; draw(); keys(); try { await tile.send({ type: 'go', value: to }); } catch { at = was; going = null; draw(); keys(); } } catch { going = null; } }; // the page needs a moment, this doesn’t
      /** The one before or after. Many sites say that they have such a key and then do nothing, so a known address comes first. YouTube’s own key works without loading its page anew, so there the address only helps out. */
      const beside = (n) => { const all = show?._embedded?.episodes ?? [], it = all[all.indexOf(now()) + n]; return now() && place(it) ? it : null; };
      const step = (n, type) => { const it = beside(n), had = state.media?.title, own = state.media?.can?.[type]; if (it && !(it.watch && own)) return go(it); clearTimeout(helping); if (it) helping = setTimeout(() => state.media?.title === had && alive && go(it), 2500); own && (it || !o.steer) ? act({ type }) : quietly(tile.send({ type: 'skip', value: n })); };
      const box = h('input', { type: 'search', 'aria-label': t('Find a series'), placeholder: t('Find a series'), enterkeyhint: 'search' }), results = h('ol.episodes'), finder = h('div.finder', { hidden: true }, h('div.asking', {}, box), results);
      const find = h('button.round.small', { 'aria-label': t('Choose the series yourself'), onclick: () => { finder.hidden = !finder.hidden; el.classList.toggle('finding', !finder.hidden); if (!finder.hidden) { results.replaceChildren(...(tile.kept?.show ? [line(t('Find it by itself again'), '', () => choose(null))] : [])); box.value = ''; box.focus(); } } }, icon('search'));
      const fold = h('button.round.small', { 'aria-label': t('Details'), onclick: () => tile.keep({ ...tile.kept, folded: !tile.kept?.folded }) }, icon('eye'));
      el.classList.add('watching'); el.append(tile.head(fold, o.online ? find : null), h('div.watching-now', {}, poster, h('div.details', {}, title, sub, h('div.tale', {}, facts, o.out ? out : null, o.story ? story : null), other)), h('div.watching-time', {}, past, seek, all), h('div.watching-keys', { style: `--big:${o.big / 100}` }, o.again ? again : null, o.skip ? previous : null, less, play, on, o.skip ? next : null), o.volume || o.press ? h('div.watching-extra', {}, o.volume ? [quiet, volume] : null, o.press ? [key(t('CC'), 'Subtitles', () => press('c'), '.small.by'), key(icon('screen'), 'Full screen', () => press('f'), '.small')] : null) : null, more, finder); el.classList.add(`list-${o.list}`);
      let extra = []; let going, gone, picks, helping, show, film, tube, told, of, sure, places = [], at = {}, asked, settled, season, open, alive = true, own = null, art = null, busy = false, shown; const known = new Map(), pages = [], lists = o.online ? [...new Set(o.lists.split('\n').map(listOf).filter(Boolean))].slice(0, 10) : [];
      /** Something new is on, and it isn't known yet what: shapes with a light passing over them stand there, never the one before. */
      let waiting = false, looking = false, hush, given, last; const GAP = '\u00a0', bars = [title, sub, facts, story];
      const wait = (yes) => {
        clearTimeout(given); if (yes) given = setTimeout(() => { looking = false; wait(false); draw(); }, 30000); if (waiting === yes) return; waiting = yes; el.classList.toggle('waiting', yes); el.setAttribute('aria-busy', yes); for (const b of bars) b.classList.toggle('loading', yes);
        filled = null; list.dataset.at = ''; open = null; if (!yes) return list.replaceChildren(); tile.none(''); other.hidden = true; delete title.dataset.stars; for (const b of bars) text(b, GAP);
        if (!chips.hidden) chips.replaceChildren(...[1, 2, 3].map(() => h('button.loading', { disabled: true, 'aria-hidden': true }, GAP.repeat(14))));
        more.hidden = o.list === 'none' || (more.hidden && !SITES.test(state.media?.title?.trim() ?? '')); const ghosts = Array.from({ length: o.list === 'next' ? 1 : 5 }, () => h('li', { 'aria-hidden': true }, h('span.row', {}, cards ? h('span.shot.loading') : null, h('span.words', {}, h('b.loading', {}, GAP)))));
        for (const li of ghosts) li.episode = {}; list.replaceChildren(...ghosts); if (cards) { const li = ghosts[ghosts.length >> 1]; focus(li); roll(li); }
      };
      /** The episodes, or what a film has instead. */
      const items = () => show?._embedded?.episodes ?? extra;
      /** Films like this one, for all sites that don't say it themselves. */
      const alikes = async (name) => {
        const found = await quietly(tile.fetch(`${WIKI}action=query&format=json&generator=search&gsrsearch=${encodeURIComponent(`morelike:${name}`)}&gsrlimit=20&prop=extracts%7Cpageimages%7Cdescription&exintro=1&explaintext=1&exchars=300&exlimit=20&piprop=thumbnail&pithumbsize=300&pilicense=any`));
        return Object.values(found?.query?.pages ?? {}).sort((a, b) => a.index - b.index).filter((p) => /^\d{4}\b.*\bfilm\b(?! (?:score|series|festival))/.test(p.description ?? '')).map((p) => ({ id: p.pageid, name: p.title.replace(/ \((?:\d{4} )?(?:[\w-]+ )?film\)$/, ''), season: LIKE, summary: p.extract, length: p.description.slice(0, 4), image: p.thumbnail?.source }));
      };
      const now = () => (waiting ? undefined : show?._embedded?.episodes?.find((e) => e.season === at.season && e.number === at.episode));
      /** What a video of Netflix is, by its number: the address says only that, and the title says nothing. */
      const onNetflix = async (id) => {
        let page = pages.find((p) => p.id === id || [...p.all, ...p.trailers].some((e) => `${e.id}` === id));
        if (!page) { const got = await quietly(tile.fetch(FLIX + id)); if (!got?.name) return null; pages.push(page = { id, name: got.name, image: got.image, all: got.episodes, trailers: got.trailers ?? [], like: got.like ?? [] }); }
        const whole = tube?.netflix === id && tube.episodes?.map((x) => { const more = page.all.find((y) => y.id === x.id); return { ...more, ...x, name: x.name || more?.name || `${x.number}` }; }); if (whole?.length > page.all.length) page.all = whole;
        const e = [...page.all, ...page.trailers].find((x) => `${x.id}` === id), of = (all, season) => all.map((x) => ({ id: x.id, name: x.name, image: x.image, season, length: x.seconds && clock(x.seconds), watch: `https://www.netflix.com/watch/${x.id}` })); return { name: page.name, image: page.image, all: page.all, film: !page.all.length, extra: page.all.length ? [] : [...of(page.trailers, TRAILERS), ...of(page.like, LIKE)], part: e?.name, season: e?.season, episode: e?.number };
      };
      /** Netflix's page names ten episodes in a season. Where their numbers simply count up, the rest goes on counting; the series they belong to is looked up before one of them is played. */
      const goOn = (all, it) => {
        const more = []; for (const [s, n] of Object.entries(sizes(it?._embedded.episodes ?? []))) {
          const ten = all.filter((e) => e.season === +s).sort((a, b) => a.number - b.number); if (ten.length !== 10 || n <= 10 || ten.some((e, i) => e.number !== i + 1 || e.id !== ten[0].id + i)) continue;
          const rest = it._embedded.episodes.filter((e) => e.season === +s && e.number > 10).map((e) => ({ id: ten[0].id + e.number - 1, season: +s, number: e.number, name: e.name, unsure: true })); if (!rest.some((r) => all.some((e) => e.id === r.id))) more.push(...rest);
        }
        return more.length ? [...all, ...more] : all;
      };
      /** The playlist as its own page shows it, for the ones YouTube keeps for you alone. */
      const listed = (id) => (tube?.videos?.length ? series(id, tube.called, tube.videos.map((v) => ({ ...v, summary: '' }))) : null);
      /** The playlist that has this video, and where in it. */
      const among = async (name) => {
        const tab = tube?.title === name && tube.video && listOf(tube.list ?? '');
        if (tab) { // asked again for each video, as a long list comes in pieces around the one that plays
          const key = `${tab} ${tube.video}`; if (known.size > 30) known.clear(); if (!known.has(key)) known.set(key, playlist(tile, tab, tube.video));
          const video = tube.video, it = await known.get(key) ?? listed(tab), on = it?._embedded.episodes.find((e) => e.id === video); if (it) return [it, on ? { season: 1, episode: on.number } : {}]; known.delete(key);
        }
        for (const fresh of [false, true]) for (const id of lists) { // once more with new answers, as a video may have been added
          let had = known.get(id); if (!had || (fresh && Date.now() - had.at > 6e5)) known.set(id, had = { at: Date.now(), list: playlist(tile, id) });
          const it = await had.list, on = it?._embedded.episodes.find((e) => plain(e.name) === plain(name)); if (on) return [it, { season: 1, episode: on.number }];
        }
        return [];
      };

      /** A series under another name, like “Money Heist” for “La Casa de Papel”: by the other names it is known by, or by the names of its episodes. */
      const alias = async (said, same) => {
        const ask = (q) => quietly(tile.fetch(`${MAZE}search/shows?q=${encodeURIComponent(q)}`)); let found = await ask(said.name); if (!found?.length && said.all && said.name.includes(':')) found = await ask(said.name.split(':')[0]);
        for (const { show: s } of (found ?? []).slice(0, 4)) {
          const is = same(s.name) || !!(await quietly(tile.fetch(`${MAZE}shows/${s.id}/akas`)))?.some((a) => same(a.name)); if (!is && !said.all) continue;
          const whole = await quietly(tile.fetch(`${MAZE}shows/${s.id}?embed=episodes`)); if (whole && (is || alike(whole, said.all))) return { ...whole, name: said.name };
        }
        return null;
      };
      /** Whether two lists tell of the same episodes, going by names that say something. */
      const alike = (it, all) => { const names = new Set(all.map((e) => plain(e.name)).filter((n) => !/^\p{L}+ \w+$/u.test(n))); return names.size > 0 && it._embedded.episodes.filter((e) => names.has(plain(e.name))).length >= Math.min(3, names.size); };
      const sizes = (all) => { const n = {}; for (const e of all) if (e.number) n[e.season] = (n[e.season] ?? 0) + 1; return n; };
      /** Where the seasons of the site are cut differently, its own episodes stay, with the picture and the stars of the series. */
      const lend = (it, said) => { const theirs = sizes(it._embedded.episodes); return !said.all?.length || alike(it, said.all) || Object.entries(sizes(said.all)).every(([s, n]) => theirs[s] >= n) ? it : { ...it, _embedded: { episodes: said.all } }; };

      const line = (name, note, press, more) => h('li', {}, h('button.row', { onclick: press }, h('span.words', {}, h('b', {}, name), note ? h('small', {}, note) : null)), more);
      const picture = async (url) => { const src = url && o.online && o.look !== 'none' ? await load(url) : null; if (alive && picture.of === url) { own = src; busy = false; face(); } };
      /** Its picture: the poster, or else what the player itself shows, or else a sign in its place, so that the tile is never half empty. While it is looked for, a light passes over its place. */
      const face = () => { const src = waiting ? WAIT : own ?? (media().title ? art : null) ?? (busy ? WAIT : show ? null : BLANK), side = o.look !== 'none' && !!src; poster.classList.toggle('loading', src === WAIT); el.classList.toggle('no-cover', src === BLANK); poster.hidden = !side; if (side && poster.src !== src) poster.src = src; };
      /** Pictures of cards, once they come into sight. */
      const seen = new Map(), load = (url) => { if (!seen.has(url)) seen.set(url, quietly(tile.fetch(url)).then((src) => src || void seen.delete(url))); return seen.get(url); };
      /** Its own picture, or else the one of the site, or else the one of the series; and all of them once more, as a server may just have been busy. */
      const shoot = async (img) => { const urls = img.urls; for (const wait of [0, 4000]) { if (wait) await new Promise((r) => setTimeout(r, wait)); for (const url of urls) { if (!alive || !img.isConnected) return; const src = await load(url); if (src) { img.src = src; img.parentNode.classList.add('has'); return img.parentNode.classList.remove('loading'); } } img.parentNode.classList.remove('loading'); } };
      const sight = cards ? new IntersectionObserver((all) => { for (const { isIntersecting, target } of all) if (isIntersecting) { sight.unobserve(target); shoot(target); } }, { root: null }) : null;
      const choose = (it) => { tile.keep({ folded: tile.kept?.folded, ...(it && { show: it.id, name: it.name, for: told?.name }) }); finder.hidden = true; el.classList.remove('finding'); };
      const reached = (e) => e.watch || !at.episode || e.season < at.season || (e.season === at.season && e.number <= at.episode);
      const stars = (it) => `★ ${+it.rating.average.toFixed(1)}`, dates = (e) => [e.length, e.airdate && new Date(`${e.airdate}T12:00`).toLocaleDateString(lapWords.locale, { day: 'numeric', month: 'short', year: 'numeric' }), e.runtime && `${e.runtime} ${t('min')}`, e.rating?.average ? stars(e) : show?.rating?.average && `${stars(show)} (${t('series')})`].filter(Boolean).join(', ');
      const start = (e) => (place(e) ? h('button', { onclick: () => go(e) }, t('Play it on the Mac')) : sure || !show ? null : h('button', { onclick: () => tile.keep({ folded: tile.kept?.folded, show: show.id, name: show.name, for: told?.name, season: e.season, episode: e.number }) }, t('I’m watching this one')));
      // The episodes as a reel: the one in the middle is sharp and has its details beside the cover, the others are turned away
      let filled, home; const focus = (li) => { for (const c of list.children) c.classList.toggle('near', c === li); };
      const off = (li) => li.offsetLeft + li.offsetWidth / 2 - list.clientWidth / 2, roll = (li, smooth) => li && list.scrollTo({ left: off(li), behavior: smooth ? 'smooth' : 'auto' });
      const named = (e) => (typeof e.season === 'string' ? e.name : `${e.number ?? '★'}. ${e.name}`);
      function reel(eps, here) {
        const key = `${show?.id} ${season} ${eps.length} ${eps[0]?.id} ${eps.at(-1)?.id}`;
        if (filled !== key) {
          filled = key; list.dataset.at = '';
          list.replaceChildren(...eps.map((e) => {
            const li = line(named(e), '', (ev) => { if ((li.classList.contains('near') || ev.target.closest?.('.go')) && e.id !== now()?.id && place(e)) go(e); else roll(li, true); }), urls = [...new Set([e.image?.medium ?? e.image, twin(e)?.image, show?.image?.medium, own].filter((u) => typeof u === 'string'))], img = urls.length && o.online ? Object.assign(h('img', { alt: '' }), { urls }) : null;
            li.episode = e; li.firstChild.prepend(h(`span.shot${img ? '.loading' : ''}`, {}, img, h('b', {}, `${e.number ?? '★'}`), h('span.go', { role: 'img', 'aria-label': t('Play it on the Mac') }, icon('play')))); if (img) sight.observe(img); return li;
          }));
        }
        for (const li of list.children) { li.classList.toggle('on', li.episode.id === here?.id); li.classList.toggle('can', !!place(li.episode)); }
        if (list.dataset.at !== `${here?.id}`) { list.dataset.at = `${here?.id}`; open = null; const li = list.querySelector('.on') ?? list.children[show ? 0 : Math.min(3, (list.children.length - 1) >> 1)]; focus(li); roll(li); say(); }
      }
      /** Nobody touches it any more, so back to what is on. */
      const rest = () => { clearTimeout(home); home = setTimeout(() => { const on = now(); if (!on) { if (!show && open != null) { open = null; list.dataset.at = ''; draw(); } return; } if (cards && season === on.season) return roll(list.querySelector('.on'), true); if (season === on.season && open == null) return; open = null; season = undefined; list.dataset.at = ''; draw(); }, 5000); };
      for (const e of ['pointerdown', 'pointerup', 'scroll']) more.addEventListener(e, rest, true);
      if (cards) list.onscroll = () => {
        const li = [...list.children].reduce((a, b) => (Math.abs(off(b) - list.scrollLeft) < Math.abs(off(a) - list.scrollLeft) ? b : a));
        if (!li.classList.contains('near')) { focus(li); open = li.episode.id; say(); }
      };
      const turned = new ResizeObserver(() => roll(list.querySelector('.near'))); if (cards) turned.observe(list);
      poster.onload = () => el.classList.toggle('wide-cover', poster.naturalWidth > poster.naturalHeight * 1.2);
      function draw() { say(); shelf(); face(); }
      function say() {
        if (waiting) return;
        const m = media(), said = told ?? (m.title ? guess(m) : null), eps = items(), on = now(), here = (cards && eps.find((e) => e.id === open)) || on, nameless = !said || SITES.test(said.name);
        const idle = !m.title && !show; tile.none(idle && o.hide ? t('Play a film or a series on your Mac') : '');
        text(title, idle ? t('Nothing is playing') : show?.name ?? film?.title ?? said?.name ?? site(m.title) ?? ''); text(sub, idle ? t('Play a film or a series on your Mac') : here && !show ? here.name : here?.watch ? `${here.number}/${show.total ?? eps.length}: ${here.name}` : here ? t('Season {1}, episode {2}: {3}', here.season, here.number, here.name) : at.episode ? [t('Season {1}, episode {2}', at.season, at.episode), told?.part].filter(Boolean).join(': ') : told?.part && !film ? told.part.replace(/^\p{L}/u, (l) => l.toUpperCase()) : show && eps[0]?.watch ? m.title : show ? [show.premiered?.slice(0, 4), ...(show.genres ?? []).slice(0, 2), show.rating?.average && stars(show)].filter(Boolean).join(', ') : m.artist ?? '');
        const star = here?.rating?.average ? here : show?.rating?.average ? show : null; if (star) title.dataset.stars = stars(star); else delete title.dataset.stars;
        text(story, tube?.list && !show && tube.title === m.title ? t('YouTube shows this playlist only to you, so its videos can’t be listed here. A public or unlisted one can.') : tube?.refused && o.tabs && !show ? t(lapWords.on('To find what is on, let LapControls use your browser: on your Mac, LapControls shows how, under Permissions.', 'To find what is on, add LapControls to your browser: LapControls on your computer shows how, under Permissions.')) : here && !show ? bare(here.summary) || (film?.extract ?? '') : here?.watch ? here.summary : here && (o.spoil || reached(here)) ? bare(here.summary) || bare(show.summary) : show ? bare(show.summary) : film?.extract ?? (o.online && m.title && nameless ? (o.tabs ? t('This site doesn’t say what is playing. Choose the series with the magnifying glass.') : t('This site doesn’t say what is playing. Switch on “Find what is on in my browser” in this tile’s settings, or choose the series with the magnifying glass.')) : o.online || !m.title ? '' : t('To see episodes and details, switch on “Find episodes and details online” in this tile’s settings.')));
        text(facts, cards && here ? dates(here) : ''); other.replaceChildren(...[here !== on && !(cards && place(here)) && start(here)].filter(Boolean)); other.hidden = !other.firstChild;
        const folded = !!tile.kept?.folded; el.classList.toggle('folded', folded); fold.setAttribute('aria-pressed', !folded);
      }
      function shelf() {
        if (waiting) return;
        const eps = items(), here = now() ?? eps.find((e) => !show && `${e.id}` === tube?.netflix);
        const seasons = [...new Set(eps.map((e) => e.season))]; season = seasons.includes(season) ? season : seasons.includes(at.season) ? at.season : seasons[0];
        chips.hidden = seasons.length < 2 && !!show; list.classList.toggle('tall', season === LIKE); chips.replaceChildren(...seasons.map((s) => h('button', { 'aria-pressed': s === season, onclick: () => { season = s; draw(); } }, typeof s === 'string' ? t(s) : t('Season {1}', s))));
        const upcoming = o.list === 'next' ? [eps[eps.indexOf(here) + 1]].filter((e) => here && e) : eps.filter((e) => e.season === season); if (o.list === 'next') chips.hidden = true;
        more.hidden = o.list === 'none' || !upcoming.length; if (more.hidden) return; if (cards) return reel(upcoming, here); list.replaceChildren(...upcoming.map((e) => {
          const is = e === here, wide = open === e.id, li = line(named(e), dates(e), () => { open = wide ? null : e.id; draw(); },
            wide ? h('div.more', {}, h('p', {}, (o.spoil || reached(e)) ? bare(e.summary) || t('Nothing is written about this one') : t('You haven’t reached this one yet')), is ? null : start(e)) : null);
          li.classList.toggle('on', is); li.firstChild.setAttribute('aria-expanded', wide); return li;
        }));
        if (here && list.dataset.at !== `${here.id}`) { list.dataset.at = here.id; const li = list.querySelector('.on'); if (li) list.scrollTop = li.offsetTop - list.offsetTop; }
      }
      /** Looks for what is on. A name that only sounds alike is not taken for it. */
      async function look() {
        const m = media(), seen = tube?.title === m.title ? tube : null; if (going && show && (seen ? going.from === mark(seen) : going.any || going.titles.includes(m.title ?? ''))) { wait(false); return draw(); } going = null; // while the page of the chosen one still loads, nothing says what it is
        const words = m.title && !SITES.test(m.title.trim()) ? guess(m) : null, listing = show?.id?.toString().startsWith('list ') ? show._embedded.episodes.find((e) => (seen?.video ? e.id === seen.video : plain(e.name) === plain(m.title))) : null, key = JSON.stringify([tile.kept?.show, tile.kept?.for, tile.kept?.season, tile.kept?.episode, words, lists.length || tube ? m.title : '', seen]);
        if (looking && m.title && o.online && !shown && !listing) { wait(true); return draw(); } if (key === asked || !o.online || shown) { if (key === settled || !o.online || shown) wait(false); return draw(); } asked = key; const had = show; if (m.title !== of) { of = m.title; if (listing) at = { season: 1, episode: listing.number }; else { show = film = told = own = null; extra = []; picture.of = undefined; at = {}; places = []; picks = false; } } if (seen) picks = seen.pick; busy = !!m.title; wait(busy && !listing); draw();
        const big = (w) => w?.replace(/(^|\s)\p{L}/gu, (l) => l.toUpperCase()), said = (seen?.netflix && await onNetflix(seen.netflix)) || fromSite(seen, words, big); if (asked !== key || !alive) return;
        // a series chosen by hand counts for what was on then, not for everything after it
        const pure = (name) => plain(name?.replace(/\s*\([^()]*\)\s*$/, '')), same = (name) => plain(name) === plain(said?.name) || (!!said?.all?.length && pure(name) === pure(said.name)), kept = tile.kept && (!tile.kept.for || !said || same(tile.kept.for)) ? tile.kept : null; let it = null, page = null;
        let now = said?.season ? { season: said.season, episode: said.episode } : {}; const [videos, on] = !kept?.show && m.title && !said?.all && (lists.length || seen?.list) ? await among(m.title) : [], listed = videos ?? (listing && show === had ? had : null);
        if (listed) { it = listed; now = videos ? on : { season: 1, episode: listing.number }; } else if (kept?.show) it = kept.show === had?.id ? had : await quietly(tile.fetch(`${MAZE}shows/${kept.show}?embed=episodes`));
        else if (said && said.name.length < 90) {
          it = said.film ? null : same(had?.name) ? had : await quietly(tile.fetch(`${MAZE}singlesearch/shows?q=${encodeURIComponent(said.name)}&embed=episodes`));
          if (!said.film && (it ? !same(it.name) : said.all?.length)) it = await alias(said, same) ?? (said.all || !said.episode ? null : it); if (it) it = lend(it, said);
          if (!it && said.all?.length) it = { id: `netflix ${said.all[0].id}`, name: said.name, image: said.image && { medium: said.image }, _embedded: { episodes: said.all } };
          if (!it && !said.episode && !said.part) { const found = await quietly(tile.fetch(`${WIKI}action=query&format=json&generator=search&gsrsearch=${encodeURIComponent(`${said.name} film`)}&gsrlimit=1&prop=extracts%7Cpageimages&exintro=1&explaintext=1&exchars=600&piprop=thumbnail&pithumbsize=400&pilicense=any`)); page = Object.values(found?.query?.pages ?? {})[0]; if (!page || !plain(page.title).startsWith(pure(said.name))) page = null; }
        }
        // sites count seasons in their own way, so the name of an episode says more than its number
        const named = said?.part && !listed && it?._embedded?.episodes.find((e) => plain(e.name) === plain(said.part)); if (named) now = { season: named.season, episode: named.number };
        if (asked !== key || !alive) return; // something else is on by now
        const url = listed && now.episode ? it._embedded.episodes.find((e) => e.number === now.episode)?.image : it?.image?.medium ?? page?.thumbnail?.source ?? said?.image; const fresh = url !== picture.of || !own; busy = fresh && !!url;
        told = said; extra = !it && said?.extra || []; places = said?.all ? goOn(said.all, it) : []; if (!now.episode && seen?.netflix) { const e = places.find((p) => `${p.id}` === seen.netflix); if (e) now = { season: e.season, episode: e.number }; } sure = !!now.episode; show = it; film = page; at = !sure && kept?.episode ? kept : now; season = undefined; if (fresh) picture(picture.of = url); settled = key; if (!looking) wait(false); draw(); keys();
        if (!it && page && !extra.length) { const all = await alikes(page.title); if (asked === key && alive && all.length) { extra = all; draw(); } }
      }
      let late; box.oninput = () => { clearTimeout(late); late = setTimeout(async () => {
        const words = box.value.trim(); if (!words) return results.replaceChildren(); const found = await quietly(tile.fetch(`${MAZE}search/shows?q=${encodeURIComponent(words)}`)); if (box.value.trim() !== words) return;
        results.replaceChildren(...(found?.length ? found.map(({ show: s }) => line(s.name, [s.premiered?.slice(0, 4), s.language, s.webChannel?.name ?? s.network?.name].filter(Boolean).join(', '), () => choose(s))) : [h('li', {}, t('Nothing was found'))]));
      }, 450); };
      seek.oninput = () => { seek.style.setProperty('--at', `${seek.value / seek.max * 100}%`); text(past, clock(+seek.value)); }; seek.onchange = () => move(+seek.value);
      const keys = () => { const m = media(), can = m.can ?? { play: true, next: true, previous: true, seek: true }; play.disabled = !can.play; next.disabled = !can.next && !beside(1) && !(o.steer && m.title); previous.disabled = !can.previous && !beside(-1) && !(o.steer && m.title); const free = !!m.title && (o.steer || (can.seek && !flix())); seek.disabled = again.disabled = !free; less.disabled = on.disabled = !free && !flix(); };
      let was, icon1, plays; const wide = new ResizeObserver(([{ contentRect: { width, height } }]) => el.classList.toggle('beside', width > 500 && width > height * 1.35)); wide.observe(el); // the tile can’t ask its own size in CSS
      return {
        data(d) { if (d.show && !shown && o.online) { shown = show = d.show; at = d; draw(); keys(); } if ('tube' in d) { tube = d.tube; looking = !!d.looking; clearTimeout(hush); look(); keys(); } }, // `show` is made up, to look at
        art(_, url) { if (url !== art) { art = url ?? null; face(); } },
        kept() { look(); },
        media() {
          const m = media();
          keys(); if (!volume.matches(':active')) slide(volume, m.volume ?? 0); volume.disabled = quiet.disabled = m.volume == null; if (quiet.off !== !m.volume) { quiet.off = !m.volume; quiet.replaceChildren(icon(quiet.off ? 'mute' : 'volume')); quiet.setAttribute('aria-label', t(quiet.off ? 'Turn on' : 'Mute')); }
          const way = m.title && m.out ? m.out.name + m.out.icon : ''; if (way !== plays) { plays = way; out.hidden = !way; if (way) out.replaceChildren(icon(m.out.icon), h('span', {}, m.out.name)); }
          if (icon1 !== !!m.playing) { icon1 = !!m.playing; play.replaceChildren(icon(m.playing ? 'pause' : 'play')); play.setAttribute('aria-label', t(m.playing ? 'Pause' : 'Play')); }
          if (!o.left || !m.length) text(all, m.length ? clock(m.length) : ''); const key = [m.title, m.artist, m.album].join('\n'); if (key !== was) {
            was = key; clearTimeout(hush); looking = false; // the Mac needs a moment to look at the tabs; until it says so, an old answer under the same title isn't taken for the new one
            if (o.tabs && m.playing && m.title && SITES.test(m.title.trim()) && m.title !== last && (last !== undefined || tube?.title !== m.title)) { looking = true; hush = setTimeout(() => { looking = false; look(); keys(); }, 5000); }
            if (m.title) last = m.title; look(); face();
          }
        },
        tick() { if (!state.media) return; const m = media(), p = m.title ? position() : 0; if (!seek.matches(':active')) text(past, m.title ? clock(p) : ''); if (o.left && m.length) text(all, `−${clock(m.length - p)}`); slide(seek, Math.floor(p), Math.floor(m.length) || 1); },
        stop() { alive = false; clearTimeout(hush); clearTimeout(given); clearTimeout(late); clearTimeout(home); clearTimeout(helping); clearTimeout(gone); sight?.disconnect(); turned.disconnect(); wide.disconnect(); },
      };
    },
  });
}
