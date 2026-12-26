# Builds target\release\apk\mctune.apk (signed with the debug key; fine for sideloading).
$env:JAVA_HOME = "$HOME\Android\jdk-17.0.21.1+2"
$env:ANDROID_HOME = "$HOME\Android\Sdk"
$env:ANDROID_NDK_ROOT = "$HOME\Android\Sdk\ndk\27.2.12479018"
$env:CARGO_APK_RELEASE_KEYSTORE = "$HOME\.android\debug.keystore"
$env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD = "android"
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"
# Keeps the Windows account name out of the source paths in the APK.
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=~"
Set-Location $PSScriptRoot
cargo apk build --lib --release
