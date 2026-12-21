//! Optional host helper for a source checkout. The Finder app calls the
//! very same function directly. The guest depends on neither executable.
mod screen;
fn main() {
    if let Some((w, h)) = screen::viewport() {
        println!("{w}x{h}");
    }
}
