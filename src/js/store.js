// App state and cached backend data. Views read from here; only app.js
// writes, after api calls.
import { needsOf } from './util.js';

export const COL = ['#3b82f6', '#16a34a', '#ea580c', '#db2777', '#0891b2', '#7c3aed'];

/** UI state. */
export const S = {
  view: 'home',      // home | arena | epic
  epic: null,        // open epic id
  tab: 'overview',   // overview | agent | repos | files
  filter: 'all',     // home filter
  tl: null,          // timeline kind filter
  fresh: null,       // key of the newest event, flashed once
  sl: 'open',        // session list open or closed
  cur: {},           // epic id -> selected session id
  renaming: null,    // session id being renamed
};

/** Cached data from the backend. */
export const data = {
  config: null,
  epics: [],         // EpicSummary[]
  epic: null,        // Epic (the open one)
  repos: [],         // RepoRef[] plus colour c
};

/** Composer drafts, by session id. Client only. */
const drafts = new Map();
export const draft = id => drafts.get(id) ?? '';
export const setDraft = (id, v) => drafts.set(id, v);

/** localStorage with a fallback, for theme and last epic. */
export const local = {
  get(k, d) { try { return localStorage.getItem(k) ?? d; } catch { return d; } },
  set(k, v) { try { localStorage.setItem(k, v); } catch { /* private mode */ } },
};

export const setRepos = list => { data.repos = list.map((r, i) => ({ ...r, c: COL[i % COL.length] })); };
export const repo = id => data.repos.find(r => r.id === id);

/** The selected session of the open epic (the first one by default). */
export function curSession(e = data.epic) {
  if (!e || !e.sessions.length) return null;
  return e.sessions.find(x => x.id === S.cur[e.id]) || e.sessions[0];
}

/** Sessions that need you, over all epics. The open epic uses fresh data. */
export function allNeeds() {
  return data.epics.reduce((n, s) => n + (data.epic && data.epic.id === s.id ? needsOf(data.epic.sessions) : s.needs), 0);
}

/** Sessions that need you in epics other than the open one. */
export const otherNeeds = () => data.epics.filter(s => !data.epic || s.id !== data.epic.id || S.view !== 'epic').reduce((n, s) => n + s.needs, 0);
