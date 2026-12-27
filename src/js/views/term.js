// The Terminal view: xterm.js over a PTY (term_open / term://data).
// One terminal at a time. It survives re-renders of the agent pane: the
// element is moved into the new slot.
import { call, on } from '../api.js';
import { b64bytes, termTheme, watchTheme } from './terminal.js';

let cur = null;

/** Puts the terminal of `epic/session` into `slot` (a placeholder div). */
export async function mountTerm(slot, epic, session) {
  if (!slot) return;
  const key = `${epic}/${session}`;
  if (cur && cur.key === key) {
    slot.replaceWith(cur.el);
    cur.fit?.fit();
    return;
  }
  closeTerm();
  const el = slot;
  const me = { key, el, termId: null, offs: [], buf: [] };
  cur = me;
  const [{ Terminal }, { FitAddon }] = await Promise.all([import('@xterm/xterm'), import('@xterm/addon-fit'), import('@xterm/xterm/css/xterm.css')]);
  if (cur !== me) return;
  const term = new Terminal({
    fontFamily: '"JetBrains Mono", ui-monospace, Menlo, Consolas, monospace',
    fontSize: 12.5,
    lineHeight: 1.35,
    cursorBlink: true,
    allowProposedApi: false,
    theme: termTheme(),
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(el);
  try { fit.fit(); } catch { /* not laid out yet */ }
  Object.assign(me, { term, fit });
  me.offs.push(watchTheme(() => { term.options.theme = termTheme(); }));
  const write = p => term.write(b64bytes(p.data));
  me.offs.push(await on('term://data', p => (me.termId ? p.termId === me.termId && write(p) : me.buf.push(p))));
  me.offs.push(await on('term://exit', p => p.termId === me.termId && term.write('\r\n\x1b[2m[process ended]\x1b[0m\r\n')));
  try {
    me.termId = await call('term_open', { epic, session, cols: term.cols, rows: term.rows });
  } catch (err) {
    term.write(`\x1b[31m${String(err)}\x1b[0m\r\n`);
    return;
  }
  me.buf.filter(p => p.termId === me.termId).forEach(write);
  me.buf = [];
  term.onData(d => call('term_write', { termId: me.termId, data: d }).catch(() => {}));
  term.onResize(({ cols, rows }) => call('term_resize', { termId: me.termId, cols, rows }).catch(() => {}));
  me.ro = new ResizeObserver(() => { try { fit.fit(); } catch { /* hidden */ } });
  me.ro.observe(el);
  term.focus();
}

/** Closes the open terminal and its PTY. */
export function closeTerm() {
  const me = cur;
  if (!me) return;
  cur = null;
  me.ro?.disconnect();
  me.offs.forEach(f => f());
  if (me.termId) call('term_close', { termId: me.termId }).catch(() => {});
  me.term?.dispose();
}

export const termOpen = () => !!cur;
