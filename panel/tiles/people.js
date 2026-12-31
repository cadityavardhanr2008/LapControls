'use strict';
// Messages, friends and tasks from services. Everything is asked by the Mac, with keys that stay there.
{
  const { kind, h, t, text, rows, since, lines, base, listing, twice, icon, app } = lap, GROUP = 'People and tasks', quietly = (p) => p?.catch(() => null);
  const byRing = (tile, o, newest) => { if (o.ring && tile.newest && newest > tile.newest) { lap.ring('soft', 70); tile.news(); } if (newest) tile.newest = newest; }, KEY = (note) => ['', 'password', 'Token', { secret: true, note }];

  listing('mail', {
    name: 'Mail', group: GROUP, about: 'New mail that you haven’t read: who wrote and what about. It stays unread', find: 'email inbox gmail imap unread outlook icloud', empty: 'No new mail',
    options: { host: ['', 'text', 'Mail server (IMAP)', { secret: true, hint: 'imap.gmail.com' }], user: ['', 'text', 'Mail address', { secret: true }], password: ['', 'password', 'App password', { secret: true, note: 'Gmail, iCloud and Yahoo need an “app password”, made in the security settings of your account. It stays on this Mac, and only this server gets it. Outlook.com no longer allows this kind of sign-in.' }], box: ['INBOX', 'text', 'Folder'], count: [15, [1, 40], 'How many'], ring: [false, 'switch', 'Ring when mail arrives'] },
    demo: () => ({ unread: 3, list: [{ from: 'Jonas Weil', subject: 'Photos from the lake', at: Date.now() - 9e5 }, { from: 'City Library', subject: 'Your book is ready', at: Date.now() - 7e6 }, { from: 'Mira', subject: 'Saturday?', at: Date.now() - 2e7 }] }),
    list(d, o, tile) { byRing(tile, o, Math.max(0, ...d.list.map((m) => m.at))); return Object.assign(d.list.map((m) => ({ title: m.from, note: m.subject || t('No subject'), value: m.at ? since(m.at) : '', icon: 'mail' })), { count: d.unread ? `${d.unread}` : '' }); },
  });

  /** A list of messages with a line to write an answer in. */
  function talk(el, o, tile, hint, send) {
    const count = h('span'), draw = (el.append(tile.head(count)), rows(el)); if (!send) return { draw, count };
    const box = h('input', { type: 'text', 'aria-label': t(hint), placeholder: t(hint), enterkeyhint: 'send' }), go = async () => { const words = box.value.trim(); if (words && await quietly(send(words).then(() => true))) box.value = ''; }; box.onkeydown = (e) => { if (e.key === 'Enter') go(); };
    const bar = h('div.asking', {}, box, h('button.round', { 'aria-label': t('Send'), onclick: go }, icon('right'))); el.append(bar); return { draw, count };
  }
  const slackWords = (w = '') => w.replace(/<@[^|>]+\|([^>]+)>/g, '@$1').replace(/<@[^>]+>/g, '@…').replace(/<[^|>]+\|([^>]+)>/g, '$1').replace(/<([^>]+)>/g, '$1').replace(/&(lt|gt|amp);/g, (_, n) => ({ lt: '<', gt: '>', amp: '&' })[n]);
  kind('slack', {
    links: true, name: 'Slack', group: GROUP, weight: 2.4, look: 'flow', about: 'The latest messages to you, or in one channel', find: 'chat messages mentions team',
    options: { token: KEY('At api.slack.com/apps make an app for your workspace. Give it the user scopes “search:read”, for a channel also “channels:history” and “groups:history”, and “chat:write” to answer. Copy its user token, which starts with xoxp-.'), show: ['me', { me: 'Messages to me', channel: 'One channel' }, 'Show'], channel: ['', 'text', 'Number of the channel', { hint: 'C0123ABCD', note: 'In Slack, open the channel’s details. It is at the very bottom.', when: (o) => o.show === 'channel' }], write: [false, 'switch', 'Write into the channel from the device', { when: (o) => o.show === 'channel' }], ring: [false, 'switch', 'Ring for new ones'] },
    net(o, s) { if (!s.token) return { problem: 'Add your Slack token in this tile’s settings' }; if (o.show === 'channel' && !o.channel) return { problem: 'Write down the number of the channel in the settings' }; const headers = { authorization: `Bearer ${s.token}` }, at = 'https://slack.com/api/'; return { every: 45, get: { url: at + (o.show === 'me' ? 'search.messages?query=to%3Ame&sort=timestamp&count=25' : `conversations.history?channel=${encodeURIComponent(o.channel)}&limit=25`), headers }, calls: o.write && o.show === 'channel' ? { say: { url: `${at}chat.postMessage`, method: 'POST', headers, body: { channel: o.channel, text: '{value}' } } } : {} }; },
    demo: () => ({ ok: true, messages: { matches: [['mira', 'Can you look at the new header?', 'design'], ['jonas', 'Lunch at one?', 'jonas']].map(([username, words, name], i) => ({ username, text: words, ts: `${Date.now() / 1000 - 900 * (i + 1)}`, channel: { name, is_im: i === 1 } })) } }),
    make(el, o, tile) { const { draw, count } = talk(el, o, tile, 'Write a message', o.write && o.show === 'channel' && (async (words) => { const a = await tile.call('say', words); if (a && a.ok === false) { lap.toast(a.error); throw a; } })); return { data(d) {
      if (d.ok === false) return tile.none(`${t('Slack says')}: ${d.error}`); const all = d.messages?.matches ?? d.messages ?? []; tile.none(all.length ? '' : t('No messages')); text(count, all.length ? `${all.length}` : ''); byRing(tile, o, Math.max(0, ...all.map((m) => +m.ts)));
      draw(all.map((m) => ({ title: slackWords(m.text) || '…', note: [m.username, m.channel && !m.channel.is_im ? `#${m.channel.name}` : '', since(m.ts * 1000)].filter(Boolean).join(', '), ...(m.permalink && { act: () => tile.open(m.permalink) }) })));
    } }; },
  });
  kind('discord', {
    name: 'Discord channel', group: GROUP, weight: 2.4, look: 'flow', about: 'What is written in a channel of your own server, and a line to write back', find: 'chat messages bot gaming server',
    options: { token: KEY('At discord.com/developers make an application with a bot, switch on “Message Content Intent”, and invite it to your server. Discord doesn’t let programs read your private messages.'), channel: ['', 'text', 'Number of the channel', { hint: '123456789012345678', note: 'Switch on Developer Mode in Discord, then copy the ID from the channel’s menu.' }], write: [false, 'switch', 'Write there from the device, as the bot'], ring: [false, 'switch', 'Ring for new ones'] },
    net(o, s) { if (!s.token || !/^\d+$/.test(o.channel)) return { problem: 'Add the bot’s token and the channel in this tile’s settings' }; const url = `https://discord.com/api/v10/channels/${o.channel}/messages`, headers = { authorization: `Bot ${s.token}` }; return { every: 20, get: { url: `${url}?limit=30`, headers }, calls: o.write ? { say: { url, method: 'POST', headers, body: { content: '{value}', allowed_mentions: { parse: [] } } } } : {} }; },
    demo: () => [['Okonjo', 'Anyone up for a round tonight?'], ['Mira', 'Give me ten minutes']].map(([name, content], i) => ({ id: `${i}`, content, author: { global_name: name }, timestamp: new Date(Date.now() - 4e5 * (i + 1)).toISOString() })),
    make(el, o, tile) { const { draw } = talk(el, o, tile, 'Write a message', o.write && ((words) => tile.call('say', words))); return { data(all) { tile.none(all.length ? '' : t('No messages')); byRing(tile, o, Math.max(0, ...all.map((m) => Date.parse(m.timestamp)))); draw(all.map((m) => ({ title: m.content || t('A picture or a file'), note: `${m.author.global_name ?? m.author.username}, ${since(m.timestamp)}` }))); } }; },
  });

  const STATE = ['Offline', 'Online', 'Busy', 'Away', 'Asleep', 'Online', 'Online'];
  kind('steam', {
    name: 'Steam friends', group: GROUP, weight: 2, look: 'flow', about: 'Who of your friends is online, and what they play', find: 'games gaming friends online',
    options: { key: ['', 'password', 'Web API key', { secret: true, note: 'From steamcommunity.com/dev/apikey. Your list of friends must be public for it.' }], id: ['', 'text', 'Your Steam number', { secret: true, hint: '7656119…', note: 'The long number in “View my account details”.' }], all: [false, 'switch', 'Also those who are offline'] },
    net: (o, s) => (s.key && s.id ? { every: 120, get: `https://api.steampowered.com/ISteamUser/GetFriendList/v1/?key=${s.key}&steamid=${s.id}&relationship=friend`, calls: { who: { asks: true, url: `https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?key=${s.key}&steamids={value}` } } } : { problem: 'Add your Steam key and number in this tile’s settings' }),
    demo: () => ({ players: [{ steamid: '1', personaname: 'Okonjo', personastate: 1, gameextrainfo: 'Salt Harbour' }, { steamid: '2', personaname: 'mira_v', personastate: 1 }, { steamid: '3', personaname: 'Jonas', personastate: 3 }] }),
    make(el, o, tile) {
      const count = h('span'), draw = (el.append(tile.head(count)), rows(el)); let ids = [], timer, alive = true;
      const show = (players) => { const all = players.filter((p) => o.all || p.personastate).sort((a, b) => !!b.gameextrainfo - !!a.gameextrainfo || !!b.personastate - !!a.personastate || a.personaname.localeCompare(b.personaname)); text(count, `${players.filter((p) => p.personastate).length}`); tile.none(all.length ? '' : t('Nobody is online')); draw(all.map((p) => ({ title: p.personaname, note: p.gameextrainfo ?? t(STATE[p.personastate] ?? 'Online'), color: p.gameextrainfo ? '#57b889' : p.personastate ? '#7099c0' : '#858e98', dim: !p.personastate }))); };
      const look = async () => { const parts = await Promise.all(Array.from({ length: Math.ceil(ids.length / 100) }, (_, i) => quietly(tile.call('who', ids.slice(i * 100, i * 100 + 100).join(','))))); if (alive && parts.some(Boolean)) show(parts.flatMap((p) => p?.response?.players ?? [])); };
      return { data(d) { if (d.players) return show(d.players); ids = (d.friendslist?.friends ?? []).map((f) => f.steamid); clearInterval(timer); if (!ids.length) return tile.none(t('Nobody is online')); look(); timer = setInterval(look, 60000); }, stop() { alive = false; clearInterval(timer); } };
    },
  });

  // ---- task boards
  const LINEAR = 'query{viewer{assignedIssues(first:50,filter:{state:{type:{nin:["completed","canceled"]}}}){nodes{identifier title url dueDate priority state{name}}}}}';
  kind('board', {
    links: true, name: 'Task board', group: GROUP, weight: 2.6, look: 'flow', about: 'Cards from Trello, or what is assigned to you in Jira and Linear', find: 'trello jira linear kanban issues todo',
    options: {
      from: ['trello', { trello: 'Trello', jira: 'Jira', linear: 'Linear' }, 'From'], key: ['', 'password', 'API key', { secret: true, note: 'From trello.com/power-ups/admin', when: (o) => o.from === 'trello' }], url: ['', 'text', 'Address', { secret: true, hint: 'https://yourteam.atlassian.net', when: (o) => o.from === 'jira' }], user: ['', 'text', 'Mail address of your account', { secret: true, when: (o) => o.from === 'jira' }],
      token: ['', 'password', 'Token', { secret: true, note: 'Trello: made next to the key. Jira: id.atlassian.com, under Security. Linear: under Settings, Security & access.' }], board: ['', 'text', 'The board', { hint: 'https://trello.com/b/…', when: (o) => o.from === 'trello' }], query: ['assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC', 'text', 'Which ones (JQL)', { when: (o) => o.from === 'jira' }], move: [false, 'switch', 'Move cards to the next list from the device', { when: (o) => o.from === 'trello' }],
    },
    net(o, s) {
      if (o.from === 'linear') return s.token ? { every: 120, get: { url: 'https://api.linear.app/graphql', method: 'POST', headers: { authorization: s.token }, body: { query: LINEAR } } } : { problem: 'Add your token in this tile’s settings' };
      if (o.from === 'jira') return s.token && s.user && s.url ? { every: 120, get: { url: `${base(s.url)}/rest/api/3/search/jql?maxResults=50&fields=summary,status,duedate&jql=${encodeURIComponent(o.query)}`, headers: { authorization: `Basic ${btoa(unescape(encodeURIComponent(`${s.user}:${s.token}`)))}`, accept: 'application/json' } } } : { problem: 'Add the address, your mail address and your token in this tile’s settings' };
      const id = /(?:\/b\/)?([\w]{8,24})(?:\/|$)/.exec(o.board)?.[1]; if (!s.key || !s.token || !id) return { problem: 'Add your key, your token and the board in this tile’s settings' };
      const at = 'https://api.trello.com/1/', headers = { authorization: `OAuth oauth_consumer_key="${s.key}", oauth_token="${s.token}"` }; return { every: 60, get: [{ url: `${at}boards/${id}/lists?fields=name`, headers }, { url: `${at}boards/${id}/cards?fields=name,due,dueComplete,idList,shortUrl`, headers }], calls: o.move ? { move: { url: `${at}cards/{card}?idList={list}`, method: 'PUT', headers } } : {} };
    },
    demo: () => [[{ id: 'a', name: 'To do' }, { id: 'b', name: 'Doing' }, { id: 'c', name: 'Done' }], [['Paint the fence', 'a'], ['Book the train', 'a'], ['Fix the lamp', 'b'], ['Send the invitations', 'c']].map(([name, idList], i) => ({ id: `${i}`, name, idList, due: i === 1 ? new Date(Date.now() + 2e8).toISOString() : null, shortUrl: '' }))],
    make(el, o, tile) {
      const count = h('span'), chips = h('div.chips.seasons', { hidden: true }); el.append(tile.head(count), chips); const draw = rows(el); let list, last, moving = {};
      const due = (d) => d && new Date(d.length === 10 ? `${d}T12:00` : d).toLocaleDateString(lapWords.locale, { day: 'numeric', month: 'short' }), late = (d) => d && Date.parse(d.length === 10 ? `${d}T23:59` : d) < Date.now();
      const show = (items) => { text(count, items.length ? `${items.length}` : ''); tile.none(items.length || !chips.hidden ? '' : t('Nothing waits for you')); draw(items); };
      const trello = () => {
        const [lists, cards] = last; if (!Array.isArray(lists) || !Array.isArray(cards)) return tile.none((lists?.problem ?? cards?.problem) || t('Nothing was found')); list = lists.some((l) => l.id === list) ? list : lists[0]?.id; chips.hidden = !lists.length; const at = lists.findIndex((l) => l.id === list), next = lists[at + 1], on = (c) => moving[c.id] ?? c.idList;
        chips.replaceChildren(...lists.map((l) => h('button', { 'aria-pressed': l.id === list, onclick: () => { list = l.id; trello(); } }, l.name)));
        show(cards.filter((c) => on(c) === list).map((c) => ({ title: c.name, note: due(c.due), color: c.due && !c.dueComplete && late(c.due) ? '#f08a8a' : '#7099c0', act: () => tile.open(c.shortUrl), more: o.move && next ? [['right', `Move to the next list`, () => { moving[c.id] = next.id; trello(); quietly(tile.call('move', { card: c.id, list: next.id }).catch(() => { delete moving[c.id]; trello(); })); }]] : [] })));
      };
      return { data(d) {
        if (o.from === 'trello') { last = d; moving = {}; return trello(); }
        if (o.from === 'jira') return show((d.issues ?? []).map((i) => ({ title: i.fields.summary, note: [i.key, due(i.fields.duedate)].filter(Boolean).join(', '), value: i.fields.status?.name, color: late(i.fields.duedate) ? '#f08a8a' : '#7099c0', act: () => tile.open(`${new URL(i.self).origin}/browse/${i.key}`) })));
        if (!d.data) return tile.none(d.errors?.[0]?.message ?? t('Linear didn’t answer this')); show(d.data.viewer.assignedIssues.nodes.map((i) => ({ title: i.title, note: [i.identifier, due(i.dueDate)].filter(Boolean).join(', '), value: i.state.name, color: late(i.dueDate) || i.priority === 1 ? '#f08a8a' : '#7099c0', act: () => tile.open(i.url) })));
      } };
    },
  });
}
