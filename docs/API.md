# ICM Epic: command and event contract

This file is the contract between the frontend (`src/js/api.js`) and the Rust core (`src-tauri/src/cmd/*.rs`). The in-memory mock backend (`src/js/mock/`) implements the same contract, so the UI also runs in a normal browser.

`tests/contract.test.js` reads the command table below. It checks that every command is in the mock backend and in `generate_handler!` in `src-tauri/src/lib.rs`. If you add a command, add a row here first.

## Rules

- Command names are `snake_case`. Argument names are `camelCase`, because Tauri converts Rust `snake_case` parameters to `camelCase` (`term_id` becomes `termId`).
- A failed command rejects with a `String` (the `Display` text of `icm_core::Error`). The stubs reject with `not implemented: <fn>`.
- Every command that writes to disk also sends `workspace://changed` with the epic id. The file watcher sends it too, so the UI must debounce it.
- Every agent command that changes a session sends `agent://update`.
- Dates are `YYYY-MM-DD` strings in local time. Sizes are bytes.
- All paths come from the config. `ICM_HOME` overrides the app home (`~/.icm`). `ICM_ROOT` overrides the workspace root (`~/ICM`).
- The commands `open_*` and `reveal_file` open things with `tauri-plugin-opener` on the Rust side. The crate function only returns the checked path or URL.

## Commands

The `Crate function` column names the domain function that the thin wrapper calls. `ctx` is `icm_core::Ctx` (config + event sink). `agent` and `term` are the runtimes in `AppState`.

