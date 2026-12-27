// The mock agent follows the Rust runtime (crates/agent) in the cases the UI can reach.
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { createMock } from '../src/js/mock/index.js';

let m;
beforeEach(() => { m = createMock(); });
afterEach(() => m.dispose());

describe('mock agent parity with icm-agent', () => {
  it('stop on an idle session changes nothing', async () => {
    const x = await m.call('create_session', { epic: 'api-gateway' });
    const r = await m.call('stop_session', { epic: 'api-gateway', session: x.id });
    expect(r.state).toBe('idle');
    expect(r.msgs).toEqual([]);
  });

  it('stop on a busy session adds the stopped reply and drops the queue', async () => {
    const x = await m.call('create_session', { epic: 'api-gateway' });
    await m.call('send_message', { epic: 'api-gateway', session: x.id, text: 'go' });
    await m.call('send_message', { epic: 'api-gateway', session: x.id, text: 'then more' });
    const r = await m.call('stop_session', { epic: 'api-gateway', session: x.id });
    expect(r.queue).toBeUndefined();
    expect(r.msgs.at(-1)).toMatchObject({ w: 'a', t: 'Stopped. Nothing was pushed.' });
  });

  it('stop on a session that waits for approval denies the card', async () => {
    const e = await m.call('get_epic', { id: 'api-gateway' });
    const x = e.sessions.find(s => s.state === 'needs');
    const r = await m.call('stop_session', { epic: 'api-gateway', session: x.id });
    expect(r.state).toBe('idle');
    expect(r.msgs.some(z => z.w === 'ask' && !z.done)).toBe(false);
  });

  it('rename cuts the name at 80 characters and joins spaces', async () => {
    const x = await m.call('create_session', { epic: 'api-gateway' });
    expect((await m.call('rename_session', { epic: 'api-gateway', session: x.id, name: ' a   b ' })).name).toBe('a b');
    expect((await m.call('rename_session', { epic: 'api-gateway', session: x.id, name: 'x'.repeat(200) })).name).toHaveLength(80);
  });

  it('term_close of a closed terminal is fine and sends one exit', async () => {
    const x = await m.call('create_session', { epic: 'api-gateway' });
    const id = await m.call('term_open', { epic: 'api-gateway', session: x.id, cols: 80, rows: 24 });
    const exits = [];
    await m.on('term://exit', p => exits.push(p.termId));
    await m.call('term_close', { termId: id });
    await m.call('term_close', { termId: id });
    expect(exits).toEqual([id]);
    await expect(m.call('term_write', { termId: id, data: 'x' })).rejects.toMatch(/not found/);
  });
});
