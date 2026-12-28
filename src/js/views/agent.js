// Agent tab: the session list, the calm thread or the terminal, the composer.
import { I } from '../icons.js';
import { esc, plural, MOD } from '../util.js';
import { md } from '../md.js';
import { normalize, ruleLabel } from '../rules.js';
import { av, sic, ST } from './parts.js';

const dot = s => `<span class="st ${s === 'running' ? 'run' : s === 'failed' ? 'err' : 'done'}"></span>`;
const head = (ic, title, meta = '') => `<span class="bi">${I(ic)}</span><b>${esc(title)}</b>${meta ? `<span class="bm">${meta}</span>` : ''}`;
const CHEV = `<span class="chev">${I('chevR')}</span>`;
const secs = ms => `${Math.max(1, Math.round(ms / 1000))}s`;
const hhmm = at => new Date(at * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

/** The short rules and the raw calls of a Denied card. An old card has only
 * raw `Bash(<script>)` rules: they are made short here, as the backend does. */
export function denied(c) {
  const tools = c.tools || [];
  const cmds = c.cmds?.length ? c.cmds : tools.filter(t => /^Bash\(/.test(t) && t !== normalize([t])[0]).map(t => t.slice(5, -1));
  return { rules: normalize(tools), cmds };
}

/** One card of a Claude Code feature. `last` is true on the newest reply: only there can the user act on it. */
export function cardHTML(c, i, last) {
  switch (c.k) {
    case 'think': return `<div class="note">${I('bulb')}Thought for ${secs(c.ms)}</div>`;
    case 'todos': {
      const d = c.items.filter(t => t.s === 'completed').length, open = d < c.items.length;
      return `<details class="blk"${open ? ' open' : ''}><summary>${head('todo', 'To-dos', `${d} of ${c.items.length} done`)}${CHEV}</summary>
        <div class="bb">${c.items.map(t => `<div class="td ${t.s === 'completed' ? 'done' : t.s === 'in_progress' ? 'run' : ''}"><span class="bx">${t.s === 'completed' ? I('check') : ''}</span><span>${esc(t.t)}</span></div>`).join('')}</div>
        ${open && i >= 0 ? `<div class="bf"><button data-size="sm" data-act="todoTasks" data-arg="${i}" title="Keep the open to-dos in the Tasks list of the epic">${I('todo')}Add to Tasks</button></div>` : ''}</details>`;
    }
    case 'agents': {
      const run = c.items.filter(a => a.s === 'running').length;
      return `<details class="blk"${run ? ' open' : ''}><summary>${head('users', plural(c.items.length, 'agent'), run ? `${run} running in parallel` : 'all done')}${CHEV}</summary>
        <div class="bb">${c.items.map(a => `<div class="ag">${dot(a.s)}<div class="an"><b>${esc(a.t)}</b>${a.kind ? `<span>${esc(a.kind)}</span>` : ''}</div><small>${a.s === 'running' ? 'working' : a.s === 'failed' ? 'failed' : 'done'}</small></div>`).join('')}</div></details>`;
    }
    case 'bg': return `<div class="blk"><div class="bh">${head('term', 'Background task', `<code>${esc(c.t)}</code>`)}</div></div>`;
    case 'web': return `<div class="srcs">${c.items.map(u => /^https?:\/\//.test(u)
      ? `<button class="src" data-act="openUrl" data-arg="${esc(u)}" title="${esc(u)}">${I('globe')}${esc(u.replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, ''))}</button>`
      : `<span class="src" title="Web search">${I('search')}${esc(u)}</span>`).join('')}</div>`;
    case 'plan': return last
      ? `<div class="blk warn"><div class="bh">${head('list', 'Plan ready', 'Claude waits for you')}</div><div class="bb md">${md(c.t)}</div>
        <div class="bf"><button data-size="sm" data-act="planMore">Keep planning</button><button data-size="sm" data-variant="primary" data-act="planOk">Approve plan</button></div></div>`
      : `<details class="blk"><summary>${head('list', 'Plan')}${CHEV}</summary><div class="bb md">${md(c.t)}</div></details>`;
    case 'ask': return last
      ? `<div class="blk warn"><div class="bh">${head('ask', c.q)}</div><div class="bb">${c.opts.map(o => `<button class="opt" data-act="qPick" data-arg="${esc(o)}"><b>${esc(o)}</b></button>`).join('')}<span class="faint">Or type a different answer in the box below.</span></div></div>`
      : `<div class="note">${I('ask')}${esc(c.q)}</div>`;
    case 'denied': {
      const { rules, cmds } = denied(c);
      if (!last) return `<div class="note">${I('shield')}Blocked: ${esc(rules.map(r => ruleLabel(r).t).join(', '))}</div>`;
      const allBash = rules.every(r => ruleLabel(r).bash);
      return `<div class="blk warn perm"><div class="bh">${head('shield', `Claude needs your OK for ${plural(rules.length, allBash ? 'command' : 'tool')}`, 'skipped')}</div>
        <div class="bb"><p class="pwhy">Your permission settings do not allow these, so Claude skipped them. Pick what to allow, then Claude runs the reply again.</p>
          <div class="rules" role="group" aria-label="Rules to allow">${rules.map(r => {
            const l = ruleLabel(r);
            return `<label class="rule" title="${esc(r)}"><input type="checkbox" checked data-rule="${esc(r)}">${I(l.bash ? 'term' : 'spark')}<code>${esc(l.t)}</code><small>${l.bash ? (l.any ? 'any arguments' : 'this command') : 'tool'}</small></label>`;
          }).join('')}</div>
          ${cmds.length ? `<details class="pcmds"><summary>${I('chevR')}What Claude tried to run · ${plural(cmds.length, 'call')}</summary>${cmds.map(x => `<pre class="code">${esc(x)}</pre>`).join('')}</details>` : ''}</div>
        <div class="bf"><button data-size="sm" data-variant="ghost" data-act="mode" data-arg="term" title="Answer the prompts yourself in the interactive claude CLI">Open Terminal</button><span class="sp"></span>
          <button data-size="sm" data-act="allowSes" data-arg="${i}" title="Allow these rules for every run of this session">Allow in this session</button>
          <button data-size="sm" data-variant="primary" data-act="allow" data-arg="${i}" title="Allow these rules for one run">Allow once</button></div></div>`;
    }
    case 'compact': return '<div class="sys">Conversation compacted</div>';
    case 'limit': return `<div class="blk bad"><div class="bh">${head('alert', 'Usage limit reached', c.at ? `resets at ${hhmm(c.at)}` : 'try again later')}</div></div>`;
    default: return '';
  }
}

const TOP = ['think', 'todos', 'agents', 'bg'], END = ['plan', 'ask', 'denied', 'limit'];

/** Claude's reply: the cards, plain Markdown text, the sources, then the actions. */
export function aHTML(m, i = -1, last = false) {
  const cs = m.cards || [], of = ks => ks.flatMap(k => cs.filter(c => c.k === k)).map(c => cardHTML(c, i, last)).join('');
  const sys = cs.some(c => c.k === 'compact') ? cardHTML({ k: 'compact' }) : '';
  return `${sys}<div class="msg a"><div class="ma">${of(TOP)}<div class="md">${md(m.t)}</div>${of(['web'])}${of(END)}</div>
    <div class="mact"><button data-act="copy" data-arg="${i}" aria-label="Copy" title="Copy">${I('copy')}</button>${i >= 0 ? `<button data-act="again" data-arg="${i}" aria-label="Run again" title="Run again">${I('redo')}</button>` : ''}${m.time ? `<span class="mmeta">${esc(m.time)}</span>` : ''}</div></div>`;
}

/** The user's message: a pill bubble. */
export const uHTML = (m, i) => `<div class="msg u"><div class="mu">${esc(m.t)}</div><div class="mact"><button data-act="copy" data-arg="${i}" aria-label="Copy" title="Copy">${I('copy')}</button></div></div>`;

/** The push approval card, or a note when it is answered. */
export function askHTML(m) {
  if (m.done) {
    const nums = (m.prs || []).filter(p => p[1] != null).map(p => 'PR #' + p[1]);
    return `<div class="note">${I(m.done === 'ok' ? 'check' : 'x')}${m.done === 'ok' ? (nums.length ? `Pushed · ${esc(nums.join(', '))} opened` : 'Pushed') : 'Not pushed'}</div>`;
  }
  return `<div class="ask"><div class="h">${I('cloud')}<b>${esc(m.t)}</b></div><div class="btns"><button data-size="sm" data-act="ask" data-arg="no">Deny</button><button data-size="sm" data-variant="primary" data-act="ask" data-arg="ok">Approve</button></div></div>`;
}

const CARET = '<span class="caret" aria-hidden="true"></span>';

/** Puts the caret at the end of the last line of rendered Markdown. */
const withCaret = html => {
  const m = /(<\/p>|<\/li><\/[uo]l>|<\/h4>|<\/code><\/pre>)$/.exec(html);
  return m ? html.slice(0, m.index) + CARET + m[0] : html + CARET;
};

/**
 * The live part of a busy session: the live cards (to-dos, subagents), then
 * the reply text as it streams. Before the text: a "Thinking" blink.
 */
export function liveHTML(x, now = Date.now()) {
  if (x.state !== 'busy') return '';
  const r = x.run || {}, cards = (r.cards || []).map(c => cardHTML(c, -1, false)).join('');
  // A negative delay keeps the blink in step across redraws.
  const body = r.text
    ? `<div class="md streaming">${withCaret(md(r.text))}</div>`
    : `<span class="think" role="status" style="animation-delay:-${(now % 1600) / 1000}s">Thinking</span>`;
  return `<div id="live" aria-live="polite"><div class="msg a"><div class="ma">${cards}${body}</div></div></div>`;
}

/** The follow-up that waits for the run to end. */
export function queuedHTML(x) {
  return x.state === 'busy' && x.queue ? `<div class="qd">${I('chat')}<span>Queued · ${esc(x.queue)}</span></div>` : '';
}

const SUGG = [['list', 'Summarize where this epic stands'], ['flag', 'Plan the next milestone'], ['pr', 'Review the open PRs'], ['bulb', 'Find risks in the linked repos']];

/** The commands of the `/` menu. `local` ones run in the app; the rest go to the claude CLI. */
export const SLASH = [
  ['/compact', 'Summarize the chat to free context'],
  ['/clear', 'Start a new session', 'local'],
  ['/model', 'Change the model', 'local'],
  ['/review', 'Review the changes in this session'],
  ['/init', 'Write a CLAUDE.md for the repos'],
  ['/security-review', 'Check the changes for security risks'],
];

/** The `/` menu for a draft, or '' when the draft is not a command. */
export function slashHTML(v) {
  if (!v.startsWith('/') || /\s/.test(v)) return '';
  const hit = SLASH.filter(([c]) => c.startsWith(v.toLowerCase()));
  return hit.length ? `<div class="lb">Commands</div>${hit.map(([c, d]) => `<button type="button" role="option" data-act="slashPick" data-arg="${c}"><code>${c}</code><span>${esc(d)}</span></button>`).join('')}` : '';
}

export const PM = { ask: 'Ask first', edits: 'Accept edits', plan: 'Plan mode', auto: 'Auto' };
const PMI = { ask: 'shield', edits: 'edit', plan: 'list', auto: 'spark' };
export const MODEL = { '': 'Default model', opus: 'Opus', sonnet: 'Sonnet', haiku: 'Haiku' };

/** The context meter: a small ring and the percent. */
export function ctxHTML(c) {
  if (!c || !c.max) return '';
  const p = Math.min(100, Math.round((c.used / c.max) * 100));
  return `<span class="ctx" title="Context used: ${c.used.toLocaleString('en-US')} of ${c.max.toLocaleString('en-US')} tokens"><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="8" fill="none" stroke="var(--border-2)" stroke-width="2.5"/><circle cx="10" cy="10" r="8" fill="none" stroke="var(--muted)" stroke-width="2.5" stroke-dasharray="${((p / 100) * 50.3).toFixed(1)} 50.3" stroke-linecap="round"/></svg>${p}%</span>`;
}

function threadHTML(e, x) {
  if (x.mode === 'term') return '<div class="term xt" id="xt"></div>';
  if (!x.msgs.length && x.state !== 'busy') {
    return `<div class="hello">${av(40)}<h3>What should Claude do in ${esc(e.name)}?</h3>
       <div class="pills">${SUGG.map(([i, s]) => `<button data-act="sugg" data-arg="${esc(s)}">${I(i)}${esc(s)}</button>`).join('')}</div></div>`;
  }
  const lastA = x.state === 'busy' ? -1 : x.msgs.map(m => m.w).lastIndexOf('a');
  return x.msgs.map((m, i) => (m.w === 'u' ? uHTML(m, i) : m.w === 'a' ? aHTML(m, i, i === lastA && i >= x.msgs.length - 2) : askHTML(m))).join('') + liveHTML(x) + queuedHTML(x);
}

/**
 * The whole agent pane for one epic and its selected session.
 * @param {object} e Epic   @param {object} x Session
 * @param {{sl:string, draft:string, renaming:boolean, pm:string, model:string}} o
 */
export function agentHTML(e, x, { sl = 'open', draft = '', renaming = false, pm = 'edits', model = '' } = {}) {
  const busy = x.state === 'busy', term = x.mode === 'term';
  const title = renaming
    ? `<input id="renIn" value="${esc(x.name)}" aria-label="Session name" autocomplete="off" style="flex:1;max-width:320px;height:28px;padding:3px 8px;margin-right:auto">`
    : `<h2>${esc(x.name)}</h2>`;
  return `
    <div class="sl" role="tablist" aria-label="Sessions" aria-orientation="vertical">
      <button class="new" data-act="newSes">${I('plus')}New session</button>
      <div class="lbl">Sessions · ${e.sessions.length}</div>
      ${e.sessions.map(y => `<button class="si" role="tab" data-s="${y.state}" aria-selected="${y.id === x.id}" data-act="ses" data-arg="${esc(y.id)}">${sic(y.state)}<span class="tx"><b>${esc(y.name)}</b><small>${ST[y.state]}</small></span></button>`).join('')}
    </div>
    <div class="conv">
      <div class="ch"><button class="icon" data-size="sm" data-variant="ghost" data-act="sl" aria-label="${sl === 'open' ? 'Hide' : 'Show'} sessions" title="${sl === 'open' ? 'Hide' : 'Show'} sessions · ${MOD}B">${I('panelL')}</button>${title}
        <span class="scope">${I('branch')}${plural(e.repos.length, 'repo')} · own worktree</span>
        <div class="seg" role="group" aria-label="View"><button data-act="mode" data-arg="calm" aria-pressed="${!term}">Calm</button><button data-act="mode" data-arg="term" aria-pressed="${term}">Terminal</button></div>
        <button class="icon" data-size="sm" data-variant="ghost" data-act="sesMenu" aria-label="Session actions">${I('more')}</button></div>
      <div class="thr${term ? ' tmode' : ''}" id="thr"><div>${threadHTML(e, x)}</div></div>
      ${term ? '' : `<button class="sbtn" id="sbtn" data-act="toBottom" aria-label="Scroll to the latest message">${I('down')}</button>
      <div class="cmp"><div class="slash" id="slash" role="listbox" aria-label="Commands">${slashHTML(draft)}</div><form class="box" id="comp">
        <textarea id="msg" rows="1" aria-label="Message" placeholder="${busy ? 'Queue a follow-up…' : x.state === 'needs' ? 'Reply, or approve above…' : 'Ask Claude to do something…'}">${esc(draft)}</textarea>
        <div class="tools"><button type="button" class="pill" data-size="sm" data-act="attach" aria-label="Attach a file" title="Attach a file">${I('clip')}</button>
          <button type="button" class="pill" data-size="sm" data-act="ctx">${I('at')}Context</button>
          <button type="button" class="pill" data-size="sm" data-act="pmode" id="pmBtn" title="Permission mode · Shift+Tab">${I(PMI[pm] || 'edit')}${PM[pm] || PM.edits}</button><span class="sp"></span>
          ${ctxHTML(x.ctx)}
          <button type="button" class="pill" data-size="sm" data-act="model" title="Model">${esc(MODEL[model] ?? MODEL[''])}${I('chevD')}</button>
          ${busy ? `<button type="button" class="send" data-act="stop" aria-label="Stop" title="Stop">${I('stop')}</button>` : `<button class="send" data-variant="primary" aria-label="Send" id="sendBtn" ${draft.trim() ? '' : 'disabled'}>${I('up')}</button>`}</div>
      </form><div class="hint">Runs the official claude CLI with your login and your permission settings · / for commands · paste an image to attach it</div></div>`}
    </div>`;
}
