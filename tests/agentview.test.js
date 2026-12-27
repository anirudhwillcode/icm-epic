import { describe, it, expect } from 'vitest';
import { aHTML, askHTML, liveHTML, agentHTML } from '../src/js/views/agent.js';
import { epic } from './fixtures/data.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };

describe('agent parts', () => {
  it('a reply folds its steps and files with a summary', () => {
    const e = epic('api-gateway');
    const d = dom(aHTML(e.sessions[0].msgs[1]));
    expect(d.querySelector('summary').textContent).toBe('6 steps · 3 files · +99 −3 · 1m 48s');
    expect(d.querySelectorAll('.steps')[0].children).toHaveLength(6);
    expect(d.querySelectorAll('.steps')[1].textContent).toContain('+52−1');
  });

  it('a reply without steps has no details', () => {
    expect(dom(aHTML({ w: 'a', t: 'Stopped.', steps: [], files: [], time: '' })).querySelector('details')).toBeNull();
  });

  it('the approval card and its answers', () => {
    const m = { w: 'ask', t: 'Push?', prs: [['a', null, 1, 0]] };
    expect(dom(askHTML(m)).querySelectorAll('[data-act=ask]')).toHaveLength(2);
    expect(dom(askHTML({ ...m, done: 'no' })).textContent).toBe('Not pushed');
    expect(dom(askHTML({ ...m, prs: [['a', 143, 1, 0], ['b', 88, 1, 0]], done: 'ok' })).textContent).toBe('Pushed · PR #143, PR #88 opened');
  });

  it('the live line shows the last step and the count', () => {
    expect(liveHTML({ state: 'busy', run: { steps: [['eye', 'Read'], ['edit', 'Edit x']], n: 5 } })).toContain('Edit x<span class="faint">2/5</span>');
    expect(liveHTML({ state: 'busy', run: { steps: [['eye', 'Read']] } })).toContain('<span class="faint">1</span>');
    expect(liveHTML({ state: 'done' })).toBe('');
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
    expect(d.querySelector('.mu').textContent).toContain('Add rate limiting');
    expect(d.querySelector('#msg').placeholder).toBe('Reply, or approve above…');
    expect(d.querySelector('#sendBtn').disabled).toBe(true);
  });

  it('an empty session shows suggestions; a draft enables send', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, e.sessions[1], { draft: 'Do it' }));
    expect(d.querySelectorAll('[data-act=sugg]')).toHaveLength(3);
    expect(d.querySelector('.empty > span:not(.eav)').textContent).toBe('What should Claude do in API gateway?');
    expect(d.querySelector('#msg').value).toBe('Do it');
    expect(d.querySelector('#sendBtn').disabled).toBe(false);
  });

  it('a busy session has the live line and a stop button', () => {
    const e = epic('api-gateway');
    const x = { ...e.sessions[1], state: 'busy', msgs: [{ w: 'u', t: 'Go' }], run: { steps: [['eye', 'Read AGENTS.md']], n: 6 } };
    const d = dom(agentHTML(e, x));
    expect(d.querySelector('.live').textContent).toBe('Read AGENTS.md1/6');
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
