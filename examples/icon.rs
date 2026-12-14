//! Renders Meissa's icon: Acrux's sky turned cool and dimmed, with Meissa's mark (`mark.rs`) on
//! top, clipped to a rounded square. Offscreen (wgpu), no window.
//!
//! ```sh
//! cargo run --example icon   # writes assets/meissa.png and assets/meissa-<engine>.png (256 px)
//! ```

// egui_kittest needs `accesskit`, which Android builds don't have.
#[cfg(not(target_os = "android"))]
#[path = "headless.rs"]
mod headless;

#[cfg(not(target_os = "android"))]
#[path = "mark.rs"]
mod mark;

#[cfg(not(target_os = "android"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    headless::main()
}

#[cfg(target_os = "android")]
fn main() {
    eprintln!("the icon is rendered on a desktop");
}
