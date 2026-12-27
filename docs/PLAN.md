# ICM Epic: slice plan

Size: **large** (new app, new external dependencies, spec document). Every slice is one vertical path from the files on disk to the UI, and it is built test first (red, green, refactor).

| # | Slice | Done when |
|---|---|---|
| 0 | Scaffold | `cargo test` and `npm test` pass on an empty Tauri 2 + Vite app. The mockup UI is split into `index.html`, `styles.css` and JS modules, and the app opens. |
| 1 | Epics end to end | Home and Overview show real epics from `~/ICM/epics`. **New epic** makes the folder layout. The file watcher refreshes the UI. |
| 2 | Timeline, milestones, notes | Add a milestone or a note from the UI. `history.jsonl`, `epic.yaml`, `notes.md` and `main.html` change on disk. |
| 3 | Files | Drop files into `uploads/`. Make an upload a deliverable with a purpose, and open a file. |
| 4 | Repo arena and links | Add a repo by drag and drop (real path). Link and unlink repos. Show the branch, the diff size and the status from git. |
| 5 | Agent, Calm view | Many concurrent sessions that use the real `claude` CLI, with stream-json parsed into replies and steps. Stop, resume and rename work. |
| 6 | Worktrees, push and PRs | One worktree for each session and repo. The approval card runs `git push` and `gh pr create`. PR events go on the timeline. |
| 7 | Agent, Terminal view | An interactive `claude` session in a PTY with xterm.js, for the same session. |
| 8 | Sync and shell polish | Workspace git sync to GitHub, palette, theme, last epic, native notifications, settings. |
| 9 | Package | `cargo tauri build` makes an AppImage and a `.pkg.tar.zst` for Arch. |

## Agents

- Slices 0 and 1 run in sequence. Later slices need their file layout.
- After slice 1, `tdd-guide` agents build slices 2, 3 and 4 in parallel, each in its own git worktree. Then slices 5 and 6 run in parallel, then 7 and 8.
- After each group, `code-reviewer`, `rust-reviewer` and `typescript-reviewer` check the diff. `security-reviewer` checks slices 3 to 8, because they touch file paths, external processes and GitHub.
- A `gan-evaluator` pass compares the running UI with the mockup in Chromium and scores it.
