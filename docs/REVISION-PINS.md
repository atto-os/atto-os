# Revision pins

## Purpose

At integration time the AttoOS fleet pins one compatible revision per
repository (`docs/roadmap.md` step 6: "Pin compatible revisions at
integration time"). The `attos` crate is the parser and validator for that
manifest, so a CI check can answer "is the fleet pinned, fully and
unambiguously?" from a single text file.

## Manifest format

```text
# comment lines start with '#'
repo = rev
```

- One `repo = rev` pair per line; the first `=` separates the two fields.
- Blank and `#` comment lines are ignored.
- `repo` must be non-empty and use `[A-Za-z0-9._-]`.
- `rev` must be non-empty and use `[A-Za-z0-9._/-]` (sha, tag or branch).
- An empty `rev` (`atto-os =`) is an *unpinned* entry: it parses, but
  `is_fully_pinned()` is false and `unpinned()` lists the repo.

## API contract

- `RevisionPins::parse(&str) -> Result<RevisionPins, ManifestError>`
  - `ManifestError::Malformed { line_number, line, reason }` — line without
    `=`, empty repo, or a character outside the charset. Fails on the first
    bad line; line numbers are 1-based.
  - `ManifestError::Duplicate { repo, first_line, second_line }` — the same
    repo pinned twice.
- `get(repo) -> Option<&str>` — pinned rev, `None` when absent *or* unpinned.
- `unpinned() -> Vec<&str>` — listed repos with an empty rev.
- `is_fully_pinned()` — every entry carries a rev (vacuously true when the
  manifest is empty).
- `missing(&[&str]) -> Vec<&str>` — expected repos with no entry at all;
  this is the "does the manifest cover the fleet?" check.
- `to_manifest()` — canonical re-render; `parse(to_manifest(p)) == p`.

## The committed manifest

`fleet-pins.txt` at the repo root is the fleet's actual pin manifest: one
full 40-char SHA per repository (all 27, sorted by repo name), captured
from each repo's `main` HEAD at pin time. An integration test in
`tests/integration.rs` parses it on every CI run and fails if any repo is
missing, unpinned, duplicated, or pinned to a non-SHA rev. Bump a pin
deliberately in a PR when that repo's `main` moves; the `atto-os` entry
is the `main` HEAD the manifest was published from.

## What is tested

Unit tests in `src/lib.rs` and integration tests in `tests/integration.rs`
cover: valid manifests, comments/blanks, unpinned entries, duplicates, all
malformed classes with line numbers, coverage (`missing`), charset
acceptance/rejection for rev forms (sha, tag, branch), round-trip rendering,
and the empty-manifest edge — plus the committed `fleet-pins.txt` itself.

## What is not yet proven

- The manifest is *text*, not a signed or hash-chained artifact: nothing
  detects that a pinned rev moved upstream after pinning. Verification
  against the actual git objects is future work.
- No transitive constraint solving: "compatible revisions" is a human
  judgment today; this crate only enforces presence, uniqueness and syntax.
- No toolchain/compiler revision classes yet — see the issue for extending
  the pin schema beyond repo revs.