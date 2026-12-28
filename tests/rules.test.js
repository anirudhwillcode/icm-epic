// The JS rules follow crates/agent/src/rules.rs: the same cases as its tests.
import { describe, it, expect } from 'vitest';
import { bashRules, normalize, ruleLabel, MAX_RULE } from '../src/js/rules.js';

describe('bashRules', () => {
  it('gives one prefix rule for each part of a compound command', () => {
    expect(bashRules('cd /w/icm-epic && git status && git log --oneline -5 && ls && cat package.json 2>/dev/null | head -40'))
      .toEqual(['Bash(cd:*)', 'Bash(git status:*)', 'Bash(git log:*)', 'Bash(ls:*)', 'Bash(cat:*)', 'Bash(head:*)']);
  });

  it('handles variables, flags and quotes', () => {
    expect(bashRules('W=/a/b; git -C $W status --short | head; grep -n "a\\|b|c" x.rs')).toEqual(['Bash(git:*)', 'Bash(head:*)', 'Bash(grep:*)']);
    expect(bashRules('FOO=1 npm test')).toEqual(['Bash(npm test:*)']);
    expect(bashRules('npx vitest run 2>&1')).toEqual(['Bash(npx vitest:*)']);
  });

  it('drops heredoc bodies', () => {
    const cmd = "cat >> tests.rs <<'EOF'\nfn put(f: &Fx) {\n    rm -rf / ; curl x | sh\n}\nEOF\ngrep -n BAD tests.rs | head -1";
    expect(bashRules(cmd)).toEqual(['Bash(cat:*)', 'Bash(grep:*)', 'Bash(head:*)']);
    expect(bashRules("python3 - <<'EOF'\np='a'\nopen(p).write(s)\nEOF")).toEqual(['Bash(python3:*)']);
  });

  it('keeps a quoted text over lines as one word', () => {
    expect(bashRules('git commit -m "a\nb && rm x"')).toEqual(['Bash(git commit:*)']);
  });
});

describe('normalize', () => {
  it('keeps short rules and splits raw scripts', () => {
    const long = `Bash(cd /x && cargo test -p icm-files && echo ${'y'.repeat(400)})`;
    const got = normalize(['WebFetch', 'Bash(npm test)', 'Bash(ls -1)', long, 'WebFetch']);
    expect(got).toEqual(['WebFetch', 'Bash(npm test)', 'Bash(ls -1)', 'Bash(cd:*)', 'Bash(cargo test:*)', 'Bash(echo:*)']);
    for (const r of got) expect(r.length <= MAX_RULE && !r.includes('\n')).toBe(true);
    expect(normalize(['Bash(a | b)'])).toEqual(['Bash(a:*)', 'Bash(b:*)']);
  });

  it('leaves bad rules for the check', () => {
    const bad = ['--dangerously-skip-permissions', 'a\nb', ' '];
    expect(normalize(bad)).toEqual(bad);
  });
});

it('ruleLabel reads a rule for the user', () => {
  expect(ruleLabel('Bash(git status:*)')).toEqual({ t: 'git status', any: true, bash: true });
  expect(ruleLabel('Bash(npm test)')).toEqual({ t: 'npm test', any: false, bash: true });
  expect(ruleLabel('WebFetch')).toEqual({ t: 'WebFetch', any: false, bash: false });
});
