//! The commits that belong to a release, and the name of that release.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{
    Context,
    Result,
};
use gix::ObjectId;
use regex::Regex;

use crate::commands::plan::CargoManifest;

/// The revisions of a repository that have a version tag, with that tag.
pub(super) struct VersionedRevisions(HashMap<ObjectId, String>);

impl VersionedRevisions {
    /// `v1.2.3`, with or without the `v`, and the prereleases of Cargo
    /// (`v1.2.3-alpha.1`) and of Python (`v1.2.3a1`).
    const VERSION_TAG: &'static str =
        r"^[vV]?[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+|(?:a|b|rc)[0-9]+)?$";

    fn version_tag() -> Result<Regex> {
        Regex::new(Self::VERSION_TAG).context("Invalid version tag pattern")
    }

    /// Read the version tags of `repository`.
    ///
    /// # Errors
    ///
    /// Returns an error when the tags cannot be read.
    pub(super) fn read(repository: &gix::Repository) -> Result<Self> {
        let version_tag = Self::version_tag()?;
        let mut revisions = HashMap::new(); // bounded: the tags of one repository
        for reference in repository.references()?.tags()? {
            let mut reference =
                reference.map_err(|error| anyhow::anyhow!("Failed to read a git tag: {error}"))?;
            let name = reference.name().shorten().to_string();
            if version_tag.is_match(&name) {
                let revision = reference
                    .peel_to_id()
                    .with_context(|| format!("Failed to resolve git tag '{name}'"))?;
                revisions.insert(revision.detach(), name);
            }
        }
        Ok(Self(revisions))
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
            if revision != release && self.0.contains_key(&revision) {
                earlier.push(revision);
            }
        }
        Ok(earlier)
    }

    /// The name of the release at `revision`, which the user called `given`.
    ///
    /// This is its version tag. A release job may write the notes before it
    /// adds the tag: then it is the version in the manifest, unless an earlier
    /// revision was released as that version. Otherwise it is what was given.
    ///
    /// # Errors
    ///
    /// Returns an error when the revision cannot be read.
    pub(super) fn name(
        &self,
        repository: &gix::Repository,
        revision: ObjectId,
        given: &str,
    ) -> Result<String> {
        if Self::version_tag()?.is_match(given) {
            return Ok(given.to_owned());
        }
        if let Some(tag) = self.0.get(&revision) {
            return Ok(tag.clone());
        }
        let prepared = Self::prepared_version(repository, revision)?.filter(|version| {
            !self
                .0
                .values()
                .any(|tag| tag.trim_start_matches(['v', 'V']) == version)
        });
        Ok(prepared.map_or_else(|| given.to_owned(), |version| format!("v{version}")))
    }

    /// The version in the Cargo manifest at `revision`, if it has one.
    fn prepared_version(
        repository: &gix::Repository,
        revision: ObjectId,
    ) -> Result<Option<String>> {
        let Some(entry) = repository
            .find_commit(revision)?
            .tree()?
            .lookup_entry_by_path(Path::new("Cargo.toml"))?
        else {
            return Ok(None);
        };
        let manifest = entry.object()?;
        // A workspace may have no version of its own.
        Ok(std::str::from_utf8(&manifest.data)
            .ok()
            .and_then(|contents| CargoManifest::parse(contents).ok())
            .and_then(|manifest| manifest.version().ok())
            .map(|version| version.to_string()))
    }
}
