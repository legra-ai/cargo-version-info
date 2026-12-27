//! Changelogs of releases whose tag exists already.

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
async fn a_revision_without_a_version_tag_lists_what_came_after_it() {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", "milestone"]).await;
    fixture.commit("fix(core): repair the parser").await;
    let changelog = fixture.changelog(&["--at", "milestone"]).await;
    assert!(changelog.contains("repair the parser"), "{changelog}");
    assert!(!changelog.contains("add the parser"), "{changelog}");
    let changelog = fixture.changelog(&["--at", "HEAD"]).await;
    assert!(!changelog.contains("the parser"), "{changelog}");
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

#[tokio::test]
async fn the_body_of_a_fix_is_listed() {
    let fixture = Fixture::empty().await;
    fixture.commit("feat(core): add the parser").await;
    fixture.git(&["tag", "v0.0.1"]).await;
    fixture
        .commit("fix(core): repair the parser\n\nLong lines are read again.")
        .await;
    fixture.git(&["tag", "v0.0.2"]).await;
    let changelog = fixture.changelog(&["--at", "HEAD"]).await;
    assert!(
        changelog.contains("Long lines are read again."),
        "{changelog}"
    );
}
