use icm_core::{Config, Ctx};
use std::path::{Path, PathBuf};

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let v: Vec<(String, String)> = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    move |k: &str| v.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone())
}

#[test]
fn defaults_use_home_dirs() {
    let c = Config::load_with(&env_of(&[]), Path::new("/home/u")).unwrap();
    assert_eq!(c.home, PathBuf::from("/home/u/.icm"));
    assert_eq!(c.root, PathBuf::from("/home/u/ICM"));
    assert_eq!(c.branch_template, "feature/{epic}");
    assert_eq!(c.pr_base, "dev");
    assert_eq!(c.claude_bin, "claude");
    assert_eq!(c.theme, "system");
}

#[test]
fn theme_round_trips_and_save_leaves_no_temp_files() {
    let t = tempfile::tempdir().unwrap();
    let env = env_of(&[("ICM_HOME", t.path().to_str().unwrap())]);
    let mut c = Config::load_with(&env, Path::new("/home/u")).unwrap();
    c.theme = "dark".into();
    c.save().unwrap();
    c.save().unwrap();
    let names: Vec<String> = std::fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec!["config.json".to_string()],
        "atomic save leaves only config.json"
    );
    let back = Config::load_with(&env, Path::new("/home/u")).unwrap();
    assert_eq!(back.theme, "dark");
}

#[test]
fn bad_config_json_is_an_invalid_error() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.json"), "{ nope").unwrap();
    let env = env_of(&[("ICM_HOME", t.path().to_str().unwrap())]);
    let e = Config::load_with(&env, Path::new("/home/u")).unwrap_err();
    assert!(e.to_string().starts_with("invalid input:"), "{e}");
}

#[test]
fn env_overrides_home_and_root() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("h");
    let root = t.path().join("r");
    let env = env_of(&[
        ("ICM_HOME", home.to_str().unwrap()),
        ("ICM_ROOT", root.to_str().unwrap()),
    ]);
    let c = Config::load_with(&env, Path::new("/nowhere")).unwrap();
    assert_eq!(c.home, home);
    assert_eq!(c.root, root);
}

#[test]
fn save_then_load_round_trips_without_home() {
    let t = tempfile::tempdir().unwrap();
    let env = env_of(&[("ICM_HOME", t.path().to_str().unwrap())]);
    let mut c = Config::load_with(&env, Path::new("/home/u")).unwrap();
    c.branch_template = "feature/{epic}".into();
    c.pr_base = "dev".into();
    c.root = PathBuf::from("~/work/ICM");
    c.save().unwrap();
    let raw = std::fs::read_to_string(t.path().join("config.json")).unwrap();
    assert!(!raw.contains("\"home\""), "home is not saved: {raw}");
    let back = Config::load_with(&env, Path::new("/home/u")).unwrap();
    assert_eq!(back.branch_template, "feature/{epic}");
    assert_eq!(back.pr_base, "dev");
    assert_eq!(back.root, PathBuf::from("/home/u/work/ICM"), "tilde is expanded");
    assert_eq!(back.home, t.path());
}

#[test]
fn icm_root_env_wins_over_file() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.json"), r#"{"root":"/from/file","prBase":"dev"}"#).unwrap();
    let env = env_of(&[("ICM_HOME", t.path().to_str().unwrap()), ("ICM_ROOT", "/from/env")]);
    let c = Config::load_with(&env, Path::new("/home/u")).unwrap();
    assert_eq!(c.root, PathBuf::from("/from/env"));
    assert_eq!(c.pr_base, "dev");
    assert_eq!(c.claude_bin, "claude", "missing keys keep defaults");
}

#[test]
fn bad_config_file_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("config.json"), "{not json").unwrap();
    let env = env_of(&[("ICM_HOME", t.path().to_str().unwrap())]);
    assert!(Config::load_with(&env, Path::new("/home/u")).is_err());
}

#[test]
fn ctx_paths_and_id_checks() {
    let c = Config::defaults(PathBuf::from("/h/.icm"), PathBuf::from("/w/ICM"));
    let ctx = Ctx::new(c, icm_core::noop_sink());
    assert_eq!(ctx.epics_dir(), PathBuf::from("/w/ICM/epics"));
    assert_eq!(
        ctx.epic_dir("api-gateway").unwrap(),
        PathBuf::from("/w/ICM/epics/api-gateway")
    );
    assert_eq!(ctx.worktrees_dir(), PathBuf::from("/h/.icm/worktrees"));
    for bad in ["", "..", "../x", "a/b", ".hidden", "a\\b", "a b"] {
        assert!(ctx.epic_dir(bad).is_err(), "{bad:?} must be rejected");
    }
    assert!(icm_core::valid_id("report-v3_2.x"));
}

#[test]
fn file_names_are_checked() {
    assert!(icm_core::valid_file_name("Architecture deck.pptx"));
    for bad in ["", ".", "..", "a/b", "../x", "a\\b", "a\0b"] {
        assert!(!icm_core::valid_file_name(bad), "{bad:?} must be rejected");
    }
}

#[test]
fn user_home_uses_home_then_userprofile() {
    use icm_core::user_home_from;
    use std::path::PathBuf;
    let both = |k: &str| match k {
        "HOME" => Some("/h".to_string()),
        "USERPROFILE" => Some("C:\\Users\\a".to_string()),
        _ => None,
    };
    assert_eq!(user_home_from(&both), PathBuf::from("/h"));
    let win = |k: &str| (k == "USERPROFILE").then(|| "C:\\Users\\a".to_string());
    assert_eq!(user_home_from(&win), PathBuf::from("C:\\Users\\a"));
    let empty_home = |k: &str| match k {
        "HOME" => Some(String::new()),
        "USERPROFILE" => Some("C:\\Users\\a".to_string()),
        _ => None,
    };
    assert_eq!(user_home_from(&empty_home), PathBuf::from("C:\\Users\\a"));
    assert_eq!(user_home_from(&|_: &str| None), PathBuf::from("."));
}
