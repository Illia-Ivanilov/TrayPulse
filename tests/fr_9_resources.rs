//! FR-9 AC1 and NFR-3: the built exe carries the icon, the version resource and the manifest.
#![cfg(windows)]

use std::ffi::c_void;
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
    LoadResource, LockResource, SizeofResource,
};
use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_MANIFEST};
use windows::core::{HSTRING, PCWSTR};

const EXE: &str = env!("CARGO_BIN_EXE_traypulse");

/// The exe loaded as a data file, freed on drop.
struct Image(HMODULE);

impl Image {
    fn open() -> Self {
        let flags = LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE;
        // SAFETY: valid NUL-terminated path; data-file load runs no code.
        Self(unsafe { LoadLibraryExW(&HSTRING::from(EXE), None, flags) }.expect("load exe"))
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: the handle came from LoadLibraryExW and is freed once.
        unsafe { FreeLibrary(self.0) }.expect("free exe");
    }
}

#[test]
fn fr_9_ac1_exe_has_icon() {
    let img = Image::open();
    // SAFETY: valid module handle; resource id 1 is the icon winresource set_icon writes (`1 ICON`).
    let found = unsafe { FindResourceW(Some(img.0), PCWSTR(1 as _), RT_GROUP_ICON) };
    assert!(!found.is_invalid(), "no RT_GROUP_ICON resource");
}

#[test]
fn fr_9_ac1_version_matches_cargo() {
    let path = HSTRING::from(EXE);
    // SAFETY: path is NUL-terminated.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    assert!(size > 0, "no version resource");
    // SAFETY: path is NUL-terminated; buffer is sized by the preceding size query.
    let block = unsafe {
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, buf.as_mut_ptr().cast()).expect("read version");
        buf
    };
    let query = |sub: &str| -> (*mut c_void, u32) {
        let (mut p, mut len) = (std::ptr::null_mut(), 0);
        // SAFETY: block is a valid version block that outlives the returned pointer's use.
        let ok =
            unsafe { VerQueryValueW(block.as_ptr().cast(), &HSTRING::from(sub), &mut p, &mut len) };
        assert!(ok.as_bool(), "VerQueryValueW {sub}");
        (p, len)
    };

    let (p, _) = query(r"\");
    // SAFETY: "\\" yields a VS_FIXEDFILEINFO inside block (maybe unaligned).
    let fixed = unsafe { p.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
    let part = |s: &str| -> u32 { s.parse().expect("numeric version part") };
    assert_eq!(
        fixed.dwFileVersionMS >> 16,
        part(env!("CARGO_PKG_VERSION_MAJOR"))
    );
    assert_eq!(
        fixed.dwFileVersionMS & 0xFFFF,
        part(env!("CARGO_PKG_VERSION_MINOR"))
    );
    assert_eq!(
        fixed.dwFileVersionLS >> 16,
        part(env!("CARGO_PKG_VERSION_PATCH"))
    );

    // First (language, codepage) pair names the string table.
    let (p, _) = query(r"\VarFileInfo\Translation");
    // SAFETY: Translation is an array of u16 pairs inside block.
    let (lang, cp) = unsafe {
        (
            p.cast::<u16>().read_unaligned(),
            p.cast::<u16>().add(1).read_unaligned(),
        )
    };
    let (p, len) = query(&format!(
        r"\StringFileInfo\{lang:04x}{cp:04x}\FileDescription"
    ));
    // SAFETY: for strings, len is the length in UTF-16 units including the NUL.
    let s = unsafe { std::slice::from_raw_parts(p.cast::<u16>(), len as usize) };
    assert_eq!(
        String::from_utf16_lossy(s).trim_end_matches('\0'),
        "TrayPulse"
    );
}

#[test]
fn fr_9_manifest_as_invoker_per_monitor_v2() {
    let img = Image::open();
    // SAFETY: valid module handle; manifest id 1 is the executable's default; the locked
    // data stays valid while the module is loaded.
    let xml = unsafe {
        let res = FindResourceW(Some(img.0), PCWSTR(1 as _), RT_MANIFEST);
        assert!(!res.is_invalid(), "no RT_MANIFEST id 1");
        let len = SizeofResource(Some(img.0), res) as usize;
        let mem = LoadResource(Some(img.0), res).expect("load manifest");
        String::from_utf8_lossy(std::slice::from_raw_parts(
            LockResource(mem).cast::<u8>(),
            len,
        ))
        .into_owned()
    };
    assert!(xml.contains("asInvoker"), "{xml}");
    assert!(
        xml.contains("permonitorv2") || xml.contains("PerMonitorV2"),
        "{xml}"
    );
}
