// Epic overview: header, stats, the vertical timeline and notes.
import { I } from '../icons.js';
import { esc, fmt, prog, needsOf, evKey, today as todayFn } from '../util.js';
import { av, ra, stBadge, KIND } from './parts.js';

/**
 * @param {object} e  Epic
 * @param {object} o
 * @param {string|null} [o.tl]    timeline kind filter
 * @param {string|null} [o.fresh] key of the event to flash
 * @param {string} [o.today]
 */
export function overview(e, { tl = null, fresh = null, today = todayFn() } = {}) {
  const ms = e.events.filter(x => x.k === 'ms'), msd = ms.filter(x => !x.plan).length;
  const open = Object.values(e.prs).filter(p => p.s === 'open').length;
  const ns = needsOf(e.sessions);
  const evs = e.events.filter(x => !tl || x.k === tl);
  const p = prog(e, today);
  let side = 0, nowDone = false, rows = '';
  for (const x of evs) {
    if (!nowDone && x.d > today) { rows += `<div class="now"><span>Today · ${fmt(today)}</span></div>`; nowDone = true; }
    const k = KIND[x.k] || KIND.man;
    side ^= 1;
    rows += `<div class="ev ${side ? 'L' : 'R'}${x.plan ? ' plan' : ''}${fresh && evKey(x) === fresh ? ' fresh' : ''}"><span class="pin" style="--c:${k.c}">${I(k.i)}</span>
      <div class="evc"><time>${fmt(x.d)}</time><b>${esc(x.t)}</b>${x.s ? `<span>${esc(x.s)}</span>` : ''}${x.plan && x.k === 'ms' ? `<button class="done" data-size="sm" data-variant="ghost" data-act="doneMs" data-arg="${esc(x.t)}">${I('check')}Mark done</button>` : ''}</div></div>`;
  }
  if (!nowDone) rows += `<div class="now"><span>Today · ${fmt(today)}</span></div>`;
  return `<div class="phead">${av(48)}<div class="t"><h1>${esc(e.name)}${stBadge(e.status)}</h1>
      <div class="meta">${I('calendar')}Started ${fmt(e.start)}<span class="sep">·</span>Target ${fmt(e.end)}<span class="sep">·</span><span class="ras">${e.repos.map(ra).join('')}</span></div></div>
      <button data-size="sm" data-act="mainhtml">${I('ext')}main.html</button>
      <button class="icon" data-size="sm" data-variant="ghost" data-act="epicMenu" aria-label="Epic actions">${I('more')}</button></div>
    <div class="card stats">
      <div class="stat"><small>${I('trend')}Progress</small><span class="v">${p}%</span><progress max="100" value="${p}"></progress></div>
      <div class="stat"><small>${I('flag')}Milestones</small><span class="v">${msd}<small>of ${ms.length}</small></span></div>
      <div class="stat"><small>${I('pr')}Open PRs</small><span class="v">${open}</span></div>
      <div class="stat"><small>${I('spark')}Sessions</small><span class="v">${e.sessions.length}${ns ? `<small style="color:var(--warning)">${ns} needs you</small>` : ''}</span></div>
    </div>
    <div class="ovgrid">
      <section>
        <div class="shead"><h2>${I('history')}Timeline</h2>
          <div class="seg" role="group" aria-label="Event type"><button data-act="tl" data-arg="" aria-pressed="${!tl}">All</button>${Object.entries(KIND).map(([k, v]) => `<button data-act="tl" data-arg="${k}" aria-pressed="${tl === k}">${v.l}</button>`).join('')}</div>
          <button data-size="sm" data-act="addMs">${I('plus')}Milestone</button></div>
        <div class="tlw"><div class="tl">
          <div class="cap"><i></i><span><b>Start</b> · ${fmt(e.start)}</span></div>
          ${rows}
          <div class="cap end"><i></i><span><b>Target</b> · ${fmt(e.end)}</span></div>
        </div></div>
      </section>
      <aside>
        <div class="shead"><h2>${I('edit')}Notes</h2></div>
        ${e.notes.length ? `<ul class="notes">${e.notes.map((n, i) => `<li><span>${esc(n)}</span><button class="icon rm" data-size="sm" data-variant="ghost" data-act="rmNote" data-arg="${i}" aria-label="Remove note ${i + 1}" title="Remove note">${I('x')}</button></li>`).join('')}</ul>` : ''}
        <input id="noteIn" placeholder="Add a note" autocomplete="off" aria-label="Add a note">
      </aside>
    </div>`;
}
