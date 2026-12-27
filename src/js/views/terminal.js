// Terminal view helpers: the xterm.js theme, taken from the CSS tokens.
// Pure and DOM-light, so they can be tested without xterm.

const DARK = { background: '#0b0b0d', foreground: '#c8ccd4', cursor: '#c8ccd4', accent: '#6ea8ff' };

/** ANSI colours for a dark and a light background. */
const PAL = {
  dark: {
    black: '#1a1a1c', red: '#f26d6d', green: '#5bd18b', yellow: '#f2b84b', blue: '#6ea8ff', magenta: '#c792ea', cyan: '#5ccfe6', white: '#c8ccd4',
    brightBlack: '#6b7080', brightRed: '#ff8a8a', brightGreen: '#7fe3a6', brightYellow: '#ffd27a', brightBlue: '#94bfff', brightMagenta: '#dcb0ff', brightCyan: '#8ae3f2', brightWhite: '#ffffff',
  },
  light: {
    black: '#1a1a1c', red: '#c42b2b', green: '#1a7f4b', yellow: '#9a6700', blue: '#2563eb', magenta: '#8250df', cyan: '#0e7490', white: '#4b4b52',
    brightBlack: '#66666c', brightRed: '#dc2626', brightGreen: '#15803d', brightYellow: '#b45309', brightBlue: '#1d4ed8', brightMagenta: '#6d28d9', brightCyan: '#0e7490', brightWhite: '#1a1a1c',
  },
};

const SENTINEL = 'rgb(1, 2, 3)';

/**
 * The computed colour of a CSS token ("--bg"), or `fallback` when it does not
 * resolve. A real engine answers the sentinel for a missing token. jsdom has
 * no variables and answers black, so a probe with a missing token tells the
 * two apart.
 */
export function cssColor(token, fallback, root = document.body) {
  if (!root) return fallback;
  const read = css => {
    const p = document.createElement('i');
    p.style.cssText = `position:absolute;visibility:hidden;color:${css}`;
    root.appendChild(p);
    const c = getComputedStyle(p).color;
    p.remove();
    return c;
  };
  if (read(`var(--icm-none, ${SENTINEL})`) !== SENTINEL) return fallback;
  const c = read(`var(${token}, ${SENTINEL})`);
  return c && c !== SENTINEL && c !== 'rgba(0, 0, 0, 0)' ? c : fallback;
}

/** "rgb(14, 14, 16)" or "#0e0e10" to [r, g, b], or null. */
export function rgbOf(c) {
  const m = /^rgba?\(\s*(\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(c || '');
  if (m) return [+m[1], +m[2], +m[3]];
  const h = /^#([0-9a-f]{6})$/i.exec(c || '');
  return h ? [0, 2, 4].map(i => parseInt(h[1].slice(i, i + 2), 16)) : null;
}

/** True when a background colour is light (relative luminance above one half). */
export function isLight(c) {
  const v = rgbOf(c);
  return !!v && (0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]) / 255 > 0.5;
}

/** The xterm.js theme for the current light or dark theme. */
export function termTheme(root) {
  const background = cssColor('--bg', DARK.background, root);
  const foreground = cssColor('--fg', DARK.foreground, root);
  const accent = cssColor('--accent', DARK.accent, root);
  const a = rgbOf(accent) || rgbOf(DARK.accent);
  return {
    background,
    foreground,
    cursor: foreground,
    cursorAccent: background,
    selectionBackground: `rgba(${a.join(',')},0.33)`,
    ...PAL[isLight(background) ? 'light' : 'dark'],
  };
}

/** Calls `cb` when the theme changes: the data-theme attribute or the OS setting. Returns an off function. */
export function watchTheme(cb) {
  const html = document.documentElement;
  const mo = typeof MutationObserver === 'function' ? new MutationObserver(cb) : null;
  mo?.observe(html, { attributes: true, attributeFilter: ['data-theme'] });
  const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null;
  mq?.addEventListener?.('change', cb);
  return () => {
    mo?.disconnect();
    mq?.removeEventListener?.('change', cb);
  };
}

/** Base64 (from term://data) to bytes. */
export const b64bytes = b64 => Uint8Array.from(atob(b64), c => c.charCodeAt(0));
