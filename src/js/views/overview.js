// Epic overview: header, stats, the timeline, tasks and notes.
//
// The timeline is one column with the spine on the left. Milestones show
// first. A leaf is a dated note: there is no done state. Start, Today and
// Target sit among the leaves in date order.
import { I } from '../icons.js';
import { esc, fmt, prog, needsOf, evKey, nextMs, today as todayFn } from '../util.js';
import { av, ra, stBadge, KIND } from './parts.js';

/** Kinds that the timeline shows. Agent sessions are not on it. */
const TL = ['ms', 'pr', 'file', 'man'];
/** Old milestones carry a Planned or Done label. It means nothing now. */
const sub = x => (x.k === 'ms' && (x.s === 'Planned' || x.s === 'Done') ? '' : x.s || '');

/**
 * The timeline rows in date order. On one date the order is Start, Today,
 * the leaves in file order, then Target.
 */
function rows(e, evs, { today, fresh }) {
  const items = [
    { d: e.start, o: -1, h: `<div class="cap"><i></i><span><b>Start</b> · ${fmt(e.start)}</span></div>` },
    { d: today, o: 0, h: `<div class="now" id="tlNow"><i></i>Today · ${fmt(today)}</div>` },
    ...evs.map((x, n) => ({ d: x.d, o: 1 + n / 1e6, x })),
    { d: e.end, o: 2, h: `<div class="cap end"><i></i><span><b>Target</b> · ${fmt(e.end)}</span></div>` },
  ].sort((a, b) => a.d.localeCompare(b.d) || a.o - b.o);
  return items.map(it => {
    if (it.h) return it.h;
    const x = it.x, k = KIND[x.k] || KIND.man, i = e.events.indexOf(x), s = sub(x);
    const hot = fresh && evKey(x) === fresh;
    return `<div class="ev${x.d > today ? ' fut' : ''}${hot ? ' fresh' : ''}"${hot ? ' id="tlFresh"' : ''}><span class="pin" style="--c:${k.c}">${I(k.i)}</span>
      <div class="evc"><b>${esc(x.t)}</b><span>${s ? `${esc(s)} · ` : ''}<time>${fmt(x.d)}</time></span></div>
      <button class="del" data-act="evDel" data-arg="${i}" aria-label="Delete: ${esc(x.t)}" title="Delete">${I('trash')}</button></div>`;
  }).join('');
}

const taskRow = (t, i) => `<div class="task${t.done ? ' done' : ''}"><label><input type="checkbox" data-task="${i}"${t.done ? ' checked' : ''}><span>${esc(t.t)}</span></label>
  <button class="icon rm" data-size="sm" data-variant="ghost" data-act="rmTask" data-arg="${i}" aria-label="Remove task: ${esc(t.t)}" title="Remove task">${I('x')}</button></div>`;

function tasks(list) {
  const open = list.map((t, i) => (t.done ? '' : taskRow(t, i))).join('');
  const done = list.map((t, i) => (t.done ? taskRow(t, i) : '')).join('');
  const nd = list.filter(t => t.done).length;
  return `<div class="shead"><h2>${I('todo')}Tasks</h2><span class="faint">${list.length - nd} open</span></div>
    <div class="tasks">${open}${nd ? `<details><summary>${nd} done</summary>${done}</details>` : ''}
      <input id="taskIn" placeholder="Add a task" autocomplete="off" aria-label="Add a task"></div>`;
}

/**
 * @param {object} e  Epic
 * @param {object} o
 * @param {string|null} [o.tl]    kind filter; null is All. Milestones by default.
 * @param {string|null} [o.fresh] key of the leaf to flash
 * @param {boolean} [o.madd]      show the Add milestone form
 * @param {string} [o.today]
 */
export function overview(e, { tl = 'ms', fresh = null, madd = false, today = todayFn() } = {}) {
  const ms = e.events.filter(x => x.k === 'ms'), nx = nextMs(e, today);
  const open = Object.values(e.prs).filter(p => p.s === 'open').length;
  const ns = needsOf(e.sessions);
  const evs = e.events.filter(x => TL.includes(x.k) && (!tl || x.k === tl));
  const p = prog(e, today);
  const empty = evs.length ? '' : `<div class="tnone">${tl === 'ms' ? 'No milestones yet. Click Add milestone to add the first one.' : 'Nothing here yet.'}</div>`;
  return `<div class="phead">${av(48)}<div class="t"><h1>${esc(e.name)}${stBadge(e.status)}</h1>
      <div class="meta">${I('calendar')}Started ${fmt(e.start)}<span class="sep">·</span>Target ${fmt(e.end)}<span class="sep">·</span><span class="ras">${e.repos.map(ra).join('')}</span></div></div>
      <button data-size="sm" data-act="mainhtml">${I('ext')}main.html</button>
      <button class="icon" data-size="sm" data-variant="ghost" data-act="epicMenu" aria-label="Epic actions">${I('more')}</button></div>
    <div class="card stats">
      <div class="stat"><small>${I('trend')}Progress</small><span class="v">${p}%</span><progress max="100" value="${p}"></progress></div>
      <div class="stat"><small>${I('flag')}Milestones</small><span class="v">${ms.length}<small>${nx ? `next · ${fmt(nx.d)}` : ''}</small></span></div>
      <div class="stat"><small>${I('pr')}Open PRs</small><span class="v">${open}</span></div>
      <div class="stat"><small>${I('spark')}Sessions</small><span class="v">${e.sessions.length}${ns ? `<small style="color:var(--warning)">${ns} needs you</small>` : ''}</span></div>
    </div>
    <div class="ovgrid">
      <section>
        <div class="shead"><h2>${I('history')}Timeline</h2>
          <button data-size="sm" data-variant="primary" data-act="addMs">${I('plus')}Add milestone</button>
          <div class="seg" role="group" aria-label="Event type"><button data-act="tl" data-arg="" aria-pressed="${!tl}">All</button>${TL.map(k => `<button data-act="tl" data-arg="${k}" aria-pressed="${tl === k}">${KIND[k].l}</button>`).join('')}</div></div>
        ${madd ? `<form class="madd" id="mAdd"><input id="mT" placeholder="What is the milestone?" autocomplete="off" aria-label="Milestone" maxlength="200" required>
          <input id="mD" type="date" value="${today}" aria-label="Date" required><button data-variant="primary">Add</button><button type="button" data-variant="ghost" data-act="msCancel">Cancel</button></form>` : ''}
        <div class="tlw" id="tlw"><div class="tl">${empty}${rows(e, evs, { today, fresh })}</div></div>
      </section>
      <aside>
        ${tasks(e.tasks || [])}
        <div class="shead"><h2>${I('edit')}Notes</h2></div>
        ${e.notes.length ? `<ul class="notes">${e.notes.map((n, i) => `<li><span>${esc(n)}</span><button class="icon rm" data-size="sm" data-variant="ghost" data-act="rmNote" data-arg="${i}" aria-label="Remove note ${i + 1}" title="Remove note">${I('x')}</button></li>`).join('')}</ul>` : ''}
        <input id="noteIn" placeholder="Add a note" autocomplete="off" aria-label="Add a note">
      </aside>
    </div>`;
}
