// Slice 8 in the app shell: the Settings dialog, Sync now and Connect
// GitHub, the theme saved in the config, and native notifications.
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

vi.mock('../src/js/views/term.js', () => ({ mountTerm: vi.fn(), closeTerm: vi.fn(), termOpen: () => false }));
vi.mock('../src/js/ui/notify.js', async orig => ({ ...(await orig()), notify: vi.fn(async () => true) }));

import { start, act, applyTheme, onAgentUpdate } from '../src/js/app.js';
import { setMock, call } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';
import { S, data } from '../src/js/store.js';
import { palList } from '../src/js/ui/palette.js';
import { notify } from '../src/js/ui/notify.js';
import { settingsDlg } from '../src/js/ui/dialogs.js';
import { loadBody } from './dom.js';

const $ = id => document.getElementById(id);
const q = s => document.querySelector(s);
const qa = s => [...document.querySelectorAll(s)];
const toasts = () => qa('.toast b').map(b => b.textContent);
const closeDlg = (id, rv) => { const d = $(id); d.returnValue = rv; d.close(); };
let mock;

beforeEach(() => {
  localStorage.clear();
  location.hash = '';
  loadBody();
  Object.assign(S, { view: 'home', epic: null, tab: 'overview', filter: 'all', tl: null, fresh: null, sl: 'open', cur: {}, renaming: null });
  data.epic = null;
  mock = createMock({ stepMs: 5, now: () => new Date(2026, 11, 27, 10, 21) });
  setMock(mock);
  notify.mockClear();
});
afterEach(() => mock.dispose());

describe('settings', () => {
  it('home has a Settings link in the footer', async () => {
    await start();
    const b = q('.foot [data-act=settings]');
    expect(b).not.toBeNull();
    expect(b.textContent).toContain('Settings');
  });

  it('the palette has Settings and Sync now', () => {
    const c = { epics: [], epic: null, theme: 'system', go: vi.fn(), act: vi.fn(), newEpic: vi.fn(), selectSession: vi.fn(), applyTheme: vi.fn() };
    const l = palList('sett', c);
    expect(l.map(o => o.t)).toEqual(['Settings']);
    l[0].run();
    expect(c.act).toHaveBeenCalledWith('settings');
    expect(palList('sync', c).map(o => o.t)).toEqual(['Sync now']);
  });

  it('opens with the saved values and saves the changes', async () => {
    await start();
    const p = act('settings');
    await vi.waitFor(() => expect($('dSet').open).toBe(true));
    expect($('sRoot').value).toBe('~/ICM');
    expect($('sBranch').value).toBe('feature/{epic}');
    expect($('sSync').textContent).toContain('github.com/you/icm-workspace');
    $('sBase').value = 'main';
    $('sClaude').value = '/usr/local/bin/claude';
    closeDlg('dSet', 'ok');
    await p;
    expect(mock.db.config).toMatchObject({ prBase: 'main', claudeBin: '/usr/local/bin/claude', root: '~/ICM', ghBin: 'gh', theme: 'system' });
    expect(data.config.prBase).toBe('main');
    expect(toasts()).toContain('Settings saved');
  });

  it('cancel saves nothing', async () => {
    await start();
    const p = act('settings');
    await vi.waitFor(() => expect($('dSet').open).toBe(true));
    $('sBase').value = 'main';
    closeDlg('dSet', 'cancel');
    await p;
    expect(mock.db.config.prBase).toBe('dev');
  });

  it('a rejected value shows the error and keeps the old config', async () => {
    await start();
    const p = act('settings');
    await vi.waitFor(() => expect($('dSet').open).toBe(true));
    $('sRoot').value = 'relative/path';
    closeDlg('dSet', 'ok');
    await expect(p).rejects.toMatch(/absolute/);
    expect(mock.db.config.root).toBe('~/ICM');
  });

  it('a new root goes back home and reloads the epics', async () => {
    await start();
    await act('open', 'kyc-revamp');
    const p = act('settings');
    await vi.waitFor(() => expect($('dSet').open).toBe(true));
    $('sRoot').value = '/data/Work';
    closeDlg('dSet', 'ok');
    await p;
    expect(S.view).toBe('home');
    expect(mock.db.config.root).toBe('/data/Work');
  });

  it('connects GitHub from the dialog, then offers Sync now', async () => {
    mock.db.sync = { enabled: false, dirty: 2, ahead: 0, behind: 0 };
    await start();
    const p = act('settings');
    await vi.waitFor(() => expect($('dSet').open).toBe(true));
    expect($('sSync').textContent).toContain('Not on GitHub yet · 2 changes');
    $('sPriv').checked = false;
    q('#sSync [data-act=setConnect]').click();
    await vi.waitFor(() => expect(toasts()).toContain('Connected to GitHub'));
    expect(mock.db.sync).toMatchObject({ enabled: true, remote: 'github.com/you/icm' });
    expect($('dSet').open).toBe(true);
    expect(q('#sSync [data-act=setConnect]')).toBeNull();
    q('#sSync [data-act=setSync]').click();
    await vi.waitFor(() => expect(toasts()).toContain('Synced'));
    expect($('sSync').textContent).toContain('Up to date');
    closeDlg('dSet', 'cancel');
    await p;
  });
});

