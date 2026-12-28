import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';

vi.mock('../src/js/views/term.js', () => ({ mountTerm: vi.fn(), closeTerm: vi.fn(), termOpen: () => false }));

import { start, go, act, deepLink, dropTarget, applyTheme, getTheme, onAgentUpdate } from '../src/js/app.js';
import { setMock, call } from '../src/js/api.js';
import { createMock } from '../src/js/mock/index.js';
import { S, data } from '../src/js/store.js';
import { mountTerm } from '../src/js/views/term.js';
import { loadBody } from './dom.js';

const $ = id => document.getElementById(id);
const q = s => document.querySelector(s);
const qa = s => [...document.querySelectorAll(s)];
const toasts = () => qa('.toast b').map(b => b.textContent);
const key = (el, k, o = {}) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, ...o }));
let mock;

beforeEach(() => {
  localStorage.clear();
  location.hash = '';
  loadBody();
  Object.assign(S, { view: 'home', epic: null, tab: 'overview', filter: 'all', tl: null, fresh: null, sl: 'open', cur: {}, renaming: null });
  data.epic = null;
  mock = createMock({ stepMs: 5, now: () => new Date(2026, 11, 27) });
  setMock(mock);
});
afterEach(() => mock.dispose());

describe('deepLink', () => {
  it('parses epic links and the arena', () => {
    expect(deepLink('#epic/api-gateway/agent')).toEqual({ epic: 'api-gateway', tab: 'agent' });
    expect(deepLink('#epic/kyc-revamp')).toEqual({ epic: 'kyc-revamp', tab: 'overview' });
    expect(deepLink('#epic/kyc-revamp/bogus')).toEqual({ epic: 'kyc-revamp', tab: 'overview' });
    expect(deepLink('#arena')).toEqual({ view: 'arena' });
    expect(deepLink('#epic/../x')).toBeNull();
    expect(deepLink('')).toBeNull();
  });
});

describe('router and last epic', () => {
  it('starts on home without a last epic', async () => {
    await start();
    expect(S.view).toBe('home');
    expect(qa('.ecard[data-act=open]')).toHaveLength(3);
    expect(q('.foot').textContent).toContain('Browser · sample data');
    expect($('barL').textContent).toContain('Epics');
  });

  it('reopens the last epic and forgets it on home', async () => {
    localStorage.setItem('icm-last', 'kyc-revamp');
    await start();
    expect(S.view).toBe('epic');
    expect(q('h1').textContent).toBe('KYC revampActive');
    expect(q('.sw .nm').textContent).toBe('KYC revamp');
    await act('home');
    expect(localStorage.getItem('icm-last')).toBe('');
    await act('open', 'report-v3');
    expect(localStorage.getItem('icm-last')).toBe('report-v3');
  });

  it('ignores a last epic that is gone', async () => {
    localStorage.setItem('icm-last', 'deleted-epic');
    await start();
    expect(S.view).toBe('home');
  });

  it('follows a deep link at start', async () => {
    location.hash = '#epic/api-gateway/files';
    await start();
    expect(S.tab).toBe('files');
    expect($('fDrop')).not.toBeNull();
    location.hash = '#arena';
    await start();
    expect(S.view).toBe('arena');
    expect(q('h1').textContent).toBe('Repo arena');
  });

  it('a failed open goes home with an error toast', async () => {
    await start();
    await go({ view: 'epic', epic: 'nope', tab: 'overview' });
    expect(S.view).toBe('home');
    expect(toasts()).toContain('Something went wrong');
  });
});

