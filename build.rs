use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};
fn run(command: &mut Command) {
    let output = command.output().expect("Unable to start native build tool");
    if !output.status.success() {
        panic!(
            "Native media adapter build failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
fn newest(path: &Path) -> SystemTime {
    let mut latest = fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            latest = latest.max(newest(&entry.unwrap().path()));
        }
    }
    latest
}
fn main() {
    if env::var_os("CARGO_FEATURE_STUDIO").is_none() {
        return;
    }
    for path in ["studio-web/dist", "studio-templates", "studio-assets/fonts"] {
        println!("cargo:rerun-if-changed={path}");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    cc::Build::new().file("src/studio/sensors/macos.m").flag("-fobjc-arc").flag("-fblocks").compile("trofeo_sensors");
    cc::Build::new().file("src/studio/acceleration/jpeg_macos.m").flag("-fobjc-arc").compile("trofeo_jpeg");
    println!("cargo:rerun-if-changed=src/studio/acceleration/jpeg_macos.m");
    for framework in ["VideoToolbox", "CoreMedia", "CoreVideo"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=IOKit");
    println!("cargo:rerun-if-changed=src/studio/sensors/macos.m");
    let vendor = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("vendor/mediaremote-adapter");
    println!("cargo:rerun-if-changed=vendor/mediaremote-adapter");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("MediaRemoteAdapter");
    if !out.exists() || newest(&vendor) > newest(&out) {
        let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
            Ok("aarch64") => "arm64",
            Ok("x86_64") => "x86_64",
            _ => panic!("Unsupported macOS media architecture"),
        };
        let mut clang = Command::new("/usr/bin/xcrun");
        clang.args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-dynamiclib",
            "-fobjc-arc",
            "-fvisibility=default",
            "-fblocks",
            "-O2",
            "-mmacosx-version-min=14.2",
            "-install_name",
            "@rpath/MediaRemoteAdapter",
        ]);
        clang
            .arg("-I")
            .arg(vendor.join("include"))
            .arg("-I")
            .arg(vendor.join("src"));
        for source in [
            "adapter/env.m",
            "adapter/get.m",
            "adapter/globals.m",
            "adapter/keys.m",
            "adapter/now_playing.m",
            "adapter/repeat.m",
            "adapter/seek.m",
            "adapter/send.m",
            "adapter/shuffle.m",
            "adapter/speed.m",
            "adapter/stream.m",
            "adapter/commands.m",
            "adapter/test.m",
            "private/MediaRemote.m",
            "utility/Debounce.m",
            "utility/helpers.m",
        ] {
            clang.arg(vendor.join("src").join(source));
        }
        clang
            .args([
                "-framework",
                "Foundation",
                "-framework",
                "AppKit",
                "-framework",
                "UniformTypeIdentifiers",
                "-o",
            ])
            .arg(&out);
        run(&mut clang);
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&out));
    }
    println!("cargo:rustc-env=TROFEO_MEDIA_ADAPTER={}", out.display());
}
