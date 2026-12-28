// The app shell: bar, router, actions, shortcuts, live updates, drag and
// drop, theme and the last epic. Views only render; this file calls the API.
import { call, on, isTauri } from './api.js';
import { checkForUpdate } from './ui/update.js';
import { I } from './icons.js';
import { $, esc, plural, MOD, today, evKey, debounce } from './util.js';
import { S, data, local, setRepos, curSession, draft, setDraft, otherNeeds } from './store.js';
import { av } from './views/parts.js';
import { home } from './views/home.js';
import { overview } from './views/overview.js';
import { repos as reposView } from './views/repos.js';
import { files as filesView, onDrop as filesDrop, viewer, parseFileArg } from './views/files.js';
import { arena as arenaView, onDrop as arenaDrop } from './views/arena.js';
import { agentHTML, liveHTML, slashHTML, SLASH, MODEL, denied as deniedCard } from './views/agent.js';
import { mountTerm, closeTerm } from './views/term.js';
import { toast, onToastGo } from './ui/toast.js';
import { openMenu, closeMenu, menuOwner, menuClick, menuKey } from './ui/menu.js';
import { initPalette, togglePal, openPal } from './ui/palette.js';
import { newEpicDlg, linkDlg, repoDlg, settingsDlg } from './ui/dialogs.js';
import { notify, notice } from './ui/notify.js';
import { syncPart } from './views/settings.js';

const center = () => $('center');
const fail = err => toast('Something went wrong', String(err?.message ?? err), 'danger');

/* ===================== theme ===================== */
const THEMES = ['light', 'dark', 'system'];
let theme = local.get('icm-theme', 'system');
export const getTheme = () => theme;
/** Shows a theme. It is kept in localStorage (first paint) and, with
 * `save`, in config.json, so the Tauri app keeps it across installs. */
export function applyTheme(t, { save = true } = {}) {
  theme = t;
  local.set('icm-theme', t);
  if (t === 'system') document.documentElement.removeAttribute('data-theme');
  else document.documentElement.dataset.theme = t;
  renderBar();
  const c = data.config;
  if (save && c && c.theme !== t) {
    c.theme = t;
    call('set_config', { config: { ...c, theme: t } }).then(n => { data.config = n; }).catch(() => {});
  }
}

/* ===================== data ===================== */
export async function loadEpics() { data.epics = await call('list_epics'); }
export async function loadRepos() { setRepos(await call('list_repos')); }
export async function loadConfig() { data.config = await call('get_config'); }

/** Loads the epic. New events since the last load are flashed once. */
export async function loadEpic(id) {
  const prev = data.epic && data.epic.id === id ? data.epic : null;
  const e = await call('get_epic', { id });
  if (prev) {
    const old = new Set(prev.events.map(evKey));
    const nw = e.events.filter(x => !old.has(evKey(x)));
    if (nw.length) S.fresh = evKey(nw[nw.length - 1]);
  }
  data.epic = e;
  track(e.id, e.sessions, false);
  return e;
}

const putSession = x => {
  const e = data.epic;
  if (!e) return;
  const i = e.sessions.findIndex(y => y.id === x.id);
  if (i < 0) e.sessions.push(x); else e.sessions[i] = x;
  track(e.id, [x], false);
};

/* ===================== bar ===================== */
export function renderBar() {
  if (!$('barL')) return;
  const e = S.view === 'epic' ? data.epic : null;
  const others = otherNeeds();
  $('barL').innerHTML = `<button class="icon homebtn" data-variant="ghost" data-act="home" aria-label="All epics" title="All epics">${I('grid')}${e && others ? '<span class="ping"></span>' : ''}</button>
    ${e ? `<button class="sw" data-act="switch" aria-label="Switch epic">${av(20)}<span class="nm">${esc(e.name)}</span>${I('chevD')}</button>`
      : `<span class="ttl">${S.view === 'arena' ? 'Repo arena' : 'Epics'}</span>`}`;
  const ns = e ? e.sessions.filter(x => x.state === 'needs').length : 0;
  $('barM').innerHTML = e ? `<div role="tablist" aria-label="Epic">${[['overview', 'Overview', 'dash'], ['agent', 'Agent', 'spark'], ['repos', 'Repos', 'branch'], ['files', 'Files', 'files']].map(([k, l, ic]) =>
    `<button role="tab" aria-selected="${S.tab === k}" data-act="tab" data-arg="${k}">${I(ic)}${l}${k === 'agent' && ns ? `<span class="count">${ns}</span>` : ''}</button>`).join('')}</div>` : '';
  const ti = theme === 'light' ? 'sun' : theme === 'dark' ? 'moon' : 'monitor';
  $('barR').innerHTML = `<button class="icon" data-variant="ghost" data-act="palette" aria-label="Search" title="Search · ${MOD}K">${I('search')}</button>
    <button class="icon" data-variant="ghost" data-act="theme" aria-label="Theme" title="Theme">${I(ti)}</button>`;
}

/* ===================== views ===================== */
const foot = () => (isTauri() ? (data.config ? data.config.root : '') : 'Browser · sample data');

export function render() {
  renderBar();
  const c = center();
  c.classList.remove('flush');
  if (S.view === 'home') { closeTerm(); c.innerHTML = home({ epics: data.epics, filter: S.filter, foot: foot() }); }
  else if (S.view === 'arena') { closeTerm(); c.innerHTML = arenaView({ repos: data.repos, epics: data.epics }); }
  else epicView();
}

