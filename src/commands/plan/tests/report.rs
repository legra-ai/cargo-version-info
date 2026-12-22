use super::super::decision::{
    ReleasePlan,
    TagName,
    TaggedVersion,
};

fn tag(name: &str, version: &str) -> TaggedVersion {
    TaggedVersion {
        name: TagName::new(name),
        version: version.parse().expect("version"),
        revision: gix::ObjectId::null(gix::hash::Kind::Sha1),
    }
}

#[test]
fn a_plan_is_rendered_in_every_format() {
    let plan = ReleasePlan::tagged(tag("v1.3.0", "1.3.0"), Some(tag("v1.2.3", "1.2.3")));
    let revision = "0".repeat(40);
    assert_eq!(
        serde_json::to_string(&plan).expect("JSON"),
        format!(
            "{{\"release\":true,\"version\":\"1.3.0\",\"bump_level\":\"minor\",\
             \"approval_required\":true,\"baseline_tag\":\"v1.2.3\",\"tag\":\"v1.3.0\",\
             \"revision\":\"{revision}\"}}"
        )
    );
    assert_eq!(
        plan.to_github_actions(),
        format!(
            "release=true\nversion=1.3.0\nbump_level=minor\napproval_required=true\n\
             baseline_tag=v1.2.3\ntag=v1.3.0\nrevision={revision}\n"
        )
    );
    assert_eq!(
        plan.to_text(),
        "Release 1.3.0 (minor), already tagged v1.3.0\nPrevious release: v1.2.3\n\
         Approval: required\n"
    );
}

#[test]
fn absent_facts_are_null_or_empty() {
    let plan = ReleasePlan::nothing_due("0.1.0".parse().expect("version"), None, None);
    assert_eq!(
        serde_json::to_string(&plan).expect("JSON"),
        "{\"release\":false,\"version\":\"0.1.0\",\"bump_level\":\"none\",\
         \"approval_required\":false,\"baseline_tag\":null,\"tag\":null,\"revision\":null}"
    );
    assert!(
        plan.to_github_actions()
            .ends_with("baseline_tag=\ntag=\nrevision=\n")
    );
    assert!(plan.to_text().starts_with("No release is due"));
}
