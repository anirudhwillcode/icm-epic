// Slice 2: milestones, notes and main.html in the overview and the app.
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

vi.mock('../src/js/views/term.js', () => ({ mountTerm: vi.fn(), closeTerm: vi.fn(), termOpen: () => false }));

import { start, act } from '../src/js/app.js';
import { setMock, call } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';
import { S, data } from '../src/js/store.js';
import { overview } from '../src/js/views/overview.js';
import { setRepos } from '../src/js/store.js';
import { epic, repos } from './fixtures/data.js';
import { loadBody } from './dom.js';

const $ = id => document.getElementById(id);
const q = s => document.querySelector(s);
const qa = s => [...document.querySelectorAll(s)];
const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };
const toasts = () => qa('.toast b').map(b => b.textContent);
const closeDlg = (id, rv) => { const d = $(id); d.returnValue = rv; d.close(); };

describe('overview view', () => {
  beforeEach(() => setRepos(repos()));

  it('has a small + Milestone button in the timeline header', () => {
    const d = dom(overview(epic('report-v3'), { today: '2026-12-27' }));
    const b = d.querySelector('.shead [data-act=addMs]');
    expect(b).not.toBeNull();
    expect(b.dataset.size).toBe('sm');
    expect(b.textContent).toContain('Milestone');
  });

  it('puts Mark done on each planned milestone only', () => {
    const e = epic('report-v3');
    const d = dom(overview(e, { today: '2026-12-27' }));
    const planned = e.events.filter(x => x.k === 'ms' && x.plan);
    const btns = [...d.querySelectorAll('[data-act=doneMs]')];
    expect(planned.length).toBeGreaterThan(0);
    expect(btns.map(b => b.dataset.arg)).toEqual(planned.map(x => x.t));
    for (const b of btns) {
      expect(b.closest('.ev').classList.contains('plan')).toBe(true);
      expect(b.textContent).toContain('Mark done');
    }
    expect(d.querySelectorAll('.ev:not(.plan) [data-act=doneMs]')).toHaveLength(0);
  });

  it('shows no Mark done on a planned pr/file event', () => {
    const e = epic('report-v3');
    e.events = [{ d: '2027-01-01', k: 'pr', t: 'PR later', plan: true }];
    expect(dom(overview(e, { today: '2026-12-27' })).querySelectorAll('[data-act=doneMs]')).toHaveLength(0);
  });

  it('escapes a hostile milestone title in the attribute and the text', () => {
    const e = epic('report-v3');
    e.events = [{ d: '2027-01-01', k: 'ms', t: '"><img src=x onerror=1>', s: 'Planned', plan: true }];
    const d = dom(overview(e, { today: '2026-12-27' }));
    expect(d.querySelector('img')).toBeNull();
    expect(d.querySelector('[data-act=doneMs]').dataset.arg).toBe('"><img src=x onerror=1>');
  });

  it('has a remove button on each note, numbered from 0', () => {
    const e = epic('report-v3');
    e.notes = ['One', '<b>Two</b>'];
    const d = dom(overview(e, { today: '2026-12-27' }));
    const rm = [...d.querySelectorAll('.notes [data-act=rmNote]')];
    expect(rm.map(b => b.dataset.arg)).toEqual(['0', '1']);
    expect(rm[0].getAttribute('aria-label')).toMatch(/Remove note/);
    expect(d.querySelector('.notes li b')).toBeNull();
    expect(d.querySelectorAll('.notes li')).toHaveLength(2);
  });

  it('shows no remove button without notes', () => {
    const e = epic('report-v3');
    e.notes = [];
    expect(dom(overview(e, { today: '2026-12-27' })).querySelectorAll('[data-act=rmNote]')).toHaveLength(0);
  });
});

