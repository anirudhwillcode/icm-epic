// The mockup's sample data, in the API.md shapes. seed() returns a fresh copy.
// Sample data only: the real app reads the workspace root.

const REPOS = [
  { id: 'gateway-api', role: 'Customer app', st: 'clean' },
  { id: 'admin-web', role: 'Admin panel', st: 'clean' },
  { id: 'report-engine', role: 'Report engine', st: '2 changes' },
  { id: 'kyc-service', role: 'KYC service', st: 'clean' },
  { id: 'bureau-client', role: 'Bureau gateway', st: 'clean' },
].map(r => ({ ...r, path: `~/code/${r.id}` }));

const EPICS = [
  {
    id: 'api-gateway', name: 'API gateway', status: 'active', start: '2026-11-18', end: '2027-01-30',
    repos: ['gateway-api', 'admin-web', 'report-engine'],
    tasks: [{ t: 'Ask the bureau team for the sandbox keys' }, { t: 'Book the UAT room for 8 Jan' }, { t: 'Share the API contract with the admin-web team', done: true }],
    notes: ['Deploy target is Vercel. No new AWS service.', 'Rate limit: 60 requests a minute for each API key.', 'The report engine calls the gateway, not the bureau.'],
    prs: {
      'gateway-api': { n: 139, s: 'merged', a: 412, d: 38 },
      'admin-web': { s: 'none', a: 96, d: 4 },
      'report-engine': { n: 57, s: 'open', a: 120, d: 61 },
    },
    events: [
      { d: '2026-11-21', k: 'file', t: 'Gateway scope.pdf', s: 'Uploaded' },
      { d: '2026-11-26', k: 'ms', t: 'Design approved', s: 'Routes, auth and limits' },
      { d: '2026-12-03', k: 'pr', t: 'PR #139 merged', s: 'gateway-api → dev' },
      { d: '2026-12-09', k: 'man', t: 'Bureau adapter', s: '6 manual commits' },
      { d: '2026-12-19', k: 'pr', t: 'PR #57 opened', s: 'doc-processing → dev' },
      { d: '2026-12-23', k: 'file', t: 'Architecture deck.pptx', s: 'Deliverable' },
      { d: '2027-01-10', k: 'ms', t: 'UAT sign-off', s: 'Planned', plan: true },
      { d: '2027-01-30', k: 'ms', t: 'Production on Vercel', s: 'Planned', plan: true },
    ],
    files: [
      { n: 'Architecture deck.pptx', p: 'Gateway design for the tech review', sz: 4.2e6, d: '2026-12-23' },
      { n: 'Gateway scope.pdf', p: 'What the gateway does and does not do', sz: 860e3, d: '2026-11-21' },
      { n: 'API contract.docx', p: 'Routes, auth headers and error codes', sz: 310e3, d: '2026-12-02' },
      { n: 'Load test results.xlsx', p: 'p95 latency at 50, 100 and 200 rps', sz: 120e3, d: '2026-12-18' },
    ],
    uploads: [{ n: 'whiteboard-session.png', sz: 1.9e6, d: '2026-12-22' }, { n: 'vercel-limits.md', sz: 6e3, d: '2026-12-24' }],
    sessions: [
      {
        id: 's1', name: 'Rate limiting', state: 'needs', mode: 'calm', ctx: { used: 41200, max: 200000 }, msgs: [
          { w: 'u', t: 'Add rate limiting to the gateway in gateway-api, and a toggle for it in admin-web.' },
          {
            w: 'a', t: 'Rate limiting is in. The admin toggle uses the same config, and all tests pass.', time: '1m 48s',
            steps: [['eye', 'Read AGENTS.md'], ['eye', 'Read gateway-api/src/gateway/index.ts'], ['edit', 'Edit gateway-api/src/gateway/limit.ts'], ['edit', 'Edit admin-web/src/pages/gateway/Settings.tsx'], ['term', 'npm test · 42 passed'], ['branch', 'git commit · 2 repos']],
            files: [['gateway-api/src/gateway/limit.ts', 52, 1], ['gateway-api/src/gateway/index.ts', 6, 2], ['admin-web/src/pages/gateway/Settings.tsx', 41, 0]],
            cards: [
              { k: 'think', ms: 6200 },
              { k: 'todos', items: [{ t: 'Add the limiter to the gateway', s: 'completed' }, { t: 'Add the admin toggle', s: 'completed' }, { t: 'Write a load test for 429 replies', s: 'pending' }] },
              { k: 'agents', items: [{ id: 'a1', t: 'Find the gateway config', kind: 'Explore', s: 'completed' }, { id: 'a2', t: 'Find the admin settings page', kind: 'Explore', s: 'completed' }] },
            ],
          },
          { w: 'ask', t: 'Push 2 branches and open PRs to dev?', prs: [['gateway-api', null, 58, 3], ['admin-web', null, 41, 0]] },
        ],
      },
      { id: 's2', name: 'Report export', state: 'idle', mode: 'calm', msgs: [] },
      {
        id: 's3', name: 'API docs', state: 'done', mode: 'calm', msgs: [
          { w: 'u', t: 'Write the API contract for the new gateway routes.' },
          {
            w: 'a', t: 'API contract.docx is in Files. It lists 9 routes, the auth headers and the error codes.', time: '2m 05s',
            steps: [['eye', 'Read AGENTS.md'], ['eye', 'Read gateway-api/src/gateway/routes.ts'], ['edit', 'Write deliverables/API contract.docx'], ['edit', 'Edit deliverables.yaml']],
            files: [['deliverables/API contract.docx', 0, 0], ['deliverables.yaml', 4, 0]],
            cards: [{ k: 'think', ms: 2400 }, { k: 'web', items: ['OpenAPI 3.1 error objects', 'https://spec.openapis.org/oas/v3.1.0'] }],
          },
        ],
      },
    ],
  },
  {
    id: 'kyc-revamp', name: 'KYC revamp', status: 'active', start: '2026-12-01', end: '2027-02-15', repos: ['kyc-service', 'admin-web'],
    notes: ['Keep the old flow behind a flag until March.'],
    prs: { 'kyc-service': { n: 12, s: 'open', a: 230, d: 90 }, 'admin-web': { s: 'none', a: 0, d: 0 } },
    events: [
      { d: '2026-12-10', k: 'ms', t: 'Vendor selected', s: 'Surepass' },
      { d: '2026-12-20', k: 'pr', t: 'PR #12 opened', s: 'kyc-service → dev' },
      { d: '2027-01-20', k: 'ms', t: 'Admin review screen', s: 'Planned', plan: true },
      { d: '2027-02-15', k: 'ms', t: 'Go live', s: 'Planned', plan: true },
    ],
    files: [{ n: 'Vendor comparison.pdf', p: 'Cost and coverage of 3 vendors', sz: 540e3, d: '2026-12-09' }],
    uploads: [],
    sessions: [{
      id: 'k1', name: 'Vendor research', state: 'done', mode: 'calm', msgs: [
        { w: 'u', t: 'Compare Surepass, Bureau and IDfy for video KYC.' },
        { w: 'a', t: 'Surepass has the lowest cost and covers all 4 checks. Vendor comparison.pdf is in Files.', time: '3m 12s', steps: [['eye', 'Read uploads/pricing-notes.md'], ['edit', 'Write deliverables/Vendor comparison.pdf']], files: [['deliverables/Vendor comparison.pdf', 0, 0]] },
      ],
    }],
  },
  {
    id: 'report-v3', name: 'Report engine v3', status: 'paused', start: '2026-10-02', end: '2027-03-20', repos: ['report-engine'],
    notes: ['Paused for the gateway work.'],
    prs: { 'report-engine': { n: 41, s: 'merged', a: 880, d: 300 } },
    events: [
      { d: '2026-10-20', k: 'ms', t: 'GST parser', s: 'Done' },
      { d: '2026-11-04', k: 'pr', t: 'PR #41 merged', s: 'doc-processing → dev' },
      { d: '2027-02-10', k: 'ms', t: 'ITR parser', s: 'Planned', plan: true },
    ],
    files: [], uploads: [], sessions: [],
  },
];

