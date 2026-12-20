//! `attos` — AttoOS fleet meta crate.
//!
//! Domain: the revision-pin manifest. At integration time the fleet pins one
//! compatible revision per repository (see `docs/roadmap.md` step 6). This
//! crate parses that manifest, validates it, and reports:
//!
//! - malformed lines (missing `=`, bad characters),
//! - duplicate repo pins,
//! - repos listed without a revision (unpinned),
//! - expected repos missing from the manifest entirely.
//!
//! Zero external dependencies; std only.

use std::collections::BTreeSet;
use std::fmt;

/// A single parsed manifest entry: a repo name and its optional pinned rev.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinEntry {
    pub repo: String,
    /// `None` means the repo is listed but not pinned (empty rev).
    pub rev: Option<String>,
}

/// Errors produced while parsing a revision-pin manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// A line that is not a comment/blank and does not parse as `repo = rev`,
    /// or whose repo/rev characters are outside the allowed sets.
    Malformed {
        line_number: usize,
        line: String,
        reason: String,
    },
    /// The same repo appears more than once.
    Duplicate {
        repo: String,
        first_line: usize,
        second_line: usize,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::Malformed {
                line_number,
                line,
                reason,
            } => write!(f, "line {}: {} ({})", line_number, line, reason),
            ManifestError::Duplicate {
                repo,
                first_line,
                second_line,
            } => write!(
                f,
                "duplicate pin for `{}` (lines {} and {})",
                repo, first_line, second_line
            ),
        }
    }
}

impl std::error::Error for ManifestError {}

/// A parsed revision-pin manifest: repo -> rev, in manifest order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RevisionPins {
    entries: Vec<PinEntry>,
}

impl RevisionPins {
    /// Parse manifest text.
    ///
    /// Grammar:
    ///
    /// ```text
    /// manifest := line*
    /// line     := comment | blank | entry
    /// comment  := # ...rest of line...
    /// blank    := whitespace only
    /// entry    := repo '=' rev
    /// ```
    ///
    /// - `repo` must be non-empty and use `[A-Za-z0-9._-]`.
    /// - `rev` must be non-empty and use `[A-Za-z0-9._/-]` (sha, tag, branch).
    /// - An empty `rev` (e.g. `atto-os =`) is accepted as an *unpinned* entry;
    ///   use [`RevisionPins::is_fully_pinned`] / [`RevisionPins::unpinned`] to
    ///   detect it.
    /// - The same repo twice is a [`ManifestError::Duplicate`].
    pub fn parse(input: &str) -> Result<Self, ManifestError> {
        let mut entries: Vec<PinEntry> = Vec::new();
        for (idx, raw) in input.lines().enumerate() {
            let line_number = idx + 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let eq = line
                .find('=')
                .ok_or_else(|| ManifestError::Malformed {
                    line_number,
                    line: line.to_string(),
                    reason: "expected `repo = rev`".to_string(),
                })?;
            let repo = line[..eq].trim();
            let rev = line[eq + 1..].trim();
            if repo.is_empty() {
                return Err(ManifestError::Malformed {
                    line_number,
                    line: line.to_string(),
                    reason: "empty repo name".to_string(),
                });
            }
            if !repo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            {
                return Err(ManifestError::Malformed {
                    line_number,
                    line: line.to_string(),
                    reason: "repo contains an invalid character".to_string(),
                });
            }
            if !rev.is_empty()
                && !rev
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
            {
                return Err(ManifestError::Malformed {
                    line_number,
                    line: line.to_string(),
                    reason: "rev contains an invalid character".to_string(),
                });
            }
            if let Some(pos) = entries.iter().position(|e| e.repo == repo) {
                return Err(ManifestError::Duplicate {
                    repo: repo.to_string(),
                    first_line: pos + 1,
                    second_line: line_number,
                });
            }
            entries.push(PinEntry {
                repo: repo.to_string(),
                rev: if rev.is_empty() { None } else { Some(rev.to_string()) },
            });
        }
        Ok(RevisionPins { entries })
    }