describe('settingsDlg', () => {
  it('Browse fills the root with the picked folder', async () => {
    const browse = vi.fn(async () => '/data/ICM');
    const cfg = { root: '~/ICM', branchTemplate: 'feature/{epic}', prBase: 'dev', claudeBin: 'claude' };
    const p = settingsDlg(cfg, null, browse);
    $('sBrowse').click();
    await vi.waitFor(() => expect($('sRoot').value).toBe('/data/ICM'));
    closeDlg('dSet', 'ok');
    expect(await p).toEqual({ ...cfg, root: '/data/ICM' });
  });

  it('a cancelled picker keeps the root', async () => {
    const p = settingsDlg({ root: '~/ICM', branchTemplate: 'b', prBase: 'dev', claudeBin: 'claude' }, null, async () => null);
    $('sBrowse').click();
    await new Promise(r => setTimeout(r, 0));
    expect($('sRoot').value).toBe('~/ICM');
    closeDlg('dSet', 'cancel');
    expect(await p).toBeNull();
  });
});

describe('sync now', () => {
  it('without GitHub it commits on this computer and says so', async () => {
    mock.db.sync = { enabled: false, dirty: 3, ahead: 0, behind: 0 };
    await start();
    await act('sync');
    expect(toasts()).toContain('Saved on this computer');
    expect(qa('.toast span').map(s => s.textContent).join(' ')).toContain('Connect GitHub in Settings');
  });

  it('with GitHub it says the remote is up to date', async () => {
    await start();
    await act('sync');
    expect(toasts()).toContain('Synced');
  });

  it('is in the epic menu', async () => {
    await start();
    await act('open', 'kyc-revamp');
    q('[data-act=epicMenu]').click();
    expect(qa('#menu button').map(b => b.textContent)).toContain('Sync now');
  });
});

describe('run end names the right epic', () => {
  it('an epic that is not in the list yet is named by its id, not by the open epic', async () => {
    await start();
    await act('open', 'kyc-revamp');
    const e = await call('create_epic', { name: 'Solo', end: null, repos: [] });
    data.epics = data.epics.filter(s => s.id !== e.id);
    const x = await call('create_session', { epic: e.id });
    await onAgentUpdate({ epic: e.id });
    await call('send_message', { epic: e.id, session: x.id, text: 'Look around' });
    await onAgentUpdate({ epic: e.id });
    await vi.waitFor(async () => {
      data.epics = data.epics.filter(s => s.id !== e.id);
      await onAgentUpdate({ epic: e.id });
      expect(notify).toHaveBeenCalled();
    });
    expect(notify.mock.calls[0][1]).toBe(e.id);
  });
});

describe('theme in the config', () => {
  it('a theme change is saved with set_config', async () => {
    await start();
    applyTheme('dark');
    await vi.waitFor(() => expect(mock.db.config.theme).toBe('dark'));
    expect(localStorage.getItem('icm-theme')).toBe('dark');
  });

  it('the same theme does not save again', async () => {
    await start();
    const spy = vi.spyOn(mock, 'call');
    applyTheme('system');
    await new Promise(r => setTimeout(r, 5));
    expect(spy.mock.calls.filter(c => c[0] === 'set_config')).toHaveLength(0);
  });
});

describe('native notifications', () => {
  beforeEach(async () => { await start(); await act('open', 'kyc-revamp'); });

  it('a run that ends with an approval card notifies "needs you"', async () => {
    await onAgentUpdate({ epic: 'api-gateway' });
    await call('send_message', { epic: 'api-gateway', session: 's2', text: 'Export it' });
    await onAgentUpdate({ epic: 'api-gateway' });
    await vi.waitFor(async () => {
      await onAgentUpdate({ epic: 'api-gateway' });
      expect(notify).toHaveBeenCalled();
    });
    expect(notify).toHaveBeenCalledWith('Report export needs you', 'API gateway: approve or deny the push');
  });

  it('a run that ends without commits notifies "finished"', async () => {
    const e = await call('create_epic', { name: 'Solo', end: null, repos: [] });
    await vi.waitFor(() => expect(data.epics.some(s => s.id === e.id)).toBe(true));
    const x = await call('create_session', { epic: e.id });
    await onAgentUpdate({ epic: e.id });
    await call('send_message', { epic: e.id, session: x.id, text: 'Look around' });
    await onAgentUpdate({ epic: e.id });
    await vi.waitFor(async () => {
      await onAgentUpdate({ epic: e.id });
      expect(notify).toHaveBeenCalled();
    });
    expect(notify.mock.calls[0][0]).toMatch(/ finished$/);
    expect(notify.mock.calls[0][1]).toBe('Solo');
  });
});
