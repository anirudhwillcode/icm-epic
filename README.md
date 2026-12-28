<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
    <img alt="ICM Epic: agentic engineering, kept simple" src="docs/images/banner-light.svg" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/anirudhwillcode/icm-epic/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/anirudhwillcode/icm-epic?style=flat-square&color=1a1a1c"></a>
  <a href="https://github.com/anirudhwillcode/icm-epic/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/anirudhwillcode/icm-epic/ci.yml?branch=main&style=flat-square&label=tests"></a>
  <img alt="Linux, macOS and Windows" src="https://img.shields.io/badge/platform-linux%20%C2%B7%20macOS%20%C2%B7%20windows-555?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-555?style=flat-square"></a>
</p>

<p align="center">
  <b>One folder for each piece of work. One calm window. Claude Code does the work, and you approve every push.</b>
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

---

ICM Epic is a small desktop app for agentic engineering. It gives each piece of work, an **epic**, its own folder of plain files. The app runs the official Claude Code CLI in that folder, with your own login. Claude changes code in your repos on separate branches, and the app pushes nothing until you click **Approve**.

The goal of the project is to make agentic engineering simple. It follows one rule: **KISS, keep it simple, stupid.**

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/agent-dark.png">
    <img alt="The Agent page: sessions on the left, a reply with to-do and subagent cards, and an approval card on the right" src="docs/images/agent-light.png" width="100%">
  </picture>
</p>

## Why ICM Epic

Agentic engineering today often needs many tools: dashboards, servers, API keys, vector stores and long chat logs. Most of this is not necessary. An agent needs good context, a safe place to change code and a person who says yes or no.

ICM Epic keeps only those three things:

| Instead of | ICM Epic uses |
|---|---|
| A database or a cloud service | Plain files in a folder. You can read every file, and git can track it. |
| A new agent framework | The official `claude` CLI. All Claude Code commands and skills work. |
| An API key | Your own Claude Code login. The app never touches your token. |
| An agent that pushes by itself | One approval card. The app pushes only when you click **Approve**. |
| A busy screen | A calm window: short replies, one card for each Claude Code feature, one epic at a time. |

If you delete the app, your epics still work. Open an epic folder in a terminal, run `claude`, and continue.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/how-it-works-dark.svg">
    <img alt="Epic folder, then Claude Code, then worktrees, then you approve, then a pull request" src="docs/images/how-it-works-light.svg" width="100%">
  </picture>
</p>

1. **Epic folder.** Each epic is a folder with `AGENTS.md`, a timeline, notes, deliverables and uploads. `AGENTS.md` tells Claude what each file is for.
2. **Claude Code.** Each session in an epic runs the official `claude` CLI in the epic folder. Many sessions can run at the same time.
3. **Worktrees.** You link code repos to the epic. Each session gets its own git worktree and branch in each linked repo, so sessions never change the same files.
4. **You approve.** When a session has commits to push, the app shows an approval card. Claude itself cannot push or open a PR.
5. **Pull request.** After your approval, the app runs `git push` and `gh pr create`, and it adds the PR to the epic timeline.

### What is ICM?

ICM means **Interpretable Context Methodology**. In ICM, the folder structure is the agent architecture: files that a person can read tell the agent what to do and what it knows. An epic is one ICM workspace. The app is only a window over the files, so the files are the source of truth.

## Screenshots

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.png">
        <img alt="Overview: progress, the milestone timeline, tasks and notes" src="docs/images/overview-light.png">
      </picture>
      <p align="center"><b>Overview</b>: the milestone timeline, tasks and notes</p>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.png">
        <img alt="Home: all epics as cards" src="docs/images/home-light.png">
      </picture>
      <p align="center"><b>Home</b>: all epics, and which ones need you</p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/repos-dark.png">
        <img alt="Repos: linked repos with branch, changes and pull request" src="docs/images/repos-light.png">
      </picture>
      <p align="center"><b>Repos</b>: the branch, the changes and the PR of each repo</p>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/files-dark.png">
        <img alt="Files: deliverables and uploads" src="docs/images/files-light.png">
      </picture>
      <p align="center"><b>Files</b>: deliverables with a purpose, and uploads</p>
    </td>
  </tr>
</table>

## Download

