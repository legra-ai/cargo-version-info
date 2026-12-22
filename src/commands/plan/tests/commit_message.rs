use super::super::commit_message::{
    ChangeImpact,
    CommitMessage,
};

#[test]
fn messages_have_the_impact_of_their_type_and_markers() {
    for (message, impact) in [
        ("fix(core): repair", ChangeImpact::Fix),
        ("build(deps): update serde", ChangeImpact::Fix),
        ("chore(deps): update serde", ChangeImpact::Fix),
        ("test(core): cover it", ChangeImpact::Fix),
        ("revert(core): undo it", ChangeImpact::Fix),
        ("feat(core): add", ChangeImpact::Feature),
        ("docs(core): clarify", ChangeImpact::Unreleased),
        ("style(core): format", ChangeImpact::Unreleased),
        ("ci(core): pin", ChangeImpact::Unreleased),
        (
            "chore(release): prepare 1.2.3\n\nRelease source: abc",
            ChangeImpact::Unreleased,
        ),
        ("chore(release-notes): tidy", ChangeImpact::Fix),
        ("fix(core)!: replace", ChangeImpact::Breaking),
        ("docs(core)!: replace", ChangeImpact::Breaking),
        ("chore(release)!: replace", ChangeImpact::Breaking),
        (
            "fix(core): replace\n\nBREAKING CHANGE: new shape",
            ChangeImpact::Breaking,
        ),
        (
            "fix(core): replace\n\nBREAKING-CHANGE: new shape",
            ChangeImpact::Breaking,
        ),
        (
            "fix(core): keep\n\nThis is no BREAKING CHANGE: it only repairs",
            ChangeImpact::Fix,
        ),
        // The marker belongs to the header's own colon, not to its subject.
        ("fix(core): accept feat(core)!: headers", ChangeImpact::Fix),
        ("fix(a/b.c-d2): x", ChangeImpact::Fix),
    ] {
        let parsed = CommitMessage::parse(message).expect("conventional commit");
        assert_eq!(parsed.impact(), impact, "{message:?}");
    }
}

#[test]
fn messages_that_break_the_shared_header_rule_are_refused() {
    for message in [
        "",
        "Update source",
        "fix: missing scope",
        "oops(core): unknown type",
        "Fix(core): capital type",
        "fix(core): ",
        "fix(core):no space",
        "fix(core):  two spaces",
        "fix(core) : space before colon",
        "fix(core)!!: two marks",
        "fix(): empty scope",
        "fix(Core): capital scope",
        "fix(-core): scope starts with a dash",
        "fix(core api): space in scope",
        "fix(core): trailing space \n\nbody",
        "Merge pull request #1 from example/topic",
    ] {
        assert!(CommitMessage::parse(message).is_err(), "{message:?}");
    }
}

#[test]
fn the_strongest_impact_wins() {
    let impact = [
        "docs(core): clarify",
        "feat(core): add",
        "fix(core): repair",
    ]
    .iter()
    .try_fold(ChangeImpact::default(), |impact, message| {
        impact.including(message)
    })
    .expect("conventional commits");
    assert_eq!(impact, ChangeImpact::Feature);
}
