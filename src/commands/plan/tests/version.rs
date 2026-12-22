use super::super::policy::BumpLevel;
use super::super::release_version::ReleaseVersion;
use super::super::tag_format::TagFormat;

fn version(text: &str) -> ReleaseVersion {
    text.parse().expect("release version")
}

#[test]
fn versions_keep_their_spelling_and_release_order() {
    let ordered = [
        "0.1.9",
        "0.2.0-alpha.2",
        "0.2.0-alpha.10",
        "0.2.0-beta.1",
        "0.2.0-rc.1",
        "0.2.0",
        "0.10.0",
        "1.0.0-alpha.1",
        "1.0.0",
    ];
    for text in ordered {
        assert_eq!(version(text).to_string(), text);
    }
    assert!(ordered.map(version).is_sorted());
}

#[test]
fn unsupported_versions_are_refused() {
    for text in [
        "",
        "1.2",
        "1.2.3.4",
        "v1.2.3",
        "01.2.3",
        "1.2.3-alpha",
        "1.2.3-alpha.01",
        "1.2.3-dev.1",
        "1.2.3a1",
        "1.2.3+build",
        "1.2.3 ",
        "1.2.99999999999999999999",
    ] {
        assert!(text.parse::<ReleaseVersion>().is_err(), "{text:?}");
    }
}

#[test]
fn tag_formats_are_alternatives_and_not_aliases() {
    for (format, tag, expected) in [
        (TagFormat::Semver, "v0.2.0", Some("0.2.0")),
        (TagFormat::Semver, "v0.2.0-alpha.12", Some("0.2.0-alpha.12")),
        (TagFormat::Semver, "v0.2.0-beta.2", Some("0.2.0-beta.2")),
        (TagFormat::Semver, "v0.2.0-rc.3", Some("0.2.0-rc.3")),
        (TagFormat::Semver, "v0.2.0a12", None),
        (TagFormat::Pep440, "v0.2.0", Some("0.2.0")),
        (TagFormat::Pep440, "v0.2.0a12", Some("0.2.0-alpha.12")),
        (TagFormat::Pep440, "v0.2.0b2", Some("0.2.0-beta.2")),
        (TagFormat::Pep440, "v0.2.0rc3", Some("0.2.0-rc.3")),
        (TagFormat::Pep440, "v0.2.0-alpha.1", None),
        (TagFormat::Semver, "0.2.0", None),
        (TagFormat::Semver, "v0.2", None),
        (TagFormat::Semver, "v0.2.0.1", None),
        (TagFormat::Semver, "v0.2.0-alpha", None),
        (TagFormat::Semver, "v0.2.0-alpha.1-hotfix", None),
        (TagFormat::Semver, "vnext", None),
    ] {
        let parsed = format.parse_tag(tag).expect("well-formed tag");
        assert_eq!(parsed, expected.map(version), "{format:?} {tag}");
    }
}

#[test]
fn a_version_tag_with_a_leading_zero_is_an_error() {
    for tag in ["v2026.01.2", "v1.2.3-rc.01"] {
        assert!(TagFormat::Semver.parse_tag(tag).is_err(), "{tag}");
    }
}

#[test]
fn levels_compare_against_the_published_baseline() {
    for (release, baseline, level) in [
        ("1.2.4", Some("1.2.3"), BumpLevel::Patch),
        ("1.3.0", Some("1.2.3"), BumpLevel::Minor),
        ("2.0.0", Some("1.2.3"), BumpLevel::Major),
        ("1.0.0", None, BumpLevel::Major),
        ("0.1.0", None, BumpLevel::Minor),
        ("0.0.1", None, BumpLevel::Patch),
        ("0.5.0", Some("0.4.9"), BumpLevel::Minor),
        ("2.0.0", Some("2.0.0-rc.1"), BumpLevel::Major),
        ("1.3.0", Some("1.3.0-rc.1"), BumpLevel::Minor),
        ("1.3.1", Some("1.3.1-rc.1"), BumpLevel::Patch),
        ("1.3.0-rc.2", Some("1.3.0-rc.1"), BumpLevel::Patch),
        ("1.3.0-alpha.1", Some("1.2.3"), BumpLevel::Minor),
        ("2.0.0-alpha.1", Some("1.2.3"), BumpLevel::Major),
    ] {
        assert_eq!(
            version(release).level_after(baseline.map(version)),
            level,
            "{release} after {baseline:?}"
        );
    }
}

#[test]
fn only_minor_and_major_releases_need_approval() {
    for (level, required) in [
        (BumpLevel::None, false),
        (BumpLevel::Patch, false),
        (BumpLevel::Minor, true),
        (BumpLevel::Major, true),
    ] {
        assert_eq!(level.requires_approval(), required, "{level}");
    }
}
