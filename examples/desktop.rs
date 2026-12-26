// Run the same UI on a PC with its microphone: cargo run --release --example desktop
fn main() -> eframe::Result {
    mctune::run(eframe::NativeOptions::default(), mctune::Platform::default())
}
