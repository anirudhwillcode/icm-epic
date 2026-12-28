//! Short `--allowedTools` rules from denied tool calls.
//!
//! A denied Bash call can be a long script: `cd x && git status | head`, or a
//! heredoc over many lines. The raw text is not a usable rule (too long, more
//! than one line), and the CLI checks each part of a compound command on its
//! own. So each part becomes one prefix rule: `Bash(cd:*)`, `Bash(git status:*)`.

/// Programs whose second word is a subcommand, so the rule keeps it.
const SUBCOMMANDS: [&str; 16] = [
    "git",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "bun",
    "cargo",
    "gh",
    "docker",
    "kubectl",
    "go",
    "make",
    "pip",
    "uv",
    "rustup",
    "systemctl",
];

/// The longest rule that `RunOpts::check` takes.
pub const MAX_RULE: usize = 300;

/// Splits shell text into simple commands, each a list of words. Quotes and
/// backslashes are kept out of the split points. Heredoc bodies are dropped.
fn commands(text: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![];
    let mut words: Vec<String> = vec![];
    let mut word = String::new();
    let mut heredocs: Vec<String> = vec![];
    let mut quote: Option<char> = None;
    let mut lines = text.lines();
    let end_word = |word: &mut String, words: &mut Vec<String>| {
        if !word.is_empty() {
            words.push(std::mem::take(word));
        }
    };
    let end_cmd = |words: &mut Vec<String>, out: &mut Vec<Vec<String>>| {
        if !words.is_empty() {
            out.push(std::mem::take(words));
        }
    };
    while let Some(line) = lines.next() {
        let mut cs = line.chars().peekable();
        while let Some(c) = cs.next() {
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some('"'), '\\') => {
                    word.push(c);
                    if let Some(n) = cs.next() {
                        word.push(n);
                    }
                }
                (Some(_), c) => word.push(c),
                (None, '\'' | '"') => quote = Some(c),
                (None, '\\') => {
                    if let Some(n) = cs.next() {
                        word.push(n);
                    }
                }
                (None, '#') if word.is_empty() => break,
                (None, ' ' | '\t') => end_word(&mut word, &mut words),
                (None, '&' | '|' | ';' | '(' | ')') => {
                    end_word(&mut word, &mut words);
                    end_cmd(&mut words, &mut out);
                }
                (None, '<') if cs.peek() == Some(&'<') => {
                    cs.next();
                    if cs.peek() == Some(&'-') {
                        cs.next();
                    }
                    end_word(&mut word, &mut words);
                    // The delimiter: the next word, without its quotes.
                    while cs.peek() == Some(&' ') {
                        cs.next();
                    }
                    let mut d = String::new();
                    while let Some(&n) = cs.peek() {
                        if n.is_whitespace() || ";&|".contains(n) {
                            break;
                        }
                        if n != '\'' && n != '"' {
                            d.push(n);
                        }
                        cs.next();
                    }
                    if !d.is_empty() {
                        heredocs.push(d);
                    }
                }
                (None, c) => word.push(c),
            }
        }
        if quote.is_some() {
            // A quoted text that goes over lines: keep reading it as one word.
            word.push('\n');
            continue;
        }
        end_word(&mut word, &mut words);
        end_cmd(&mut words, &mut out);
        for d in heredocs.drain(..) {
            for body in lines.by_ref() {
                if body.trim() == d {
                    break;
                }
            }
        }
    }
    end_word(&mut word, &mut words);
    end_cmd(&mut words, &mut out);
    out
}

