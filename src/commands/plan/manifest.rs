//! The version in a Cargo release manifest.

use std::path::Path;

use anyhow::{
    Context,
    Result,
};
use async_fs_io::read_string_bounded;
use serde::Deserialize;

use super::release_version::ReleaseVersion;

/// Largest manifest that is read.
const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;

/// The parts of a Cargo manifest that state the version of its root package.
#[derive(Deserialize)]
pub(in crate::commands) struct CargoManifest {
    package: Option<Package>,
    workspace: Option<Workspace>,
}

#[derive(Deserialize)]
struct Workspace {
    package: Option<WorkspacePackage>,
}

#[derive(Deserialize)]
struct WorkspacePackage {
    version: Option<String>,
}

#[derive(Deserialize)]
struct Package {
    version: Option<PackageVersion>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PackageVersion {
    Static(String),
    Inherited(InheritedVersion),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InheritedVersion {
    workspace: bool,
}

impl CargoManifest {
    /// Read the manifest at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or is not a manifest.
    pub(super) async fn read(path: &Path) -> Result<Self> {
        let contents = read_string_bounded(path, MAX_MANIFEST_BYTES)
            .await
            .with_context(|| format!("Failed to read {}", path.display()))?;
        Self::parse(&contents).with_context(|| format!("Invalid manifest {}", path.display()))
    }

    pub(in crate::commands) fn parse(contents: &str) -> Result<Self> {
        Ok(toml::from_str(contents)?)
    }

    /// The root package's version. A package that inherits its version, and a
    /// workspace without a root package, use the workspace's version.
    ///
    /// # Errors
    ///
    /// Returns an error when there is no such version or it cannot be released.
    pub(in crate::commands) fn version(self) -> Result<ReleaseVersion> {
        let workspace_version = self
            .workspace
            .and_then(|workspace| workspace.package)
            .and_then(|package| package.version);
        let version = match self.package {
            None => workspace_version,
            Some(package) => match package.version {
                Some(PackageVersion::Static(version)) => Some(version),
                Some(PackageVersion::Inherited(InheritedVersion { workspace: true })) => {
                    workspace_version
                }
                Some(PackageVersion::Inherited(InheritedVersion { workspace: false })) | None => {
                    None
                }
            },
        };
        version
            .context("The release manifest has no static or inherited version")?
            .parse()
    }
}
