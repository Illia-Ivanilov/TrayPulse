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

#[test]
fn fr_15_ac1_readme_covers_release() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
        .expect("README.md");
    for needle in [
        "assets/brand/logo-256.png",
        "docs/banner.jpg",
        "TrayPulse-Setup",
        "Значки",
        "О программе",
        "CHANGELOG.md",
    ] {
        assert!(text.contains(needle), "README lacks {needle}");
    }
    assert!(!text.contains("Limits of 0.1"));
}
