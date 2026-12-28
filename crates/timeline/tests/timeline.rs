//! Slice 2 tests: milestones, notes, events and main.html on a temp workspace.
use icm_core::{noop_sink, workspace as ws, Config, Ctx, Error, Event, EventKind};
use std::fs;
use tempfile::TempDir;

fn setup() -> (TempDir, Ctx, String) {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = Config::defaults(tmp.path().join("ws"), tmp.path().join("home"));
    let ctx = Ctx::new(cfg, noop_sink());
    let e = icm_core::epics::create_epic_on(&ctx, "Report v3", Some("2027-02-10"), &[], "2026-12-01").unwrap();
    (tmp, ctx, e.id)
}

fn dir(ctx: &Ctx, id: &str) -> std::path::PathBuf {
    ctx.epic_dir(id).unwrap()
}

fn ev(d: &str, k: EventKind, t: &str, s: &str, plan: bool) -> Event {
    Event {
        d: d.into(),
        k,
        t: t.into(),
        s: s.into(),
        plan,
    }
}

/* ---------- add_milestone ---------- */

#[test]
fn add_planned_milestone_writes_yaml_and_history() {
    let (_t, ctx, id) = setup();
    let e = icm_timeline::add_milestone(&ctx, &id, "Bank parser", "2027-01-05", true).unwrap();
    assert_eq!(e, ev("2027-01-05", EventKind::Ms, "Bank parser", "Planned", true));
    let d = dir(&ctx, &id);
    let y = ws::read_epic_yaml(&d).unwrap();
    assert!(y
        .milestones
        .iter()
        .any(|m| m.t == "Bank parser" && m.d == "2027-01-05" && m.plan && m.s == "Planned"));
    assert!(ws::read_history(&d).unwrap().contains(&e));
}

#[test]
fn add_done_milestone_has_no_plan_flag() {
    let (_t, ctx, id) = setup();
    let e = icm_timeline::add_milestone(&ctx, &id, "Kickoff", "2026-12-02", false).unwrap();
    assert_eq!(e.s, "Done");
    assert!(!e.plan);
    let raw = fs::read_to_string(dir(&ctx, &id).join("history.jsonl")).unwrap();
    let last = raw.lines().last().unwrap();
    assert!(!last.contains("plan"), "{last}");
}