| Command | Args | Returns | Crate function | Slice |
|---|---|---|---|---|
| `get_config` | | `Config` | `AppState.config` | 0 |
| `set_config` | `config: Config` | `Config` | `src-tauri/src/cmd/config.rs::save_config` + `Config::save` (restarts the watcher when `root` changes) | 0 |
| `open_releases` | | `null` | opener: the GitHub Releases page, for an update that cannot install itself | 8 |
| `open_url` | `url` | `null` | opener: a web source of a reply. Only `http` and `https`, one line, 2048 characters or less | 9 |
| `list_epics` | | `EpicSummary[]` | `icm_core::epics::list_epics` + `agent.counts` | 1 |
| `get_epic` | `id` | `Epic` | `icm_core::epics::get_epic` + `icm_files::list_files` + `icm_gitops::epic_repo_status` + `agent.list_sessions` | 1 |
| `create_epic` | `name, end: string\|null, repos: string[]` | `Epic` | `icm_core::epics::create_epic` + `icm_timeline::render_main_html` | 1 |
| `set_epic_status` | `id, status: "active"\|"paused"\|"done"` | `Epic` | `icm_core::epics::set_epic_status` | 1 |
| `open_epic_folder` | `id` | `null` | `icm_core::epics::epic_folder` + opener | 1 |
| `add_milestone` | `epic, title, date, planned: bool` | `Event` | `icm_timeline::add_milestone` | 2 |
| `complete_milestone` | `epic, title` | `Event` | `icm_timeline::complete_milestone` | 2 |
| `add_note` | `epic, text` | `string[]` (all notes) | `icm_timeline::add_note` | 2 |
| `remove_note` | `epic, index` | `string[]` (all notes) | `icm_timeline::remove_note` | 2 |
| `delete_event` | `epic, index, event: Event` | `Event` (the deleted one) | `icm_timeline::delete_event` | 9 |
| `restore_event` | `epic, index, event: Event` | `Event` | `icm_timeline::restore_event` (Undo after a delete) | 9 |
| `add_task` | `epic, text` | `Task[]` (all tasks) | `icm_timeline::add_task` | 9 |
| `set_task` | `epic, index, done: bool` | `Task[]` | `icm_timeline::set_task` | 9 |
| `remove_task` | `epic, index` | `Task[]` | `icm_timeline::remove_task` | 9 |
| `open_main_html` | `epic` | `string` (path) | `icm_timeline::render_main_html` + opener | 2 |
| `upload_files` | `epic, paths: string[]` | `Upload[]` | `icm_files::upload_files` | 3 |
| `paste_image` | `epic, ext: "png"\|"jpg"\|"gif"\|"webp", data` (base64) | `Upload` | `icm_files::paste_image` (an image pasted in the composer, 20 MB or less) | 3 |
| `make_deliverable` | `epic, name, purpose` | `FileEntry` | `icm_files::make_deliverable` | 3 |
| `set_purpose` | `epic, name, purpose` | `FileEntry` | `icm_files::set_purpose` | 3 |
| `remove_file` | `epic, kind: "deliverable"\|"upload", name` | `null` | `icm_files::remove_file` | 3 |
| `open_file` | `epic, kind, name` | `null` | `icm_files::file_path` + opener | 3 |
| `read_file` | `epic, kind, name` | `FilePreview` | `icm_files::read_file` (the in-app viewer) | 3 |
| `reveal_file` | `epic, kind, name` | `null` | `icm_files::file_path` + opener reveal | 3 |
| `list_repos` | | `RepoRef[]` | `icm_repos::list_repos` | 4 |
| `add_repo` | `path, role` | `RepoRef` | `icm_repos::add_repo` | 4 |
| `remove_repo` | `id` | `null` | `icm_repos::remove_repo` | 4 |
| `link_repos` | `epic, ids: string[]` | `string[]` (epic repos) | `icm_repos::link_repos` | 4 |
| `unlink_repo` | `epic, id` | `string[]` (epic repos) | `icm_repos::unlink_repo` | 4 |
| `epic_repo_status` | `epic` | `{[repo]: PrInfo}` | `icm_gitops::epic_repo_status` | 4 |
| `push_session` | `epic, session` | `PushResult[]` | `icm_gitops::push_session` | 6 |
| `open_branch_on_github` | `epic, repo` | `null` | `icm_gitops::branch_url` + opener | 6 |
| `list_sessions` | `epic` | `Session[]` | `agent.list_sessions` | 5 |
| `create_session` | `epic` | `Session` | `agent.create_session` | 5 |
| `rename_session` | `epic, session, name` | `Session` | `agent.rename_session` | 5 |
| `delete_session` | `epic, session` | `null` | `agent.delete_session` | 5 |
| `send_message` | `epic, session, text, model?, mode?, allow?` | `Session` | `agent.send_with` | 5, 9 |
| `stop_session` | `epic, session` | `Session` | `agent.stop_session` | 5 |
| `set_session_mode` | `epic, session, mode: "calm"\|"term"` | `Session` | `agent.set_session_mode` | 5 |
| `answer_ask` | `epic, session, approve: bool` | `Session` | `agent.answer_ask` | 6 |
| `term_open` | `epic, session, cols, rows` | `string` (termId) | `term.open` | 7 |
| `term_write` | `termId, data: string` | `null` | `term.write` | 7 |
| `term_resize` | `termId, cols, rows` | `null` | `term.resize` | 7 |
| `term_close` | `termId` | `null` | `term.close` | 7 |
| `sync_status` | | `SyncStatus` | `icm_sync::sync_status` | 8 |
| `sync_now` | | `SyncStatus` | `icm_sync::sync_now` | 8 |
| `connect_github` | `private: bool` | `SyncStatus` | `icm_sync::connect_github` | 8 |

### Command notes