    /// Number of entries (pinned or not).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the manifest has no entries at all.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The pinned rev for `repo`, or `None` if absent or unpinned.
    pub fn get(&self, repo: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.repo == repo)
            .and_then(|e| e.rev.as_deref())
    }

    /// All repo names in the manifest, in manifest order.
    pub fn repos(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.repo.as_str())
    }

    /// All entries (pinned and unpinned), in manifest order.
    pub fn entries(&self) -> &[PinEntry] {
        &self.entries
    }

    /// Repos listed in the manifest with an empty rev.
    pub fn unpinned(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|e| e.rev.is_none())
            .map(|e| e.repo.as_str())
            .collect()
    }

    /// True when every entry carries a rev (vacuously true when empty).
    pub fn is_fully_pinned(&self) -> bool {
        self.entries.iter().all(|e| e.rev.is_some())
    }

    /// Expected repos with no entry at all in the manifest.
    ///
    /// Used by integration checks: "does the manifest cover the fleet?".
    /// Order follows `expected`.
    pub fn missing<'a>(&self, expected: &[&'a str]) -> Vec<&'a str> {
        let present: BTreeSet<&str> = self.entries.iter().map(|e| e.repo.as_str()).collect();
        expected
            .iter()
            .copied()
            .filter(|repo| !present.contains(repo))
            .collect()
    }

    /// Render the manifest back to canonical text (`repo = rev` per line,
    /// unpinned entries rendered as `repo =`).
    pub fn to_manifest(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            match &e.rev {
                Some(rev) => out.push_str(&format!("{} = {}\n", e.repo, rev)),
                None => out.push_str(&format!("{} =\n", e.repo)),
            }
        }
        out
    }
}

impl fmt::Display for RevisionPins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_manifest())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "\
# AttoOS fleet pins
atto-os = d943a08
atto-os-spec = 1a2b3c4
atto-os-kernel = v0.1.0
";

    #[test]
    fn parses_valid_manifest() {
        let pins = RevisionPins::parse(VALID).unwrap();
        assert_eq!(pins.len(), 3);
        assert_eq!(pins.get("atto-os"), Some("d943a08"));
        assert_eq!(pins.get("atto-os-spec"), Some("1a2b3c4"));
        assert!(pins.is_fully_pinned());
        assert!(pins.unpinned().is_empty());
        assert!(pins.missing(&["atto-os", "atto-os-kernel"]).is_empty());
    }

    #[test]
    fn comments_and_blanks_are_ignored() {
        let pins = RevisionPins::parse("# only a comment\n\n   \natto-os = abc\n").unwrap();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins.get("atto-os"), Some("abc"));
    }

    #[test]
    fn unpinned_entry_is_reported_not_rejected() {
        let pins = RevisionPins::parse("atto-os = abc\natto-os-spec =\n").unwrap();
        assert_eq!(pins.len(), 2);
        assert!(!pins.is_fully_pinned());
        assert_eq!(pins.unpinned(), vec!["atto-os-spec"]);
        assert_eq!(pins.get("atto-os-spec"), None);
    }

    #[test]
    fn duplicate_repo_is_rejected() {
        let err = RevisionPins::parse("atto-os = abc\natto-os = def\n").unwrap_err();
        assert_eq!(
            err,
            ManifestError::Duplicate {
                repo: "atto-os".into(),
                first_line: 1,
                second_line: 2,
            }
        );
    }

    #[test]
    fn malformed_lines_are_rejected_with_line_numbers() {
        let err = RevisionPins::parse("atto-os = abc\nno-equals-here\n").unwrap_err();
        assert_eq!(
            err,
            ManifestError::Malformed {
                line_number: 2,
                line: "no-equals-here".into(),
                reason: "expected `repo = rev`".into(),
            }
        );

        let err = RevisionPins::parse("bad repo! = abc\n").unwrap_err();
        assert!(matches!(err, ManifestError::Malformed { line_number: 1, .. }));

        let err = RevisionPins::parse("atto-os = has space\n").unwrap_err();
        assert!(matches!(err, ManifestError::Malformed { line_number: 1, .. }));

        let err = RevisionPins::parse("= abc\n").unwrap_err();
        assert!(matches!(err, ManifestError::Malformed { line_number: 1, .. }));
    }

    #[test]
    fn missing_reports_unlisted_repos() {
        let pins = RevisionPins::parse("atto-os = abc\n").unwrap();
        assert_eq!(
            pins.missing(&["atto-os", "atto-os-spec", "atto-os-kernel"]),
            vec!["atto-os-spec", "atto-os-kernel"]
        );
    }

    #[test]
    fn round_trips_through_to_manifest() {
        let pins = RevisionPins::parse("atto-os = abc\nspec =\n").unwrap();
        let text = pins.to_manifest();
        assert_eq!(text, "atto-os = abc\nspec =\n");
        let reparsed = RevisionPins::parse(&text).unwrap();
        assert_eq!(reparsed, pins);
    }

    #[test]
    fn empty_manifest_is_vacuously_fully_pinned() {
        let pins = RevisionPins::parse("").unwrap();
        assert!(pins.is_empty());
        assert!(pins.is_fully_pinned());
    }
}