const compState = () => { const t = $('msg'); return { foc: !!t && document.activeElement === t, caret: t ? t.selectionStart : 0 }; };

export function epicView() {
  const e = data.epic;
  if (!e) return;
  const st = compState();
  const ag = S.tab === 'agent';
  renderBar();
  const c = center();
  c.classList.toggle('flush', ag);
  if (ag) {
    if (!$('agentHost')) c.innerHTML = '<div id="agentHost" role="tabpanel"></div>';
    renderAgent(st);
  } else {
    closeTerm();
    const body = S.tab === 'repos' ? reposView(e, data.config || { home: '~/.icm' })
      : S.tab === 'files' ? filesView(e)
      : overview(e, { tl: S.tl, fresh: S.fresh, madd: S.madd });
    c.innerHTML = `<div class="page" role="tabpanel">${body}</div>`;
    // Show the new leaf, else today, a third of the way down the timeline box.
    const w = $('tlw'), n = $('tlFresh') || $('tlNow');
    if (w && n) w.scrollTop = Math.max(0, n.offsetTop - w.clientHeight / 3);
    if (S.madd) $('mT')?.focus();
  }
  S.fresh = null;
}

function grow(t) { t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight, 180) + 'px'; }

export function renderAgent(st = compState()) {
  const host = $('agentHost'), e = data.epic;
  if (!host || !e) return;
  const x = curSession(e);
  if (!x) { host.innerHTML = ''; return; }
  S.cur[e.id] = x.id;
  host.dataset.sl = S.sl;
  const old = $('thr'), key = `${x.id}:${x.msgs.length}`;
  const stick = !old || S.thrKey !== key || nearBottom(old);
  const top = old ? old.scrollTop : 0;
  S.thrKey = key;
  host.innerHTML = agentHTML(e, x, { sl: S.sl, draft: draft(x.id), renaming: S.renaming === x.id, pm: pm(), model: model() });
  if (x.mode === 'term') mountTerm($('xt'), e.id, x.id); else closeTerm();
  const t = $('msg');
  if (t) { grow(t); if (st.foc) { t.focus(); t.setSelectionRange(st.caret, st.caret); } }
  const r = $('renIn');
  if (r) { r.focus(); r.select(); }
  const th = $('thr'), sb = $('sbtn');
  th.scrollTop = stick ? th.scrollHeight : top;
  if (sb) {
    const f = () => sb.classList.toggle('on', !nearBottom(th));
    th.onscroll = f;
    f();
  }
}

/* The composer options: kept in localStorage for all sessions. */
const PMS = ['ask', 'edits', 'plan', 'auto'];
const pm = () => (PMS.includes(local.get('icm.pm', 'edits')) ? local.get('icm.pm', 'edits') : 'edits');
const model = () => (local.get('icm.model', '') in MODEL ? local.get('icm.model', '') : '');
const setPm = v => { local.set('icm.pm', v); renderAgent(); };
const nextPm = () => setPm(PMS[(PMS.indexOf(pm()) + 1) % PMS.length]);

/** Sends a text from a card or a button, with the composer options. */
/** The allow rules that the user gave for every run of one session. */
const allowKey = (epic, id) => `icm.allow.${epic}/${id}`;
export function sessionAllow(epic, id) {
  try { const v = JSON.parse(local.get(allowKey(epic, id), '[]')); return Array.isArray(v) ? v.filter(r => typeof r === 'string') : []; } catch { return []; }
}
function setSessionAllow(epic, id, rules) { local.set(allowKey(epic, id), JSON.stringify([...new Set(rules)])); }

async function sendText(text, extra = {}) {
  const e = data.epic, x = curSession(e);
  const busy = x.state === 'busy';
  const allow = [...new Set([...sessionAllow(e.id, x.id), ...(extra.allow || [])])];
  const opts = { mode: pm(), ...(model() ? { model: model() } : {}), ...extra, ...(allow.length ? { allow } : {}) };
  const y = await call('send_message', { epic: e.id, session: x.id, text, ...opts });
  putSession(y);
  if (busy) toast('Queued', 'Runs when this step ends');
  epicView();
}

/** The model menu. */
function modelMenu(btn) {
  return openMenu(btn || $('msg'), [{ lbl: 'Model' }, ...Object.entries(MODEL).map(([k, t]) => ({
    i: k === model() ? 'check' : 'dot', t, run: () => { local.set('icm.model', k); renderAgent(); $('msg')?.focus(); },
  }))]);
}

/** Puts file paths into the draft as @ mentions, for the claude CLI. */
function mention(paths) {
  const x = curSession(), d = draft(x.id);
  const at = paths.map(p => '@' + (/\s/.test(p) ? `"${p}"` : p)).join(' ');
  setDraft(x.id, (d.trim() ? d.trimEnd() + ' ' : '') + at + ' ');
  renderAgent();
  $('msg')?.focus();
}

const IMG_EXT = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/gif': 'gif', 'image/webp': 'webp' };
/** A File as base64, without the `data:` head. */
const toBase64 = f => new Promise((res, rej) => {
  const r = new FileReader();
  r.onload = () => res(String(r.result).split(',')[1] || '');
  r.onerror = () => rej(r.error);
  r.readAsDataURL(f);
});

