# ICM Epic

ICM Epic is a local desktop window over ICM epic workspaces. Each epic is a plain folder of files. The app reads and writes those files, and it runs the official Claude Code CLI in them. If you delete the app, each epic folder still works with `claude` in a terminal.

The app is built with Tauri 2 (a Rust core) and a plain HTML, CSS and JS frontend (Vite, no UI framework). It runs on Linux first. License: MIT.

## What it does

- **Home:** all epics as cards, with a status filter. **New epic** makes the folder layout below.
- **Overview:** stats, a vertical timeline (milestones, PRs, files, sessions) and notes. Add a milestone or a note, and mark a milestone done.
- **Files:** drop files into `uploads/`. Make an upload a deliverable, with a purpose.
- **Repos and the repo arena:** add a local git repo by drag and drop or by path. Link repos to an epic. See the branch, the diff size and the PR state of each repo.
- **Agent, Calm view:** many Claude sessions in each epic, at the same time. The app shows short replies and folds the steps.
- **Agent, Terminal view:** the real interactive `claude` in a terminal (xterm.js), for the same session. All Claude Code commands work there.
- **Git and PRs:** each session gets its own git worktree for each linked repo. Claude cannot push. The app asks you first, then it runs `git push` and `gh pr create`.
- **Sync:** the workspace root is a git repo. **Sync now** commits every change and pushes it to GitHub.
- **Shell:** `Ctrl+K` palette, light, dark and system theme, the app reopens the last epic, and a native notification shows when a session needs you or finishes while the window has no focus.

## How it uses Claude Code safely

ICM Epic runs only the official `claude` CLI, with your own login. It does not have an API key and it does not use one.

- The app never reads, copies or sends anything in `~/.claude`. Your OAuth token stays where Claude Code keeps it.
- A Calm turn runs `claude -p <text> --output-format stream-json --verbose --permission-mode acceptEdits --resume <id>` in the epic folder, with `--add-dir` for each session worktree. The Terminal view runs `claude --resume <id>` in a PTY.
- Every run gets `--disallowedTools "Bash(git push:*)" "Bash(gh pr create:*)"`. Claude can commit in its worktrees, but only you can push: the app shows an approval card, and it pushes only when you click **Approve**.
- The epic `AGENTS.md` tells Claude that the epic folder holds no code, which file is for what, and that code changes go only in the `--add-dir` worktrees.
- `git`, `gh` and `claude` run with no shell. The program and each argument are separate values, so no text from the UI can run as a command. Git prompts are off, so a push never waits for a password.
- Sync and **Connect GitHub** use your own `git` and `gh` login. The app stores no GitHub token. **Connect GitHub** runs `gh repo create` only when you click it, and the new repo is private unless you clear the box.
- All file names from the UI are checked, so no path can leave the epic folder.

## Files on disk

```
~/ICM/                         workspace root (setting; ICM_ROOT overrides it)
  .gitignore                   runtime files that stay on this computer
  epics/<slug>/
    AGENTS.md                  tells Claude what each file is for
    CLAUDE.md                  one line: @AGENTS.md
    epic.yaml                  name, status, start, end, repos, milestones
    history.jsonl              one event per line: {d, k, t, s, plan?}
    notes.md                   one note per "- " line
    main.html                  rendered from epic.yaml, history.jsonl and notes.md
    deliverables/              finished files
    deliverables.yaml          name -> purpose
    uploads/                   files dropped in the app
    .claude/commands/          /milestone and /deliverable for Claude Code
    .icm/sessions.json         agent sessions (not synced)
~/.icm/                        app home (ICM_HOME overrides it)
  config.json                  settings
  repos.json                   repo arena: id, path, role
  sync.json                    time of the last sync
  worktrees/<epic>/<session>/<repo>
```

## Settings

Open **Settings** from the home footer or the `Ctrl+K` palette.

| Setting | Default | Use |
|---|---|---|
| Workspace root | `~/ICM` | The folder with `epics/`. |
| Branch template | `feature/{epic}` | The branch of each session. `{epic}` and `{session}` are filled in. Without `{session}`, `-<session>` is added, because two worktrees cannot use the same branch. |
| PR base | `dev` | The base branch of new pull requests. |
| Claude path | `claude` | The CLI to run. Give a full path (for example `~/.local/bin/claude`) when an app started from the desktop cannot find it on `PATH`. |

`config.json` also has `gitBin`, `ghBin` and `theme`.

## Requirements

- Linux with WebKitGTK 4.1 (Arch: `webkit2gtk-4.1`), `git`, and the GitHub CLI `gh` (logged in with `gh auth login`) for PRs and sync.
- The Claude Code CLI, logged in with your own account (`claude` once in a terminal).
- To build: Rust (stable), Node.js 20 or later and npm.

## Build and run

1. Install the JS packages.

   ```sh
   npm install
   ```

2. Run the app in development mode. This opens the app window.

   ```sh
   npm run tauri dev
   ```

3. Build the packages.

   ```sh
   npx tauri build --bundles appimage,deb
   ```

   The bundles are in `target/release/bundle/appimage/` and `target/release/bundle/deb/`.

4. On Arch Linux, build a native package instead.

   ```sh
   cd packaging/arch && makepkg -si
   ```

To try the UI without Tauri, run `npm run dev` and open `http://localhost:1420`. In a plain browser the app uses an in-memory mock backend with sample data.

## Tests

```sh
npm test                                   # Vitest + jsdom
npm run coverage                           # coverage of src/js
npm run build                              # Vite build to dist/
cargo test --workspace                     # all crates and the Tauri crate
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The Rust tests use temp folders, temp git repos, a bare `origin` and fake `gh` and `claude` scripts. They never touch the real `~/ICM`, `~/.icm`, `~/.gitconfig` or GitHub.

## Folder layout

```
crates/core       icm-core: types, errors, config, file tools, epics
crates/timeline   icm-timeline: milestones, notes, events, main.html
crates/files      icm-files: uploads and deliverables
crates/repos      icm-repos: the repo arena and epic links
crates/gitops     icm-gitops: worktrees, branches, push, PRs, repo status
crates/agent      icm-agent: Calm sessions (stream-json) and the PTY terminal
crates/sync       icm-sync: the workspace git repo and GitHub sync
src-tauri/        the Tauri app: state, events, thin commands, file watcher
src/              the frontend: styles.css and js/ (views, ui, mock, app.js)
tests/            frontend tests
docs/             SPEC.md, PLAN.md, API.md (command contract), ARCH.md
packaging/arch/   PKGBUILD
```

`docs/API.md` is the contract between the frontend and the Rust core. `docs/ARCH.md` explains the crates and the frontend modules.

## License

MIT. See `LICENSE`.
