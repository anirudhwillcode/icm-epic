//! Epics on disk: create the folder layout, list, read and set the status.
//!
//! `<root>/epics/<slug>/` is the whole truth of an epic. The functions here
//! read it as it is, so edits from Claude or a terminal show up at once.
use crate::workspace::{self as ws, EpicYaml, Milestone};
use crate::{AppEvent, Ctx, Epic, EpicStatus, EpicSummary, Error, Event, EventKind, NextMilestone, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Days from start to the default target date.
pub const DEFAULT_DAYS: i64 = 45;
/// The longest epic name.
pub const NAME_MAX: usize = 200;

/* ===================== templates ===================== */

/// `AGENTS.md`: it teaches Claude what this folder is and how to change it.
pub fn agents_md(name: &str) -> String {
    AGENTS_TEMPLATE.replace("{name}", name)
}

const AGENTS_TEMPLATE: &str = r#"# {name}

This folder is an ICM epic workspace. It holds no code. It holds the plan,
the history, the notes, the inputs and the finished outputs of one epic.
The ICM Epic app shows these files; you and the user change them.

## Files

| File | What it is | Who edits it |
|---|---|---|
| `AGENTS.md` | This guide. | Nobody. |
| `CLAUDE.md` | One line, `@AGENTS.md`. | Nobody. |
| `epic.yaml` | Name, status, start, end, linked repos, milestones. | You, for milestones. |
| `history.jsonl` | The timeline. One JSON event per line. | You append; never rewrite old lines. |
| `notes.md` | Short facts and decisions. One note per `- ` line. | You and the user. |
| `tasks.md` | The to-do list of the epic. One `- [ ] task` line each; `- [x]` is done. | You and the user. |
| `uploads/` | Inputs the user dropped in the app. | Read only. Do not edit or delete. |
| `deliverables/` | Finished outputs of the epic. | You add files here. |
| `deliverables.yaml` | One line per deliverable: `<file name>: <purpose>`. | You. |
| `main.html` | A page made from `epic.yaml` and `history.jsonl`. | The app. Do not edit. |
| `.icm/` | App state (agent sessions). | The app. Do not edit. |
| `.claude/commands/` | The `/milestone` and `/deliverable` commands. | Nobody. |

## Formats

`epic.yaml`:

```yaml
name: My epic
status: active          # active | paused | done
start: 2026-01-05       # YYYY-MM-DD
end: 2026-02-19
repos:                  # repo ids from the app's repo arena
  - my-repo
milestones:
  - t: Design approved  # title
    d: 2026-01-12       # date, YYYY-MM-DD
    s: Done             # short subtitle
  - t: Go live
    d: 2026-02-19
    s: Planned
    plan: true          # planned, not reached yet
```

`history.jsonl`, one event per line, no line breaks inside an event:

```json
{"d":"2026-01-12","k":"ms","t":"Design approved","s":"Done"}
```

- `d`: date, `YYYY-MM-DD`.
- `k`: kind. `ms` milestone, `pr` pull request, `file` file, `ses` agent session, `man` manual work.
- `t`: title, a few words. `s`: subtitle, optional.
- `plan`: `true` only for a planned event that is not reached yet. Leave it out otherwise.

## How to

**Add a milestone** (or run `/milestone <title> [YYYY-MM-DD] [planned]`):

1. Add `- t: <title>` with `d`, `s` (and `plan: true` when it is planned) under `milestones:` in `epic.yaml`.
2. Append one line to `history.jsonl`: `{"d":"<date>","k":"ms","t":"<title>","s":"<subtitle>"}`. Add `"plan":true` when it is planned.

Do both steps. The app reads the timeline from `history.jsonl`.

**Reach a planned milestone:** in `epic.yaml` remove `plan: true` and set `d` to today and `s: Done`.
Then append a new `ms` line with today's date and `"s":"Done"` to `history.jsonl`.

**Add a note:** append one line `- <note>` to `notes.md`. One fact per note, one line.

**Add a task:** append one line `- [ ] <task>` to `tasks.md`. To mark it done, change `[ ]` to `[x]`. Do not add a date.

**Use an input:** read it from `uploads/`. Never edit, move or delete files in `uploads/`.

**Hand in an output** (or run `/deliverable <file> <purpose>`):

1. Put the finished file in `deliverables/`.
2. Add `<file name>: <purpose>` to `deliverables.yaml` (one short line).
3. Append `{"d":"<today>","k":"file","t":"<file name>","s":"Deliverable"}` to `history.jsonl`.

## Code

- Code changes happen only in the repo worktrees that the app gives you with `--add-dir`. Never put code in this folder.
- Commit your work in each worktree with a clear message.
- Never run `git push`, and never open, merge or close pull requests. The app does that after the user approves.

## Replies

Keep replies short: 2-3 sentences that say what changed and what is next.
No long lists, no file dumps. The app shows your steps and the changed files.
"#;

/// `/milestone`: a Claude Code custom slash command.
pub const MILESTONE_CMD: &str = r#"---
description: Add a milestone to this epic (epic.yaml and history.jsonl)
argument-hint: <title> [YYYY-MM-DD] [planned]
---
Add a milestone to this ICM epic. Arguments: $ARGUMENTS

1. Get the title from the arguments. The date is the `YYYY-MM-DD` word, or today when there is none.
   The milestone is planned when the arguments say "planned" or the date is after today.
2. In `epic.yaml`, under `milestones:`, add:
   `- t: <title>`, `d: <date>`, `s: Planned` and `plan: true` when planned, else `s: Done`.
   Keep all other keys and lines as they are.
3. Append exactly one line to `history.jsonl`, with no line breaks inside it:
   `{"d":"<date>","k":"ms","t":"<title>","s":"Done"}`
   When planned: `{"d":"<date>","k":"ms","t":"<title>","s":"Planned","plan":true}`
   Never change the lines that are already there.
4. Reply in one sentence: the milestone and its date.
"#;

/// `/deliverable`: a Claude Code custom slash command.
pub const DELIVERABLE_CMD: &str = r#"---
description: Register a finished file as a deliverable of this epic
argument-hint: <file> <purpose>
---
Register a deliverable of this ICM epic. Arguments: $ARGUMENTS

1. The first argument is the file name. The rest is its purpose (one short line).
   When no purpose is given, write one from the file content.
2. Make sure the file is in `deliverables/`. If it is somewhere else in this folder, copy it there.
   Never move or edit files in `uploads/`.
3. In `deliverables.yaml`, add or replace the line `<file name>: <purpose>`. Quote the name when it has a `:`.
4. Append exactly one line to `history.jsonl`, with today's date:
   `{"d":"<YYYY-MM-DD>","k":"file","t":"<file name>","s":"Deliverable"}`
5. Reply in one sentence: the file and its purpose.
"#;

/* ===================== create ===================== */

fn clean_name(name: &str) -> Result<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(Error::Invalid("name".into()));
    }
    if n.chars().count() > NAME_MAX {
        return Err(Error::Invalid(format!("name is longer than {NAME_MAX} characters")));
    }
    Ok(n)
}

