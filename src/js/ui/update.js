// In-app updates (tauri-plugin-updater). The app checks GitHub Releases for a
// signed new version and shows a small popup. "Update" downloads it,
// installs it and restarts the app.
import { I } from '../icons.js';
import { esc } from '../util.js';
import { call, isTauri } from '../api.js';
import { toast } from './toast.js';

const close = () => document.getElementById('upd')?.remove();

function popup(inner) {
  close();
  const el = document.createElement('div');
  el.id = 'upd';
  el.className = 'upd';
  el.setAttribute('role', 'dialog');
  el.setAttribute('aria-label', 'Update');
  el.innerHTML = inner;
  document.body.append(el);
  return el;
}

const card = (title, msg, buttons) =>
  `<span class="ut">${I('pkg')}</span><div class="ub"><b>${esc(title)}</b><small>${esc(msg)}</small><div class="ua">${buttons}</div></div>`;

/**
 * Checks for a new version. Shows the popup when there is one.
 * Resolves the update or null. Never throws.
 */
export async function checkForUpdate({
  quiet = true,
  tauri = isTauri(),
  load = () => import('@tauri-apps/plugin-updater'),
  restart = async () => (await import('@tauri-apps/plugin-process')).relaunch(),
  releases = () => call('open_releases'),
  say = toast,
} = {}) {
  if (!tauri) return null;
  let u;
  try {
    u = await (await load()).check();
  } catch (e) {
    if (!quiet) say('Update check failed', String(e?.message || e), 'warn');
    return null;
  }
  if (!u) {
    if (!quiet) say('ICM Epic is up to date', 'You have the latest version.');
    return null;
  }
  const el = popup(card(`ICM Epic ${u.version} is ready`, 'Update and restart. Your epics stay as they are.',
    '<button data-size="sm" data-upd="later">Later</button><button data-size="sm" data-variant="primary" data-upd="go">Update</button>'));
  el.addEventListener('click', async ev => {
    const b = ev.target.closest('[data-upd]');
    if (!b) return;
    const what = b.dataset.upd;
    if (what === 'later') return close();
    if (what === 'releases') { close(); return releases(); }
    if (what !== 'go') return;
    const msg = el.querySelector('small');
    el.querySelector('.ua').innerHTML = '';
    let total = 0, got = 0;
    try {
      await u.downloadAndInstall(e => {
        if (e.event === 'Started') total = e.data?.contentLength || 0;
        if (e.event === 'Progress') got += e.data?.chunkLength || 0;
        msg.textContent = total ? `Downloading… ${Math.min(100, Math.round((got / total) * 100))}%` : 'Downloading…';
      });
      msg.textContent = 'Restarting…';
      await restart();
    } catch {
      msg.textContent = 'The update did not install here. Download it from GitHub.';
      el.querySelector('.ua').innerHTML = '<button data-size="sm" data-upd="later">Close</button><button data-size="sm" data-variant="primary" data-upd="releases">Open releases</button>';
    }
  });
  return u;
}