/** Saves pasted images in uploads/ and puts them in the draft as @ mentions. */
export async function pasteImages(files) {
  const e = data.epic, paths = [];
  for (const f of files) {
    const ext = IMG_EXT[f.type];
    if (!ext) { toast('Image not pasted', `${f.type || 'This type'} is not PNG, JPEG, GIF or WebP`, 'warning'); continue; }
    if (f.size > 20e6) { toast('Image not pasted', 'The image is larger than 20 MB', 'warning'); continue; }
    const u = await call('paste_image', { epic: e.id, ext, data: await toBase64(f) });
    paths.push(`uploads/${u.n}`);
  }
  if (!paths.length) return;
  mention(paths);
  toast(paths.length > 1 ? `${paths.length} images pasted` : 'Image pasted', `Saved to uploads/ · Claude reads ${paths.length > 1 ? 'them' : 'it'} with your message`, 'success');
}

/** True when the thread shows its end, so new text may scroll it. */
const nearBottom = th => th.scrollHeight - th.scrollTop - th.clientHeight < 80;

/** The session list without the live run, to see if only the run changed. */
const shape = list => JSON.stringify(list.map(x => ({ ...x, run: !!x.run })));

/** Replaces only the live part of the open busy session. False when it cannot. */
function patchLive(x) {
  const live = $('live'), th = $('thr');
  if (!live || !th || x.state !== 'busy' || x.mode === 'term') return false;
  const stick = nearBottom(th);
  live.outerHTML = liveHTML(x);
  if (stick) th.scrollTop = th.scrollHeight;
  return true;
}

/** Re-renders after a background change, but not while the user types. */
function refresh() {
  renderBar();
  const typing = document.activeElement?.closest?.('#center input');
  if (typing) return;
  if (S.view === 'epic') epicView(); else render();
}

/* ===================== router ===================== */
export async function go(o) {
  Object.assign(S, o);
  try {
    if (S.view === 'epic') {
      S.tl = 'ms';
      S.madd = false;
      S.renaming = null;
      local.set('icm-last', S.epic);
      if (!data.epic || data.epic.id !== S.epic) data.epic = null;
      await loadEpic(S.epic);
      if (S.tab === 'agent') await ensureSession();
    } else {
      local.set('icm-last', '');
      data.epic = null;
      await loadEpics();
    }
  } catch (err) {
    fail(err);
    if (S.view === 'epic' && !data.epic) { S.view = 'home'; local.set('icm-last', ''); }
  }
  render();
  center().scrollTop = 0;
  if (S.view === 'epic' && S.tab === 'repos') refreshRepoStatus();
}

/** The agent tab always shows a session: make one when there is none. */
async function ensureSession() {
  const e = data.epic;
  if (e && !e.sessions.length) { const x = await call('create_session', { epic: e.id }); putSession(x); S.cur[e.id] = x.id; }
}

async function refreshRepoStatus() {
  const e = data.epic;
  if (!e) return;
  try {
    const st = await call('epic_repo_status', { epic: e.id });
    if (data.epic === e) { e.prs = st; if (S.tab === 'repos') refresh(); }
  } catch { /* the status stays as it was */ }
}

async function openTab(t) {
  S.tab = t;
  if (t === 'agent') { try { await ensureSession(); } catch (err) { fail(err); } }
  epicView();
  center().scrollTop = 0;
  if (t === 'agent') $('msg')?.focus();
  if (t === 'repos') refreshRepoStatus();
}

/* ===================== actions ===================== */
async function newEpic() {
  const v = await newEpicDlg(data.repos);
  if (!v) return;
  const e = await call('create_epic', v);
  toast('Epic created', `epics/${e.id}`, 'success');
  data.epic = e;
  await go({ view: 'epic', epic: e.id, tab: 'overview' });
}

async function linkRepo() {
  const e = data.epic, left = data.repos.filter(r => !e.repos.includes(r.id));
  const ids = await linkDlg(left);
  if (!ids) return;
  await call('link_repos', { epic: e.id, ids });
  toast(ids.length > 1 ? 'Repos linked' : 'Repo linked', 'Each session gets its own worktree', 'success');
  await loadEpic(e.id);
  epicView();
}

const browseFolder = isTauri() ? async () => {
  const { open } = await import('@tauri-apps/plugin-dialog');
  return open({ directory: true, multiple: false });
} : null;

async function addRepoDlg() {
  const v = await repoDlg(browseFolder);
  if (v) await addRepos([v.path], v.role);
}

/** Adds repos to the arena. Used by the dialog and by drag and drop. */
async function addRepos(paths, role = '') {
  const added = await arenaDrop(paths, { call, role });
  for (const r of added) {
    if (r.error) toast(/already exists/.test(r.error) ? 'Already in the arena' : 'Not added', r.error.replace(/^[a-z ]+: /, ''), 'warning');
    else toast('Repo added', `${r.repo.id} · git repo found`, 'success');
  }
  await Promise.all([loadRepos(), loadEpics()]);
  render();
}

async function uploadPaths(paths) {
  const e = data.epic;
  if (!e || !paths.length) return;
  const ups = await filesDrop(paths, { call, epic: e.id });
  toast(ups.length > 1 ? `${ups.length} files uploaded` : 'File uploaded', 'Saved to uploads/', 'success');
  await loadEpic(e.id);
  epicView();
}

async function setStatus(status) {
  const e = data.epic;
  data.epic = await call('set_epic_status', { id: e.id, status });
  await loadEpics();
  render();
}

