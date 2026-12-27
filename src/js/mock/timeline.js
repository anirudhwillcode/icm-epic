// Mock: add_milestone, complete_milestone, add_note, remove_note, open_main_html.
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