- `create_epic` makes `epics/<slug>/` with `AGENTS.md`, `CLAUDE.md` (`@AGENTS.md`), `epic.yaml`, `history.jsonl`, `notes.md`, `deliverables/`, `deliverables.yaml`, `uploads/`, `.icm/sessions.json` (`[]`), and the Claude Code commands `.claude/commands/milestone.md` and `.claude/commands/deliverable.md`. `main.html` is added when `icm_timeline::render_main_html` works. The folder is built under a hidden name and renamed into place. The slug is lowercase `[a-z0-9]` parts joined by `-` (at most 60 characters, `epic` when empty), so it cannot leave `epics/`; when it is taken, `-2`, `-3`, ... is added until it is free. The name is trimmed (inner whitespace becomes one space, at most 200 characters). `history.jsonl` starts with `{d: start, k: "ms", t: "Epic started", s: "Started"}` and a planned `{d: end, k: "ms", t: "Target date", s: "Planned", plan: true}`; `epic.yaml` lists the same two milestones. `end: null` means 45 days from today; a bad date or an end before the start fails with `invalid input`. Repo ids are checked with `valid_id` and repeats are dropped.
- `add_milestone` trims the title (inner whitespace becomes one space, 1 to 200 characters), checks `date` is a real `YYYY-MM-DD`, appends `{d,k:"ms",t,s:"Planned"|"Done",plan?}` to `history.jsonl` and the same milestone to `epic.yaml` (sorted by date), then renders `main.html`. A bad title or date fails with `invalid input`. `complete_milestone` finds the first planned milestone with this title and makes it `{d: today, s: "Done"}` in both files; none found fails with `not found: planned milestone <title>`. It rewrites `history.jsonl`, so lines that do not parse are dropped. `delete_event` deletes `events[index]` when it equals `event`, else the first equal event (`not found: event <t>` when none); a milestone also leaves `epic.yaml`. `restore_event` puts an event back at `index` and keeps the list in date order, so it keeps its place among the events of its date. Tasks are `- [ ] text` and `- [x] text` lines in `tasks.md`: `add_task` cleans the text like a title, `set_task` checks or unchecks one, and `remove_task` removes one (`invalid input: task <i>` when out of range). Other lines of `tasks.md` stay. `add_note` joins inner whitespace and appends a `- ` line to `notes.md`; `remove_note` removes by 0 based index (`invalid input` when out of range). Both return all notes and keep other lines of `notes.md`.
- `main.html` (minijinja template embedded in `icm-timeline`) is one offline file with light/dark tokens: header, progress, milestones, the vertical timeline with Start, Today and Target, and notes. All text is HTML escaped. It is rewritten after every change to `epic.yaml`, `history.jsonl` or `notes.md` made through `icm-timeline`; a render error never undoes the change. `open_main_html` renders again, opens the file and returns its path.
- `list_epics` sorts active, then paused, then done; newest start first. A folder without a readable `epic.yaml` is skipped. `next` is the first planned `ms` event by date. Session counts come from `.icm/sessions.json` until the agent runtime gives them.
- `get_epic` reads every file again (no cache), so edits from Claude or a terminal show at once. Bad lines in `history.jsonl` are skipped. `prs` comes from `icm_gitops::epic_repo_status`: one entry for every linked repo (`s: "none"` when there is no PR). A part that fails (files, repo status, sessions) stays empty and does not fail the call.
- `set_config` ignores `home` (it cannot change at run time), checks `theme`, trims `branchTemplate`, `prBase`, `claudeBin`, `gitBin` and `ghBin` and rejects an empty one with `invalid input: <field> is empty`, expands `~` in `root` and rejects an empty or relative root. It writes `<home>/config.json` atomically and sends `workspace://changed {epic: null}`.
- `set_epic_status` with `done` keeps the folder. There is no delete command.
- `upload_files` copies (it does not move) the files into `uploads/`. A name that is taken (in `uploads/` or `deliverables/`) gets ` (2)` before the extension. It adds one `file` event: the file name, or `N files uploaded`, with `s: "Uploaded"`. The call is all or nothing: an empty list (`invalid input: no files`), a folder, a symlink, a missing path (`not found`) or a dotfile name fails the whole call and copies nothing.
- `make_deliverable` moves `uploads/<name>` to `deliverables/<name>`, writes the purpose in `deliverables.yaml` and adds a `file` event with `s: "Deliverable"`. An empty purpose is allowed (it is not stored). The UI then asks for it. It fails with `already exists: <name>` when `deliverables/<name>` exists. `set_purpose` works only on deliverables; an empty text clears the purpose. Every file name is checked: `..`, a separator, NUL, an absolute path or a leading dot fails with `invalid input: bad file name`.
- `add_repo` takes the real absolute path. It runs `git rev-parse --show-toplevel` and stores the canonical top-level folder, so a subfolder resolves to the repo root. It fails with `invalid input: not a git repo`, `invalid input: not a folder: <path>`, `invalid input: bad repo folder name`, or `already exists: <id>` (same id, or the same path under another id). The id is the folder name. An empty role becomes `Repo`. `<home>/repos.json` holds only `{id, path, role}`; `st` is computed on each `list_repos` from `git status --porcelain`. `remove_repo` leaves the folder on disk and does not unlink the repo from epics.
- `link_repos` checks every id against the arena before it writes (`not found: repo <id>`), skips repos that are already linked, and adds a `ms` event: `Repo linked` or `N repos linked`, with `s` the ids joined by `, `. Linking only repos that are already linked changes nothing and adds no event.
- `epic_repo_status` and `push_session` (`icm-gitops`): worktrees are `<home>/worktrees/<epic>/<session>/<repo>`, made with `git worktree add --no-track -b <branch>` from `prBase` (a local branch first, then `origin/<prBase>`, else the default branch). `push_session` skips a branch with no commits beyond its base, pushes with `git push -u origin <branch>` only when needed, reuses an open PR and opens a new one when the old one is merged or closed. A missing `gh` gives `s: "none"` with the branch still pushed. When one repo fails, the others still finish and then the first error is returned; a second call is idempotent. `push_session` appends the single `pr` event (`PR #41 + PR #42 opened`, `s: "<session name> → <prBase>"`) only for PRs it just opened. `open_branch_on_github` accepts only an https GitHub URL.
- `send_message` takes the composer options. `model` is `opus`, `sonnet` or `haiku` (none: the CLI default). `mode` is `ask`, `edits` (the default), `plan` or `auto`, for `--permission-mode default`, `acceptEdits`, `plan` or `auto`. In `auto`, Claude does the whole task on its own: the CLI approves safe tool calls and blocks risky ones, and `git push` and `gh pr create` stay blocked. `allow` is a list of `--allowedTools` rules that the user allowed on a `denied` card, for this run only (the UI also keeps the rules of "Allow in this session" and sends them with each run). A raw `Bash(<script>)` rule from an old card becomes one prefix rule for each command in it, like `Bash(git status:*)`. A bad value is `invalid input`.
- `send_message` on a busy session sets `queue` and returns. A pending `ask` gets `done: "no"`. The first message renames a session that is still called `New session` to the first 3 words of the text.
- `stop_session` sets `state: "idle"`, clears `run` and `queue` and adds `{w:"a", t:"Stopped. Nothing was pushed.", steps:[], files:[], time:""}`.
- At the end of a run the core adds the `a` message, then an `ask` message when there are commits to push, and sets `state` to `needs` (ask) or `done`. It adds a `ses` event (`t`: session name, `s: "Agent session"`).
- `answer_ask` with `approve: true` runs `push_session` (which adds the one `pr` event: `PR #143 + PR #88 opened`, `s: "<session name> → <prBase>"`), fills the PR numbers in the `ask` message (`prs[i][1]`), sets `done: "ok"` and updates `prs` of the epic. The agent adds no `pr` event of its own. With `approve: false` it sets `done: "no"` and pushes nothing. In both cases the state becomes `done`.
- Agent runs (`icm-agent`): each turn runs `<claudeBin> -p <text> --output-format stream-json --verbose --include-partial-messages --append-system-prompt <reply prompt: STE, under 1500 characters, Markdown> --permission-mode acceptEdits --session-id <uuid>|--resume <claudeId> --disallowedTools "Bash(git push:*)" "Bash(gh pr create:*)" --add-dir <worktree>...` in the epic folder, one process per session. The `--add-dir` paths come from `icm_gitops::ensure_worktrees`; when it fails the run goes on without them. Each tool call is a step (`Read` eye, `Edit`/`Write` edit, `Bash` term, `Grep`/`Glob` search, other tools dot); `Edit`/`Write` also give a file entry with rough line counts. `run.steps` is saved and `agent://update` is sent after each new step. The reply text streams into `run.text`: it is saved at most every 80 ms and at the end of each text block; `run` is `{steps: []}` before the first step. A `busy` session with no live process (the app was closed during a run) is reset to `idle` when it is read. A failed first turn clears `claudeId`; a resume that the CLI does not know is retried with `--session-id`. When the CLI fails without a result, the reply is `Claude failed: <stderr tail>` and the state is `idle`. The `ses` event is added only for a successful run, before the new state is saved.
- `stop_session` on a session that is neither running nor waiting for approval changes nothing. `answer_ask` fails with `invalid input` when no card is open, and a failed push leaves the card open (state `needs`). The `pr` event is added by `icm_gitops::push_session`, not by the agent.
- `term_open` runs `<claudeBin> --resume <claudeId>` (or `--session-id <new uuid>` when the session has none) in a PTY, in the epic folder, with the same `--add-dir`, `--disallowedTools` and prompt arguments. A new id is saved in `claudeId` when the user first presses Enter, so a terminal that was never used leaves no id. `term_close` of an id that is gone is not an error; `term_write` and `term_resize` of one fail with `not found`. The PTY is killed when it is closed or when the app ends.
- `term_write.data` is UTF-8 text from xterm.js. `term://data.data` is base64 bytes from the PTY.
- Sync (`icm-sync`): `sync_status` only reads; it never makes the repo. `dirty` is the number of changed files (`git status --porcelain --untracked-files=all`). `enabled` is true when the root is a git repo with an `origin` remote. `remote` is shown without scheme, user, token or `.git` (`github.com/you/icm`). `ahead`/`behind` are counted against the upstream (or `origin/<branch>`), and a branch that was never pushed counts all its unpushed commits as `ahead`. `behind` uses the last fetch.
- `sync_now` fails with `not found` when the root is missing. On first use it runs `git init -b main` in the root (an existing repo keeps its branch). It adds the missing lines `.icm/`, `.*.tmp-*`, `/epics/.*/` and `.DS_Store` to `.gitignore` (other lines stay), runs `git add -A` and commits with `Sync <N> file(s)[: <epic>, <epic>, <epic> +N]`. When no git user name or email is set, the commit uses `ICM Epic <icm-epic@localhost>` for that command only. Without `origin` it stops there (a local commit; `last` is not set). With `origin` it runs `git fetch origin`, fast-forwards when it is only behind, rebases local commits on the remote when both sides moved, and pushes with `git push -u origin HEAD:refs/heads/<branch>`. A rebase conflict runs `git rebase --abort`, keeps the local commit and fails with `sync conflict: ...`. A failed push keeps the local commit. A successful exchange writes `last` (RFC 3339, local time) to `<home>/sync.json` for this root.
- `connect_github` runs only when the user clicks **Connect GitHub** in Settings. It fails with `already exists: remote origin` when `origin` is set (and runs nothing). Else it makes the repo and commits like `sync_now`, then runs `<ghBin> repo create <name> --private|--public --source <root> --remote origin --push`, where `<name>` is the slug of the root folder name (`~/ICM` gives `icm`). A `gh` error is returned as it is; the local commit stays. It uses the user's own `gh` login; the app stores no GitHub token.
- Native notifications: when a session goes from `busy` to `needs` or `done` and the app window has no focus, the frontend sends `<session> needs you` / `<epic>: approve or deny the push`, or `<session> finished` / `<epic>`, with `tauri-plugin-notification` (`src/js/ui/notify.js`). The in-app toast shows as well when the user is not looking at that session.

