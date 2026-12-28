//! Epics end to end on disk: create, list, get, status, folder.
use icm_core::epics::*;
use icm_core::workspace::{self, *};
use icm_core::{AppEvent, Config, Ctx, EpicStatus, Error, EventKind, EventSink, Session, SessionMode, SessionState};
use std::fs;
use std::sync::{Arc, Mutex};

struct T {
    _dir: tempfile::TempDir,
    ctx: Ctx,
    got: Arc<Mutex<Vec<AppEvent>>>,
}

fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::defaults(dir.path().join("home"), dir.path().join("ICM"));
    let got: Arc<Mutex<Vec<AppEvent>>> = Arc::default();
    let g = got.clone();
    let sink: EventSink = Arc::new(move |e| g.lock().unwrap().push(e));
    T {
        _dir: dir,
        ctx: Ctx::new(cfg, sink),
        got,
    }
}

const DAY: &str = "2026-12-27";

fn changed(t: &T) -> Vec<Option<String>> {
    t.got
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AppEvent::WorkspaceChanged { epic } => Some(epic.clone()),
            _ => None,
        })
        .collect()
}

/* ---------- create_epic ---------- */

#[test]
fn create_epic_makes_the_full_layout() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Bureau pull v2", None, &["admin-web".into()], DAY).unwrap();
    assert_eq!(e.id, "bureau-pull-v2");
    assert_eq!(
        (e.start.as_str(), e.end.as_str()),
        (DAY, "2027-02-10"),
        "end defaults to 45 days"
    );
    assert_eq!(e.status, EpicStatus::Active);
    assert_eq!(e.repos, vec!["admin-web".to_string()]);
    let d = t.ctx.epic_dir("bureau-pull-v2").unwrap();
    for f in [
        AGENTS_MD,
        CLAUDE_MD,
        EPIC_YAML,
        HISTORY,
        NOTES,
        DELIVERABLES_YAML,
        SESSIONS,
        ".claude/commands/milestone.md",
        ".claude/commands/deliverable.md",
    ] {
        assert!(d.join(f).is_file(), "missing {f}");
    }
    for f in [DELIVERABLES, UPLOADS] {
        assert!(d.join(f).is_dir(), "missing {f}/");
    }
    assert_eq!(fs::read_to_string(d.join(CLAUDE_MD)).unwrap(), "@AGENTS.md\n");
    assert_eq!(fs::read_to_string(d.join(SESSIONS)).unwrap().trim(), "[]");
    assert!(read_purposes(&d).unwrap().is_empty());
    assert!(read_notes(&d).unwrap().is_empty());
    let leftovers: Vec<_> = fs::read_dir(t.ctx.epics_dir())
        .unwrap()
        .map(|x| x.unwrap().file_name())
        .collect();
    assert_eq!(leftovers.len(), 1, "no temp folder is left: {leftovers:?}");
}

#[test]
fn create_epic_writes_start_and_planned_target_events() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "KYC", Some("2027-03-01"), &[], DAY).unwrap();
    let d = t.ctx.epic_dir(&e.id).unwrap();
    let h = read_history(&d).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!((h[0].d.as_str(), h[0].k, h[0].plan), (DAY, EventKind::Ms, false));
    assert_eq!(h[0].t, "Epic started");
    assert_eq!(
        (h[1].d.as_str(), h[1].t.as_str(), h[1].s.as_str(), h[1].plan),
        ("2027-03-01", "Target date", "Planned", true)
    );
    let first = fs::read_to_string(d.join(HISTORY)).unwrap();
    assert!(
        first.lines().next().unwrap().contains("Epic started"),
        "start is the first line"
    );
    assert_eq!(e.events, h);
    let y = read_epic_yaml(&d).unwrap();
    assert_eq!(y.name, "KYC");
    assert_eq!(y.milestones.len(), 2, "epic.yaml milestones mirror the ms events");
    assert!(y.milestones[1].plan);
}