/** Opens the Add milestone form over the timeline. */
function addMilestone() {
  S.tab = 'overview';
  S.madd = true;
  if (S.tl && S.tl !== 'ms') S.tl = 'ms';
  epicView();
}

/** Saves the form. The date is today unless the user changed it. */
async function saveMilestone() {
  const e = data.epic, title = ($('mT')?.value || '').trim(), date = $('mD')?.value || today();
  if (!title) return $('mT')?.focus();
  const ev = await call('add_milestone', { epic: e.id, title, date, planned: date > today() });
  S.madd = false;
  S.fresh = evKey(ev);
  await loadEpic(e.id);
  return epicView();
}

/** Deletes a leaf. The toast has an Undo button that puts it back in its place. */
async function deleteLeaf(i) {
  const e = data.epic, ev = e.events[i];
  if (!ev) return;
  await call('delete_event', { epic: e.id, index: i, event: ev });
  await loadEpic(e.id);
  epicView();
  toast('Deleted', ev.t, '', '', {
    label: 'Undo',
    run: async () => {
      await call('restore_event', { epic: e.id, index: i, event: ev });
      S.fresh = evKey(ev);
      await loadEpic(e.id);
      epicView();
    },
  });
}

async function setTasks(cmd, args) {
  data.epic.tasks = await call(cmd, { epic: data.epic.id, ...args });
  epicView();
}

/** Shows a new sync state in the open Settings dialog. */
const showSync = s => { const el = $('sSync'); if (el) el.innerHTML = syncPart(s); };

async function syncNow() {
  const s = await call('sync_now');
  if (s.enabled) toast('Synced', s.remote ? `${s.remote} is up to date` : 'The workspace is pushed', 'success');
  else toast('Saved on this computer', 'Connect GitHub in Settings to push', 'success');
  showSync(s);
  return s;
}

/** Runs `gh repo create` for the workspace. Only from the Settings button. */
async function connectGithub() {
  const s = await call('connect_github', { private: $('sPriv') ? $('sPriv').checked : true });
  toast('Connected to GitHub', s.remote ? `${s.remote} · private: ${$('sPriv')?.checked === false ? 'no' : 'yes'}` : 'The workspace is pushed', 'success');
  showSync(s);
  return s;
}

/** Settings dialog: root, branch template, PR base, claude path, sync. */
async function settings() {
  const [cfg, sync] = await Promise.all([call('get_config'), call('sync_status').catch(() => null)]);
  data.config = cfg;
  const v = await settingsDlg(cfg, sync, browseFolder);
  if (!v) return;
  data.config = await call('set_config', { config: { ...cfg, ...v } });
  toast('Settings saved', 'Saved to config.json', 'success');
  if (v.root !== cfg.root) await go({ view: 'home' });
  else render();
}

/** Disables a button while its call runs. */
async function busyBtn(btn, fn) {
  if (btn) btn.disabled = true;
  try { return await fn(); } finally { if (btn) btn.disabled = false; }
}

async function sessionCall(cmd, extra = {}) {
  const e = data.epic, x = curSession(e);
  const y = await call(cmd, { epic: e.id, session: x.id, ...extra });
  putSession(y);
  return y;
}

/** Opens the in-app viewer on one deliverable or upload. */
export async function viewFile(kind, name) {
  const p = await call('read_file', { epic: data.epic.id, kind, name });
  const dlg = $('dView');
  $('fView').innerHTML = viewer(p, kind);
  if (!dlg.open) dlg.showModal();
  dlg.querySelector('.fv-body').scrollTop = 0;
}

