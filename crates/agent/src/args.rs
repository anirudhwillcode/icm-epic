//! The command line of the claude CLI, for the calm view and the terminal.
use std::path::PathBuf;

/// Added to the system prompt of every run.
pub const SYSTEM_PROMPT: &str = "Write every reply in ASD-STE100 Simplified Technical English. \
Keep each reply under 1500 characters. Start with the answer. Do not add a preamble or a closing summary. \
Use short bullet points. Use a numbered list for steps, one action in each step, and put a condition before its action. \
Keep instructions to 20 words or less and descriptions to 25 words or less. Use active voice and simple verb forms. \
Use one name for one thing, short common words and American spelling. Use articles. \
Do not use contractions, semicolons or em dashes. Do not use marketing words. \
Use Markdown: **bold** for key names and `code` for files, commands and repos. \
Do not paste code or diffs in the reply. \
Change code only in the directories added with --add-dir. \
Never run git push or gh pr create: the app asks the user first and pushes for you.";

/// Tools that Claude may never use.
pub const DISALLOWED: [&str; 2] = ["Bash(git push:*)", "Bash(gh pr create:*)"];

/// Which session id flag to use.
/// Options of one Calm run, from the composer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunOpts {
    /// `opus`, `sonnet` or `haiku`. None uses the CLI default.
    pub model: Option<String>,
    /// `ask`, `edits`, `plan` or `auto`. None is `edits`.
    pub mode: Option<String>,
    /// `--allowedTools` rules that the user allowed for this run.
    pub allow: Vec<String>,
}

pub const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
pub const MODES: [&str; 4] = ["ask", "edits", "plan", "auto"];

impl RunOpts {
    /// Checks the values. An allow rule is one line of 300 characters or less.
    pub fn check(&self) -> Result<(), String> {
        if let Some(m) = &self.model {
            if !MODELS.contains(&m.as_str()) {
                return Err(format!("model {m}"));
            }
        }
        if let Some(m) = &self.mode {
            if !MODES.contains(&m.as_str()) {
                return Err(format!("mode {m}"));
            }
        }
        for a in &self.allow {
            if a.trim().is_empty() || a.len() > 300 || a.contains('\n') || a.starts_with('-') {
                return Err("allow rule".into());
            }
        }
        Ok(())
    }

