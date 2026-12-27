// Epic files: the drop zone, deliverables and uploads.
import { I } from '../icons.js';
import { esc, fmt, kb } from '../util.js';
import { ft } from './parts.js';

export function files(e) {
  return `<label class="drop" id="fDrop">${I('upload')}<span>Drop files here, or <u>browse</u></span><input type="file" id="fIn" multiple hidden></label>
  <div class="shead"><h2>${I('pkg')}Deliverables</h2><span class="faint">${e.files.length}</span></div>
  ${e.files.length ? `<div class="list">${e.files.map((f, i) => `<div class="li">${ft(f.n)}<div class="nm"><b>${esc(f.n)}</b>${f.p ? `<span>${esc(f.p)}</span>` : `<input id="pur${i}" data-pur="${i}" placeholder="What is this file for? Press Enter" aria-label="Purpose">`}</div>
     <span class="sz">${kb(f.sz)}</span><span class="sz">${fmt(f.d)}</span><button class="icon" data-size="sm" data-variant="ghost" data-act="fileMenu" data-arg="${i}" aria-label="File actions">${I('more')}</button></div>`).join('')}</div>`
    : `<div class="list empty">${I('file')}No deliverables yet</div>`}
  <div class="shead" style="margin-top:28px"><h2>${I('upload')}Uploads</h2><span class="faint">${e.uploads.length}</span></div>
  ${e.uploads.length ? `<div class="list">${e.uploads.map((u, i) => `<div class="li">${ft(u.n)}<div class="nm"><b>${esc(u.n)}</b></div><span class="sz">${kb(u.sz)}</span>
     <button data-size="sm" data-act="mkDel" data-arg="${i}">Make deliverable</button></div>`).join('')}</div>`
    : `<div class="list empty">${I('upload')}Nothing uploaded</div>`}`;
}

/** Drop handler: copies the dropped paths into uploads/. */
export const onDrop = (paths, { call, epic }) => call('upload_files', { epic, paths });
