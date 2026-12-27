//! The text of a commit message below its subject.

use regex::Regex;

/// The body of a commit without the lines that say who or what wrote it.
#[derive(Clone, Debug)]
pub(super) struct CommitBody(String);

impl CommitBody {
    /// A co-author trailer, or the line that names the tool.
    const ATTRIBUTION: &'static str = r"(?i)^\s*co-authored-by:|^\W*generated with \[claude code\]";

    /// The body in `message`, or `None` when nothing is left of it.
    ///
    /// # Errors
    ///
    /// Returns an error when the pattern of the attribution lines is invalid.
    pub(super) fn of(message: &str) -> Result<Option<Self>, regex::Error> {
        let attribution = Regex::new(Self::ATTRIBUTION)?;
        let mut lines = Vec::<&str>::new(); // bounded: the lines of one message
        for line in message.lines().skip(1).map(str::trim_end) {
            let repeats_blank = line.is_empty() && lines.last().is_none_or(|last| last.is_empty());
            if !attribution.is_match(line) && !repeats_blank {
                lines.push(line);
            }
        }
        // A squash merge puts a rule between the text and the co-authors.
        while lines
            .last()
            .is_some_and(|last| last.chars().all(|character| character == '-'))
        {
            lines.pop();
        }
        Ok((!lines.is_empty()).then(|| Self(lines.join("\n"))))
    }

    pub(super) fn lines(&self) -> impl Iterator<Item = &str> {
        self.0.lines()
    }
}
