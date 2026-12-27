// Settings: the config fields and the workspace sync state. Pure HTML from
// data; app.js opens the dialog and calls the API.
import { I } from '../icons.js';
import { esc, fmt, isoDate, pad, plural, $ } from '../util.js';

const field = (id, label, value, hint, extra = '') =>
  `<label data-field>${esc(label)}<span class="nrow"><input id="${id}" required autocomplete="off" spellcheck="false" value="${esc(value)}">${extra}</span>${hint ? `<small>${hint}</small>` : ''}</label>`;

/** One line about the sync state. */
export function syncLine(s, now = new Date()) {
  if (!s) return 'Sync status unknown';
  const parts = [s.enabled ? s.remote || 'GitHub' : 'Not on GitHub yet'];
  if (s.dirty) parts.push(plural(s.dirty, 'change'));
  else if (s.enabled && !s.ahead && !s.behind) parts.push('Up to date');
  if (s.ahead) parts.push(`${s.ahead} to push`);
  if (s.behind) parts.push(`${s.behind} to pull`);
  if (s.last) {
    const d = new Date(s.last);
    if (!Number.isNaN(d.getTime())) parts.push(`Synced ${isoDate(d) === isoDate(now) ? `${pad(d.getHours())}:${pad(d.getMinutes())}` : fmt(isoDate(d))}`);
  }
  return parts.join(' · ');
}

/** The sync block: the state and one button (or two before GitHub). */
export function syncPart(s, now) {
  const on = !!s?.enabled;
  const line = `<span id="sLine">${esc(syncLine(s, now))}</span>`;
  return on
    ? `<div class="row">${I('cloud')}${line}<span class="sp"></span><button type="button" data-size="sm" data-act="setSync">${I('cloud')}Sync now</button></div>
    <small>Sync commits every change in the workspace root and pushes it.</small>`
    : `<div class="row">${I('cloud')}${line}</div>
    <div class="row"><label class="row" style="font-size:var(--t-sm)"><input id="sPriv" type="checkbox" checked>Private repo</label><span class="sp"></span>
      <button type="button" data-size="sm" data-act="setSync">Commit on this computer</button>
      <button type="button" data-size="sm" data-variant="primary" data-act="setConnect">${I('ext')}Connect GitHub</button></div>
    <small>Connect runs <code>gh repo create</code> with your GitHub login. Nothing leaves this computer before you click it.</small>`;
}

/** The dialog body: workspace root, branch template, PR base, claude path and sync. */
export function settingsBody(c, sync, { browse = false, now } = {}) {
  return `<div class="dbody">
    ${field('sRoot', 'Workspace root', c.root, 'Epics live in <code>epics/</code> in this folder.', browse ? `<button type="button" id="sBrowse">${I('folder')}Browse</button>` : '')}
    ${field('sBranch', 'Branch template', c.branchTemplate, 'One branch per session. <code>{epic}</code> and <code>{session}</code> are filled in.')}
    ${field('sBase', 'PR base', c.prBase, 'New pull requests target this branch.')}
    ${field('sClaude', 'Claude path', c.claudeBin, 'The official claude CLI, with your own login. Give a full path if the app cannot find it.')}
    <div class="sset" style="display:flex;flex-direction:column;gap:8px"><span style="font-size:var(--t-sm);font-weight:500">Sync</span><div id="sSync" style="display:flex;flex-direction:column;gap:8px">${syncPart(sync, now)}</div></div>
  </div>`;
}

/** The values in the dialog, trimmed, or null when a field is empty. */
export function readSettings() {
  const v = {
    root: $('sRoot').value.trim(),
    branchTemplate: $('sBranch').value.trim(),
    prBase: $('sBase').value.trim(),
    claudeBin: $('sClaude').value.trim(),
  };
  return Object.values(v).every(Boolean) ? v : null;
}