    /// The `--permission-mode` value.
    fn permission_mode(&self) -> &'static str {
        match self.mode.as_deref() {
            Some("ask") => "default",
            Some("plan") => "plan",
            // Claude works on its own: a classifier approves safe tool calls and
            // blocks risky ones. The --disallowedTools rules still apply.
            Some("auto") => "auto",
            _ => "acceptEdits",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdFlag<'a> {
    /// First turn: `--session-id <uuid>`.
    New(&'a str),
    /// Later turns: `--resume <uuid>`.
    Resume(&'a str),
}

fn tail(a: &mut Vec<String>, id: IdFlag<'_>, dirs: &[PathBuf], opts: &RunOpts) {
    a.push("--append-system-prompt".into());
    a.push(SYSTEM_PROMPT.into());
    a.push("--permission-mode".into());
    a.push(opts.permission_mode().into());
    if let Some(m) = &opts.model {
        a.push("--model".into());
        a.push(m.clone());
    }
    if !opts.allow.is_empty() {
        a.push("--allowedTools".into());
        a.extend(opts.allow.iter().cloned());
    }
    match id {
        IdFlag::New(i) => a.extend(["--session-id".into(), i.into()]),
        IdFlag::Resume(i) => a.extend(["--resume".into(), i.into()]),
    }
    a.push("--disallowedTools".into());
    a.extend(DISALLOWED.iter().map(|s| s.to_string()));
    for d in dirs {
        a.push("--add-dir".into());
        a.push(d.to_string_lossy().into_owned());
    }
}

/// Arguments for one calm-view turn.
pub fn calm_args(text: &str, id: IdFlag<'_>, dirs: &[PathBuf], opts: &RunOpts) -> Vec<String> {
    // A text that starts with `-` would read as a flag.
    let text = if text.starts_with('-') {
        format!(" {text}")
    } else {
        text.to_string()
    };
    let mut a = vec![
        "-p".to_string(),
        text,
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
        "--include-partial-messages".into(),
    ];
    tail(&mut a, id, dirs, opts);
    a
}

/// Arguments for the interactive terminal.
pub fn term_args(id: IdFlag<'_>, dirs: &[PathBuf]) -> Vec<String> {
    let mut a = vec![];
    tail(&mut a, id, dirs, &RunOpts::default());
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(a: &[String], s: &str) -> usize {
        a.iter()
            .position(|x| x == s)
            .unwrap_or_else(|| panic!("{s} missing in {a:?}"))
    }

    #[test]
    fn calm_first_turn() {
        let a = calm_args(
            "hi there",
            IdFlag::New("u1"),
            &[PathBuf::from("/w/a"), PathBuf::from("/w/b")],
            &RunOpts::default(),
        );
        assert_eq!(&a[..2], ["-p", "hi there"]);
        assert_eq!(a[pos(&a, "--output-format") + 1], "stream-json");
        assert!(a.contains(&"--verbose".to_string()));
        assert_eq!(a[pos(&a, "--permission-mode") + 1], "acceptEdits");
        assert_eq!(a[pos(&a, "--session-id") + 1], "u1");
        assert!(!a.contains(&"--resume".to_string()));
        let d = pos(&a, "--disallowedTools");
        assert_eq!(&a[d + 1..d + 3], ["Bash(git push:*)", "Bash(gh pr create:*)"]);
        let dirs: Vec<_> = a
            .iter()
            .enumerate()
            .filter(|(_, x)| *x == "--add-dir")
            .map(|(i, _)| a[i + 1].clone())
            .collect();
        assert_eq!(dirs, ["/w/a", "/w/b"]);
        assert!(a[pos(&a, "--append-system-prompt") + 1].contains("Never run git push"));
        assert!(
            a.contains(&"--include-partial-messages".to_string()),
            "the reply streams"
        );
        let sp = &a[pos(&a, "--append-system-prompt") + 1];
        assert!(
            sp.contains("Simplified Technical English") && sp.contains("1500"),
            "{sp}"
        );
    }

    #[test]
    fn calm_resume_and_no_dirs() {
        let a = calm_args("x", IdFlag::Resume("u1"), &[], &RunOpts::default());
        assert_eq!(a[pos(&a, "--resume") + 1], "u1");
        assert!(!a.contains(&"--session-id".to_string()));
        assert!(!a.contains(&"--add-dir".to_string()));
    }

    #[test]
    fn a_dash_text_is_not_a_flag() {
        let a = calm_args("--help me", IdFlag::New("u"), &[], &RunOpts::default());
        assert_eq!(a[1], " --help me");
    }

    #[test]
    fn terminal_args_have_no_print_flag() {
        let a = term_args(IdFlag::Resume("u1"), &[PathBuf::from("/w/a")]);
        assert!(!a.contains(&"-p".to_string()));
        assert!(!a.contains(&"--include-partial-messages".to_string()));
        assert_eq!(a[pos(&a, "--resume") + 1], "u1");
        assert!(a.contains(&"--add-dir".to_string()));
        assert!(a.contains(&"--disallowedTools".to_string()));
    }

    #[test]
    fn options_set_the_model_the_mode_and_the_allowed_tools() {
        let o = RunOpts {
            model: Some("haiku".into()),
            mode: Some("plan".into()),
            allow: vec!["Bash(ls -1)".into(), "WebFetch".into()],
        };
        assert!(o.check().is_ok());
        let a = calm_args("x", IdFlag::New("u"), &[], &o);
        assert_eq!(a[pos(&a, "--model") + 1], "haiku");
        assert_eq!(a[pos(&a, "--permission-mode") + 1], "plan");
        let i = pos(&a, "--allowedTools");
        assert_eq!(&a[i + 1..i + 3], ["Bash(ls -1)", "WebFetch"]);
        assert!(pos(&a, "--disallowedTools") > i, "the push rules stay");
        let ask = RunOpts {
            mode: Some("ask".into()),
            ..Default::default()
        };
        let a = calm_args("x", IdFlag::New("u"), &[], &ask);
        assert_eq!(a[pos(&a, "--permission-mode") + 1], "default");
        assert!(!a.contains(&"--model".to_string()) && !a.contains(&"--allowedTools".to_string()));
        let auto = RunOpts {
            mode: Some("auto".into()),
            ..Default::default()
        };
        assert!(auto.check().is_ok());
        let a = calm_args("x", IdFlag::New("u"), &[], &auto);
        assert_eq!(a[pos(&a, "--permission-mode") + 1], "auto");
        let d = pos(&a, "--disallowedTools");
        assert_eq!(
            &a[d + 1..d + 3],
            ["Bash(git push:*)", "Bash(gh pr create:*)"],
            "auto mode never pushes"
        );
    }

    #[test]
    fn bad_options_are_refused() {
        let bad = [
            RunOpts {
                model: Some("gpt".into()),
                ..Default::default()
            },
            RunOpts {
                mode: Some("bypassPermissions".into()),
                ..Default::default()
            },
            RunOpts {
                allow: vec!["--dangerously-skip-permissions".into()],
                ..Default::default()
            },
            RunOpts {
                allow: vec!["a\nb".into()],
                ..Default::default()
            },
            RunOpts {
                allow: vec![" ".into()],
                ..Default::default()
            },
        ];
        for o in bad {
            assert!(o.check().is_err(), "{o:?}");
        }
    }
}
