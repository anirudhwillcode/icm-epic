// Small pure helpers. No DOM state, no data.

export const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
export const $ = id => document.getElementById(id);
export const MAC = typeof navigator !== 'undefined' && /Mac|iP/.test(navigator.platform);
export const MOD = MAC ? '⌘' : 'Ctrl+';
export const pad = n => String(n).padStart(2, '0');

/** A Date as local `YYYY-MM-DD`. */
export const isoDate = d => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const today = () => isoDate(new Date());
/** `YYYY-MM-DD` as a local Date. */
export const dt = d => { const [y, m, x] = String(d).split('-').map(Number); return new Date(y, m - 1, x); };
export const addDays = (d, n) => { const x = dt(d); x.setDate(x.getDate() + n); return isoDate(x); };
/** `3 Dec` */
export const fmt = d => (d ? dt(d).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' }) : '');
export const kb = b => (b >= 1e6 ? (b / 1e6).toFixed(1) + ' MB' : Math.max(1, Math.round((b || 0) / 1e3)) + ' KB');
export const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;
export const cap = s => (s ? s[0].toUpperCase() + s.slice(1) : '');
export const slug = n => String(n).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
/** Repo initials: `admin-web` gives `AW`. */
export const ini = id => String(id).split(/[-_.]/).filter(Boolean).map(w => w[0]).join('').slice(0, 2).toUpperCase();
/** `1m 48s` */
export const duration = sec => `${Math.floor(sec / 60)}m ${pad(sec % 60)}s`;

/** Share of the epic's days that are gone, 2 to 100. */
export function prog(e, now = today()) {
  const a = dt(e.start), b = dt(e.end), n = dt(now);
  if (b - a <= 0) return n >= b ? 100 : 2;
  return Math.max(2, Math.min(100, Math.round(((n - a) / (b - a)) * 100)));
}

export const needsOf = sessions => (sessions || []).filter(x => x.state === 'needs').length;
/** The first milestone on or after today. */
export const nextMs = (e, d = today()) => (e.events || []).find(x => x.k === 'ms' && x.d >= d);
/** A stable key for a timeline event. */
export const evKey = x => `${x.d}|${x.k}|${x.t}`;

/** Calls fn at most once per `ms`, with the last args. */
export function debounce(fn, ms) {
  let t = null;
  return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); };
}
