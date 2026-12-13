//! Streaming download, verification and atomic installation.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bzip2::read::BzDecoder;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::error::{io, ModelError};
use crate::spec::{self, ModelSpec};

/// Staging directory created under the model root.
pub(crate) const DOWNLOAD_DIR: &str = ".downloads";

/// User agent sent to the model host.
const USER_AGENT: &str = concat!("Sonovia/", env!("CARGO_PKG_VERSION"));

/// Bytes between progress callbacks during the download.
const PROGRESS_STEP: u64 = 256 * 1024;

/// Cooperative cancellation for one download.
///
/// The webview flips it from the cancel command; the blocking download thread
/// checks it between chunks and between archive entries.
#[derive(Debug, Default)]
pub struct DownloadControl {
    cancelled: AtomicBool,
}

impl DownloadControl {
    /// Creates a control that has not been cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the download to stop as soon as it can.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether [`Self::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Step the download is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Receiving the archive.
    Downloading,
    /// Comparing the SHA-256.
    Verifying,
    /// Unpacking the `.tar.bz2`.
    Extracting,
    /// Moving the finished voice into the model root.
    Installing,
    /// The voice is installed and usable.
    Completed,
}

/// Progress sent to the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelProgress {
    /// Voice being processed.
    pub voice: String,
    /// Current step.
    pub phase: Phase,
    /// Bytes processed for this voice.
    pub downloaded: u64,
    /// Bytes of this voice's archive.
    pub total: u64,
    /// Bytes processed across every voice in the run.
    pub overall_downloaded: u64,
    /// Bytes across every voice in the run.
    pub overall_total: u64,
}

/// Runs the download plan.
///
/// The staging directory is removed whether the run succeeds, fails or is
/// cancelled, so a partial archive never becomes a usable voice.
pub(crate) fn run<F>(
    root: &Path,
    specs: &[ModelSpec],
    control: &DownloadControl,
    progress: &mut F,
) -> Result<(), ModelError>
where
    F: FnMut(ModelProgress),
{
    let downloads = root.join(DOWNLOAD_DIR);
    let overall_total = specs.iter().map(|spec| spec.bytes).sum();
    let result = run_inner(root, &downloads, specs, control, progress, overall_total);
    let _ = fs::remove_dir_all(&downloads);
    result
}

fn run_inner<F>(
    root: &Path,
    downloads: &Path,
    specs: &[ModelSpec],
    control: &DownloadControl,
    progress: &mut F,
    overall_total: u64,
) -> Result<(), ModelError>
where
    F: FnMut(ModelProgress),
{
    fs::create_dir_all(downloads).map_err(|error| io("create the download directory", error))?;
    let mut done = 0;

    for spec in specs {
        if control.is_cancelled() {
            return Err(ModelError::Cancelled);
        }

        let archive = downloads.join(format!("{}.tar.bz2.part", spec.voice));
        let staging = downloads.join(format!("staging-{}", spec.voice));
        let _ = fs::remove_file(&archive);
        let _ = fs::remove_dir_all(&staging);

        download_archive(spec, &archive, done, overall_total, control, progress)?;
        extract_archive(
            spec,
            &archive,
            &staging,
            done,
            overall_total,
            control,
            progress,
        )?;

        let staged = staging.join(&spec.archive_dir);
        let model = staged.join(&spec.model_file);
        if !model.is_file() {
            return Err(ModelError::Incomplete {
                voice: spec.voice.clone(),
                path: model,
            });
        }
        if spec.model_file != "model.onnx" {
            fs::rename(&model, staged.join("model.onnx"))
                .map_err(|error| io("name the model file", error))?;
        }

        if !spec::has_entries(&staged.join("espeak-ng-data")) {
            let donor = find_espeak(root, &spec.voice).ok_or_else(|| ModelError::Incomplete {
                voice: spec.voice.clone(),
                path: staged.join("espeak-ng-data"),
            })?;
            copy_directory(&donor, &staged.join("espeak-ng-data"), control)?;
        }
        spec::validate_staged(spec, &staged)?;

        emit(
            progress,
            spec,
            Phase::Installing,
            spec.bytes,
            done,
            overall_total,
        );
        install(root, spec, &staged)?;

        let _ = fs::remove_file(&archive);
        let _ = fs::remove_dir_all(&staging);
        done += spec.bytes;
        emit(
            progress,
            spec,
            Phase::Completed,
            spec.bytes,
            done,
            overall_total,
        );
    }

    Ok(())
}

fn download_archive<F>(
    spec: &ModelSpec,
    archive: &Path,
    done: u64,
    overall_total: u64,
    control: &DownloadControl,
    progress: &mut F,
) -> Result<(), ModelError>
where
    F: FnMut(ModelProgress),
{
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let response = agent
        .get(&spec.url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| network_error(&spec.voice, error))?;

    if let Some(length) = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
    {
        if length != spec.bytes {
            return Err(ModelError::Size {
                voice: spec.voice.clone(),
                expected: spec.bytes,
                actual: length,
            });
        }
    }

    let mut reader = response.into_reader();
    let mut file = File::create(archive).map_err(|error| io("create the model archive", error))?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0;
    let mut last_emit = 0;
    let mut buffer = vec![0_u8; 64 * 1024];

    loop {
        if control.is_cancelled() {
            return Err(ModelError::Cancelled);
        }
        let read = reader
            .read(&mut buffer)
            .map_err(|error| io("read the model archive", error))?;
        if read == 0 {
            break;
        }
        downloaded += read as u64;
        if downloaded > spec.bytes {
            return Err(ModelError::Size {
                voice: spec.voice.clone(),
                expected: spec.bytes,
                actual: downloaded,
            });
        }
        file.write_all(&buffer[..read])
            .map_err(|error| io("write the model archive", error))?;
        hasher.update(&buffer[..read]);
        if last_emit == 0 || downloaded - last_emit >= PROGRESS_STEP || downloaded == spec.bytes {
            last_emit = downloaded;
            emit(
                progress,
                spec,
                Phase::Downloading,
                downloaded,
                done,
                overall_total,
            );
        }
    }
    file.flush()
        .map_err(|error| io("flush the model archive", error))?;
    file.sync_all()
        .map_err(|error| io("sync the model archive", error))?;

    if downloaded != spec.bytes {
        return Err(ModelError::Size {
            voice: spec.voice.clone(),
            expected: spec.bytes,
            actual: downloaded,
        });
    }

    emit(
        progress,
        spec,
        Phase::Verifying,
        downloaded,
        done,
        overall_total,
    );
    let actual: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if !actual.eq_ignore_ascii_case(&spec.sha256) {
        return Err(ModelError::Checksum {
            voice: spec.voice.clone(),
            expected: spec.sha256.clone(),
            actual,
        });
    }
    Ok(())
}