#[test]
fn create_epic_agents_md_teaches_the_workspace() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "API gateway", None, &[], DAY).unwrap();
    let d = t.ctx.epic_dir(&e.id).unwrap();
    let a = fs::read_to_string(d.join(AGENTS_MD)).unwrap();
    for must in [
        "API gateway",
        "no code",
        "epic.yaml",
        "history.jsonl",
        "notes.md",
        "uploads/",
        "deliverables/",
        "deliverables.yaml",
        "--add-dir",
        "git push",
        "\"k\":\"ms\"",
        "2-3 sentences",
        "main.html",
        ".icm/",
    ] {
        assert!(a.contains(must), "AGENTS.md misses {must:?}");
    }
    let ms = fs::read_to_string(d.join(".claude/commands/milestone.md")).unwrap();
    assert!(ms.starts_with("---\ndescription:"), "slash command front matter");
    assert!(ms.contains("$ARGUMENTS") && ms.contains("history.jsonl") && ms.contains("epic.yaml"));
    let dl = fs::read_to_string(d.join(".claude/commands/deliverable.md")).unwrap();
    assert!(dl.contains("$ARGUMENTS") && dl.contains("deliverables.yaml") && dl.contains("\"k\":\"file\""));
}

#[test]
fn create_epic_gives_unique_slugs() {
    let t = setup();
    let a = create_epic_on(&t.ctx, "Same", None, &[], DAY).unwrap();
    let b = create_epic_on(&t.ctx, "Same", None, &[], DAY).unwrap();
    let c = create_epic_on(&t.ctx, "same!", None, &[], DAY).unwrap();
    assert_eq!(
        (a.id.as_str(), b.id.as_str(), c.id.as_str()),
        ("same", "same-2", "same-3")
    );
}

#[test]
fn create_epic_rejects_bad_input() {
    let t = setup();
    let bad = |r: icm_core::Result<icm_core::Epic>| matches!(r, Err(Error::Invalid(_)));
    assert!(bad(create_epic_on(&t.ctx, "  ", None, &[], DAY)));
    assert!(bad(create_epic_on(&t.ctx, "X", Some("31/12/2026"), &[], DAY)));
    assert!(
        bad(create_epic_on(&t.ctx, "X", Some("2026-12-01"), &[], DAY)),
        "end before start"
    );
    assert!(bad(create_epic_on(&t.ctx, "X", None, &["../evil".into()], DAY)));
    assert!(bad(create_epic_on(&t.ctx, &"n".repeat(201), None, &[], DAY)));
    assert!(!t.ctx.epics_dir().exists() || fs::read_dir(t.ctx.epics_dir()).unwrap().count() == 0);
}

