// The contract test: docs/API.md, the mock backend and the Rust command
// registration must name the same commands, and the mock must return the
// documented shapes.
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { createMock } from '../src/js/mock/index.js';

const root = process.cwd() + '/';
const apiMd = readFileSync(root + 'docs/API.md', 'utf8');
const commands = [...apiMd.matchAll(/^\| `([a-z_]+)` \|/gm)].map(m => m[1]);
const events = [...apiMd.matchAll(/^\| `([a-z]+:\/\/[a-z]+)` \|/gm)].map(m => m[1]);
const libRs = readFileSync(root + 'src-tauri/src/lib.rs', 'utf8');
const handler = libRs.slice(libRs.indexOf('generate_handler!['), libRs.indexOf('])'));
const cmdSrc = readdirSync(root + 'src-tauri/src/cmd').map(f => readFileSync(root + 'src-tauri/src/cmd/' + f, 'utf8')).join('\n');

const keys = o => Object.keys(o).sort();
const EPIC_KEYS = ['end', 'events', 'files', 'id', 'name', 'notes', 'prs', 'repos', 'sessions', 'start', 'status', 'tasks', 'uploads'];
const SUMMARY_KEYS = ['busy', 'end', 'id', 'name', 'needs', 'next', 'repos', 'sessions', 'start', 'status'];
const CONFIG_KEYS = ['branchTemplate', 'claudeBin', 'ghBin', 'gitBin', 'home', 'prBase', 'root', 'theme'];
const isEvent = x => typeof x.d === 'string' && ['ms', 'pr', 'file', 'ses', 'man'].includes(x.k) && typeof x.t === 'string';
const isSession = x => typeof x.id === 'string' && typeof x.name === 'string' && ['idle', 'busy', 'needs', 'done'].includes(x.state) && ['calm', 'term'].includes(x.mode) && Array.isArray(x.msgs);
const isSync = x => typeof x.enabled === 'boolean' && ['dirty', 'ahead', 'behind'].every(k => Number.isInteger(x[k]));

describe('API.md lists the contract', () => {
  it('has all 50 commands and 4 events', () => {
    expect(commands.length).toBe(50);
    expect(new Set(commands).size).toBe(50);
    expect(events).toEqual(['workspace://changed', 'agent://update', 'term://data', 'term://exit']);
  });

  it('every command is registered in generate_handler! and has a #[tauri::command]', () => {
    for (const c of commands) {
      expect(handler, `generate_handler! misses ${c}`).toMatch(new RegExp(`::${c},`));
      expect(cmdSrc, `no command fn ${c}`).toMatch(new RegExp(`#\\[tauri::command(\\(async\\))?\\]\\s*pub fn ${c}\\(`));
    }
    const registered = [...handler.matchAll(/cmd::\w+::(\w+),/g)].map(m => m[1]);
    expect(registered.sort()).toEqual([...commands].sort());
  });

  it('the mock implements exactly the documented commands', () => {
    const m = createMock();
    expect([...m.commands].sort()).toEqual([...commands].sort());
  });
});

