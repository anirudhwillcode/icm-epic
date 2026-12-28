// Mock: the agent session commands, with the mockup's simulated run.
import { duration } from '../util.js';
import { DEMO_RUN } from './seed.js';
import { normalize } from '../rules.js';


export const MODELS = ['opus', 'sonnet', 'haiku'], MODES = ['ask', 'edits', 'plan', 'auto'];

/** The same checks as RunOpts::check in the agent crate. */
export function checkOpts({ model, mode, allow }) {
  if (model != null && !MODELS.includes(model)) throw `invalid input: model ${model}`;
  if (mode != null && !MODES.includes(mode)) throw `invalid input: mode ${mode}`;
  for (const a of allow || []) {
    if (typeof a !== 'string' || !a.trim() || a.length > 300 || a.includes('\n') || a.startsWith('-')) throw 'invalid input: allow rule';
  }
}

/** The final cards of a fake run: the same shapes as the real stream. */
export function cardsFor(plan, text, { mode, allow } = {}) {
  const c = [{ k: 'think', ms: 1800 }];
  if (/^\/compact\b/.test(text)) return [{ k: 'compact' }];
  if (plan.todos) c.push({ k: 'todos', items: plan.todos.map(t => ({ t, s: 'completed' })) });
  if (plan.agents) c.push({ k: 'agents', items: plan.agents.map(([t, kind], i) => ({ id: `a${i}`, t, kind, s: 'completed' })) });
  if (/\b(web|docs|search)\b/i.test(text)) c.push({ k: 'web', items: ['Tauri 2 updater', 'https://v2.tauri.app/plugin/updater/'] });
  if (/\bwhich\b/i.test(text)) c.push({ k: 'ask', q: 'Which branch is the base?', opts: ['dev', 'main'] });
  if (mode === 'plan') c.push({ k: 'plan', t: '## Plan\n1. Read the routes.\n2. Add the change.\n3. Run the tests.' });
  if (mode === 'ask' && !(allow || []).length) c.push({ k: 'denied', tools: ['Bash(npm test:*)', 'Bash(git status:*)'], cmds: ['npm test', 'git status --short'] });
  return c;
}

/** The fake plan for a message, as in the mockup. */
export function planFor(e, text = '') {
  const r = e.repos[0];
  return {
    todos: ['Read the epic', r ? `Change ${r}` : 'Update the notes', 'Run the tests'],
    agents: /\b(agents?|parallel)\b/i.test(text) ? [['Read the code', 'Explore'], ['Check the tests', 'Explore']] : undefined,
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

  /** The live cards at step i: the to-dos move on, the subagents end. */
  const liveCards = (plan, i) => {
    const c = [], n = plan.steps.length;
    if (plan.todos) {
      const at = Math.floor((i / n) * plan.todos.length);
      c.push({ k: 'todos', items: plan.todos.map((t, j) => ({ t, s: j < at ? 'completed' : j === at ? 'in_progress' : 'pending' })) });
    }
    if (plan.agents) c.push({ k: 'agents', items: plan.agents.map(([t, kind], j) => ({ id: `a${j}`, t, kind, s: i > j + 1 ? 'completed' : 'running' })) });
    return c;
  };

  function startRun(e, x, text, plan, ms = ctx.stepMs, opts = {}) {
    x.msgs.push({ w: 'u', t: text });
    if (x.name === 'New session') x.name = text.replace(/[.,!?@]/g, '').split(/\s+/).filter(Boolean).slice(0, 3).join(' ') || 'Session';
    x.state = 'busy';
    if (opts.mode === 'plan' || /^\/compact\b/.test(text)) plan = { ...plan, ask: null, files: [] };
    plan.cards = cardsFor(plan, text, opts);
    x.run = { steps: [plan.steps[0]], n: plan.steps.length, think: true };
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
      x.run = { steps: r.plan.steps.slice(0, r.i + 1), n: r.plan.steps.length, cards: liveCards(r.plan, r.i) };
      // The reply streams during the last step, so the run takes no longer.
      const last = r.i === r.plan.steps.length - 1;
      r.timer = setTimeout(() => tick(e, x), last ? r.gap : r.ms);
      return update(e, x);
    }
    // Stream the reply two words at a time, as the real CLI does.
    if (r.c < r.cuts.length) {
      x.run = { ...x.run, think: false, text: r.plan.sum.slice(0, r.cuts[r.c++]) };
      r.timer = setTimeout(() => tick(e, x), r.gap);
      return update(e, x);
    }
    runs.delete(x.id);
    const sec = Math.max(1, Math.round((ctx.now().getTime() - r.t0) / 1000));
    x.msgs.push({ w: 'a', t: r.plan.sum, steps: r.plan.steps, files: r.plan.files, time: duration(sec), cards: r.plan.cards });
    x.ctx = { used: Math.min(200000, (x.ctx?.used || 18000) + 9000), max: 200000 };
    if (r.plan.ask) x.msgs.push({ w: 'ask', ...structuredClone(r.plan.ask) });
    x.state = r.plan.ask ? 'needs' : 'done';
    delete x.run;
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
      send_message: ({ epic, session, text, model, mode, allow: raw }) => {
        const [e, x] = ses(epic, session);
        const t = String(text ?? '').trim();
        if (!t) throw 'invalid input: message';
        const allow = raw && normalize(raw);
        checkOpts({ model, mode, allow });
        if (x.state === 'busy') {
          x.queue = t;
          update(e, x);
          return x;
        }
        const m = openAsk(x);
        if (m) m.done = 'no';
        startRun(e, x, t, planFor(e, t), ctx.stepMs, { model, mode, allow });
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

