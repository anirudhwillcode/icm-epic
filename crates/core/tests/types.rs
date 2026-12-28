//! The JSON shapes must match the mockup objects so the views barely change.
use icm_core::*;
use serde_json::json;

#[test]
fn event_serializes_like_the_mockup() {
    let ev = Event {
        d: "2027-01-10".into(),
        k: EventKind::Ms,
        t: "UAT sign-off".into(),
        s: "Planned".into(),
        plan: true,
    };
    assert_eq!(
        serde_json::to_value(&ev).unwrap(),
        json!({"d":"2027-01-10","k":"ms","t":"UAT sign-off","s":"Planned","plan":true})
    );
    let done = Event {
        d: "2026-11-26".into(),
        k: EventKind::Pr,
        t: "PR #1".into(),
        s: String::new(),
        plan: false,
    };
    assert_eq!(
        serde_json::to_value(&done).unwrap(),
        json!({"d":"2026-11-26","k":"pr","t":"PR #1"})
    );
}

#[test]
fn event_accepts_plan_as_number_or_bool() {
    let a: Event = serde_json::from_str(r#"{"d":"2027-01-10","k":"ms","t":"x","plan":1}"#).unwrap();
    let b: Event = serde_json::from_str(r#"{"d":"2027-01-10","k":"man","t":"x","plan":false}"#).unwrap();
    let c: Event = serde_json::from_str(r#"{"d":"2027-01-10","k":"file","t":"x"}"#).unwrap();
    assert!(a.plan);
    assert!(!b.plan);
    assert!(!c.plan && c.s.is_empty());
}

#[test]
fn messages_use_the_w_tag() {
    let u = Message::User { t: "hi".into() };
    assert_eq!(serde_json::to_value(&u).unwrap(), json!({"w":"u","t":"hi"}));
    let a = Message::Assistant {
        t: "Done".into(),
        steps: vec![("eye".into(), "Read AGENTS.md".into())],
        files: vec![("a.ts".into(), 3, 1)],
        time: "1m 02s".into(),
        cards: vec![],
    };
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        json!({"w":"a","t":"Done","steps":[["eye","Read AGENTS.md"]],"files":[["a.ts",3,1]],"time":"1m 02s"})
    );
    let c: Message = serde_json::from_value(
        json!({"w":"a","t":"Done","cards":[{"k":"think","ms":1200},{"k":"denied","tools":["WebFetch"]}]}),
    )
    .unwrap();
    let Message::Assistant { cards, steps, .. } = c else {
        panic!()
    };
    assert_eq!(
        cards,
        vec![
            Card::Think { ms: 1200 },
            Card::Denied {
                tools: vec!["WebFetch".into()],
                cmds: vec![],
            }
        ]
    );
    assert!(steps.is_empty(), "old and new messages load");
    let ask = Message::Ask {
        t: "Push?".into(),
        prs: vec![("repo".into(), None, 5, 0)],
        done: Some(AskAnswer::Ok),
    };
    assert_eq!(
        serde_json::to_value(&ask).unwrap(),
        json!({"w":"ask","t":"Push?","prs":[["repo",null,5,0]],"done":"ok"})
    );
    let back: Message = serde_json::from_value(json!({"w":"ask","t":"Push?","prs":[]})).unwrap();
    assert_eq!(
        back,
        Message::Ask {
            t: "Push?".into(),
            prs: vec![],
            done: None
        }
    );
}

#[test]
fn session_shape() {
    let s = Session {
        id: "s1".into(),
        name: "Rate limiting".into(),
        state: SessionState::Needs,
        mode: SessionMode::Calm,
        msgs: vec![],
        run: None,
        queue: None,
        claude_id: None,
        ctx: None,
    };
    assert_eq!(
        serde_json::to_value(&s).unwrap(),
        json!({"id":"s1","name":"Rate limiting","state":"needs","mode":"calm","msgs":[]})
    );
    let busy: Session = serde_json::from_value(json!({"id":"s2","name":"x","state":"busy","mode":"term","msgs":[],"run":{"steps":[["eye","Read"]],"n":5},"claudeId":"abc"})).unwrap();
    assert_eq!(busy.run.unwrap().n, Some(5));
    assert_eq!(busy.claude_id.as_deref(), Some("abc"));
    assert_eq!(busy.mode, SessionMode::Term);
}

#[test]
fn epic_shape_matches_mockup_fields() {
    let mut prs = std::collections::BTreeMap::new();
    prs.insert(
        "admin-web".to_string(),
        PrInfo {
            s: PrState::None,
            n: None,
            a: 96,
            d: 4,
            branch: None,
            url: None,
        },
    );
    let e = Epic {
        id: "api-gateway".into(),
        name: "API gateway".into(),
        status: EpicStatus::Active,
        start: "2026-11-18".into(),
        end: "2027-01-30".into(),
        repos: vec!["admin-web".into()],
        notes: vec!["n1".into()],
        tasks: vec![],
        events: vec![],
        files: vec![FileEntry {
            n: "a.pdf".into(),
            p: "why".into(),
            sz: 860_000,
            d: "2026-11-21".into(),
        }],
        uploads: vec![Upload {
            n: "b.png".into(),
            sz: 10,
            d: "2026-12-22".into(),
        }],
        prs,
        sessions: vec![],
    };
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["status"], "active");
    assert_eq!(
        v["files"][0],
        json!({"n":"a.pdf","p":"why","sz":860000,"d":"2026-11-21"})
    );
    assert_eq!(v["uploads"][0], json!({"n":"b.png","sz":10,"d":"2026-12-22"}));
    assert_eq!(v["prs"]["admin-web"], json!({"s":"none","a":96,"d":4}));
    for k in [
        "id", "name", "status", "start", "end", "repos", "notes", "events", "files", "uploads", "prs", "sessions",
    ] {
        assert!(v.get(k).is_some(), "missing {k}");
    }
}

#[test]
fn summary_and_repo_shapes() {
    let s = EpicSummary {
        id: "kyc".into(),
        name: "KYC".into(),
        status: EpicStatus::Paused,
        start: "2026-12-01".into(),
        end: "2027-02-15".into(),
        repos: vec![],
        next: Some(NextMilestone {
            t: "Go live".into(),
            d: "2027-02-15".into(),
        }),
        sessions: 2,
        needs: 1,
        busy: 0,
    };
    assert_eq!(
        serde_json::to_value(&s).unwrap(),
        json!({"id":"kyc","name":"KYC","status":"paused","start":"2026-12-01","end":"2027-02-15","repos":[],"next":{"t":"Go live","d":"2027-02-15"},"sessions":2,"needs":1,"busy":0})
    );
    let r = RepoRef {
        id: "admin-web".into(),
        path: "/src/admin-web".into(),
        role: "Admin panel".into(),
        st: "clean".into(),
    };
    assert_eq!(
        serde_json::to_value(&r).unwrap(),
        json!({"id":"admin-web","path":"/src/admin-web","role":"Admin panel","st":"clean"})
    );
}

#[test]
fn status_and_kind_parse_from_str() {
    assert_eq!("paused".parse::<EpicStatus>().unwrap(), EpicStatus::Paused);
    assert!("nope".parse::<EpicStatus>().is_err());
    assert_eq!("term".parse::<SessionMode>().unwrap(), SessionMode::Term);
    assert_eq!("upload".parse::<FileKind>().unwrap(), FileKind::Upload);
    assert_eq!("deliverable".parse::<FileKind>().unwrap(), FileKind::Deliverable);
}
