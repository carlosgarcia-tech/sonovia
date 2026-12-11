//! Deterministic TTS engine for tests.
//!
//! It records every call and can fail or add latency, which lets orchestration
//! tests exercise fallback, retry, failure isolation and concurrency without a
//! network connection.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use sonovia_domain::{
    AudioFormat, AudioOutput, BoundaryEvent, BoundaryKind, Language, TtsEngine, TtsError,
    TtsOptions, TtsResult,
};

/// One call recorded by [`FakeTtsEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedCall {
    /// Text after normalization and respelling.
    pub text: String,
    /// Voice short name.
    pub voice: String,
    /// Requested MP3 profile.
    pub format: AudioFormat,
    /// Requested boundary granularity.
    pub boundary: BoundaryKind,
}

/// Test engine that returns a small deterministic audio payload.
pub struct FakeTtsEngine {
    calls: Mutex<Vec<RecordedCall>>,
    fail: bool,
    fail_english: bool,
    delay: Duration,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
}

impl Default for FakeTtsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeTtsEngine {
    /// Creates an engine that succeeds immediately.
    pub fn new() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            fail: false,
            fail_english: false,
            delay: Duration::ZERO,
            in_flight: AtomicUsize::new(0),
            max_in_flight: AtomicUsize::new(0),
        }
    }

    /// Creates an engine that fails every call with a synthesis error.
    pub fn failing() -> Self {
        Self {
            fail: true,
            ..Self::new()
        }
    }

    /// Creates an engine that fails only English voices, to test fallback.
    pub fn failing_english() -> Self {
        Self {
            fail_english: true,
            ..Self::new()
        }
    }

    /// Adds latency so concurrent calls can overlap.
    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Calls recorded so far, in completion order.
    pub fn calls(&self) -> Vec<RecordedCall> {
        self.calls
            .lock()
            .expect("test mutex is not poisoned")
            .clone()
    }

    /// Highest number of simultaneous calls observed.
    pub fn max_in_flight(&self) -> usize {
        self.max_in_flight.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl TtsEngine for FakeTtsEngine {
    async fn synthesize(&self, text: &str, options: &TtsOptions) -> TtsResult<AudioOutput> {
        self.calls
            .lock()
            .expect("test mutex is not poisoned")
            .push(RecordedCall {
                text: text.to_owned(),
                voice: options.voice.as_str().to_owned(),
                format: options.format,
                boundary: options.boundary,
            });

        let current = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(current, Ordering::SeqCst);
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        self.in_flight.fetch_sub(1, Ordering::SeqCst);

        if self.fail || (self.fail_english && options.voice.as_str().starts_with("en-")) {
            return Err(TtsError::Synthesis("fake engine failure".to_owned()));
        }

        Ok(AudioOutput {
            audio: vec![1, 2, 3],
            boundaries: vec![BoundaryEvent {
                kind: options.boundary,
                offset: Duration::ZERO,
                duration: Duration::from_millis(500),
                text: text.to_owned(),
            }],
        })
    }

    fn engine_name(&self) -> &'static str {
        "fake"
    }

    fn supported_languages(&self) -> &'static [Language] {
        &[Language::Spanish, Language::English]
    }
}