fn extract_archive<F>(
    spec: &ModelSpec,
    archive: &Path,
    staging: &Path,
    done: u64,
    overall_total: u64,
    control: &DownloadControl,
    progress: &mut F,
) -> Result<(), ModelError>
where
    F: FnMut(ModelProgress),
{
    emit(
        progress,
        spec,
        Phase::Extracting,
        spec.bytes,
        done,
        overall_total,
    );
    fs::create_dir_all(staging).map_err(|error| io("create the staging directory", error))?;
    let file = File::open(archive).map_err(|error| io("open the model archive", error))?;
    let decoder = BzDecoder::new(file);
    let mut tar = Archive::new(decoder);
    let entries = tar.entries().map_err(|error| archive_error(spec, error))?;

    for entry in entries {
        if control.is_cancelled() {
            return Err(ModelError::Cancelled);
        }
        let mut entry = entry.map_err(|error| archive_error(spec, error))?;
        let path = entry
            .path()
            .map_err(|error| archive_error(spec, error))?
            .into_owned();
        if !is_safe(&path) {
            return Err(ModelError::Archive {
                voice: spec.voice.clone(),
                reason: format!("refusing to unpack {}", path.display()),
            });
        }
        let unpacked = entry
            .unpack_in(staging)
            .map_err(|error| archive_error(spec, error))?;
        if !unpacked {
            return Err(ModelError::Archive {
                voice: spec.voice.clone(),
                reason: format!("{} escapes the staging directory", path.display()),
            });
        }
    }
    Ok(())
}

fn install(root: &Path, spec: &ModelSpec, staged: &Path) -> Result<(), ModelError> {
    let destination = spec::voice_dir(root, &spec.voice);
    let backup = root.join(format!(".{}.backup", spec.voice));
    if backup.exists() {
        fs::remove_dir_all(&backup).map_err(|error| io("remove a stale model backup", error))?;
    }
    if destination.exists() {
        fs::rename(&destination, &backup)
            .map_err(|error| io("move the previous model aside", error))?;
    }
    match fs::rename(staged, &destination) {
        Ok(()) => {
            let _ = fs::remove_dir_all(&backup);
            Ok(())
        }
        Err(error) => {
            if backup.exists() && !destination.exists() {
                let _ = fs::rename(&backup, &destination);
            }
            Err(io("install the model", error))
        }
    }
}

/// Finds an installed directory that can provide the shared phonemizer data.
fn find_espeak(root: &Path, except: &str) -> Option<std::path::PathBuf> {
    spec::catalog()
        .into_iter()
        .filter(|spec| spec.voice != except)
        .map(|spec| spec::voice_dir(root, &spec.voice).join("espeak-ng-data"))
        .find(|directory| spec::has_entries(directory))
}

fn copy_directory(from: &Path, to: &Path, control: &DownloadControl) -> Result<(), ModelError> {
    fs::create_dir_all(to).map_err(|error| io("create espeak-ng-data", error))?;
    for entry in fs::read_dir(from).map_err(|error| io("read espeak-ng-data", error))? {
        if control.is_cancelled() {
            return Err(ModelError::Cancelled);
        }
        let entry = entry.map_err(|error| io("read espeak-ng-data", error))?;
        let target = to.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| io("inspect espeak-ng-data", error))?;
        if file_type.is_dir() {
            copy_directory(&entry.path(), &target, control)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &target).map_err(|error| io("copy espeak-ng-data", error))?;
        }
    }
    Ok(())
}

fn is_safe(path: &Path) -> bool {
    path.components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

fn emit<F>(
    progress: &mut F,
    spec: &ModelSpec,
    phase: Phase,
    downloaded: u64,
    done: u64,
    overall_total: u64,
) where
    F: FnMut(ModelProgress),
{
    let overall_downloaded = (done + downloaded).min(overall_total);
    progress(ModelProgress {
        voice: spec.voice.clone(),
        phase,
        downloaded,
        total: spec.bytes,
        overall_downloaded,
        overall_total,
    });
}

fn network_error(voice: &str, error: ureq::Error) -> ModelError {
    let reason = match error {
        ureq::Error::Status(code, _) => format!("HTTP {code}"),
        ureq::Error::Transport(transport) => transport.to_string(),
    };
    ModelError::Network {
        voice: voice.to_owned(),
        reason,
    }
}

fn archive_error(spec: &ModelSpec, error: std::io::Error) -> ModelError {
    ModelError::Archive {
        voice: spec.voice.clone(),
        reason: error.to_string(),
    }
}
