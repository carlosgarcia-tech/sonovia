//! Cross-platform path helpers.
//!
//! `std::fs::canonicalize` returns a *verbatim* path on Windows
//! (`\\?\C:\Books\a.epub`). Sonovia stores the canonical book path in SQLite
//! and shows it in the interface, so the Windows-only prefix would leak into
//! the database and the UI. The helpers here keep one portable representation
//! on every platform without losing long-path support.

use std::io;
use std::path::{Path, PathBuf};

/// Prefix Windows adds to opt into long paths.
const VERBATIM_PREFIX: &str = r"\\?\";
/// Verbatim form of a UNC path: `\\?\UNC\server\share`.
const VERBATIM_UNC_PREFIX: &str = r"\\?\UNC\";
/// Longest plain path, in characters, that is still safe without the prefix.
///
/// Windows limits non-verbatim paths to `MAX_PATH` (260 characters). The margin
/// covers the temporary names FFmpeg and SQLite add before the final rename.
const MAX_PLAIN_PATH_CHARS: usize = 240;

/// Canonicalizes `path` without the Windows verbatim prefix.
///
/// # Errors
///
/// Returns the same [`io::Error`] as [`std::fs::canonicalize`] when the path
/// does not exist or cannot be resolved.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
///
/// let path = sonovia_application::paths::canonicalize(Path::new("book.epub"))?;
/// println!("{}", path.display());
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)?;
    let text = canonical.to_string_lossy();
    let normalized = without_verbatim_prefix(&text);
    if normalized == text {
        return Ok(canonical);
    }
    Ok(PathBuf::from(normalized))
}

/// Removes the Windows verbatim prefix from a canonical path when it is safe.
///
/// The prefix is kept for device paths (`\\?\Volume{...}`) and for paths that
/// would exceed the plain Windows limit, because dropping it there would break
/// access instead of improving readability.
///
/// # Examples
///
/// ```
/// use sonovia_application::paths::without_verbatim_prefix;
///
/// assert_eq!(without_verbatim_prefix(r"\\?\C:\Books\a.epub"), r"C:\Books\a.epub");
/// assert_eq!(without_verbatim_prefix("/home/ana/a.epub"), "/home/ana/a.epub");
/// ```
pub fn without_verbatim_prefix(canonical: &str) -> String {
    let plain = if let Some(rest) = canonical.strip_prefix(VERBATIM_UNC_PREFIX) {
        format!(r"\\{rest}")
    } else if let Some(rest) = canonical.strip_prefix(VERBATIM_PREFIX) {
        if !is_drive_path(rest) {
            return canonical.to_owned();
        }
        rest.to_owned()
    } else {
        return canonical.to_owned();
    };
    if plain.chars().count() > MAX_PLAIN_PATH_CHARS {
        canonical.to_owned()
    } else {
        plain
    }
}

/// Reports whether `path` starts with a Windows drive designator (`C:`).
fn is_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_plain_paths_unchanged() {
        assert_eq!(
            without_verbatim_prefix("/home/ana/libro.epub"),
            "/home/ana/libro.epub"
        );
        assert_eq!(
            without_verbatim_prefix(r"C:\Books\a.epub"),
            r"C:\Books\a.epub"
        );
    }

    #[test]
    fn removes_the_prefix_from_drive_paths() {
        assert_eq!(
            without_verbatim_prefix(r"\\?\C:\Users\Ana\libro.epub"),
            r"C:\Users\Ana\libro.epub"
        );
    }

    #[test]
    fn rebuilds_unc_paths_without_the_prefix() {
        assert_eq!(
            without_verbatim_prefix(r"\\?\UNC\server\share\libro.epub"),
            r"\\server\share\libro.epub"
        );
    }

    #[test]
    fn keeps_the_prefix_for_device_paths() {
        let device = r"\\?\Volume{1a2b}\book.epub";
        assert_eq!(without_verbatim_prefix(device), device);
    }

    #[test]
    fn keeps_the_prefix_for_paths_that_need_it() {
        let long = format!(r"\\?\C:\{}", "a".repeat(MAX_PLAIN_PATH_CHARS));
        assert_eq!(without_verbatim_prefix(&long), long);
    }

    #[test]
    fn canonicalizes_a_local_file() {
        let directory = tempfile::tempdir().expect("temp dir");
        let file = directory.path().join("book.epub");
        std::fs::write(&file, b"content").expect("write");

        let canonical = canonicalize(&file).expect("canonical");
        assert!(canonical.is_absolute());
        assert!(!canonical.to_string_lossy().starts_with(VERBATIM_PREFIX));
    }
}
