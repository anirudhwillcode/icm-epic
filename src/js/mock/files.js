// Mock: upload_files, paste_image, make_deliverable, set_purpose, remove_file, open_file, read_file, reveal_file.
const IMG = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'bmp', 'ico', 'avif'];
const TEXT = ['md', 'txt', 'json', 'jsonl', 'yaml', 'yml', 'csv', 'tsv', 'log', 'html', 'xml', 'js', 'ts', 'rs', 'py', 'sh', 'toml', 'sql', 'css'];
/** A 1x1 grey PNG. */
const DOT = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
const base = p => String(p).replace(/[\\/]+$/, '').split(/[\\/]/).pop();
/** One visible path part, like icm_core::valid_file_name plus no leading dot. */
const okName = n => !!n && n !== '.' && n !== '..' && !/[\\/\0]/.test(n) && !n.startsWith('.');
const check = n => { if (!okName(n)) throw `invalid input: bad file name: ${JSON.stringify(n)}`; };

export default function files(ctx) {
  const list = (e, kind) => {
    if (kind === 'deliverable') return e.files;
    if (kind === 'upload') return e.uploads;
    throw `invalid input: bad FileKind: "${kind}"`;
  };
  const find = (e, kind, name) => {
    check(name);
    const l = list(e, kind), i = l.findIndex(f => f.n === name);
    if (i < 0) throw `not found: ${kind} ${name}`;
    return [l, i];
  };
  /** `a.pdf` is free, else `a (2).pdf`, `a (3).pdf`. */
  const free = (e, n) => {
    const taken = x => e.uploads.some(u => u.n === x) || e.files.some(f => f.n === x);
    if (!taken(n)) return n;
    const dot = n.lastIndexOf('.'), stem = dot > 0 ? n.slice(0, dot) : n, ext = dot > 0 ? n.slice(dot) : '';
    for (let i = 2; ; i++) if (!taken(`${stem} (${i})${ext}`)) return `${stem} (${i})${ext}`;
  };
  return {
    handlers: {
      upload_files: ({ epic, paths = [] }) => {
        const e = ctx.epic(epic);
        if (!paths.length) throw 'invalid input: no files';
        const names = paths.map(base);
        names.forEach(check);
        const d = ctx.today();
        const added = [];
        for (const n of names) {
          const u = { n: free(e, n), sz: 0, d };
          e.uploads.unshift(u);
          added.push(u);
        }
        ctx.addEvent(e, { d, k: 'file', t: added.length > 1 ? `${added.length} files uploaded` : added[0].n, s: 'Uploaded' });
        ctx.changed(epic);
        return added;
      },
      paste_image: ({ epic, ext, data }) => {
        const e = ctx.epic(epic);
        const x = ext === 'jpeg' ? 'jpg' : ext;
        if (!['png', 'jpg', 'gif', 'webp'].includes(x)) throw `invalid input: image type ${JSON.stringify(ext)}`;
        if (typeof data !== 'string' || !data || !/^[A-Za-z0-9+/=\r\n]+$/.test(data)) throw 'invalid input: bad image data';
        const d = ctx.today(), u = { n: free(e, `pasted-${d}-120000.${x}`), sz: Math.floor((data.length * 3) / 4), d };
        e.uploads.unshift(u);
        ctx.addEvent(e, { d, k: 'file', t: u.n, s: 'Pasted' });
        ctx.changed(epic);
        return u;
      },
      make_deliverable: ({ epic, name, purpose = '' }) => {
        const e = ctx.epic(epic);
        const [l, i] = find(e, 'upload', name);
        if (e.files.some(f => f.n === name)) throw `already exists: ${name}`;
        const u = l.splice(i, 1)[0];
        const f = { n: u.n, p: String(purpose).trim(), sz: u.sz, d: ctx.today() };
        e.files.unshift(f);
        ctx.addEvent(e, { d: f.d, k: 'file', t: f.n, s: 'Deliverable' });
        ctx.changed(epic);
        return f;
      },
      set_purpose: ({ epic, name, purpose = '' }) => {
        const e = ctx.epic(epic);
        const [l, i] = find(e, 'deliverable', name);
        l[i].p = String(purpose).trim();
        ctx.changed(epic);
        return l[i];
      },
      remove_file: ({ epic, kind, name }) => {
        const e = ctx.epic(epic);
        const [l, i] = find(e, kind, name);
        l.splice(i, 1);
        ctx.changed(epic);
        return null;
      },
      open_file: ({ epic, kind, name }) => { find(ctx.epic(epic), kind, name); return null; },
      read_file: ({ epic, kind, name }) => {
        const [l, i] = find(ctx.epic(epic), kind, name), f = l[i];
        const ext = (name.split('.').pop() || '').toLowerCase();
        const out = { n: f.n, sz: f.sz, kind: 'other', body: '', cut: false };
        if (IMG.includes(ext)) return { ...out, kind: 'image', body: DOT };
        if (TEXT.includes(ext) || !name.includes('.')) return { ...out, kind: 'text', body: `# ${f.n}\n\nThe mock backend has no file content. The Tauri app shows the real text.\n` };
        return out;
      },
      reveal_file: ({ epic, kind, name }) => { find(ctx.epic(epic), kind, name); return null; },
    },
  };
}
