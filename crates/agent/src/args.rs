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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdFlag<'a> {
    /// First turn: `--session-id <uuid>`.
    New(&'a str),
    /// Later turns: `--resume <uuid>`.
    Resume(&'a str),
}

fn tail(a: &mut Vec<String>, id: IdFlag<'_>, dirs: &[PathBuf]) {
    a.push("--append-system-prompt".into());
    a.push(SYSTEM_PROMPT.into());
    a.push("--permission-mode".into());
    a.push("acceptEdits".into());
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
pub fn calm_args(text: &str, id: IdFlag<'_>, dirs: &[PathBuf]) -> Vec<String> {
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
    tail(&mut a, id, dirs);
    a
}

/// Arguments for the interactive terminal.
pub fn term_args(id: IdFlag<'_>, dirs: &[PathBuf]) -> Vec<String> {
    let mut a = vec![];
    tail(&mut a, id, dirs);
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
        let a = calm_args("x", IdFlag::Resume("u1"), &[]);
        assert_eq!(a[pos(&a, "--resume") + 1], "u1");
        assert!(!a.contains(&"--session-id".to_string()));
        assert!(!a.contains(&"--add-dir".to_string()));
    }

    #[test]
    fn a_dash_text_is_not_a_flag() {
        let a = calm_args("--help me", IdFlag::New("u"), &[]);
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
}