/** The run that the browser demo starts at load, as in the mockup. */
export const DEMO_RUN = {
  epic: 'api-gateway', session: 's2', ms: 2600,
  text: 'Add a PDF export endpoint to the report engine, behind the gateway.',
  plan: {
    steps: [['eye', 'Read AGENTS.md'], ['eye', 'Read report-engine/src/report/'], ['edit', 'Edit report-engine/src/routes/export.ts'], ['edit', 'Edit report-engine/src/pdf/render.ts'], ['term', 'npm test · 18 passed'], ['branch', 'git commit']],
    sum: 'The PDF export is in **report-engine**.\n\n- **Route:** `GET /reports/:id/pdf`, behind the gateway.\n- **Render:** `src/pdf/render.ts` builds the PDF.\n- **Tests:** 18 pass.\n\nNext, approve the push to open the PR.',
    files: [['report-engine/src/routes/export.ts', 64, 0], ['report-engine/src/pdf/render.ts', 22, 5]],
    ask: { t: 'Push 1 branch and open a PR to dev?', prs: [['report-engine', null, 86, 5]] },
    todos: ['Add the export route', 'Render the PDF', 'Run the tests'],
    agents: [['Find the report renderer', 'Explore'], ['Find the gateway routes', 'Explore']],
  },
};

export function seed() {
  return structuredClone({
    config: {
      root: '~/ICM', home: '~/.icm', branchTemplate: 'feature/{epic}', prBase: 'dev',
      claudeBin: 'claude', gitBin: 'git', ghBin: 'gh', theme: 'system',
    },
    repos: REPOS,
    epics: EPICS.map(e => ({ tasks: [], ...e })),
    sync: { enabled: true, remote: 'github.com/you/icm-workspace', dirty: 0, ahead: 0, behind: 0 },
  });
}
