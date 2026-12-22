use super::super::commit_message::ChangeImpact;
use super::super::decision::{
    ReleasePlan,
    ReleaseSnapshot,
};
use super::super::policy::{
    BreakingChangeBump,
    BumpLevel,
    ReleaseBump,
    ReleasePolicy,
};

const PATCH: ReleaseBump = ReleaseBump::Patch;
const CONVENTIONAL: ReleaseBump = ReleaseBump::Conventional;
const MAJOR: BreakingChangeBump = BreakingChangeBump::Major;
const MINOR: BreakingChangeBump = BreakingChangeBump::Minor;

const DOCS: &str = "docs(core): clarify";
const FIX: &str = "fix(core): repair";
const FEATURE: &str = "feat(core): add";
const BREAKING: &str = "feat(core)!: replace";
const FOOTER: &str = "fix(core): replace\n\nBREAKING CHANGE: new representation";
const PREPARE: &str = "chore(release): prepare the version";

fn snapshot(current: &str, latest: Option<&str>, messages: &[&str]) -> ReleaseSnapshot {
    let impact = messages
        .iter()
        .try_fold(ChangeImpact::default(), |impact, message| {
            impact.including(message)
        })
        .expect("conventional commits");
    ReleaseSnapshot {
        current: current.parse().expect("current version"),
        latest: latest.map(|version| version.parse().expect("latest version")),
        impact,
    }
}

/// Current version, latest tag, commits after it and the version to release.
type Case<'case> = (
    &'case str,
    Option<&'case str>,
    &'case [&'case str],
    Option<&'case str>,
);