describe('app flows', () => {
  let mock;
  beforeEach(() => {
    localStorage.clear();
    location.hash = '';
    loadBody();
    Object.assign(S, { view: 'home', epic: null, tab: 'overview', filter: 'all', tl: null, fresh: null, sl: 'open', cur: {}, renaming: null });
    data.epic = null;
    mock = createMock({ stepMs: 5, now: () => new Date(2026, 11, 27) });
    setMock(mock);
  });
  afterEach(() => mock.dispose());

  it('adds a milestone with the + Milestone button', async () => {
    await start();
    await act('open', 'report-v3');
    const p = act('addMs');
    $('mTitle').value = 'Bank parser';
    $('mDate').value = '2027-01-05';
    $('mPlan').checked = true;
    closeDlg('dMs', 'ok');
    await p;
    await vi.waitFor(() => expect(qa('.ev b').map(b => b.textContent)).toContain('Bank parser'));
    expect(toasts()).toContain('Milestone added');
    const ev = qa('.ev').find(x => x.textContent.includes('Bank parser'));
    expect(ev.classList.contains('plan')).toBe(true);
  });

  it('adds a done milestone when Planned is unticked', async () => {
    await start();
    await act('open', 'report-v3');
    const p = act('addMs');
    $('mTitle').value = 'Kickoff';
    $('mDate').value = '2026-12-02';
    $('mPlan').checked = false;
    closeDlg('dMs', 'ok');
    await p;
    await vi.waitFor(() => expect(qa('.ev b').map(b => b.textContent)).toContain('Kickoff'));
    const ev = qa('.ev').find(x => x.textContent.includes('Kickoff'));
    expect(ev.classList.contains('plan')).toBe(false);
  });

  it('does nothing when the dialog is cancelled', async () => {
    await start();
    await act('open', 'report-v3');
    const n = qa('.ev').length;
    const p = act('addMs');
    closeDlg('dMs', 'cancel');
    await p;
    expect(qa('.ev')).toHaveLength(n);
    expect(toasts()).not.toContain('Milestone added');
  });

  it('marks a planned milestone done', async () => {
    await start();
    await act('open', 'report-v3');
    const title = data.epic.events.find(x => x.k === 'ms' && x.plan).t;
    const before = qa('[data-act=doneMs]').length;
    await act('doneMs', title);
    await vi.waitFor(() => expect(qa('[data-act=doneMs]')).toHaveLength(before - 1));
    expect(toasts()).toContain('Milestone done');
    const done = data.epic.events.find(x => x.t === title);
    expect(done.plan).toBeFalsy();
    expect(done.d).toBe('2026-12-27');
  });

  it('shows an error toast when the milestone is gone', async () => {
    await start();
    await act('open', 'report-v3');
    await expect(act('doneMs', 'No such milestone')).rejects.toBeDefined();
  });

  it('removes a note and keeps the others', async () => {
    await start();
    await act('open', 'report-v3');
    await call('add_note', { epic: 'report-v3', text: 'Keep me' });
    await call('add_note', { epic: 'report-v3', text: 'Drop me' });
    await act('open', 'report-v3');
    const i = qa('.notes li').findIndex(li => li.textContent.includes('Drop me'));
    await act('rmNote', String(i));
    await vi.waitFor(() => expect(qa('.notes li').map(l => l.textContent.trim())).not.toContain('Drop me'));
    expect(qa('.notes li').some(l => l.textContent.includes('Keep me'))).toBe(true);
    expect(toasts()).toContain('Note removed');
  });
});

describe('mock matches the Rust crate', () => {
  let m;
  beforeEach(() => { m = createMock({ now: () => new Date(2026, 11, 27) }); });
  afterEach(() => m.dispose());
  const c = (cmd, a) => m.call(cmd, a);

  it('add_milestone cleans the title like the Rust crate', async () => {
    const ev = await c('add_milestone', { epic: 'report-v3', title: '  Two \n words ', date: '2027-01-05', planned: true });
    expect(ev.t).toBe('Two words');
  });

  it('add_milestone rejects a title that is too long and a fake date', async () => {
    await expect(c('add_milestone', { epic: 'report-v3', title: 'x'.repeat(201), date: '2027-01-05', planned: true })).rejects.toMatch(/invalid input/);
    await expect(c('add_milestone', { epic: 'report-v3', title: 'X', date: '2027-02-30', planned: true })).rejects.toMatch(/invalid input/);
  });

  it('add_note joins inner whitespace', async () => {
    const n = await c('add_note', { epic: 'report-v3', text: ' a\n b ' });
    expect(n[n.length - 1]).toBe('a b');
  });

  it('a done milestone has no plan key', async () => {
    const ev = await c('add_milestone', { epic: 'report-v3', title: 'K', date: '2026-12-02', planned: false });
    expect('plan' in ev).toBe(false);
  });
});
