# ICM Epic: architecture

ICM Epic is a Tauri 2 app. A Rust core reads and writes plain files in the workspace root. A vanilla JS frontend (Vite, no framework) shows them. The contract between the two is `docs/API.md`.

## Crates

| Crate | Folder | Owns |
|---|---|---|
| `icm-core` | `crates/core` | Shared serde types (`Epic`, `EpicSummary`, `Event`, `FileEntry`, `Upload`, `FilePreview`, `RepoRef`, `PrInfo`, `Session`, `Message`, `Config`, `SyncStatus`), `Error`, `Ctx`, `AppEvent`, `EventSink`, id and file-name checks, config load and save (`ICM_HOME`, `ICM_ROOT`). |
| `icm-timeline` | `crates/timeline` | Milestones, notes, events and `main.html`, built on `icm_core::workspace`. Slice 2. Its old `list_epics`, `get_epic`, `create_epic`, `set_epic_status` and `watch` stubs are replaced by `icm_core::epics` and `src-tauri/src/watch.rs`. |
| `icm-files` | `crates/files` | `uploads/`, `deliverables/`, `deliverables.yaml`. Slice 3. |
| `icm-repos` | `crates/repos` | The repo arena (`<home>/repos.json`) and the `repos` list of an epic. Slice 4. |
| `icm-gitops` | `crates/gitops` | Worktrees (`<home>/worktrees/<epic>/<session>/<repo>`), branch names, diff sizes, `git push`, `gh pr create`, and `pending_push` (a Rust-only function the agent calls at the end of a run; no Tauri command). It reads repo paths from `<home>/repos.json` itself (an array of `{id, path, ...}`). Slices 4 and 6. |
| `icm-agent` | `crates/agent` | `AgentRuntime` (claude CLI with stream-json, `.icm/sessions.json`) and `TermRuntime` (PTY for the interactive CLI). Slices 5 and 7. |
| `icm-sync` | `crates/sync` | The workspace root as a git repo (`git init -b main`, `.gitignore` for runtime files), `sync_status`, `sync_now` (commit, fetch, fast-forward or rebase, push) and `connect_github` (`gh repo create`). The last sync time is in `<home>/sync.json`. Slice 8. |
| `icm-epic` | `src-tauri` | The Tauri shell: `AppState`, the event sink, the thin command wrappers, and the workspace file watcher (`watch.rs`, notify, 250 ms debounce). No domain logic. |

Rules:

- Domain crates never depend on `tauri`. They take a `&Ctx` (the config and the event sink) and return `icm_core::Result<T>`.
- A domain crate can depend on `icm-core` and on lower crates: `icm-files`, `icm-repos` and `icm-gitops` can use `icm-timeline` (to add events or set the repo list). `icm-gitops` can use `icm-repos` (arena paths). `icm-agent` can use `icm-gitops` (worktrees, push). Add the dependency to the crate's `Cargo.toml` when you first use it. No cycles.
- All paths come from `Ctx`: `ctx.epics_dir()`, `ctx.epic_dir(id)` (checks the id), `ctx.worktrees_dir()`, `ctx.config.home`. Check every file name from the UI with `icm_core::valid_file_name`.
- Tests use `tempfile` folders and a `Config` built with `Config::defaults(home, root)`. They never touch the real `~/ICM` or `~/.icm`.
- External tools (`git`, `gh`, `claude`) come from `config.git_bin`, `config.gh_bin` and `config.claude_bin`, so tests can use fake scripts. The app runs only the official `claude` CLI and never reads `~/.claude`.
- Team rules (branch names, PR base) are config (`branchTemplate`, `prBase`), not code.

## File ownership

Slice 0 owns everything that is not a crate's internals. A slice agent owns the files of its crate (`crates/<name>/**`), its command file (`src-tauri/src/cmd/<domain>.rs`) and the mock file of its domain (`src/js/mock/<domain>.js`). Shared files are `docs/API.md`, `crates/core/**`, `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src/js/app.js`, `src/js/store.js` and `src/styles.css`. Change a shared file only with a small additive edit, and report it.

## Event sink pattern