#[test]
fn add_milestone_cleans_title_and_rejects_bad_input() {
    let (_t, ctx, id) = setup();
    let e = icm_timeline::add_milestone(&ctx, &id, "  Two \n  words  ", "2027-01-05", true).unwrap();
    assert_eq!(e.t, "Two words");
    for bad in ["", "   "] {
        let r = icm_timeline::add_milestone(&ctx, &id, bad, "2027-01-05", true);
        assert!(matches!(r, Err(Error::Invalid(_))), "{bad:?}");
    }
    for bad in ["", "2027-13-01", "05/01/2027", "2027-02-30"] {
        let r = icm_timeline::add_milestone(&ctx, &id, "X", bad, true);
        assert!(matches!(r, Err(Error::Invalid(_))), "{bad:?}");
    }
    let long = "x".repeat(201);
    assert!(matches!(
        icm_timeline::add_milestone(&ctx, &id, &long, "2027-01-05", true),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn add_milestone_unknown_or_bad_epic() {
    let (_t, ctx, _id) = setup();
    assert!(matches!(
        icm_timeline::add_milestone(&ctx, "nope", "X", "2027-01-05", true),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        icm_timeline::add_milestone(&ctx, "../etc", "X", "2027-01-05", true),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn add_milestone_keeps_unknown_yaml_keys() {
    let (_t, ctx, id) = setup();
    let d = dir(&ctx, &id);
    let p = d.join("epic.yaml");
    let mut raw = fs::read_to_string(&p).unwrap();
    raw.push_str("owner: alex\n");
    fs::write(&p, raw).unwrap();
    icm_timeline::add_milestone(&ctx, &id, "A", "2027-01-05", true).unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("owner: alex"));
}

#[test]
fn add_milestone_to_history_without_trailing_newline() {
    let (_t, ctx, id) = setup();
    let h = dir(&ctx, &id).join("history.jsonl");
    let raw = fs::read_to_string(&h).unwrap();
    fs::write(&h, raw.trim_end()).unwrap();
    icm_timeline::add_milestone(&ctx, &id, "A", "2027-01-05", true).unwrap();
    assert_eq!(ws::read_history(&dir(&ctx, &id)).unwrap().len(), 3);
}

/* ---------- complete_milestone ---------- */

#[test]
fn complete_turns_planned_into_done_today() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_milestone(&ctx, &id, "Bank parser", "2027-01-05", true).unwrap();
    let e = icm_timeline::complete_milestone(&ctx, &id, "Bank parser").unwrap();
    assert_eq!(e.d, ws::today());
    assert_eq!(e.s, "Done");
    assert!(!e.plan);
    let d = dir(&ctx, &id);
    let hist = ws::read_history(&d).unwrap();
    assert!(hist.contains(&e));
    assert!(!hist.iter().any(|x| x.t == "Bank parser" && x.plan));
    let y = ws::read_epic_yaml(&d).unwrap();
    let m: Vec<_> = y.milestones.iter().filter(|m| m.t == "Bank parser").collect();
    assert_eq!(m.len(), 1);
    assert!(!m[0].plan);
    assert_eq!(m[0].d, ws::today());
}

#[test]
fn complete_missing_or_already_done_is_not_found() {
    let (_t, ctx, id) = setup();
    let r = icm_timeline::complete_milestone(&ctx, &id, "Nope");
    assert!(
        matches!(&r, Err(Error::NotFound(m)) if m.contains("planned milestone Nope")),
        "{r:?}"
    );
    icm_timeline::add_milestone(&ctx, &id, "Kickoff", "2026-12-02", false).unwrap();
    assert!(matches!(
        icm_timeline::complete_milestone(&ctx, &id, "Kickoff"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn complete_only_first_of_two_same_titles() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_milestone(&ctx, &id, "Review", "2027-01-05", true).unwrap();
    icm_timeline::add_milestone(&ctx, &id, "Review", "2027-01-20", true).unwrap();
    icm_timeline::complete_milestone(&ctx, &id, "Review").unwrap();
    let h = ws::read_history(&dir(&ctx, &id)).unwrap();
    let planned: Vec<_> = h.iter().filter(|x| x.t == "Review" && x.plan).collect();
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].d, "2027-01-20");
}

#[test]
fn complete_keeps_other_history_lines() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_event(
        &ctx,
        &id,
        &ev("2026-12-05", EventKind::File, "Added a.pdf", "Upload", false),
    )
    .unwrap();
    icm_timeline::add_milestone(&ctx, &id, "M", "2027-01-05", true).unwrap();
    icm_timeline::complete_milestone(&ctx, &id, "M").unwrap();
    let h = ws::read_history(&dir(&ctx, &id)).unwrap();
    assert!(h.iter().any(|x| x.t == "Added a.pdf"));
    assert!(h.iter().any(|x| x.t == "Target date" && x.plan));
}

/* ---------- add_event ---------- */

#[test]
fn add_event_appends_a_line_and_rerenders() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_event(
        &ctx,
        &id,
        &ev("2026-12-09", EventKind::Pr, "PR #4 opened", "api", false),
    )
    .unwrap();
    let h = ws::read_history(&dir(&ctx, &id)).unwrap();
    assert!(h.iter().any(|x| x.t == "PR #4 opened" && x.k == EventKind::Pr));
    let html = fs::read_to_string(dir(&ctx, &id).join("main.html")).unwrap();
    assert!(html.contains("PR #4 opened"));
}

#[test]
fn add_event_rejects_a_bad_date() {
    let (_t, ctx, id) = setup();
    let r = icm_timeline::add_event(&ctx, &id, &ev("soon", EventKind::Man, "X", "", false));
    assert!(matches!(r, Err(Error::Invalid(_))));
}

/* ---------- notes ---------- */

#[test]
fn notes_add_and_remove() {
    let (_t, ctx, id) = setup();
    assert_eq!(icm_timeline::add_note(&ctx, &id, "One").unwrap(), vec!["One"]);
    assert_eq!(
        icm_timeline::add_note(&ctx, &id, "  Two\nlines ").unwrap(),
        vec!["One", "Two lines"]
    );
    assert_eq!(icm_timeline::remove_note(&ctx, &id, 0).unwrap(), vec!["Two lines"]);
    assert_eq!(ws::read_notes(&dir(&ctx, &id)).unwrap(), vec!["Two lines"]);
}

#[test]
fn notes_reject_empty_and_bad_index() {
    let (_t, ctx, id) = setup();
    assert!(matches!(
        icm_timeline::add_note(&ctx, &id, "  "),
        Err(Error::Invalid(_))
    ));
    icm_timeline::add_note(&ctx, &id, "One").unwrap();
    assert!(matches!(
        icm_timeline::remove_note(&ctx, &id, 1),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        icm_timeline::remove_note(&ctx, &id, usize::MAX),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn notes_keep_hand_written_text() {
    let (_t, ctx, id) = setup();
    let p = dir(&ctx, &id).join("notes.md");
    fs::write(&p, "# Notes\n\nSome prose\n\n- a\n- b\n").unwrap();
    icm_timeline::remove_note(&ctx, &id, 0).unwrap();
    let s = fs::read_to_string(&p).unwrap();
    assert!(s.contains("Some prose"));
    assert!(s.contains("- b") && !s.contains("- a"));
}

#[test]
fn notes_with_unicode_and_markup_round_trip() {
    let (_t, ctx, id) = setup();
    let n = "Ask <b>Dev</b> about 日本 & 🚀 'quotes' \"x\"";
    icm_timeline::add_note(&ctx, &id, n).unwrap();
    assert_eq!(ws::read_notes(&dir(&ctx, &id)).unwrap(), vec![n]);
}

/* ---------- main.html ---------- */

#[test]
fn render_writes_a_self_contained_html() {
    let (_t, ctx, id) = setup();
    let p = icm_timeline::render_main_html(&ctx, &id).unwrap();
    assert_eq!(p, dir(&ctx, &id).join("main.html"));
    let html = fs::read_to_string(&p).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("Report v3"));
    assert!(html.contains("Epic started") && html.contains("Target date"));
    assert!(html.contains("light-dark("), "uses light/dark tokens");
    assert!(html.contains("prefers-color-scheme") || html.contains("color-scheme"));
    for bad in ["http://", "https://", "<script src", "<link ", "@import", "url("] {
        assert!(!html.contains(bad), "offline: found {bad}");
    }
}

#[test]
fn render_escapes_html_in_titles_and_notes() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_milestone(&ctx, &id, "<script>alert(1)</script>", "2027-01-05", true).unwrap();
    icm_timeline::add_note(&ctx, &id, "<img src=x onerror=alert(2)>").unwrap();
    let html = fs::read_to_string(dir(&ctx, &id).join("main.html")).unwrap();
    assert!(!html.contains("<script>alert"));
    assert!(!html.contains("<img src=x"));
    assert!(html.contains("&lt;script&gt;"));
}

#[test]
fn render_marks_planned_and_done_and_today() {
    let (_t, ctx, id) = setup();
    icm_timeline::add_milestone(&ctx, &id, "Planned thing", "2999-01-01", true).unwrap();
    icm_timeline::add_milestone(&ctx, &id, "Done thing", "2026-12-02", false).unwrap();
    let html = fs::read_to_string(dir(&ctx, &id).join("main.html")).unwrap();
    let planned = html.find("Planned thing").unwrap();
    let before = &html[..planned];
    assert!(before
        .rfind("class=\"ev ")
        .map(|i| before[i..].contains("plan"))
        .unwrap_or(false));
    assert!(html.contains("class=\"now\""));
    assert!(html.contains("Done thing"));
    assert!(html.contains("<div class=\"now\"><span>Today · "), "the Today marker");
}

#[test]
fn render_is_rewritten_after_each_change() {
    let (_t, ctx, id) = setup();
    let p = dir(&ctx, &id).join("main.html");
    icm_timeline::add_note(&ctx, &id, "First note").unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("First note"));
    icm_timeline::remove_note(&ctx, &id, 0).unwrap();
    assert!(!fs::read_to_string(&p).unwrap().contains("First note"));
    icm_timeline::add_milestone(&ctx, &id, "Gate", "2027-01-05", true).unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("Gate"));
    icm_timeline::complete_milestone(&ctx, &id, "Gate").unwrap();
    assert!(fs::read_to_string(&p).unwrap().contains("Gate"));
}

#[test]
fn render_survives_a_bare_epic_yaml_and_odd_dates() {
    let (_t, ctx, id) = setup();
    let d = dir(&ctx, &id);
    fs::write(d.join("epic.yaml"), "name: Bare\n").unwrap();
    fs::write(
        d.join("history.jsonl"),
        "garbage\n{\"d\":\"2026-12-02\",\"k\":\"man\",\"t\":\"Hand\"}\n",
    )
    .unwrap();
    let html = fs::read_to_string(icm_timeline::render_main_html(&ctx, &id).unwrap()).unwrap();
    assert!(html.contains("Bare") && html.contains("Hand"));
}

#[test]
fn render_missing_epic_is_not_found_and_leaves_no_temp_files() {
    let (_t, ctx, id) = setup();
    assert!(matches!(
        icm_timeline::render_main_html(&ctx, "ghost"),
        Err(Error::NotFound(_))
    ));
    icm_timeline::render_main_html(&ctx, &id).unwrap();
    let stray: Vec<_> = fs::read_dir(dir(&ctx, &id))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(stray.is_empty());
}

#[test]
fn render_with_many_events_is_fast_enough() {
    let (_t, ctx, id) = setup();
    let d = dir(&ctx, &id);
    let evs: Vec<Event> = (0..10_000)
        .map(|i| ev("2026-12-03", EventKind::Man, &format!("e{i}"), "", false))
        .collect();
    ws::write_history(&d, &evs).unwrap();
    let t = std::time::Instant::now();
    icm_timeline::render_main_html(&ctx, &id).unwrap();
    assert!(t.elapsed().as_secs() < 5);
}

/* ---------- delegates and repos ---------- */

#[test]
fn set_epic_repos_replaces_the_list() {
    let (_t, ctx, id) = setup();
    let r = icm_timeline::set_epic_repos(&ctx, &id, &["api".into(), "web".into(), "api".into()]).unwrap();
    assert_eq!(r, vec!["api", "web"]);
    assert_eq!(ws::read_epic_yaml(&dir(&ctx, &id)).unwrap().repos, vec!["api", "web"]);
    assert!(matches!(
        icm_timeline::set_epic_repos(&ctx, &id, &["bad id!".into()]),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn delegates_to_icm_core_epics() {
    let (_t, ctx, id) = setup();
    assert_eq!(icm_timeline::list_epics(&ctx).unwrap().len(), 1);
    assert_eq!(icm_timeline::get_epic(&ctx, &id).unwrap().name, "Report v3");
    let e = icm_timeline::set_epic_status(&ctx, &id, icm_core::EpicStatus::Paused).unwrap();
    assert_eq!(e.status, icm_core::EpicStatus::Paused);
}

/* ---------- delete_event, restore_event ---------- */

#[test]
fn delete_a_milestone_removes_it_from_history_and_yaml() {
    let (_t, ctx, id) = setup();
    let a = icm_timeline::add_milestone(&ctx, &id, "Bank parser", "2027-01-05", true).unwrap();
    let b = icm_timeline::add_milestone(&ctx, &id, "Go live", "2027-01-30", true).unwrap();
    let all = icm_timeline::get_epic(&ctx, &id).unwrap().events;
    let i = all.iter().position(|x| *x == a).unwrap();
    let gone = icm_timeline::delete_event(&ctx, &id, i, &a).unwrap();
    assert_eq!(gone, a);
    let left = icm_timeline::get_epic(&ctx, &id).unwrap().events;
    assert!(!left.contains(&a) && left.contains(&b));
    let y = ws::read_epic_yaml(&dir(&ctx, &id)).unwrap();
    assert!(!y.milestones.iter().any(|m| m.t == "Bank parser"));
    assert!(y.milestones.iter().any(|m| m.t == "Go live"));
}

#[test]
fn delete_finds_the_event_when_the_index_is_old() {
    let (_t, ctx, id) = setup();
    let a = icm_timeline::add_milestone(&ctx, &id, "Bank parser", "2027-01-05", true).unwrap();
    icm_timeline::delete_event(&ctx, &id, 0, &a).unwrap();
    assert!(!icm_timeline::get_epic(&ctx, &id).unwrap().events.contains(&a));
}

#[test]
fn delete_an_unknown_event_is_not_found_and_changes_nothing() {
    let (_t, ctx, id) = setup();
    let before = icm_timeline::get_epic(&ctx, &id).unwrap().events;
    let ghost = ev("2027-01-01", EventKind::Ms, "Ghost", "", false);
    assert!(matches!(
        icm_timeline::delete_event(&ctx, &id, 0, &ghost),
        Err(Error::NotFound(_))
    ));
    assert_eq!(icm_timeline::get_epic(&ctx, &id).unwrap().events, before);
}

#[test]
fn delete_a_pr_event_keeps_the_yaml_milestones() {
    let (_t, ctx, id) = setup();
    let pr = ev("2026-12-05", EventKind::Pr, "PR #9 opened", "repo → dev", false);
    icm_timeline::add_event(&ctx, &id, &pr).unwrap();
    let n = ws::read_epic_yaml(&dir(&ctx, &id)).unwrap().milestones.len();
    let i = icm_timeline::get_epic(&ctx, &id)
        .unwrap()
        .events
        .iter()
        .position(|x| *x == pr)
        .unwrap();
    icm_timeline::delete_event(&ctx, &id, i, &pr).unwrap();
    assert_eq!(ws::read_epic_yaml(&dir(&ctx, &id)).unwrap().milestones.len(), n);
}

#[test]
fn restore_puts_the_event_back_in_its_old_place() {
    let (_t, ctx, id) = setup();
    let a = icm_timeline::add_milestone(&ctx, &id, "First today", "2027-01-05", true).unwrap();
    let b = icm_timeline::add_milestone(&ctx, &id, "Second today", "2027-01-05", true).unwrap();
    let all = icm_timeline::get_epic(&ctx, &id).unwrap().events;
    let i = all.iter().position(|x| *x == a).unwrap();
    icm_timeline::delete_event(&ctx, &id, i, &a).unwrap();
    icm_timeline::restore_event(&ctx, &id, i, &a).unwrap();
    let back = icm_timeline::get_epic(&ctx, &id).unwrap().events;
    assert_eq!(back, all, "same order as before");
    assert!(back.iter().position(|x| *x == a) < back.iter().position(|x| *x == b));
    let y = ws::read_epic_yaml(&dir(&ctx, &id)).unwrap();
    assert!(y.milestones.iter().any(|m| m.t == "First today"));
}

#[test]
fn restore_checks_the_date() {
    let (_t, ctx, id) = setup();
    let bad = ev("2027-02-30", EventKind::Ms, "Bad", "", false);
    assert!(matches!(
        icm_timeline::restore_event(&ctx, &id, 0, &bad),
        Err(Error::Invalid(_))
    ));
}

/* ---------- tasks ---------- */

#[test]
fn tasks_add_check_and_remove() {
    let (_t, ctx, id) = setup();
    assert!(icm_timeline::get_epic(&ctx, &id).unwrap().tasks.is_empty());
    icm_timeline::add_task(&ctx, &id, "  Ask for   the keys ").unwrap();
    let t = icm_timeline::add_task(&ctx, &id, "Book the room").unwrap();
    assert_eq!(
        t.iter().map(|x| x.t.as_str()).collect::<Vec<_>>(),
        ["Ask for the keys", "Book the room"]
    );
    let t = icm_timeline::set_task(&ctx, &id, 0, true).unwrap();
    assert!(t[0].done && !t[1].done);
    let raw = fs::read_to_string(dir(&ctx, &id).join("tasks.md")).unwrap();
    assert!(
        raw.contains("- [x] Ask for the keys") && raw.contains("- [ ] Book the room"),
        "{raw}"
    );
    let t = icm_timeline::remove_task(&ctx, &id, 1).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(icm_timeline::get_epic(&ctx, &id).unwrap().tasks, t);
}

#[test]
fn tasks_reject_empty_text_and_bad_index() {
    let (_t, ctx, id) = setup();
    assert!(matches!(
        icm_timeline::add_task(&ctx, &id, "   "),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        icm_timeline::set_task(&ctx, &id, 3, true),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        icm_timeline::remove_task(&ctx, &id, 0),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn tasks_file_keeps_other_lines_and_reads_hand_edits() {
    let (_t, ctx, id) = setup();
    let p = dir(&ctx, &id).join("tasks.md");
    fs::write(
        &p,
        "# Tasks\n\nSome text.\n- [X] Done by hand\n- [ ] Open\n- not a task\n",
    )
    .unwrap();
    let t = icm_timeline::get_epic(&ctx, &id).unwrap().tasks;
    assert_eq!(t.len(), 2);
    assert!(t[0].done && t[0].t == "Done by hand");
    icm_timeline::set_task(&ctx, &id, 1, true).unwrap();
    let raw = fs::read_to_string(&p).unwrap();
    assert!(
        raw.contains("Some text.") && raw.contains("- not a task") && raw.contains("- [x] Open"),
        "{raw}"
    );
}