Get the latest version from the [**Releases page**](https://github.com/anirudhwillcode/icm-epic/releases/latest).

| System | File |
|---|---|
| Linux | `.AppImage` (any distribution), `.deb` (Debian, Ubuntu) or `.rpm` (Fedora) |
| macOS | `.dmg` (one universal build for Apple silicon and Intel) |
| Windows | `-setup.exe` or `.msi` |

> [!NOTE]
> The builds are not signed yet, so your system shows a warning the first time.
> - **macOS:** right-click the app and select **Open**. Or run `xattr -dr com.apple.quarantine "/Applications/ICM Epic.app"`.
> - **Windows:** on the SmartScreen dialog, select **More info**, then **Run anyway**.
> - **Linux AppImage:** run `chmod +x ICM*.AppImage` first.

### Updates

ICM Epic checks GitHub for a new version a few seconds after it starts. When one is out, a popup shows. Click **Update**, and the app downloads the signed update, installs it and restarts. You can also run **Check for updates** from the `Ctrl+K` palette.

The `.AppImage`, `.dmg` and Windows builds update themselves. The `.deb`, `.rpm` and Arch packages cannot, so for them the popup opens the Releases page.

Linux gets the most tests. The macOS and Windows builds are new, so please [open an issue](https://github.com/anirudhwillcode/icm-epic/issues) if something does not work.

### Requirements

- **Claude Code**, logged in with your own account. Run `claude` once in a terminal to log in.
- **git**.
- **GitHub CLI** (`gh`), logged in with `gh auth login`. The app needs it only for pull requests and sync.

## Quick start

1. Start ICM Epic.
2. Click **New epic**, and give it a name and a target date.
3. Open **Repo arena**, and add a local git repo.
4. In the epic, open **Repos**, and link the repo.
5. Open **Agent**, click **New session**, and type what you want.
6. When the approval card shows, click **Approve** to push the branch and open a PR.

> [!TIP]
> Press `Ctrl+K` to search epics and commands. Press `Ctrl+B` to hide the sessions list.

## Features

- **Epics as folders.** **New epic** makes the full folder: `AGENTS.md`, `CLAUDE.md`, `epic.yaml`, `history.jsonl`, `notes.md`, `main.html`, `deliverables/`, `uploads/` and the `/milestone` and `/deliverable` slash commands.
- **Timeline.** Dated milestones on one line, with Today in its place by date. **Add milestone** puts a new leaf on today's date, or on the date you choose. Delete a leaf, with **Undo**. The **All** filter adds PRs, files and manual work. Claude can add a milestone with `/milestone`.
- **Tasks.** A to-do list for each epic, with no dates. Check a task off, and it folds into "N done". Tasks live in `tasks.md`.
- **Files.** Drop files into an epic. Make an upload a deliverable, with a purpose.
- **Repo arena.** Add local git repos once, then link them to any epic.
- **Calm view.** Short replies in plain English that stream as Claude writes, with a "Thinking" blink before the text. Each Claude Code feature has its own card: thinking time, to-dos (with **Add to Tasks**), parallel subagents, plan mode (**Approve plan**), questions with options, web sources, background tasks, blocked tools (**Allow once**), compaction and the usage limit.
- **Composer.** Attach files, add `@` context, pick the permission mode (Shift+Tab: ask first, accept edits, plan) and the model, and see how full the context is. Type `/` for commands.
- **Terminal view.** The real interactive `claude` in a terminal, for the same session.
- **Many sessions.** Run many sessions in one epic, each with its own branch.
- **Sync.** Optional: back up the whole workspace to a private GitHub repo with one click.
- **Focus.** An open epic fills the window. A native notification shows when a session needs you.
- **Light and dark.** Follows your system, or set it yourself.
- **Updates.** A popup shows when a new version is out. One click installs it.

## How it uses Claude Code safely

ICM Epic runs only the official `claude` CLI, with your own login. It has no API key, and it does not use one.

- The app never reads, copies or sends anything in `~/.claude`. Your login token stays where Claude Code keeps it.
- A Calm turn runs `claude -p <text> --output-format stream-json --verbose --permission-mode <mode>` in the epic folder, with `--add-dir` for each session worktree. The mode is `acceptEdits` unless you pick **Ask first** (`default`) or **Plan mode** (`plan`) in the composer.
- The app never approves a permission by itself. When your settings block a tool, the reply shows a card. **Allow once** runs the turn again with `--allowedTools` for only those rules. To always allow a tool, use the Terminal view, where Claude Code asks you. The Terminal view runs `claude --resume <id>` in a PTY.
- `git push` and `gh pr create` follow your own Claude Code settings, as in your terminal. If your settings allow them, Claude can push and open PRs by itself. If Claude does not push, the app asks you, and it pushes only after you click **Approve**.
- The app checks each worktree before it runs git there, and it turns off repo hooks, `fsmonitor` and a custom `sshCommand` for its own git commands.
- Session ids from disk must be UUIDs, so a changed file cannot add flags to the `claude` command.
- `git`, `gh` and `claude` run with no shell. Each argument is a separate value, so no text from the UI can run as a command.
- The app stores no GitHub token. It uses your own `git` and `gh` login.
- All file names from the UI are checked, so no path can leave the epic folder.

## Files on disk

```
~/ICM/                         workspace root (setting; ICM_ROOT overrides it)
  epics/<slug>/
    AGENTS.md                  tells Claude what each file is for
    CLAUDE.md                  one line: @AGENTS.md
    epic.yaml                  name, status, start, end, repos, milestones
    history.jsonl              one event per line: {d, k, t, s, plan?}
    notes.md                   one note per "- " line
    tasks.md                   one task per "- [ ] " line, "- [x] " when done
    main.html                  a page made from epic.yaml, history.jsonl and notes.md
    deliverables/              finished files
    deliverables.yaml          name -> purpose
    uploads/                   files dropped in the app
    .claude/commands/          /milestone and /deliverable for Claude Code
    .icm/sessions.json         agent sessions (not synced)
~/.icm/                        app home (ICM_HOME overrides it)
  config.json                  settings
  repos.json                   repo arena: id, path, role
  worktrees/<epic>/<session>/<repo>
```

## Settings

Open **Settings** from the home page or the `Ctrl+K` palette.

| Setting | Default | Use |
|---|---|---|
| Workspace root | `~/ICM` | The folder with `epics/`. |
| Branch template | `feature/{epic}` | The branch of each session. The app fills in `{epic}` and `{session}`. |
| PR base | `dev` | The base branch of new pull requests. Set it to `main` if your repos have no `dev` branch. |
| Claude path | `claude` | The CLI to run. Give the full path if the app cannot find `claude` on `PATH`. |

> [!NOTE]
> An app that starts from the desktop does not always see your shell `PATH`. If the app cannot find `claude`, set **Claude path** to the full path, for example `~/.local/bin/claude`. On Windows, use the native Claude Code installer, because the app looks for `claude.exe`.

## Build from source

ICM Epic is a [Tauri 2](https://tauri.app) app: a Rust core and a plain HTML, CSS and JS frontend with Vite. It has no UI framework.

1. Install Rust (stable), Node.js 20 or later, and the [Tauri system packages](https://tauri.app/start/prerequisites/) for your system.
2. Install the JS packages.

   ```sh
   npm install
   ```

3. Run the app in development mode.

   ```sh
   npm run tauri dev
   ```

4. Build the installers for your system.

   ```sh
   npm run tauri build
   ```

   The installers are in `target/release/bundle/`.

5. On Arch Linux, you can build a native package instead.

   ```sh
   cd packaging/arch && makepkg -si
   ```

To try the UI without Tauri, run `npm run dev` and open `http://localhost:1420`. In a normal browser, the app uses sample data in memory.

### Tests

```sh
npm test                                   # frontend tests (Vitest + jsdom)
cargo test --workspace                     # all Rust crates and the Tauri crate
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The Rust tests use temp folders, temp git repos and fake `gh` and `claude` scripts. They never touch your real `~/ICM`, `~/.icm`, `~/.gitconfig` or GitHub.

### Folder layout

```
crates/core       types, errors, config, file tools, epics
crates/timeline   milestones, notes, events, main.html
crates/files      uploads and deliverables
crates/repos      the repo arena and epic links
crates/gitops     worktrees, branches, push, PRs, repo status
crates/agent      Calm sessions (stream-json) and the PTY terminal
crates/sync       the workspace git repo and GitHub sync
src-tauri/        the Tauri app: state, events, thin commands, file watcher
src/              the frontend: styles.css and js/ (views, ui, mock, app.js)
tests/            frontend tests
docs/             SPEC.md, PLAN.md, API.md (command contract), ARCH.md
packaging/arch/   PKGBUILD
```

`docs/API.md` is the contract between the frontend and the Rust core. `docs/ARCH.md` explains the crates and the frontend modules.

## Build your own

The idea is free to use. Fork the project, change it or build your own tool on the same ideas: plain files, the official CLI, one approval before each push. Read [CONTRIBUTING.md](CONTRIBUTING.md) to send a change back.

## License

[MIT](LICENSE).
