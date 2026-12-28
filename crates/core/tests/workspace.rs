//! The shared file primitives of an epic folder. All tests use temp dirs.
use icm_core::workspace::*;
use icm_core::{EpicStatus, Event, EventKind, Message, Session, SessionMode, SessionState};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn ev(d: &str, k: EventKind, t: &str) -> Event {
    Event {
        d: d.into(),
        k,
        t: t.into(),
        s: String::new(),
        plan: false,
    }
}

fn session(id: &str, state: SessionState) -> Session {
    Session {
        id: id.into(),
        name: id.into(),
        state,
        mode: SessionMode::Calm,
        msgs: vec![Message::User { t: "hi".into() }],
        run: None,
        queue: None,
        claude_id: None,
        ctx: None,
    }
}

/* ---------- slugs ---------- */

#[test]
fn slugify_makes_a_lowercase_dash_slug() {
    assert_eq!(slugify("API gateway"), "api-gateway");
    assert_eq!(slugify("  KYC revamp (v2)!  "), "kyc-revamp-v2");
    assert_eq!(slugify("Report engine v3"), "report-engine-v3");
    assert_eq!(slugify("a__b--c"), "a-b-c");
}

#[test]
fn slugify_rejects_path_traversal_and_falls_back() {
    assert_eq!(slugify("../../etc/passwd"), "etc-passwd");
    assert_eq!(slugify(".."), "epic");
    assert_eq!(slugify("///"), "epic");
    assert_eq!(slugify("Épique"), "pique");
    assert_eq!(slugify("日本"), "epic");
    let long = "x".repeat(200);
    assert_eq!(slugify(&long).len(), 60);
    assert!(icm_core::valid_id(&slugify("../a/./b")));
}

#[test]
fn slug_is_valid_only_for_safe_slugs() {
    assert!(valid_slug("api-gateway"));
    assert!(valid_slug("v3"));
    assert!(!valid_slug(""));
    assert!(!valid_slug(".."));
    assert!(!valid_slug("a/b"));
    assert!(!valid_slug("-a"));
    assert!(!valid_slug("a-"));
    assert!(!valid_slug("A-b"));
    assert!(!valid_slug("a b"));
}

#[test]
fn unique_slug_adds_a_number_until_free() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(unique_slug(t.path(), "kyc"), "kyc");
    fs::create_dir(t.path().join("kyc")).unwrap();
    assert_eq!(unique_slug(t.path(), "kyc"), "kyc-2");
    fs::create_dir(t.path().join("kyc-2")).unwrap();
    assert_eq!(unique_slug(t.path(), "kyc"), "kyc-3");
}

/* ---------- dates ---------- */

#[test]
fn dates_are_checked_and_added() {
    assert!(valid_date("2026-12-27"));
    assert!(!valid_date("2026-13-01"));
    assert!(!valid_date("2026-2-1"));
    assert!(!valid_date("tomorrow"));
    assert_eq!(add_days("2026-12-27", 45).unwrap(), "2027-02-10");
    assert!(add_days("nope", 1).is_err());
    assert!(valid_date(&today()));
}

/* ---------- atomic writes ---------- */

#[test]
fn atomic_write_replaces_the_file_and_leaves_no_temp() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("a.txt");
    atomic_write(&p, b"one").unwrap();
    atomic_write(&p, b"two").unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "two");
    assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1);
}

#[test]
fn atomic_write_makes_missing_parent_folders() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("x/y/z.txt");
    atomic_write(&p, b"ok").unwrap();
    assert_eq!(fs::read_to_string(p).unwrap(), "ok");
}

/* ---------- epic.yaml ---------- */

#[test]
fn epic_yaml_round_trips_and_keeps_unknown_keys() {
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join(EPIC_YAML),
        "name: API gateway\nstatus: paused\nstart: 2026-11-18\nend: 2027-01-30\nrepos:\n  - admin-web\nmilestones:\n  - t: Design approved\n    d: 2026-11-26\n  - t: Go live\n    d: 2027-01-30\n    s: Planned\n    plan: true\nowner: me\n",
    )
    .unwrap();
    let mut y = read_epic_yaml(t.path()).unwrap();
    assert_eq!(y.name, "API gateway");
    assert_eq!(y.status, EpicStatus::Paused);
    assert_eq!(y.start, "2026-11-18");
    assert_eq!(y.end, "2027-01-30");
    assert_eq!(y.repos, vec!["admin-web".to_string()]);
    assert_eq!(y.milestones.len(), 2);
    assert!(!y.milestones[0].plan);
    assert!(y.milestones[1].plan);
    assert_eq!(y.milestones[1].s, "Planned");
    y.status = EpicStatus::Done;
    write_epic_yaml(t.path(), &y).unwrap();
    let raw = fs::read_to_string(t.path().join(EPIC_YAML)).unwrap();
    assert!(raw.contains("owner: me"), "unknown keys stay: {raw}");
    let back = read_epic_yaml(t.path()).unwrap();
    assert_eq!(back.status, EpicStatus::Done);
    assert_eq!(back, y);
}

