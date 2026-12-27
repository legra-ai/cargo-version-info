//! Versions that a release can have.

use std::fmt;
use std::str::FromStr;

use anyhow::{
    Context,
    Result,
    bail,
};
use serde::{
    Serialize,
    Serializer,
};

use super::policy::BumpLevel;
use super::tag_format::TagFormat;

/// A semantic version with an optional numeric alpha, beta or rc candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::commands) struct ReleaseVersion {
    major: u64,
    minor: u64,
    patch: u64,
    stage: Stage,
}

/// Maturity of a version, in release order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    Alpha(u64),
    Beta(u64),
    Rc(u64),
    Stable,
}

impl ReleaseVersion {
    pub(super) fn new(major: u64, minor: u64, patch: u64, stage: Stage) -> Self {
        Self {
            major,
            minor,
            patch,
            stage,
        }
    }

    pub(super) fn is_prerelease(self) -> bool {
        self.stage != Stage::Stable
    }

    /// The version after this one, or `None` when there is nothing to release.
    ///
    /// A prerelease only advances its candidate number: changing its channel or
    /// promoting it is a deliberate manifest change.
    pub(super) fn successor(self, level: BumpLevel) -> Option<Self> {
        let Self {
            major,
            minor,
            patch,
            stage,
        } = self;
        let stage = match stage {
            Stage::Alpha(candidate) => Stage::Alpha(candidate + 1),
            Stage::Beta(candidate) => Stage::Beta(candidate + 1),
            Stage::Rc(candidate) => Stage::Rc(candidate + 1),
            Stage::Stable => Stage::Stable,
        };
        match level {
            BumpLevel::None => None,
            _ if self.is_prerelease() => Some(Self { stage, ..self }),
            BumpLevel::Patch => Some(Self::new(major, minor, patch + 1, stage)),
            BumpLevel::Minor => Some(Self::new(major, minor + 1, 0, stage)),
            BumpLevel::Major => Some(Self::new(major + 1, 0, 0, stage)),
        }
    }

    /// Classify a release of this version after the release of `baseline`.
    ///
    /// Without a baseline this is the first release, compared against `0.0.0`.
    pub(super) fn level_after(self, baseline: Option<Self>) -> BumpLevel {
        let baseline = baseline.unwrap_or(Self::new(0, 0, 0, Stage::Stable));
        // Promoting a prerelease baseline to its stable X.0.0 or X.Y.0 is itself
        // that major or minor release.
        let promotion = !self.is_prerelease() && baseline.is_prerelease();
        let promotes_major = promotion && self.major > 0 && (self.minor, self.patch) == (0, 0);
        let promotes_minor = promotion && self.minor > 0 && self.patch == 0;
        if self.major > baseline.major || promotes_major {
            BumpLevel::Major
        } else if (self.major, self.minor) > (baseline.major, baseline.minor) || promotes_minor {
            BumpLevel::Minor
        } else {
            BumpLevel::Patch
        }
    }
}

impl FromStr for ReleaseVersion {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        match TagFormat::Semver
            .parse_version(text)
            .with_context(|| format!("Invalid version '{text}'"))?
        {
            Some(version) => Ok(version),
            None => bail!(
                "Expected a semantic version with an optional alpha, beta or rc candidate, \
                 got '{text}'"
            ),
        }
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.stage {
            Stage::Alpha(candidate) => write!(formatter, "-alpha.{candidate}"),
            Stage::Beta(candidate) => write!(formatter, "-beta.{candidate}"),
            Stage::Rc(candidate) => write!(formatter, "-rc.{candidate}"),
            Stage::Stable => Ok(()),
        }
    }
}

impl Serialize for ReleaseVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
