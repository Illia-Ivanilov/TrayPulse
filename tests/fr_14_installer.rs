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
fn fr_14_ac2_iss_is_utf8_with_bom() {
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

#[test]
fn fr_14_ac3_code_closes_app_and_cleans_up() {
    let s = iss();
    let code = &s[s.find("[Code]").expect("[Code] section")..];
    // closes the running app by its window class and waits on the mutex
    assert!(code.contains("FindWindowByClassName('{#WindowClass}')"));
    assert!(code.contains("PostMessage(Wnd, WmClose,") && code.contains("WmClose = 16;"));
    assert!(code.contains("CheckForMutexes(MutexName)"));
    // not before the wizard / the uninstall confirmation: only in PrepareToInstall and usAppMutexCheck
    assert!(!code.contains("InitializeSetup;") && !code.contains("function InitializeUninstall"));
    let body = &code[code
        .find("function PrepareToInstall")
        .expect("PrepareToInstall")..];
    assert!(body[..body.find("end;").expect("end")].contains("CloseTrayPulse"));
    let step = &code[code.find("= usAppMutexCheck").expect("usAppMutexCheck")..];
    assert!(step[..step.find("else if").expect("else")].contains("CloseTrayPulse"));
    // AppMutex would stop Setup before PrepareToInstall
    assert!(!s.lines().any(|l| l.starts_with("AppMutex=")));
    // the Run value is removed at uninstall, only when it points to the installed exe
    assert!(code.contains("RunValuePointsToApp"));
    assert!(code.contains("RegDeleteValue(HKCU, RunKey, RunValueName)"));
    // the settings and the log go only behind the prompt, default "No", never when silent
    let post = &code[code.find("usPostUninstall").expect("usPostUninstall")..];
    assert!(post.contains("not UninstallSilent"));
    let ask = post.find("MsgBox(").expect("prompt");
    assert!(post.contains("MB_YESNO or MB_DEFBUTTON2"));
    let del = post.find("DelTree(").expect("DelTree");
    assert!(ask < del);
    assert_eq!(post.matches("DelTree(").count(), 2);
    assert!(post.contains(r"DelTree(ExpandConstant('{userappdata}\traypulse'),"));
    assert!(post.contains(r"DelTree(ExpandConstant('{localappdata}\traypulse'),"));
}

#[test]
fn fr_14_ac5_release_attaches_installer() {
    let rel = std::fs::read_to_string(format!("{ROOT}/.github/workflows/release.yml"))
        .expect("read release.yml");
    let build = rel.find("cargo build --release").expect("release build");
    let iscc = rel.find("ISCC.exe").expect("iscc step");
    assert!(build < iscc, "the installer is built after the release exe");
    assert!(rel.contains("/DAppVersion=$v") && rel.contains("cargo metadata"));
    let upload = &rel[rel.find("gh release create").expect("gh release create")..];
    assert!(upload.contains("target/release/traypulse.exe"));
    assert!(upload.contains("TrayPulse-Setup-"));
    let ci = std::fs::read_to_string(format!("{ROOT}/.github/workflows/ci.yml")).expect("ci.yml");
    assert!(ci.contains("contents: read") && !ci.contains("contents: write"));
}

#[test]
fn fr_14_ac6_readme_mentions_installer_and_smartscreen() {
    let readme = std::fs::read_to_string(format!("{ROOT}/README.md")).expect("README.md");
    assert!(readme.contains("TrayPulse-Setup") && readme.contains("SmartScreen"));
}

#[test]
fn fr_14_ac5_app_url_comes_from_the_build() {
    let s = iss();
    assert!(s.contains("AppPublisherURL={#AppUrl}") && s.contains("#ifndef AppUrl"));
    assert!(!s.contains("github.com"));
}

#[test]
fn fr_14_ac6_docs_have_no_tab_characters() {
    for f in ["README.md", "docs/decisions.md", "docs/SPEC.md"] {
        let text = std::fs::read_to_string(format!("{ROOT}/{f}")).expect(f);
        assert!(
            !text.contains('\t'),
            "{f} contains a TAB (a lost backslash)"
        );
    }
}
