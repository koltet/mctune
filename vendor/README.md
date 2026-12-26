Copies of egui 0.31.1 crates with one change each, used through `[patch.crates-io]` in Cargo.toml.
Drop them if a newer egui includes the same fixes.

- `egui_glow`: the shaders use `highp`. With `mediump`, phones can't address the wide font texture precisely
  and draw slivers of neighbouring letters.
- `egui-winit`: Android's Back button arrives as `Key::Escape` (it was dropped).

The licence of both is in `LICENSE-MIT`.
