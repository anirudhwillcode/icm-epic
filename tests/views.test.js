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
    expect(v).toEqual(['53%', '1of 3', '1', '31 needs you']);
    expect([...d.querySelectorAll('.notes li')].map(x => x.textContent)).toHaveLength(3);
    expect(d.querySelector('#noteIn')).not.toBeNull();
  });

  it('draws the timeline with start, today and target', () => {
    const d = dom(overview(epic('api-gateway'), { today: '2026-12-27' }));
    const tl = d.querySelector('.tl');
    expect(tl.firstElementChild.textContent).toContain('Start · 18 Nov');
    expect(tl.lastElementChild.textContent).toContain('Target · 30 Jan');
    const kids = [...tl.children].map(x => x.className.split(' ')[0]);
    // 7 done events, today, 2 planned events
    expect(kids).toEqual(['cap', 'ev', 'ev', 'ev', 'ev', 'ev', 'ev', 'ev', 'now', 'ev', 'ev', 'cap']);
    expect(d.querySelector('.now').textContent).toBe('Today · 27 Dec');
    expect(d.querySelectorAll('.ev.plan')).toHaveLength(2);
    expect(d.querySelectorAll('.ev.L').length + d.querySelectorAll('.ev.R').length).toBe(9);
  });

  it('filters the timeline by kind and marks the fresh event', () => {
    const e = epic('api-gateway');
    const d = dom(overview(e, { today: '2026-12-27', tl: 'pr', fresh: '2026-12-19|pr|PR #57 opened' }));
    expect([...d.querySelectorAll('.ev b')].map(x => x.textContent)).toEqual(['PR #139 merged', 'PR #57 opened']);
    expect(d.querySelector('.ev.fresh b').textContent).toBe('PR #57 opened');
    expect(d.querySelector('[data-act=tl][aria-pressed=true]').dataset.arg).toBe('pr');
  });

  it('puts today at the end when all events are past', () => {
    const e = epic('report-v3');
    e.events = e.events.filter(x => !x.plan);
    const d = dom(overview(e, { today: '2026-12-27' }));
    const kids = [...d.querySelector('.tl').children].map(x => x.className.split(' ')[0]);
    expect(kids).toEqual(['cap', 'ev', 'ev', 'now', 'cap']);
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
