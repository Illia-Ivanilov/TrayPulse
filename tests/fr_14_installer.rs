//! FR-14: the Inno Setup script `installer/traypulse.iss` (compiled by `iscc` in CI; the Pascal
//! behaviour is checked by hand, so these tests look at the script text).

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn iss_bytes() -> Vec<u8> {
    std::fs::read(format!("{ROOT}/installer/traypulse.iss")).expect("read traypulse.iss")
}

fn iss() -> String {
    String::from_utf8(iss_bytes()).expect("utf-8")
}

/// Value of `[Setup]` directive `name`.
fn directive(iss: &str, name: &str) -> String {
    iss.lines()
        .find_map(|l| l.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("directive {name} missing"))
        .trim()
        .to_string()
}

#[test]
fn fr_14_ac1_iss_is_utf8_with_bom() {
    // the Russian texts need it on Inno Setup older than 6.3 and it does no harm on newer ones
    let b = iss_bytes();
    assert_eq!(b[..3], [0xEF, 0xBB, 0xBF]);
    assert!(String::from_utf8(b[3..].to_vec()).is_ok());
}

#[test]
fn fr_14_ac1_per_user_directives() {
    let s = iss();
    for d in [
        "PrivilegesRequired=lowest",
        r"DefaultDirName={localappdata}\Programs\TrayPulse",
        r"compiler:Languages\Russian.isl",
        r"UninstallDisplayIcon={app}\traypulse.exe",
        "WizardStyle=modern dynamic",
    ] {
        assert!(s.contains(d), "missing: {d}");
    }
    assert!(s.contains(r#"Name: "{autoprograms}\TrayPulse""#));
}

#[test]
fn fr_14_ac2_wizard_images_exist() {
    let s = iss();
    let mut n = 0;
    for name in ["WizardImageFile", "WizardSmallImageFile"] {
        for f in directive(&s, name).split(',') {
            let path = format!("{ROOT}/installer/{f}");
            assert!(std::path::Path::new(&path).exists(), "missing image: {f}");
            n += 1;
        }
    }
    assert_eq!(n, 6);
}

#[test]
fn fr_14_ac5_no_hardcoded_version() {
    let s = iss();
    assert!(s.contains("AppVersion={#AppVersion}"));
    assert!(s.contains("#ifndef AppVersion") && s.contains("#error"));
    let cargo = std::fs::read_to_string(format!("{ROOT}/Cargo.toml")).expect("read Cargo.toml");
    let version = cargo
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|v| v.split('"').next())
        .expect("package version");
    assert!(!s.contains(version), "the script hardcodes {version}");
}
