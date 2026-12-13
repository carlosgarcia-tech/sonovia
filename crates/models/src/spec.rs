//! The two voice models Sonovia supports, with their pinned download data.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::ModelError;

/// Spanish offline voice.
pub const SPANISH_VOICE: &str = "es_MX-claude-high";

/// English offline voice.
pub const ENGLISH_VOICE: &str = "en_US-libritts_r-medium";

/// Release that hosts both Piper models.
const RELEASE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models";

/// Everything needed to download and install one voice.
///
/// The size and digest pin the exact archives Sonovia downloads. Updating a
/// model means updating the URL, the size, the digest and, when the archive
/// layout changes, the file names in this struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSpec {
    /// Voice name, also the directory installed under the model root.
    pub voice: String,
    /// Archive URL.
    pub url: String,
    /// Exact size of the archive in bytes.
    pub bytes: u64,
    /// Lowercase hexadecimal SHA-256 of the archive.
    pub sha256: String,
    /// Directory inside the archive that holds the model.
    pub archive_dir: String,
    /// `.onnx` file name inside that directory.
    pub model_file: String,
}

/// Catalog in installation order.
///
/// The Spanish archive also carries the shared `espeak-ng-data`, so it is
/// installed first; the English voice copies that directory when its own
/// archive does not include it.
pub fn catalog() -> [ModelSpec; 2] {
    [
        ModelSpec {
            voice: SPANISH_VOICE.to_owned(),
            url: format!("{RELEASE_URL}/vits-piper-{SPANISH_VOICE}.tar.bz2"),
            bytes: 67_207_890,
            sha256: "ec33fb689c248fe64810aab564cba97babf0f506672cfd404928d46e751a4721".to_owned(),
            archive_dir: format!("vits-piper-{SPANISH_VOICE}"),
            model_file: format!("{SPANISH_VOICE}.onnx"),
        },
        ModelSpec {
            voice: ENGLISH_VOICE.to_owned(),
            url: format!("{RELEASE_URL}/vits-piper-{ENGLISH_VOICE}.tar.bz2"),
            bytes: 82_038_311,
            sha256: "10dc268f3e371696d721486123e2705a9fc1faa113491979fde4d88dba1f1b1c".to_owned(),
            archive_dir: format!("vits-piper-{ENGLISH_VOICE}"),
            model_file: format!("{ENGLISH_VOICE}.onnx"),
        },
    ]
}

/// What the app needs to know before offering the offline engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelStatus {
    /// Whether both voices are installed and usable.
    pub installed: bool,
    /// Voices that are missing or incomplete.
    pub missing: Vec<String>,
    /// Bytes that a download of the missing voices would transfer.
    pub required_bytes: u64,
    /// Bytes of a complete installation.
    pub total_bytes: u64,
}

/// Models that are missing or incomplete, in installation order.
pub(crate) fn plan(root: &Path) -> Vec<ModelSpec> {
    catalog()
        .into_iter()
        .filter(|spec| !is_installed(root, spec))
        .collect()
}

/// Current installation status.
pub(crate) fn status(root: &Path) -> ModelStatus {
    let specs = catalog();
    let missing: Vec<ModelSpec> = specs
        .iter()
        .filter(|spec| !is_installed(root, spec))
        .cloned()
        .collect();
    ModelStatus {
        installed: missing.is_empty(),
        missing: missing.iter().map(|spec| spec.voice.clone()).collect(),
        required_bytes: missing.iter().map(|spec| spec.bytes).sum(),
        total_bytes: specs.iter().map(|spec| spec.bytes).sum(),
    }
}

/// Directory installed for one voice.
pub(crate) fn voice_dir(root: &Path, voice: &str) -> PathBuf {
    root.join(voice)
}

/// Whether one voice has every file the offline engine opens.
///
/// The engine checks existence, so this also rejects empty models and empty
/// `espeak-ng-data` directories: a truncated download must never count as
/// installed.
pub(crate) fn is_installed(root: &Path, spec: &ModelSpec) -> bool {
    let directory = voice_dir(root, &spec.voice);
    let model = directory.join("model.onnx");
    let tokens = directory.join("tokens.txt");
    let data = directory.join("espeak-ng-data");
    model
        .metadata()
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
        && tokens.is_file()
        && has_entries(&data)
}

/// Whether a directory exists and contains at least one entry.
pub(crate) fn has_entries(directory: &Path) -> bool {
    directory
        .read_dir()
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

/// Checks the layout after unpacking, before moving it into place.
///
/// # Errors
///
/// Returns [`ModelError::Incomplete`] when the archive lacks the model, the
/// tokens or the phonemizer data.
pub(crate) fn validate_staged(spec: &ModelSpec, staged: &Path) -> Result<(), ModelError> {
    let model = staged.join("model.onnx");
    if !model.is_file() {
        return Err(ModelError::Incomplete {
            voice: spec.voice.clone(),
            path: model,
        });
    }
    let tokens = staged.join("tokens.txt");
    if !tokens.is_file() {
        return Err(ModelError::Incomplete {
            voice: spec.voice.clone(),
            path: tokens,
        });
    }
    let data = staged.join("espeak-ng-data");
    if !has_entries(&data) {
        return Err(ModelError::Incomplete {
            voice: spec.voice.clone(),
            path: data,
        });
    }
    Ok(())
}
