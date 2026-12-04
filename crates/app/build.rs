//! On Windows, puts the icon and the version details into opensheet.exe:
//! Explorer and the taskbar show that icon.
//!
//! On macOS, lets the binaries find the Swift runtime of the system:
//! PrismSDK's native layer links `@rpath/libswift_Concurrency.dylib`.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    #[cfg(windows)]
    {
        let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let icon = dir.join("../../packaging/windows/opensheet.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(&icon.to_string_lossy())
            .set("ProductName", "OpenSheet")
            .set("FileDescription", "OpenSheet")
            .set("LegalCopyright", "The OpenSheet contributors");
        resource.compile().expect("the resources of opensheet.exe");
    }
}
