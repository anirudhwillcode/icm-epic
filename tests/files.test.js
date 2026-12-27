// Slice 3: the files mock follows icm_files (names checked, all or nothing,
// de-duplication, events), and the Files view and its actions work on the
// shapes that the Rust crate returns.
import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { createMock } from '../src/js/mock/index.js';
import { files as filesView, onDrop } from '../src/js/views/files.js';

const dom = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };
let m;
const c = (cmd, args) => m.call(cmd, args);
const fresh = async () => c('create_epic', { name: 'Files', end: null, repos: [] });
const fileEvents = e => e.events.filter(x => x.k === 'file');

beforeEach(() => { m = createMock({ now: () => new Date(2026, 11, 27) }); });
afterEach(() => m.dispose());

describe('upload_files (mock) matches icm_files', () => {
  it('keeps the base name of a path and returns Upload shapes', async () => {
    const e = await fresh();
    const r = await c('upload_files', { epic: e.id, paths: ['/home/a/docs/spec.pdf'] });
    expect(r).toEqual([{ n: 'spec.pdf', sz: 0, d: '2026-12-27' }]);
    expect((await c('get_epic', { id: e.id })).uploads[0].n).toBe('spec.pdf');
  });

  it('de-duplicates with " (2)" before the extension, also inside one call', async () => {
    const e = await fresh();
    const r = await c('upload_files', { epic: e.id, paths: ['/a/x.txt', '/b/x.txt', '/c/README', '/d/README'] });
    expect(r.map(u => u.n)).toEqual(['x.txt', 'x (2).txt', 'README', 'README (2)']);
  });

  it('de-duplicates against deliverables', async () => {
    const e = await fresh();
    await c('upload_files', { epic: e.id, paths: ['/t/a.pdf'] });
    await c('make_deliverable', { epic: e.id, name: 'a.pdf', purpose: '' });
    expect((await c('upload_files', { epic: e.id, paths: ['/t/a.pdf'] }))[0].n).toBe('a (2).pdf');
  });

  it('is all or nothing: a bad name stops the whole call', async () => {
    const e = await fresh();
    await expect(c('upload_files', { epic: e.id, paths: ['/a/ok.txt', '/a/.env'] })).rejects.toMatch(/^invalid input: bad file name/);
    expect((await c('get_epic', { id: e.id })).uploads).toEqual([]);
    expect(fileEvents(await c('get_epic', { id: e.id }))).toEqual([]);
  });

  it('rejects an empty list and an empty path', async () => {
    const e = await fresh();
    await expect(c('upload_files', { epic: e.id, paths: [] })).rejects.toBe('invalid input: no files');
    await expect(c('upload_files', { epic: e.id, paths: ['/'] })).rejects.toMatch(/^invalid input/);
  });

  it('adds one file event: the name, or a count', async () => {
    const e = await fresh();
    await c('upload_files', { epic: e.id, paths: ['/a/one.txt'] });
    await c('upload_files', { epic: e.id, paths: ['/a/b.txt', '/a/c.txt'] });
    expect(fileEvents(await c('get_epic', { id: e.id })).map(x => [x.t, x.s])).toEqual([['one.txt', 'Uploaded'], ['2 files uploaded', 'Uploaded']]);
  });

  it('sends workspace://changed and rejects an unknown epic', async () => {
    const e = await fresh();
    const got = [];
    m.on('workspace://changed', p => got.push(p));
    await c('upload_files', { epic: e.id, paths: ['/a/x'] });
    expect(got).toEqual([{ epic: e.id }]);
    await expect(c('upload_files', { epic: 'nope', paths: ['/a/x'] })).rejects.toMatch(/not found/);
  });

  it('keeps unicode and odd characters', async () => {
    const e = await fresh();
    const r = await c('upload_files', { epic: e.id, paths: ["/a/Übersicht 📊 (final) 'q'.txt"] });
    expect(r[0].n).toBe("Übersicht 📊 (final) 'q'.txt");
  });
});