#[test]
fn epic_yaml_status_is_tolerant() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join(EPIC_YAML), "name: X\nstatus: Done\n").unwrap();
    assert_eq!(read_epic_yaml(t.path()).unwrap().status, EpicStatus::Done);
    fs::write(t.path().join(EPIC_YAML), "name: X\nstatus: wobbly\n").unwrap();
    assert_eq!(read_epic_yaml(t.path()).unwrap().status, EpicStatus::Active);
    fs::write(t.path().join(EPIC_YAML), "name: X\n").unwrap();
    let y = read_epic_yaml(t.path()).unwrap();
    assert_eq!(y.status, EpicStatus::Active);
    assert!(y.repos.is_empty() && y.milestones.is_empty());
}

#[test]
fn epic_yaml_missing_or_broken_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    assert!(matches!(read_epic_yaml(t.path()), Err(icm_core::Error::NotFound(_))));
    fs::write(t.path().join(EPIC_YAML), "name: [unclosed\n").unwrap();
    assert!(matches!(read_epic_yaml(t.path()), Err(icm_core::Error::Yaml(_))));
}

#[test]
fn milestone_from_event_copies_fields() {
    let mut e = ev("2027-01-10", EventKind::Ms, "UAT");
    e.s = "Planned".into();
    e.plan = true;
    let m = Milestone::from(&e);
    assert_eq!(
        (m.t.as_str(), m.d.as_str(), m.s.as_str(), m.plan),
        ("UAT", "2027-01-10", "Planned", true)
    );
}

/* ---------- history.jsonl ---------- */

#[test]
fn history_missing_is_empty() {
    let t = tempfile::tempdir().unwrap();
    assert!(read_history(t.path()).unwrap().is_empty());
}

#[test]
fn history_is_sorted_by_date_and_skips_bad_lines() {
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join(HISTORY),
        "{\"d\":\"2027-01-10\",\"k\":\"ms\",\"t\":\"UAT\",\"s\":\"Planned\",\"plan\":1}\n\nnot json\n{\"d\":\"2026-11-21\",\"k\":\"file\",\"t\":\"Scope.pdf\"}\n{\"d\":\"2026-11-21\",\"k\":\"ms\",\"t\":\"Same day, later line\"}\n",
    )
    .unwrap();
    let h = read_history(t.path()).unwrap();
    assert_eq!(
        h.iter().map(|e| e.t.as_str()).collect::<Vec<_>>(),
        ["Scope.pdf", "Same day, later line", "UAT"]
    );
    assert!(h[2].plan);
}

#[test]
fn append_history_adds_one_line_and_fixes_a_missing_newline() {
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join(HISTORY),
        "{\"d\":\"2026-11-21\",\"k\":\"ms\",\"t\":\"A\"}",
    )
    .unwrap();
    append_history(t.path(), &ev("2026-11-22", EventKind::Pr, "B")).unwrap();
    let raw = fs::read_to_string(t.path().join(HISTORY)).unwrap();
    assert_eq!(raw.lines().count(), 2, "{raw}");
    assert!(raw.ends_with('\n'));
    assert_eq!(raw.lines().nth(1).unwrap(), r#"{"d":"2026-11-22","k":"pr","t":"B"}"#);
    assert_eq!(read_history(t.path()).unwrap().len(), 2);
}

#[test]
fn append_history_makes_the_file() {
    let t = tempfile::tempdir().unwrap();
    append_history(t.path(), &ev("2026-11-22", EventKind::Ses, "S")).unwrap();
    assert_eq!(read_history(t.path()).unwrap().len(), 1);
}

#[test]
fn write_history_rewrites_all_lines() {
    let t = tempfile::tempdir().unwrap();
    write_history(
        t.path(),
        &[
            ev("2026-01-02", EventKind::Ms, "B"),
            ev("2026-01-01", EventKind::Ms, "A"),
        ],
    )
    .unwrap();
    let raw = fs::read_to_string(t.path().join(HISTORY)).unwrap();
    assert_eq!(raw.lines().count(), 2);
    assert_eq!(read_history(t.path()).unwrap()[0].t, "A");
}

/* ---------- notes.md ---------- */

#[test]
fn notes_are_the_dash_lines() {
    let t = tempfile::tempdir().unwrap();
    assert!(read_notes(t.path()).unwrap().is_empty());
    fs::write(
        t.path().join(NOTES),
        "# Notes\n\n- One\nnot a note\n-  Two  \n* star\n-\n",
    )
    .unwrap();
    assert_eq!(read_notes(t.path()).unwrap(), vec!["One", "Two"]);
}

