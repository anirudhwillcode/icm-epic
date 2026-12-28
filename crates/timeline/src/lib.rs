//! icm-timeline: the plain files of an epic that change over time.
//!
//! Owns milestones (`epic.yaml` + `history.jsonl`), events, notes
//! (`notes.md`) and the rendered `main.html`. Creating an epic and reading it
//! live in `icm_core::epics`; the functions here that share a name delegate
//! to it. Every change re-renders `main.html` (best effort: a render error
//! never undoes a change that was already saved). See `docs/API.md`.
use icm_core::{valid_id, workspace as ws, Ctx, Epic, EpicStatus, EpicSummary, Error, Event, EventKind, Result, Task};
use std::path::{Path, PathBuf};

mod render;

/// Longest title of a milestone, in characters.
const TITLE_MAX: usize = 200;

/// All epics under `<root>/epics`, for the home page.
pub fn list_epics(ctx: &Ctx) -> Result<Vec<EpicSummary>> {
    icm_core::epics::list_epics(ctx)
}

/// One epic from its files. See `icm_core::epics::get_epic`.
pub fn get_epic(ctx: &Ctx, id: &str) -> Result<Epic> {
    icm_core::epics::get_epic(ctx, id)
}

/// Makes `epics/<slug>/` with the full layout, then renders `main.html`.
pub fn create_epic(ctx: &Ctx, name: &str, end: Option<&str>, repos: &[String]) -> Result<Epic> {
    let e = icm_core::epics::create_epic(ctx, name, end, repos)?;
    refresh(ctx, &e.id);
    Ok(e)
}

pub fn set_epic_status(ctx: &Ctx, id: &str, status: EpicStatus) -> Result<Epic> {
    let e = icm_core::epics::set_epic_status(ctx, id, status)?;
    refresh(ctx, id);
    Ok(e)
}

/// Replaces the `repos` list in `epic.yaml` (repeats dropped, order kept).
/// Returns the new list. Used by icm-repos.
pub fn set_epic_repos(ctx: &Ctx, epic: &str, repos: &[String]) -> Result<Vec<String>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let mut list: Vec<String> = Vec::with_capacity(repos.len());
    for r in repos {
        if !valid_id(r) {
            return Err(Error::Invalid(format!("bad repo id: {r:?}")));
        }
        if !list.contains(r) {
            list.push(r.clone());
        }
    }
    let mut y = ws::read_epic_yaml(&dir)?;
    y.repos = list.clone();
    ws::write_epic_yaml(&dir, &y)?;
    refresh(ctx, epic);
    Ok(list)
}

/// Whitespace joined by one space, at most `max` characters; empty is an error.
fn clean(what: &str, s: &str, max: usize) -> Result<String> {
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(Error::Invalid(format!("{what} is empty")));
    }
    if t.chars().count() > max {
        return Err(Error::Invalid(format!("{what} is longer than {max} characters")));
    }
    Ok(t)
}

fn check_date(d: &str) -> Result<()> {
    if ws::valid_date(d) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("bad date: {d:?}")))
    }
}

/// Renders `main.html`; a failure is ignored (the saved data is the truth).
fn refresh(ctx: &Ctx, epic: &str) {
    let _ = render_main_html(ctx, epic);
}

/// Adds a milestone to `epic.yaml` and `history.jsonl`. A planned one is shown
/// as `Planned` and marked `plan`; a done one is shown as `Done`.
pub fn add_milestone(ctx: &Ctx, epic: &str, title: &str, date: &str, planned: bool) -> Result<Event> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let title = clean("title", title, TITLE_MAX)?;
    check_date(date)?;
    let ev = Event {
        d: date.to_string(),
        k: EventKind::Ms,
        t: title,
        s: if planned { "Planned" } else { "Done" }.to_string(),
        plan: planned,
    };
    let mut y = ws::read_epic_yaml(&dir)?;
    y.milestones.push(ws::Milestone::from(&ev));
    y.milestones.sort_by(|a, b| a.d.cmp(&b.d));
    ws::write_epic_yaml(&dir, &y)?;
    ws::append_history(&dir, &ev)?;
    refresh(ctx, epic);
    Ok(ev)
}

/// Marks the first planned milestone with this title as done today, in both
/// `epic.yaml` and `history.jsonl`. History lines that do not parse are
/// dropped when the file is rewritten.
pub fn complete_milestone(ctx: &Ctx, epic: &str, title: &str) -> Result<Event> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let title = title.trim();
    let mut hist = ws::read_history(&dir)?;
    let i = hist
        .iter()
        .position(|x| x.k == EventKind::Ms && x.plan && x.t == title)
        .ok_or_else(|| Error::NotFound(format!("planned milestone {title}")))?;
    let done = Event {
        d: ws::today(),
        k: EventKind::Ms,
        t: hist[i].t.clone(),
        s: "Done".into(),
        plan: false,
    };
    let old = hist.remove(i);
    hist.push(done.clone());
    hist.sort_by(|a, b| a.d.cmp(&b.d));
    let mut y = ws::read_epic_yaml(&dir)?;
    match y.milestones.iter_mut().find(|m| m.plan && m.t == old.t && m.d == old.d) {
        Some(m) => *m = ws::Milestone::from(&done),
        None => y.milestones.push(ws::Milestone::from(&done)),
    }
    y.milestones.sort_by(|a, b| a.d.cmp(&b.d));
    ws::write_history(&dir, &hist)?;
    ws::write_epic_yaml(&dir, &y)?;
    refresh(ctx, epic);
    Ok(done)
}

