# ICM Epic: product spec

ICM Epic is a local desktop app for ICM epic workspaces. The app is only a window: all facts live in plain files in each epic folder. If you delete the app, each epic folder still works with `claude` in a terminal.

The UI source of truth was an HTML mockup (kept outside this repo). The screenshots in `docs/images/` show the result.

## Locked decisions

- Shell: Tauri 2 with a Rust core. No Electron.
- Frontend: plain HTML, CSS and JS from the mockup, bundled with Vite. No UI framework.
- Agent: the official `claude` CLI only, with the user's own login. The app never reads or copies the OAuth token in `~/.claude`.
- Cloud: GitHub only, through the `git` and `gh` CLIs.
- License: MIT. Open source, so no company data in the app core. Branch and PR rules are settings.
- Each open epic fills the window. There is no sidebar. The tabs are in the top bar.
- One icon for all epics.

## Files on disk

```
~/ICM/                         workspace root (setting)
  epics/<slug>/
    AGENTS.md                  tells Claude what each file is for
    CLAUDE.md                  one line: @AGENTS.md
    epic.yaml                  name, status, start, end, repos, milestones
    history.jsonl              one event per line: {d, k, t, s, plan?}
    notes.md                   one note per "- " line
    main.html                  rendered from epic.yaml + history.jsonl
    deliverables/              finished files
    deliverables.yaml          name -> purpose
    uploads/                   files dropped in the app
    .icm/sessions.json         agent sessions: id, name, claude session id, state
~/.icm/
  config.json                  workspace root, branch template, PR base
  repos.json                   repo arena: id, path, role
  worktrees/<epic>/<session>/<repo>
```

Event kinds (`k`): `ms` milestone, `pr` pull request, `file` file, `ses` agent session, `man` manual work.

## Features

1. **Home:** list the epics, filter them by status, and create a new epic. A new epic gets the folder layout above.
2. **Overview:** stats, a vertical timeline with start and end nodes, and notes. You can add a milestone or a note.
3. **Files:** drop files into `uploads/`. Make an upload a deliverable, with a purpose.
4. **Repos:** link repos from the arena to an epic. Show the branch, the diff size and the PR state.
5. **Repo arena:** add a local git repo by drag and drop or by path. The app keeps the real path.
6. **Agent, Calm view:** many sessions in each epic. Each session runs `claude -p --output-format stream-json --input-format stream-json --resume <id>` in the epic folder, with `--add-dir` for each worktree. The app shows short replies and folds the steps.
7. **Agent, Terminal view:** the real interactive `claude --resume <id>` in a PTY, shown with xterm.js. All Claude Code commands work here.
8. **Git and PRs:** each session gets its own worktree for each repo. Claude can run `git push` and `gh pr create` when your own Claude Code settings allow it. When Claude does not push, the app asks you, and then it runs `git push` and `gh pr create`.
9. **Sync:** the workspace root is a git repo. "Sync now" commits and pushes it to GitHub.
10. **Shell:** `Ctrl+K` palette, light, dark and system theme, the app reopens the last epic, and a native notification shows when a session needs you.

## Live updates

The Rust core watches the workspace root. When a file changes, from the app, from Claude or from a terminal, the core sends an event and the UI reads the epic again.

## Tests

- Rust: `cargo test` for each core module, with temp folders. A fake `claude` script stands in for the real CLI in session tests.
- Frontend: Vitest with jsdom for state, rendering and the API layer. The API layer has an in-memory mock, so the UI also runs in a normal browser.
- Coverage target: 80 % or more.
