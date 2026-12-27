import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

const made = [];
vi.mock('@xterm/xterm', () => ({
  Terminal: class {
    constructor(o) { this.o = o; this.cols = 80; this.rows = 24; this.out = []; this.data = null; this.resize = null; made.push(this); }
    loadAddon() {}
    open(el) { this.el = el; }
    write(d) { this.out.push(typeof d === 'string' ? d : new TextDecoder().decode(d)); }
    onData(f) { this.data = f; }
    onResize(f) { this.resize = f; }
    focus() {}
    dispose() { this.disposed = true; }
  },
}));
vi.mock('@xterm/addon-fit', () => ({ FitAddon: class { fit() {} } }));
vi.mock('@xterm/xterm/css/xterm.css', () => ({}));

import { mountTerm, closeTerm, termOpen } from '../src/js/views/term.js';
import { setMock } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';

let mock;
beforeEach(() => {
  made.length = 0;
  globalThis.ResizeObserver = class { observe() {} disconnect() {} };
  mock = createMock();
  setMock(mock);
  document.body.innerHTML = '<div id="host"><div id="xt"></div></div>';
});
afterEach(() => { closeTerm(); mock.dispose(); });

describe('terminal view', () => {
  it('opens a PTY, writes its output and sends keys', async () => {
    const spy = vi.spyOn(mock, 'call');
    await mountTerm(document.getElementById('xt'), 'api-gateway', 's3');
    expect(termOpen()).toBe(true);
    const t = made[0];
    expect(t.o.theme.background).toBe('#0b0b0d');
    await vi.waitFor(() => expect(t.out.join('')).toContain('claude · API docs'));
    t.data('hi');
    await vi.waitFor(() => expect(t.out.join('')).toContain('hi'));
    t.resize({ cols: 100, rows: 30 });
    expect(spy).toHaveBeenCalledWith('term_resize', { termId: 't1', cols: 100, rows: 30 });
    closeTerm();
    expect(t.disposed).toBe(true);
    expect(termOpen()).toBe(false);
    expect(spy).toHaveBeenCalledWith('term_close', { termId: 't1' });
  });

  it('keeps the same terminal across re-renders and swaps it for another session', async () => {
    const slot = document.getElementById('xt');
    await mountTerm(slot, 'api-gateway', 's3');
    const el = made[0].el;
    document.getElementById('host').innerHTML = '<div id="xt2"></div>';
    await mountTerm(document.getElementById('xt2'), 'api-gateway', 's3');
    expect(made).toHaveLength(1);
    expect(el.isConnected).toBe(true);
    document.getElementById('host').innerHTML = '<div id="xt3"></div>';
    await mountTerm(document.getElementById('xt3'), 'api-gateway', 's1');
    expect(made).toHaveLength(2);
    expect(made[0].disposed).toBe(true);
    await mountTerm(null, 'x', 'y');
  });

  it('shows the error when the PTY cannot open', async () => {
    await mountTerm(document.getElementById('xt'), 'api-gateway', 'nope');
    expect(made[0].out.join('')).toContain('not found: session nope');
  });

  it('prints a line when the process ends', async () => {
    await mountTerm(document.getElementById('xt'), 'api-gateway', 's3');
    mock.emit('term://exit', { termId: 't1' });
    expect(made[0].out.join('')).toContain('[process ended]');
  });
});
