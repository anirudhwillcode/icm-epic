// Epic repos: linked repos with branch, diff size and PR state.
import { I } from '../icons.js';
import { esc } from '../util.js';
import { ra } from './parts.js';
import { repo } from '../store.js';

const prBadge = p => (p.s === 'open' ? `<span class="badge" data-variant="success">${I('pr')}#${p.n} open</span>`
  : p.s === 'merged' ? `<span class="badge" data-variant="accent">${I('merge')}#${p.n} merged</span>`
  : p.s === 'closed' ? `<span class="badge">${I('x')}#${p.n} closed</span>`
  : '<span class="badge">No PR</span>');

/** @param {object} e Epic  @param {{home:string}} cfg Config */
export function repos(e, cfg) {
  return `<div class="shead"><h2>${I('branch')}Linked repos</h2><button data-size="sm" data-act="linkRepo">${I('link')}Link repo</button></div>
  ${e.repos.length ? `<div class="list scroll"><table><thead><tr><th>Repo</th><th>Branch</th><th>Changes</th><th>Pull request</th><th></th></tr></thead><tbody>
  ${e.repos.map(id => {
    const r = repo(id) || { role: '' }, p = e.prs[id] || { s: 'none', a: 0, d: 0 };
    return `<tr>
    <td><div class="rn">${ra(id)}<div><b>${esc(id)}</b><small>${esc(r.role)}</small></div></div></td>
    <td><span class="row" style="gap:6px">${I('branch')}${p.branch ? `<code>${esc(p.branch)}</code>` : '<span class="faint">—</span>'}</span></td>
    <td class="diff">${p.a || p.d ? `<span class="p">+${p.a}</span> <span class="m">−${p.d}</span>` : '<span class="faint">—</span>'}</td>
    <td>${prBadge(p)}</td>
    <td style="text-align:right"><button class="icon" data-size="sm" data-variant="ghost" data-act="repoMenu" data-arg="${esc(id)}" aria-label="Repo actions">${I('more')}</button></td></tr>`;
  }).join('')}
  </tbody></table></div>
  <p class="faint" style="margin-top:10px">Each session works in its own worktree under <code>${esc(cfg.home)}/worktrees/${esc(e.id)}/</code></p>`
    : `<div class="list empty">${I('layers')}No repos linked yet</div>`}`;
}
