import { describe, it, expect } from 'vitest';
import { aHTML, askHTML, liveHTML, agentHTML, cardHTML, slashHTML, ctxHTML, SLASH } from '../src/js/views/agent.js';
import { epic } from './fixtures/data.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };

describe('agent parts', () => {
  it('a reply is plain Markdown with Copy, Run again and the time; no steps or files', () => {
    const e = epic('api-gateway');
    const d = dom(aHTML(e.sessions[0].msgs[1], 1));
    expect(d.querySelector('.steps')).toBeNull();
    expect(d.textContent).not.toContain('limit.ts');
    expect(d.querySelector('.ma .md').textContent).toContain('Rate limiting is in');
    expect([...d.querySelectorAll('.mact [data-act]')].map(b => b.dataset.act)).toEqual(['copy', 'again']);
    expect(d.querySelector('.mmeta').textContent).toBe('1m 48s');
    expect(dom(aHTML({ w: 'a', t: 'Stopped.', steps: [], files: [], time: '' })).querySelector('.blk, .note, .mmeta')).toBeNull();
  });

  it('the approval card and its answers', () => {
    const m = { w: 'ask', t: 'Push?', prs: [['a', null, 1, 0]] };
    expect(dom(askHTML(m)).querySelectorAll('[data-act=ask]')).toHaveLength(2);
    expect(dom(askHTML({ ...m, done: 'no' })).textContent).toBe('Not pushed');
    expect(dom(askHTML({ ...m, prs: [['a', 143, 1, 0], ['b', 88, 1, 0]], done: 'ok' })).textContent).toBe('Pushed · PR #143, PR #88 opened');
  });

  it('the live part blinks "Thinking", then streams the text, with the live cards', () => {
    const think = dom(liveHTML({ state: 'busy', run: { steps: [['eye', 'Read']], think: true } }, 800));
    expect(think.querySelector('.think[role=status]').textContent).toBe('Thinking');
    expect(think.querySelector('.think').style.animationDelay).toBe('-0.8s');
    expect(think.textContent).not.toContain('Read');
    expect(dom(liveHTML({ state: 'busy' })).querySelector('.think')).not.toBeNull();
    const text = dom(liveHTML({ state: 'busy', run: { steps: [], text: 'Half **done**', cards: [{ k: 'todos', items: [{ t: 'A', s: 'in_progress' }] }] } }));
    expect(text.querySelector('.think')).toBeNull();
    expect(text.querySelector('.md.streaming strong').textContent).toBe('done');
    expect(text.querySelector('.caret')).not.toBeNull();
    expect(text.querySelector('.td.run').textContent).toBe('A');
    expect(text.querySelector('[data-act=todoTasks]'), 'no actions while it runs').toBeNull();
    expect(liveHTML({ state: 'done' })).toBe('');
  });
});

