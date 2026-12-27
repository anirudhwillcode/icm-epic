// Modal dialogs. Each returns a Promise of the form values, or null.
import { I } from '../icons.js';
import { esc, $ } from '../util.js';
import { av, ra } from '../views/parts.js';
import { settingsBody, readSettings } from '../views/settings.js';

const head = t => `<header><h2>${esc(t)}</h2><span class="sp"></span><button class="icon" data-size="sm" data-variant="ghost" value="cancel" formnovalidate aria-label="Close">${I('x')}</button></header>`;
const picks = list => `<div class="picks">${list.map(r => `<label><input type="checkbox" value="${esc(r.id)}">${ra(r.id)}<span>${esc(r.id)}</span><small>${esc(r.role)}</small></label>`).join('')}</div>`;
const checked = form => [...form.querySelectorAll('input[type=checkbox]:checked')].map(i => i.value);

/** Shows a dialog; resolves with onOk() when it closes with "ok". */
function show(dlg, onOk, focus) {
  return new Promise(res => {
    dlg.returnValue = '';
    dlg.addEventListener('close', () => res(dlg.returnValue === 'ok' ? onOk() : null), { once: true });
    dlg.showModal();
    focus?.focus();
  });
}

/** New epic: {name, end, repos}. */
export function newEpicDlg(repos) {
  const f = $('fNew');
  f.innerHTML = `${head('New epic')}<div class="dbody">
    <label data-field>Name<span class="nrow"><span id="nAv">${av(34)}</span><input id="nName" required autocomplete="off" placeholder="e.g. Bureau pull v2"></span></label>
    <label data-field>Target date<input id="nEnd" type="date"></label>
    <div style="display:flex;flex-direction:column;gap:6px"><span style="font-size:var(--t-sm);font-weight:500">Repos</span>${repos.length ? picks(repos) : '<p class="faint">No repos in the arena yet.</p>'}
      <small>The epic folder holds no code. Claude works in these repos.</small></div>
  </div><footer><button value="cancel" formnovalidate>Cancel</button><button data-variant="primary" value="ok">Create epic</button></footer>`;
  return show($('dNew'), () => {
    const name = $('nName').value.trim();
    return name ? { name, end: $('nEnd').value || null, repos: checked(f) } : null;
  }, $('nName'));
}

/** Link repos: the ids to link. */
export function linkDlg(left) {
  const f = $('fLink');
  f.innerHTML = `${head('Link repos')}<div class="dbody">${left.length ? picks(left) : '<p>All repos in the arena are linked.</p>'}</div>
    <footer><button value="cancel" formnovalidate>Cancel</button><button data-variant="primary" value="ok" ${left.length ? '' : 'disabled'}>Link</button></footer>`;
  return show($('dLink'), () => { const ids = checked(f); return ids.length ? ids : null; });
}

/** Add repo: {path, role}. `browse` (Tauri only) picks a folder. */
export function repoDlg(browse) {
  $('fRepo').innerHTML = `${head('Add repo')}<div class="dbody">
    <label data-field>Local path<span class="nrow"><input id="rPath" required autocomplete="off" placeholder="/home/you/src/new-service">${browse ? `<button type="button" id="rBrowse">${I('folder')}Browse</button>` : ''}</span><small>The folder must be a git repo.</small></label>
    <label data-field>Role<input id="rRole" autocomplete="off" placeholder="e.g. Payments API"></label></div>
    <footer><button value="cancel" formnovalidate>Cancel</button><button data-variant="primary" value="ok">Add repo</button></footer>`;
  if (browse) $('rBrowse').onclick = async () => { const p = await browse(); if (p) $('rPath').value = p; };
  return show($('dRepo'), () => {
    const path = $('rPath').value.trim();
    return path ? { path, role: $('rRole').value.trim() } : null;
  }, $('rPath'));
}

/** Add milestone: {title, date, planned}. */
export function milestoneDlg(today) {
  $('fMs').innerHTML = `${head('Add milestone')}<div class="dbody">
    <label data-field>Title<input id="mTitle" required autocomplete="off" placeholder="e.g. UAT sign-off"></label>
    <label data-field>Date<input id="mDate" type="date" required value="${esc(today)}"></label>
    <label class="row" style="font-size:var(--t-sm)"><input id="mPlan" type="checkbox" checked>Planned, not done yet</label></div>
    <footer><button value="cancel" formnovalidate>Cancel</button><button data-variant="primary" value="ok">Add milestone</button></footer>`;
  return show($('dMs'), () => {
    const title = $('mTitle').value.trim(), date = $('mDate').value;
    return title && date ? { title, date, planned: $('mPlan').checked } : null;
  }, $('mTitle'));
}

/** Settings: {root, branchTemplate, prBase, claudeBin}. `browse` (Tauri only)
 * picks the root folder. The sync buttons inside stay in the dialog. */
export function settingsDlg(config, sync, browse) {
  $('fSet').innerHTML = `${head('Settings')}${settingsBody(config, sync, { browse: !!browse })}
    <footer><button value="cancel" formnovalidate>Cancel</button><button data-variant="primary" value="ok">Save</button></footer>`;
  if (browse) $('sBrowse').onclick = async () => { const p = await browse(); if (p) $('sRoot').value = p; };
  return show($('dSet'), readSettings, $('sRoot'));
}
