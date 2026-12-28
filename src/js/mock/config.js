// Mock: get_config, set_config, open_releases, open_url. Same checks as src-tauri/src/cmd/config.rs.
const THEMES = ['light', 'dark', 'system'];
const TEXT = ['branchTemplate', 'prBase', 'claudeBin', 'gitBin', 'ghBin'];

export default function config(ctx) {
  return {
    handlers: {
      get_config: () => ctx.db.config,
      open_releases: () => null,
      open_url: ({ url }) => {
        const u = String(url ?? '').trim();
        if (!/^https?:\/\//.test(u) || u.length > 2048 || /[\s\x00-\x1f]/.test(u)) throw `invalid input: url ${u}`;
        return null;
      },
      set_config: ({ config: c }) => {
        if (!c || typeof c !== 'object') throw 'invalid input: config';
        const n = { ...ctx.db.config, ...c, home: ctx.db.config.home };
        if (!String(n.root ?? '').trim()) throw 'invalid input: root';
        if (!THEMES.includes(n.theme)) throw `invalid input: theme: "${n.theme}"`;
        for (const k of TEXT) {
          n[k] = String(n[k] ?? '').trim();
          if (!n[k]) throw `invalid input: ${k} is empty`;
        }
        if (!/^(\/|~(\/|$))/.test(n.root)) throw `invalid input: root must be an absolute path: ${n.root}`;
        ctx.db.config = n;
        ctx.changed(null);
        return ctx.db.config;
      },
    },
  };
}
