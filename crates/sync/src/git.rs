//! Runs `git` and `gh` without a shell: the program and each argument are
//! separate values. Prompts are off, so a push never waits for a password.
use icm_core::{Error, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs `bin args...` in `cwd` and returns the trimmed stdout. A program
/// that cannot start gives `cannot run <bin>: ...`; a failed one gives
/// `<name> <args>: <stderr>`.
pub fn run(bin: &str, cwd: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .output()
        .map_err(|e| Error::Process(format!("cannot run {bin}: {e}")))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let err = err.trim();
    let name = Path::new(bin)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    Err(Error::Process(format!(
        "{name} {}: {}",
        args.join(" "),
        if err.is_empty() { "failed" } else { err }
    )))
}

/// Git in the workspace root.
pub struct Git<'a> {
    pub bin: &'a str,
    pub root: &'a Path,
}

impl Git<'_> {
    pub fn run(&self, args: &[&str]) -> Result<String> {
        run(self.bin, self.root, args)
    }

    /// True when the command exits with 0.
    pub fn ok(&self, args: &[&str]) -> bool {
        self.run(args).is_ok()
    }

    /// Runs a command that makes commits. When no user name or email is
    /// set in any git config, a neutral identity is used for this command
    /// only, so a fresh computer can still sync. Env vars still win.
    pub fn run_as_user(&self, args: &[&str]) -> Result<String> {
        let mut all: Vec<&str> = Vec::new();
        if self.run(&["config", "--get", "user.name"]).is_err() {
            all.extend(["-c", "user.name=ICM Epic"]);
        }
        if self.run(&["config", "--get", "user.email"]).is_err() {
            all.extend(["-c", "user.email=icm-epic@localhost"]);
        }
        all.extend_from_slice(args);
        self.run(&all)
    }

    pub fn has_head(&self) -> bool {
        self.ok(&["rev-parse", "--verify", "-q", "HEAD"])
    }

    pub fn origin_url(&self) -> Option<String> {
        self.run(&["remote", "get-url", "origin"])
            .ok()
            .filter(|u| !u.is_empty())
    }

    pub fn branch(&self) -> Option<String> {
        self.run(&["branch", "--show-current"]).ok().filter(|b| !b.is_empty())
    }

    /// The ref to sync with: the upstream, else `origin/<branch>` when the
    /// remote already has this branch.
    pub fn target(&self) -> Option<String> {
        if let Ok(u) = self.run(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]) {
            if !u.is_empty() {
                return Some(u);
            }
        }
        let b = self.branch()?;
        let r = format!("refs/remotes/origin/{b}");
        self.ok(&["rev-parse", "--verify", "-q", &r]).then_some(r)
    }

    pub fn has_upstream(&self) -> bool {
        self.ok(&["rev-parse", "--abbrev-ref", "@{upstream}"])
    }

    /// Commits ahead of and behind `target`.
    pub fn ahead_behind(&self, target: &str) -> (u32, u32) {
        let range = format!("HEAD...{target}");
        self.run(&["rev-list", "--left-right", "--count", &range])
            .ok()
            .and_then(|s| {
                let mut it = s.split_whitespace().map(|n| n.parse::<u32>().ok());
                Some((it.next()??, it.next()??))
            })
            .unwrap_or((0, 0))
    }

    /// Commits that no remote branch has (for a branch never pushed).
    pub fn unpushed(&self) -> u32 {
        self.run(&["rev-list", "--count", "HEAD", "--not", "--remotes"])
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    /// Changed files, one per path (untracked folders are listed by file).
    pub fn dirty(&self) -> u32 {
        self.run(&["status", "--porcelain", "--untracked-files=all"])
            .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count() as u32)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_trimmed_stdout_and_no_shell() {
        assert_eq!(run("echo", Path::new("/"), &["  $(x); y "]).unwrap(), "$(x); y");
    }

    #[test]
    fn failure_has_name_args_and_stderr() {
        let e = run("sh", Path::new("/"), &["-c", "echo oops >&2; exit 3"]).unwrap_err();
        assert_eq!(e.to_string(), "sh -c echo oops >&2; exit 3: oops");
        let e = run("false", Path::new("/"), &[]).unwrap_err();
        assert_eq!(e.to_string(), "false : failed");
    }

    #[test]
    fn missing_program_says_cannot_run() {
        let e = run("/no/such/prog", Path::new("/"), &[]).unwrap_err();
        assert!(e.to_string().starts_with("cannot run /no/such/prog"), "{e}");
    }
}
