// The Ctrl+K palette: epics, sessions of the open epic, actions, themes.
import { I } from '../icons.js';
import { esc, cap, MOD, $ } from '../util.js';
import { av, SI, ST } from '../views/parts.js';

/**
 * The palette items for a query. Pure: all data and actions come in `c`.
 * @param {string} q
 * @param {object} c {epics, epic, theme, canUpdate, go, act, newEpic, selectSession, applyTheme}
 */
export function palList(q, c) {
  const e = c.epic, out = [];
  c.epics.forEach(x => out.push({ g: 'Epics', h: av(16), t: x.name, k: x.needs ? `${x.needs} needs you` : '', run: () => c.go({ view: 'epic', epic: x.id, tab: 'overview' }) }));
  if (e) e.sessions.forEach(x => out.push({ g: 'Sessions', i: SI[x.state], t: x.name, k: ST[x.state], run: () => c.selectSession(x.id) }));
  out.push({ g: 'Actions', i: 'plus', t: 'New epic', run: c.newEpic });
  if (e) out.push({ g: 'Actions', i: 'plus', t: 'New session', run: () => c.act('newSes') });
  if (e) out.push({ g: 'Actions', i: 'chat', t: 'Open agent', k: MOD + 'I', run: () => c.act('tab', 'agent') });
  if (e) out.push({ g: 'Actions', i: 'panelL', t: 'Toggle sessions list', k: MOD + 'B', run: () => c.act('sl') });
  out.push({ g: 'Actions', i: 'grid', t: 'All epics', run: () => c.go({ view: 'home' }) });
  out.push({ g: 'Actions', i: 'layers', t: 'Open repo arena', run: () => c.go({ view: 'arena' }) });
  out.push({ g: 'Actions', i: 'cloud', t: 'Sync now', run: () => c.act('sync') });
  out.push({ g: 'Actions', i: 'gear', t: 'Settings', run: () => c.act('settings') });
  if (c.canUpdate) out.push({ g: 'Actions', i: 'pkg', t: 'Check for updates', run: () => c.act('update') });
  [['light', 'sun'], ['dark', 'moon'], ['system', 'monitor']].forEach(([t, i]) => out.push({ g: 'Theme', i, t: `${cap(t)} theme`, k: c.theme === t ? 'Current' : '', run: () => c.applyTheme(t) }));
  const s = q.trim().toLowerCase();
  return s ? out.filter(o => o.t.toLowerCase().includes(s)) : out;
}

let idx = 0, list = [], getCtx = () => null;

function render() {
  list = palList($('palq').value, getCtx());
  idx = Math.min(idx, Math.max(0, list.length - 1));
  let g = '', h = '';
  list.forEach((o, i) => {
    if (o.g !== g) { g = o.g; h += `<li class="lbl">${esc(g)}</li>`; }
    h += `<li><button data-pi="${i}" aria-selected="${i === idx}">${o.h || I(o.i)}${esc(o.t)}${o.k ? `<span class="k">${esc(o.k)}</span>` : ''}</button></li>`;
  });
  $('pall').innerHTML = h || '<li class="nores">No results</li>';
  $('pall').querySelector('[aria-selected=true]')?.scrollIntoView?.({ block: 'nearest' });
}

export function runPal(i) {
  const o = list[i];
  if (!o) return;
  $('pal').close();
  o.run();
}

export function openPal() {
  $('palq').value = '';
  idx = 0;
  render();
  $('pal').showModal();
  $('palq').focus();
}

export const togglePal = () => ($('pal').open ? $('pal').close() : openPal());

/** Wires the palette input. `ctx` returns the data and actions. */
export function initPalette(ctx) {
  getCtx = ctx;
  $('palq').addEventListener('input', () => { idx = 0; render(); });
  $('palq').addEventListener('keydown', ev => {
    const n = Math.max(1, list.length);
    if (ev.key === 'ArrowDown') { ev.preventDefault(); idx = (idx + 1) % n; render(); }
    if (ev.key === 'ArrowUp') { ev.preventDefault(); idx = (idx - 1 + n) % n; render(); }
    if (ev.key === 'Enter') { ev.preventDefault(); runPal(idx); }
  });
  $('pall').addEventListener('click', ev => { const b = ev.target.closest('[data-pi]'); if (b) runPal(+b.dataset.pi); });
}
