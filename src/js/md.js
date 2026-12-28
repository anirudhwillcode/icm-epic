// A small, safe Markdown renderer for Claude's replies.
// It knows paragraphs, lists, headings, code blocks, **bold**, *italic* and
// `code`. All text is escaped first, and links show only their text.
import { esc } from './util.js';

/** Inline marks on text that is already escaped. */
function inline(s) {
  const parts = s.split(/(`[^`\n]+`)/g);
  return parts.map(p => {
    if (p.length > 2 && p.startsWith('`') && p.endsWith('`')) return `<code>${p.slice(1, -1)}</code>`;
    return p
      .replace(/\[([^\]\n]+)\]\((?:[^()\n]|\([^()\n]*\))*\)/g, '$1')
      .replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>')
      .replace(/(^|[\s(])\*([^*\s][^*\n]*)\*(?=[\s).,!?:]|$)/g, '$1<em>$2</em>');
  }).join('');
}

const UL = /^\s*[-*+]\s+(.*)$/;
const OL = /^\s*\d+[.)]\s+(.*)$/;
const HEAD = /^#{1,6}\s+(.*)$/;

/** Markdown text to HTML. */
export function md(text) {
  if (!text) return '';
  const lines = esc(text).replace(/\r\n?/g, '\n').split('\n');
  const out = [];
  let para = [], list = null;
  const endPara = () => { if (para.length) out.push(`<p>${inline(para.join(' '))}</p>`); para = []; };
  const endList = () => { if (list) out.push(`<${list.tag}>${list.items.map(i => `<li>${inline(i)}</li>`).join('')}</${list.tag}>`); list = null; };
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (/^\s*```/.test(l)) {
      endPara(); endList();
      const code = [];
      while (++i < lines.length && !/^\s*```/.test(lines[i])) code.push(lines[i]);
      out.push(`<pre><code>${code.join('\n')}</code></pre>`);
      continue;
    }
    let m;
    if ((m = HEAD.exec(l))) { endPara(); endList(); out.push(`<h4>${inline(m[1])}</h4>`); continue; }
    const ul = UL.exec(l), ol = ul ? null : OL.exec(l);
    if (ul || ol) {
      endPara();
      const tag = ul ? 'ul' : 'ol';
      if (list && list.tag !== tag) endList();
      if (!list) list = { tag, items: [] };
      list.items.push((ul || ol)[1]);
      continue;
    }
    if (!l.trim()) { endPara(); endList(); continue; }
    if (list && /^\s{2,}\S/.test(l)) { list.items[list.items.length - 1] += ' ' + l.trim(); continue; }
    endList();
    para.push(l.trim());
  }
  endPara(); endList();
  return out.join('');
}
