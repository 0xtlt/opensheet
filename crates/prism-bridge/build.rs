//! On macOS, lets this crate's own test binaries find the Swift runtime of
//! the system: PrismSDK's native layer links `@rpath/libswift_Concurrency.dylib`.
//! (An application that uses the crate sets the same path in its own build
//! script: link arguments are not passed on to dependents.)

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
}
