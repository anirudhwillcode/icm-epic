import { describe, it, expect, beforeEach, vi } from 'vitest';
import { toast, onToastGo } from '../src/js/ui/toast.js';
import { openMenu, closeMenu, menuClick, menuKey, menuOpen, menuOwner } from '../src/js/ui/menu.js';
import { newEpicDlg, linkDlg, repoDlg, milestoneDlg } from '../src/js/ui/dialogs.js';
import { setRepos } from '../src/js/store.js';
import { repos } from './fixtures/data.js';
import { loadBody } from './dom.js';

beforeEach(() => { loadBody(); setRepos(repos()); });

describe('toast', () => {
  it('shows title and text, then goes away', () => {
    vi.useFakeTimers();
    const el = toast('Saved', 'notes.md', 'success');
    expect(el.textContent).toBe('Savednotes.md');
    expect(el.dataset.variant).toBe('success');
    vi.advanceTimersByTime(3800 + 220);
    expect(document.querySelectorAll('.toast')).toHaveLength(0);
    vi.useRealTimers();
  });

  it('an epic toast opens the epic', () => {
    const go = vi.fn();
    onToastGo(go);
    const el = toast('Run · API gateway', 'Finished', 'success', 'api-gateway');
    expect(el.querySelector('.eic')).not.toBeNull();
    el.click();
    expect(go).toHaveBeenCalledWith('api-gateway');
    expect(el.isConnected).toBe(false);
  });

  it('escapes text', () => {
    expect(toast('<b>x</b>').querySelector('b b')).toBeNull();
  });
});

describe('menu', () => {
  it('opens with items, runs a click, closes', () => {
    const btn = document.createElement('button');
    document.body.append(btn);
    const run = vi.fn();
    openMenu(btn, [{ lbl: 'Head' }, { i: 'plus', t: 'Add', k: 'Ctrl+A', run }, '-', { i: 'x', t: 'Remove', v: 'danger', on: true }]);
    expect(menuOpen()).toBe(true);
    expect(menuOwner()).toBe(btn);
    const m = document.getElementById('menu');
    expect(m.querySelector('.lbl').textContent).toBe('Head');
    expect(m.querySelectorAll('hr')).toHaveLength(1);
    expect(m.querySelector('[data-variant=danger]')).not.toBeNull();
    expect(document.activeElement.textContent).toContain('Add');
    expect(menuClick(m.querySelector('[data-mi="1"]'))).toBe(true);
    expect(run).toHaveBeenCalled();
    expect(menuOpen()).toBe(false);
    expect(menuClick(document.body)).toBe(false);
  });

  it('the same button toggles it; keys move and close', () => {
    const btn = document.createElement('button');
    document.body.append(btn);
    const items = [{ t: 'A' }, { t: 'B' }];
    openMenu(btn, items);
    const ev = k => ({ key: k, preventDefault: vi.fn() });
    expect(menuKey(ev('ArrowDown'))).toBe(true);
    expect(document.activeElement.textContent).toBe('B');
    expect(menuKey(ev('ArrowUp'))).toBe(true);
    expect(document.activeElement.textContent).toBe('A');
    expect(menuKey(ev('x'))).toBe(false);
    expect(menuKey(ev('Escape'))).toBe(true);
    expect(document.activeElement).toBe(btn);
    expect(menuKey(ev('Escape'))).toBe(false);
    openMenu(btn, items);
    openMenu(btn, items);
    expect(menuOpen()).toBe(false);
    closeMenu();
  });
});

describe('dialogs', () => {
  const close = (id, rv) => { const d = document.getElementById(id); d.returnValue = rv; d.close(); };

  it('new epic returns name, end and checked repos', async () => {
    const p = newEpicDlg(repos());
    document.getElementById('nName').value = ' Bureau v2 ';
    document.querySelectorAll('#fNew input[type=checkbox]')[1].checked = true;
    close('dNew', 'ok');
    expect(await p).toEqual({ name: 'Bureau v2', end: null, repos: ['admin-web'] });
  });

  it('cancel or an empty name gives null', async () => {
    let p = newEpicDlg([]);
    close('dNew', 'cancel');
    expect(await p).toBeNull();
    p = newEpicDlg([]);
    close('dNew', 'ok');
    expect(await p).toBeNull();
  });

  it('link repos returns the checked ids', async () => {
    const p = linkDlg(repos().slice(3));
    document.querySelectorAll('#fLink input[type=checkbox]').forEach(c => { c.checked = true; });
    close('dLink', 'ok');
    expect(await p).toEqual(['kyc-service', 'bureau-client']);
    const q = linkDlg([]);
    expect(document.querySelector('#fLink [value=ok]').disabled).toBe(true);
    close('dLink', 'ok');
    expect(await q).toBeNull();
  });

  it('add repo returns path and role; browse fills the path', async () => {
    const browse = vi.fn(async () => '/src/payments');
    const p = repoDlg(browse);
    await document.getElementById('rBrowse').onclick();
    document.getElementById('rRole').value = 'Payments';
    close('dRepo', 'ok');
    expect(await p).toEqual({ path: '/src/payments', role: 'Payments' });
    const q = repoDlg(null);
    expect(document.getElementById('rBrowse')).toBeNull();
    close('dRepo', 'ok');
    expect(await q).toBeNull();
  });

  it('milestone returns title, date and planned', async () => {
    const p = milestoneDlg('2026-12-27');
    document.getElementById('mTitle').value = 'UAT';
    close('dMs', 'ok');
    expect(await p).toEqual({ title: 'UAT', date: '2026-12-27', planned: true });
  });
});
