//! Starts child processes the same way on every OS.
use std::ffi::OsStr;
use std::process::Command;

/// A `Command` for `bin`. On Windows it sets `CREATE_NO_WINDOW`, so a
/// GUI app does not flash a console window for each git or claude call.
pub fn command(bin: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_runs_the_given_program() {
        let c = command("git");
        assert_eq!(c.get_program(), "git");
        let out = command("git").arg("--version").output().unwrap();
        assert!(out.status.success());
    }
}
