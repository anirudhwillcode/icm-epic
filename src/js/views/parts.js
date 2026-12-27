// Small HTML parts that many views use. Same markup as the mockup.
import { I } from '../icons.js';
import { esc, cap, ini } from '../util.js';
import { repo } from '../store.js';

export const KIND = {
  ms: { c: 'var(--c-ms)', i: 'flag', l: 'Milestones' },
  pr: { c: 'var(--c-pr)', i: 'pr', l: 'PRs' },
  file: { c: 'var(--c-file)', i: 'file', l: 'Files' },
  ses: { c: 'var(--c-ses)', i: 'chat', l: 'Agent' },
  man: { c: 'var(--c-man)', i: 'user', l: 'Manual' },
};
export const ST = { needs: 'Needs you', busy: 'Working', done: 'Done', idle: 'Ready' };
export const SI = { needs: 'bell', busy: 'loader', done: 'check', idle: 'chat' };

const FT = { pdf: ['PDF', '#dc2626'], ppt: ['PPT', '#ea580c'], pptx: ['PPT', '#ea580c'], key: ['KEY', '#ea580c'], doc: ['DOC', '#2563eb'], docx: ['DOC', '#2563eb'], xls: ['XLS', '#16a34a'], xlsx: ['XLS', '#16a34a'], csv: ['CSV', '#16a34a'], png: ['IMG', '#7c3aed'], jpg: ['IMG', '#7c3aed'], jpeg: ['IMG', '#7c3aed'], webp: ['IMG', '#7c3aed'], svg: ['SVG', '#7c3aed'], md: ['MD', '#64748b'], txt: ['TXT', '#64748b'], json: ['JSON', '#64748b'] };

/** File type tile. */
export const ft = n => {
  const e = (String(n).split('.').pop() || '').toLowerCase(), [l, c] = FT[e] || ['FILE', '#64748b'];
  return `<span class="ft" style="--c:${c}">${l}</span>`;
};

/** Repo avatar: initials in the repo colour. */
export const ra = id => {
  const r = repo(id);
  return `<span class="ra" style="--c:${r ? r.c : '#888'}" title="${esc(id)}">${esc(ini(id))}</span>`;
};

export const stBadge = s => `<span class="badge" ${s === 'active' ? 'data-variant="success"' : s === 'paused' ? 'data-variant="warning"' : ''}>${cap(s)}</span>`;

/** One icon for every epic: a plain bulb at small sizes, a tile at large sizes. */
export function av(sz = 20) {
  if (sz < 28) return I('bulb').replace('class="i"', `class="i eic" style="width:${sz}px;height:${sz}px"`);
  return `<span class="eav" style="--s:${sz}px" aria-hidden="true">${I('bulb')}</span>`;
}

/** Session state icon. */
export const sic = s => `<span class="sic" data-s="${s}">${I(SI[s])}</span>`;