export async function act(a, arg, btn) {
  const e = data.epic;
  switch (a) {
    case 'home': return go({ view: 'home' });
    case 'arena': return go({ view: 'arena' });
    case 'open': return go({ view: 'epic', epic: arg, tab: 'overview' });
    case 'filter': S.filter = arg; return render();
    case 'tab': return openTab(arg);
    case 'tl': S.tl = arg || null; return epicView();
    case 'sl': S.sl = S.sl === 'open' ? 'closed' : 'open'; return renderAgent();
    case 'switch': return openMenu(btn, [{ lbl: 'Epics' }, ...data.epics.map(x => ({ h: av(18), on: x.id === e?.id, t: x.name, k: x.needs ? `${x.needs} needs you` : '', run: () => go({ view: 'epic', epic: x.id, tab: S.tab }) })), '-',
      { i: 'grid', t: 'All epics', run: () => go({ view: 'home' }) }, { i: 'plus', t: 'New epic', run: () => newEpic().catch(fail) }]);
    case 'palette': closeMenu(); return openPal();
    case 'newEpic': return newEpic();
    case 'linkRepo': return linkRepo();
    case 'addRepo': return addRepoDlg();
    case 'sync': return syncNow();
    case 'settings': closeMenu(); return settings();
    case 'update': return checkForUpdate({ quiet: false });
    case 'setSync': return busyBtn(btn, syncNow);
    case 'setConnect': return busyBtn(btn, connectGithub);
    case 'addMs': return addMilestone();
    case 'msCancel': S.madd = false; return epicView();
    case 'evDel': return deleteLeaf(+arg);
    case 'rmTask': return setTasks('remove_task', { index: +arg });
    case 'rmNote': {
      data.epic.notes = await call('remove_note', { epic: e.id, index: +arg });
      toast('Note removed', 'Saved to notes.md');
      return epicView();
    }
    case 'mainhtml': {
      await call('open_main_html', { epic: e.id });
      return toast('main.html', `Rendered from epic.yaml and history.jsonl · ${plural(e.events.length, 'event')}`);
    }
    case 'theme': return openMenu(btn, [{ lbl: 'Theme' }, ...[['light', 'sun', 'Light'], ['dark', 'moon', 'Dark'], ['system', 'monitor', 'System']].map(([t, i, l]) => ({ i, t: l, k: theme === t ? '✓' : '', run: () => applyTheme(t) }))]);
    case 'epicMenu': return openMenu(btn, [
      e.status === 'paused' ? { i: 'play', t: 'Resume epic', run: () => setStatus('active').catch(fail) } : { i: 'pause', t: 'Pause epic', run: () => setStatus('paused').catch(fail) },
      { i: 'flag', t: 'Add milestone', run: addMilestone },
      { i: 'folder', t: 'Open epic folder', run: () => call('open_epic_folder', { id: e.id }).catch(fail) },
      { i: 'cloud', t: 'Sync now', run: () => syncNow().catch(fail) }, '-',
      e.status === 'done' ? { i: 'play', t: 'Reopen epic', run: () => setStatus('active').catch(fail) } : { i: 'check', t: 'Mark as done', run: () => setStatus('done').catch(fail) }]);
    case 'repoMenu': return openMenu(btn, [
      { i: 'ext', t: 'View branch on GitHub', run: () => call('open_branch_on_github', { epic: e.id, repo: arg }).catch(fail) }, '-',
      { i: 'x', t: 'Unlink repo', v: 'danger', run: async () => { try { await call('unlink_repo', { epic: e.id, id: arg }); toast('Repo unlinked', arg); await loadEpic(e.id); epicView(); } catch (err) { fail(err); } } }]);
    case 'arenaMenu': return openMenu(btn, [
      { i: 'trash', t: 'Remove from arena', v: 'danger', run: async () => { try { await call('remove_repo', { id: arg }); toast('Repo removed', `${arg} · the folder stays on disk`); await loadRepos(); render(); } catch (err) { fail(err); } } }]);
    case 'fileMenu': {
      const f = e.files[+arg];
      const fc = cmd => call(cmd, { epic: e.id, kind: 'deliverable', name: f.n }).catch(fail);
      return openMenu(btn, [
        { i: 'file', t: 'View', run: () => viewFile('deliverable', f.n).catch(fail) },
        { i: 'ext', t: 'Open in default app', run: () => fc('open_file') }, { i: 'folder', t: 'Show in folder', run: () => fc('reveal_file') }, '-',
        { i: 'trash', t: 'Remove', v: 'danger', run: async () => { try { await call('remove_file', { epic: e.id, kind: 'deliverable', name: f.n }); await loadEpic(e.id); epicView(); } catch (err) { fail(err); } } }]);
    }
    case 'view': { const f = parseFileArg(arg); return viewFile(f.kind, f.name); }
    case 'fOpen': return call('open_file', { epic: e.id, ...parseFileArg(arg) });
    case 'fReveal': return call('reveal_file', { epic: e.id, ...parseFileArg(arg) });
    case 'mkDel': {
      const u = e.uploads[+arg];
      await call('make_deliverable', { epic: e.id, name: u.n, purpose: '' });
      await loadEpic(e.id);
      epicView();
      return $('pur0')?.focus();
    }
    case 'ses': S.cur[e.id] = arg; S.renaming = null; return renderAgent();
    case 'newSes': {
      const x = await call('create_session', { epic: e.id });
      putSession(x);
      S.cur[e.id] = x.id;
      S.tab = 'agent';
      epicView();
      return $('msg')?.focus();
    }
    case 'sesMenu': {
      const x = curSession(e);
      return openMenu(btn, [
        { i: 'edit', t: 'Rename', run: () => { S.renaming = x.id; renderAgent(); } },
        x.mode === 'term' ? { i: 'chat', t: 'Open in calm view', run: () => act('mode', 'calm').catch(fail) } : { i: 'term', t: 'Open in terminal', run: () => act('mode', 'term').catch(fail) }, '-',
        { i: 'trash', t: 'Close session', v: 'danger', run: async () => {
          try {
            await call('delete_session', { epic: e.id, session: x.id });
            e.sessions = e.sessions.filter(y => y.id !== x.id);
            S.cur[e.id] = e.sessions[0]?.id;
            await ensureSession();
            epicView();
          } catch (err) { fail(err); }
        } }]);
    }
    case 'mode': await sessionCall('set_session_mode', { mode: arg }); return renderAgent();
    case 'sugg': { const x = curSession(e); setDraft(x.id, arg); renderAgent(); return $('msg')?.focus(); }
    case 'ctx': {
      const opts = ['AGENTS.md', 'notes.md', 'history.jsonl', ...e.files.map(f => f.n)];
      return openMenu(btn, [{ lbl: 'Add context' }, ...opts.map(o => ({ i: 'file', t: o, run: () => {
        const x = curSession(e), d = draft(x.id);
        setDraft(x.id, (d.trim() ? d.trimEnd() + ' ' : '') + '@' + o + ' ');
        renderAgent();
        $('msg')?.focus();
      } }))]);
    }
    case 'stop': await sessionCall('stop_session'); return epicView();
    case 'toBottom': { const th = $('thr'); if (th) th.scrollTop = th.scrollHeight; return undefined; }
    case 'pmode': return nextPm();
    case 'model': return modelMenu(btn);
    case 'copy': {
      const m = curSession(e)?.msgs[+arg];
      if (!m) return undefined;
      await navigator.clipboard.writeText(m.t);
      return toast('Copied');
    }
    case 'again': {
      const msgs = curSession(e).msgs, u = msgs.slice(0, +arg).reverse().find(m => m.w === 'u');
      return u ? sendText(u.t) : undefined;
    }
    case 'todoTasks': {
      const c = (curSession(e).msgs[+arg]?.cards || []).find(k => k.k === 'todos');
      const open = c ? c.items.filter(t => t.s !== 'completed') : [];
      for (const t of open) e.tasks = await call('add_task', { epic: e.id, text: t.t });
      return toast(plural(open.length, 'task') + ' added', 'Saved to tasks.md', 'success');
    }
    case 'planOk': local.set('icm.pm', 'edits'); return sendText('Approved. Go ahead with the plan.', { mode: 'edits' });
    case 'planMore': local.set('icm.pm', 'plan'); renderAgent(); return $('msg')?.focus();
    case 'qPick': return sendText(arg);
    case 'allow':
    case 'allowSes': {
      const c = (curSession(e).msgs[+arg]?.cards || []).find(k => k.k === 'denied');
      if (!c) return undefined;
      // The rules that are still ticked on the card. Without a card in the DOM: all.
      const box = btn?.closest('.perm');
      const rules = box ? [...box.querySelectorAll('input[data-rule]:checked')].map(i => i.dataset.rule) : deniedCard(c).rules;
      if (!rules.length) return toast('Nothing to allow', 'Tick at least one rule', 'warning');
      if (a === 'allowSes') {
        const x = curSession(e);
        setSessionAllow(e.id, x.id, [...sessionAllow(e.id, x.id), ...rules]);
        toast('Allowed in this session', plural(rules.length, 'rule'), 'success');
        return sendText('I allowed it for this session. Go on.');
      }
      return sendText('I allowed it for this run. Go on.', { allow: rules });
    }
    case 'openUrl': return call('open_url', { url: arg });
    case 'attach': {
      if (isTauri()) {
        const p = await import('@tauri-apps/plugin-dialog').then(d => d.open({ multiple: true }));
        return p ? mention([].concat(p)) : undefined;
      }
      const inp = Object.assign(document.createElement('input'), { type: 'file', multiple: true });
      inp.onchange = () => mention([...inp.files].map(f => f.name));
      return inp.click();
    }
    case 'slashPick': {
      const x = curSession(e), [, , where] = SLASH.find(s => s[0] === arg) || [];
      if (where === 'local') { setDraft(x.id, ''); return localCmd(arg, btn); }
      setDraft(x.id, arg + ' ');
      renderAgent();
      return $('msg')?.focus();
    }
    case 'ask': {
      const y = await sessionCall('answer_ask', { approve: arg === 'ok' });
      if (arg === 'ok') {
        const m = [...y.msgs].reverse().find(z => z.w === 'ask');
        const prs = m ? m.prs : [];
        toast(plural(prs.length, 'PR') + ' opened', prs.map(p => `#${p[1]} ${p[0]}`).join(', '), 'success');
      }
      await loadEpic(e.id);
      return epicView();
    }
    default: return undefined;
  }
}

