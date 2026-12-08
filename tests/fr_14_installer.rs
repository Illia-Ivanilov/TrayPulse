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
        "DisableDirPage=auto",
    ] {
        assert!(s.contains(d), "missing: {d}");
    }
    assert!(s.contains(r#"Name: "{autoprograms}\TrayPulse""#));
    // `yes` must not come back; the default (reuse the previous folder) must hold
    assert_eq!(directive(&s, "DisableDirPage"), "auto");
    assert!(!s.lines().any(|l| l.starts_with("UsePreviousAppDir=")));
}

/// Lines of section `name` without the header, blanks and `;` comments.
fn section<'a>(s: &'a str, name: &str) -> Vec<&'a str> {
    let rest = &s[s.find(&format!("[{name}]")).expect("section") + name.len() + 2..];
    let end = rest.find("\n[").unwrap_or(rest.len());
    rest[..end]
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';'))
        .collect()
}

#[test]
fn fr_14_ac1_three_installer_languages() {
    let s = iss();
    assert_eq!(
        section(&s, "Languages"),
        [
            r#"Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl""#,
            r#"Name: "english"; MessagesFile: "compiler:Default.isl""#,
            r#"Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl""#,
        ]
    );
    assert_eq!(directive(&s, "ShowLanguageDialog"), "auto");
    assert_eq!(directive(&s, "LanguageDetectionMethod"), "uilanguage");
}

#[test]
fn fr_14_ac2_custom_messages_in_all_languages() {
    use std::collections::BTreeSet;
    let s = iss();
    let mut keys: [BTreeSet<&str>; 3] = Default::default();
    for line in section(&s, "CustomMessages") {
        let (k, v) = line.split_once('=').expect("key=value");
        let (lang, key) = k.split_once('.').expect("every key has a language prefix");
        let i = ["russian", "english", "ukrainian"]
            .iter()
            .position(|l| *l == lang)
            .unwrap_or_else(|| panic!("unknown prefix in {line}"));
        keys[i].insert(key);
        if lang == "english" {
            // Cyrillic only inside the quoted menu item «…»
            let mut inside = false;
            for c in v.chars() {
                match c {
                    '«' => inside = true,
                    '»' => inside = false,
                    c => assert!(
                        inside || !('\u{400}'..='\u{4FF}').contains(&c),
                        "Cyrillic in English text: {line}"
                    ),
                }
            }
        }
        if lang == "ukrainian" {
            assert!(
                v.chars().any(|c| "іїєґ".contains(c)),
                "Russian pasted as Ukrainian? {line}"
            );
        }
    }
    assert!(!keys[0].is_empty());
    assert!(keys[0] == keys[1] && keys[1] == keys[2], "key sets differ");
    // every used message exists (LaunchProgram is defined by each .isl)
    let used = s
        .split("CustomMessage('")
        .skip(1)
        .chain(s.split("{cm:").skip(1))
        .map(|t| t.split(['\'', '}', ',']).next().expect("name"));
    for name in used {
        assert!(
            name == "LaunchProgram" || keys[0].contains(name),
            "unknown message {name}"
        );
    }
}

#[test]
fn fr_14_ac1_install_path_only_via_app() {
    let s = iss();
    assert_eq!(s.matches(r"Programs\TrayPulse").count(), 1);
    assert!(s.contains(r"DefaultDirName={localappdata}\Programs\TrayPulse"));
    for l in s.lines().map(str::trim) {
        if l.starts_with([';', '#']) || l.starts_with("//") {
            continue;
        }
        for (i, _) in l.match_indices("traypulse.exe") {
            let before = &l[..i];
            assert!(
                before.ends_with(r"{app}\") || before.ends_with(r"{#ExeDir}\"),
                "exe path not via app: {l}"
            );
        }
        for (i, _) in l.match_indices("{localappdata}") {
            assert!(
                l.starts_with("DefaultDirName=")
                    || l[i..].starts_with(r"{localappdata}\traypulse'"),
                "unexpected localappdata: {l}"
            );
        }
    }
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
