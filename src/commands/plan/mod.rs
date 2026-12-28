//! Plan the next release from the merged history, without changing anything.
//!
//! The command reads a snapshot of the repository ([`history`]), decides what
//! to release from it in pure code ([`decision`]) and renders that decision
//! ([`report`]).
//!
//! Automated releases are patch releases. A minor or major release happens only
//! when someone raises the manifest version deliberately, or when a repository
//! selects the `conventional` policy, and always reports that it needs
//! approval.

mod args;
mod commit_message;
mod decision;
mod history;
mod manifest;
mod policy;
mod release_version;
mod report;
mod run;
mod tag_format;

#[cfg(test)]
mod tests;

pub use args::PlanArgs;
pub(super) use manifest::CargoManifest;
pub use run::plan;