fn check(release_bump: ReleaseBump, breaking: BreakingChangeBump, cases: &[Case<'_>]) {
    let policy = ReleasePolicy::new(release_bump, breaking);
    for (current, latest, messages, expected) in cases {
        let planned = snapshot(current, *latest, messages)
            .next_version(policy)
            .expect("release decision")
            .map(|version| version.to_string());
        assert_eq!(
            planned.as_deref(),
            *expected,
            "{current} after {latest:?} with {messages:?}"
        );
    }
}

#[test]
fn patch_is_the_default_policy() {
    assert_eq!(ReleaseBump::default(), PATCH);
    assert_eq!(BreakingChangeBump::default(), MAJOR);
}

#[test]
fn the_patch_policy_caps_features_and_breaking_changes() {
    for breaking in [MAJOR, MINOR] {
        check(
            PATCH,
            breaking,
            &[
                ("0.1.0", Some("0.1.0"), &[FIX], Some("0.1.1")),
                ("0.1.0", Some("0.1.0"), &[FEATURE], Some("0.1.1")),
                ("0.1.0", Some("0.1.0"), &[BREAKING], Some("0.1.1")),
                ("0.1.0", Some("0.1.0"), &[FOOTER], Some("0.1.1")),
                ("0.1.0", Some("0.1.0"), &[FEATURE, BREAKING], Some("0.1.1")),
                ("0.1.0", Some("0.1.0"), &[DOCS], None),
                ("0.1.0", Some("0.1.0"), &[], None),
                // The manifest and the candidate series keep their authority.
                ("0.2.0", Some("0.1.0"), &[BREAKING], Some("0.2.0")),
                (
                    "0.1.1-alpha.1",
                    Some("0.1.1-alpha.1"),
                    &[BREAKING],
                    Some("0.1.1-alpha.2"),
                ),
            ],
        );
    }
}

#[test]
fn the_conventional_policy_follows_the_strongest_change() {
    check(
        CONVENTIONAL,
        MAJOR,
        &[
            ("0.1.1", Some("0.1.1"), &[FIX, DOCS], Some("0.1.2")),
            ("1.2.3", Some("1.2.3"), &[FEATURE, FIX], Some("1.3.0")),
            ("1.2.3", Some("1.2.3"), &[BREAKING, FEATURE], Some("2.0.0")),
            ("1.2.3", Some("1.2.3"), &[FOOTER], Some("2.0.0")),
            ("0.1.1", Some("0.1.1"), &[DOCS, "ci(test): adjust"], None),
            ("0.1.2", Some("0.1.2"), &[], None),
        ],
    );
}

#[test]
fn breaking_changes_can_be_minor_releases() {
    check(
        CONVENTIONAL,
        MINOR,
        &[
            ("0.2.2", Some("0.2.2"), &[BREAKING], Some("0.3.0")),
            ("2.0.3", Some("2.0.3"), &[FOOTER], Some("2.1.0")),
            ("6.1.0", Some("6.1.0"), &[BREAKING], Some("6.2.0")),
            ("6.1.0", Some("6.1.0"), &[FIX], Some("6.1.1")),
            ("6.1.0", Some("6.1.0"), &[FEATURE], Some("6.2.0")),
        ],
    );
}

#[test]
fn prereleases_advance_their_candidate_and_are_only_promoted_deliberately() {
    for breaking in [MAJOR, MINOR] {
        check(
            CONVENTIONAL,
            breaking,
            &[
                (
                    "0.2.0-alpha.1",
                    Some("0.2.0-alpha.1"),
                    &[FIX],
                    Some("0.2.0-alpha.2"),
                ),
                (
                    "0.2.0-beta.9",
                    Some("0.2.0-beta.9"),
                    &[FEATURE],
                    Some("0.2.0-beta.10"),
                ),
                (
                    "6.2.0-rc.1",
                    Some("6.2.0-rc.1"),
                    &[BREAKING],
                    Some("6.2.0-rc.2"),
                ),
                ("0.2.0-alpha.1", Some("0.2.0-alpha.1"), &[DOCS], None),
                (
                    "0.2.0-beta.1",
                    Some("0.2.0-alpha.9"),
                    &[FIX],
                    Some("0.2.0-beta.1"),
                ),
                (
                    "0.2.0",
                    Some("0.2.0-alpha.9"),
                    &["chore(release): promote"],
                    Some("0.2.0"),
                ),
                (
                    "0.3.0-alpha.1",
                    Some("0.2.0"),
                    &[BREAKING],
                    Some("0.3.0-alpha.1"),
                ),
            ],
        );
    }
}

#[test]
fn a_pending_version_never_absorbs_commits_it_did_not_plan() {
    // shacl-structural-model prepared 6.4.6, never published it, and then
    // shipped a later breaking change under that version.
    check(
        CONVENTIONAL,
        MINOR,
        &[
            ("6.4.6", Some("6.4.5"), &[BREAKING, PREPARE], Some("6.5.0")),
            ("6.4.6", Some("6.4.5"), &[FIX, PREPARE], Some("6.4.6")),
        ],
    );
    check(
        CONVENTIONAL,
        MAJOR,
        &[
            ("6.4.6", Some("6.4.5"), &[BREAKING, PREPARE], Some("7.0.0")),
            ("6.4.6", Some("6.4.5"), &[FEATURE, PREPARE], Some("6.5.0")),
            ("0.1.2", Some("0.1.1"), &[FIX], Some("0.1.2")),
        ],
    );
}

#[test]
fn a_raised_manifest_and_a_first_release_use_the_manifest_version() {
    for release_bump in [PATCH, CONVENTIONAL] {
        check(
            release_bump,
            MAJOR,
            &[
                ("0.2.0", Some("0.1.1"), &[PREPARE], Some("0.2.0")),
                ("0.2.0", Some("0.1.1"), &[], Some("0.2.0")),
                ("0.1.0", None, &[FEATURE], Some("0.1.0")),
                ("0.1.0", None, &[], Some("0.1.0")),
            ],
        );
    }
}

#[test]
fn a_manifest_behind_the_latest_tag_is_refused() {
    for (current, latest) in [("0.1.0", "0.1.1"), ("0.2.0-alpha.1", "0.2.0")] {
        let error = snapshot(current, Some(latest), &[FIX])
            .next_version(ReleasePolicy::default())
            .expect_err("a manifest behind its tag");
        assert!(error.to_string().contains("behind the latest release tag"));
    }
}

#[test]
fn deliberate_minor_and_major_releases_report_that_they_need_approval() {
    for (current, latest, level, approval) in [
        ("1.2.3", Some("1.2.3"), BumpLevel::Patch, false),
        ("1.3.0", Some("1.2.3"), BumpLevel::Minor, true),
        ("2.0.0", Some("1.2.3"), BumpLevel::Major, true),
        ("1.3.0", Some("1.3.0-rc.1"), BumpLevel::Minor, true),
        ("0.0.1", None, BumpLevel::Patch, false),
        ("0.1.0", None, BumpLevel::Minor, true),
    ] {
        let plan = ReleasePlan::next(
            snapshot(current, latest, &[BREAKING]),
            ReleasePolicy::default(),
            None,
            None,
        )
        .expect("release plan");
        assert!(plan.release);
        assert_eq!(plan.bump_level, level, "{current} after {latest:?}");
        assert_eq!(plan.approval_required, approval);
    }
}

#[test]
fn nothing_due_keeps_the_current_version() {
    let plan = ReleasePlan::next(
        snapshot("1.2.3", Some("1.2.3"), &[DOCS]),
        ReleasePolicy::default(),
        None,
        None,
    )
    .expect("release plan");
    assert!(!plan.release);
    assert_eq!(plan.version.to_string(), "1.2.3");
    assert_eq!(plan.bump_level, BumpLevel::None);
    assert!(!plan.approval_required);
}
