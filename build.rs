fn main() {
    println!("cargo:rerun-if-changed=src/app.manifest");
    println!("cargo:rerun-if-changed=src/icon.ico");
    println!("cargo:rerun-if-env-changed=CI");
    let result = winresource::WindowsResource::new()
        .set_icon("src/icon.ico")
        .set_manifest_file("src/app.manifest")
        .set("ProductName", "KL0XColor")
        .set("FileDescription", "KL0XColor")
        .compile();
    if let Err(e) = result {
        // Good enough for tests on a PC without a resource compiler, never for a release.
        assert!(std::env::var_os("CI").is_none(), "resources: {e}");
        println!("cargo:warning=no icon and version info: {e}");
    }
}
