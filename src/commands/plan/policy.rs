//! Policies that turn the impact of the merged changes into a bump level.

use std::fmt;

use clap::ValueEnum;
use serde::Serialize;

use super::commit_message::ChangeImpact;

/// How far an automatic release may raise the version.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ReleaseBump {
    /// Every releasable change, breaking changes included, is a patch.
    #[default]
    Patch,
    /// Features raise the minor version, breaking changes the part that the
    /// breaking-change policy selects.
    Conventional,
}

/// Version part that a breaking change raises under
/// [`ReleaseBump::Conventional`].
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BreakingChangeBump {
    /// A breaking change is a major release.
    #[default]
    Major,
    /// A breaking change is a minor release, for projects without users yet.
    Minor,
}

/// Size of a release relative to the release before it.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub(super) enum BumpLevel {
    /// Nothing to release.
    None,
    /// `X.Y.Z+1`, or the next candidate of a prerelease.
    Patch,
    /// `X.Y+1.0`
    Minor,
    /// `X+1.0.0`
    Major,
}

impl BumpLevel {
    /// Minor and major releases need the owner's explicit approval.
    pub(super) fn requires_approval(self) -> bool {
        self >= Self::Minor
    }
}

impl fmt::Display for BumpLevel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::None => "none",
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        })
    }
}

/// The complete version policy of a repository.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ReleasePolicy {
    release_bump: ReleaseBump,
    breaking_change_bump: BreakingChangeBump,
}

impl ReleasePolicy {
    pub(super) fn new(release_bump: ReleaseBump, breaking_change_bump: BreakingChangeBump) -> Self {
        Self {
            release_bump,
            breaking_change_bump,
        }
    }

    /// The bump level for changes whose strongest impact is `impact`.
    pub(super) fn level(self, impact: ChangeImpact) -> BumpLevel {
        match (impact, self.release_bump, self.breaking_change_bump) {
            (ChangeImpact::Unreleased, ..) => BumpLevel::None,
            (ChangeImpact::Fix, ..) | (_, ReleaseBump::Patch, _) => BumpLevel::Patch,
            (ChangeImpact::Feature, ..)
            | (ChangeImpact::Breaking, _, BreakingChangeBump::Minor) => BumpLevel::Minor,
            (ChangeImpact::Breaking, _, BreakingChangeBump::Major) => BumpLevel::Major,
        }
    }
}
