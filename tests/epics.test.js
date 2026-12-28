// Slice 1: the epics mock follows the Rust core (icm_core::epics), and the
// home and overview views render the exact JSON that the Rust core returns.
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { createMock } from '../src/js/mock/index.js';
import { home } from '../src/js/views/home.js';
import { overview } from '../src/js/views/overview.js';
import { setRepos } from '../src/js/store.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };
let m;
const c = (cmd, args) => m.call(cmd, args);

beforeEach(() => { m = createMock({ now: () => new Date(2026, 11, 27) }); });
afterEach(() => m.dispose());

describe('create_epic (mock) matches the Rust core', () => {
  it('writes a start event and a planned target event', async () => {
    const e = await c('create_epic', { name: 'Bureau pull', end: null, repos: [] });
    expect(e.events).toEqual([
      { d: '2026-12-27', k: 'ms', t: 'Epic started', s: 'Started' },
      { d: '2027-02-10', k: 'ms', t: 'Target date', s: 'Planned', plan: true },
    ]);
    expect(e.prs).toEqual({});
    expect(e.notes).toEqual([]);
  });

  it('numbers taken slugs -2, -3', async () => {
    const ids = [];
    for (let i = 0; i < 3; i++) ids.push((await c('create_epic', { name: 'Same!', end: null, repos: [] })).id);
    expect(ids).toEqual(['same', 'same-2', 'same-3']);
  });

  it('makes a slug that cannot leave epics/', async () => {
    expect((await c('create_epic', { name: '../../etc', end: null, repos: [] })).id).toBe('etc');
    expect((await c('create_epic', { name: '日本', end: null, repos: [] })).id).toBe('epic');
  });

  it('checks the end date and the name', async () => {
    await expect(c('create_epic', { name: 'X', end: '31/12/2026', repos: [] })).rejects.toMatch(/invalid input: bad end date/);
    await expect(c('create_epic', { name: 'X', end: '2026-12-01', repos: [] })).rejects.toBe('invalid input: end is before start');
    await expect(c('create_epic', { name: 'n'.repeat(201), end: null, repos: [] })).rejects.toMatch(/invalid input: name/);
  });

  it('cleans the name and drops repeated repos', async () => {
    const e = await c('create_epic', { name: '  Pay\nouts ', end: '2027-01-31', repos: ['admin-web', 'admin-web'] });
    expect(e).toMatchObject({ name: 'Pay outs', end: '2027-01-31', repos: ['admin-web'] });
  });

  it('sends workspace://changed with the new id', async () => {
    const got = [];
    m.on('workspace://changed', p => got.push(p));
    await c('create_epic', { name: 'Ping', end: null, repos: [] });
    expect(got).toEqual([{ epic: 'ping' }]);
  });

  it('a new epic is first on home, with its target as the next milestone', async () => {
    await c('create_epic', { name: 'Newest', end: null, repos: [] });
    const [s] = await c('list_epics');
    expect(s).toMatchObject({ id: 'newest', next: { t: 'Target date', d: '2027-02-10' }, sessions: 0, needs: 0, busy: 0 });
  });
});

// The JSON of a fresh epic, as `icm_core::epics` returns it (empty `s` and
// false `plan` are left out; `prs` is empty until gitops fills it).
const RUST_SUMMARY = {
  id: 'api-gateway', name: 'API: gateway', status: 'active', start: '2026-12-27', end: '2027-02-10',
  repos: ['admin-web'], next: { t: 'Target date', d: '2027-02-10' }, sessions: 0, needs: 0, busy: 0,
};
const RUST_EPIC = {
  id: 'api-gateway', name: 'API: gateway', status: 'active', start: '2026-12-27', end: '2027-02-10',
  repos: ['admin-web'], notes: [],
  events: [
    { d: '2026-12-27', k: 'ms', t: 'Epic started', s: 'Started' },
    { d: '2027-01-02', k: 'man', t: 'Hand edit' },
    { d: '2027-02-10', k: 'ms', t: 'Target date', s: 'Planned', plan: true },
  ],
  files: [], uploads: [], prs: {}, sessions: [],
};

describe('views over the Rust shapes', () => {
  beforeEach(() => setRepos([{ id: 'admin-web', path: '/r/admin-web', role: 'Admin panel', st: 'clean' }]));

  it('home shows a fresh epic card', () => {
    const d = dom(home({ epics: [RUST_SUMMARY], filter: 'all', today: '2026-12-27' }));
    expect(d.querySelector('.phead p').textContent).toBe('1 epic');
    const card = d.querySelector('.ecard[data-act=open]');
    expect(card.dataset.arg).toBe('api-gateway');
    expect(card.querySelector('h3').textContent).toBe('API: gateway');
    expect(card.querySelector('.nx').textContent).toContain('Target date');
    expect(card.querySelector('progress').value).toBe(2);
    expect(card.querySelector('.ft2').textContent).toContain('0 sessions');
  });

  it('home with no epics still offers New epic', () => {
    const d = dom(home({ epics: [], filter: 'all', today: '2026-12-27' }));
    expect(d.querySelector('.phead p').textContent).toBe('0 epics');
    expect(d.querySelectorAll('[data-act=newEpic]').length).toBe(2);
  });

  it('overview shows the timeline, an empty notes list and no PRs', () => {
    const d = dom(overview(RUST_EPIC, { today: '2026-12-28' }));
    expect(d.querySelector('h1').textContent).toContain('API: gateway');
    const evs = [...d.querySelectorAll('.ev b')].map(b => b.textContent);
    expect(evs, 'milestones first').toEqual(['Epic started', 'Target date']);
    expect(d.querySelector('.ev.fut b').textContent).toBe('Target date');
    expect(d.querySelector('.ev:not(.fut) .evc span').textContent).toBe('Started · 27 Dec');
    expect(d.querySelector('.ev.fut .evc span').textContent, 'no Planned label').toBe('10 Feb');
    const all = dom(overview(RUST_EPIC, { today: '2026-12-28', tl: null }));
    expect(all.querySelectorAll('.ev')[1].querySelector('.evc span').textContent).toBe('2 Jan');
    const stats = [...d.querySelectorAll('.stat .v')].map(v => v.textContent);
    expect(stats).toEqual(['2%', '2next · 10 Feb', '0', '0']);
    expect(d.querySelector('ul.notes')).toBeNull();
    expect(d.querySelector('#noteIn')).not.toBeNull();
  });
});