#[test]
fn write_notes_keeps_other_lines_and_flattens_newlines() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join(NOTES), "# Notes\n\n- One\n- Two\n\nFooter\n").unwrap();
    write_notes(t.path(), &["Two".into(), "Three\nlines".into()]).unwrap();
    let raw = fs::read_to_string(t.path().join(NOTES)).unwrap();
    assert_eq!(raw, "# Notes\n\n- Two\n- Three lines\n\nFooter\n");
    assert_eq!(read_notes(t.path()).unwrap(), vec!["Two", "Three lines"]);
}

#[test]
fn write_notes_on_a_new_file_adds_a_heading() {
    let t = tempfile::tempdir().unwrap();
    write_notes(t.path(), &["A".into()]).unwrap();
    assert_eq!(fs::read_to_string(t.path().join(NOTES)).unwrap(), "# Notes\n\n- A\n");
    write_notes(t.path(), &[]).unwrap();
    assert!(read_notes(t.path()).unwrap().is_empty());
}

/* ---------- deliverables and uploads ---------- */

#[test]
fn purposes_round_trip() {
    let t = tempfile::tempdir().unwrap();
    assert!(read_purposes(t.path()).unwrap().is_empty());
    fs::write(t.path().join(DELIVERABLES_YAML), "{}\n").unwrap();
    assert!(read_purposes(t.path()).unwrap().is_empty());
    let mut m = BTreeMap::new();
    m.insert("Deck.pptx".to_string(), "For the review".to_string());
    write_purposes(t.path(), &m).unwrap();
    assert_eq!(read_purposes(t.path()).unwrap(), m);
}

#[test]
fn list_epic_files_reads_both_folders_newest_first() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    fs::create_dir_all(d.join(DELIVERABLES)).unwrap();
    fs::create_dir_all(d.join(UPLOADS)).unwrap();
    fs::write(d.join("deliverables/old.pdf"), b"12345").unwrap();
    fs::write(d.join("deliverables/.hidden"), b"x").unwrap();
    fs::create_dir(d.join("deliverables/sub")).unwrap();
    fs::write(d.join("uploads/a.png"), b"abc").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400 * 3);
    fs::File::options()
        .write(true)
        .open(d.join("deliverables/old.pdf"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    fs::write(d.join("deliverables/new.pdf"), b"1").unwrap();
    fs::write(d.join(DELIVERABLES_YAML), "old.pdf: The old one\n").unwrap();
    let f = list_epic_files(d).unwrap();
    assert_eq!(
        f.files.iter().map(|x| x.n.as_str()).collect::<Vec<_>>(),
        ["new.pdf", "old.pdf"]
    );
    assert_eq!(f.files[1].p, "The old one");
    assert_eq!(f.files[1].sz, 5);
    assert_eq!(f.files[0].p, "");
    assert!(valid_date(&f.files[0].d));
    assert_eq!(f.uploads.len(), 1);
    assert_eq!((f.uploads[0].n.as_str(), f.uploads[0].sz), ("a.png", 3));
}

#[test]
fn list_epic_files_without_folders_is_empty() {
    let t = tempfile::tempdir().unwrap();
    let f = list_epic_files(t.path()).unwrap();
    assert!(f.files.is_empty() && f.uploads.is_empty());
}

/* ---------- sessions ---------- */

#[test]
fn sessions_file_is_read_and_counted() {
    let t = tempfile::tempdir().unwrap();
    assert!(read_sessions(t.path()).unwrap().is_empty());
    let list = vec![
        session("s1", SessionState::Needs),
        session("s2", SessionState::Busy),
        session("s3", SessionState::Done),
    ];
    fs::create_dir_all(t.path().join(".icm")).unwrap();
    fs::write(t.path().join(SESSIONS), serde_json::to_string(&list).unwrap()).unwrap();
    let got = read_sessions(t.path()).unwrap();
    assert_eq!(got, list);
    let c = session_counts(&got);
    assert_eq!((c.total, c.needs, c.busy), (3, 1, 1));
}

#[test]
fn sessions_file_broken_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join(".icm")).unwrap();
    fs::write(t.path().join(SESSIONS), "[{").unwrap();
    assert!(read_sessions(t.path()).is_err());
    fs::write(t.path().join(SESSIONS), "").unwrap();
    assert!(
        read_sessions(t.path()).unwrap().is_empty(),
        "an empty file is no sessions"
    );
}

#[test]
fn layout_names_are_relative_paths() {
    for p in [
        EPIC_YAML,
        HISTORY,
        NOTES,
        AGENTS_MD,
        CLAUDE_MD,
        DELIVERABLES,
        DELIVERABLES_YAML,
        UPLOADS,
        SESSIONS,
    ] {
        assert!(Path::new(p).is_relative(), "{p}");
    }
}
