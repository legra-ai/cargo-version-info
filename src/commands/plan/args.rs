//! Command-line arguments of the `plan` command.

use std::path::PathBuf;

use clap::Parser;

use super::policy::{
    BreakingChangeBump,
    ReleaseBump,
    ReleasePolicy,
};
use super::release_version::ReleaseVersion;
use super::report::PlanFormat;
use super::tag_format::TagFormat;

/// Arguments for the `plan` command.
#[derive(Parser, Debug)]
pub struct PlanArgs {
    /// Path to the release manifest.
    ///
    /// Defaults to `Cargo.toml` in the repository path. Its version is the
    /// current version unless `--current` is given, and the first release of
    /// an untagged repository covers the history since this file was added.
    #[arg(long)]
    pub(super) manifest_path: Option<PathBuf>,

    /// Path to the git repository.
    #[arg(long, default_value = ".")]
    pub(super) repo_path: PathBuf,

    /// Current version, instead of reading it from a Cargo manifest.
    ///
    /// Use it for projects that are not Cargo packages, together with
    /// `--manifest-path`. Prereleases are spelled `1.2.3-alpha.1`.
    #[arg(long, value_name = "VERSION")]
    pub(super) current: Option<ReleaseVersion>,

    /// Spelling of the repository's version tags.
    #[arg(long, value_enum, default_value_t)]
    pub(super) tag_format: TagFormat,

    /// How far an automatic release may raise the version.
    #[arg(long, value_enum, default_value_t)]
    release_bump: ReleaseBump,

    /// Version part that a breaking change raises under
    /// `--release-bump conventional`.
    #[arg(long, value_enum, default_value_t)]
    breaking_change_bump: BreakingChangeBump,

    /// Report the release of the highest merged version tag itself.
    ///
    /// Use it to finish a release whose publication stopped partway: the
    /// version, revision and approval are those of the tag, and the baseline is
    /// the version tag before it. Later commits are not inspected.
    #[arg(long)]
    pub(super) tagged: bool,

    /// Plan from the commit messages in this file, a JSON array of strings,
    /// instead of reading a git repository.
    #[arg(
        long,
        value_name = "PATH",
        requires = "current",
        conflicts_with_all = ["tagged", "manifest_path", "repo_path"]
    )]
    pub(super) messages: Option<PathBuf>,

    /// Latest released version that `--messages` follow. Omit it for a first
    /// release.
    #[arg(long, value_name = "VERSION", requires = "messages")]
    pub(super) latest: Option<ReleaseVersion>,

    /// Output format of the plan.
    #[arg(long, value_enum, default_value_t)]
    pub(super) format: PlanFormat,

    /// Path to the GitHub Actions output file, to which the plan is appended.
    ///
    /// Only used with `--format github-actions`. Defaults to the
    /// `GITHUB_OUTPUT` environment variable or stdout.
    #[arg(long, env = "GITHUB_OUTPUT")]
    pub(super) github_output: Option<PathBuf>,
}

impl PlanArgs {
    /// The version policy that the arguments select.
    pub(super) fn policy(&self) -> ReleasePolicy {
        ReleasePolicy::new(self.release_bump, self.breaking_change_bump)
    }
}
