//! Puts the program icon inside `photobooth.exe` (a Windows resource). On
//! every other system it does nothing.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .unwrap_or_else(|err| panic!("could not add assets/icon.ico to the program: {err}"));
    }
}
