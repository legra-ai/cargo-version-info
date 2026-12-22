//! The `plan` command: read a snapshot, decide, render.

use std::path::Path;

use anyhow::{
    Context,
    Result,
};
use async_fs_io::read_string_bounded;

use super::args::PlanArgs;
use super::commit_message::ChangeImpact;
use super::decision::{
    ReleasePlan,
    ReleaseSnapshot,
};
use super::history::ReleaseHistory;
use super::manifest::CargoManifest;

/// Largest file of commit messages that is read.
const MAX_MESSAGES_BYTES: usize = 64 * 1024 * 1024;

/// Plan the next release from the merged history, without changing anything.
///
/// The baseline is the highest version tag that is merged into the checked-out
/// revision. Every commit after it must be a Conventional Commit. Automatic
/// releases are patch releases unless `--release-bump conventional` is given,
/// and a manifest version above the baseline is released as it is, as long as
/// it covers every commit since the baseline.
///
/// # Errors
///
/// Returns an error if:
/// - The repository, its history or the manifest cannot be read
/// - A commit to release is not a Conventional Commit
/// - The manifest version is behind the latest version tag
/// - The output file cannot be written
///
/// # Examples
///
/// ```no_run
/// use cargo_version_info::commands::{
///     PlanArgs,
///     plan,
/// };
/// use clap::Parser;
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let args = PlanArgs::parse_from(["plan", "--format", "json"]);
/// plan(args).await?;
/// # Ok(())
/// # }
/// ```
pub async fn plan(args: PlanArgs) -> Result<()> {
    let plan = args.plan().await?;
    args.format
        .write(&plan, args.github_output.as_deref())
        .await
}

impl PlanArgs {
    /// Read what the arguments select and decide on it.
    pub(super) async fn plan(&self) -> Result<ReleasePlan> {
        match &self.messages {
            Some(messages) => self.plan_messages(messages).await,
            None => self.plan_repository().await,
        }
    }

    async fn plan_messages(&self, path: &Path) -> Result<ReleasePlan> {
        let context = || format!("Failed to read commit messages from {}", path.display());
        let contents = read_string_bounded(path, MAX_MESSAGES_BYTES)
            .await
            .with_context(context)?;
        // bounded: the file size limit above
        let messages: Vec<String> = serde_json::from_str(&contents).with_context(context)?;
        let impact = messages
            .iter()
            .try_fold(ChangeImpact::default(), |impact, message| {
                impact.including(message)
            })?;
        let snapshot = ReleaseSnapshot {
            current: self.current.context("--messages requires --current")?,
            latest: self.latest,
            impact,
        };
        ReleasePlan::next(snapshot, self.policy(), None, None)
    }

    async fn plan_repository(&self) -> Result<ReleasePlan> {
        let manifest = match &self.manifest_path {
            Some(path) => path.clone(),
            None => self.repo_path.join("Cargo.toml"),
        };
        let current = match self.current {
            Some(version) => version,
            None => CargoManifest::read(&manifest).await?.version()?,
        };
        let history = ReleaseHistory::open(&self.repo_path)?;
        let mut tags = history.version_tags(self.tag_format)?.into_iter();
        let latest = tags.next();
        if self.tagged {
            return Ok(match latest {
                Some(tag) => ReleasePlan::tagged(tag, tags.next()),
                None => ReleasePlan::nothing_due(current, None, Some(history.head().into())),
            });
        }
        let impact = match &latest {
            Some(tag) => history.changes_since(tag)?,
            None => history.changes_of_first_release(&manifest).await?,
        };
        let snapshot = ReleaseSnapshot {
            current,
            latest: latest.as_ref().map(|tag| tag.version),
            impact,
        };
        ReleasePlan::next(
            snapshot,
            self.policy(),
            latest.map(|tag| tag.name),
            Some(history.head().into()),
        )
    }
}
