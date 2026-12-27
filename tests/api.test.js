import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { call, on, isTauri, setMock } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';

describe('api routing in a browser', () => {
  beforeEach(() => { delete window.__TAURI_INTERNALS__; setMock(createMock()); });

  it('is not Tauri without __TAURI_INTERNALS__', () => {
    expect(isTauri()).toBe(false);
  });

  it('calls the mock backend', async () => {
    const list = await call('list_epics');
    expect(list.map(e => e.id)).toEqual(['api-gateway', 'kyc-revamp', 'report-v3']);
  });

  it('returns copies, so callers cannot change the backend', async () => {
    const a = await call('get_epic', { id: 'api-gateway' });
    a.name = 'changed';
    const b = await call('get_epic', { id: 'api-gateway' });
    expect(b.name).toBe('API gateway');
  });

  it('rejects with a string for an unknown command', async () => {
    await expect(call('nope')).rejects.toBe('unknown command: nope');
  });

  it('on() gets mock events and returns an unlisten function', async () => {
    const got = [];
    const off = await on('workspace://changed', p => got.push(p));
    await call('add_note', { epic: 'kyc-revamp', text: 'hello' });
    off();
    await call('add_note', { epic: 'kyc-revamp', text: 'again' });
    expect(got).toEqual([{ epic: 'kyc-revamp' }]);
  });
});

describe('api routing in Tauri', () => {
  let invoke;
  beforeEach(() => {
    invoke = vi.fn(async (cmd, args) => (cmd === 'plugin:event|listen' ? 7 : { cmd, args }));
    window.__TAURI_INTERNALS__ = {
      invoke,
      transformCallback: vi.fn(() => 42),
      unregisterCallback: vi.fn(),
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: vi.fn() };
  });
  afterEach(() => { delete window.__TAURI_INTERNALS__; delete window.__TAURI_EVENT_PLUGIN_INTERNALS__; });

  it('is Tauri with __TAURI_INTERNALS__', () => {
    expect(isTauri()).toBe(true);
  });

  it('sends commands to invoke with the args', async () => {
    const out = await call('get_epic', { id: 'x' });
    expect(out).toEqual({ cmd: 'get_epic', args: { id: 'x' } });
    expect(invoke).toHaveBeenCalledWith('get_epic', { id: 'x' }, undefined);
  });

  it('listens through the event plugin', async () => {
    const off = await on('agent://update', () => {});
    expect(typeof off).toBe('function');
    const [cmd, args] = invoke.mock.calls.find(c => c[0] === 'plugin:event|listen');
    expect(cmd).toBe('plugin:event|listen');
    expect(args.event).toBe('agent://update');
  });
});
