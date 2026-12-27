//! The commits that belong to a tagged release.

use std::collections::HashSet;

use anyhow::{
    Context,
    Result,
};
use gix::ObjectId;
use regex::Regex;

/// The revisions of a repository that have a version tag.
pub(super) struct VersionedRevisions(HashSet<ObjectId>);

impl VersionedRevisions {
    /// `v1.2.3`, with or without the `v`, and the prereleases of Cargo
    /// (`v1.2.3-alpha.1`) and of Python (`v1.2.3a1`).
    const VERSION_TAG: &'static str =
        r"^[vV]?[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+|(?:a|b|rc)[0-9]+)?$";

    /// Read the version tags of `repository`.
    ///
    /// # Errors
    ///
    /// Returns an error when the tags cannot be read.
    pub(super) fn read(repository: &gix::Repository) -> Result<Self> {
        let version_tag = Regex::new(Self::VERSION_TAG).context("Invalid version tag pattern")?;
        let mut revisions = HashSet::new(); // bounded: the tags of one repository
        for reference in repository.references()?.tags()? {
            let mut reference =
                reference.map_err(|error| anyhow::anyhow!("Failed to read a git tag: {error}"))?;
            let name = reference.name().shorten().to_string();
            if version_tag.is_match(&name) {
                let revision = reference
                    .peel_to_id()
                    .with_context(|| format!("Failed to resolve git tag '{name}'"))?;
                revisions.insert(revision.detach());
            }
        }
        Ok(Self(revisions))
    }

    pub(super) fn contains(&self, revision: ObjectId) -> bool {
        self.0.contains(&revision)
    }

    /// The versions in the history of `release`, without `release` itself.
    ///
    /// What these versions do not have is new in `release`. A version on a
    /// branch that was never merged into `release` is not among them.
    ///
    /// # Errors
    ///
    /// Returns an error when the history cannot be read.
    pub(super) fn before(
        &self,
        repository: &gix::Repository,
        release: ObjectId,
    ) -> Result<Vec<ObjectId>> {
        let mut earlier = Vec::new(); // bounded: the tags of one repository
        for commit in repository.rev_walk([release]).all()? {
            let revision = commit.context("Failed to read the history")?.id;
            if revision != release && self.contains(revision) {
                earlier.push(revision);
            }
        }
        Ok(earlier)
    }
}
