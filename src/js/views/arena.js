// Repo arena: all local repos that the agent can use.
import { I } from '../icons.js';
import { esc } from '../util.js';
import { av, ra } from './parts.js';

/** @param {{repos: object[], epics: object[]}} o RepoRef[] and EpicSummary[] */
export function arena({ repos, epics }) {
  return `<div class="page">
    <div class="phead"><div class="t"><h1>Repo arena</h1><p>Local repos that the agent can use</p></div><button data-variant="primary" data-act="addRepo">${I('plus')}Add repo</button></div>
    ${repos.length ? `<div class="list scroll"><table><thead><tr><th>Repo</th><th>Path</th><th>Used by</th><th>Status</th><th></th></tr></thead><tbody>
    ${repos.map(r => {
      const used = epics.filter(e => e.repos.includes(r.id));
      return `<tr>
      <td><div class="rn">${ra(r.id)}<div><b>${esc(r.id)}</b><small>${esc(r.role)}</small></div></div></td>
      <td><code>${esc(r.path)}</code></td>
      <td><div class="row" style="flex-wrap:wrap;gap:4px">${used.map(e => `<span class="badge">${av(14)}${esc(e.name)}</span>`).join('') || '<span class="faint">—</span>'}</div></td>
      <td>${r.st === 'clean' ? `<span class="row faint" style="gap:6px">${I('check')}Clean</span>` : `<span class="badge" data-variant="warning">${esc(r.st)}</span>`}</td>
      <td style="text-align:right"><button class="icon" data-size="sm" data-variant="ghost" data-act="arenaMenu" data-arg="${esc(r.id)}" aria-label="Repo actions">${I('more')}</button></td></tr>`;
    }).join('')}
    </tbody></table></div>` : `<div class="list empty">${I('layers')}No repos in the arena yet</div>`}
    <div class="drop" id="aDrop" style="margin-top:14px">${I('folder')}<span>Drop a repo folder here to add it</span></div>
  </div>`;
}

/** Drop handler: adds each dropped folder. One result per path: {repo} or {error}. */
export async function onDrop(paths, { call, role = '' }) {
  const out = [];
  for (const path of paths) {
    try { out.push({ repo: await call('add_repo', { path, role }) }); } catch (err) { out.push({ error: String(err) }); }
  }
  return out;
}
