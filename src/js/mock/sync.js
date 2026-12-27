// Mock: sync_status, sync_now, connect_github. Same rules as crates/sync:
// without a remote, sync_now commits on this computer only (no `last`);
// connect_github is refused when a remote exists. Each change in an epic
// (ctx.changed) counts as one dirty file.
import { slug } from '../util.js';

export default function sync(ctx) {
  const s = () => ctx.db.sync;
  const pushed = () => Object.assign(s(), { dirty: 0, ahead: 0, behind: 0, last: ctx.now().toISOString() });
  return {
    handlers: {
      sync_status: () => s(),
      sync_now: () => {
        if (!s().enabled) return Object.assign(s(), { dirty: 0, ahead: 0 });
        return pushed();
      },
      connect_github: () => {
        if (s().enabled) throw 'already exists: remote origin';
        const name = slug(String(ctx.db.config.root).split('/').filter(Boolean).pop() || '') || 'epic';
        Object.assign(s(), { enabled: true, remote: `github.com/you/${name}` });
        return pushed();
      },
    },
  };
}
