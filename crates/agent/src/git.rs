//! The git side of the agent, behind a trait so tests can fake it.
use icm_core::{AskPr, Ctx, PushResult, Result};
use std::path::PathBuf;

/// What the agent needs from `icm-gitops`.
pub trait GitPort: Send + Sync {
    /// Worktree paths of the session, one per linked repo.
    fn ensure_worktrees(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PathBuf>>;
    fn remove_worktrees(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<()>;
    /// Repos whose session branch has commits that wait for a push.
    fn pending_push(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<AskPr>>;
    fn push_session(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PushResult>>;
}

/// The real thing: `icm_gitops`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealGit;

impl GitPort for RealGit {
    fn ensure_worktrees(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PathBuf>> {
        icm_gitops::ensure_worktrees(ctx, epic, session)
    }
    fn remove_worktrees(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<()> {
        icm_gitops::remove_worktrees(ctx, epic, session)
    }
    fn pending_push(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<AskPr>> {
        Ok(icm_gitops::pending_push(ctx, epic, session)?
            .into_iter()
            .filter(|p| p.ahead > 0)
            .map(|p| (p.repo, None, p.adds, p.dels))
            .collect())
    }
    fn push_session(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PushResult>> {
        icm_gitops::push_session(ctx, epic, session)
    }
}
