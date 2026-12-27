use icm_core::{AppEvent, EventSink};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[test]
fn event_names_and_payloads_match_api() {
    let w = AppEvent::WorkspaceChanged {
        epic: Some("api-gateway".into()),
    };
    assert_eq!(w.name(), "workspace://changed");
    assert_eq!(w.payload(), json!({"epic":"api-gateway"}));
    assert_eq!(
        AppEvent::WorkspaceChanged { epic: None }.payload(),
        json!({"epic":null})
    );
    let a = AppEvent::AgentUpdate {
        epic: "e".into(),
        session: "s".into(),
    };
    assert_eq!(a.name(), "agent://update");
    assert_eq!(a.payload(), json!({"epic":"e","session":"s"}));
    let d = AppEvent::TermData {
        term_id: "t1".into(),
        data: b"hi".to_vec(),
    };
    assert_eq!(d.name(), "term://data");
    assert_eq!(d.payload(), json!({"termId":"t1","data":"aGk="}));
    let x = AppEvent::TermExit { term_id: "t1".into() };
    assert_eq!(x.name(), "term://exit");
    assert_eq!(x.payload(), json!({"termId":"t1"}));
}

#[test]
fn sink_receives_events() {
    let got: Arc<Mutex<Vec<String>>> = Arc::default();
    let g = got.clone();
    let sink: EventSink = Arc::new(move |e: AppEvent| g.lock().unwrap().push(e.name().to_string()));
    sink(AppEvent::TermExit { term_id: "x".into() });
    icm_core::noop_sink()(AppEvent::TermExit { term_id: "x".into() });
    assert_eq!(*got.lock().unwrap(), vec!["term://exit".to_string()]);
}

#[test]
fn base64_encodes_all_lengths() {
    assert_eq!(icm_core::base64(b""), "");
    assert_eq!(icm_core::base64(b"f"), "Zg==");
    assert_eq!(icm_core::base64(b"fo"), "Zm8=");
    assert_eq!(icm_core::base64(b"foo"), "Zm9v");
    assert_eq!(icm_core::base64(&[0xff, 0xfe, 0x00, 0x10]), "//4AEA==");
}

#[test]
fn not_implemented_error_text() {
    let e = icm_core::Error::NotImplemented("list_repos");
    assert_eq!(e.to_string(), "not implemented: list_repos");
    let io: icm_core::Error = std::io::Error::new(std::io::ErrorKind::NotFound, "gone").into();
    assert!(io.to_string().contains("gone"));
}
