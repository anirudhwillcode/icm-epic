// Fixtures in the API.md shapes.
import { seed } from '../../src/js/mock/seed.js';
import { summary } from '../../src/js/mock/epics.js';

export const db = () => seed();
export const summaries = () => seed().epics.map(summary);
export const epic = id => {
  const e = seed().epics.find(x => x.id === id);
  return { ...e, prs: Object.fromEntries(Object.entries(e.prs).map(([k, v]) => [k, { ...v, branch: `feature/${e.id}` }])) };
};
export const repos = () => seed().repos;
