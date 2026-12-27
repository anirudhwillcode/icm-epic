// Toasts, bottom right. A toast with an epic opens that epic's agent tab.
import { I } from '../icons.js';
import { esc, $ } from '../util.js';
import { av } from '../views/parts.js';

let goFn = () => {};
/** Sets what a click on an epic toast does. */
export const onToastGo = fn => { goFn = fn; };

export function toast(title, msg = '', v = '', goEpic = '') {
  const host = $('toasts');
  if (!host) return null;
  const el = document.createElement('div');
  el.className = 'toast';
  if (v) el.dataset.variant = v;
  if (goEpic) {
    el.dataset.go = goEpic;
    el.title = 'Open';
    el.onclick = () => { el.remove(); goFn(goEpic); };
  }
  const icon = goEpic ? av(20) : I(v === 'success' ? 'check' : v === 'warning' || v === 'danger' ? 'alert' : 'info');
  el.innerHTML = `${icon}<div><b>${esc(title)}</b>${msg ? `<span>${esc(msg)}</span>` : ''}</div>`;
  host.append(el);
  setTimeout(() => { el.classList.add('out'); setTimeout(() => el.remove(), 220); }, 3800);
  return el;
}
