//! Temporary git repositories and the commands that run in them.

use std::env;
use std::path::Path;
use std::process::Output;

use async_fs_io::{
    TempDir,
    write_bytes,
};
use serde::Deserialize;
use tokio::process::Command;

/// The JSON contract that release workflows read.
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub release: bool,
    pub version: String,
    pub bump_level: String,
    pub approval_required: bool,
    pub baseline_tag: Option<String>,
    pub tag: Option<String>,
    pub revision: Option<String>,
}

pub struct Fixture {
    directory: TempDir,
}

impl Fixture {
    /// A directory without a repository.
    pub async fn directory() -> Self {
        let directory = TempDir::create(env::temp_dir()).await.expect("directory");
        Self { directory }
    }

    /// A repository without commits.
    pub async fn empty() -> Self {
        let fixture = Self::directory().await;
        fixture.git(&["init", "-b", "main"]).await;
        for (key, value) in [
            ("user.name", "Release fixture"),
            ("user.email", "release@example.invalid"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            fixture.git(&["config", key, value]).await;
        }
        fixture
    }

    /// A repository whose manifest commit prepares `version`, tagged `tag`.
    pub async fn released(version: &str, tag: &str) -> Self {
        let fixture = Self::empty().await;
        fixture.prepare(version).await;
        fixture.git(&["tag", tag]).await;
        fixture
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub async fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path())
            .output()
            .await
            .expect("run git");
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout)
            .expect("git output")
            .trim()
            .to_owned()
    }

    pub async fn write(&self, name: &str, content: &str) {
        write_bytes(self.path().join(name), content.as_bytes())
            .await
            .expect("write file");
    }

    pub async fn commit_file(&self, name: &str, content: &str, message: &str) {
        self.write(name, content).await;
        self.git(&["add", name]).await;
        self.git(&["commit", "-m", message]).await;
    }

    pub async fn commit(&self, message: &str) {
        self.git(&["commit", "--allow-empty", "-m", message]).await;
    }

    pub async fn prepare(&self, version: &str) {
        self.commit_file(
            "Cargo.toml",
            &format!("[package]\nname='example'\nversion='{version}'\n"),
            &format!("chore(release): prepare {version}"),
        )
        .await;
    }

    /// Merge a branch with one commit into main, with a merge commit.
    pub async fn merge(&self, message: &str) {
        self.git(&["switch", "-c", "topic"]).await;
        self.commit_file("topic.md", message, message).await;
        self.git(&["switch", "main"]).await;
        self.git(&["merge", "--no-ff", "-m", "Merge pull request #1", "topic"])
            .await;
        self.git(&["branch", "-d", "topic"]).await;
    }

    pub async fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_cargo-version-info"))
            .args(["version-info", "plan"])
            .args(args)
            .env_remove("GITHUB_OUTPUT")
            .current_dir(self.path())
            .output()
            .await
            .expect("run the planner")
    }

    pub async fn plan(&self, args: &[&str]) -> Plan {
        let output = self.run(&[&["--format", "json"], args].concat()).await;
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice(&output.stdout).expect("JSON plan")
    }

    /// The changelog that `args` select.
    pub async fn changelog(&self, args: &[&str]) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_cargo-version-info"))
            .args(["version-info", "changelog"])
            .args(["--owner", "example", "--repo", "example"])
            .args(args)
            .current_dir(self.path())
            .output()
            .await
            .expect("run the changelog");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).expect("changelog text")
    }

    pub async fn refusal(&self, args: &[&str]) -> String {
        let output = self.run(args).await;
        assert!(!output.status.success(), "{output:?}");
        String::from_utf8(output.stderr).expect("error text")
    }
}