#[test]
fn create_epic_trims_the_name_and_dedupes_repos() {
    let t = setup();
    let e = create_epic_on(
        &t.ctx,
        "  Pay\nouts  ",
        None,
        &["a".into(), "b".into(), "a".into()],
        DAY,
    )
    .unwrap();
    assert_eq!(e.name, "Pay outs");
    assert_eq!(e.repos, vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn create_epic_sends_workspace_changed() {
    let t = setup();
    create_epic_on(&t.ctx, "Ping", None, &[], DAY).unwrap();
    assert_eq!(changed(&t), vec![Some("ping".to_string())]);
}

#[test]
fn create_epic_uses_the_real_today() {
    let t = setup();
    let e = create_epic(&t.ctx, "Now", None, &[]).unwrap();
    assert_eq!(e.start, workspace::today());
}

/* ---------- list_epics ---------- */

fn put_sessions(t: &T, id: &str, states: &[SessionState]) {
    let list: Vec<Session> = states
        .iter()
        .enumerate()
        .map(|(i, s)| Session {
            id: format!("s{i}"),
            name: "x".into(),
            state: *s,
            mode: SessionMode::Calm,
            msgs: vec![],
            run: None,
            queue: None,
            claude_id: None,
            ctx: None,
        })
        .collect();
    let d = t.ctx.epic_dir(id).unwrap();
    fs::write(d.join(SESSIONS), serde_json::to_string(&list).unwrap()).unwrap();
}

#[test]
fn list_epics_without_a_root_is_empty() {
    let t = setup();
    assert!(list_epics(&t.ctx).unwrap().is_empty());
}

#[test]
fn list_epics_gives_summaries_with_next_and_counts() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Gateway", Some("2027-01-30"), &["cm".into()], "2026-11-18").unwrap();
    let d = t.ctx.epic_dir(&e.id).unwrap();
    append_history(
        &d,
        &icm_core::Event {
            d: "2027-01-10".into(),
            k: EventKind::Ms,
            t: "UAT".into(),
            s: "Planned".into(),
            plan: true,
        },
    )
    .unwrap();
    append_history(
        &d,
        &icm_core::Event {
            d: "2026-12-01".into(),
            k: EventKind::Pr,
            t: "PR planned?".into(),
            s: String::new(),
            plan: true,
        },
    )
    .unwrap();
    put_sessions(
        &t,
        &e.id,
        &[SessionState::Needs, SessionState::Busy, SessionState::Idle],
    );
    let list = list_epics(&t.ctx).unwrap();
    assert_eq!(list.len(), 1);
    let s = &list[0];
    assert_eq!((s.id.as_str(), s.name.as_str()), ("gateway", "Gateway"));
    assert_eq!((s.start.as_str(), s.end.as_str()), ("2026-11-18", "2027-01-30"));
    assert_eq!(s.repos, vec!["cm".to_string()]);
    let nx = s.next.as_ref().unwrap();
    assert_eq!(
        (nx.t.as_str(), nx.d.as_str()),
        ("UAT", "2027-01-10"),
        "first planned ms, not a planned pr"
    );
    assert_eq!((s.sessions, s.needs, s.busy), (3, 1, 1));
}

#[test]
fn list_epics_sorts_by_status_then_newest_start_and_skips_junk() {
    let t = setup();
    create_epic_on(&t.ctx, "Old active", None, &[], "2026-10-01").unwrap();
    create_epic_on(&t.ctx, "New active", None, &[], "2026-12-01").unwrap();
    let p = create_epic_on(&t.ctx, "Paused one", None, &[], "2026-12-20").unwrap();
    let d = create_epic_on(&t.ctx, "Done one", None, &[], "2026-12-25").unwrap();
    set_epic_status(&t.ctx, &p.id, EpicStatus::Paused).unwrap();
    set_epic_status(&t.ctx, &d.id, EpicStatus::Done).unwrap();
    let root = t.ctx.epics_dir();
    fs::create_dir_all(root.join("no-yaml")).unwrap();
    fs::create_dir_all(root.join(".hidden")).unwrap();
    fs::write(root.join("stray.txt"), "x").unwrap();
    fs::create_dir_all(root.join("broken")).unwrap();
    fs::write(root.join("broken").join(EPIC_YAML), "name: [x\n").unwrap();
    let ids: Vec<String> = list_epics(&t.ctx).unwrap().into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["new-active", "old-active", "paused-one", "done-one"]);
}

#[test]
fn list_epics_tolerates_a_broken_sessions_file() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "S", None, &[], DAY).unwrap();
    fs::write(t.ctx.epic_dir(&e.id).unwrap().join(SESSIONS), "{oops").unwrap();
    let s = &list_epics(&t.ctx).unwrap()[0];
    assert_eq!((s.sessions, s.needs, s.busy), (0, 0, 0));
}

/* ---------- get_epic ---------- */

