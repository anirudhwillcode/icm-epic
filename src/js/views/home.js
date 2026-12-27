// Home: all epics as cards, a status filter and New epic.
import { I } from '../icons.js';
import { esc, cap, fmt, plural, prog, today as todayFn } from '../util.js';
import { av, ra, stBadge } from './parts.js';

/**
 * @param {object} o
 * @param {object[]} o.epics  EpicSummary[]
 * @param {string} o.filter   all | active | paused | done
 * @param {string} [o.today]
 * @param {string} [o.foot]   footer text on the right
 */
export function home({ epics, filter, today = todayFn(), foot = '' }) {
  const list = epics.filter(e => filter === 'all' || e.status === filter);
  const n = epics.reduce((a, e) => a + e.needs, 0);
  return `<div class="page">
    <div class="phead"><div class="t"><h1>Epics</h1><p>${plural(epics.length, 'epic')}${n ? ` · ${plural(n, 'session')} need${n === 1 ? 's' : ''} you` : ''}</p></div>
      <button data-variant="ghost" data-act="arena">${I('layers')}Repo arena</button>
      <div class="seg" role="group" aria-label="Filter">${['all', 'active', 'paused', 'done'].map(f => `<button data-act="filter" data-arg="${f}" aria-pressed="${filter === f}">${cap(f)}</button>`).join('')}</div>
      <button data-variant="primary" data-act="newEpic">${I('plus')}New epic</button></div>
    <div class="egrid">${list.map(e => {
      const nx = e.next, p = prog(e, today);
      return `
      <button class="ecard card" data-act="open" data-arg="${esc(e.id)}">
        <div class="top">${av(32)}<h3>${esc(e.name)}</h3>${stBadge(e.status)}</div>
        <div class="nx">${nx ? `${I('flag')}${esc(nx.t)}<span class="faint">· ${fmt(nx.d)}</span>` : '<span class="faint">No planned milestone</span>'}</div>
        <div class="pg"><progress max="100" value="${p}"></progress>${p}%</div>
        <div class="ft2"><div class="ras">${e.repos.map(ra).join('')}</div><span class="sp"></span>
          ${e.needs ? `<span class="dot" data-s="needs"></span>${e.needs} needs you` : e.busy ? `<span class="dot" data-s="busy"></span>${e.busy} working` : `${I('chat')}<span class="faint">${plural(e.sessions, 'session')}</span>`}</div>
      </button>`;
    }).join('')}
      <button class="ecard new" data-act="newEpic">${I('plus')}New epic</button></div>
    <div class="foot"><span class="dot" data-s="active"></span>Claude Code · your login<span class="sp"></span>${esc(foot)}<button class="setl" data-size="sm" data-variant="ghost" data-act="settings">${I('gear')}Settings</button></div>
  </div>`;
}
