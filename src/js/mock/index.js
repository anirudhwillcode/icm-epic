// The in-memory mock backend. It implements every command and event of
// docs/API.md, so the UI runs in a plain browser (`npm run dev`).
import { seed } from './seed.js';
import { isoDate } from '../util.js';
import config from './config.js';
import epics from './epics.js';
import timeline from './timeline.js';
import files from './files.js';
import repos from './repos.js';
import gitops from './gitops.js';
import agent from './agent.js';
import term from './term.js';
import sync from './sync.js';

/**
 * @param {object} o
 * @param {boolean} [o.demo]   start the mockup's demo run at load
 * @param {object}  [o.data]   the database (default: the sample data)
 * @param {() => Date} [o.now] the clock
 * @param {number} [o.stepMs]  time between agent steps
 */
export function createMock({ demo = false, data = seed(), now = () => new Date(), stepMs = 1000 } = {}) {
  const listeners = new Map();
  const emit = (name, payload) => {
    for (const cb of [...(listeners.get(name) || [])]) cb(structuredClone(payload));
  };
  const ctx = {
    db: data,
    emit,
    stepMs,
    today: () => isoDate(now()),
    now,
    changed: epic => {
      // a change in an epic is one more file for the next sync
      if (epic && data.sync) data.sync.dirty += 1;
      emit('workspace://changed', { epic: epic ?? null });
    },
    epic(id) {
      const e = data.epics.find(x => x.id === id);
      if (!e) throw `not found: epic ${id}`;
      return e;
    },
    /** Adds an event and keeps the list sorted by date. */
    addEvent(e, ev) {
      e.events.push(ev);
      e.events.sort((a, b) => a.d.localeCompare(b.d));
      return ev;
    },
  };
  const parts = [config, epics, timeline, files, repos, gitops, agent, term, sync].map(f => f(ctx));
  const handlers = Object.assign({}, ...parts.map(p => p.handlers));
  ctx.handlers = handlers;

  async function call(cmd, args = {}) {
    const h = handlers[cmd];
    if (!h) throw `unknown command: ${cmd}`;
    await Promise.resolve();
    const out = h(args || {});
    return out === undefined ? null : structuredClone(out);
  }

  function on(name, cb) {
    if (!listeners.has(name)) listeners.set(name, new Set());
    listeners.get(name).add(cb);
    return () => listeners.get(name)?.delete(cb);
  }

  const mock = {
    call,
    on,
    emit,
    db: data,
    commands: Object.keys(handlers),
    dispose: () => parts.forEach(p => p.dispose?.()),
  };
  if (demo) parts.forEach(p => p.demo?.());
  return mock;
}
