// Mock: add_milestone, complete_milestone, delete_event, restore_event, add_task, set_task,
// remove_task, add_note, remove_note, open_main_html. Same checks as icm-timeline.
const TITLE_MAX = 200;
const clean = (what, v, max = Infinity) => {
  const t = String(v ?? '').split(/\s+/).filter(Boolean).join(' ');
  if (!t) throw `invalid input: ${what} is empty`;
  if (t.length > max) throw `invalid input: ${what} is longer than ${max} characters`;
  return t;
};
/** A real YYYY-MM-DD date (no 2027-02-30). */
const realDate = d => {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(d || '')) return false;
  const x = new Date(`${d}T00:00:00Z`);
  return !Number.isNaN(x.getTime()) && x.toISOString().slice(0, 10) === d;
};

export default function timeline(ctx) {
  return {
    handlers: {
      add_milestone: ({ epic, title, date, planned }) => {
        const e = ctx.epic(epic);
        const t = clean('title', title, TITLE_MAX);
        if (!realDate(date)) throw `invalid input: bad date: "${date}"`;
        const ev = { d: date, k: 'ms', t, s: planned ? 'Planned' : 'Done' };
        if (planned) ev.plan = true;
        ctx.addEvent(e, ev);
        ctx.changed(epic);
        return ev;
      },
      complete_milestone: ({ epic, title }) => {
        const e = ctx.epic(epic);
        const i = e.events.findIndex(x => x.k === 'ms' && x.plan && x.t === title);
        if (i < 0) throw `not found: planned milestone ${title}`;
        const ev = { d: ctx.today(), k: 'ms', t: title, s: 'Done' };
        e.events.splice(i, 1);
        ctx.addEvent(e, ev);
        ctx.changed(epic);
        return ev;
      },
      delete_event: ({ epic, index, event }) => {
        const e = ctx.epic(epic);
        const same = x => x && x.d === event?.d && x.k === event?.k && x.t === event?.t && (x.s || '') === (event?.s || '');
        const i = same(e.events[index]) ? index : e.events.findIndex(same);
        if (i < 0) throw `not found: event ${event?.t}`;
        const [gone] = e.events.splice(i, 1);
        ctx.changed(epic);
        return gone;
      },
      restore_event: ({ epic, index, event }) => {
        const e = ctx.epic(epic);
        if (!realDate(event?.d)) throw `invalid input: bad date: "${event?.d}"`;
        const ev = { ...event, t: clean('title', event.t, TITLE_MAX) };
        e.events.splice(Math.min(Math.max(0, index | 0), e.events.length), 0, ev);
        e.events.sort((a, b) => a.d.localeCompare(b.d));
        ctx.changed(epic);
        return ev;
      },
      add_task: ({ epic, text }) => {
        const e = ctx.epic(epic);
        (e.tasks ||= []).push({ t: clean('task', text, TITLE_MAX) });
        ctx.changed(epic);
        return e.tasks;
      },
      set_task: ({ epic, index, done }) => {
        const e = ctx.epic(epic), t = (e.tasks ||= [])[index];
        if (!Number.isInteger(index) || !t) throw `invalid input: task ${index}`;
        if (done) t.done = true; else delete t.done;
        ctx.changed(epic);
        return e.tasks;
      },
      remove_task: ({ epic, index }) => {
        const e = ctx.epic(epic);
        if (!Number.isInteger(index) || index < 0 || index >= (e.tasks ||= []).length) throw `invalid input: task ${index}`;
        e.tasks.splice(index, 1);
        ctx.changed(epic);
        return e.tasks;
      },
      add_note: ({ epic, text }) => {
        const e = ctx.epic(epic);
        const t = clean('note', text);
        e.notes.push(t);
        ctx.changed(epic);
        return e.notes;
      },
      remove_note: ({ epic, index }) => {
        const e = ctx.epic(epic);
        if (!Number.isInteger(index) || index < 0 || index >= e.notes.length) throw `invalid input: note ${index}`;
        e.notes.splice(index, 1);
        ctx.changed(epic);
        return e.notes;
      },
      open_main_html: ({ epic }) => {
        ctx.epic(epic);
        return `${ctx.db.config.root}/epics/${epic}/main.html`;
      },
    },
  };
}
