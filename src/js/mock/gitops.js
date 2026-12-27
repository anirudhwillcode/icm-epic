// Mock: epic_repo_status, push_session, open_branch_on_github.

/** The same rule as icm_gitops::branch_name. */
export function branchName(template, epic, session = '') {
  let b = template.replaceAll('{epic}', epic);
  if (b.includes('{session}')) b = b.replaceAll('{session}', session);
  else if (session) b = `${b}-${session}`;
  return b.split('/').filter(Boolean).join('/');
}

export default function gitops(ctx) {
  let nextPr = 143;
  const branch = (e, session = '') => branchName(ctx.db.config.branchTemplate, e.id, session);
  const openAsk = x => x.msgs.find(m => m.w === 'ask' && !m.done);

  /** Pushes the PRs of an approval card. Fills the PR numbers in place. */
  ctx.push = (e, x) => {
    const m = openAsk(x);
    if (!m) throw `invalid input: nothing to push in ${x.id}`;
    const out = m.prs.map(p => {
      if (p[1] == null) p[1] = nextPr++;
      const [repo, n, a, d] = p;
      e.prs[repo] = { s: 'open', n, a, d };
      return { repo, branch: branch(e, x.id), s: 'open', n, url: `https://github.com/you/${repo}/pull/${n}` };
    });
    ctx.addEvent(e, { d: ctx.today(), k: 'pr', t: out.map(r => 'PR #' + r.n).join(' + ') + ' opened', s: `${x.name} → ${ctx.db.config.prBase}` });
    ctx.changed(e.id);
    return out;
  };

  return {
    handlers: {
      epic_repo_status: ({ epic }) => {
        const e = ctx.epic(epic);
        return Object.fromEntries(e.repos.map(r => [r, { s: 'none', a: 0, d: 0, ...e.prs[r], branch: branch(e) }]));
      },
      push_session: ({ epic, session }) => {
        const e = ctx.epic(epic);
        const x = e.sessions.find(s => s.id === session);
        if (!x) throw `not found: session ${session}`;
        return ctx.push(e, x);
      },
      open_branch_on_github: ({ epic, repo }) => {
        const e = ctx.epic(epic);
        if (!e.repos.includes(repo)) throw `not found: repo ${repo} in ${epic}`;
        return null;
      },
    },
  };
}