describe('the mock returns the documented shapes', () => {
  let m;
  const c = (cmd, args) => m.call(cmd, args);
  beforeEach(() => { vi.useFakeTimers(); m = createMock({ now: () => new Date(2026, 11, 27) }); });
  afterEach(() => { m.dispose(); vi.useRealTimers(); });

  it('config', async () => {
    const cfg = await c('get_config');
    expect(keys(cfg)).toEqual(CONFIG_KEYS);
    const next = await c('set_config', { config: { ...cfg, prBase: 'main', home: '/elsewhere' } });
    expect(next.prBase).toBe('main');
    expect(next.home).toBe(cfg.home);
  });

  it('epics', async () => {
    const list = await c('list_epics');
    for (const s of list) expect(keys(s)).toEqual(SUMMARY_KEYS);
    expect(list[0].next).toEqual({ t: 'UAT sign-off', d: '2027-01-10' });
    expect(list[0]).toMatchObject({ sessions: 3, needs: 1, busy: 0 });
    const e = await c('get_epic', { id: 'api-gateway' });
    expect(keys(e)).toEqual(EPIC_KEYS);
    expect(e.prs['admin-web']).toMatchObject({ s: 'none', a: 96, d: 4, branch: 'feature/api-gateway' });
    const made = await c('create_epic', { name: 'Bureau pull v2', end: null, repos: ['admin-web'] });
    expect(keys(made)).toEqual(EPIC_KEYS);
    expect(made).toMatchObject({ id: 'bureau-pull-v2', status: 'active', start: '2026-12-27', end: '2027-02-10', repos: ['admin-web'] });
    expect(made.events).toEqual([{ d: '2026-12-27', k: 'ms', t: 'Epic started', s: 'Started' }, { d: '2027-02-10', k: 'ms', t: 'Target date', s: 'Planned', plan: true }]);
    const again = await c('create_epic', { name: 'Bureau pull v2', end: '2027-03-01', repos: [] });
    expect(again.id).toBe('bureau-pull-v2-2');
    expect((await c('set_epic_status', { id: 'kyc-revamp', status: 'paused' })).status).toBe('paused');
    await expect(c('set_epic_status', { id: 'kyc-revamp', status: 'gone' })).rejects.toMatch(/invalid input/);
    await expect(c('get_epic', { id: 'nope' })).rejects.toBe('not found: epic nope');
    await expect(c('create_epic', { name: ' ', repos: [] })).rejects.toMatch(/invalid input/);
    expect(await c('open_epic_folder', { id: 'kyc-revamp' })).toBeNull();
  });

  it('timeline', async () => {
    const ev = await c('add_milestone', { epic: 'report-v3', title: 'Bank parser', date: '2027-01-05', planned: true });
    expect(isEvent(ev) && ev.plan === true).toBe(true);
    const done = await c('complete_milestone', { epic: 'report-v3', title: 'Bank parser' });
    expect(done).toEqual({ d: '2026-12-27', k: 'ms', t: 'Bank parser', s: 'Done' });
    const e = await c('get_epic', { id: 'report-v3' });
    expect(e.events.map(x => x.d)).toEqual([...e.events.map(x => x.d)].sort());
    await expect(c('complete_milestone', { epic: 'report-v3', title: 'Nope' })).rejects.toMatch(/not found/);
    expect(await c('add_note', { epic: 'report-v3', text: 'Two' })).toEqual(['Paused for the gateway work.', 'Two']);
    expect(await c('remove_note', { epic: 'report-v3', index: 0 })).toEqual(['Two']);
    await expect(c('remove_note', { epic: 'report-v3', index: 5 })).rejects.toMatch(/invalid input/);
    expect(await c('open_main_html', { epic: 'report-v3' })).toMatch(/epics\/report-v3\/main\.html$/);
  });

  it('send_message checks the composer options, as RunOpts::check does', async () => {
    const x = await c('create_session', { epic: 'kyc-revamp' });
    const send = o => c('send_message', { epic: 'kyc-revamp', session: x.id, text: 'Go', ...o });
    for (const bad of [{ model: 'gpt' }, { mode: 'bypassPermissions' }, { allow: ['--dangerously-skip-permissions'] }, { allow: ['a\nb'] }, { allow: [' '] }]) {
      await expect(send(bad)).rejects.toMatch(/invalid input/);
    }
    // A raw script from an old card is made short, as rules::normalize does.
    const z = await c('create_session', { epic: 'kyc-revamp' });
    expect((await c('send_message', { epic: 'kyc-revamp', session: z.id, text: 'Go', allow: ['Bash(cd /x &&\n git status)'] })).state).toBe('busy');
    await expect(c('open_url', { url: 'file:///etc/passwd' })).rejects.toMatch(/invalid input/);
    expect(await c('open_url', { url: 'https://v2.tauri.app/' })).toBeNull();
    const y = await send({ model: 'haiku', mode: 'plan' });
    expect(y.state).toBe('busy');
    expect(y.run.think).toBe(true);
    vi.advanceTimersByTime(1000 * 5);
    const [cur] = (await c('list_sessions', { epic: 'kyc-revamp' })).filter(z => z.id === x.id);
    const a = cur.msgs.find(m => m.w === 'a');
    expect(a.cards.map(k => k.k)).toEqual(['think', 'todos', 'plan']);
    expect(cur.msgs.some(m => m.w === 'ask'), 'plan mode changes nothing, so no push').toBe(false);
  });

  it('delete and restore a timeline leaf, and tasks', async () => {
    const a = await c('add_milestone', { epic: 'report-v3', title: 'Idea today', date: '2026-12-27', planned: false });
    const before = (await c('get_epic', { id: 'report-v3' })).events;
    const i = before.findIndex(x => x.t === 'Idea today');
    expect(await c('delete_event', { epic: 'report-v3', index: i, event: a })).toEqual(a);
    expect((await c('get_epic', { id: 'report-v3' })).events.some(x => x.t === 'Idea today')).toBe(false);
    await expect(c('delete_event', { epic: 'report-v3', index: 0, event: a })).rejects.toMatch(/not found/);
    await c('restore_event', { epic: 'report-v3', index: i, event: a });
    expect((await c('get_epic', { id: 'report-v3' })).events).toEqual(before);
    await expect(c('restore_event', { epic: 'report-v3', index: 0, event: { ...a, d: '2027-02-30' } })).rejects.toMatch(/invalid input/);
    expect(await c('add_task', { epic: 'report-v3', text: ' Ask  for keys ' })).toEqual([{ t: 'Ask for keys' }]);
    expect(await c('set_task', { epic: 'report-v3', index: 0, done: true })).toEqual([{ t: 'Ask for keys', done: true }]);
    expect(await c('set_task', { epic: 'report-v3', index: 0, done: false })).toEqual([{ t: 'Ask for keys' }]);
    await expect(c('set_task', { epic: 'report-v3', index: 4, done: true })).rejects.toMatch(/invalid input/);
    await expect(c('add_task', { epic: 'report-v3', text: '  ' })).rejects.toMatch(/invalid input/);
    expect(await c('remove_task', { epic: 'report-v3', index: 0 })).toEqual([]);
  });

  it('files', async () => {
    const ups = await c('upload_files', { epic: 'kyc-revamp', paths: ['/tmp/a/notes.md', '/tmp/b/notes.md'] });
    expect(ups.map(u => keys(u))).toEqual([['d', 'n', 'sz'], ['d', 'n', 'sz']]);
    expect(ups.map(u => u.n)).toEqual(['notes.md', 'notes (2).md']);
    let e = await c('get_epic', { id: 'kyc-revamp' });
    expect(e.events.at(-3)).toMatchObject({ k: 'file', t: '2 files uploaded', s: 'Uploaded' });
    const f = await c('make_deliverable', { epic: 'kyc-revamp', name: 'notes.md', purpose: '' });
    expect(keys(f)).toEqual(['d', 'n', 'p', 'sz']);
    expect((await c('set_purpose', { epic: 'kyc-revamp', name: 'notes.md', purpose: 'Why' })).p).toBe('Why');
    expect(await c('open_file', { epic: 'kyc-revamp', kind: 'deliverable', name: 'notes.md' })).toBeNull();
    expect(await c('reveal_file', { epic: 'kyc-revamp', kind: 'upload', name: 'notes (2).md' })).toBeNull();
    const pasted = await c('paste_image', { epic: 'kyc-revamp', ext: 'png', data: 'iVBORw0KGgo=' });
    expect(keys(pasted)).toEqual(['d', 'n', 'sz']);
    await expect(c('paste_image', { epic: 'kyc-revamp', ext: 'svg', data: 'iVBORw0KGgo=' })).rejects.toMatch(/^invalid input/);
    await c('remove_file', { epic: 'kyc-revamp', kind: 'upload', name: pasted.n });
    const pv = await c('read_file', { epic: 'kyc-revamp', kind: 'deliverable', name: 'notes.md' });
    expect(keys(pv)).toEqual(['body', 'cut', 'kind', 'n', 'sz']);
    expect(pv.kind).toBe('text');
    expect(await c('remove_file', { epic: 'kyc-revamp', kind: 'upload', name: 'notes (2).md' })).toBeNull();
    e = await c('get_epic', { id: 'kyc-revamp' });
    expect(e.uploads).toEqual([]);
    expect(e.files[0].n).toBe('notes.md');
    await expect(c('remove_file', { epic: 'kyc-revamp', kind: 'bad', name: 'x' })).rejects.toMatch(/FileKind/);
    await expect(c('upload_files', { epic: 'kyc-revamp', paths: ['../'] })).rejects.toMatch(/invalid input/);
  });

  it('repos and links', async () => {
    const list = await c('list_repos');
    for (const r of list) expect(keys(r)).toEqual(['id', 'path', 'role', 'st']);
    const r = await c('add_repo', { path: '/home/u/src/payments/', role: '' });
    expect(r).toEqual({ id: 'payments', path: '/home/u/src/payments', role: 'Repo', st: 'clean' });
    await expect(c('add_repo', { path: '/x/payments', role: '' })).rejects.toBe('already exists: payments');
    expect(await c('link_repos', { epic: 'report-v3', ids: ['payments', 'admin-web'] })).toEqual(['report-engine', 'payments', 'admin-web']);
    const e = await c('get_epic', { id: 'report-v3' });
    expect(e.events.find(x => x.t === '2 repos linked')).toMatchObject({ k: 'ms', s: 'payments, admin-web' });
    expect(await c('unlink_repo', { epic: 'report-v3', id: 'payments' })).toEqual(['report-engine', 'admin-web']);
    expect(await c('remove_repo', { id: 'payments' })).toBeNull();
    const st = await c('epic_repo_status', { epic: 'report-v3' });
    expect(keys(st)).toEqual(['admin-web', 'report-engine']);
    expect(st['report-engine']).toMatchObject({ s: 'merged', n: 41, a: 880, d: 300 });
    expect(await c('open_branch_on_github', { epic: 'report-v3', repo: 'admin-web' })).toBeNull();
  });

  it('sessions: create, rename, mode, delete', async () => {
    const x = await c('create_session', { epic: 'report-v3' });
    expect(isSession(x)).toBe(true);
    expect(x).toMatchObject({ name: 'New session', state: 'idle', mode: 'calm', msgs: [] });
    expect((await c('rename_session', { epic: 'report-v3', session: x.id, name: 'Parser' })).name).toBe('Parser');
    expect((await c('set_session_mode', { epic: 'report-v3', session: x.id, mode: 'term' })).mode).toBe('term');
    await expect(c('set_session_mode', { epic: 'report-v3', session: x.id, mode: 'x' })).rejects.toMatch(/SessionMode/);
    expect(await c('delete_session', { epic: 'report-v3', session: x.id })).toBeNull();
    expect(await c('list_sessions', { epic: 'report-v3' })).toEqual([]);
  });

  it('a run: busy with steps, then needs you with an approval card', async () => {
    const ups = [];
    m.on('agent://update', p => ups.push(p));
    const x = await c('create_session', { epic: 'kyc-revamp' });
    let s = await c('send_message', { epic: 'kyc-revamp', session: x.id, text: 'Add video KYC to the admin panel.' });
    expect(s).toMatchObject({ state: 'busy', name: 'Add video KYC', run: { n: 5 } });
    expect(s.run.steps).toHaveLength(1);
    s = await c('send_message', { epic: 'kyc-revamp', session: x.id, text: 'Then write docs' });
    expect(s.queue).toBe('Then write docs');
    vi.advanceTimersByTime(1000 * 5);
    let [cur] = (await c('list_sessions', { epic: 'kyc-revamp' })).filter(y => y.id === x.id);
    // the first run ended, the queued one started
    expect(cur.msgs.map(mm => mm.w)).toEqual(['u', 'a', 'ask', 'u']);
    expect(cur.msgs[2].done).toBe('no');
    expect(cur.state).toBe('busy');
    vi.advanceTimersByTime(1000 * 5);
    [cur] = (await c('list_sessions', { epic: 'kyc-revamp' })).filter(y => y.id === x.id);
    expect(cur.state).toBe('needs');
    expect(cur.run).toBeUndefined();
    const a = cur.msgs.at(-2);
    expect(keys(a)).toEqual(['cards', 'files', 'steps', 't', 'time', 'w']);
    expect(a.cards.map(k => k.k), '"docs" in the text gives web sources').toEqual(['think', 'todos', 'web']);
    expect(a.cards[1].items.every(t => t.s === 'completed')).toBe(true);
    expect(cur.ctx).toEqual({ used: expect.any(Number), max: 200000 });
    expect(a.steps.every(st => Array.isArray(st) && st.length === 2)).toBe(true);
    expect(a.files.every(f => f.length === 3)).toBe(true);
    const ask = cur.msgs.at(-1);
    expect(ask).toMatchObject({ w: 'ask', prs: [['kyc-service', null, 24, 3]] });
    const done = await c('answer_ask', { epic: 'kyc-revamp', session: x.id, approve: true });
    expect(done.state).toBe('done');
    expect(done.msgs.at(-1).done).toBe('ok');
    expect(done.msgs.at(-1).prs[0][1]).toBeGreaterThan(0);
    const e = await c('get_epic', { id: 'kyc-revamp' });
    expect(e.prs['kyc-service'].s).toBe('open');
    expect(e.events.some(ev => ev.k === 'pr' && /opened$/.test(ev.t) && ev.s.endsWith('→ dev'))).toBe(true);
    expect(e.events.some(ev => ev.k === 'ses'), 'agent sessions are not on the timeline').toBe(false);
    expect(ups.every(u => u.epic === 'kyc-revamp' && u.session === x.id)).toBe(true);
    await expect(c('answer_ask', { epic: 'kyc-revamp', session: x.id, approve: true })).rejects.toMatch(/no open approval/);
  });

  it('stop, deny and push_session', async () => {
    const x = await c('create_session', { epic: 'kyc-revamp' });
    await c('send_message', { epic: 'kyc-revamp', session: x.id, text: 'Go' });
    const st = await c('stop_session', { epic: 'kyc-revamp', session: x.id });
    expect(st).toMatchObject({ state: 'idle' });
    expect(st.msgs.at(-1)).toEqual({ w: 'a', t: 'Stopped. Nothing was pushed.', steps: [], files: [], time: '' });
    vi.advanceTimersByTime(10_000);
    expect((await c('list_sessions', { epic: 'kyc-revamp' })).find(y => y.id === x.id).state).toBe('idle');
    const denied = await c('answer_ask', { epic: 'api-gateway', session: 's1', approve: false });
    expect(denied.msgs.at(-1).done).toBe('no');
    await c('send_message', { epic: 'kyc-revamp', session: x.id, text: 'Again' });
    vi.advanceTimersByTime(10_000);
    const out = await c('push_session', { epic: 'kyc-revamp', session: x.id });
    expect(out.map(keys)).toEqual([['branch', 'n', 'repo', 's', 'url']]);
    expect(out[0]).toMatchObject({ repo: 'kyc-service', s: 'open', branch: `feature/kyc-revamp-${x.id}` });
  });

  it('terminals: data events are base64, exit on close', async () => {
    const got = [];
    m.on('term://data', p => got.push(p));
    m.on('term://exit', p => got.push({ exit: p.termId }));
    const id = await c('term_open', { epic: 'api-gateway', session: 's3', cols: 80, rows: 24 });
    expect(typeof id).toBe('string');
    vi.advanceTimersByTime(1);
    const text = new TextDecoder().decode(Uint8Array.from(atob(got[0].data), ch => ch.charCodeAt(0)));
    expect(text).toContain('claude · API docs');
    expect(text).toContain('Write the API contract');
    await c('term_write', { termId: id, data: 'ls' });
    expect(atob(got.at(-1).data)).toBe('ls');
    expect(await c('term_resize', { termId: id, cols: 100, rows: 30 })).toBeNull();
    expect(await c('term_close', { termId: id })).toBeNull();
    expect(got.at(-1)).toEqual({ exit: id });
    await expect(c('term_write', { termId: id, data: 'x' })).rejects.toMatch(/not found/);
  });

  it('sync', async () => {
    expect(isSync(await c('sync_status'))).toBe(true);
    const s = await c('sync_now');
    expect(isSync(s) && typeof s.last === 'string').toBe(true);
    // connect is refused while a remote exists, as in crates/sync
    await expect(c('connect_github', { private: true })).rejects.toBe('already exists: remote origin');
    m.db.sync = { enabled: false, dirty: 0, ahead: 0, behind: 0 };
    expect(isSync(await c('connect_github', { private: true }))).toBe(true);
  });

  it('the demo run starts at load, as in the mockup', async () => {
    const d = createMock({ demo: true });
    const s2 = (await d.call('list_sessions', { epic: 'api-gateway' })).find(x => x.id === 's2');
    expect(s2.state).toBe('busy');
    expect(s2.run.n).toBe(6);
    d.dispose();
  });
});