fn clean_repos(repos: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for r in repos {
        if !crate::valid_id(r) {
            return Err(Error::Invalid(format!("bad repo id: {r:?}")));
        }
        if !out.contains(r) {
            out.push(r.clone());
        }
    }
    Ok(out)
}

/// Makes `epics/<slug>/` with the full layout. `end` is `YYYY-MM-DD`;
/// None means 45 days from today.
pub fn create_epic(ctx: &Ctx, name: &str, end: Option<&str>, repos: &[String]) -> Result<Epic> {
    create_epic_on(ctx, name, end, repos, &ws::today())
}

/// `create_epic` with a given start date (tests).
pub fn create_epic_on(ctx: &Ctx, name: &str, end: Option<&str>, repos: &[String], today: &str) -> Result<Epic> {
    let name = clean_name(name)?;
    let repos = clean_repos(repos)?;
    let start = today.to_string();
    let end = match end.map(str::trim).filter(|e| !e.is_empty()) {
        Some(e) if !ws::valid_date(e) => return Err(Error::Invalid(format!("bad end date: {e:?}"))),
        Some(e) if e < start.as_str() => return Err(Error::Invalid("end is before start".into())),
        Some(e) => e.to_string(),
        None => ws::add_days(&start, DEFAULT_DAYS)?,
    };
    let events = vec![
        Event {
            d: start.clone(),
            k: EventKind::Ms,
            t: "Epic started".into(),
            s: "Started".into(),
            plan: false,
        },
        Event {
            d: end.clone(),
            k: EventKind::Ms,
            t: "Target date".into(),
            s: "Planned".into(),
            plan: true,
        },
    ];
    let yaml = EpicYaml {
        name: name.clone(),
        status: EpicStatus::Active,
        start,
        end,
        repos,
        milestones: events.iter().map(Milestone::from).collect(),
        extra: BTreeMap::new(),
    };

    let epics = ctx.epics_dir();
    fs::create_dir_all(&epics)?;
    let base = ws::slugify(&name);
    // Build the folder under a hidden name, then rename it into place, so the
    // watcher and the UI never see half an epic.
    let tmp = epics.join(format!(".new-{base}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    if let Err(e) = write_layout(&tmp, &yaml, &events) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let id = loop {
        let id = ws::unique_slug(&epics, &base);
        let dest = ctx.epic_dir(&id)?;
        if dest.exists() {
            continue;
        }
        match fs::rename(&tmp, &dest) {
            Ok(()) => break id,
            Err(_) if dest.exists() => continue,
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                return Err(e.into());
            }
        }
    };
    ctx.emit(AppEvent::WorkspaceChanged { epic: Some(id.clone()) });
    get_epic(ctx, &id)
}

