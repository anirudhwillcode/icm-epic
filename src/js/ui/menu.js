// The one popup menu. Items: {i|h, t, k?, on?, v?, run} or '-' or {lbl}.
import { I } from '../icons.js';
import { esc, $ } from '../util.js';

let menuFor = null;
let items = [];

export const menuOwner = () => menuFor;
export const menuOpen = () => !!$('menu')?.classList.contains('on');

export function openMenu(btn, list) {
  const m = $('menu');
  if (menuFor === btn && m.classList.contains('on')) return closeMenu();
  menuFor = btn;
  items = list;
  m.innerHTML = list.map((it, i) => (it === '-' ? '<hr>' : it.lbl ? `<div class="lbl">${esc(it.lbl)}</div>`
    : `<button role="menuitem" data-mi="${i}" ${it.v ? `data-variant="${it.v}"` : ''}>${it.h || I(it.i || 'dot')}<span class="t">${esc(it.t)}</span>${it.k ? `<span class="k">${esc(it.k)}</span>` : ''}${it.on ? `<span class="k">${I('check')}</span>` : ''}</button>`)).join('');
  m.classList.add('on');
  const r = btn.getBoundingClientRect(), w = m.offsetWidth, h = m.offsetHeight;
  let x = r.right - w;
  if (x < 8) x = r.left;
  let y = r.bottom + 6;
  if (y + h > innerHeight - 8) y = r.top - h - 6;
  m.style.left = Math.max(8, Math.min(x, innerWidth - w - 8)) + 'px';
  m.style.top = Math.max(8, y) + 'px';
  m.querySelector('button')?.focus();
}

export function closeMenu() {
  $('menu')?.classList.remove('on');
  menuFor = null;
}

/** Runs the clicked item. True when the click was on a menu item. */
export function menuClick(target) {
  const mi = target.closest('#menu [data-mi]');
  if (!mi) return false;
  const it = items[+mi.dataset.mi];
  closeMenu();
  if (it && it.run) it.run();
  return true;
}

/** Escape and arrow keys. True when the key was handled. */
export function menuKey(ev) {
  if (!menuOpen()) return false;
  const m = $('menu');
  if (ev.key === 'Escape') {
    const f = menuFor;
    closeMenu();
    f?.focus();
    return true;
  }
  if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
    ev.preventDefault();
    const bs = [...m.querySelectorAll('button')], i = bs.indexOf(document.activeElement);
    bs[(i + (ev.key === 'ArrowDown' ? 1 : -1) + bs.length) % bs.length]?.focus();
    return true;
  }
  return false;
}