describe('feature cards', () => {
  const card = (c, i = 3, last = true) => dom(cardHTML(c, i, last));

  it('thinking shows the time only, because the CLI hides the text', () => {
    expect(card({ k: 'think', ms: 6200 }).textContent).toBe('Thought for 6s');
    expect(card({ k: 'think', ms: 20 }).textContent).toBe('Thought for 1s');
  });

  it('to-dos show done, running and open items, and Add to Tasks while some are open', () => {
    const d = card({ k: 'todos', items: [{ t: 'A', s: 'completed' }, { t: 'B', s: 'in_progress' }, { t: '<b>C</b>', s: 'pending' }] });
    expect(d.querySelector('summary').textContent).toBe('To-dos1 of 3 done');
    expect([...d.querySelectorAll('.td')].map(x => x.className)).toEqual(['td done', 'td run', 'td ']);
    expect(d.querySelector('b b')).toBeNull();
    expect(d.querySelector('[data-act=todoTasks]').dataset.arg).toBe('3');
    expect(d.querySelector('details').open).toBe(true);
    const all = card({ k: 'todos', items: [{ t: 'A', s: 'completed' }] });
    expect(all.querySelector('[data-act=todoTasks]')).toBeNull();
    expect(all.querySelector('details').open).toBe(false);
  });

  it('subagents show each state and the count that runs in parallel', () => {
    const d = card({ k: 'agents', items: [{ id: 'a', t: 'Count', kind: 'Explore', s: 'running' }, { id: 'b', t: 'Read', kind: '', s: 'completed' }, { id: 'c', t: 'Fix', kind: 'x', s: 'failed' }] });
    expect(d.querySelector('summary').textContent).toBe('3 agents1 running in parallel');
    expect([...d.querySelectorAll('.st')].map(x => x.className)).toEqual(['st run', 'st done', 'st err']);
    expect([...d.querySelectorAll('.ag small')].map(x => x.textContent)).toEqual(['working', 'done', 'failed']);
  });

  it('plan, question and denied cards have actions only on the newest reply', () => {
    const plan = card({ k: 'plan', t: '1. Add **x**' });
    expect([...plan.querySelectorAll('[data-act]')].map(b => b.dataset.act)).toEqual(['planMore', 'planOk']);
    expect(plan.querySelector('.md strong').textContent).toBe('x');
    expect(card({ k: 'plan', t: 'x' }, 1, false).querySelector('[data-act]')).toBeNull();
    const q = card({ k: 'ask', q: 'Which base?', opts: ['dev', 'main "x"'] });
    expect([...q.querySelectorAll('[data-act=qPick]')].map(b => b.dataset.arg)).toEqual(['dev', 'main "x"']);
    expect(card({ k: 'ask', q: 'Which base?', opts: ['dev'] }, 1, false).textContent).toBe('Which base?');
    const den = card({ k: 'denied', tools: ['Bash(rm:*)', 'WebFetch'], cmds: ['rm -rf build', 'WebFetch'] });
    expect(den.querySelector('b').textContent).toBe('Claude needs your OK for 2 tools');
    expect([...den.querySelectorAll('input[data-rule]')].map(x => [x.dataset.rule, x.checked])).toEqual([['Bash(rm:*)', true], ['WebFetch', true]]);
    expect([...den.querySelectorAll('.rule')].map(x => `${x.querySelector('code').textContent}|${x.querySelector('small').textContent}`)).toEqual(['rm|any arguments', 'WebFetch|tool']);
    expect([...den.querySelectorAll('.pcmds .code')].map(x => x.textContent)).toEqual(['rm -rf build', 'WebFetch']);
    expect([...den.querySelectorAll('[data-act]')].map(b => `${b.dataset.act}:${b.dataset.arg}`)).toEqual(['mode:term', 'allowSes:3', 'allow:3']);
    expect(card({ k: 'denied', tools: ['WebFetch'] }, 1, false).textContent).toBe('Blocked: WebFetch');
  });

  it('an old denied card with raw scripts shows short rules and the scripts', () => {
    const raw = 'Bash(cd /w && git status && cat >> a.rs <<\'EOF\'\nfn x() {}\nEOF)';
    const den = card({ k: 'denied', tools: [raw, 'Bash(npm test)'] });
    expect(den.querySelector('b').textContent).toBe('Claude needs your OK for 4 commands');
    expect([...den.querySelectorAll('input[data-rule]')].map(x => x.dataset.rule)).toEqual(['Bash(cd:*)', 'Bash(git status:*)', 'Bash(cat:*)', 'Bash(npm test)']);
    expect(den.querySelector('.rule:last-child small').textContent).toBe('this command');
    expect([...den.querySelectorAll('.pcmds .code')].map(x => x.textContent)).toEqual([raw.slice(5, -1)]);
    expect(card({ k: 'denied', tools: [raw] }, 1, false).textContent).toBe('Blocked: cd, git status, cat');
  });

  it('web sources open only web links; a search query is plain text', () => {
    const d = card({ k: 'web', items: ['tauri updater', 'https://www.v2.tauri.app/plugin/', 'javascript:alert(1)'] });
    const b = d.querySelectorAll('[data-act=openUrl]');
    expect(b).toHaveLength(1);
    expect(b[0].dataset.arg).toBe('https://www.v2.tauri.app/plugin/');
    expect(b[0].textContent).toBe('v2.tauri.app/plugin');
    expect([...d.querySelectorAll('span.src')].map(x => x.textContent)).toEqual(['tauri updater', 'javascript:alert(1)']);
  });

  it('background task, compaction and the usage limit', () => {
    expect(card({ k: 'bg', t: 'npm run dev' }).querySelector('code').textContent).toBe('npm run dev');
    expect(card({ k: 'compact' }).querySelector('.sys').textContent).toBe('Conversation compacted');
    expect(card({ k: 'limit', at: 0 }).textContent).toBe('Usage limit reachedtry again later');
    expect(card({ k: 'limit', at: 1798459800 }).textContent).toMatch(/^Usage limit reachedresets at \d/);
    expect(cardHTML({ k: 'nope' })).toBe('');
  });

  it('a reply puts the cards around the text in a fixed order', () => {
    const m = { w: 'a', t: 'Text', cards: [{ k: 'denied', tools: ['X'] }, { k: 'web', items: ['q'] }, { k: 'todos', items: [{ t: 'A', s: 'completed' }] }, { k: 'think', ms: 1000 }, { k: 'compact' }] };
    const d = dom(aHTML(m, 2, true));
    expect(d.firstElementChild.className).toBe('sys');
    const parts = [...d.querySelector('.ma').children].map(x => x.className.split(' ')[0]);
    expect(parts).toEqual(['note', 'blk', 'md', 'srcs', 'blk']);
  });
});