## Events

| Event | Payload | When |
|---|---|---|
| `workspace://changed` | `{epic: string\|null}` | A file in the workspace root changed (from the app, from Claude or from a terminal). `epic` is null for changes outside one epic, and for arena or config changes. The watcher (`src-tauri/src/watch.rs`) debounces for 250 ms and sends one event per epic; it ignores `.git/`, atomic temp files (`.<name>.tmp-*`), hidden epic folders and `<epic>/.icm/` (sessions send `agent://update`). |
| `agent://update` | `{epic, session}` | A session changed: state, a step, a message, or its name. The UI calls `list_sessions`. |
| `term://data` | `{termId, data}` | PTY output, base64. |
| `term://exit` | `{termId}` | The PTY process ended. |

## Types

The field names are short. They are the same names as in the UI mockup, so the views read the objects as they are.

```ts
type Config = {
  root: string;            // workspace root, ~/ICM or ICM_ROOT
  home: string;            // app home, ~/.icm or ICM_HOME (read only, not saved)
  branchTemplate: string;  // "feature/{epic}"; placeholders {epic}, {session}
  prBase: string;          // base branch of new PRs, "dev"
  claudeBin: string;       // "claude"
  gitBin: string;          // "git"
  ghBin: string;           // "gh"
  theme: "light" | "dark" | "system";  // "system"; set_config rejects other values
};

type EpicStatus = "active" | "paused" | "done";

type EpicSummary = {       // one home card
  id: string; name: string; status: EpicStatus;
  start: string; end: string;          // YYYY-MM-DD
  repos: string[];                     // arena repo ids
  next: { t: string; d: string } | null; // first planned ms event
  sessions: number; needs: number; busy: number;
};

type Event = {             // one line of history.jsonl
  d: string;               // date
  k: "ms" | "pr" | "file" | "ses" | "man";
  t: string;               // title
  s?: string;              // subtitle
  plan?: true;             // planned, not done yet
};

type FileEntry = { n: string; p: string; sz: number; d: string };  // deliverable: name, purpose
type Upload    = { n: string; sz: number; d: string };
// read_file: text up to 512 KB (cut: true when longer), an image up to 10 MB
// as a data: URL, or "other" with an empty body (binary, PDF, big image).
type FilePreview = { n: string; sz: number; kind: "text" | "image" | "other"; body: string; cut: boolean };

type PrInfo = {
  s: "none" | "open" | "merged" | "closed";
  n?: number;              // PR number
  a: number; d: number;    // lines added, deleted
  branch?: string; url?: string;
};

type Task = { t: string; done?: true };

type Epic = {
  id: string; name: string; status: EpicStatus; start: string; end: string;
  repos: string[];
  notes: string[];         // notes.md, one per "- " line
  tasks: Task[];           // tasks.md, one per "- [ ]" or "- [x]" line
  events: Event[];         // sorted by d
  files: FileEntry[];      // deliverables, newest first
  uploads: Upload[];       // newest first
  prs: { [repo: string]: PrInfo };
  sessions: Session[];
};

type RepoRef = {
  id: string;              // folder name
  path: string;            // real absolute path
  role: string;            // "Admin panel"
  st: string;              // "clean" | "N changes" | "missing"
};
// The UI adds a colour `c` to each repo by its index in list_repos.

type Step = [icon: string, text: string];          // icon is an I() name: eye, edit, term, branch, file
type FileChange = [path: string, added: number, deleted: number];
type AskPr = [repo: string, prNumber: number | null, added: number, deleted: number];

type Todo = { t: string; s: "pending" | "in_progress" | "completed" };
type SubAgent = { id: string; t: string; kind: string; s: "running" | "completed" | "failed" };
// Cards come from the stream-json lines of the official CLI.
type Card =
  | { k: "think"; ms: number }              // thinking time; the CLI does not give the text
  | { k: "todos"; items: Todo[] }           // the last TodoWrite list
  | { k: "agents"; items: SubAgent[] }      // Agent / Task tool calls
  | { k: "plan"; t: string }                // ExitPlanMode, Markdown
  | { k: "ask"; q: string; opts: string[] } // AskUserQuestion; the UI sends an option as the next message
  | { k: "web"; items: string[] }           // WebSearch queries and WebFetch URLs
  | { k: "bg"; t: string }                  // a Bash command with run_in_background
  | { k: "denied"; tools: string[]; cmds?: string[] }  // permission_denials as short --allowedTools rules (Bash(git status:*)), and the raw calls
  | { k: "compact" }                        // compact_boundary
  | { k: "limit"; at: number };             // usage limit; reset time in Unix seconds, or 0

type Message =
  | { w: "u"; t: string }
  | { w: "a"; t: string; steps: Step[]; files: FileChange[]; time: string; cards?: Card[] }   // t is Markdown; time "1m 48s"
  | { w: "ask"; t: string; prs: AskPr[]; done?: "ok" | "no" };

type Session = {
  id: string; name: string;
  state: "idle" | "busy" | "needs" | "done";
  mode: "calm" | "term";
  msgs: Message[];
  run?: { steps: Step[]; n?: number; text?: string; think?: true; cards?: Card[] };  // live steps of a busy session; n = planned step count; text = the reply so far (Markdown); think while Claude thinks; cards = live todos and agents
  queue?: string;                       // follow-up that runs after this run
  claudeId?: string;                    // claude CLI session id for --resume
  ctx?: { used: number; max: number };  // context tokens after the last run
};

type PushResult = { repo: string; branch: string; s: PrInfo["s"]; n?: number; url?: string };

type SyncStatus = {
  enabled: boolean;        // root is a git repo with an `origin` remote
  remote?: string;
  dirty: number; ahead: number; behind: number;
  last?: string;           // RFC 3339 time of the last sync
};
```

## Client-only state

These values are not in the contract. The frontend keeps them in `localStorage` or in memory:

- `icm-theme`: `light`, `dark` or `system`, for the first paint. A theme change is also saved in `Config.theme` with `set_config`; in Tauri the saved `Config.theme` wins at start.
- `icm-last`: the id of the last open epic. The app reopens it at start.
- The draft text of each session composer.
- The colour of each repo (by index in `list_repos`).