/** `/clear` and `/model` run in the app: the claude CLI has them only in the terminal. */
function localCmd(c, btn) {
  if (c === '/clear') return act('newSes');
  renderAgent();
  return modelMenu(btn);
}

async function send() {
  const e = data.epic, x = curSession(e);
  const v = draft(x.id).trim();
  if (!v) return undefined;
  setDraft(x.id, '');
  if (v === '/clear' || v === '/model') return localCmd(v);
  return sendText(v);
}

/* ===================== live updates ===================== */
const states = new Map();

/** Remembers session states; tells the user when a run ends elsewhere. */
function track(epic, sessions, notifyUser) {
  for (const x of sessions) {
    const k = `${epic}/${x.id}`, prev = states.get(k);
    states.set(k, x.state);
    if (notifyUser && prev === 'busy' && (x.state === 'needs' || x.state === 'done')) finished(epic, x);
  }
}

function finished(epic, x) {
  const here = S.view === 'epic' && S.epic === epic && S.tab === 'agent' && S.cur[epic] === x.id;
  const name = data.epics.find(s => s.id === epic)?.name ?? (data.epic?.id === epic ? data.epic.name : epic);
  const needs = x.state === 'needs';
  if (!here) toast(`${x.name} · ${name}`, needs ? 'Needs your approval' : 'Finished', needs ? 'warning' : 'success', epic);
  // The native notification shows only when the window has no focus.
  const n = notice(x, name);
  if (n) notify(n.title, n.body);
}

const refreshSummaries = debounce(async () => {
  try { await loadEpics(); } catch { return; }
  if (S.view === 'home') refresh(); else renderBar();
}, 150);

