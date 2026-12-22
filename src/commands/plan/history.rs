//! What the git history says about the release: tags, commits and the manifest.

use std::collections::HashMap;
use std::path::{
    Path,
    PathBuf,
};

use anyhow::{
    Context,
    Result,
};
use async_fs_io::canonicalize;
use gix::ObjectId;
use gix::revision::walk::Sorting;
use gix::traverse::commit::simple::CommitTimeOrder;

use super::commit_message::ChangeImpact;
use super::decision::{
    TagName,
    TaggedVersion,
};
use super::tag_format::TagFormat;

/// The history that is merged into the checked-out revision.
pub(super) struct ReleaseHistory {
    repository: gix::Repository,
    head: ObjectId,
}

/// Whether a range of commits includes its merge commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MergeCommits {
    Included,
    Skipped,
}

impl ReleaseHistory {
    /// Open the repository that contains `path`.
    ///
    /// # Errors
    ///
    /// Returns an error when there is no repository or it has no commits.
    pub(super) fn open(path: &Path) -> Result<Self> {
        let repository = gix::discover(path)
            .with_context(|| format!("Failed to find a git repository at {}", path.display()))?;
        let head = repository
            .head_id()
            .context("Failed to resolve the checked-out revision")?
            .detach();
        Ok(Self { repository, head })
    }

    pub(super) fn head(&self) -> ObjectId {
        self.head
    }

    /// The version tags that are merged into the checked-out revision, highest
    /// version first.
    ///
    /// # Errors
    ///
    /// Returns an error when the history cannot be read, or when a merged tag
    /// has the shape of a version but not a valid number.
    pub(super) fn version_tags(&self, format: TagFormat) -> Result<Vec<TaggedVersion>> {
        let mut tags = Vec::new(); // bounded: the version tags of one repository
        for (name, revision) in self.merged_tags()? {
            if let Some(version) = format.parse_tag(&name)? {
                tags.push(TaggedVersion {
                    name: TagName::new(name),
                    version,
                    revision,
                });
            }
        }
        tags.sort_by_key(|tag| std::cmp::Reverse(tag.version));
        Ok(tags)
    }

    fn merged_tags(&self) -> Result<Vec<(String, ObjectId)>> {
        let mut unmerged = self.candidate_tags()?;
        let mut merged = Vec::new(); // bounded: the tags of one repository
        for commit in self.repository.rev_walk([self.head]).all()? {
            if unmerged.is_empty() {
                break;
            }
            let id = commit.context("Failed to read the merged history")?.id;
            let names = unmerged.remove(&id).unwrap_or_default();
            merged.extend(names.into_iter().map(|name| (name, id)));
        }
        Ok(merged)
    }

    /// Names of the tags that may name a version, by the commit they point to.
    fn candidate_tags(&self) -> Result<HashMap<ObjectId, Vec<String>>> {
        let mut candidates = HashMap::<ObjectId, Vec<String>>::new();
        for reference in self.repository.references()?.tags()? {
            let mut reference =
                reference.map_err(|error| anyhow::anyhow!("Failed to read a git tag: {error}"))?;
            let name = reference.name().shorten().to_string();
            if !name.starts_with(TagFormat::PREFIX) {
                continue;
            }
            // A tag of a tree or a file never matches a commit of the walk.
            let target = reference
                .peel_to_id()
                .with_context(|| format!("Failed to resolve git tag '{name}'"))?;
            candidates.entry(target.detach()).or_default().push(name);
        }
        Ok(candidates)
    }

    /// Strongest impact of the commits after `latest`.
    ///
    /// # Errors
    ///
    /// Returns an error when the history cannot be read or a commit is not a
    /// Conventional Commit.
    pub(super) fn changes_since(&self, latest: &TaggedVersion) -> Result<ChangeImpact> {
        self.changes(Some(latest.revision), MergeCommits::Included)
    }

    /// Strongest impact of the commits of a first release.
    ///
    /// A repository without version tags can have history from before it was a
    /// package, so this starts at the commit that first added the manifest. It
    /// can also have merged pull requests before it allowed only squash merges:
    /// merge commits are skipped, but the commits they bring in are not.
    ///
    /// # Errors
    ///
    /// Returns an error when the manifest was never committed, the history
    /// cannot be read or a commit is not a Conventional Commit.
    pub(super) async fn changes_of_first_release(&self, manifest: &Path) -> Result<ChangeImpact> {
        let manifest = self.path_in_repository(manifest).await?;
        let base = self.parent_of_first_addition(&manifest)?;
        self.changes(base, MergeCommits::Skipped)
    }

    fn changes(&self, base: Option<ObjectId>, merges: MergeCommits) -> Result<ChangeImpact> {
        let newest_first = Sorting::ByCommitTime(CommitTimeOrder::NewestFirst);
        let commits = self
            .repository
            .rev_walk([self.head])
            .with_hidden(base)
            .sorting(newest_first)
            .all()?;
        let mut impact = ChangeImpact::default();
        for commit in commits {
            let commit = commit.context("Failed to read the unreleased history")?;
            if merges == MergeCommits::Skipped && commit.parent_ids.len() > 1 {
                continue;
            }
            let object = commit.object()?;
            let message = String::from_utf8_lossy(object.message_raw()?);
            if message.trim().is_empty() {
                continue;
            }
            impact = impact
                .including(&message)
                .with_context(|| format!("Invalid commit {}", commit.id))?;
        }
        Ok(impact)
    }

    /// The first parent of the oldest commit on the main line that added
    /// `manifest`, or `None` when that commit is the root.
    fn parent_of_first_addition(&self, manifest: &Path) -> Result<Option<ObjectId>> {
        let main_line = self
            .repository
            .rev_walk([self.head])
            .first_parent_only()
            .all()?;
        let mut newer_has_manifest = false;
        let mut addition = None;
        for commit in main_line {
            let commit = commit.context("Failed to read the history of the main line")?;
            let has_manifest = commit
                .object()?
                .tree()?
                .lookup_entry_by_path(manifest)?
                .is_some();
            if newer_has_manifest && !has_manifest {
                addition = Some(Some(commit.id));
            }
            newer_has_manifest = has_manifest;
        }
        if newer_has_manifest {
            addition = Some(None);
        }
        addition.with_context(|| {
            format!(
                "Cannot find the first addition of release manifest {}",
                manifest.display()
            )
        })
    }

    async fn path_in_repository(&self, path: &Path) -> Result<PathBuf> {
        let root = self
            .repository
            .workdir()
            .context("Planning a first release requires a checked-out repository")?;
        let root = canonicalize(root).await?;
        let path = canonicalize(path)
            .await
            .with_context(|| format!("Failed to find release manifest {}", path.display()))?;
        path.strip_prefix(&root)
            .map(Path::to_path_buf)
            .with_context(|| {
                format!(
                    "Release manifest {} is outside {}",
                    path.display(),
                    root.display()
                )
            })
    }
}
