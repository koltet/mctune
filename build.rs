use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // Oboe (C++) links c++_static but not the ABI half of the runtime; without it Android can't load the app.
        println!("cargo:rustc-link-lib=c++abi");
        // Make a missing symbol a build error instead of a crash on launch.
        println!("cargo:rustc-cdylib-link-arg=-Wl,-z,defs");
        // Newer phones use 16 KB memory pages and may refuse libraries aligned to 4 KB.
        println!("cargo:rustc-cdylib-link-arg=-Wl,-z,max-page-size=16384");
        // `strip = true` in Cargo.toml has no effect on this build, so the linker drops the symbol names.
        println!("cargo:rustc-cdylib-link-arg=-Wl,--strip-all");
        compile_java();
    }
}

/// java/*.java -> OUT_DIR/classes.dex, which android.rs embeds.
fn compile_java() {
    println!("cargo:rerun-if-changed=java");
    let dir = |name| PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("{name} is not set; build with build.ps1")));
    let (java, sdk, out) = (dir("JAVA_HOME").join("bin"), dir("ANDROID_HOME"), dir("OUT_DIR"));
    let android = sdk.join("platforms/android-34/android.jar");
    let run = |cmd: &mut Command| assert!(cmd.status().unwrap().success(), "{cmd:?} failed");
    let names = ["Life", "Updater"];
    run(Command::new(java.join("javac")).args(["--release", "11", "-cp"]).arg(&android).arg("-d").arg(&out)
        .args(names.map(|name| format!("java/{name}.java"))));
    run(Command::new(java.join("java")).arg("-cp").arg(sdk.join("build-tools/34.0.0/lib/d8.jar"))
        .args(["com.android.tools.r8.D8", "--release", "--min-api", "26", "--lib"]).arg(&android).arg("--output").arg(&out)
        .args(names.map(|name| out.join(format!("com/koltet/mctune/{name}.class")))));
}
