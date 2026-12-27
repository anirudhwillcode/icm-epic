use icm_gitops::branch_name;

#[test]
fn fills_epic_and_session_placeholders() {
    assert_eq!(
        branch_name("icm/{epic}/{session}", "api-gateway", "s1"),
        "icm/api-gateway/s1"
    );
    assert_eq!(branch_name("feature/X-1-{epic}", "kyc", ""), "feature/X-1-kyc");
}

#[test]
fn appends_session_when_template_has_none_and_session_is_given() {
    // Two worktrees cannot check out the same branch, so a session part is
    // needed. A template without {session} gets "-<session>" at the end.
    assert_eq!(branch_name("feature/{epic}", "kyc", "k1"), "feature/kyc-k1");
}

#[test]
fn empty_session_gives_the_epic_branch() {
    assert_eq!(branch_name("feature/{epic}", "kyc", ""), "feature/kyc");
    assert_eq!(branch_name("icm/{epic}/{session}", "kyc", ""), "icm/kyc");
}
