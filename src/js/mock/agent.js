// Mock: the agent session commands, with the mockup's simulated run.
import { duration } from '../util.js';
import { DEMO_RUN } from './seed.js';


/** The fake plan for a message, as in the mockup. */
export function planFor(e) {
  const r = e.repos[0];
  return {
    steps: [['eye', 'Read AGENTS.md'], ['eye', 'Read history.jsonl'], ['edit', r ? `Edit ${r}/src/…` : 'Edit notes.md'], ['term', 'npm test · passed'], ['branch', 'git commit']],
    sum: r ? `Done. The change is in ${r}, and the tests pass.` : 'Done. I updated the epic notes.',
    files: [[r ? `${r}/src/…` : 'notes.md', 24, 3]],
    ask: r ? { t: 'Push 1 branch and open a PR to dev?', prs: [[r, null, 24, 3]] } : null,
  };
}

export default function agent(ctx) {
  const runs = new Map(); // session id -> { timer, plan, i, t0, ms }
  let n = 0;
  const ses = (epic, id) => {
    const e = ctx.epic(epic);
    const x = e.sessions.find(s => s.id === id);
    if (!x) throw `not found: session ${id}`;
    return [e, x];
  };
  const update = (e, x) => ctx.emit('agent://update', { epic: e.id, session: x.id });
  const openAsk = x => x.msgs.find(m => m.w === 'ask' && !m.done);

  function startRun(e, x, text, plan, ms = ctx.stepMs) {
    x.msgs.push({ w: 'u', t: text });
    if (x.name === 'New session') x.name = text.replace(/[.,!?@]/g, '').split(/\s+/).filter(Boolean).slice(0, 3).join(' ') || 'Session';
    x.state = 'busy';
    x.run = { steps: [plan.steps[0]], n: plan.steps.length };
    const words = plan.sum.split(/(?<=\s)/), cuts = [];
    for (let k = 0, p = 0; k < words.length; k++) { p += words[k].length; if (k % 2 === 1 || k === words.length - 1) cuts.push(p); }
    const r = { plan, i: 0, t0: ctx.now().getTime(), ms, cuts, c: 0, gap: Math.max(1, Math.floor(ms / (cuts.length + 1))) };
    runs.set(x.id, r);
    r.timer = setTimeout(() => tick(e, x), ms);
    update(e, x);
  }

  function tick(e, x) {
    const r = runs.get(x.id);
    if (!r || x.state !== 'busy') return;
    if (r.i < r.plan.steps.length - 1) {
      r.i++;
      x.run = { steps: r.plan.steps.slice(0, r.i + 1), n: r.plan.steps.length };
      // The reply streams during the last step, so the run takes no longer.
      const last = r.i === r.plan.steps.length - 1;
      r.timer = setTimeout(() => tick(e, x), last ? r.gap : r.ms);
      return update(e, x);
    }
    // Stream the reply two words at a time, as the real CLI does.
    if (r.c < r.cuts.length) {
      x.run = { ...x.run, text: r.plan.sum.slice(0, r.cuts[r.c++]) };
      r.timer = setTimeout(() => tick(e, x), r.gap);
      return update(e, x);
    }
    runs.delete(x.id);
    const sec = Math.max(1, Math.round((ctx.now().getTime() - r.t0) / 1000));
    x.msgs.push({ w: 'a', t: r.plan.sum, steps: r.plan.steps, files: r.plan.files, time: duration(sec) });
    if (r.plan.ask) x.msgs.push({ w: 'ask', ...structuredClone(r.plan.ask) });
    x.state = r.plan.ask ? 'needs' : 'done';
    delete x.run;
    ctx.addEvent(e, { d: ctx.today(), k: 'ses', t: x.name, s: 'Agent session' });
    ctx.changed(e.id);
    update(e, x);
    if (x.queue) {
      const q = x.queue;
      delete x.queue;
      const m = openAsk(x);
      if (m) m.done = 'no';
      startRun(e, x, q, planFor(e));
    }
  }

  function stopRun(x) {
    const r = runs.get(x.id);
    if (r) clearTimeout(r.timer);
    runs.delete(x.id);
  }

  return {
    dispose: () => { for (const r of runs.values()) clearTimeout(r.timer); runs.clear(); },
    demo() {
      try {
        const [e, x] = ses(DEMO_RUN.epic, DEMO_RUN.session);
        startRun(e, x, DEMO_RUN.text, structuredClone(DEMO_RUN.plan), DEMO_RUN.ms);
      } catch { /* the demo data is gone */ }
    },
    handlers: {
      list_sessions: ({ epic }) => ctx.epic(epic).sessions,
      create_session: ({ epic }) => {
        const e = ctx.epic(epic);
        let id;
        do id = `n${++n}`; while (e.sessions.some(s => s.id === id));
        const x = { id, name: 'New session', state: 'idle', mode: 'calm', msgs: [] };
        e.sessions.push(x);
        update(e, x);
        return x;
      },
      rename_session: ({ epic, session, name }) => {
        const [e, x] = ses(epic, session);
        const nm = String(name ?? '').split(/\s+/).filter(Boolean).join(' ').slice(0, 80);
        if (!nm) throw 'invalid input: name';
        x.name = nm;
        update(e, x);
        return x;
      },
      delete_session: ({ epic, session }) => {
        const [e, x] = ses(epic, session);
        stopRun(x);
        e.sessions = e.sessions.filter(s => s !== x);
        update(e, x);
        return null;
      },
      send_message: ({ epic, session, text }) => {
        const [e, x] = ses(epic, session);
        const t = String(text ?? '').trim();
        if (!t) throw 'invalid input: message';
        if (x.state === 'busy') {
          x.queue = t;
          update(e, x);
          return x;
        }
        const m = openAsk(x);
        if (m) m.done = 'no';
        startRun(e, x, t, planFor(e));
        return x;
      },
      stop_session: ({ epic, session }) => {
        const [e, x] = ses(epic, session);
        const active = runs.has(x.id) || x.state === 'busy' || x.state === 'needs';
        stopRun(x);
        const ask = openAsk(x);
        if (ask) ask.done = 'no';
        x.state = 'idle';
        delete x.run;
        delete x.queue;
        if (active || ask) x.msgs.push({ w: 'a', t: 'Stopped. Nothing was pushed.', steps: [], files: [], time: '' });
        update(e, x);
        return x;
      },
      set_session_mode: ({ epic, session, mode }) => {
        if (mode !== 'calm' && mode !== 'term') throw `invalid input: bad SessionMode: "${mode}"`;
        const [e, x] = ses(epic, session);
        x.mode = mode;
        update(e, x);
        return x;
      },
      answer_ask: ({ epic, session, approve }) => {
        const [e, x] = ses(epic, session);
        const m = openAsk(x);
        if (!m) throw `invalid input: no open approval in ${session}`;
        if (approve) ctx.push(e, x);
        m.done = approve ? 'ok' : 'no';
        x.state = 'done';
        update(e, x);
        return x;
      },
    },
  };
}