export async function onAgentUpdate({ epic }) {
  let sessions;
  try { sessions = await call('list_sessions', { epic }); } catch { return; }
  track(epic, sessions, true);
  if (data.epic && data.epic.id === epic) {
    const same = shape(data.epic.sessions || []) === shape(sessions);
    data.epic.sessions = sessions;
    if (S.view === 'epic') {
      const x = S.tab === 'agent' ? curSession(data.epic) : null;
      if (x && same && patchLive(x)) { /* only the streamed text or the steps changed */ }
      else if (S.tab === 'agent') { renderBar(); renderAgent(); }
      else if (S.tab === 'overview') refresh();
      else renderBar();
    }
  }
  refreshSummaries();
}

let touched = new Set();
const flushChanged = debounce(async () => {
  const t = touched;
  touched = new Set();
  try {
    const jobs = [loadEpics()];
    if (t.has(null)) jobs.push(loadRepos(), loadConfig());
    if (S.view === 'epic' && data.epic && (t.has(null) || t.has(data.epic.id))) jobs.push(loadEpic(data.epic.id));
    await Promise.all(jobs);
  } catch { return; }
  if (S.view === 'epic' && S.tab === 'agent') { renderBar(); renderAgent(); } else refresh();
}, 120);

export function onWorkspaceChanged({ epic }) {
  touched.add(epic ?? null);
  flushChanged();
}

/* ===================== drag and drop ===================== */
/** The drop zone and handler of the active view, or null. */
export function dropTarget() {
  if (S.view === 'arena') return { zone: 'aDrop', run: paths => addRepos(paths) };
  if (S.view === 'epic' && S.tab === 'files') return { zone: 'fDrop', run: uploadPaths };
  return null;
}

async function setupDragDrop() {
  if (isTauri()) {
    // Tauri gives real paths; HTML5 drops are off when its handler is on.
    const { getCurrentWebview } = await import('@tauri-apps/api/webview');
    await getCurrentWebview().onDragDropEvent(ev => {
      const p = ev.payload, t = dropTarget(), z = t && $(t.zone);
      if (p.type === 'enter' || p.type === 'over') z?.classList.add('hot');
      else if (p.type === 'leave') z?.classList.remove('hot');
      else if (p.type === 'drop') { z?.classList.remove('hot'); if (t && p.paths?.length) t.run(p.paths).catch(fail); }
    });
    return;
  }
  // Browser: HTML5 drop on the zone. Only names are known.
  ['dragover', 'dragleave', 'drop'].forEach(type => document.addEventListener(type, ev => {
    const z = ev.target.closest && ev.target.closest('#fDrop,#aDrop');
    if (!z) return;
    ev.preventDefault();
    z.classList.toggle('hot', type === 'dragover');
    if (type !== 'drop') return;
    const t = dropTarget();
    if (!t) return;
    const dt = ev.dataTransfer;
    const names = z.id === 'aDrop'
      ? [...(dt.items || [])].map(i => i.webkitGetAsEntry && i.webkitGetAsEntry()).filter(Boolean).map(x => x.name)
      : [];
    const list = names.length ? names : [...(dt.files || [])].map(f => f.name);
    if (list.length) t.run(list).catch(fail);
  }));
}

/* ===================== events ===================== */
let wired = false;
let dragWired = false;