/// Appends one event to `history.jsonl`. Other crates use this (PR, file
/// and session events).
pub fn add_event(ctx: &Ctx, epic: &str, ev: &Event) -> Result<()> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    check_date(&ev.d)?;
    ws::append_history(&dir, ev)?;
    refresh(ctx, epic);
    Ok(())
}

/// Deletes one event. `index` is its place in `Epic.events`; when the file
/// changed since, the first event equal to `ev` is deleted. A milestone also
/// leaves `epic.yaml`. Returns the deleted event.
pub fn delete_event(ctx: &Ctx, epic: &str, index: usize, ev: &Event) -> Result<Event> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let mut hist = ws::read_history(&dir)?;
    let i = if hist.get(index) == Some(ev) {
        index
    } else {
        hist.iter()
            .position(|x| x == ev)
            .ok_or_else(|| Error::NotFound(format!("event {}", ev.t)))?
    };
    let gone = hist.remove(i);
    ws::write_history(&dir, &hist)?;
    if gone.k == EventKind::Ms {
        let mut y = ws::read_epic_yaml(&dir)?;
        if let Some(j) = y.milestones.iter().position(|m| m.t == gone.t && m.d == gone.d) {
            y.milestones.remove(j);
            ws::write_epic_yaml(&dir, &y)?;
        }
    }
    refresh(ctx, epic);
    Ok(gone)
}

/// Puts a deleted event back at `index` (for Undo). The list stays in date
/// order, so the event keeps its place among the events of its date.
pub fn restore_event(ctx: &Ctx, epic: &str, index: usize, ev: &Event) -> Result<Event> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    check_date(&ev.d)?;
    let t = clean("title", &ev.t, TITLE_MAX)?;
    let ev = Event { t, ..ev.clone() };
    let mut hist = ws::read_history(&dir)?;
    hist.insert(index.min(hist.len()), ev.clone());
    hist.sort_by(|a, b| a.d.cmp(&b.d));
    ws::write_history(&dir, &hist)?;
    if ev.k == EventKind::Ms {
        let mut y = ws::read_epic_yaml(&dir)?;
        y.milestones.push(ws::Milestone::from(&ev));
        y.milestones.sort_by(|a, b| a.d.cmp(&b.d));
        ws::write_epic_yaml(&dir, &y)?;
    }
    refresh(ctx, epic);
    Ok(ev)
}

/// Adds an open task to `tasks.md`. Returns all tasks.
pub fn add_task(ctx: &Ctx, epic: &str, text: &str) -> Result<Vec<Task>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let t = clean("task", text, TITLE_MAX)?;
    let mut tasks = ws::read_tasks(&dir)?;
    tasks.push(Task { t, done: false });
    ws::write_tasks(&dir, &tasks)?;
    Ok(tasks)
}

/// Checks or unchecks task number `index` (0 based). Returns all tasks.
pub fn set_task(ctx: &Ctx, epic: &str, index: usize, done: bool) -> Result<Vec<Task>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let mut tasks = ws::read_tasks(&dir)?;
    let t = tasks
        .get_mut(index)
        .ok_or_else(|| Error::Invalid(format!("task {index}")))?;
    t.done = done;
    ws::write_tasks(&dir, &tasks)?;
    Ok(tasks)
}

/// Removes task number `index` (0 based). Returns all tasks.
pub fn remove_task(ctx: &Ctx, epic: &str, index: usize) -> Result<Vec<Task>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let mut tasks = ws::read_tasks(&dir)?;
    if index >= tasks.len() {
        return Err(Error::Invalid(format!("task {index}")));
    }
    tasks.remove(index);
    ws::write_tasks(&dir, &tasks)?;
    Ok(tasks)
}

/// Appends a `- ` line to `notes.md`. Returns all notes.
pub fn add_note(ctx: &Ctx, epic: &str, text: &str) -> Result<Vec<String>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let text = clean("note", text, usize::MAX)?;
    let mut notes = ws::read_notes(&dir)?;
    notes.push(text);
    ws::write_notes(&dir, &notes)?;
    refresh(ctx, epic);
    Ok(notes)
}

/// Removes note number `index` (0 based). Returns all notes.
pub fn remove_note(ctx: &Ctx, epic: &str, index: usize) -> Result<Vec<String>> {
    let dir = icm_core::epics::epic_folder(ctx, epic)?;
    let mut notes = ws::read_notes(&dir)?;
    if index >= notes.len() {
        return Err(Error::Invalid(format!("note {index}")));
    }
    notes.remove(index);
    ws::write_notes(&dir, &notes)?;
    refresh(ctx, epic);
    Ok(notes)
}

/// Renders `main.html` from `epic.yaml`, `history.jsonl` and `notes.md`.
/// Returns its path.
pub fn render_main_html(ctx: &Ctx, epic: &str) -> Result<PathBuf> {
    let e = icm_core::epics::get_epic(ctx, epic)?;
    let dir: &Path = &icm_core::epics::epic_folder(ctx, epic)?;
    let html = render::render(&e, &ws::today())?;
    render::write(dir, &html)
}
