//! Runs `git` and `gh` without a shell: the program and each argument are
//! separate values, so no text from the UI can be read as a command.
use icm_core::{Error, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// Why a process did not give output.
#[derive(Debug)]
pub enum RunError {
    /// The program is not installed or cannot start.
    Missing(String),
    /// The program ran and exited with an error.
    Failed(String),
}

impl From<RunError> for Error {
    fn from(e: RunError) -> Self {
        match e {
            RunError::Missing(m) | RunError::Failed(m) => Error::Process(m),
        }
    }
}

/// Runs `bin args...` in `cwd`. Returns trimmed stdout.
pub fn run(bin: &str, cwd: &Path, args: &[&str]) -> std::result::Result<String, RunError> {
    let out = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        // A push must never wait for a password on a terminal.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        // No system-wide git config (it can name programs to run).
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .map_err(|e| RunError::Missing(format!("cannot run {bin}: {e}")))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let err = err.trim();
    let name = Path::new(bin)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Err(RunError::Failed(format!(
        "{name} {}: {}",
        args.join(" "),
        if err.is_empty() { "failed" } else { err }
    )))
}

/// `run`, with the error as the crate error.
pub fn run_ok(bin: &str, cwd: &Path, args: &[&str]) -> Result<String> {
    run(bin, cwd, args).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_trimmed_stdout() {
        assert_eq!(run("echo", Path::new("/"), &["  hi "]).unwrap(), "hi");
    }

    #[test]
    fn nonzero_exit_is_failed_with_stderr() {
        let e = run("sh", Path::new("/"), &["-c", "echo oops >&2; exit 3"]).unwrap_err();
        assert!(matches!(&e, RunError::Failed(m) if m.contains("oops")), "{e:?}");
    }

    #[test]
    fn missing_program_is_missing() {
        let e = run("/no/such/prog", Path::new("/"), &[]).unwrap_err();
        assert!(matches!(e, RunError::Missing(_)));
    }

    #[test]
    fn arguments_are_not_read_by_a_shell() {
        assert_eq!(run("echo", Path::new("/"), &["$(echo x); y"]).unwrap(), "$(echo x); y");
    }

    #[test]
    fn run_ok_maps_to_process_error() {
        assert!(matches!(run_ok("false", Path::new("/"), &[]), Err(Error::Process(_))));
    }
}