#[test]
fn get_epic_aggregates_every_file() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Agg", Some("2027-02-01"), &["r1".into()], DAY).unwrap();
    let d = t.ctx.epic_dir(&e.id).unwrap();
    write_notes(&d, &["First".into(), "Second".into()]).unwrap();
    fs::write(d.join("deliverables/Deck.pptx"), b"deck").unwrap();
    fs::write(d.join(DELIVERABLES_YAML), "Deck.pptx: For the review\n").unwrap();
    fs::write(d.join("uploads/scope.pdf"), b"pdf!").unwrap();
    put_sessions(&t, &e.id, &[SessionState::Done]);
    let g = get_epic(&t.ctx, &e.id).unwrap();
    assert_eq!(g.name, "Agg");
    assert_eq!(g.notes, vec!["First", "Second"]);
    assert_eq!(g.events.len(), 2);
    assert_eq!(g.files.len(), 1);
    assert_eq!(
        (g.files[0].n.as_str(), g.files[0].p.as_str(), g.files[0].sz),
        ("Deck.pptx", "For the review", 4)
    );
    assert_eq!(g.uploads[0].n, "scope.pdf");
    assert_eq!(g.sessions.len(), 1);
    assert!(g.prs.is_empty(), "gitops fills prs");
    let v = serde_json::to_value(&g).unwrap();
    let mut keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "end", "events", "files", "id", "name", "notes", "prs", "repos", "sessions", "start", "status", "tasks",
            "uploads"
        ]
    );
}

#[test]
fn get_epic_sees_edits_made_outside_the_app() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Ext", None, &[], DAY).unwrap();
    let d = t.ctx.epic_dir(&e.id).unwrap();
    let mut raw = fs::read_to_string(d.join(HISTORY)).unwrap();
    raw.push_str("{\"d\":\"2026-12-28\",\"k\":\"ms\",\"t\":\"By Claude\",\"s\":\"Done\"}\n");
    fs::write(d.join(HISTORY), raw).unwrap();
    let g = get_epic(&t.ctx, &e.id).unwrap();
    assert_eq!(
        g.events.iter().map(|x| x.t.as_str()).collect::<Vec<_>>(),
        ["Epic started", "By Claude", "Target date"]
    );
}

#[test]
fn get_epic_fills_missing_yaml_fields() {
    let t = setup();
    let d = t.ctx.epics_dir().join("bare");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join(EPIC_YAML), "status: active\nstart: 2026-12-01\n").unwrap();
    let g = get_epic(&t.ctx, "bare").unwrap();
    assert_eq!(g.name, "bare", "name falls back to the id");
    assert_eq!(g.end, "2027-01-15", "end falls back to start + 45 days");
    assert!(g.events.is_empty() && g.notes.is_empty() && g.sessions.is_empty());
}

#[test]
fn get_epic_errors() {
    let t = setup();
    assert_eq!(
        get_epic(&t.ctx, "nope").unwrap_err().to_string(),
        "not found: epic nope"
    );
    assert!(matches!(get_epic(&t.ctx, "../x"), Err(Error::Invalid(_))));
    assert!(matches!(get_epic(&t.ctx, ".icm"), Err(Error::Invalid(_))));
}

/* ---------- set_epic_status ---------- */

#[test]
fn set_epic_status_writes_epic_yaml_and_keeps_the_folder() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Stat", None, &[], DAY).unwrap();
    let g = set_epic_status(&t.ctx, &e.id, EpicStatus::Done).unwrap();
    assert_eq!(g.status, EpicStatus::Done);
    let d = t.ctx.epic_dir(&e.id).unwrap();
    assert!(d.join(AGENTS_MD).exists());
    assert_eq!(read_epic_yaml(&d).unwrap().status, EpicStatus::Done);
    assert_eq!(changed(&t).last().unwrap(), &Some("stat".to_string()));
    assert!(matches!(
        set_epic_status(&t.ctx, "missing", EpicStatus::Paused),
        Err(Error::NotFound(_))
    ));
}

/* ---------- epic_folder ---------- */

#[test]
fn epic_folder_checks_the_id_and_that_it_exists() {
    let t = setup();
    let e = create_epic_on(&t.ctx, "Fold", None, &[], DAY).unwrap();
    assert_eq!(epic_folder(&t.ctx, &e.id).unwrap(), t.ctx.epic_dir("fold").unwrap());
    assert!(matches!(epic_folder(&t.ctx, "nope"), Err(Error::NotFound(_))));
    assert!(matches!(epic_folder(&t.ctx, "a/../b"), Err(Error::Invalid(_))));
}
