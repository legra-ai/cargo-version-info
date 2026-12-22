//! Conventional Commit messages and what they mean for a release.

use anyhow::{
    Result,
    bail,
};

/// Strongest effect of a set of changes on the users of a release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ChangeImpact {
    /// Nothing that a user of the package receives, such as documentation.
    #[default]
    Unreleased,
    /// A compatible change, dependency updates included.
    Fix,
    /// A new feature.
    Feature,
    /// An incompatible change.
    Breaking,
}

/// The commit types that the shared commit policy accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommitType {
    Feat,
    Fix,
    Build,
    Chore,
    Docs,
    Style,
    Ci,
    Refactor,
    Perf,
    Test,
    Revert,
}

impl CommitType {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "feat" => Self::Feat,
            "fix" => Self::Fix,
            "build" => Self::Build,
            "chore" => Self::Chore,
            "docs" => Self::Docs,
            "style" => Self::Style,
            "ci" => Self::Ci,
            "refactor" => Self::Refactor,
            "perf" => Self::Perf,
            "test" => Self::Test,
            "revert" => Self::Revert,
            _ => return None,
        })
    }
}

/// The parts of a commit message that decide how to release it.
#[derive(Clone, Copy, Debug)]
pub(super) struct CommitMessage<'message> {
    commit_type: CommitType,
    scope: &'message str,
    breaking: bool,
}

impl<'message> CommitMessage<'message> {
    /// Parse a message whose header is `type(scope): subject`, with an optional
    /// `!` before the colon.
    ///
    /// This is the header rule of `conventional-commit/policy.json` in
    /// `legra-ai/github-actions`, which also validates pull request titles.
    ///
    /// # Errors
    ///
    /// Returns an error when the header does not follow that rule.
    pub(super) fn parse(message: &'message str) -> Result<Self> {
        let message = message.trim_matches(Self::is_space);
        let header = message
            .split(Self::is_line_break)
            .next()
            .unwrap_or_default();
        match Self::parse_header(header) {
            Some(parsed) => Ok(Self {
                breaking: parsed.breaking || Self::has_breaking_footer(message),
                ..parsed
            }),
            None => bail!("Conventional Commit required: '{header}'"),
        }
    }

    fn parse_header(header: &'message str) -> Option<Self> {
        let (name, rest) = header.split_once('(')?;
        let commit_type = CommitType::parse(name)?;
        let (scope, rest) = rest.split_once(')')?;
        let (breaking, rest) = match rest.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let subject = rest.strip_prefix(": ")?;
        let valid = Self::is_scope(scope)
            && !subject.is_empty()
            && !subject.starts_with(Self::is_space)
            && !subject.ends_with(Self::is_space);
        valid.then_some(Self {
            commit_type,
            scope,
            breaking,
        })
    }

    pub(super) fn impact(self) -> ChangeImpact {
        match self.commit_type {
            _ if self.breaking => ChangeImpact::Breaking,
            CommitType::Feat => ChangeImpact::Feature,
            CommitType::Docs | CommitType::Style | CommitType::Ci => ChangeImpact::Unreleased,
            // The commit that prepares a release is not a change to release.
            CommitType::Chore if self.scope == "release" => ChangeImpact::Unreleased,
            _ => ChangeImpact::Fix,
        }
    }

    fn is_scope(scope: &str) -> bool {
        let word = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        scope.bytes().next().is_some_and(word)
            && scope
                .bytes()
                .all(|byte| word(byte) || matches!(byte, b'.' | b'/' | b'-'))
    }

    fn has_breaking_footer(message: &str) -> bool {
        message.split('\n').any(|line| {
            line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:")
        })
    }

    fn is_space(character: char) -> bool {
        character.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&character)
    }

    fn is_line_break(character: char) -> bool {
        matches!(
            character,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'
                ..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    }
}

impl ChangeImpact {
    /// The impact after also taking in the commit with this message.
    ///
    /// # Errors
    ///
    /// Returns an error when the message is not a Conventional Commit.
    pub(super) fn including(self, message: &str) -> Result<Self> {
        Ok(self.max(CommitMessage::parse(message)?.impact()))
    }
}
