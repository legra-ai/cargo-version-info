//! Spellings of the version tags in a repository.

use anyhow::{
    Context,
    Result,
    ensure,
};
use clap::ValueEnum;

use super::release_version::{
    ReleaseVersion,
    Stage,
};

/// Spelling of the prerelease part of a version tag.
///
/// The spellings are alternatives, not aliases: a tag in the other spelling is
/// not a version tag.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TagFormat {
    /// `v1.2.3-alpha.1`
    #[default]
    Semver,
    /// `v1.2.3a1`
    Pep440,
}

/// Prerelease channel of a version, before its candidate number is known.
type Channel = fn(u64) -> Stage;

impl TagFormat {
    /// First character of every version tag.
    pub(super) const PREFIX: &'static str = "v";

    /// The version that a tag names, or `None` for any other tag.
    ///
    /// # Errors
    ///
    /// A tag that has the shape of a version but not a valid number, such as
    /// `v1.02.3`, is an error rather than an ignored tag.
    pub(super) fn parse_tag(self, tag: &str) -> Result<Option<ReleaseVersion>> {
        match tag.strip_prefix(Self::PREFIX) {
            Some(version) => self
                .parse_version(version)
                .with_context(|| format!("Invalid version tag '{tag}'")),
            None => Ok(None),
        }
    }

    /// The version in this spelling, or `None` when `text` has another shape.
    pub(super) fn parse_version(self, text: &str) -> Result<Option<ReleaseVersion>> {
        let Some((major, minor, patch, suffix)) = Self::split_base(text) else {
            return Ok(None);
        };
        let candidate = match self.split_candidate(suffix) {
            _ if suffix.is_empty() => None,
            Some(candidate) => Some(candidate),
            None => return Ok(None),
        };
        let stage = match candidate {
            Some((channel, digits)) => channel(Self::number(digits)?),
            None => Stage::Stable,
        };
        Ok(Some(ReleaseVersion::new(
            Self::number(major)?,
            Self::number(minor)?,
            Self::number(patch)?,
            stage,
        )))
    }

    fn split_base(text: &str) -> Option<(&str, &str, &str, &str)> {
        let (major, rest) = Self::split_digits(text)?;
        let (minor, rest) = Self::split_digits(rest.strip_prefix('.')?)?;
        let (patch, suffix) = Self::split_digits(rest.strip_prefix('.')?)?;
        Some((major, minor, patch, suffix))
    }

    fn split_candidate(self, suffix: &str) -> Option<(Channel, &str)> {
        let markers: [(&str, Channel); 3] = match self {
            Self::Semver => [
                ("-alpha.", Stage::Alpha),
                ("-beta.", Stage::Beta),
                ("-rc.", Stage::Rc),
            ],
            Self::Pep440 => [("a", Stage::Alpha), ("b", Stage::Beta), ("rc", Stage::Rc)],
        };
        markers.into_iter().find_map(|(marker, channel)| {
            let (digits, rest) = Self::split_digits(suffix.strip_prefix(marker)?)?;
            rest.is_empty().then_some((channel, digits))
        })
    }

    /// Split the leading digits off `text`; there must be at least one.
    fn split_digits(text: &str) -> Option<(&str, &str)> {
        let end = text
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(text.len());
        (end > 0).then(|| text.split_at(end))
    }

    fn number(digits: &str) -> Result<u64> {
        ensure!(
            digits == "0" || !digits.starts_with('0'),
            "version number '{digits}' has a leading zero"
        );
        digits
            .parse()
            .with_context(|| format!("version number '{digits}' is too large"))
    }
}
