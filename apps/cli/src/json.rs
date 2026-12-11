//! Shared JSON serialization for CLI contracts.
//!
//! Every machine-readable output ends with a newline so shell pipelines see a
//! complete line and files are well formed without post-processing.

use std::io;

use serde::Serialize;

/// Serializes a value, optionally pretty, and appends a trailing newline.
///
/// # Errors
///
/// Returns an I/O error when the value cannot be serialized.
pub fn to_bytes<T: Serialize + ?Sized>(value: &T, pretty: bool) -> io::Result<Vec<u8>> {
    let mut json = if pretty {
        serde_json::to_vec_pretty(value)
    } else {
        serde_json::to_vec(value)
    }
    .map_err(io::Error::other)?;
    json.push(b'\n');
    Ok(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_a_newline_and_honors_pretty_printing() {
        let value = serde_json::json!({"a": 1});
        let compact = to_bytes(&value, false).expect("compact");
        assert_eq!(compact, b"{\"a\":1}\n".to_vec());
        let pretty = to_bytes(&value, true).expect("pretty");
        assert!(pretty.ends_with(b"\n"));
        assert!(pretty.len() > compact.len());
    }
}
