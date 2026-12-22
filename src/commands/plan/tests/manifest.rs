use super::super::manifest::CargoManifest;

#[test]
fn the_root_package_version_wins_over_the_workspace_version() {
    for (manifest, expected) in [
        ("[package]\nversion='1.2.3'", "1.2.3"),
        (
            "[package]\nversion='0.2.0-alpha.19'\n[workspace.package]\nversion='0.7.0'",
            "0.2.0-alpha.19",
        ),
        (
            "[package]\nversion.workspace=true\n[workspace.package]\nversion='0.7.0'",
            "0.7.0",
        ),
        ("[workspace.package]\nversion='0.7.0'", "0.7.0"),
    ] {
        let version = CargoManifest::parse(manifest)
            .and_then(CargoManifest::version)
            .expect("manifest version");
        assert_eq!(version.to_string(), expected, "{manifest}");
    }
}

#[test]
fn manifests_without_a_releasable_version_are_refused() {
    for manifest in [
        "",
        "[package]\nname='example'",
        "[package]\nname='example'\n[workspace.package]\nversion='0.7.0'",
        "[package]\nversion.workspace=false\n[workspace.package]\nversion='0.7.0'",
        "[package]\nversion.workspace=true",
        "[package]\nversion=1",
        "[package]\nversion='1.2'",
        "[workspace]\nmembers=[]",
        "not toml",
    ] {
        let version = CargoManifest::parse(manifest).and_then(CargoManifest::version);
        assert!(version.is_err(), "{manifest:?}");
    }
}
