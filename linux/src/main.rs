#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> gtk4::glib::ExitCode {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("ShotMate for Linux only runs on Linux. Use `cargo test --lib` to run the portable tests.");
    std::process::exit(1);
}
