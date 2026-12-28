// Calm view details that the real backend needs: no steps yet, a queued follow-up, an approval without PR numbers.
import { describe, it, expect } from 'vitest';
import { askHTML, liveHTML, agentHTML, aHTML } from '../src/js/views/agent.js';
import { epic } from './fixtures/data.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };
const busy = (e, extra = {}) => ({ ...e.sessions[1], state: 'busy', msgs: [{ w: 'u', t: 'Go' }], run: { steps: [] }, ...extra });

describe('calm view with the real backend', () => {
  it('a busy session with no step yet shows a working line', () => {
    const d = dom(liveHTML({ state: 'busy', run: { steps: [] } }));
    expect(d.querySelector('.live').textContent).toBe('Working…');
    expect(d.querySelector('svg')).not.toBeNull();
    expect(dom(liveHTML({ state: 'busy' })).querySelector('.live').textContent).toBe('Working…');
    expect(liveHTML({ state: 'idle', run: { steps: [] } })).toBe('');
  });

  it('shows the queued follow-up under the live line, escaped', () => {
    const e = epic('api-gateway');
    const d = dom(agentHTML(e, busy(e, { queue: 'Then <b>write</b> docs' })));
    const q = d.querySelector('.qd');
    expect(q.textContent).toBe('Queued · Then <b>write</b> docs');
    expect(q.querySelector('b')).toBeNull();
    expect(d.querySelector('.live')).not.toBeNull();
    expect(d.querySelector('.thr').innerHTML.indexOf('class="live"')).toBeLessThan(d.querySelector('.thr').innerHTML.indexOf('class="qd"'));
  });

  it('shows no queue line when nothing is queued', () => {
    const e = epic('api-gateway');
    expect(dom(agentHTML(e, busy(e))).querySelector('.qd')).toBeNull();
  });

  it('an approved card without PR numbers still reads well', () => {
    const m = { w: 'ask', t: 'Push?', prs: [['a', null, 1, 0]], done: 'ok' };
    expect(dom(askHTML(m)).textContent).toBe('Pushed');
  });

  it('a stopped or failed run is a plain reply with no details', () => {
    const e = epic('api-gateway');
    const x = { ...e.sessions[1], state: 'idle', msgs: [{ w: 'u', t: 'Go' }, { w: 'a', t: 'Claude failed: boom', steps: [], files: [], time: '' }] };
    const d = dom(agentHTML(e, x));
    expect(d.querySelector('.ma').textContent).toBe('Claude failed: boom');
    expect(d.querySelector('details')).toBeNull();
  });

  it('a reply with files but no steps still folds the files', () => {
    const e = epic('api-gateway');
    const m = { w: 'a', t: 'ok', steps: [], files: [['a.rs', 2, 1]], time: '3s' };
    const d = dom(agentHTML(e, { ...e.sessions[1], msgs: [m] }));
    expect(d.querySelector('summary').textContent).toBe('0 steps · 1 file · +2 −1 · 3s');
    expect(d.querySelector('details').textContent).toContain('a.rs');
  });

  it('streams the reply text, as Markdown, above the live line', () => {
    const d = dom(liveHTML({ state: 'busy', run: { steps: [['eye', 'Read a.md']], text: 'The **KYC** epic:\n- `a.pdf`' } }));
    const t = d.querySelector('#live .ma.streaming');
    expect(t.querySelector('strong').textContent).toBe('KYC');
    expect(t.querySelector('li code').textContent).toBe('a.pdf');
    expect(t.querySelector('.caret')).not.toBeNull();
    expect(d.querySelector('#live .live').textContent).toContain('Read a.md');
  });

  it('renders a finished reply as Markdown, escaped', () => {
    const d = dom(aHTML({ w: 'a', t: 'Done: **2 files**.\n- <b>x</b>', steps: [], files: [] }));
    expect(d.querySelector('.md strong').textContent).toBe('2 files');
    expect(d.querySelector('.md li').textContent).toBe('<b>x</b>');
  });
});


describe('the streaming caret', () => {
  it('sits inside the last paragraph or list item', () => {
    const p = dom(liveHTML({ state: 'busy', run: { steps: [], text: 'One.\n\nTwo' } }));
    expect(p.querySelector('.md p:last-child .caret')).not.toBeNull();
    const l = dom(liveHTML({ state: 'busy', run: { steps: [], text: '- a\n- b' } }));
    expect(l.querySelector('.md li:last-child .caret')).not.toBeNull();
    expect(l.querySelectorAll('.caret').length).toBe(1);
  });
});
