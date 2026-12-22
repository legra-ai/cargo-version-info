//! Rendering of a release plan.

use std::path::Path;

use anyhow::{
    Context,
    Result,
};
use async_fs_io::AsyncFile;
use clap::ValueEnum;

use super::decision::{
    ReleasePlan,
    Revision,
    TagName,
};

/// Output format of a release plan.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum PlanFormat {
    /// One readable line per fact.
    #[default]
    Text,
    /// One JSON object.
    Json,
    /// `name=value` lines, appended to the GitHub Actions output file.
    GithubActions,
}

impl PlanFormat {
    /// Print the plan, or append it to the GitHub Actions output file.
    ///
    /// # Errors
    ///
    /// Returns an error when the output file cannot be written.
    pub(super) async fn write(
        self,
        plan: &ReleasePlan,
        github_output: Option<&Path>,
    ) -> Result<()> {
        match (self, github_output) {
            (Self::GithubActions, Some(path)) => {
                let context = || format!("Failed to write to {}", path.display());
                let mut file = AsyncFile::open_append(path).await.with_context(context)?;
                file.write_all(plan.to_github_actions().as_bytes())
                    .await
                    .with_context(context)?;
                file.flush().await.with_context(context)
            }
            (Self::GithubActions, None) => {
                print!("{}", plan.to_github_actions());
                Ok(())
            }
            (Self::Json, _) => {
                println!("{}", serde_json::to_string(plan)?);
                Ok(())
            }
            (Self::Text, _) => {
                print!("{}", plan.to_text());
                Ok(())
            }
        }
    }
}

impl ReleasePlan {
    pub(super) fn to_text(&self) -> String {
        let headline = match (self.release, &self.tag) {
            (false, _) => format!("No release is due; the version stays {}", self.version),
            (true, None) => format!("Release {} ({})", self.version, self.bump_level),
            (true, Some(tag)) => format!(
                "Release {} ({}), already tagged {}",
                self.version,
                self.bump_level,
                tag.as_str()
            ),
        };
        let baseline = match &self.baseline_tag {
            Some(tag) => tag.as_str(),
            None => "none, this is the first release",
        };
        let approval = if self.approval_required {
            "required"
        } else {
            "not required"
        };
        format!("{headline}\nPrevious release: {baseline}\nApproval: {approval}\n")
    }

    pub(super) fn to_github_actions(&self) -> String {
        format!(
            "release={}\nversion={}\nbump_level={}\napproval_required={}\n\
             baseline_tag={}\ntag={}\nrevision={}\n",
            self.release,
            self.version,
            self.bump_level,
            self.approval_required,
            self.baseline_tag.as_ref().map_or("", TagName::as_str),
            self.tag.as_ref().map_or("", TagName::as_str),
            self.revision.as_ref().map_or("", Revision::as_str),
        )
    }
}
