//! Changelogs of releases.

use crate::fixture::Fixture;

/// A repository with one feature before `first` and one fix before `second`.
async fn two_releases(first: &str, second: &str) -> Fixture {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", first]).await;
    fixture.commit("fix(core): repair the parser").await;
    fixture.git(&["tag", second]).await;
    fixture
}

#[tokio::test]
async fn a_tagged_head_lists_what_came_after_the_previous_version() {
    let fixture = two_releases("v0.0.1", "v0.0.2").await;
    let revision = fixture.git(&["rev-parse", "HEAD"]).await;
    for at in ["HEAD", "v0.0.2", &revision] {
        let changelog = fixture.changelog(&["--at", at]).await;
        assert!(changelog.contains("repair the parser"), "{at}: {changelog}");
        assert!(!changelog.contains("add the parser"), "{at}: {changelog}");
    }
}

#[tokio::test]
async fn an_annotated_tag_counts_as_a_version() {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", "-a", "v0.0.1", "-m", "one"]).await;
    fixture.commit("fix(core): repair the parser").await;
    fixture.git(&["tag", "-a", "v0.0.2", "-m", "two"]).await;
    let changelog = fixture.changelog(&["--at", "HEAD"]).await;
    assert!(changelog.contains("repair the parser"), "{changelog}");
    assert!(!changelog.contains("add the parser"), "{changelog}");
}

#[tokio::test]
async fn the_first_version_lists_everything() {
    let fixture = two_releases("v0.0.1", "v0.0.2").await;
    let changelog = fixture.changelog(&["--at", "v0.0.1"]).await;
    assert!(changelog.contains("add the parser"), "{changelog}");
    assert!(!changelog.contains("repair the parser"), "{changelog}");
}

#[tokio::test]
async fn a_release_without_its_tag_lists_what_came_after_the_previous_version() {
    let fixture = two_releases("v0.0.1", "milestone").await;
    fixture.commit("docs(core): describe the parser").await;
    for at in ["milestone", "HEAD"] {
        let changelog = fixture.changelog(&["--at", at]).await;
        assert!(changelog.contains("repair the parser"), "{at}: {changelog}");
        assert!(!changelog.contains("add the parser"), "{at}: {changelog}");
        assert_eq!(
            changelog.contains("describe the parser"),
            at == "HEAD",
            "{at}: {changelog}"
        );
    }
}

#[tokio::test]
async fn every_spelling_of_a_version_tag_counts_and_other_tags_do_not() {
    for (first, second) in [
        ("v0.1.0a1", "v0.1.0a2"),
        ("v0.1.0rc1", "v0.1.0"),
        ("v0.1.0-alpha.1", "v0.1.0-alpha.2"),
        ("0.1.0", "v0.1.1"),
    ] {
        let fixture = Fixture::empty().await;
        fixture.commit("feat(core): add the parser").await;
        fixture.git(&["tag", first]).await;
        fixture.commit("fix(core): repair the parser").await;
        fixture.git(&["tag", "copyright-transfer"]).await;
        fixture.commit("docs(core): describe the parser").await;
        fixture.git(&["tag", second]).await;
        let changelog = fixture.changelog(&["--at", "HEAD"]).await;
        assert!(
            changelog.contains("repair the parser"),
            "{second}: {changelog}"
        );
        assert!(
            changelog.contains("describe the parser"),
            "{second}: {changelog}"
        );
        assert!(
            !changelog.contains("add the parser"),
            "{second}: {changelog}"
        );
    }
}

#[tokio::test]
async fn only_versions_in_the_history_of_the_release_count() {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", "v0.0.1"]).await;
    fixture.git(&["switch", "-c", "maintenance"]).await;
    fixture.commit("fix(core): repair the old parser").await;
    fixture.git(&["tag", "v0.0.9"]).await;
    fixture.git(&["switch", "main"]).await;
    // The release lists the commits of a merged branch that is older than the
    // previous version, and nothing that the previous version had.
    fixture.git(&["switch", "-c", "writer"]).await;
    fixture.commit("feat(core): add the writer").await;
    fixture.git(&["switch", "main"]).await;
    fixture.commit("fix(core): repair the reader").await;
    fixture.git(&["tag", "v0.0.2"]).await;
    fixture
        .git(&["merge", "--no-ff", "-m", "Merge the writer", "writer"])
        .await;
    fixture.git(&["tag", "v0.1.0"]).await;
    let changelog = fixture.changelog(&["--at", "HEAD"]).await;
    assert!(changelog.contains("add the writer"), "{changelog}");
    for released in ["add the parser", "repair the reader", "old parser"] {
        assert!(!changelog.contains(released), "{released}: {changelog}");
    }
}

