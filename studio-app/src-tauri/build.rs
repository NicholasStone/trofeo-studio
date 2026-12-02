fn main() {
    #[cfg(target_os = "macos")]
    {
        cc::Build::new().file("src/location_macos.m").flag("-fobjc-arc").flag("-Wno-deprecated-declarations").compile("trofeo_location");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=CoreLocation");
        println!("cargo:rerun-if-changed=src/location_macos.m");
    }
    tauri_build::build()
}