describe('epic tabs and actions', () => {
  beforeEach(async () => { await start(); await act('open', 'api-gateway'); });

  it('switches tabs from the bar', async () => {
    q('[data-act=tab][data-arg=repos]').click();
    await vi.waitFor(() => expect(qa('tbody tr')).toHaveLength(3));
    expect(q('tbody code').textContent).toBe('feature/api-gateway');
    q('[data-act=tab][data-arg=files]').click();
    await vi.waitFor(() => expect($('fDrop')).not.toBeNull());
    q('[data-act=tab][data-arg=agent]').click();
    await vi.waitFor(() => expect($('agentHost')).not.toBeNull());
    expect(q('[role=tab][aria-selected=true]').textContent).toContain('Agent');
    expect(q('.count').textContent).toBe('1');
  });

  it('filters the timeline', async () => {
    expect(qa('.ev'), 'Milestones first').toHaveLength(3);
    q('[data-act=tl][data-arg=""]').click();
    expect(qa('.ev'), 'All, without agent sessions').toHaveLength(8);
    q('[data-act=tl][data-arg=pr]').click();
    expect(qa('.ev')).toHaveLength(2);
  });

  it('adds a note with Enter', async () => {
    const n = $('noteIn');
    n.value = 'Ship on a Friday? No.';
    key(n, 'Enter');
    await vi.waitFor(() => expect(qa('.notes li')).toHaveLength(4));
    expect(toasts()).toContain('Note added');
    expect(document.activeElement.id).toBe('noteIn');
  });

  it('uploads dropped paths in the files tab, then makes a deliverable', async () => {
    expect(dropTarget()).toBeNull();
    await act('tab', 'files');
    const t = dropTarget();
    expect(t.zone).toBe('fDrop');
    await t.run(['/home/u/Downloads/spec.pdf']);
    expect(toasts()).toContain('File uploaded');
    expect(qa('[data-act=mkDel]')).toHaveLength(3);
    await act('mkDel', '0');
    expect(document.activeElement.id).toBe('pur0');
    const p = $('pur0');
    p.value = 'The spec';
    key(p, 'Enter');
    await vi.waitFor(() => expect(toasts()).toContain('Saved'));
    expect(data.epic.files[0]).toMatchObject({ n: 'spec.pdf', p: 'The spec' });
  });

  it('opens the viewer when a file row is clicked, but not from its buttons', async () => {
    await act('tab', 'files');
    q('[data-view="upload:vercel-limits.md"] .sz').click();
    await vi.waitFor(() => expect($('dView').open).toBe(true));
    expect(q('#fView h2').textContent).toBe('vercel-limits.md');
    expect(q('#fView .fv-md h4').textContent).toBe('vercel-limits.md');
    $('dView').open = false;
    q('[data-view="upload:vercel-limits.md"] [data-act=mkDel]').click();
    await vi.waitFor(() => expect(data.epic.files[0].n).toBe('vercel-limits.md'));
    expect($('dView').open).toBe(false);
    q('[data-view="deliverable:vercel-limits.md"] .fname').click();
    await vi.waitFor(() => expect($('dView').open).toBe(true));
  });

  it('pauses the epic from its menu', async () => {
    q('[data-act=epicMenu]').click();
    expect($('menu').classList.contains('on')).toBe(true);
    const pause = qa('#menu button').find(b => b.textContent === 'Pause epic');
    pause.click();
    await vi.waitFor(() => expect(q('h1 .badge').textContent).toBe('Paused'));
  });

  it('opens main.html and syncs', async () => {
    await act('mainhtml');
    expect(toasts()).toContain('main.html');
    await act('sync');
    expect(toasts()).toContain('Synced');
  });

  it('keyboard: Ctrl+K palette, Ctrl+I agent, Ctrl+B session list', async () => {
    key(document.body, 'k', { ctrlKey: true });
    expect($('pal').open).toBe(true);
    key(document.body, 'k', { ctrlKey: true });
    expect($('pal').open).toBe(false);
    key(document.body, 'i', { ctrlKey: true });
    await vi.waitFor(() => expect($('agentHost')).not.toBeNull());
    key(document.body, 'b', { ctrlKey: true });
    expect($('agentHost').dataset.sl).toBe('closed');
  });
});