describe('make_deliverable, set_purpose, remove_file (mock)', () => {
  const withUp = async (...names) => {
    const e = await fresh();
    await c('upload_files', { epic: e.id, paths: names.map(n => `/a/${n}`) });
    return e.id;
  };

  it('moves an upload to deliverables with a trimmed purpose and a Deliverable event', async () => {
    const id = await withUp('r.pdf');
    const f = await c('make_deliverable', { epic: id, name: 'r.pdf', purpose: '  For the client ' });
    expect(f).toEqual({ n: 'r.pdf', p: 'For the client', sz: 0, d: '2026-12-27' });
    const e = await c('get_epic', { id });
    expect(e.uploads).toEqual([]);
    expect(e.files[0].n).toBe('r.pdf');
    expect(fileEvents(e).pop()).toMatchObject({ t: 'r.pdf', s: 'Deliverable' });
  });

  it('allows an empty purpose', async () => {
    const id = await withUp('r.pdf');
    expect((await c('make_deliverable', { epic: id, name: 'r.pdf' })).p).toBe('');
  });

  it('puts the newest deliverable first', async () => {
    const id = await withUp('a', 'b');
    await c('make_deliverable', { epic: id, name: 'a', purpose: '' });
    await c('make_deliverable', { epic: id, name: 'b', purpose: '' });
    expect((await c('get_epic', { id })).files.map(f => f.n)).toEqual(['b', 'a']);
  });

  it('errors: missing upload, deliverable name taken, kind mix-up', async () => {
    const id = await withUp('r.pdf');
    await expect(c('make_deliverable', { epic: id, name: 'ghost', purpose: '' })).rejects.toMatch(/^not found/);
    await c('make_deliverable', { epic: id, name: 'r.pdf', purpose: '' });
    await expect(c('set_purpose', { epic: id, name: 'nope', purpose: 'x' })).rejects.toMatch(/^not found/);
    await expect(c('remove_file', { epic: id, kind: 'upload', name: 'r.pdf' })).rejects.toMatch(/^not found/);
    await expect(c('remove_file', { epic: id, kind: 'folder', name: 'r.pdf' })).rejects.toMatch(/^invalid input/);
  });

  it('set_purpose trims and clears; works only on deliverables', async () => {
    const id = await withUp('r.pdf', 'u.pdf');
    await c('make_deliverable', { epic: id, name: 'r.pdf', purpose: 'old' });
    expect((await c('set_purpose', { epic: id, name: 'r.pdf', purpose: ' new ' })).p).toBe('new');
    expect((await c('set_purpose', { epic: id, name: 'r.pdf', purpose: '  ' })).p).toBe('');
    await expect(c('set_purpose', { epic: id, name: 'u.pdf', purpose: 'x' })).rejects.toMatch(/^not found/);
  });

  it('remove_file deletes by kind and returns null', async () => {
    const id = await withUp('a', 'b');
    await c('make_deliverable', { epic: id, name: 'a', purpose: '' });
    expect(await c('remove_file', { epic: id, kind: 'deliverable', name: 'a' })).toBeNull();
    expect(await c('remove_file', { epic: id, kind: 'upload', name: 'b' })).toBeNull();
    const e = await c('get_epic', { id });
    expect([e.files, e.uploads]).toEqual([[], []]);
  });

  it('open_file and reveal_file check that the file exists', async () => {
    const id = await withUp('a');
    expect(await c('open_file', { epic: id, kind: 'upload', name: 'a' })).toBeNull();
    expect(await c('reveal_file', { epic: id, kind: 'upload', name: 'a' })).toBeNull();
    await expect(c('open_file', { epic: id, kind: 'deliverable', name: 'a' })).rejects.toMatch(/^not found/);
  });

  it.each(['', '.', '..', '../x', 'a/b', 'a\\b', '/etc/passwd', '.hidden', 'x\0y'])('rejects the unsafe name %j', async bad => {
    const id = await withUp('a');
    for (const [cmd, extra] of [['make_deliverable', { purpose: '' }], ['set_purpose', { purpose: 'p' }]]) {
      await expect(c(cmd, { epic: id, name: bad, ...extra })).rejects.toMatch(/^invalid input/);
    }
    for (const cmd of ['remove_file', 'open_file', 'reveal_file']) {
      await expect(c(cmd, { epic: id, kind: 'upload', name: bad })).rejects.toMatch(/^invalid input/);
    }
  });
});

describe('Files view', () => {
  const epic = async () => {
    const e = await fresh();
    await c('upload_files', { epic: e.id, paths: ['/a/a.pdf', '/a/b.png'] });
    await c('make_deliverable', { epic: e.id, name: 'a.pdf', purpose: '' });
    await c('upload_files', { epic: e.id, paths: ['/a/<img src=x onerror=1>.txt'] });
    return c('get_epic', { id: e.id });
  };

  it('shows the purpose input only for a deliverable without a purpose', async () => {
    const e = await epic();
    const d = dom(filesView(e));
    expect(d.querySelector('#pur0')).not.toBeNull();
    await c('set_purpose', { epic: e.id, name: 'a.pdf', purpose: 'Why' });
    const d2 = dom(filesView(await c('get_epic', { id: e.id })));
    expect(d2.querySelector('#pur0')).toBeNull();
    expect(d2.querySelector('.nm span').textContent).toBe('Why');
  });

  it('escapes file names', async () => {
    const d = dom(filesView(await epic()));
    expect(d.querySelector('img')).toBeNull();
    expect(d.textContent).toContain('<img src=x onerror=1>.txt');
  });

  it('lists a make-deliverable button per upload and shows both counts', async () => {
    const d = dom(filesView(await epic()));
    expect(d.querySelectorAll('[data-act=mkDel]')).toHaveLength(2);
    expect([...d.querySelectorAll('.shead .faint')].map(x => x.textContent)).toEqual(['1', '2']);
  });

  it('has the drop zone with a multiple file input', async () => {
    const d = dom(filesView(await epic()));
    expect(d.querySelector('#fDrop #fIn').multiple).toBe(true);
  });

  it('onDrop sends the real paths to upload_files', async () => {
    const calls = [];
    const call = (cmd, args) => { calls.push([cmd, args]); return Promise.resolve([]); };
    await onDrop(['/x/a', '/y/b'], { call, epic: 'e1' });
    expect(calls).toEqual([['upload_files', { epic: 'e1', paths: ['/x/a', '/y/b'] }]]);
  });

  it('empty states', () => {
    const d = dom(filesView({ files: [], uploads: [] }));
    expect([...d.querySelectorAll('.empty')].map(x => x.textContent)).toEqual(['No deliverables yet', 'Nothing uploaded']);
  });
});