/// The heading of the changelog at `at`.
async fn heading(fixture: &Fixture, at: &str) -> String {
    let changelog = fixture.changelog(&["--at", at]).await;
    changelog.lines().next().expect("a heading").to_owned()
}

#[tokio::test]
async fn the_heading_says_the_version_and_not_the_commit() {
    let fixture = two_releases("v0.0.1", "v0.0.2").await;
    let revision = fixture.git(&["rev-parse", "HEAD"]).await;
    for at in ["HEAD", "main", "v0.0.2", &revision] {
        assert_eq!(heading(&fixture, at).await, "# Changelog - v0.0.2", "{at}");
    }
}

#[tokio::test]
async fn a_release_without_its_tag_has_the_version_of_its_manifest() {
    let fixture = Fixture::released("0.0.1", "v0.0.1").await;
    fixture.commit("fix(core): repair the parser").await;
    // This version is released already, and not from this commit.
    assert_eq!(heading(&fixture, "HEAD").await, "# Changelog - HEAD");
    fixture.prepare("0.0.2").await;
    assert_eq!(heading(&fixture, "HEAD").await, "# Changelog - v0.0.2");
}

/// The changelog of a release that has only a commit with `message`.
async fn release_of(message: &str) -> String {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", "v0.0.1"]).await;
    fixture.commit(message).await;
    fixture.git(&["tag", "v0.0.2"]).await;
    let changelog = fixture.changelog(&["--at", "v0.0.2"]).await;
    let (heading, notes) = changelog.split_once("\n\n").expect("a heading");
    assert_eq!(heading, "# Changelog - v0.0.2");
    notes.trim_end().to_owned()
}

#[tokio::test]
async fn the_body_of_a_fix_is_listed_without_attribution() {
    let notes = release_of(
        "fix(core): repair the parser\n\nLong lines are read again.\n\n- even without an end\n\n\
         \u{1F916} Generated with [Claude Code](https://claude.com/claude-code)\n\n---------\n\n\
         Co-authored-by: Example <example@example.invalid>\n\
         Co-Authored-By: Other <other@example.invalid>",
    )
    .await;
    assert!(
        notes.ends_with(
            ": repair the parser\n  Long lines are read again.\n  \n  - even without an end"
        ),
        "{notes}"
    );
}

#[tokio::test]
async fn dependency_updates_have_a_section_without_their_long_bodies() {
    for message in [
        "build(deps): bump example from 1.0.0 to 1.0.1",
        "chore(deps): bump example from 1.0.0 to 1.0.1",
        "build(deps-dev): bump example from 1.0.0 to 1.0.1",
    ] {
        let notes = release_of(&format!("{message}\n\nRelease notes of example")).await;
        assert!(notes.starts_with("## Dependencies\n\n- ["), "{notes}");
        assert!(
            notes.ends_with(": bump example from 1.0.0 to 1.0.1"),
            "{notes}"
        );
    }
}

#[tokio::test]
async fn a_release_of_only_maintenance_says_so() {
    for message in [
        "ci(deps): bump the actions",
        "test(core): cover the parser",
        "chore(release): prepare 0.0.2",
    ] {
        assert_eq!(
            release_of(message).await,
            "No changes for users: maintenance only."
        );
    }
}

#[tokio::test]
async fn a_change_that_is_no_known_maintenance_is_never_left_out() {
    let notes = release_of("Repair the parser").await;
    assert!(notes.starts_with("## Other Changes\n"), "{notes}");
    assert!(notes.ends_with(": Repair the parser"), "{notes}");
    let notes = release_of("build(core)!: require a newer compiler").await;
    assert!(notes.starts_with("## Breaking Changes\n"), "{notes}");
}

#[tokio::test]
async fn a_range_without_commits_says_so() {
    let fixture = two_releases("v0.0.1", "v0.0.2").await;
    assert_eq!(
        fixture.changelog(&["--range", "v0.0.2..HEAD"]).await,
        "# Changelog\n\nNo changes found.\n"
    );
    let changelog = fixture.changelog(&["--range", "v0.0.1..HEAD"]).await;
    assert!(changelog.contains("repair the parser"), "{changelog}");
}
