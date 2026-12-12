//! Test fixture for `tests/ffmpeg.rs`: imitates `ffmpeg` writing a payload.
//!
//! `cargo test` builds the examples so the process-boundary tests can exercise
//! the real spawn path on every platform without requiring a codec.

use std::io;

fn main() -> io::Result<()> {
    // The assembly adapter passes the output file as the last argument.
    let output = std::env::args_os()
        .next_back()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing output path"))?;
    std::fs::write(output, b"audio")
}
