fn main() {
    // The logo of 1.x beside the app icon, see src/logo.rs.
    println!("cargo:rerun-if-changed=icons/1x.ico");
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR").replace('\\', "/");
    let windows = tauri_build::WindowsAttributes::new().append_rc_content(format!("32513 ICON \"{dir}/icons/1x.ico\""));
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)) {
        println!("{e:#}");
        std::process::exit(1);
    }
}
