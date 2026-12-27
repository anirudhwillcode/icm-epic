// Native notifications (tauri-plugin-notification). The in-app toast is
// separate; this only runs in Tauri, when the window has no focus.
import { isTauri } from '../api.js';

/** The notification for a session that just left `busy`, or null. */
export function notice(x, epicName) {
  if (x.state === 'needs') return { title: `${x.name} needs you`, body: `${epicName}: approve or deny the push` };
  if (x.state === 'done') return { title: `${x.name} finished`, body: epicName };
  return null;
}

/** True when the app window has focus. Asks Tauri, else the document. */
export async function windowFocused(load = () => import('@tauri-apps/api/window')) {
  try {
    const { getCurrentWindow } = await load();
    return await getCurrentWindow().isFocused();
  } catch {
    return document.hasFocus() && !document.hidden;
  }
}

/** Sends a notification. Resolves true when it was sent. Never throws. */
export async function notify(title, body, {
  tauri = isTauri(),
  focused = windowFocused,
  plugin = () => import('@tauri-apps/plugin-notification'),
} = {}) {
  if (!tauri) return false;
  try {
    if (await focused()) return false;
    const n = await plugin();
    let ok = await n.isPermissionGranted();
    if (!ok) ok = (await n.requestPermission()) === 'granted';
    if (!ok) return false;
    n.sendNotification({ title, body });
    return true;
  } catch {
    return false;
  }
}
