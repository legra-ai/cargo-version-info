//! The headings of a changelog and the commits that belong under them.

/// A heading of the changelog, in the order of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Section {
    Features,
    BugFixes,
    Performance,
    Refactoring,
    Documentation,
    Reverts,
    /// A breaking change of a type that is maintenance otherwise.
    BreakingMaintenance,
    Other,
    Dependencies,
}

impl Section {
    /// The section of a commit, or `None` for maintenance that users of a
    /// release do not notice.
    pub(super) fn of(commit_type: &str, scope: Option<&str>, breaking: bool) -> Option<Self> {
        match commit_type {
            "feat" => Some(Self::Features),
            "fix" => Some(Self::BugFixes),
            "perf" => Some(Self::Performance),
            "refactor" => Some(Self::Refactoring),
            "docs" => Some(Self::Documentation),
            "revert" => Some(Self::Reverts),
            "build" | "chore" if matches!(scope, Some("deps" | "deps-dev")) => {
                Some(Self::Dependencies)
            }
            "build" | "ci" | "test" | "style" | "chore" => {
                breaking.then_some(Self::BreakingMaintenance)
            }
            _ => Some(Self::Other),
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Features => "Features",
            Self::BugFixes => "Bug Fixes",
            Self::Performance => "Performance",
            Self::Refactoring => "Refactoring",
            Self::Documentation => "Documentation",
            Self::Reverts => "Reverts",
            Self::BreakingMaintenance => "Breaking Changes",
            Self::Other => "Other Changes",
            Self::Dependencies => "Dependencies",
        }
    }

    /// Whether entries show the body of the commit and the heading of its
    /// scope. The body of a dependency update quotes the release notes of the
    /// dependency.
    pub(super) fn has_details(self) -> bool {
        self != Self::Dependencies
    }
}
