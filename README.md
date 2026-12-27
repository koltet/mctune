# McTune

A small tuner for string instruments on Android, written in Rust with [egui](https://github.com/emilk/egui). Pick an instrument and a tuning, play a string, and follow the needle. Tap a string to hear its note, or hold it to listen for that one only. Talking and other noise nearby are ignored, unless you turn that off in settings. McTune remembers the last tuning, and keeps the screen on until a minute after the last note.

The metronome icon opens a metronome from 30 to 250 beats per minute, with 1 to 12 beats per bar and tap tempo. The microphone is off while it is open.

Settings also has a chromatic mode, which shows any note, auto-advance, which locks the next string once one is in tune, and the concert pitch (A4, 400 to 480 Hz). Make your own tunings under Custom in the list of tunings.

## Install

Download `mctune.apk` from the [latest release](https://github.com/koltet/mctune/releases/latest) and open it on the phone. It needs Android 8 or newer and a 64-bit ARM processor.

## Updates

McTune looks for a newer release each time it starts, downloads it and hands it to Android's installer. The first time, Android asks you to allow McTune to install apps. After that, Android 12 to 16 update without a tap once you leave the app; other versions ask you to confirm each update. Settings, behind the cog, shows the installed version and can turn auto-update off.

## Privacy

Sound from the microphone is analysed on the phone and never stored or sent, and the microphone is released when you leave the app. The only network access is the update check, which you can turn off in settings. It asks github.com for the latest release and downloads its `mctune.apk` if it is newer. The request names the app, but not you or your phone.

## Build

On Windows, with Rust, its `aarch64-linux-android` target and `cargo install cargo-apk`. [build.ps1](build.ps1) shows where it looks for the JDK, Android SDK and NDK.

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1   # -> target\release\apk\mctune.apk
cargo test --lib
```

## License

[MIT](LICENSE). The bundled Carlito font is under the [SIL Open Font License](assets/Carlito-OFL.txt), and the egui copies in `vendor` are under [MIT](vendor/LICENSE-MIT).
