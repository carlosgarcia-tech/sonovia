//! Deterministic audio assembler for tests.
//!
//! It records every call and can return a fixed duration, which lets the
//! application tests check manifests, tolerances and skip rules without
//! invoking FFmpeg.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;
use sonovia_domain::{AssembledAudio, AudioAssembler, AudioError, AudioFragment, AudioResult};

/// One assembly call recorded by [`FakeAudioAssembler`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyCall {
    /// Number of fragments that reached the assembler.
    pub fragments: usize,
    /// Destination requested by the caller.
    pub output: PathBuf,
}

/// Test assembler that writes a small deterministic file.
pub struct FakeAudioAssembler {
    duration_ms: u64,
    bytes: u64,
    fail: bool,
    calls: Mutex<Vec<AssemblyCall>>,
}

impl FakeAudioAssembler {
    /// Creates an assembler that reports `duration_ms` and `bytes` per file.
    pub fn new(duration_ms: u64, bytes: u64) -> Self {
        Self {
            duration_ms,
            bytes,
            fail: false,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Makes every assembly call fail with a process error.
    pub fn failing(mut self) -> Self {
        self.fail = true;
        self
    }

    /// Calls recorded so far, in completion order.
    pub fn calls(&self) -> Vec<AssemblyCall> {
        self.calls
            .lock()
            .expect("test mutex is not poisoned")
            .clone()
    }
}

#[async_trait]
impl AudioAssembler for FakeAudioAssembler {
    async fn assemble(
        &self,
        fragments: &[AudioFragment],
        output: &Path,
    ) -> AudioResult<AssembledAudio> {
        self.calls
            .lock()
            .expect("test mutex is not poisoned")
            .push(AssemblyCall {
                fragments: fragments.len(),
                output: output.to_path_buf(),
            });
        if self.fail {
            return Err(AudioError::Process {
                tool: "fake".to_owned(),
                status: Some(1),
                stderr: "fake assembly failure".to_owned(),
            });
        }
        tokio::fs::write(output, vec![0u8; usize::try_from(self.bytes).unwrap_or(0)])
            .await
            .map_err(|error| AudioError::Io {
                context: "write fake audio",
                reason: error.to_string(),
            })?;
        Ok(AssembledAudio {
            bytes: self.bytes,
            duration_ms: self.duration_ms,
        })
    }

    async fn probe_duration(&self, _path: &Path) -> AudioResult<u64> {
        Ok(self.duration_ms)
    }
}
