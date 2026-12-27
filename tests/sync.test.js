// Slice 8: the sync mock follows the Rust rules (crates/sync), and the
// pure settings view renders the config and the sync state.
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { createMock } from '../src/js/mock/index.js';
import { seed } from '../src/js/mock/seed.js';
import { settingsBody, syncPart, syncLine, readSettings } from '../src/js/views/settings.js';

const NOW = new Date(2026, 11, 27, 10, 21);
let m;
const c = (cmd, a) => m.call(cmd, a);
const fresh = over => {
  const d = seed();
  Object.assign(d.sync, over);
  m = createMock({ data: d, now: () => NOW });
};
afterEach(() => m?.dispose());

describe('mock sync', () => {
  beforeEach(() => fresh({ enabled: false, remote: undefined }));

  it('a sync without GitHub commits on this computer only', async () => {
    m.db.sync.dirty = 4;
    const s = await c('sync_now');
    expect(s).toMatchObject({ enabled: false, dirty: 0, ahead: 0 });
    expect(s.last).toBeUndefined();
  });

  it('connect_github makes the remote from the root folder and pushes', async () => {
    m.db.sync.dirty = 2;
    const s = await c('connect_github', { private: true });
    expect(s).toMatchObject({ enabled: true, remote: 'github.com/you/icm', dirty: 0, ahead: 0, behind: 0 });
    expect(s.last).toBe(NOW.toISOString());
  });

  it('connect_github is refused when a remote exists', async () => {
    await c('connect_github', { private: false });
    await expect(c('connect_github', { private: true })).rejects.toBe('already exists: remote origin');
  });

  it('a sync with GitHub pushes and sets last', async () => {
    await c('connect_github', { private: true });
    m.db.sync.ahead = 2;
    m.db.sync.behind = 1;
    const s = await c('sync_now');
    expect(s).toMatchObject({ enabled: true, dirty: 0, ahead: 0, behind: 0, last: NOW.toISOString() });
  });

  it('each change in an epic counts as a dirty file', async () => {
    await c('add_note', { epic: 'kyc-revamp', text: 'x' });
    await c('add_note', { epic: 'kyc-revamp', text: 'y' });
    expect((await c('sync_status')).dirty).toBe(2);
  });

  it('returns copies', async () => {
    const s = await c('sync_status');
    s.dirty = 99;
    expect((await c('sync_status')).dirty).toBe(0);
  });
});

describe('mock set_config follows the Rust checks', () => {
  beforeEach(() => fresh());
  const cfg = async over => ({ ...(await c('get_config')), ...over });

  it.each([
    [{ root: '' }, 'root'],
    [{ root: 'rel/dir' }, 'absolute'],
    [{ theme: 'neon' }, 'theme'],
    [{ branchTemplate: ' ' }, 'branchTemplate'],
    [{ prBase: '' }, 'prBase'],
    [{ claudeBin: '' }, 'claudeBin'],
  ])('rejects %j', async (over, word) => {
    const err = await c('set_config', { config: await cfg(over) }).catch(e => e);
    expect(String(err)).toMatch(/^invalid input: /);
    expect(String(err)).toContain(word);
  });

  it('trims, keeps home and accepts ~ and absolute roots', async () => {
    const out = await c('set_config', { config: await cfg({ root: '/data/ICM', branchTemplate: ' icm/{epic} ', prBase: ' main ', home: '/x' }) });
    expect(out).toMatchObject({ root: '/data/ICM', branchTemplate: 'icm/{epic}', prBase: 'main', home: '~/.icm' });
    expect((await c('set_config', { config: await cfg({ root: '~/W' }) })).root).toBe('~/W');
  });
});

describe('settings view', () => {
  const config = () => ({ ...seed().config, root: '/home/u/ICM', branchTemplate: 'feature/{epic}' });

  it('shows each setting with its value, escaped', () => {
    document.body.innerHTML = `<form>${settingsBody({ ...config(), claudeBin: '/opt/"c"<b>' }, null)}</form>`;
    expect(document.getElementById('sRoot').value).toBe('/home/u/ICM');
    expect(document.getElementById('sBranch').value).toBe('feature/{epic}');
    expect(document.getElementById('sBase').value).toBe('dev');
    expect(document.getElementById('sClaude').value).toBe('/opt/"c"<b>');
    expect(document.querySelector('b')).toBeNull();
    expect(document.getElementById('sBrowse')).toBeNull();
    expect(document.body.textContent).toContain('{session}');
  });

  it('has a Browse button only when a folder picker exists', () => {
    document.body.innerHTML = settingsBody(config(), null, { browse: true });
    expect(document.getElementById('sBrowse')).not.toBeNull();
  });

  it('readSettings trims the values and needs every field', () => {
    document.body.innerHTML = settingsBody(config(), null);
    document.getElementById('sBase').value = '  main ';
    expect(readSettings()).toEqual({ root: '/home/u/ICM', branchTemplate: 'feature/{epic}', prBase: 'main', claudeBin: 'claude' });
    document.getElementById('sClaude').value = ' ';
    expect(readSettings()).toBeNull();
  });

  it('syncLine says where the workspace stands', () => {
    expect(syncLine(null, NOW)).toBe('Sync status unknown');
    expect(syncLine({ enabled: false, dirty: 0, ahead: 0, behind: 0 }, NOW)).toBe('Not on GitHub yet');
    expect(syncLine({ enabled: false, dirty: 3, ahead: 0, behind: 0 }, NOW)).toBe('Not on GitHub yet · 3 changes');
    expect(syncLine({ enabled: true, remote: 'github.com/you/icm', dirty: 0, ahead: 0, behind: 0 }, NOW)).toBe('github.com/you/icm · Up to date');
    expect(syncLine({ enabled: true, remote: 'github.com/you/icm', dirty: 1, ahead: 2, behind: 1, last: new Date(2026, 11, 27, 9, 5).toISOString() }, NOW))
      .toBe('github.com/you/icm · 1 change · 2 to push · 1 to pull · Synced 09:05');
    expect(syncLine({ enabled: true, remote: 'r', dirty: 0, ahead: 0, behind: 0, last: new Date(2026, 11, 20, 9, 5).toISOString() }, NOW))
      .toBe('r · Up to date · Synced 20 Dec');
  });

  it('syncPart offers Connect GitHub, or Sync now when connected', () => {
    document.body.innerHTML = syncPart({ enabled: false, dirty: 0, ahead: 0, behind: 0 }, NOW);
    expect(document.querySelector('[data-act=setConnect]')).not.toBeNull();
    expect(document.getElementById('sPriv').checked).toBe(true);
    expect(document.querySelector('[data-act=setSync]').textContent).toContain('Commit');
    document.body.innerHTML = syncPart({ enabled: true, remote: 'r', dirty: 0, ahead: 0, behind: 0 }, NOW);
    expect(document.querySelector('[data-act=setConnect]')).toBeNull();
    expect(document.querySelector('[data-act=setSync]').textContent).toContain('Sync now');
    expect(document.querySelectorAll('button[type=button]')).toHaveLength(1);
  });
});
