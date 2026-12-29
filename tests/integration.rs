//! Integration tests for the `attos` revision-pin manifest API.
//!
//! These exercise the public API the way a CI integration check would:
//! parse a fleet manifest, verify coverage, and classify failures.

use attos::{ManifestError, RevisionPins};

const FLEET: &[&str] = &[
    "atto-os",
    "atto-os-spec",
    "atto-os-kernel",
    "atto-os-runtime",
    "atto-os-hal",
];

#[test]
fn fleet_manifest_covers_every_repo() {
    let manifest = "\
# pinned at integration time (roadmap step 6)
atto-os = d943a08
atto-os-spec = 0f0f0f0
atto-os-kernel = 1111111
atto-os-runtime = 2222222
atto-os-hal = 3333333
";
    let pins = RevisionPins::parse(manifest).unwrap();
    assert!(pins.is_fully_pinned());
    assert!(pins.missing(FLEET).is_empty());
    for repo in FLEET {
        assert!(pins.get(repo).is_some(), "{repo} must be pinned");
    }
}

#[test]
fn integration_check_reports_unpinned_and_missing() {
    let manifest = "\
atto-os = d943a08
atto-os-spec =
";
    let pins = RevisionPins::parse(manifest).unwrap();
    let missing = pins.missing(FLEET);
    assert_eq!(missing, vec!["atto-os-kernel", "atto-os-runtime", "atto-os-hal"]);
    assert_eq!(pins.unpinned(), vec!["atto-os-spec"]);

    // The manifest is not integration-ready: it is both unpinned and partial.
    assert!(!pins.is_fully_pinned());
    assert!(!missing.is_empty());
}

#[test]
fn integration_check_rejects_bad_manifests() {
    // Malformed line.
    let err = RevisionPins::parse("atto-os = abc\nbroken\n").unwrap_err();
    assert!(matches!(err, ManifestError::Malformed { line_number: 2, .. }));

    // Duplicate pin.
    let err = RevisionPins::parse("atto-os = abc\natto-os = def\n").unwrap_err();
    assert!(matches!(err, ManifestError::Duplicate { .. }));

    // Empty manifest: parses, but covers nothing.
    let pins = RevisionPins::parse("").unwrap();
    assert_eq!(pins.missing(FLEET).len(), FLEET.len());
}

#[test]
fn rev_characters_allow_sha_tag_and_branch_forms() {
    let pins = RevisionPins::parse(
        "a = d943a08\nb = v0.1.0\nc = feature/x\nd = release-2026.12_e1\n",
    )
    .unwrap();
    assert_eq!(pins.len(), 4);
    assert!(pins.is_fully_pinned());
}

#[test]
fn committed_fleet_pins_cover_all_27_repos_with_full_shas() {
    // The real manifest, not a fixture: CI parses fleet-pins.txt and
    // fails if any repo is missing, unpinned, duplicated, or pinned
    // to anything other than a full 40-char SHA.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fleet-pins.txt");
    let text = std::fs::read_to_string(path).expect("fleet-pins.txt must exist");
    let pins = RevisionPins::parse(&text).expect("fleet-pins.txt must parse");
    assert_eq!(pins.len(), 27, "one pin per fleet repo");
    assert!(pins.is_fully_pinned());
    assert!(pins.unpinned().is_empty());
    for entry in pins.entries() {
        let rev = entry.rev.as_deref().expect("every pin carries a rev");
        assert_eq!(rev.len(), 40, "{} rev must be a full SHA", entry.repo);
        assert!(
            rev.chars().all(|c| c.is_ascii_hexdigit()),
            "{} rev must be hex: {rev}",
            entry.repo
        );
    }
    // Sorted by repo name, as generated.
    let repos: Vec<&str> = pins.repos().collect();
    let mut sorted = repos.clone();
    sorted.sort_unstable();
    assert_eq!(repos, sorted);
}

#[test]
fn rev_rejects_whitespace_and_punctuation_outside_charset() {
    for bad in ["a = has space", "a = semi;colon", "a = quote\"x"] {
        assert!(
            RevisionPins::parse(bad).is_err(),
            "expected rejection of {bad:?}"
        );
    }
}