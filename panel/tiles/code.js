'use strict';
// Tiles for people who write programs: servers, services and tasks on this computer, and what waits on GitHub and Gitea.
{
  const { kind, h, t, text, rows, since, ago, twice, icon, short } = lap;
  const quietly = (promise) => promise?.catch(() => {}), now = () => Date.now() / 1000, GROUP = 'Code';
  const lines = (words) => `${words ?? ''}`.split('\n').map((l) => l.trim()).filter(Boolean);
  const OK = '#57b889', BAD = '#f08a8a', WAIT = '#e0ae65', REST = '#9fb4b6';

  kind('servers', {
    name: 'Development servers', group: GROUP, weight: 2, look: 'flow', about: 'What listens on your Mac, with its project and port. A tap opens it in your browser', find: 'localhost port node vite python web',
    options: { all: [false, 'switch', 'Also those of apps and of macOS'], allow: [false, 'switch', 'Can be stopped from the device', { note: 'It asks for a second tap.' }] },
    demo: () => ({ list: [{ pid: 1, name: 'node', ports: [5173, 24678], folder: 'shop', project: true }, { pid: 2, name: 'python3', ports: [8000], folder: 'api', project: true }, { pid: 3, name: 'rapportd', ports: [49152], folder: '', project: false }] }),
    make(el, o, tile) { el.append(tile.head()); const draw = rows(el); return { data(d) {
      const list = d.list.filter((s) => o.all || s.project); tile.none(list.length ? '' : t('No server is running'));
      draw(list.map((s) => ({ title: s.folder || s.name, note: [s.folder ? s.name : '', ...s.ports.slice(1)].filter(Boolean).join(', '), value: `:${s.ports[0]}`, color: OK, label: t('Open {1}', s.folder || s.name), act: () => quietly(tile.send({ type: 'open', value: { pid: s.pid, port: s.ports[0] } })), more: o.allow ? [['stop', 'Stop', twice(() => quietly(tile.send({ type: 'stop', value: { pid: s.pid } })))]] : [] })));
    } }; },
  });

  kind('services', {
    name: 'Services', group: GROUP, weight: 1.8, look: 'flow', about: lapWords.on('Services of Homebrew and of your Mac, such as a database, to start and to stop', 'Services of your computer, such as a database, to start and to stop'), find: 'homebrew launchd launchctl daemon postgres redis nginx',
    options: { names: ['', 'lines', lapWords.on('Also these of your Mac', 'These services'), { hint: lapWords.on('com.example.backup', 'postgresql-x64-17', 'postgresql'), note: lapWords.on('The label of each, one in a line. Those of Homebrew are found by themselves.', 'The name of each, one in a line.') }], allow: [false, 'switch', 'Can be started and stopped from the device', { note: 'Stopping asks for a second tap.' }] },
    demo: () => ({ list: [{ name: 'postgresql@17', on: true, from: 'Homebrew' }, { name: 'redis', on: true, from: 'Homebrew' }, { name: 'nginx', on: false, failed: true, from: 'Homebrew' }] }),
    make(el, o, tile) { el.append(tile.head()); const draw = rows(el), act = (type, name) => () => quietly(tile.send({ type, value: name })); return { data({ list }) {
      tile.none(list.length ? '' : t('No services were found'));
      draw(list.map((s) => ({ title: s.name, note: s.from || t('Not found'), value: t(s.on ? 'Running' : s.failed ? 'Failed' : 'Stopped'), color: s.on ? OK : s.failed ? BAD : REST, dim: !s.on, more: o.allow ? (s.on ? [['restart', 'Restart', act('restart', s.name)], ['stop', 'Stop', twice(act('stop', s.name))]] : [['play', 'Start', act('start', s.name)]]) : [] })));
    } }; },
  });

  kind('tasks', {
    name: 'Build and test', group: GROUP, weight: 2.2, look: 'flow', about: 'Your own commands with a button each: whether they worked, how long they took and what they said', find: 'script pad run command npm make cargo test deploy tasks',
    options: { items: [[], 'items', 'Commands', { secret: true, one: 'command', most: 20, called: (c) => c.name || c.command?.split('\n')[0] || 'New command', of: () => ({ name: ['', 'text', 'Name', { hint: 'Run the tests' }], command: ['', 'lines', 'Command', { hint: 'npm test' }], folder: ['', 'text', 'In this folder', { hint: '~/Projects/shop' }] }), note: 'They stay on your Mac. The device only sees the names and what they printed.' }], said: [true, 'switch', 'Show what the last one says'], sure: [false, 'switch', 'Ask for a second tap'] },
    demo: () => ({ list: [{ name: 'Run the tests', ready: true, state: 'done', start: now() - 95, end: now() - 80, said: '42 passed\nDone in 14.8 s' }, { name: 'Build', ready: true, state: 'runs', start: now() - 8, said: 'Bundling 312 files…' }, { name: 'Publish the site', ready: true, state: 'failed', start: now() - 4000, end: now() - 3970, said: 'No internet' }] }),
    make(el, o, tile) {
      const out = h('pre.term.small'), draw = (el.append(tile.head()), rows(el)), acts = new Map(); if (o.said) el.append(out); el.classList.add('tasks'); let list = [];
      const SAY = { runs: ['Running', WAIT], stopping: ['Stopping', WAIT], done: ['Worked', OK], failed: ['Failed', BAD], stopped: ['Stopped', REST] };
      const go = (n) => { if (!acts.has(n)) { const run = () => quietly(tile.send({ type: 'run', value: n })); acts.set(n, o.sure ? twice(run) : run); } return acts.get(n); };
      const show = () => {
        draw(list.map((c, n) => { const [say, color] = SAY[c.state] ?? ['Ready', REST], runs = c.state === 'runs'; return { title: c.name, note: c.start ? `${t(say)}, ${runs ? ago(now() - c.start) : `${ago((c.end || c.start) - c.start)}, ${since((c.end || c.start) * 1000)}`}` : t(say), color, more: runs ? [['stop', 'Stop', () => quietly(tile.send({ type: 'stop', value: n }))]] : c.ready ? [['play', 'Run', go(n)]] : [] }; }));
        const last = list.filter((c) => c.start).sort((a, b) => b.start - a.start)[0]; const said = (last?.said ?? '').replace(/\x1b\[[0-9;?]*[A-Za-z]/g, ''); if (out.textContent !== said) { out.textContent = said; out.scrollTop = out.scrollHeight; }
      };
      return { data(d) { list = d.list; tile.none(list.length ? '' : t('Add your commands in the settings')); show(); }, tick() { if (list.some((c) => c.state === 'runs')) show(); } };
    },
  });

  // ---- GitHub
  const PR = '... on PullRequest{title url number isDraft updatedAt reviewDecision repository{nameWithOwner} author{login} commits(last:1){nodes{commit{statusCheckRollup{state}}}}}', ISSUE = '... on Issue{title url number updatedAt repository{nameWithOwner} author{login}}';
  const search = (words, what) => `query{search(query:"${words} archived:false",type:ISSUE,first:40){nodes{${what}}}}`;
  const ASK = {
    reviews: search('is:open is:pr review-requested:@me', PR), mine: search('is:open is:pr author:@me', PR), failed: search('is:open is:pr author:@me status:failure', PR), issues: search('is:open is:issue assignee:@me', ISSUE),
    stars: 'query{viewer{repositories(first:40,ownerAffiliations:OWNER,isFork:false,orderBy:{field:STARGAZERS,direction:DESC}){nodes{nameWithOwner url stargazerCount forkCount issues(states:OPEN){totalCount} pullRequests(states:OPEN){totalCount}}}}}',
    year: 'query{viewer{contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{contributionCount date}}}}}}',
  };
  const SHOW = { reviews: 'Pull requests that wait for my review', mine: 'My pull requests', failed: 'My pull requests with failed checks', issues: 'Issues assigned to me', news: 'Notifications', runs: 'Workflow runs', stars: 'Stars of my repositories', year: 'My year of contributions' }, NOTHING = { reviews: 'Nobody waits for your review', mine: 'You have no open pull requests', failed: 'All checks are fine', issues: 'No issues are assigned to you', news: 'Nothing new', runs: 'No runs yet', stars: 'No repositories' };
  const page = (n) => { const kind = { PullRequest: 'pull', Issue: 'issues', Discussion: 'discussions', Release: 'releases' }[n.subject.type], id = n.subject.url?.split('/').pop(); return `https://github.com/${n.repository.full_name}${kind && id && /^\d+$/.test(id) && kind !== 'releases' ? `/${kind}/${id}` : kind === 'releases' ? '/releases' : ''}`; };
  const CHECK = { SUCCESS: ['Checks passed', OK], FAILURE: ['Checks failed', BAD], ERROR: ['Checks failed', BAD], PENDING: ['Checks running', WAIT], EXPECTED: ['Checks running', WAIT] }, REVIEW = { APPROVED: 'Approved', CHANGES_REQUESTED: 'Changes wanted', REVIEW_REQUIRED: 'Needs a review' };
  const RUN = { success: ['Worked', OK], failure: ['Failed', BAD], timed_out: ['Took too long', BAD], startup_failure: ['Failed', BAD], cancelled: ['Stopped', REST], skipped: ['Skipped', REST], action_required: ['Needs you', WAIT] };
  const why = (n) => t({ mention: 'You were mentioned', review_requested: 'Wants your review', assign: 'Assigned to you', author: 'Yours', ci_activity: 'Checks' }[n.reason] ?? 'New');
  kind('github', {
    links: true, name: 'GitHub', group: GROUP, weight: 2.6, look: 'flow', about: 'Pull requests that wait for your review', find: 'github pull request review checks actions ci stars issues notifications', title: (o) => (o.show === 'reviews' ? t('Reviews') : o.show === 'year' ? t('Contributions') : t({ mine: 'My pull requests', failed: 'Failed checks', issues: 'My issues', news: 'GitHub', runs: 'Workflow runs', stars: 'Stars' }[o.show])),
    options: {
      show: ['reviews', SHOW, 'Show', { note: 'Add your GitHub token under Connections first.' }], repos: ['', 'lines', 'Repositories', { hint: 'owner/name', note: 'One in a line.', when: (o) => o.show === 'runs' }],
      allow: [false, 'switch', 'Failed runs can be started again from the device', { when: (o) => o.show === 'runs' }], tell: [false, 'switch', 'Ring when there is a new one', { when: (o) => !['stars', 'year'].includes(o.show) }],
    },
    more: [['GitHub: my pull requests', 'Your open pull requests, with their checks and reviews', 'mine'], ['GitHub: failed checks', 'Only those of yours that need repairing', 'failed'], ['GitHub: notifications', 'What is new, to read or to tick off', 'news'], ['GitHub: workflow runs', 'The latest builds of your repositories', 'runs'], ['GitHub: contributions', 'A square for each day of your year', 'year'], ['GitHub: stars', 'Stars, forks and open issues of your repositories', 'stars'], ['GitHub: my issues', 'Issues that are assigned to you', 'issues']].map(([name, about, show]) => ({ name, about, options: { show } })),
    net(o, _, { github = {} }) {
      if (!github.token) return { problem: 'Add your GitHub token in the settings, under Connections' };
      const api = 'https://api.github.com', headers = { authorization: `Bearer ${github.token}`, accept: 'application/vnd.github+json' };
      if (ASK[o.show]) return { every: o.show === 'year' || o.show === 'stars' ? 1800 : 90, get: { url: `${api}/graphql`, method: 'POST', headers, body: { query: ASK[o.show] } } };
      if (o.show === 'news') return { every: 60, get: { url: `${api}/notifications?per_page=50`, headers }, calls: { read: { url: `${api}/notifications/threads/{value}`, method: 'PATCH', headers } } };
      const repos = lines(o.repos).map((r) => r.replace(/^https:\/\/github\.com\//, '').replace(/\/+$/, '')).filter((r) => /^[\w.-]+\/[\w.-]+$/.test(r)).slice(0, 12); if (!repos.length) return { problem: 'Write down your repositories in the settings, such as owner/name' };
      return { every: 60, get: repos.map((r) => ({ url: `${api}/repos/${r}/actions/runs?per_page=${Math.max(5, Math.ceil(30 / repos.length))}`, headers })), calls: o.allow ? { again: { url: `${api}/repos/{owner}/{repo}/actions/runs/{id}/rerun-failed-jobs`, method: 'POST', headers } } : {} };
    },
    demo(o) {
      const d = (min) => new Date(Date.now() - min * 6e4).toISOString(), pr = (title, repo, number, state, reviewDecision, min) => ({ title, url: 'https://github.com', number, updatedAt: d(min), reviewDecision, repository: { nameWithOwner: repo }, author: { login: 'mira' }, commits: { nodes: [{ commit: { statusCheckRollup: { state } } }] } });
      if (o.show === 'news') return [['Search is slow on large shops', 'Issue', 'mention'], ['Round the corners', 'PullRequest', 'review_requested'], ['Version 2.1', 'Release', 'subscribed']].map(([title, type, reason], i) => ({ id: `${i}`, reason, updated_at: d(20 + i * 90), subject: { title, type }, repository: { full_name: 'shop/web' } }));
      if (o.show === 'runs') return { workflow_runs: [['Tests', 'success'], ['Deploy', 'failure'], ['Tests', null]].map(([name, conclusion], i) => ({ id: i, name, display_title: ['Fix the basket', 'Round the corners', 'Faster search'][i], status: conclusion ? 'completed' : 'in_progress', conclusion, head_branch: 'main', updated_at: d(i * 40 + 3), html_url: '', repository: { full_name: 'shop/web' } })) };
      if (o.show === 'stars') return { data: { viewer: { repositories: { nodes: [['shop/web', 1840, 96], ['shop/api', 412, 31], ['mira/dotfiles', 28, 2]].map(([nameWithOwner, stargazerCount, forkCount]) => ({ nameWithOwner, stargazerCount, forkCount, url: '', issues: { totalCount: 12 }, pullRequests: { totalCount: 3 } })) } } } };
      if (o.show === 'year') return { data: { viewer: { contributionsCollection: { contributionCalendar: { totalContributions: 1312, weeks: Array.from({ length: 53 }, (_, w) => ({ contributionDays: Array.from({ length: 7 }, (_, i) => ({ date: new Date(Date.now() - ((52 - w) * 7 + 6 - i) * 864e5).toISOString().slice(0, 10), contributionCount: Math.max(0, Math.round(5 * Math.sin(w * 1.3 + i * 2.1) + 3 * Math.sin(w / 5))) })) })) } } } } };
      return { data: { search: { nodes: [pr('Round the corners', 'shop/web', 214, 'FAILURE', 'CHANGES_REQUESTED', 35), pr('Faster search', 'shop/api', 88, 'SUCCESS', 'APPROVED', 180), pr('Say thank you after an order', 'shop/web', 209, 'PENDING', 'REVIEW_REQUIRED', 1500)] } } };
    },
    make(el, o, tile) {
      const count = h('span'); el.append(tile.head(count)); const grid = o.show === 'year' ? h('div.year', { role: 'img' }) : null, chips = h('div.chips.sort', { role: 'group', 'aria-label': t('Show only') }); let only = ''; if (!grid && o.show !== 'stars') el.append(chips); const draw = grid ? null : rows(el); if (grid) el.append(grid); let before;
      /** One button for each group there is, such as a repository. A group that is gone takes its choice with it. */
      const sort = (items) => {
        const groups = Object.entries(items.reduce((all, it) => { if (it.group) (all[it.group] ??= []).push(it); return all; }, {})).sort((a, b) => b[1].length - a[1].length); if (only && !groups.some(([g]) => g === only)) only = '';
        chips.hidden = groups.length < 2; if (!chips.hidden) chips.replaceChildren(...[['', items], ...groups].map(([g, its]) => h('button', { 'aria-pressed': g === only, onclick: () => { only = g; sort(items); } }, g || t('All'), h('small', {}, ` ${its.length}`)))); draw(only ? items.filter((it) => it.group === only) : items);
      };
      const list = (items, ids) => { text(count, items.length ? `${items.length}` : ''); tile.none(items.length ? '' : t(NOTHING[o.show])); sort(items); const fresh = before && ids.some((id) => !before.has(id)); before = new Set(ids); if (fresh && o.tell) { lap.ring('soft', 70); tile.news(); } };
      return { data(d) {
        if (o.show === 'news') return list(d.map((n) => ({ title: n.subject.title, group: why(n), note: [n.repository.full_name, why(n), since(n.updated_at)].join(', '), icon: { PullRequest: 'branch', Issue: 'bug' }[n.subject.type] ?? 'news', act: () => tile.open(page(n)), more: [['check', 'Mark as read', () => quietly(tile.call('read', n.id))]] })), d.map((n) => n.id));
        if (o.show === 'runs') {
          const all = [d].flat().flatMap((r) => r.workflow_runs ?? []).sort((a, b) => b.updated_at.localeCompare(a.updated_at)).slice(0, 40);
          return list(all.map((r) => { const [say, color] = r.status === 'completed' ? RUN[r.conclusion] ?? ['Finished', REST] : ['Running', WAIT], [owner, repo] = r.repository.full_name.split('/'); return { title: r.display_title || r.name, group: t(say), note: [r.repository.full_name, r.name, r.head_branch, since(r.updated_at)].join(', '), value: t(say), color, act: () => tile.open(r.html_url), more: o.allow && color === BAD ? [['restart', 'Start it again', () => quietly(tile.call('again', { owner, repo, id: r.id }))]] : [] }; }), all.filter((r) => RUN[r.conclusion]?.[1] === BAD).map((r) => r.id));
        }
        if (!d.data) return tile.none(d.errors?.[0]?.message ?? t('GitHub didn’t answer this'));
        if (o.show === 'stars') { const all = d.data.viewer.repositories.nodes; list(all.map((r) => ({ title: r.nameWithOwner, note: [`${short(r.forkCount)} ${t('forks')}`, `${r.issues.totalCount} ${t('issues')}`, `${r.pullRequests.totalCount} ${t('pull requests')}`].join(', '), value: short(r.stargazerCount), icon: 'star', act: () => tile.open(r.url) })), []); return text(count, short(all.reduce((n, r) => n + r.stargazerCount, 0))); }
        if (grid) { const c = d.data.viewer.contributionsCollection.contributionCalendar, days = c.weeks.flatMap((w) => w.contributionDays), top = Math.max(4, days.map((x) => x.contributionCount).sort((a, b) => a - b)[Math.floor(days.length * .95)]); text(count, short(c.totalContributions)); grid.setAttribute('aria-label', `${c.totalContributions} ${t('Contributions')}`); return grid.replaceChildren(...c.weeks.map((w, n) => h('div', { style: n ? '' : 'justify-content:flex-end' }, w.contributionDays.map((x) => h('i', { title: `${x.date}: ${x.contributionCount}`, style: `--n:${x.contributionCount ? .25 + .75 * Math.min(1, x.contributionCount / top) : 0}` }))))); }
        const all = d.data.search.nodes.filter((n) => n.title);
        list(all.map((p) => { const c = CHECK[p.commits?.nodes[0]?.commit.statusCheckRollup?.state]; return { title: p.title, group: p.repository.nameWithOwner, note: [`${p.repository.nameWithOwner} ${p.number}`, o.show === 'reviews' ? p.author?.login : '', p.isDraft ? t('Draft') : t(REVIEW[p.reviewDecision] ?? ''), since(p.updatedAt)].filter(Boolean).join(', '), value: c && t(c[0]), color: c?.[1] ?? REST, act: () => tile.open(p.url) }; }), all.map((p) => p.url));
      } };
    },
  });

  const base = (url) => (/^https?:\/\//.test(url) ? url : `http://${url}`).replace(/\/+$/, '');
  Object.assign(lap, { base, lines });
  kind('gitea', {
    links: true, name: 'Gitea', group: GROUP, weight: 2, look: 'flow', about: 'Pull requests, issues and news from your own Gitea or Forgejo', find: 'forgejo codeberg git pull request',
    options: { url: ['', 'text', 'Its address', { secret: true, hint: 'https://codeberg.org' }], token: ['', 'password', 'Access token', { secret: true, note: 'Made in Gitea, under Settings, Applications. It stays on this Mac.' }], own: [false, 'switch', 'Its certificate is self-made', { secret: true, note: 'Only for a computer of your own.' }], show: ['reviews', { reviews: 'Pull requests that wait for my review', mine: 'My pull requests', issues: 'Issues assigned to me', news: 'Notifications' }, 'Show'] },
    net(o, s) { if (!s.url || !s.token) return { problem: 'Write its address and your token in the settings' }; const at = `${base(s.url)}/api/v1`; return { every: 90, get: { url: o.show === 'news' ? `${at}/notifications?limit=40` : `${at}/repos/issues/search?state=open&limit=40&${{ reviews: 'type=pulls&review_requested=true', mine: 'type=pulls&created=true', issues: 'type=issues&assigned=true' }[o.show]}`, headers: { authorization: `token ${s.token}` }, own: s.own } }; },
    demo: () => [['Faster search', 88], ['Round the corners', 214]].map(([title, number], i) => ({ title, number, html_url: '', updated_at: new Date(Date.now() - 4e6 * (i + 1)).toISOString(), user: { login: 'mira' }, repository: { full_name: 'shop/web' } })),
    make(el, o, tile) { const count = h('span'), draw = (el.append(tile.head(count)), rows(el)); return { data(all) { text(count, all.length ? `${all.length}` : ''); tile.none(all.length ? '' : t('Nothing waits for you')); draw(all.map((n) => ({ title: n.subject?.title ?? n.title, note: [`${n.repository?.full_name ?? ''} ${n.number ?? ''}`.trim(), n.user?.login, since(n.updated_at)].filter(Boolean).join(', '), icon: 'branch', act: () => tile.open(n.subject?.html_url ?? n.html_url) }))); } }; },
  });

  kind('models', {
    name: 'Models on llama-swap', group: 'AI', weight: 1.8, look: 'flow', about: 'Which of your own language models are loaded, and a key to free their memory', find: 'llama llama-swap local llm model gpu',
    options: { url: ['', 'text', 'Address of llama-swap', { secret: true, hint: 'http://127.0.0.1:8080' }], key: ['', 'password', 'Key, if it asks for one', { secret: true }], allow: [false, 'switch', 'They can be unloaded from the device'] },
    net(o, s) { if (!s.url) return { problem: 'Write the address of llama-swap in the settings' }; const headers = s.key ? { authorization: `Bearer ${s.key}` } : {}, at = base(s.url); return { every: 5, get: [{ url: `${at}/running`, headers }, { url: `${at}/v1/models`, headers }], calls: o.allow ? { unload: { url: `${at}/api/models/unload`, method: 'POST', headers } } : {} }; },
    demo: () => [{ running: [{ model: 'qwen-coder', state: 'ready' }] }, { data: [{ id: 'qwen-coder' }, { id: 'gemma-small' }, { id: 'whisper' }] }],
    make(el, o, tile) { const free = h('button.round.small', { 'aria-label': t('Free their memory'), onclick: twice(() => quietly(tile.call('unload'))) }, icon('stop')), draw = (el.append(tile.head(o.allow ? free : null)), rows(el)); return { data([on, all]) {
      const running = new Map((on.running ?? []).map((m) => [m.model, m.state])); free.disabled = !running.size;
      draw((all.data ?? []).map((m) => ({ title: m.id, value: running.has(m.id) ? t(running.get(m.id) === 'ready' ? 'Loaded' : 'Loading') : '', color: running.has(m.id) ? OK : REST, dim: !running.has(m.id) })).sort((a, b) => a.dim - b.dim));
    } }; },
  });
}