```rust
// icm-core
pub type EventSink = Arc<dyn Fn(AppEvent) + Send + Sync>;
pub struct Ctx { pub config: Config, pub sink: EventSink }
ctx.emit(AppEvent::WorkspaceChanged { epic: Some(id.into()) });

// src-tauri/src/events.rs: the real sink
tauri_sink(app.handle().clone())   // app.emit(ev.name(), ev.payload())

// tests: a sink that collects
let got: Arc<Mutex<Vec<AppEvent>>> = Arc::default();
let g = got.clone();
let sink: EventSink = Arc::new(move |e| g.lock().unwrap().push(e));
```

`AppEvent::name()` gives the event name and `AppEvent::payload()` the JSON payload from `docs/API.md`. `TermData` bytes go out as base64.

## How a slice adds or fills a command

1. Write the failing test in the crate (`crates/<name>/tests/*.rs` or a `#[cfg(test)]` module) with a temp dir.
2. Replace the `Err(Error::NotImplemented(..))` stub with the real code. Keep the signature. If the signature must change, change `docs/API.md` first and report it.
3. The wrapper in `src-tauri/src/cmd/<domain>.rs` stays thin: get `state.ctx()`, call the crate function, `map_err(err)`. Use `#[tauri::command(async)]`, so git and gh calls do not block the UI thread.
4. A new command needs a row in `docs/API.md`, a wrapper, an entry in `generate_handler!` in `src-tauri/src/lib.rs`, and a handler in `src/js/mock/<domain>.js`. `tests/contract.test.js` fails until all four agree.
5. Run `cargo test -p <crate>`, `cargo test --workspace` and `npm test`.

## Frontend module map

```
index.html              app shell, dialogs, menu, toasts (from the mockup)
src/styles.css          the mockup's design system, verbatim, plus a short "app additions" block
src/js/main.js          entry: bundled fonts (@fontsource), styles, start()
src/js/app.js           bar, router (go), actions (act), shortcuts, live updates, drag and drop, theme, last epic, deep link
src/js/api.js           call(cmd, args) and on(event, cb): Tauri invoke/listen, or the mock
src/js/store.js         UI state S, cached data, drafts, localStorage, repo colours
src/js/util.js          pure helpers: esc, fmt, plural, prog, kb, dates
src/js/icons.js         the Lucide-style path map P and I(name)
src/js/ui/              toast, menu, palette (palList is pure), dialogs (Promise based, incl. Settings)
src/js/ui/notify.js     native notifications: only in Tauri, only when the window has no focus
src/js/views/           pure HTML from data: home, overview, repos, files, arena, agent, parts, settings
src/js/views/term.js    xterm.js over term_open / term://data
src/js/mock/            in-memory backend, one file per domain, seeded with the mockup data
```

Views take data and return HTML strings. They never call the API. `app.js` calls the API, updates `store.data`, and renders. Files and arena views export `onDrop(paths, {call, ...})` for the drag and drop dispatcher.

Live updates: `workspace://changed` reloads the epic list, and the open epic when it changed (debounced, because the watcher and the commands both send it). `agent://update` reloads the sessions of that epic. When a session goes from `busy` to `needs` or `done` and the user is not looking at it, the app shows a toast. In Tauri, when the window has no focus, it also sends a native notification.

Drag and drop: in Tauri, `getCurrentWebview().onDragDropEvent` gives real paths, and the dispatcher passes them to the active view (`files` tab: `upload_files`; arena: `add_repo`). HTML5 drops are off when the Tauri handler is on. In a browser, the HTML5 drop on the zone gives only file names.

## Mock backend

`createMock({demo, data, now, stepMs})` in `src/js/mock/index.js` builds a backend over a copy of the sample data. `call` returns `structuredClone` copies, as IPC does, and rejects with a string. `on` returns an unlisten function. The mock runs the mockup's simulated agent run with timers (steps, the reply, the approval card, the `ses` and `pr` events). With `demo: true` (the browser default) the "Report export" run starts at load, as in the mockup. Tests make their own mock with `setMock(createMock({stepMs: 5}))`.

## Checks

```
npm test                  # Vitest + jsdom
npm run coverage          # coverage of src/js
npm run build             # Vite build to dist/
cargo test --workspace    # all crates and the Tauri crate
cargo clippy --workspace --all-targets
```

`npm run tauri dev` opens the app window. `npx tauri build --bundles appimage,deb` makes the packages (slice 9); `packaging/arch/PKGBUILD` builds an Arch package from the source.
