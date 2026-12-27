//! Release plans of real git histories.

mod changelog;
mod fixture;

use async_fs_io::read_string_bounded;
use fixture::{
    Fixture,
    Plan,
};

#[tokio::test]
async fn automatic_releases_are_patches_unless_the_policy_is_chosen() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    fixture.commit("feat(core)!: replace representation").await;
    let revision = fixture.git(&["rev-parse", "HEAD"]).await;
    assert_eq!(
        fixture.plan(&[]).await,
        Plan {
            release: true,
            version: "1.2.4".to_owned(),
            bump_level: "patch".to_owned(),
            approval_required: false,
            baseline_tag: Some("v1.2.3".to_owned()),
            tag: None,
            revision: Some(revision),
        }
    );
    for (breaking, version, level) in [("major", "2.0.0", "major"), ("minor", "1.3.0", "minor")] {
        let plan = fixture
            .plan(&[
                "--release-bump",
                "conventional",
                "--breaking-change-bump",
                breaking,
            ])
            .await;
        assert_eq!(
            (plan.version.as_str(), plan.bump_level.as_str()),
            (version, level)
        );
        assert!(plan.approval_required);
    }
}

#[tokio::test]
async fn planning_changes_nothing() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    fixture.commit("fix(core): repair").await;
    let before = fixture.git(&["for-each-ref"]).await;
    assert!(fixture.plan(&[]).await.release);
    assert_eq!(fixture.git(&["for-each-ref"]).await, before);
    assert_eq!(fixture.git(&["status", "--porcelain"]).await, "");
}

#[tokio::test]
async fn only_merged_version_tags_are_a_baseline_and_the_highest_wins() {
    let fixture = Fixture::released("1.10.0", "v1.10.0").await;
    fixture.git(&["tag", "v1.9.0"]).await;
    fixture
        .git(&["tag", "-a", "v1.9.1", "-m", "Annotated"])
        .await;
    fixture.git(&["tag", "vnext"]).await;
    fixture.git(&["tag", "v2.0.0-hotfix"]).await;
    fixture.git(&["tag", "9.9.9"]).await;
    fixture.git(&["switch", "-c", "other"]).await;
    fixture.commit("feat(core): elsewhere").await;
    fixture.git(&["tag", "v3.0.0"]).await;
    fixture.git(&["switch", "main"]).await;
    let plan = fixture.plan(&[]).await;
    assert!(!plan.release);
    assert_eq!(plan.version, "1.10.0");
    assert_eq!(plan.baseline_tag.as_deref(), Some("v1.10.0"));
}

#[tokio::test]
async fn annotated_tags_are_a_baseline() {
    let fixture = Fixture::empty().await;
    fixture.prepare("1.2.3").await;
    fixture
        .git(&["tag", "-a", "v1.2.3", "-m", "Release 1.2.3"])
        .await;
    fixture.commit("fix(core): repair").await;
    assert_eq!(fixture.plan(&[]).await.version, "1.2.4");
}

#[tokio::test]
async fn a_pending_version_is_planned_again_from_the_last_tag() {
    let fixture = Fixture::released("6.4.5", "v6.4.5").await;
    fixture.commit("fix(model): repair").await;
    fixture.prepare("6.4.6").await;
    let policy = [
        "--release-bump",
        "conventional",
        "--breaking-change-bump",
        "minor",
    ];
    assert_eq!(fixture.plan(&policy).await.version, "6.4.6");
    fixture.commit("feat(model)!: replace representation").await;
    let plan = fixture.plan(&policy).await;
    assert_eq!(plan.version, "6.5.0");
    assert_eq!(plan.baseline_tag.as_deref(), Some("v6.4.5"));
}

#[tokio::test]
async fn a_manifest_behind_its_tag_is_refused() {
    let fixture = Fixture::released("1.2.3", "v1.2.4").await;
    let error = fixture.refusal(&[]).await;
    assert!(
        error.contains("behind the latest release tag 1.2.4"),
        "{error}"
    );
}

#[tokio::test]
async fn a_first_release_starts_where_the_manifest_was_added() {
    let fixture = Fixture::empty().await;
    fixture
        .commit_file("README.md", "example", "Initial project setup")
        .await;
    fixture.prepare("0.0.1").await;
    fixture.commit("fix(codec): validate records").await;
    let plan = fixture.plan(&[]).await;
    assert_eq!(plan.version, "0.0.1");
    assert_eq!(plan.bump_level, "patch");
    assert_eq!(plan.baseline_tag, None);
    fixture.commit("No valid header").await;
    let error = fixture.refusal(&[]).await;
    assert!(
        error.contains("Conventional Commit required: 'No valid header'"),
        "{error}"
    );
}

#[tokio::test]
async fn a_first_release_starts_at_the_oldest_addition_of_a_restored_manifest() {
    let fixture = Fixture::empty().await;
    fixture.commit_file("README.md", "example", "Setup").await;
    fixture.prepare("0.0.1").await;
    fixture.commit("Not conventional").await;
    fixture.git(&["rm", "Cargo.toml"]).await;
    fixture.commit("fix(core): remove the manifest").await;
    fixture.prepare("0.0.2").await;
    let error = fixture.refusal(&[]).await;
    assert!(error.contains("'Not conventional'"), "{error}");
}

#[tokio::test]
async fn a_first_release_checks_the_commit_that_added_the_manifest() {
    let fixture = Fixture::empty().await;
    let manifest = "[package]\nname='example'\nversion='0.0.1'\n";
    fixture
        .commit_file("Cargo.toml", manifest, "Add the package")
        .await;
    let error = fixture.refusal(&[]).await;
    assert!(error.contains("'Add the package'"), "{error}");
}

