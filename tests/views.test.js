import { describe, it, expect, beforeEach } from 'vitest';
import { home } from '../src/js/views/home.js';
import { overview } from '../src/js/views/overview.js';
import { repos as reposView } from '../src/js/views/repos.js';
import { files as filesView } from '../src/js/views/files.js';
import { arena } from '../src/js/views/arena.js';
import { setRepos } from '../src/js/store.js';
import { summaries, epic, repos } from './fixtures/data.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };

beforeEach(() => setRepos(repos()));

describe('home', () => {
  it('shows one card for each epic, the count and who needs you', () => {
    const d = dom(home({ epics: summaries(), filter: 'all', today: '2026-12-27' }));
    expect(d.querySelector('h1').textContent).toBe('Epics');
    expect(d.querySelector('.phead p').textContent).toBe('3 epics · 1 session needs you');
    const cards = [...d.querySelectorAll('.ecard[data-act=open]')];
    expect(cards.map(c => c.dataset.arg)).toEqual(['api-gateway', 'kyc-revamp', 'report-v3']);
    const first = cards[0];
    expect(first.querySelector('h3').textContent).toBe('API gateway');
    expect(first.querySelector('.badge').textContent).toBe('Active');
    expect(first.querySelector('.nx').textContent).toContain('UAT sign-off');
    expect(first.querySelector('.nx').textContent).toContain('10 Jan');
    expect(first.querySelector('progress').value).toBe(53);
    expect(first.querySelectorAll('.ras .ra')).toHaveLength(3);
    expect(first.querySelector('.ft2').textContent).toContain('1 needs you');
    expect(cards[1].querySelector('.ft2').textContent).toContain('1 session');
    expect(cards[2].querySelector('.badge').dataset.variant).toBe('warning');
    expect(d.querySelector('.ecard.new')).not.toBeNull();
  });

  it('filters by status and marks the pressed filter', () => {
    const d = dom(home({ epics: summaries(), filter: 'paused', today: '2026-12-27' }));
    expect([...d.querySelectorAll('.ecard[data-act=open]')].map(c => c.dataset.arg)).toEqual(['report-v3']);
    expect(d.querySelector('[data-act=filter][aria-pressed=true]').dataset.arg).toBe('paused');
  });

  it('shows busy sessions and no planned milestone', () => {
    const list = summaries();
    list[2].busy = 2;
    list[2].next = null;
    const d = dom(home({ epics: list, filter: 'all', today: '2026-12-27' }));
    const c = d.querySelector('[data-arg=report-v3]');
    expect(c.querySelector('.ft2').textContent).toContain('2 working');
    expect(c.querySelector('.nx').textContent).toBe('No planned milestone');
  });

  it('escapes names', () => {
    const list = summaries();
    list[0].name = '<img src=x onerror=alert(1)>';
    const d = dom(home({ epics: list, filter: 'all', today: '2026-12-27' }));
    expect(d.querySelector('img')).toBeNull();
    expect(d.querySelector('h3').textContent).toBe('<img src=x onerror=alert(1)>');
  });

  it('shows the footer text', () => {
    const d = dom(home({ epics: [], filter: 'all', today: '2026-12-27', foot: 'Browser · sample data' }));
    expect(d.querySelector('.foot').textContent).toContain('Browser · sample data');
    expect(d.querySelector('.phead p').textContent).toBe('0 epics');
  });
});

