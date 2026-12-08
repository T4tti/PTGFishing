fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../../../src/assets/icons8-shark-lineal-color-96.ico");
    println!("cargo:rerun-if-env-changed=PROFILE");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../../src/assets/icons8-shark-lineal-color-96.ico");
        // Embed UAC requireAdministrator manifest only for release builds so `cargo test`
        // can execute the test harness without elevation (os error 740).
        if std::env::var("PROFILE").as_deref() == Ok("release") {
            res.set_manifest_file("app.manifest");
        }
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows resources: {err}");
        }
    }
}
