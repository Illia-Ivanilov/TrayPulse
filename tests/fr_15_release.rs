//! FR-15: release 0.2 – version, CHANGELOG, lock file.

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn fr_15_ac1_changelog_has_current_version() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/CHANGELOG.md"))
        .expect("CHANGELOG.md");
    let first = text
        .lines()
        .find(|l| l.starts_with("## ["))
        .expect("a version heading");
    assert!(
        first.starts_with(&format!("## [{VERSION}]")),
        "first heading: {first}"
    );
}

#[test]
fn fr_15_ac1_lock_matches_cargo_version() {
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock"))
        .expect("Cargo.lock");
    let block = lock
        .split("[[package]]")
        .find(|b| b.contains("name = \"traypulse\""))
        .expect("traypulse package");
    assert!(block.contains(&format!("version = \"{VERSION}\"")));
}