function wire() {
  if (wired) return;
  wired = true;
  onToastGo(id => go({ view: 'epic', epic: id, tab: 'agent' }));
  initPalette(() => ({
    epics: data.epics,
    epic: S.view === 'epic' ? data.epic : null,
    theme,
    canUpdate: isTauri(),
    go,
    act: (a, arg) => act(a, arg).catch(fail),
    newEpic: () => newEpic().catch(fail),
    selectSession: id => { S.cur[data.epic.id] = id; openTab('agent'); },
    applyTheme,
  }));

  document.addEventListener('click', ev => {
    if (menuClick(ev.target)) return;
    const b = ev.target.closest('[data-act]');
    if (!ev.target.closest('#menu') && !(b && b === menuOwner())) closeMenu();
    if (b && !b.closest('#menu')) Promise.resolve(act(b.dataset.act, b.dataset.arg, b)).catch(fail);
    // A click on a file row, outside its buttons and inputs, opens the viewer.
    const row = !b && ev.target.closest('[data-view]');
    if (row && !ev.target.closest('input,button,a,label')) act('view', row.dataset.view).catch(fail);
    // Tauri: "browse" uses the native dialog, so the app gets real paths.
    const drop = ev.target.closest('#fDrop');
    if (drop && isTauri()) {
      ev.preventDefault();
      import('@tauri-apps/plugin-dialog').then(d => d.open({ multiple: true })).then(p => p && uploadPaths([].concat(p))).catch(fail);
    }
  });

  document.addEventListener('submit', ev => {
    if (ev.target.id === 'mAdd') { ev.preventDefault(); saveMilestone().catch(fail); return; }
    if (ev.target.id !== 'comp') return;
    ev.preventDefault();
    send().catch(fail);
  });

  document.addEventListener('input', ev => {
    if (ev.target.id !== 'msg') return;
    const x = curSession();
    if (!x) return;
    setDraft(x.id, ev.target.value);
    grow(ev.target);
    const sl = $('slash');
    if (sl) sl.innerHTML = slashHTML(ev.target.value);
    const s = $('sendBtn');
    if (s) s.disabled = !ev.target.value.trim();
  });

  document.addEventListener('keydown', ev => {
    const mod = ev.metaKey || ev.ctrlKey, k = ev.key.toLowerCase();
    if (mod && k === 'k') { ev.preventDefault(); closeMenu(); return togglePal(); }
    if (mod && k === 'b' && S.view === 'epic' && S.tab === 'agent') { ev.preventDefault(); return act('sl'); }
    if (mod && k === 'i' && S.view === 'epic') { ev.preventDefault(); return act('tab', 'agent'); }
    if (menuKey(ev)) return undefined;
    const id = ev.target.id;
    if (id === 'msg' && ev.key === 'Tab' && ev.shiftKey) { ev.preventDefault(); return nextPm(); }
    if (id === 'msg' && ev.key === 'Tab' && $('slash')?.firstElementChild) {
      // Tab completes the first command of the / menu.
      const b = $('slash').querySelector('[data-act=slashPick]');
      if (b) { ev.preventDefault(); return act('slashPick', b.dataset.arg, b); }
    }
    if (id === 'msg' && ev.key === 'Enter' && !ev.shiftKey && !ev.isComposing) { ev.preventDefault(); return $('comp').requestSubmit(); }
    if (ev.key === 'Escape' && ev.target.closest?.('#mAdd')) { S.madd = false; return epicView(); }
    if (id === 'taskIn' && ev.key === 'Enter') {
      const v = ev.target.value.trim();
      if (!v) return undefined;
      return setTasks('add_task', { text: v }).then(() => $('taskIn')?.focus()).catch(fail);
    }
    if (id === 'noteIn' && ev.key === 'Enter') {
      const v = ev.target.value.trim();
      if (!v) return undefined;
      return call('add_note', { epic: data.epic.id, text: v }).then(notes => {
        data.epic.notes = notes;
        toast('Note added', 'Saved to notes.md', 'success');
        epicView();
        $('noteIn')?.focus();
      }).catch(fail);
    }
    if (ev.target.dataset && ev.target.dataset.pur !== undefined && ev.key === 'Enter') {
      const f = data.epic.files[+ev.target.dataset.pur];
      return call('set_purpose', { epic: data.epic.id, name: f.n, purpose: ev.target.value.trim() || 'No purpose given' }).then(nf => {
        Object.assign(f, nf);
        toast('Saved', 'deliverables.yaml updated', 'success');
        epicView();
      }).catch(fail);
    }
    if (id === 'renIn' && (ev.key === 'Enter' || ev.key === 'Escape')) {
      ev.preventDefault();
      const v = ev.target.value.trim();
      S.renaming = null;
      if (ev.key === 'Escape' || !v) return renderAgent();
      return sessionCall('rename_session', { name: v }).then(() => renderAgent()).catch(fail);
    }
    return undefined;
  });

  // An image pasted in the message box is saved in uploads/ and mentioned.
  document.addEventListener('paste', ev => {
    if (ev.target.id !== 'msg' || !data.epic) return;
    const imgs = [...(ev.clipboardData?.items || [])].filter(i => i.kind === 'file' && i.type.startsWith('image/')).map(i => i.getAsFile()).filter(Boolean);
    if (!imgs.length) return;
    ev.preventDefault();
    pasteImages(imgs).catch(fail);
  });

  document.addEventListener('focusout', ev => {
    if (ev.target.id === 'renIn' && S.renaming) { S.renaming = null; setTimeout(() => renderAgent(), 0); }
  });

  document.addEventListener('change', ev => {
    if (ev.target.dataset?.task !== undefined) {
      setTasks('set_task', { index: +ev.target.dataset.task, done: ev.target.checked }).catch(fail);
      return;
    }
    if (ev.target.id !== 'fIn') return;
    const names = [...ev.target.files].map(f => f.name);
    ev.target.value = '';
    if (names.length) uploadPaths(names).catch(fail);
  });
}

const TABS = ['overview', 'agent', 'repos', 'files'];
/** `#epic/<id>/<tab>` or `#arena` at start, or null. */
export function deepLink(hash) {
  if (hash === '#arena') return { view: 'arena' };
  const m = /^#epic\/([A-Za-z0-9_-][\w.-]*)(?:\/(\w+))?$/.exec(hash || '');
  return m ? { epic: m[1], tab: TABS.includes(m[2]) ? m[2] : 'overview' } : null;
}

/** Starts the app: loads data, wires events, reopens the last epic. */
export async function start() {
  applyTheme(theme, { save: false });
  wire();
  try {
    await Promise.all([loadConfig(), loadRepos(), loadEpics()]);
  } catch (err) {
    fail(err);
  }
  // In Tauri the saved config is the source of the theme.
  const ct = data.config?.theme;
  if (isTauri() && THEMES.includes(ct) && ct !== theme) applyTheme(ct, { save: false });
  await on('workspace://changed', onWorkspaceChanged);
  await on('agent://update', onAgentUpdate);
  if (!dragWired) { dragWired = true; setupDragDrop().catch(() => {}); }
  const link = deepLink(location.hash);
  const last = local.get('icm-last', '');
  if (link?.view === 'arena') await go({ view: 'arena' });
  else if (link && data.epics.some(x => x.id === link.epic)) await go({ view: 'epic', ...link });
  else if (data.epics.some(x => x.id === last)) await go({ view: 'epic', epic: last, tab: 'overview' });
  else await go({ view: 'home' });
  // Look for a new version a little after start, then every six hours.
  if (isTauri() && !updateTimer) {
    setTimeout(() => checkForUpdate(), 4000);
    updateTimer = setInterval(() => checkForUpdate(), 6 * 60 * 60 * 1000);
  }
}

let updateTimer = null;

