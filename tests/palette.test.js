import { describe, it, expect, beforeEach, vi } from 'vitest';
import { palList, initPalette, openPal, togglePal, runPal } from '../src/js/ui/palette.js';
import { summaries, epic } from './fixtures/data.js';
import { loadBody } from './dom.js';

const ctx = (over = {}) => ({
  epics: summaries(), epic: null, theme: 'system',
  go: vi.fn(), act: vi.fn(), newEpic: vi.fn(), selectSession: vi.fn(), applyTheme: vi.fn(), ...over,
});

describe('palList', () => {
  it('on home: epics, actions and themes, no sessions', () => {
    const l = palList('', ctx());
    expect([...new Set(l.map(o => o.g))]).toEqual(['Epics', 'Actions', 'Theme']);
    expect(l.filter(o => o.g === 'Epics').map(o => o.t)).toEqual(['API gateway', 'KYC revamp', 'Report engine v3']);
    expect(l.find(o => o.t === 'API gateway').k).toBe('1 needs you');
    expect(l.some(o => o.t === 'New session')).toBe(false);
    expect(l.find(o => o.t === 'System theme').k).toBe('Current');
  });

  it('in an epic: its sessions and the epic actions', () => {
    const l = palList('', ctx({ epic: epic('api-gateway') }));
    expect(l.filter(o => o.g === 'Sessions').map(o => [o.t, o.k])).toEqual([['Rate limiting', 'Needs you'], ['Report export', 'Ready'], ['API docs', 'Done']]);
    expect(l.some(o => o.t === 'New session')).toBe(true);
    expect(l.some(o => o.t === 'Toggle sessions list')).toBe(true);
  });

  it('filters by a case-insensitive substring', () => {
    expect(palList('  THEME ', ctx()).map(o => o.t)).toEqual(['Light theme', 'Dark theme', 'System theme']);
    expect(palList('kyc', ctx()).map(o => o.t)).toEqual(['KYC revamp']);
    expect(palList('zzz', ctx())).toEqual([]);
  });

  it('items run their action', () => {
    const c = ctx({ epic: epic('api-gateway') });
    const l = palList('', c);
    l.find(o => o.t === 'KYC revamp').run();
    expect(c.go).toHaveBeenCalledWith({ view: 'epic', epic: 'kyc-revamp', tab: 'overview' });
    l.find(o => o.t === 'API docs').run();
    expect(c.selectSession).toHaveBeenCalledWith('s3');
    l.find(o => o.t === 'Dark theme').run();
    expect(c.applyTheme).toHaveBeenCalledWith('dark');
    l.find(o => o.t === 'Open agent').run();
    expect(c.act).toHaveBeenCalledWith('tab', 'agent');
    l.find(o => o.t === 'Sync now').run();
    expect(c.act).toHaveBeenCalledWith('sync');
    l.find(o => o.t === 'Open repo arena').run();
    expect(c.go).toHaveBeenCalledWith({ view: 'arena' });
  });
});

describe('palette UI', () => {
  let c;
  beforeEach(() => { loadBody(); c = ctx(); initPalette(() => c); });

  it('opens, groups, moves with arrows and runs with Enter', () => {
    openPal();
    const pal = document.getElementById('pal'), q = document.getElementById('palq');
    expect(pal.open).toBe(true);
    expect([...document.querySelectorAll('#pall .lbl')].map(x => x.textContent)).toEqual(['Epics', 'Actions', 'Theme']);
    q.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown' }));
    expect(document.querySelector('#pall [aria-selected=true]').textContent).toContain('KYC revamp');
    q.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp' }));
    q.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp' }));
    expect(document.querySelector('#pall [aria-selected=true]').textContent).toContain('System theme');
    q.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    expect(pal.open).toBe(false);
    expect(c.applyTheme).toHaveBeenCalledWith('system');
  });

  it('typing filters; no results; click runs', () => {
    openPal();
    const q = document.getElementById('palq');
    q.value = 'nothing here';
    q.dispatchEvent(new Event('input'));
    expect(document.getElementById('pall').textContent).toBe('No results');
    runPal(0);
    q.value = 'report';
    q.dispatchEvent(new Event('input'));
    document.querySelector('#pall [data-pi="0"]').click();
    expect(c.go).toHaveBeenCalledWith({ view: 'epic', epic: 'report-v3', tab: 'overview' });
  });

  it('toggles', () => {
    togglePal();
    expect(document.getElementById('pal').open).toBe(true);
    togglePal();
    expect(document.getElementById('pal').open).toBe(false);
  });
});

describe('update entry', () => {
  it('shows "Check for updates" only in the desktop app', async () => {
    const { palList } = await import('../src/js/ui/palette.js');
    const base = { epics: [], epic: null, theme: 'light', go() {}, act() {}, newEpic() {}, selectSession() {}, applyTheme() {} };
    expect(palList('updates', base)).toHaveLength(0);
    const act = vi.fn();
    const [o] = palList('updates', { ...base, canUpdate: true, act });
    expect(o.t).toBe('Check for updates');
    o.run();
    expect(act).toHaveBeenCalledWith('update');
  });
});
