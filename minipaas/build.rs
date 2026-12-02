// rust-embed bakes ui/dist into release builds: rebuild when the UI build changes
// (also when ui/dist first appears, which cargo would not notice on its own).
fn main() {
    println!("cargo:rerun-if-changed=ui/dist");
}