#[tokio::test]
async fn only_a_first_release_skips_merge_commits() {
    let fixture = Fixture::empty().await;
    fixture.prepare("0.0.1").await;
    fixture.merge("docs(codec): describe it").await;
    assert_eq!(fixture.plan(&[]).await.version, "0.0.1");

    let tagged = Fixture::released("0.0.1", "v0.0.1").await;
    tagged.merge("fix(codec): validate records").await;
    let error = tagged.refusal(&[]).await;
    assert!(error.contains("'Merge pull request #1'"), "{error}");

    fixture.merge("Describe it without a header").await;
    let error = fixture.refusal(&[]).await;
    assert!(error.contains("'Describe it without a header'"), "{error}");
}

#[tokio::test]
async fn an_uncommitted_manifest_has_no_first_release() {
    let fixture = Fixture::empty().await;
    fixture
        .commit_file("README.md", "example", "docs(readme): describe")
        .await;
    fixture
        .write("Cargo.toml", "[package]\nname='example'\nversion='0.0.1'\n")
        .await;
    let error = fixture.refusal(&[]).await;
    assert!(error.contains("Cannot find the first addition"), "{error}");
}

#[tokio::test]
async fn another_manifest_is_planned_from_an_explicit_version() {
    let fixture = Fixture::empty().await;
    fixture
        .commit_file("README.md", "example", "Initial project setup")
        .await;
    fixture
        .commit_file(
            "pyproject.toml",
            "[project]\nname='example'\nversion='0.6.1a2'\n",
            "chore(release): prepare 0.6.1a2",
        )
        .await;
    let args = [
        "--manifest-path",
        "pyproject.toml",
        "--current",
        "0.6.1-alpha.2",
        "--tag-format",
        "pep440",
    ];
    let first = fixture.plan(&args).await;
    assert_eq!(first.version, "0.6.1-alpha.2");
    assert_eq!(first.bump_level, "minor");
    assert!(first.approval_required);

    fixture.git(&["tag", "v0.6.1a2"]).await;
    fixture.commit("feat(core)!: replace").await;
    let next = fixture.plan(&args).await;
    assert_eq!(next.version, "0.6.1-alpha.3");
    assert_eq!(next.bump_level, "patch");
    assert_eq!(next.baseline_tag.as_deref(), Some("v0.6.1a2"));
}

#[tokio::test]
async fn an_unfinished_tagged_release_is_described_despite_later_commits() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    fixture.prepare("1.3.0").await;
    fixture.git(&["tag", "v1.3.0"]).await;
    let revision = fixture.git(&["rev-parse", "HEAD"]).await;
    fixture.commit("A later commit without a header").await;
    assert_eq!(
        fixture.plan(&["--tagged"]).await,
        Plan {
            release: true,
            version: "1.3.0".to_owned(),
            bump_level: "minor".to_owned(),
            approval_required: true,
            baseline_tag: Some("v1.2.3".to_owned()),
            tag: Some("v1.3.0".to_owned()),
            revision: Some(revision),
        }
    );
}

#[tokio::test]
async fn an_untagged_repository_has_no_tagged_release() {
    let fixture = Fixture::empty().await;
    fixture.prepare("0.1.0").await;
    let plan = fixture.plan(&["--tagged"]).await;
    assert!(!plan.release);
    assert_eq!(plan.tag, None);
}

#[tokio::test]
async fn messages_are_planned_without_a_repository() {
    let fixture = Fixture::directory().await;
    let args = [
        "--current",
        "1.2.3",
        "--latest",
        "1.2.3",
        "--messages",
        "messages.json",
    ];
    for (messages, release) in [
        (r#"["fix(core): repair","docs(core): clarify"]"#, true),
        (r#"["docs(core): clarify"]"#, false),
        ("[]", false),
    ] {
        fixture.write("messages.json", messages).await;
        assert_eq!(fixture.plan(&args).await.release, release, "{messages}");
    }
    fixture.write("messages.json", r#"["Update source"]"#).await;
    let error = fixture.refusal(&args).await;
    assert!(error.contains("Conventional Commit required"), "{error}");
}

#[tokio::test]
async fn github_actions_output_is_appended() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    fixture.write("output.txt", "earlier=kept\n").await;
    let output = fixture
        .run(&[
            "--format",
            "github-actions",
            "--github-output",
            "output.txt",
        ])
        .await;
    assert!(output.status.success(), "{output:?}");
    let written = read_string_bounded(fixture.path().join("output.txt"), 64 * 1024)
        .await
        .expect("output file");
    assert!(
        written.starts_with("earlier=kept\nrelease=false\nversion=1.2.3\n"),
        "{written}"
    );
}

#[tokio::test]
async fn planning_does_not_need_the_key_of_an_encrypted_environment_file() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    fixture.write(".env", "TOKEN=ENC[AGE:b64:AAAA]\n").await;
    assert!(!fixture.plan(&[]).await.release);
}

#[tokio::test]
async fn unknown_policies_are_refused_and_never_defaulted() {
    let fixture = Fixture::released("1.2.3", "v1.2.3").await;
    for args in [
        ["--release-bump", "minor"],
        ["--release-bump", ""],
        ["--breaking-change-bump", "patch"],
        ["--tag-format", "typo"],
        ["--format", "yaml"],
    ] {
        fixture.refusal(&args).await;
    }
}
