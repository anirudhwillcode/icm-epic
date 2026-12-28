// The in-app update popup.
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { checkForUpdate } from '../src/js/ui/update.js';

const q = s => document.querySelector(s);
const click = s => q(s).dispatchEvent(new MouseEvent('click', { bubbles: true }));
const flush = () => new Promise(r => setTimeout(r, 0));

function fakeUpdate({ fail = false } = {}) {
  return {
    version: '0.3.0',
    downloadAndInstall: vi.fn(async on => {
      on({ event: 'Started', data: { contentLength: 100 } });
      on({ event: 'Progress', data: { chunkLength: 40 } });
      if (fail) throw new Error('not an AppImage');
      on({ event: 'Progress', data: { chunkLength: 60 } });
      on({ event: 'Finished' });
    }),
  };
}

const opts = (u, extra = {}) => ({
  tauri: true,
  load: async () => ({ check: async () => u }),
  restart: vi.fn(async () => {}),
  releases: vi.fn(async () => {}),
  say: vi.fn(),
  ...extra,
});

beforeEach(() => { document.body.innerHTML = ''; });

describe('checkForUpdate', () => {
  it('shows a popup for a new version, and Later closes it', async () => {
    const o = opts(fakeUpdate());
    const u = await checkForUpdate(o);
    expect(u.version).toBe('0.3.0');
    expect(q('#upd').textContent).toContain('ICM Epic 0.3.0 is ready');
    click('#upd [data-upd="later"]');
    expect(q('#upd')).toBeNull();
  });

  it('Update downloads, installs and restarts the app', async () => {
    const u = fakeUpdate(), o = opts(u);
    await checkForUpdate(o);
    click('#upd [data-upd="go"]');
    await vi.waitFor(() => expect(o.restart).toHaveBeenCalled());
    expect(u.downloadAndInstall).toHaveBeenCalledOnce();
  });

  it('a failed install offers the Releases page', async () => {
    const o = opts(fakeUpdate({ fail: true }));
    await checkForUpdate(o);
    click('#upd [data-upd="go"]');
    await vi.waitFor(() => expect(q('#upd [data-upd="releases"]')).not.toBeNull());
    expect(o.restart).not.toHaveBeenCalled();
    click('#upd [data-upd="releases"]');
    expect(o.releases).toHaveBeenCalled();
  });

  it('is quiet when there is no update, unless asked', async () => {
    const o = opts(null);
    expect(await checkForUpdate(o)).toBeNull();
    expect(o.say).not.toHaveBeenCalled();
    await checkForUpdate({ ...o, quiet: false });
    expect(o.say).toHaveBeenCalledWith('ICM Epic is up to date', expect.any(String));
    expect(q('#upd')).toBeNull();
  });

  it('does nothing in a browser, and a failed check is quiet', async () => {
    const o = opts(fakeUpdate(), { tauri: false });
    expect(await checkForUpdate(o)).toBeNull();
    const bad = opts(null, { load: async () => ({ check: async () => { throw new Error('offline'); } }) });
    expect(await checkForUpdate(bad)).toBeNull();
    expect(bad.say).not.toHaveBeenCalled();
    await flush();
    expect(q('#upd')).toBeNull();
  });

  it('escapes the version text', async () => {
    await checkForUpdate(opts({ ...fakeUpdate(), version: '<img src=x>' }));
    expect(q('#upd img')).toBeNull();
  });
});
