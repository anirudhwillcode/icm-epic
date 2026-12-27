// Native notifications: only in Tauri, only when the window has no focus.
import { describe, it, expect, vi } from 'vitest';
import { notify, notice, windowFocused } from '../src/js/ui/notify.js';

const plugin = (granted = true, ask = 'granted') => {
  const n = {
    isPermissionGranted: vi.fn(async () => granted),
    requestPermission: vi.fn(async () => ask),
    sendNotification: vi.fn(),
  };
  return { n, load: async () => n };
};

describe('notice', () => {
  it('needs and done give a title and a body; other states give none', () => {
    expect(notice({ name: 'Rate limiting', state: 'needs' }, 'API gateway')).toEqual({ title: 'Rate limiting needs you', body: 'API gateway: approve or deny the push' });
    expect(notice({ name: 'Docs', state: 'done' }, 'KYC')).toEqual({ title: 'Docs finished', body: 'KYC' });
    expect(notice({ name: 'x', state: 'idle' }, 'e')).toBeNull();
    expect(notice({ name: 'x', state: 'busy' }, 'e')).toBeNull();
  });
});

describe('notify', () => {
  it('sends when Tauri runs and the window has no focus', async () => {
    const p = plugin();
    expect(await notify('T', 'B', { tauri: true, focused: async () => false, plugin: p.load })).toBe(true);
    expect(p.n.sendNotification).toHaveBeenCalledWith({ title: 'T', body: 'B' });
  });

  it('does nothing in a browser or when the window has focus', async () => {
    const p = plugin();
    expect(await notify('T', 'B', { tauri: false, focused: async () => false, plugin: p.load })).toBe(false);
    expect(await notify('T', 'B', { tauri: true, focused: async () => true, plugin: p.load })).toBe(false);
    expect(p.n.sendNotification).not.toHaveBeenCalled();
  });

  it('asks for permission once, and respects a no', async () => {
    const yes = plugin(false, 'granted');
    expect(await notify('T', 'B', { tauri: true, focused: async () => false, plugin: yes.load })).toBe(true);
    expect(yes.n.requestPermission).toHaveBeenCalledTimes(1);
    const no = plugin(false, 'denied');
    expect(await notify('T', 'B', { tauri: true, focused: async () => false, plugin: no.load })).toBe(false);
    expect(no.n.sendNotification).not.toHaveBeenCalled();
  });

  it('a plugin error is not thrown', async () => {
    const load = async () => { throw new Error('no plugin'); };
    expect(await notify('T', 'B', { tauri: true, focused: async () => false, plugin: load })).toBe(false);
  });
});

describe('windowFocused', () => {
  it('asks the Tauri window, and falls back to the document', async () => {
    expect(await windowFocused(async () => ({ getCurrentWindow: () => ({ isFocused: async () => false }) }))).toBe(false);
    expect(await windowFocused(async () => ({ getCurrentWindow: () => ({ isFocused: async () => true }) }))).toBe(true);
    vi.spyOn(document, 'hasFocus').mockReturnValue(true);
    expect(await windowFocused(async () => { throw new Error('no window'); })).toBe(true);
    document.hasFocus.mockReturnValue(false);
    expect(await windowFocused(async () => { throw new Error('no window'); })).toBe(false);
  });
});
