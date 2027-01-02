//! Declares keld-host's Common Controls 6 dependency in its embedded
//! manifest (GH-1189 T-3): `TaskDialogIndirect` exists only in comctl32 v6.
//! This is Microsoft's documented linker route; it adds no resource compiler,
//! crate or UAC entry, and only the shipping `keld-host` binary gets it.
//! <https://learn.microsoft.com/windows/win32/controls/cookbook-overview>

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = |name: &str| std::env::var(name).ok();
    if target("CARGO_CFG_TARGET_OS").as_deref() == Some("windows")
        && target("CARGO_CFG_TARGET_ENV").as_deref() == Some("msvc")
    {
        for argument in [
            "/MANIFEST:EMBED",
            "/MANIFESTUAC:NO",
            "/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'",
        ] {
            println!("cargo:rustc-link-arg-bin=keld-host={argument}");
        }
    }
}