fn write_layout(dir: &Path, y: &EpicYaml, events: &[Event]) -> Result<()> {
    fs::create_dir_all(dir.join(ws::DELIVERABLES))?;
    fs::create_dir_all(dir.join(ws::UPLOADS))?;
    let cmds = dir.join(ws::COMMANDS_DIR);
    ws::atomic_write(&dir.join(ws::AGENTS_MD), agents_md(&y.name).as_bytes())?;
    ws::atomic_write(&dir.join(ws::CLAUDE_MD), b"@AGENTS.md\n")?;
    ws::write_epic_yaml(dir, y)?;
    ws::write_history(dir, events)?;
    ws::atomic_write(&dir.join(ws::NOTES), b"# Notes\n\n")?;
    ws::atomic_write(&dir.join(ws::DELIVERABLES_YAML), b"{}\n")?;
    ws::atomic_write(&dir.join(ws::SESSIONS), b"[]\n")?;
    ws::atomic_write(&cmds.join("milestone.md"), MILESTONE_CMD.as_bytes())?;
    ws::atomic_write(&cmds.join("deliverable.md"), DELIVERABLE_CMD.as_bytes())?;
    Ok(())
}

/* ===================== read ===================== */

/// The checked folder of an existing epic (one with an `epic.yaml`).
pub fn epic_folder(ctx: &Ctx, id: &str) -> Result<PathBuf> {
    let d = ctx.epic_dir(id)?;
    if !d.join(ws::EPIC_YAML).is_file() {
        return Err(Error::NotFound(format!("epic {id}")));
    }
    Ok(d)
}

/// `epic.yaml` with display fallbacks: name from the id, start from today,
/// end 45 days after the start.
fn read_yaml(id: &str, dir: &Path) -> Result<EpicYaml> {
    let mut y = ws::read_epic_yaml(dir)?;
    if y.name.trim().is_empty() {
        y.name = id.to_string();
    }
    if !ws::valid_date(&y.start) {
        y.start = ws::today();
    }
    if !ws::valid_date(&y.end) {
        y.end = ws::add_days(&y.start, DEFAULT_DAYS)?;
    }
    Ok(y)
}

/// One epic from all its files. `prs` is empty here; icm-gitops fills it.
pub fn get_epic(ctx: &Ctx, id: &str) -> Result<Epic> {
    let dir = epic_folder(ctx, id)?;
    let y = read_yaml(id, &dir)?;
    let f = ws::list_epic_files(&dir)?;
    Ok(Epic {
        id: id.to_string(),
        name: y.name,
        status: y.status,
        start: y.start,
        end: y.end,
        repos: y.repos,
        notes: ws::read_notes(&dir)?,
        tasks: ws::read_tasks(&dir)?,
        events: ws::read_history(&dir)?,
        files: f.files,
        uploads: f.uploads,
        prs: BTreeMap::new(),
        sessions: ws::read_sessions(&dir).unwrap_or_default(),
    })
}

fn summary(id: &str, dir: &Path) -> Result<EpicSummary> {
    let y = read_yaml(id, dir)?;
    // The next milestone is the first one on or after today.
    let today = ws::today();
    let next = ws::read_history(dir)?
        .into_iter()
        .find(|e| e.k == EventKind::Ms && e.d >= today)
        .map(|e| NextMilestone { t: e.t, d: e.d });
    let c = ws::session_counts(&ws::read_sessions(dir).unwrap_or_default());
    Ok(EpicSummary {
        id: id.to_string(),
        name: y.name,
        status: y.status,
        start: y.start,
        end: y.end,
        repos: y.repos,
        next,
        sessions: c.total,
        needs: c.needs,
        busy: c.busy,
    })
}

fn status_rank(s: EpicStatus) -> u8 {
    match s {
        EpicStatus::Active => 0,
        EpicStatus::Paused => 1,
        EpicStatus::Done => 2,
    }
}

/// All epics under `<root>/epics`: active, then paused, then done; newest
/// start first. A folder without a readable `epic.yaml` is skipped.
pub fn list_epics(ctx: &Ctx) -> Result<Vec<EpicSummary>> {
    let rd = match fs::read_dir(ctx.epics_dir()) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut out: Vec<EpicSummary> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            if !crate::valid_id(&id) {
                return None;
            }
            summary(&id, &e.path()).ok()
        })
        .collect();
    out.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| b.start.cmp(&a.start))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}

/* ===================== write ===================== */

/// Sets the status in `epic.yaml`. `done` keeps the folder.
pub fn set_epic_status(ctx: &Ctx, id: &str, status: EpicStatus) -> Result<Epic> {
    let dir = epic_folder(ctx, id)?;
    let mut y = ws::read_epic_yaml(&dir)?;
    y.status = status;
    ws::write_epic_yaml(&dir, &y)?;
    ctx.emit(AppEvent::WorkspaceChanged {
        epic: Some(id.to_string()),
    });
    get_epic(ctx, id)
}
