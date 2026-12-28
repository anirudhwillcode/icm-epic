// Epic files: the drop zone, deliverables and uploads, and the file viewer.
import { I } from '../icons.js';
import { esc, fmt, kb } from '../util.js';
import { md } from '../md.js';
import { ft } from './parts.js';

/** The `data-arg` of a file: `kind:name`. The kind has no colon. */
export const fileArg = (kind, name) => `${kind}:${name}`;
/** `kind:name` back to `{ kind, name }`. */
export const parseFileArg = arg => {
  const s = String(arg), i = s.indexOf(':');
  return { kind: s.slice(0, i), name: s.slice(i + 1) };
};

/** The file name as a button that opens the viewer. */
const nameBtn = (kind, n) => `<button type="button" class="fname" data-act="view" data-arg="${esc(fileArg(kind, n))}" title="View ${esc(n)}">${esc(n)}</button>`;

export function files(e) {
  return `<label class="drop" id="fDrop">${I('upload')}<span>Drop files here, or <u>browse</u></span><input type="file" id="fIn" multiple hidden></label>
  <div class="shead"><h2>${I('pkg')}Deliverables</h2><span class="faint">${e.files.length}</span></div>
  ${e.files.length ? `<div class="list">${e.files.map((f, i) => `<div class="li" data-view="${esc(fileArg('deliverable', f.n))}">${ft(f.n)}<div class="nm">${nameBtn('deliverable', f.n)}${f.p ? `<span>${esc(f.p)}</span>` : `<input id="pur${i}" data-pur="${i}" placeholder="What is this file for? Press Enter" aria-label="Purpose">`}</div>
     <span class="sz">${kb(f.sz)}</span><span class="sz">${fmt(f.d)}</span><button class="icon" data-size="sm" data-variant="ghost" data-act="fileMenu" data-arg="${i}" aria-label="File actions">${I('more')}</button></div>`).join('')}</div>`
    : `<div class="list empty">${I('file')}No deliverables yet</div>`}
  <div class="shead" style="margin-top:28px"><h2>${I('upload')}Uploads</h2><span class="faint">${e.uploads.length}</span></div>
  ${e.uploads.length ? `<div class="list">${e.uploads.map((u, i) => `<div class="li" data-view="${esc(fileArg('upload', u.n))}">${ft(u.n)}<div class="nm">${nameBtn('upload', u.n)}</div><span class="sz">${kb(u.sz)}</span>
     <button data-size="sm" data-act="mkDel" data-arg="${i}">Make deliverable</button></div>`).join('')}</div>`
    : `<div class="list empty">${I('upload')}Nothing uploaded</div>`}`;
}

/** The body of the viewer for one FilePreview. */
export function viewerBody(p, kind) {
  if (p.kind === 'image') return `<div class="fv-img"><img src="${esc(p.body)}" alt="${esc(p.n)}"></div>`;
  if (p.kind === 'text') {
    const cut = p.cut ? `<p class="fv-cut">${I('file')}The file is ${kb(p.sz)}. The viewer shows only the start. Open it in the default app to see all of it.</p>` : '';
    const isMd = /\.(md|markdown)$/i.test(p.n);
    if (!p.body.trim()) return `<div class="empty">${I('file')}The file is empty</div>`;
    return cut + (isMd ? `<div class="md fv-md">${md(p.body)}</div>` : `<pre class="fv-pre">${esc(p.body)}</pre>`);
  }
  return `<div class="empty">${I('file')}No preview for this file type<button type="button" data-variant="primary" data-act="fOpen" data-arg="${esc(fileArg(kind, p.n))}">${I('ext')}Open in default app</button></div>`;
}

/** The whole viewer form: a header with the actions, and the body. */
export function viewer(p, kind) {
  const a = esc(fileArg(kind, p.n));
  return `<header>${ft(p.n)}<div class="fv-t"><h2>${esc(p.n)}</h2><small>${kb(p.sz)}</small></div><span class="sp"></span>
    <button type="button" data-size="sm" data-act="fOpen" data-arg="${a}">${I('ext')}Open in app</button>
    <button type="button" class="icon" data-size="sm" data-variant="ghost" data-act="fReveal" data-arg="${a}" aria-label="Show in folder" title="Show in folder">${I('folder')}</button>
    <button class="icon" data-size="sm" data-variant="ghost" value="cancel" formnovalidate aria-label="Close">${I('x')}</button></header>
    <div class="dbody fv-body">${viewerBody(p, kind)}</div>`;
}

/** Drop handler: copies the dropped paths into uploads/. */
export const onDrop = (paths, { call, epic }) => call('upload_files', { epic, paths });