describe('overview', () => {
  it('shows the header, the stats and the notes', () => {
    const d = dom(overview(epic('api-gateway'), { today: '2026-12-27' }));
    expect(d.querySelector('h1').textContent).toBe('API gatewayActive');
    expect(d.querySelector('.meta').textContent).toContain('Started 18 Nov');
    expect(d.querySelector('.meta').textContent).toContain('Target 30 Jan');
    const v = [...d.querySelectorAll('.stat .v')].map(x => x.textContent);
    expect(v).toEqual(['53%', '3next · 10 Jan', '1', '31 needs you']);
    expect([...d.querySelectorAll('.notes li')].map(x => x.textContent)).toHaveLength(3);
    expect(d.querySelector('#noteIn')).not.toBeNull();
  });

  const order = d => [...d.querySelector('.tl').children].map(x => x.querySelector('b')?.textContent || x.textContent.trim());

  it('shows milestones first, in date order with start, today and target', () => {
    const d = dom(overview(epic('api-gateway'), { today: '2026-12-27' }));
    expect(d.querySelector('[data-act=tl][aria-pressed=true]').dataset.arg).toBe('ms');
    expect(order(d)).toEqual(['Start', 'Design approved', 'Today · 27 Dec', 'UAT sign-off', 'Production on Vercel', 'Target']);
    expect(d.querySelectorAll('.ev.fut')).toHaveLength(2);
    expect(d.querySelector('.ev .evc span').textContent).toBe('Routes, auth and limits · 26 Nov');
    expect(d.querySelector('.ev.fut .evc span').textContent, 'no Planned or Done label').toBe('10 Jan');
    expect(d.querySelector('.ev .done'), 'no Mark done').toBeNull();
    expect(d.querySelectorAll('.ev [data-act=evDel]')).toHaveLength(3);
  });

  it('All shows every kind, but no agent sessions', () => {
    const e = epic('api-gateway');
    e.events.push({ d: '2026-12-15', k: 'ses', t: 'Key rotation', s: 'Agent session' });
    const d = dom(overview(e, { today: '2026-12-27', tl: null }));
    expect(d.querySelectorAll('.ev')).toHaveLength(8);
    expect(d.textContent).not.toContain('Key rotation');
    expect([...d.querySelectorAll('[data-act=tl]')].map(b => b.textContent)).toEqual(['All', 'Milestones', 'PRs', 'Files', 'Manual']);
  });

  it('puts a leaf for today before a later leaf, and keeps same-day leaves in their order', () => {
    const e = epic('api-gateway');
    e.events.push({ d: '2026-12-30', k: 'ms', t: 'Planned for the 30th' });
    e.events.push({ d: '2026-12-26', k: 'ms', t: 'First today' }, { d: '2026-12-26', k: 'ms', t: 'Second today' });
    e.events.sort((a, b) => a.d.localeCompare(b.d));
    const d = dom(overview(e, { today: '2026-12-26' }));
    const o = order(d);
    expect(o.slice(1, 6)).toEqual(['Design approved', 'Today · 26 Dec', 'First today', 'Second today', 'Planned for the 30th']);
  });

  it('puts a leaf after the target below Target, and one before the start above Start', () => {
    const e = epic('api-gateway');
    e.events.push({ d: '2027-03-01', k: 'ms', t: 'After target' }, { d: '2026-11-01', k: 'ms', t: 'Before start' });
    e.events.sort((a, b) => a.d.localeCompare(b.d));
    const o = order(dom(overview(e, { today: '2026-12-27' })));
    expect(o[0]).toBe('Before start');
    expect(o[1]).toBe('Start');
    expect(o.slice(-2)).toEqual(['Target', 'After target']);
  });

  it('marks the fresh leaf, and shows a message when a filter is empty', () => {
    const e = epic('api-gateway');
    const d = dom(overview(e, { today: '2026-12-27', tl: 'pr', fresh: '2026-12-19|pr|PR #57 opened' }));
    expect(d.querySelector('.ev.fresh b').textContent).toBe('PR #57 opened');
    expect(d.querySelector('#tlFresh')).not.toBeNull();
    e.events = e.events.filter(x => x.k !== 'ms');
    expect(dom(overview(e, { today: '2026-12-27' })).querySelector('.tnone').textContent).toMatch(/No milestones yet/);
  });

  it('shows the add form with today as the date', () => {
    const d = dom(overview(epic('api-gateway'), { today: '2026-12-27', madd: true }));
    expect(d.querySelector('#mAdd #mD').value).toBe('2026-12-27');
    expect(d.querySelector('#mAdd #mT').required).toBe(true);
    expect(dom(overview(epic('api-gateway'), { today: '2026-12-27' })).querySelector('#mAdd')).toBeNull();
  });

  it('escapes the text of a leaf and of a task', () => {
    const e = epic('api-gateway');
    e.events.push({ d: '2026-12-27', k: 'ms', t: '<img src=x>' });
    e.tasks = [{ t: '<b>x</b>' }];
    const d = dom(overview(e, { today: '2026-12-27' }));
    expect(d.querySelector('.tl img')).toBeNull();
    expect(d.querySelector('.task b')).toBeNull();
  });

  it('lists open tasks, folds done tasks, and has an input', () => {
    const e = epic('api-gateway');
    e.tasks = [{ t: 'Ask for keys' }, { t: 'Shared the contract', done: true }, { t: 'Book the room' }];
    const d = dom(overview(e, { today: '2026-12-27' }));
    const open = [...d.querySelectorAll('.tasks > .task span')].map(x => x.textContent);
    expect(open).toEqual(['Ask for keys', 'Book the room']);
    expect(d.querySelector('.tasks details summary').textContent).toBe('1 done');
    expect(d.querySelector('.tasks details [data-task="1"]').checked).toBe(true);
    expect(d.querySelector('.shead .faint').textContent).toBe('2 open');
    expect(d.querySelector('#taskIn')).not.toBeNull();
    e.tasks = [];
    expect(dom(overview(e, { today: '2026-12-27' })).querySelector('.tasks details')).toBeNull();
  });
});

describe('repos, files and arena', () => {
  it('repos: branch, diff and PR badge per linked repo', () => {
    const d = dom(reposView(epic('api-gateway'), { home: '~/.icm' }));
    const rows = [...d.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(3);
    expect(rows[0].querySelector('code').textContent).toBe('feature/api-gateway');
    expect(rows[0].querySelector('.badge').textContent).toBe('#139 merged');
    expect(rows[1].querySelector('.badge').textContent).toBe('No PR');
    expect(rows[2].querySelector('.diff').textContent).toBe('+120 −61');
    expect(d.textContent).toContain('~/.icm/worktrees/api-gateway/');
  });

  it('repos: empty state', () => {
    const e = epic('report-v3');
    e.repos = [];
    expect(dom(reposView(e, { home: '~/.icm' })).querySelector('.empty').textContent).toBe('No repos linked yet');
  });

  it('files: deliverables, uploads and the purpose input', () => {
    const e = epic('api-gateway');
    e.files[1].p = '';
    const d = dom(filesView(e));
    expect(d.querySelectorAll('.list')[0].querySelectorAll('.li')).toHaveLength(4);
    expect(d.querySelector('#pur1')).not.toBeNull();
    expect(d.querySelectorAll('[data-act=mkDel]')).toHaveLength(2);
    expect(d.querySelector('.ft').textContent).toBe('PPT');
    expect(d.querySelector('.sz').textContent).toBe('4.2 MB');
  });

  it('arena: each repo with path, users and status', () => {
    const d = dom(arena({ repos: repos(), epics: summaries() }));
    const rows = [...d.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(5);
    expect(rows[1].querySelectorAll('.badge')).toHaveLength(2);
    expect(rows[2].textContent).toContain('2 changes');
    expect(rows[4].textContent).toContain('—');
    expect(d.querySelector('#aDrop')).not.toBeNull();
  });
});
