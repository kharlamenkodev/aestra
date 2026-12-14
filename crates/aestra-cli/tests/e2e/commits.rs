use super::fixtures::{CommitMessage, CommitResult};

#[test]
fn accepts_a_feature_subject() {
    assert_eq!(
        CommitMessage::new("feat: evaluate an urban macrocell link\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "a feature subject must be accepted",
    );
}

#[test]
fn accepts_a_scoped_breaking_change() {
    assert_eq!(
        CommitMessage::new("fix(antenna)!: correct polarization alignment\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "a scoped breaking-change marker must be accepted",
    );
}

#[test]
fn accepts_a_breaking_change_footer() {
    assert_eq!(
        CommitMessage::new("refactor(core): revise path coordinates\n\nBREAKING CHANGE: inputs now use zenith angles.\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "the breaking-change footer must be accepted",
    );
}

#[test]
fn accepts_a_body_and_issue_footer() {
    assert_eq!(
        CommitMessage::new("docs(validation): explain the 38.901 reference case\n\nRecord all reference assumptions.\n\nRefs: #418\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "a body and issue footer must be accepted",
    );
}

#[test]
fn accepts_a_custom_conventional_type() {
    assert_eq!(
        CommitMessage::new("calibration(channel): pin the LOS fixture\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "Conventional Commits permits additional types",
    );
}

#[test]
fn accepts_editor_comments_after_a_conventional_subject() {
    assert_eq!(
        CommitMessage::new("test(cli): exercise a detached job\n\n# Git editor instructions\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(0),
        "editor comments must not invalidate a conventional subject",
    );
}

#[test]
fn rejects_an_unstructured_subject() {
    assert_eq!(
        CommitMessage::new("updated antenna behavior\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "an unstructured subject must block the commit",
    );
}

#[test]
fn rejects_a_missing_type_separator() {
    assert_eq!(
        CommitMessage::new("feat introduce geometric steering\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "a missing type separator must block the commit",
    );
}

#[test]
fn rejects_an_empty_description() {
    assert_eq!(
        CommitMessage::new("fix: \n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "an empty description must block the commit",
    );
}

#[test]
fn rejects_an_unclosed_scope() {
    assert_eq!(
        CommitMessage::new("feat(array: evaluate a sidelobe\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "an unclosed scope must block the commit",
    );
}

#[test]
fn rejects_a_body_without_a_blank_separator() {
    assert_eq!(
        CommitMessage::new("fix(noise): correct the temperature unit\nexplain the correction\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "a body requires a blank separator",
    );
}

#[test]
fn rejects_an_automatic_merge_subject() {
    assert_eq!(
        CommitMessage::new("Merge branch 'antenna-study'\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "merge commits receive no convention exemption",
    );
}

#[test]
fn rejects_an_autosquash_subject() {
    assert_eq!(
        CommitMessage::new("fixup! feat(ue): configure the receive array\n")
            .status()
            .expect("execute an isolated Git commit with the repository hook"),
        Some(1),
        "temporary fixup subjects receive no convention exemption",
    );
}
