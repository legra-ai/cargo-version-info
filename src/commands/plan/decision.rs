//! The release decision: pure code over a snapshot of the repository.

use anyhow::{
    Result,
    bail,
};
use serde::Serialize;

use super::commit_message::ChangeImpact;
use super::policy::{
    BumpLevel,
    ReleasePolicy,
};
use super::release_version::ReleaseVersion;

/// Name of an existing version tag.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(super) struct TagName(String);

impl TagName {
    pub(super) fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Full identifier of a commit.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(super) struct Revision(String);

impl Revision {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<gix::ObjectId> for Revision {
    fn from(id: gix::ObjectId) -> Self {
        Self(id.to_string())
    }
}

/// A version tag that is merged into the planned revision.
#[derive(Clone, Debug)]
pub(super) struct TaggedVersion {
    pub(super) name: TagName,
    pub(super) version: ReleaseVersion,
    pub(super) revision: gix::ObjectId,
}

/// Everything the next release depends on.
#[derive(Clone, Copy, Debug)]
pub(super) struct ReleaseSnapshot {
    /// Version in the manifest.
    pub(super) current: ReleaseVersion,
    /// Highest merged version tag.
    pub(super) latest: Option<ReleaseVersion>,
    /// Strongest impact of the commits after that tag.
    pub(super) impact: ChangeImpact,
}

impl ReleaseSnapshot {
    /// The version to release, or `None` when no release is due.
    ///
    /// # Errors
    ///
    /// Returns an error when the manifest is behind the latest version tag.
    pub(super) fn next_version(self, policy: ReleasePolicy) -> Result<Option<ReleaseVersion>> {
        let Some(latest) = self.latest else {
            return Ok(Some(self.current));
        };
        if self.current < latest {
            bail!(
                "Manifest version {} is behind the latest release tag {latest}",
                self.current
            );
        }
        let planned = latest.successor(policy.level(self.impact));
        if self.current == latest {
            return Ok(planned);
        }
        if self.current.is_prerelease() {
            return Ok(Some(self.current));
        }
        // A higher stable manifest is either a deliberate bump or a pending
        // version that was never published. Either way it must cover every
        // commit since the latest tag, so it never absorbs commits that need a
        // higher version than the one it planned.
        Ok(planned.max(Some(self.current)))
    }
}

/// A release decision.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub(super) struct ReleasePlan {
    /// Whether a release is due.
    pub(super) release: bool,
    /// Version to release, or the current version when no release is due.
    pub(super) version: ReleaseVersion,
    /// Size of the release relative to the baseline tag.
    pub(super) bump_level: BumpLevel,
    /// Whether the owner must approve the release.
    pub(super) approval_required: bool,
    /// Version tag that the release follows.
    pub(super) baseline_tag: Option<TagName>,
    /// Existing tag of the release, when it was tagged but not finished.
    pub(super) tag: Option<TagName>,
    /// Commit that was planned, or that the existing tag names.
    pub(super) revision: Option<Revision>,
}

impl ReleasePlan {
    /// Plan the release after the latest version tag.
    ///
    /// # Errors
    ///
    /// Returns an error when the manifest is behind the latest version tag.
    pub(super) fn next(
        snapshot: ReleaseSnapshot,
        policy: ReleasePolicy,
        baseline_tag: Option<TagName>,
        revision: Option<Revision>,
    ) -> Result<Self> {
        Ok(match snapshot.next_version(policy)? {
            Some(version) => {
                let bump_level = version.level_after(snapshot.latest);
                Self {
                    release: true,
                    version,
                    bump_level,
                    approval_required: bump_level.requires_approval(),
                    baseline_tag,
                    tag: None,
                    revision,
                }
            }
            None => Self::nothing_due(snapshot.current, baseline_tag, revision),
        })
    }

    /// Describe the release of an existing tag, which follows `baseline`.
    pub(super) fn tagged(tagged: TaggedVersion, baseline: Option<TaggedVersion>) -> Self {
        let bump_level = tagged
            .version
            .level_after(baseline.as_ref().map(|tag| tag.version));
        Self {
            release: true,
            version: tagged.version,
            bump_level,
            approval_required: bump_level.requires_approval(),
            baseline_tag: baseline.map(|tag| tag.name),
            tag: Some(tagged.name),
            revision: Some(tagged.revision.into()),
        }
    }

    /// The plan when there is nothing to release.
    pub(super) fn nothing_due(
        current: ReleaseVersion,
        baseline_tag: Option<TagName>,
        revision: Option<Revision>,
    ) -> Self {
        Self {
            release: false,
            version: current,
            bump_level: BumpLevel::None,
            approval_required: false,
            baseline_tag,
            tag: None,
            revision,
        }
    }
}