describe('composer parts', () => {
  it('the / menu lists the commands that match', () => {
    expect(slashHTML('hello')).toBe('');
    expect(slashHTML('/compact now')).toBe('');
    const all = dom(slashHTML('/'));
    expect([...all.querySelectorAll('[data-act=slashPick]')].map(b => b.dataset.arg)).toEqual(SLASH.map(x => x[0]));
    expect([...dom(slashHTML('/C')).querySelectorAll('code')].map(c => c.textContent)).toEqual(['/compact', '/clear']);
    expect(slashHTML('/zzz')).toBe('');
  });

  it('the context meter shows the percent of the window', () => {
    expect(ctxHTML(null)).toBe('');
    expect(ctxHTML({ used: 5, max: 0 })).toBe('');
    const d = dom(ctxHTML({ used: 41200, max: 200000 }));
    expect(d.textContent).toBe('21%');
    expect(d.querySelector('.ctx').title).toBe('Context used: 41,200 of 200,000 tokens');
    expect(dom(ctxHTML({ used: 9e9, max: 1 })).textContent).toBe('100%');
  });
});

describe('agentHTML', () => {
  it('lists the sessions and shows the selected thread', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, e.sessions[0], { draft: '' }));
    expect([...d.querySelectorAll('.si')].map(x => x.dataset.s)).toEqual(['needs', 'idle', 'done']);
    expect(d.querySelector('.si[aria-selected=true] b').textContent).toBe('Rate limiting');
    expect(d.querySelector('.lbl').textContent).toBe('Sessions · 3');
    expect(d.querySelector('.ch h2').textContent).toBe('Rate limiting');
    expect(d.querySelector('.scope').textContent).toBe('3 repos · own worktree');
    expect(d.querySelector('.msg.u .mu').textContent).toContain('Add rate limiting');
    expect(d.querySelector('#msg').placeholder).toBe('Reply, or approve above…');
    expect(d.querySelector('#sendBtn').disabled).toBe(true);
    expect(d.querySelector('.hint').textContent).toContain('official claude CLI with your login and your permission settings');
  });

  it('the composer has attach, Context, the permission mode, the model and the scroll button', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, { ...e.sessions[0], ctx: { used: 1000, max: 200000 } }, { pm: 'plan', model: 'haiku' }));
    expect([...d.querySelectorAll('.box .tools [data-act]')].map(b => b.dataset.act)).toEqual(['attach', 'ctx', 'pmode', 'model']);
    expect(d.querySelector('#pmBtn').textContent).toBe('Plan mode');
    expect(d.querySelector('[data-act=model]').textContent).toBe('Haiku');
    expect(d.querySelector('.ctx').textContent).toBe('1%');
    expect(d.querySelector('#sbtn[data-act=toBottom]')).not.toBeNull();
    const def = dom(agentHTML(e, { ...e.sessions[0], ctx: undefined }, { pm: 'bad', model: 'bad' }));
    expect(def.querySelector('#pmBtn').textContent).toBe('Accept edits');
    expect(def.querySelector('[data-act=model]').textContent).toBe('Default model');
    expect(def.querySelector('.ctx')).toBeNull();
    expect(dom(agentHTML(e, e.sessions[0], { draft: '/re' })).querySelector('#slash code').textContent).toBe('/review');
  });

  it('actions show on the newest reply only', () => {
    const e = epic('api-gateway');
    const card = { k: 'plan', t: 'Plan' };
    const x = { ...e.sessions[2], msgs: [{ w: 'u', t: 'a' }, { w: 'a', t: '1', cards: [card] }, { w: 'u', t: 'b' }, { w: 'a', t: '2', cards: [card] }] };
    expect(dom(agentHTML(e, x)).querySelectorAll('[data-act=planOk]')).toHaveLength(1);
    expect(dom(agentHTML(e, { ...x, state: 'busy', run: {} })).querySelectorAll('[data-act=planOk]'), 'not while a run goes on').toHaveLength(0);
  });

  it('an empty session shows pill suggestions; a draft enables send', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, e.sessions[1], { draft: 'Do it' }));
    expect(d.querySelectorAll('.pills [data-act=sugg]')).toHaveLength(4);
    expect(d.querySelector('.hello h3').textContent).toBe('What should Claude do in API gateway?');
    expect(d.querySelector('#msg').value).toBe('Do it');
    expect(d.querySelector('#sendBtn').disabled).toBe(false);
  });

  it('a busy session has the Thinking blink and a stop button', () => {
    const e = epic('api-gateway');
    const x = { ...e.sessions[1], state: 'busy', msgs: [{ w: 'u', t: 'Go' }], run: { steps: [['eye', 'Read AGENTS.md']], n: 6, think: true } };
    const d = dom(agentHTML(e, x));
    expect(d.querySelector('#live .think').textContent).toBe('Thinking');
    expect(d.querySelector('[data-act=stop]')).not.toBeNull();
    expect(d.querySelector('#msg').placeholder).toBe('Queue a follow-up…');
  });

  it('terminal mode has a terminal slot and no composer; rename shows an input', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, { ...e.sessions[2], mode: 'term' }, { renaming: true, sl: 'closed' }));
    expect(d.querySelector('#xt.term')).not.toBeNull();
    expect(d.querySelector('#comp')).toBeNull();
    expect(d.querySelector('[data-act=mode][data-arg=term]').getAttribute('aria-pressed')).toBe('true');
    expect(d.querySelector('#renIn').value).toBe('API docs');
    expect(d.querySelector('[data-act=sl]').getAttribute('aria-label')).toBe('Show sessions');
  });
});
