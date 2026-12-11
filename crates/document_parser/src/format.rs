//! Container detection based on magic bytes first, extension second.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sonovia_domain::{DocumentError, DocumentFormat, DocumentResult};

/// Number of leading bytes inspected to identify a PDF header.
const PDF_SNIFF_BYTES: usize = 1024;

const PDF_MAGIC: &[u8] = b"%PDF-";
const ZIP_LOCAL_HEADER: &[u8] = b"PK\x03\x04";
const ZIP_EMPTY_ARCHIVE: &[u8] = b"PK\x05\x06";

/// Detects whether a path contains an EPUB package or a PDF document.
///
/// Magic bytes win over the extension so a misnamed file is still handled by
/// the right parser. The extension is only a fallback for files whose header
/// is inconclusive.
///
/// # Errors
///
/// Returns [`DocumentError::Io`] when the file cannot be opened or read, and
/// [`DocumentError::UnsupportedFormat`] when neither the header nor the
/// extension identifies a supported container.
pub fn detect_format(path: impl AsRef<Path>) -> DocumentResult<DocumentFormat> {
    let path = path.as_ref();
    let mut header = [0_u8; PDF_SNIFF_BYTES];
    let read = read_header(path, &mut header)?;
    let header = &header[..read];

    if header.starts_with(ZIP_LOCAL_HEADER) || header.starts_with(ZIP_EMPTY_ARCHIVE) {
        return Ok(DocumentFormat::Epub);
    }
    if header
        .windows(PDF_MAGIC.len())
        .any(|window| window == PDF_MAGIC)
    {
        return Ok(DocumentFormat::Pdf);
    }
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        if let Some(format) = DocumentFormat::parse(extension) {
            return Ok(format);
        }
    }

    Err(DocumentError::UnsupportedFormat(format!(
        "{} does not look like an EPUB or PDF file",
        path.display()
    )))
}

fn read_header(path: &Path, buffer: &mut [u8]) -> DocumentResult<usize> {
    let mut file = File::open(path)?;
    let mut total = 0;
    loop {
        let read = file.read(&mut buffer[total..])?;
        if read == 0 {
            break;
        }
        total += read;
        if total == buffer.len() {
            break;
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use tempfile::{tempdir, TempDir};

    use super::*;

    fn write(contents: &[u8], name: &str) -> (TempDir, PathBuf) {
        let directory = tempdir().expect("temp dir");
        let path = directory.path().join(name);
        fs::write(&path, contents).expect("write fixture");
        (directory, path)
    }

    #[test]
    fn detects_pdf_by_magic_bytes() {
        let (_directory, path) = write(b"%PDF-1.7\n...", "book.bin");
        assert_eq!(detect_format(&path).unwrap(), DocumentFormat::Pdf);
    }

    #[test]
    fn detects_epub_by_zip_header() {
        let (_directory, path) = write(b"PK\x03\x04rest", "book.bin");
        assert_eq!(detect_format(&path).unwrap(), DocumentFormat::Epub);
    }

    #[test]
    fn detects_pdf_header_beyond_the_first_bytes() {
        let mut bytes = vec![0_u8; 40];
        bytes.extend_from_slice(b"%PDF-1.4");
        let (_directory, path) = write(&bytes, "book.bin");
        assert_eq!(detect_format(&path).unwrap(), DocumentFormat::Pdf);
    }

    #[test]
    fn falls_back_to_the_extension() {
        let (_directory, path) = write(b"not a real pdf", "book.pdf");
        assert_eq!(detect_format(&path).unwrap(), DocumentFormat::Pdf);
    }

    #[test]
    fn rejects_unknown_containers() {
        let (_directory, path) = write(b"plain text", "book.txt");
        let error = detect_format(&path).unwrap_err();
        assert!(matches!(error, DocumentError::UnsupportedFormat(_)));
    }

    #[test]
    fn missing_files_are_io_errors() {
        let error = detect_format("/definitely/not/a/book.epub").unwrap_err();
        assert!(matches!(error, DocumentError::Io(_)));
    }
}