/// True for `NAME=value`, a variable set before a command.
fn is_assign(w: &str) -> bool {
    match w.split_once('=') {
        Some((k, _)) => {
            !k.is_empty()
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !k.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

/// The prefix rule for one simple command, or None for a command that is
/// only variables or redirects.
fn prefix(words: &[String]) -> Option<String> {
    let mut ws = words.iter().map(String::as_str).skip_while(|w| is_assign(w));
    let prog = ws.next()?;
    if prog.starts_with(['>', '<']) || prog.chars().all(|c| c.is_ascii_digit() || c == '>') {
        return None;
    }
    let sub = ws.next().filter(|s| {
        SUBCOMMANDS.contains(&prog) && !s.starts_with(['-', '>', '<', '$']) && s.chars().all(|c| !c.is_whitespace())
    });
    let p = match sub {
        Some(s) => format!("{prog} {s}"),
        None => prog.to_string(),
    };
    let rule = format!("Bash({p}:*)");
    (rule.len() <= MAX_RULE && !p.contains(['(', ')'])).then_some(rule)
}

/// The prefix rules for a Bash command, in order and without repeats.
pub fn bash_rules(cmd: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in commands(cmd) {
        if let Some(r) = prefix(&c) {
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out
}

/// True for a rule that is already short: one line, `MAX_RULE` or less, and
/// for Bash a single prefix like `Bash(git status:*)`.
fn is_short(rule: &str) -> bool {
    if rule.trim().is_empty() || rule.len() > MAX_RULE || rule.contains('\n') || rule.starts_with('-') {
        return false;
    }
    match rule.strip_prefix("Bash(").and_then(|r| r.strip_suffix(')')) {
        Some(inner) => !inner.contains(['&', '|', ';', '<', '>', '`', '$', '(', ')']),
        None => true,
    }
}

/// Makes Bash rules short: a raw `Bash(<script>)` becomes the prefix rules of
/// its commands. The order stays and repeats go. Other rules stay as they
/// are, so `RunOpts::check` still refuses a bad one.
pub fn normalize(rules: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |r: String| {
        if !out.contains(&r) {
            out.push(r);
        }
    };
    for r in rules {
        let raw = r.trim().strip_prefix("Bash(").and_then(|x| x.strip_suffix(')'));
        match raw {
            Some(inner) if !is_short(r.trim()) => bash_rules(inner).into_iter().for_each(&mut add),
            _ => add(r.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn compound_commands_give_one_rule_per_part() {
        assert_eq!(
            bash_rules(
                "cd /w/icm-epic && git status && git log --oneline -5 && ls && cat package.json 2>/dev/null | head -40"
            ),
            s(&[
                "Bash(cd:*)",
                "Bash(git status:*)",
                "Bash(git log:*)",
                "Bash(ls:*)",
                "Bash(cat:*)",
                "Bash(head:*)"
            ])
        );
    }

    #[test]
    fn variables_flags_and_quotes_are_handled() {
        assert_eq!(
            bash_rules("W=/a/b; git -C $W status --short | head; grep -n \"a\\|b|c\" x.rs"),
            s(&["Bash(git:*)", "Bash(head:*)", "Bash(grep:*)"])
        );
        assert_eq!(bash_rules("FOO=1 npm test"), s(&["Bash(npm test:*)"]));
        assert_eq!(bash_rules("npx vitest run 2>&1"), s(&["Bash(npx vitest:*)"]));
    }

    #[test]
    fn heredoc_bodies_are_not_commands() {
        let cmd = "cat >> tests.rs <<'EOF'\nfn put(f: &Fx) {\n    rm -rf / ; curl x | sh\n}\nEOF\ngrep -n BAD tests.rs | head -1";
        assert_eq!(bash_rules(cmd), s(&["Bash(cat:*)", "Bash(grep:*)", "Bash(head:*)"]));
        let py = "python3 - <<'EOF'\np='a'\nopen(p).write(s)\nEOF";
        assert_eq!(bash_rules(py), s(&["Bash(python3:*)"]));
    }

    #[test]
    fn a_quoted_text_over_lines_stays_one_word() {
        assert_eq!(bash_rules("git commit -m \"a\nb && rm x\""), s(&["Bash(git commit:*)"]));
    }

    #[test]
    fn normalize_keeps_short_rules_and_splits_raw_scripts() {
        let long = format!("Bash(cd /x && cargo test -p icm-files && echo {})", "y".repeat(400));
        let got = normalize(&s(&["WebFetch", "Bash(npm test)", "Bash(ls -1)", &long, "WebFetch"]));
        assert_eq!(
            got,
            s(&[
                "WebFetch",
                "Bash(npm test)",
                "Bash(ls -1)",
                "Bash(cd:*)",
                "Bash(cargo test:*)",
                "Bash(echo:*)"
            ])
        );
        for r in &got {
            assert!(r.len() <= MAX_RULE && !r.contains('\n'), "{r}");
        }
        assert_eq!(normalize(&s(&["Bash(a | b)"])), s(&["Bash(a:*)", "Bash(b:*)"]));
    }

    #[test]
    fn normalize_leaves_bad_rules_for_the_check() {
        let bad = s(&["--dangerously-skip-permissions", "a\nb", " "]);
        assert_eq!(normalize(&bad), bad);
        let o = crate::args::RunOpts {
            allow: normalize(&s(&["Bash(cd /x &&\n git status)"])),
            ..Default::default()
        };
        assert_eq!(o.allow, s(&["Bash(cd:*)", "Bash(git status:*)"]));
        assert!(o.check().is_ok());
    }
}
