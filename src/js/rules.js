// Short --allowedTools rules from denied tool calls. The same logic as
// crates/agent/src/rules.rs: a raw `Bash(<script>)` becomes one prefix rule
// for each command in it, like `Bash(git status:*)`.

const SUB = new Set(['git', 'npm', 'npx', 'pnpm', 'yarn', 'bun', 'cargo', 'gh', 'docker', 'kubectl', 'go', 'make', 'pip', 'uv', 'rustup', 'systemctl']);
export const MAX_RULE = 300;

/** Shell text to simple commands (lists of words). Heredoc bodies are dropped. */
function commands(text) {
  const out = [], lines = String(text).split('\n');
  let words = [], word = '', quote = null;
  const endWord = () => { if (word) words.push(word); word = ''; };
  const endCmd = () => { if (words.length) out.push(words); words = []; };
  for (let li = 0; li < lines.length; li++) {
    const l = lines[li], docs = [];
    for (let i = 0; i < l.length; i++) {
      const c = l[i];
      if (quote) {
        if (c === quote) quote = null;
        else if (quote === '"' && c === '\\') { word += c + (l[i + 1] ?? ''); i++; }
        else word += c;
      } else if (c === "'" || c === '"') quote = c;
      else if (c === '\\') { word += l[i + 1] ?? ''; i++; }
      else if (c === '#' && !word) break;
      else if (c === ' ' || c === '\t') endWord();
      else if ('&|;()'.includes(c)) { endWord(); endCmd(); }
      else if (c === '<' && l[i + 1] === '<') {
        i += l[i + 2] === '-' ? 2 : 1;
        endWord();
        while (l[i + 1] === ' ') i++;
        let d = '';
        while (i + 1 < l.length && !/[\s;&|]/.test(l[i + 1])) { i++; if (l[i] !== "'" && l[i] !== '"') d += l[i]; }
        if (d) docs.push(d);
      } else word += c;
    }
    if (quote) { word += '\n'; continue; }
    endWord(); endCmd();
    for (const d of docs) while (++li < lines.length && lines[li].trim() !== d);
  }
  endWord(); endCmd();
  return out;
}

const isAssign = w => /^[A-Za-z_][A-Za-z0-9_]*=/.test(w);

function prefix(words) {
  const ws = words.slice(words.findIndex(w => !isAssign(w)));
  if (!ws.length || words.every(isAssign)) return null;
  const [prog, sub] = ws;
  if (/^[<>]/.test(prog) || /^[\d>]+$/.test(prog)) return null;
  const p = SUB.has(prog) && sub && !/^[-<>$]/.test(sub) && !/\s/.test(sub) ? `${prog} ${sub}` : prog;
  const r = `Bash(${p}:*)`;
  return r.length <= MAX_RULE && !/[()]/.test(p) ? r : null;
}

/** The prefix rules of a Bash command, in order, without repeats. */
export function bashRules(cmd) {
  return [...new Set(commands(cmd).map(prefix).filter(Boolean))];
}

const isShort = r => !!r.trim() && r.length <= MAX_RULE && !r.includes('\n') && !r.startsWith('-')
  && !(r.startsWith('Bash(') && r.endsWith(')') && /[&|;<>`$()]/.test(r.slice(5, -1)));

/** Makes raw Bash rules short. Other rules stay, so the check still refuses a bad one. */
export function normalize(rules) {
  const out = [];
  for (const r of rules || []) {
    const t = String(r).trim(), raw = t.startsWith('Bash(') && t.endsWith(')') && !isShort(t);
    for (const x of raw ? bashRules(t.slice(5, -1)) : [r]) if (!out.includes(x)) out.push(x);
  }
  return out;
}

/** A rule as the user reads it: `{ t: 'git status', any: true, bash: true }`. */
export function ruleLabel(r) {
  const m = /^Bash\((.*)\)$/s.exec(r);
  if (!m) return { t: r, any: false, bash: false };
  const any = m[1].endsWith(':*');
  return { t: any ? m[1].slice(0, -2) : m[1], any, bash: true };
}
