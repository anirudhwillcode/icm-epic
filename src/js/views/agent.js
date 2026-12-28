// Agent tab: the session list, the calm thread or the terminal, the composer.
import { I } from '../icons.js';
import { esc, plural, MOD } from '../util.js';
import { md } from '../md.js';
import { av, sic, ST } from './parts.js';

/** Claude's reply with the folded steps and files. */
export function aHTML(m) {
  const files = m.files || [], steps = m.steps || [];
  const [ad, dd] = files.reduce((x, f) => [x[0] + f[1], x[1] + f[2]], [0, 0]);
  const sum = [plural(steps.length, 'step'), plural(files.length, 'file')];
  if (ad || dd) sum.push(`+${ad} −${dd}`);
  if (m.time) sum.push(m.time);
  return `<div class="ma"><div class="md">${md(m.t)}</div>${steps.length || files.length ? `<details><summary>${I('chevR')}${sum.join(' · ')}</summary>
    <div class="steps">${steps.map(([i, t]) => `<div>${I(i)}${esc(t)}</div>`).join('')}</div>
    <div class="steps">${files.map(([f, x, y]) => `<div>${I('file')}${esc(f)}${x || y ? ` <span class="p">+${x}</span><span class="m">−${y}</span>` : ''}</div>`).join('')}</div></details>` : ''}</div>`;
}

/** The approval card, or a note when it is answered. */
export function askHTML(m) {
  if (m.done) {
    const nums = (m.prs || []).filter(p => p[1] != null).map(p => 'PR #' + p[1]);
    return `<div class="note">${I(m.done === 'ok' ? 'check' : 'x')}${m.done === 'ok' ? (nums.length ? `Pushed · ${esc(nums.join(', '))} opened` : 'Pushed') : 'Not pushed'}</div>`;
  }
  return `<div class="ask">${I('cloud')}<b>${esc(m.t)}</b><button data-size="sm" data-act="ask" data-arg="no">Deny</button><button data-size="sm" data-variant="primary" data-act="ask" data-arg="ok">Approve</button></div>`;
}

const CARET = '<span class="caret" aria-hidden="true"></span>';

/** Puts the caret at the end of the last line of rendered Markdown. */
const withCaret = html => {
  const m = /(<\/p>|<\/li><\/[uo]l>|<\/h4>|<\/code><\/pre>)$/.exec(html);
  return m ? html.slice(0, m.index) + CARET + m[0] : html + CARET;
};

/**
 * The live part of a busy session: the reply text as it streams, then the
 * last step and the count. Before the first step: "Working…".
 */
export function liveHTML(x) {
  if (x.state !== 'busy') return '';
  const text = x.run?.text ? `<div class="ma streaming"><div class="md">${withCaret(md(x.run.text))}</div></div>` : '';
  const s = x.run?.steps || [], last = s[s.length - 1];
  const line = s.length
    ? `<div class="live">${I('loader')}${esc(last[1])}<span class="faint">${s.length}${x.run.n ? '/' + x.run.n : ''}</span></div>`
    : `<div class="live">${I('loader')}Working…</div>`;
  return `<div id="live" aria-live="polite">${text}${line}</div>`;
}

/** The follow-up that waits for the run to end. */
export function queuedHTML(x) {
  return x.state === 'busy' && x.queue ? `<div class="qd">${I('chat')}<span>Queued · ${esc(x.queue)}</span></div>` : '';
}

const SUGG = [['list', 'Summarize where this epic stands'], ['flag', 'Plan the next milestone'], ['pr', 'Review the open PRs']];

function threadHTML(e, x) {
  if (x.mode === 'term') return '<div class="term xt" id="xt"></div>';
  if (!x.msgs.length && x.state !== 'busy') {
    return `<div class="empty">${av(40)}<span>What should Claude do in ${esc(e.name)}?</span>
       <div class="sugg">${SUGG.map(([i, s]) => `<button data-act="sugg" data-arg="${esc(s)}">${I(i)}${esc(s)}</button>`).join('')}</div></div>`;
  }
  return x.msgs.map(m => (m.w === 'u' ? `<div class="mu">${esc(m.t)}</div>` : m.w === 'a' ? aHTML(m) : askHTML(m))).join('') + liveHTML(x) + queuedHTML(x);
}

/**
 * The whole agent pane for one epic and its selected session.
 * @param {object} e Epic   @param {object} x Session
 * @param {{sl:string, draft:string, renaming:boolean}} o
 */
export function agentHTML(e, x, { sl = 'open', draft = '', renaming = false } = {}) {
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
      ${term ? '' : `<div class="cmp"><form class="box" id="comp">
        <textarea id="msg" rows="1" aria-label="Message" placeholder="${busy ? 'Queue a follow-up…' : x.state === 'needs' ? 'Reply, or approve above…' : 'Ask Claude to do something…'}">${esc(draft)}</textarea>
        <div class="tools"><button type="button" data-size="sm" data-variant="ghost" data-act="ctx">${I('at')}Context</button><span class="sp"></span>
          <span class="faint" style="margin-right:6px">claude · your login</span>
          ${busy ? `<button type="button" class="send" data-act="stop" aria-label="Stop" title="Stop">${I('stop')}</button>` : `<button class="send" data-variant="primary" aria-label="Send" id="sendBtn" ${draft.trim() ? '' : 'disabled'}>${I('up')}</button>`}</div>
      </form></div>`}
    </div>`;
}
