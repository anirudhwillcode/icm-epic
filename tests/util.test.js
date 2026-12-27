import { describe, it, expect } from 'vitest';
import { esc, fmt, plural, prog, kb, cap, slug, ini, isoDate, addDays, duration, needsOf, nextMs } from '../src/js/util.js';

describe('esc', () => {
  it('escapes the five HTML characters', () => {
    expect(esc(`<a href="x" title='y'>&</a>`)).toBe('&lt;a href=&quot;x&quot; title=&#39;y&#39;&gt;&amp;&lt;/a&gt;');
  });
  it('turns null and undefined into an empty string', () => {
    expect(esc(null)).toBe('');
    expect(esc(undefined)).toBe('');
    expect(esc(42)).toBe('42');
  });
});

describe('fmt', () => {
  it('shows day and short month', () => {
    expect(fmt('2026-12-03')).toBe('3 Dec');
    expect(fmt('2027-01-30')).toBe('30 Jan');
  });
  it('returns an empty string for a missing date', () => {
    expect(fmt('')).toBe('');
    expect(fmt(undefined)).toBe('');
  });
});

describe('plural', () => {
  it('adds s for every count but 1', () => {
    expect(plural(1, 'epic')).toBe('1 epic');
    expect(plural(0, 'epic')).toBe('0 epics');
    expect(plural(3, 'session')).toBe('3 sessions');
  });
});

describe('progress', () => {
  const e = { start: '2026-12-01', end: '2026-12-11' };
  it('is the share of days gone', () => {
    expect(prog(e, '2026-12-06')).toBe(50);
  });
  it('is at least 2 and at most 100', () => {
    expect(prog(e, '2026-11-01')).toBe(2);
    expect(prog(e, '2027-03-01')).toBe(100);
  });
  it('is 100 when start equals end and the day is past', () => {
    expect(prog({ start: '2026-12-01', end: '2026-12-01' }, '2026-12-02')).toBe(100);
  });
});

describe('small helpers', () => {
  it('kb shows KB and MB', () => {
    expect(kb(4.2e6)).toBe('4.2 MB');
    expect(kb(860e3)).toBe('860 KB');
    expect(kb(10)).toBe('1 KB');
    expect(kb(0)).toBe('1 KB');
  });
  it('cap, slug, ini', () => {
    expect(cap('paused')).toBe('Paused');
    expect(cap('')).toBe('');
    expect(slug('Bureau pull v2!')).toBe('bureau-pull-v2');
    expect(ini('report-engine')).toBe('RE');
    expect(ini('admin_web')).toBe('AW');
  });
  it('dates: isoDate, addDays', () => {
    expect(isoDate(new Date(2026, 0, 5))).toBe('2026-01-05');
    expect(addDays('2026-12-27', 45)).toBe('2027-02-10');
  });
  it('duration shows minutes and padded seconds', () => {
    expect(duration(108)).toBe('1m 48s');
    expect(duration(5)).toBe('0m 05s');
  });
  it('needsOf counts sessions that wait for the user', () => {
    expect(needsOf([{ state: 'needs' }, { state: 'busy' }, { state: 'needs' }])).toBe(2);
    expect(needsOf(undefined)).toBe(0);
  });
  it('nextMs is the first planned milestone', () => {
    const ev = [{ k: 'ms', t: 'a', d: '1' }, { k: 'pr', plan: true, t: 'b', d: '2' }, { k: 'ms', plan: true, t: 'c', d: '3' }];
    expect(nextMs({ events: ev }).t).toBe('c');
    expect(nextMs({ events: [] })).toBeUndefined();
  });
});
