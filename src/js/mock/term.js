// Mock: term_open, term_write, term_resize, term_close. A fake PTY: it
// prints the session as the claude CLI would and echoes what you type.
const enc = s => {
  const b = new TextEncoder().encode(s);
  let out = '';
  for (const c of b) out += String.fromCharCode(c);
  return btoa(out);
};
const G = '\x1b[38;2;107;112;128m', U = '\x1b[1;37m', B = '\x1b[38;2;110;168;255m', Q = '\x1b[38;2;242;184;75m', K = '\x1b[38;2;91;209;139m', R = '\x1b[0m';

/** The session as text with ANSI colours, like the mockup's terminal view. */
export function transcript(x) {
  let o = `${G}claude · ${x.name}${R}\r\n\r\n`;
  for (const m of x.msgs) {
    if (m.w === 'u') o += `${U}> ${m.t}${R}\r\n\r\n`;
    else if (m.w === 'a') o += m.steps.map(s => `${B}●${R} ${s[1]}\r\n${G}  ⎿  done${R}\r\n`).join('') + `\r\n${m.t}\r\n\r\n`;
    else o += m.done ? `${G}${m.done === 'ok' ? '✓ push allowed' : '✗ push denied'}${R}\r\n\r\n` : `${Q}? ${m.t} (y/n)${R}\r\n\r\n`;
  }
  if (x.state === 'busy' && x.run) o += x.run.steps.map(s => `${B}●${R} ${s[1]}\r\n`).join('') + `${G}✻ Working…${R}\r\n\r\n`;
  return o + `${K}>${R} `;
}

export default function term(ctx) {
  const terms = new Map();
  let n = 0;
  const data = (termId, s) => ctx.emit('term://data', { termId, data: enc(s) });
  const get = id => {
    const t = terms.get(id);
    if (!t) throw `not found: term ${id}`;
    return t;
  };
  return {
    handlers: {
      term_open: ({ epic, session, cols = 80, rows = 24 }) => {
        const e = ctx.epic(epic);
        const x = e.sessions.find(s => s.id === session);
        if (!x) throw `not found: session ${session}`;
        const termId = `t${++n}`;
        terms.set(termId, { epic, session, cols, rows, line: '' });
        setTimeout(() => terms.has(termId) && data(termId, transcript(x)), 0);
        return termId;
      },
      term_write: ({ termId, data: d = '' }) => {
        const t = get(termId);
        let out = '';
        for (const ch of d) {
          if (ch === '\r') { out += `\r\n${G}(browser mock: use the Calm view to run Claude)${R}\r\n${K}>${R} `; t.line = ''; }
          else if (ch === '\x7f') { if (t.line) { t.line = t.line.slice(0, -1); out += '\b \b'; } }
          else if (ch >= ' ') { t.line += ch; out += ch; }
        }
        if (out) data(termId, out);
        return null;
      },
      term_resize: ({ termId, cols, rows }) => { Object.assign(get(termId), { cols, rows }); return null; },
      term_close: ({ termId }) => {
        if (terms.delete(termId)) ctx.emit('term://exit', { termId });
        return null;
      },
    },
  };
}
