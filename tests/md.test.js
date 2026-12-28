// The small Markdown renderer for Claude's replies.
import { describe, it, expect } from 'vitest';
import { md } from '../src/js/md.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };

describe('md', () => {
  it('renders bold, inline code and paragraphs', () => {
    const d = dom(md('This is the **KYC revamp** epic.\n\nIt links `kyc-service`.'));
    expect(d.querySelectorAll('p').length).toBe(2);
    expect(d.querySelector('strong').textContent).toBe('KYC revamp');
    expect(d.querySelector('code').textContent).toBe('kyc-service');
  });

  it('renders bullet and numbered lists', () => {
    const d = dom(md('Files:\n- `a.pdf`\n- b.pdf\n\n1. Read it.\n2. Plan it.'));
    expect([...d.querySelectorAll('ul li')].map(l => l.textContent)).toEqual(['a.pdf', 'b.pdf']);
    expect([...d.querySelectorAll('ol li')].map(l => l.textContent)).toEqual(['Read it.', 'Plan it.']);
    expect(d.querySelector('p').textContent).toBe('Files:');
  });

  it('renders headings and code blocks', () => {
    const d = dom(md('## Next\n```sh\nnpm test\n```'));
    expect(d.querySelector('h4').textContent).toBe('Next');
    expect(d.querySelector('pre code').textContent).toBe('npm test');
  });

  it('escapes HTML everywhere', () => {
    const d = dom(md('<img src=x onerror=alert(1)> **<b>x</b>** `<i>`\n- <script>'));
    expect(d.querySelector('img,b,i,script')).toBeNull();
    expect(d.textContent).toContain('<img src=x onerror=alert(1)>');
  });

  it('shows link text and never makes a link', () => {
    const d = dom(md('See [the docs](javascript:alert(1)).'));
    expect(d.querySelector('a')).toBeNull();
    expect(d.textContent).toBe('See the docs.');
  });

  it('copes with text that is still streaming', () => {
    const d = dom(md('Partial **bold and `open code'));
    expect(d.textContent).toBe('Partial **bold and `open code');
    const c = dom(md('```js\nlet a = 1'));
    expect(c.querySelector('pre code').textContent).toBe('let a = 1');
    expect(md('')).toBe('');
  });
});