describe('agent flow', () => {
  beforeEach(async () => { await start(); await act('open', 'kyc-revamp'); await act('tab', 'agent'); });

  it('sends a message, shows the run, then approves the push', async () => {
    await act('newSes');
    expect(q('.ch h2').textContent).toBe('New session');
    const t = $('msg');
    t.value = 'Add a review screen to admin-web.';
    t.dispatchEvent(new Event('input', { bubbles: true }));
    expect($('sendBtn').disabled).toBe(false);
    key(t, 'Enter');
    await vi.waitFor(() => expect(q('.ch h2').textContent).toBe('Add a review'));
    await vi.waitFor(() => expect(q('.ask')).not.toBeNull());
    expect(q('.si[aria-selected=true]').dataset.s).toBe('needs');
    q('[data-act=ask][data-arg=ok]').click();
    await vi.waitFor(() => expect(qa('.note').at(-1)?.textContent).toMatch(/^Pushed · PR #\d+ opened$/));
    expect(toasts()).toContain('1 PR opened');
  });

  it('stops a run', async () => {
    mock.dispose();
    mock = createMock({ stepMs: 1000, now: () => new Date(2026, 11, 27) });
    setMock(mock);
    await start();
    await act('open', 'kyc-revamp');
    await act('tab', 'agent');
    await act('newSes');
    const t = $('msg');
    t.value = 'Long job';
    t.dispatchEvent(new Event('input', { bubbles: true }));
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(q('[data-act=stop]')).not.toBeNull());
    q('[data-act=stop]').click();
    await vi.waitFor(() => expect(qa('.ma .md').at(-1)?.textContent).toBe('Stopped. Nothing was pushed.'));
  });

  it('suggestions and context fill the draft', async () => {
    await act('newSes');
    q('[data-act=sugg]').click();
    expect($('msg').value).toBe('Summarize where this epic stands');
    q('[data-act=ctx]').click();
    qa('#menu button').find(b => b.textContent === 'notes.md').click();
    expect($('msg').value).toBe('Summarize where this epic stands @notes.md ');
  });

  it('renames, switches to the terminal and closes a session', async () => {
    q('[data-act=sesMenu]').click();
    qa('#menu button').find(b => b.textContent === 'Rename').click();
    const r = $('renIn');
    expect(r.value).toBe('Vendor research');
    r.value = 'Vendors';
    key(r, 'Enter');
    await vi.waitFor(() => expect(q('.ch h2').textContent).toBe('Vendors'));
    q('[data-act=mode][data-arg=term]').click();
    await vi.waitFor(() => expect($('xt')).not.toBeNull());
    expect(mountTerm).toHaveBeenCalled();
    q('[data-act=sesMenu]').click();
    qa('#menu button').find(b => b.textContent === 'Close session').click();
    // the last session closed: a new empty one is made
    await vi.waitFor(() => expect(q('.ch h2').textContent).toBe('New session'));
  });

  it('a run that ends in another epic shows a toast', async () => {
    await onAgentUpdate({ epic: 'api-gateway' });
    await call('send_message', { epic: 'api-gateway', session: 's2', text: 'Export it' });
    await onAgentUpdate({ epic: 'api-gateway' });
    await vi.waitFor(async () => {
      await onAgentUpdate({ epic: 'api-gateway' });
      expect(toasts()).toContain('Report export · API gateway');
    });
  });
});

describe('live updates and theme', () => {
  it('a change from outside the app shows up', async () => {
    await start();
    await act('open', 'report-v3');
    await call('add_note', { epic: 'report-v3', text: 'Written by claude in a terminal' });
    await vi.waitFor(() => expect(qa('.notes li').map(l => l.textContent)).toContain('Written by claude in a terminal'));
  });

  it('the arena adds dropped folders and reports clashes', async () => {
    await start();
    await act('arena');
    const t = dropTarget();
    await t.run(['/home/u/src/payments', '/home/u/src/admin-web']);
    expect(toasts()).toEqual(expect.arrayContaining(['Repo added', 'Already in the arena']));
    expect(qa('tbody tr')).toHaveLength(6);
  });

  it('applies and stores the theme', async () => {
    await start();
    applyTheme('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(localStorage.getItem('icm-theme')).toBe('dark');
    expect(getTheme()).toBe('dark');
    applyTheme('system');
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
  });

  it('filters home by status', async () => {
    await start();
    q('[data-act=filter][data-arg=paused]').click();
    expect(qa('.ecard[data-act=open]').map(c => c.dataset.arg)).toEqual(['report-v3']);
  });
});

describe('dialog flows and menus', () => {
  const closeDlg = (id, rv) => { const d = $(id); d.returnValue = rv; d.close(); };

  it('makes a new epic from the dialog', async () => {
    await start();
    const p = act('newEpic');
    $('nName').value = 'Bureau pull v2';
    qa('#fNew input[type=checkbox]')[0].checked = true;
    closeDlg('dNew', 'ok');
    await p;
    await vi.waitFor(() => expect(q('h1')?.textContent).toBe('Bureau pull v2Active'));
    expect(toasts()).toContain('Epic created');
    expect(localStorage.getItem('icm-last')).toBe('bureau-pull-v2');
  });

  it('links repos and adds a milestone', async () => {
    await start();
    await act('open', 'report-v3');
    await act('tab', 'repos');
    let p = act('linkRepo');
    qa('#fLink input[type=checkbox]')[0].checked = true;
    closeDlg('dLink', 'ok');
    await p;
    expect(toasts()).toContain('Repo linked');
    await vi.waitFor(() => expect(qa('tbody tr')).toHaveLength(2));
    await act('tab', 'overview');
    p = act('epicMenu', undefined, q('[data-act=epicMenu]'));
    await p;
    const add = qa('#menu button').find(b => b.textContent === 'Add milestone');
    add.click();
    $('mT').value = 'Bank parser';
    $('mD').value = '2027-01-05';
    $('mAdd').requestSubmit();
    await vi.waitFor(() => expect(qa('.ev b').map(b => b.textContent)).toContain('Bank parser'));
    expect(q('.ev.fresh b')?.textContent).toBe('Bank parser');
  });

  it('adds a repo from the dialog and removes it from the arena', async () => {
    await start();
    await act('arena');
    const p = act('addRepo');
    $('rPath').value = '/home/u/src/payments';
    closeDlg('dRepo', 'ok');
    await p;
    await vi.waitFor(() => expect(qa('tbody tr')).toHaveLength(6));
    q('[data-act=arenaMenu][data-arg=payments]').click();
    qa('#menu button').find(b => b.textContent === 'Remove from arena').click();
    await vi.waitFor(() => expect(qa('tbody tr')).toHaveLength(5));
  });

  it('unlinks a repo and removes a deliverable', async () => {
    await start();
    await act('open', 'api-gateway');
    await act('tab', 'repos');
    q('[data-act=repoMenu][data-arg=admin-web]').click();
    qa('#menu button').find(b => b.textContent === 'Unlink repo').click();
    await vi.waitFor(() => expect(qa('tbody tr')).toHaveLength(2));
    await act('tab', 'files');
    q('[data-act=fileMenu][data-arg="0"]').click();
    qa('#menu button').find(b => b.textContent === 'Open in default app').click();
    q('[data-act=fileMenu][data-arg="0"]').click();
    qa('#menu button').find(b => b.textContent === 'Remove').click();
    await vi.waitFor(() => expect(qa('.list')[0].querySelectorAll('.li')).toHaveLength(3));
  });

  it('switches epics from the bar menu and the theme menu', async () => {
    await start();
    await act('open', 'api-gateway');
    q('[data-act=switch]').click();
    qa('#menu button').find(b => b.textContent.startsWith('KYC revamp')).click();
    await vi.waitFor(() => expect(q('.sw .nm').textContent).toBe('KYC revamp'));
    q('[data-act=theme]').click();
    qa('#menu button').find(b => b.textContent.startsWith('Light')).click();
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  it('drops files on the zone in a browser', async () => {
    await start();
    await act('open', 'kyc-revamp');
    await act('tab', 'files');
    const z = $('fDrop');
    const ev = new Event('drop', { bubbles: true });
    ev.dataTransfer = { files: [{ name: 'a.pdf' }, { name: 'b.png' }], items: [] };
    z.dispatchEvent(ev);
    await vi.waitFor(() => expect(toasts()).toContain('2 files uploaded'));
    const over = new Event('dragover', { bubbles: true });
    $('fDrop').dispatchEvent(over);
    expect($('fDrop').classList.contains('hot')).toBe(true);
  });
});

describe('streamed replies', () => {
  it('a text update patches only the live part, so the composer stays', async () => {
    const d = (await import('../src/js/mock/seed.js')).seed();
    mock.dispose();
    mock = createMock({ data: d, stepMs: 100000, now: () => new Date(2026, 11, 27) });
    setMock(mock);
    await start();
    await act('open', 'api-gateway');
    await go({ tab: 'agent' });
    await act('ses', 's2');
    await call('send_message', { epic: 'api-gateway', session: 's2', text: 'Export it' });
    await onAgentUpdate({ epic: 'api-gateway' });
    const box = $('msg');
    box.value = 'typing a follow-up';
    box.focus();
    const x = d.epics.find(e => e.id === 'api-gateway').sessions.find(s => s.id === 's2');
    x.run.text = 'The export is **ready**';
    await onAgentUpdate({ epic: 'api-gateway' });
    expect($('msg')).toBe(box);
    expect(document.activeElement).toBe(box);
    expect(q('#live .md strong').textContent).toBe('ready');
  });

  it('the mock run streams its reply before it ends', async () => {
    mock.dispose();
    mock = createMock({ stepMs: 300, now: () => new Date(2026, 11, 27) });
    setMock(mock);
    await start();
    await act('open', 'api-gateway');
    await call('send_message', { epic: 'api-gateway', session: 's2', text: 'Export it' });
    await vi.waitFor(async () => {
      const list = await call('list_sessions', { epic: 'api-gateway' });
      const x = list.find(s => s.id === 's2');
      expect(x.state).toBe('busy');
      expect(x.run.text?.length).toBeGreaterThan(0);
    }, { timeout: 4000, interval: 20 });
  });
});

describe('chat cards and composer', () => {
  const type = v => { const t = $('msg'); t.value = v; t.dispatchEvent(new Event('input', { bubbles: true })); return t; };
  let spy;
  const curState = () => q('.si[aria-selected=true]')?.dataset.s;
  const sent = () => spy.mock.calls.filter(c => c[0] === 'send_message').map(c => c[1]);
  beforeEach(async () => {
    localStorage.clear();
    spy = vi.spyOn(mock, 'call');
    await start();
    await act('open', 'api-gateway');
    await act('tab', 'agent');
  });

  it('shows the cards of a seeded reply, and Add to Tasks saves the open to-dos', async () => {
    expect(q('.blk summary').textContent).toContain('To-dos');
    expect(qa('.note')[0].textContent).toBe('Thought for 6s');
    expect(q('.ag')).not.toBeNull();
    await act('todoTasks', '1');
    expect(toasts()).toContain('1 task added');
    expect((await call('get_epic', { id: 'api-gateway' })).tasks.at(-1)).toEqual({ t: 'Write a load test for 429 replies' });
  });

  it('Shift+Tab and the pill cycle the permission mode; the model menu sets the model; sends carry both', async () => {
    expect($('pmBtn').textContent).toBe('Accept edits');
    key($('msg'), 'Tab', { shiftKey: true });
    expect($('pmBtn').textContent).toBe('Plan mode');
    await act('pmode');
    expect($('pmBtn').textContent).toBe('Auto');
    expect(localStorage.getItem('icm.pm')).toBe('auto');
    await act('pmode');
    expect($('pmBtn').textContent).toBe('Ask first');
    expect(localStorage.getItem('icm.pm')).toBe('ask');
    await act('model', undefined, q('[data-act=model]'));
    qa('#menu button').find(b => b.textContent === 'Haiku').click();
    expect(q('[data-act=model]').textContent).toBe('Haiku');
    await act('ses', 's2');
    type('Go');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ text: 'Go', mode: 'ask', model: 'haiku' }));
  });

  it('the / menu filters as you type, Tab completes, and /clear opens a new session', async () => {
    await act('ses', 's2');
    type('/co');
    expect(qa('#slash code').map(c => c.textContent)).toEqual(['/compact']);
    key($('msg'), 'Tab');
    expect($('msg').value).toBe('/compact ');
    type('hi');
    expect($('slash').innerHTML).toBe('');
    const n = data.epic.sessions.length;
    type('/clear');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(data.epic.sessions).toHaveLength(n + 1));
    expect(q('.ch h2').textContent).toBe('New session');
    expect(sent().some(c => c.text === '/clear'), '/clear never goes to the CLI').toBe(false);
  });

  it('plan mode gives a plan card; Approve sends with Accept edits', async () => {
    localStorage.setItem('icm.pm', 'plan');
    await act('ses', 's2');
    type('Add the export');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(q('[data-act=planOk]')).not.toBeNull(), { timeout: 3000 });
    expect(q('.ask'), 'plan mode changes nothing, so there is no push').toBeNull();
    q('[data-act=planOk]').click();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ text: 'Approved. Go ahead with the plan.', mode: 'edits' }));
    expect(localStorage.getItem('icm.pm')).toBe('edits');
  });

  it('Allow once sends the blocked rules for one run; a question option is sent as the reply', async () => {
    localStorage.setItem('icm.pm', 'ask');
    await act('ses', 's2');
    type('Which tests fail?');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(q('[data-act=allow]')).not.toBeNull(), { timeout: 3000 });
    expect(qa('.perm input[data-rule]').map(i => i.dataset.rule)).toEqual(['Bash(npm test:*)', 'Bash(git status:*)']);
    q('[data-act=qPick][data-arg=dev]').click();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ text: 'dev', mode: 'ask' }));
    await vi.waitFor(() => expect(curState()).not.toBe('busy'), { timeout: 3000 });
    // Untick git status: only npm test is allowed.
    await vi.waitFor(() => expect(q('.perm input[data-rule="Bash(git status:*)"]')).not.toBeNull());
    q('.perm input[data-rule="Bash(git status:*)"]').checked = false;
    q('[data-act=allow]').click();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ allow: ['Bash(npm test:*)'] }));
    expect(localStorage.getItem(`icm.allow.${data.epic.id}/s2`)).toBeNull();
  });

  it('Allow in this session keeps the rules for the next runs', async () => {
    localStorage.setItem('icm.pm', 'ask');
    await act('ses', 's2');
    type('Run the tests');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(q('[data-act=allowSes]')).not.toBeNull(), { timeout: 3000 });
    q('[data-act=allowSes]').click();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ allow: ['Bash(npm test:*)', 'Bash(git status:*)'] }));
    expect(toasts()).toContain('Allowed in this session');
    await vi.waitFor(() => expect(curState()).not.toBe('busy'), { timeout: 3000 });
    type('And again');
    q('#comp').requestSubmit();
    await vi.waitFor(() => expect(sent().at(-1)).toMatchObject({ text: 'And again', allow: ['Bash(npm test:*)', 'Bash(git status:*)'] }));
  });

  it('a pasted image is saved in uploads and mentioned in the draft', async () => {
    const png = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], 'image.png', { type: 'image/png' });
    const ev = new Event('paste', { bubbles: true, cancelable: true });
    ev.clipboardData = { items: [{ kind: 'string', type: 'text/plain', getAsFile: () => null }, { kind: 'file', type: 'image/png', getAsFile: () => png }] };
    $('msg').dispatchEvent(ev);
    expect(ev.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(toasts()).toContain('Image pasted'));
    expect($('msg').value).toMatch(/@uploads\/pasted-2026-12-27-\d{6}\.png $/);
    expect((await call('get_epic', { id: data.epic.id })).uploads[0].n).toMatch(/^pasted-.*\.png$/);
    const txt = new Event('paste', { bubbles: true, cancelable: true });
    txt.clipboardData = { items: [{ kind: 'string', type: 'text/plain', getAsFile: () => null }] };
    $('msg').dispatchEvent(txt);
    expect(txt.defaultPrevented).toBe(false);
  });

  it('Copy, Run again, the scroll button and a web source', async () => {
    const w = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: w }, configurable: true });
    await act('copy', '1');
    expect(w).toHaveBeenCalledWith(data.epic.sessions[0].msgs[1].t);
    expect(toasts()).toContain('Copied');
    await act('again', '1');
    expect(sent().at(-1).text).toBe(data.epic.sessions[0].msgs[0].t);
    await act('toBottom');
    expect(q('#sbtn')).not.toBeNull();
    await act('ses', 's3');
    const b = q('[data-act=openUrl]');
    expect(b.dataset.arg).toBe('https://spec.openapis.org/oas/v3.1.0');
    await act('openUrl', b.dataset.arg);
    expect(spy.mock.calls.at(-1)).toEqual(['open_url', { url: 'https://spec.openapis.org/oas/v3.1.0' }]);
  });
});
