// Mock: list_repos, add_repo, remove_repo, link_repos, unlink_repo.
export default function repos(ctx) {
  const { db } = ctx;
  return {
    handlers: {
      list_repos: () => db.repos,
      add_repo: ({ path, role = '' }) => {
        const p = String(path ?? '').trim().replace(/\/+$/, '');
        const id = p.split('/').pop();
        if (!id) throw 'invalid input: path';
        if (db.repos.some(r => r.id === id)) throw `already exists: ${id}`;
        const r = { id, path: p, role: String(role).trim() || 'Repo', st: 'clean' };
        db.repos.push(r);
        ctx.changed(null);
        return r;
      },
      remove_repo: ({ id }) => {
        const i = db.repos.findIndex(r => r.id === id);
        if (i < 0) throw `not found: repo ${id}`;
        db.repos.splice(i, 1);
        ctx.changed(null);
        return null;
      },
      link_repos: ({ epic, ids = [] }) => {
        const e = ctx.epic(epic);
        const add = ids.filter(id => !e.repos.includes(id));
        for (const id of add) if (!db.repos.some(r => r.id === id)) throw `not found: repo ${id}`;
        if (!add.length) return e.repos;
        for (const id of add) { e.repos.push(id); e.prs[id] = { s: 'none', a: 0, d: 0 }; }
        ctx.addEvent(e, { d: ctx.today(), k: 'ms', t: add.length > 1 ? `${add.length} repos linked` : 'Repo linked', s: add.join(', ') });
        ctx.changed(epic);
        return e.repos;
      },
      unlink_repo: ({ epic, id }) => {
        const e = ctx.epic(epic);
        if (!e.repos.includes(id)) throw `not found: repo ${id} in ${epic}`;
        e.repos = e.repos.filter(r => r !== id);
        delete e.prs[id];
        ctx.changed(epic);
        return e.repos;
      },
    },
  };
}
