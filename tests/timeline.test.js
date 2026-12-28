// The timeline (add a milestone, delete a leaf, Undo) and Tasks, in the app.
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
import { today, evKey } from '../src/js/util.js';
const key = (el, k) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));
const leaves = () => qa('.tl .ev b').map(b => b.textContent);

describe('overview view', () => {
  beforeEach(() => setRepos(repos()));

  it('has an Add milestone button in the timeline header', () => {
    const d = dom(overview(epic('api-gateway'), { today: '2026-12-27' }));
    const b = d.querySelector('.shead [data-act=addMs]');
    expect(b.textContent).toBe('Add milestone');
    expect(b.dataset.variant).toBe('primary');
  });

  it('escapes a hostile title in the attribute and the text', () => {
    const e = epic('api-gateway');
    e.events.push({ d: '2026-12-27', k: 'ms', t: '"><img src=x onerror=alert(1)>' });
    const d = dom(overview(e, { today: '2026-12-27' }));
    expect(d.querySelector('img')).toBeNull();
    const del = [...d.querySelectorAll('[data-act=evDel]')].find(b => b.getAttribute('aria-label').includes('img'));
    expect(del.getAttribute('aria-label')).toBe('Delete: "><img src=x onerror=alert(1)>');
  });
});

describe('app flows', () => {
  let mock;
  beforeEach(() => {
    localStorage.clear();
    location.hash = '';
    loadBody();
    Object.assign(S, { view: 'home', epic: null, tab: 'overview', filter: 'all', tl: null, fresh: null, sl: 'open', cur: {}, renaming: null, madd: false });
    data.epic = null;
    mock = createMock({ stepMs: 5, now: () => new Date(2026, 11, 27) });
    setMock(mock);
  });
  afterEach(() => mock.dispose());

  it('opens an epic on Milestones, and All shows every kind', async () => {
    await start();
    await act('open', 'api-gateway');
    expect(q('[data-act=tl][aria-pressed=true]').dataset.arg).toBe('ms');
    expect(leaves()).toEqual(['Design approved', 'UAT sign-off', 'Production on Vercel']);
    await act('tl', '');
    expect(qa('.tl .ev')).toHaveLength(8);
    await act('open', 'kyc-revamp');
    expect(S.tl, 'a new epic opens on Milestones again').toBe('ms');
  });

  it('adds a milestone with today as the date, and it goes before a later leaf', async () => {
    await start();
    await act('open', 'api-gateway');
    await act('addMs');
    expect($('mD').value).toBe(today());
    expect(document.activeElement.id).toBe('mT');
    $('mT').value = '  Remembered today  ';
    $('mAdd').requestSubmit();
    await vi.waitFor(() => expect(leaves()).toContain('Remembered today'));
    expect($('mAdd'), 'the form closes').toBeNull();
    const o = leaves();
    expect(o.indexOf('Remembered today')).toBeLessThan(o.indexOf('UAT sign-off'));
    expect(q('.ev.fresh b').textContent).toBe('Remembered today');
    const saved = (await call('get_epic', { id: 'api-gateway' })).events.find(x => x.t === 'Remembered today');
    expect(saved).toMatchObject({ d: today(), k: 'ms' });
  });

  it('adds two leaves on one date in the order they were added', async () => {
    await start();
    await act('open', 'api-gateway');
    for (const t of ['First idea', 'Second idea']) {
      await act('addMs');
      $('mT').value = t;
      $('mD').value = '2027-01-10';
      $('mAdd').requestSubmit();
      await vi.waitFor(() => expect(leaves()).toContain(t));
    }
    expect(leaves().slice(1, 4)).toEqual(['UAT sign-off', 'First idea', 'Second idea']);
  });

  it('does not add an empty milestone, and Cancel or Escape closes the form', async () => {
    await start();
    await act('open', 'api-gateway');
    const n = leaves().length;
    await act('addMs');
    $('mT').value = '   ';
    $('mAdd').requestSubmit();
    await new Promise(r => setTimeout(r, 20));
    expect(leaves()).toHaveLength(n);
    await act('msCancel');
    expect($('mAdd')).toBeNull();
    await act('addMs');
    key($('mT'), 'Escape');
    expect($('mAdd')).toBeNull();
  });

  it('the Add milestone button on the All filter switches to Milestones', async () => {
    await start();
    await act('open', 'api-gateway');
    await act('tl', 'pr');
    await act('addMs');
    expect(S.tl).toBe('ms');
    expect($('mAdd')).not.toBeNull();
  });

  it('deletes a leaf, and Undo puts it back in its place', async () => {
    await start();
    await act('open', 'api-gateway');
    const before = leaves();
    const i = data.epic.events.findIndex(x => x.t === 'UAT sign-off');
    await act('evDel', String(i));
    expect(leaves()).not.toContain('UAT sign-off');
    expect(toasts()).toContain('Deleted');
    expect((await call('get_epic', { id: 'api-gateway' })).events.some(x => x.t === 'UAT sign-off')).toBe(false);
    q('.toast .tact').click();
    await vi.waitFor(() => expect(leaves()).toEqual(before));
    expect(q('.ev.fresh b').textContent).toBe('UAT sign-off');
  });

  it('fails with not found when the leaf is already gone', async () => {
    await start();
    await act('open', 'api-gateway');
    const i = data.epic.events.findIndex(x => x.t === 'UAT sign-off');
    await call('delete_event', { epic: 'api-gateway', index: i, event: data.epic.events[i] });
    await expect(act('evDel', String(i))).rejects.toMatch(/not found/);
  });

  it('adds, checks, unchecks and removes a task', async () => {
    await start();
    await act('open', 'report-v3');
    const inp = $('taskIn');
    inp.value = 'Ask for the keys';
    key(inp, 'Enter');
    await vi.waitFor(() => expect(qa('.tasks .task span').map(x => x.textContent)).toEqual(['Ask for the keys']));
    expect(document.activeElement.id).toBe('taskIn');
    const box = q('[data-task="0"]');
    box.checked = true;
    box.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(q('.tasks details summary')?.textContent).toBe('1 done'));
    expect((await call('get_epic', { id: 'report-v3' })).tasks).toEqual([{ t: 'Ask for the keys', done: true }]);
    const b2 = q('[data-task="0"]');
    b2.checked = false;
    b2.dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(q('.tasks details')).toBeNull());
    await act('rmTask', '0');
    expect(qa('.tasks .task')).toHaveLength(0);
  });
});
