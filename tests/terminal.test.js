import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

const made = [];
vi.mock('@xterm/xterm', () => ({
  Terminal: class {
    constructor(o) { this.o = o; this.options = { theme: o.theme }; this.cols = 80; this.rows = 24; made.push(this); }
    loadAddon() {}
    open() {}
    write() {}
    onData() {}
    onResize() {}
    focus() {}
    dispose() {}
  },
}));
vi.mock('@xterm/addon-fit', () => ({ FitAddon: class { fit() {} } }));
vi.mock('@xterm/xterm/css/xterm.css', () => ({}));

import { b64bytes, cssColor, isLight, rgbOf, termTheme, watchTheme } from '../src/js/views/terminal.js';
import { mountTerm, closeTerm } from '../src/js/views/term.js';
import { setMock } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';

const LIGHT = { '--bg': 'rgb(247, 247, 246)', '--fg': 'rgb(26, 26, 28)', '--accent': 'rgb(37, 99, 235)' };
const DARKT = { '--bg': 'rgb(14, 14, 16)', '--fg': 'rgb(233, 233, 235)', '--accent': 'rgb(110, 168, 255)' };

/** jsdom does not resolve var(): answer the colour of a probe from a token table. */
function tokens(table) {
  return vi.spyOn(window, 'getComputedStyle').mockImplementation(el => {
    const m = /var\((--[a-z-]+), (rgb\(1, 2, 3\))\)/.exec(el.style?.cssText || '');
    return { color: m ? table[m[1]] ?? m[2] : '' };
  });
}
afterEach(() => vi.restoreAllMocks());

describe('terminal theme helpers', () => {
  it('falls back to the dark mockup colours when tokens do not resolve', () => {
    const t = termTheme();
    expect(t.background).toBe('#0b0b0d');
    expect(t.foreground).toBe('#c8ccd4');
    expect(t.brightWhite).toBe('#ffffff');
  });

  it('reads the dark tokens', () => {
    tokens(DARKT);
    const t = termTheme();
    expect(t).toMatchObject({ background: 'rgb(14, 14, 16)', foreground: 'rgb(233, 233, 235)', cursor: 'rgb(233, 233, 235)', cursorAccent: 'rgb(14, 14, 16)' });
    expect(t.selectionBackground).toBe('rgba(110,168,255,0.33)');
    expect(t.brightWhite).toBe('#ffffff');
  });

  it('reads the light tokens and switches the ANSI palette so white text stays readable', () => {
    tokens(LIGHT);
    const t = termTheme();
    expect(t.background).toBe('rgb(247, 247, 246)');
    expect(t.brightWhite).toBe('#1a1a1c');
    expect(t.blue).toBe('#2563eb');
  });

  it('cssColor uses the fallback for a missing token or a transparent answer and leaves no probe in the DOM', () => {
    tokens({ '--x': 'rgba(0, 0, 0, 0)' });
    expect(cssColor('--x', 'red')).toBe('red');
    expect(cssColor('--missing', 'blue')).toBe('blue');
    expect(document.querySelectorAll('i').length).toBe(0);
    expect(cssColor('--x', 'green', null)).toBe('green');
  });

  it('rgbOf and isLight', () => {
    expect(rgbOf('rgb(1, 2, 3)')).toEqual([1, 2, 3]);
    expect(rgbOf('rgba(1 2 3 / 0.5)')).toEqual([1, 2, 3]);
    expect(rgbOf('#0a0b0c')).toEqual([10, 11, 12]);
    expect(rgbOf('red')).toBeNull();
    expect(rgbOf(undefined)).toBeNull();
    expect(isLight('#ffffff')).toBe(true);
    expect(isLight('#0b0b0d')).toBe(false);
    expect(isLight('banana')).toBe(false);
  });

  it('b64bytes decodes base64 to bytes, including UTF-8', () => {
    expect([...b64bytes(btoa('abc'))]).toEqual([97, 98, 99]);
    expect(b64bytes('')).toHaveLength(0);
  });

  it('watchTheme fires when data-theme changes and stops after off()', async () => {
    const cb = vi.fn();
    const off = watchTheme(cb);
    document.documentElement.dataset.theme = 'dark';
    await vi.waitFor(() => expect(cb).toHaveBeenCalledTimes(1));
    off();
    document.documentElement.dataset.theme = 'light';
    await new Promise(r => setTimeout(r, 20));
    expect(cb).toHaveBeenCalledTimes(1);
    delete document.documentElement.dataset.theme;
  });
});

describe('the terminal follows the theme', () => {
  let mock;
  beforeEach(() => {
    made.length = 0;
    globalThis.ResizeObserver = class { observe() {} disconnect() {} };
    mock = createMock();
    setMock(mock);
    document.body.innerHTML = '<div id="xt"></div>';
  });
  afterEach(() => { closeTerm(); mock.dispose(); delete document.documentElement.dataset.theme; });

  it('applies the new colours when the user switches theme', async () => {
    const spy = tokens(DARKT);
    await mountTerm(document.getElementById('xt'), 'api-gateway', 's3');
    const t = made[0];
    expect(t.o.theme.background).toBe('rgb(14, 14, 16)');
    spy.mockRestore();
    tokens(LIGHT);
    document.documentElement.dataset.theme = 'light';
    await vi.waitFor(() => expect(t.options.theme.background).toBe('rgb(247, 247, 246)'));
  });

  it('stops watching the theme when the terminal closes', async () => {
    tokens(DARKT);
    await mountTerm(document.getElementById('xt'), 'api-gateway', 's3');
    const t = made[0];
    closeTerm();
    vi.restoreAllMocks();
    tokens(LIGHT);
    document.documentElement.dataset.theme = 'light';
    await new Promise(r => setTimeout(r, 30));
    expect(t.options.theme.background).toBe('rgb(14, 14, 16)');
  });
});
