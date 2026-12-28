// Mock: list_epics, get_epic, create_epic, set_epic_status, open_epic_folder.
import { addDays, slug, nextMs, needsOf } from '../util.js';

const STATUS = ['active', 'paused', 'done'];
const NAME_MAX = 200;
/** A real `YYYY-MM-DD` date, as the Rust core checks it. */
const isDate = d => /^\d{4}-\d{2}-\d{2}$/.test(d) && addDays(d, 0) === d;

export function summary(e) {
  const nx = nextMs(e);
  return {
    id: e.id, name: e.name, status: e.status, start: e.start, end: e.end, repos: [...e.repos],
    next: nx ? { t: nx.t, d: nx.d } : null,
    sessions: e.sessions.length,
    needs: needsOf(e.sessions),
    busy: e.sessions.filter(x => x.state === 'busy').length,
  };
}

export default function epics(ctx) {
  const { db } = ctx;
  const full = e => ({ ...e, prs: ctx.handlers.epic_repo_status({ epic: e.id }) });
  return {
    handlers: {
      list_epics: () => db.epics.map(summary),
      get_epic: ({ id }) => full(ctx.epic(id)),
      create_epic: ({ name, end, repos = [] }) => {
        const nm = String(name ?? '').split(/\s+/).filter(Boolean).join(' ');
        if (!nm) throw 'invalid input: name';
        if (nm.length > NAME_MAX) throw `invalid input: name is longer than ${NAME_MAX} characters`;
        const rs = [...new Set(repos)];
        for (const r of rs) if (!db.repos.some(x => x.id === r)) throw `not found: repo ${r}`;
        const start = ctx.today();
        const stop = end ? String(end).trim() : addDays(start, 45);
        if (!isDate(stop)) throw `invalid input: bad end date: "${stop}"`;
        if (stop < start) throw 'invalid input: end is before start';
        const base = slug(nm).slice(0, 60).replace(/-+$/, '') || 'epic';
        let id = base;
        for (let n = 2; db.epics.some(e => e.id === id); n++) id = `${base}-${n}`;
        const e = {
          id, name: nm, status: 'active', start, end: stop, repos: rs, notes: [], tasks: [], prs: {},
          events: [
            { d: start, k: 'ms', t: 'Epic started', s: 'Started' },
            { d: stop, k: 'ms', t: 'Target date', s: 'Planned', plan: true },
          ],
          files: [], uploads: [], sessions: [],
        };
        db.epics.unshift(e);
        ctx.changed(id);
        return full(e);
      },
      set_epic_status: ({ id, status }) => {
        if (!STATUS.includes(status)) throw `invalid input: bad EpicStatus: "${status}"`;
        const e = ctx.epic(id);
        e.status = status;
        ctx.changed(id);
        return full(e);
      },
      open_epic_folder: ({ id }) => { ctx.epic(id); return null; },
    },
  };
}
