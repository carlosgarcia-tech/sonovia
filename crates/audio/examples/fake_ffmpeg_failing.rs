//! Test fixture for `tests/ffmpeg.rs`: fails with a known stderr and exit code.

fn main() {
    eprintln!("codec exploded");
    std::process::exit(3);
}
