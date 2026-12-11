use async_trait::async_trait;
use sonovia_domain::{AudioOutput, Language, TtsEngine, TtsOptions, TtsResult};

use crate::RetryConfig;

/// Decorator that retries transient failures with exponential backoff.
///
/// Non-retryable failures (invalid configuration, empty text, unavailable
/// engine) are returned immediately: retrying them only delays the report.
pub struct RetryingEngine<E> {
    inner: E,
    config: RetryConfig,
}

impl<E: TtsEngine> RetryingEngine<E> {
    /// Wraps an engine with a validated retry policy.
    ///
    /// # Errors
    ///
    /// Returns [`sonovia_domain::TtsError::InvalidConfig`] when the retry
    /// policy is outside its safe range.
    pub fn new(inner: E, config: RetryConfig) -> TtsResult<Self> {
        config.validate()?;
        Ok(Self { inner, config })
    }
}

#[async_trait]
impl<E: TtsEngine> TtsEngine for RetryingEngine<E> {
    async fn synthesize(&self, text: &str, options: &TtsOptions) -> TtsResult<AudioOutput> {
        let mut attempt = 0;
        loop {
            match self.inner.synthesize(text, options).await {
                Ok(output) => return Ok(output),
                Err(error) if error.is_retryable() && attempt < self.config.max_retries => {
                    let delay = self.config.delay_for(attempt);
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_retries = self.config.max_retries,
                        code = error.code(),
                        "retrying TTS synthesis in {delay:?}"
                    );
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }

    fn engine_name(&self) -> &'static str {
        self.inner.engine_name()
    }

    fn supported_languages(&self) -> &'static [Language] {
        self.inner.supported_languages()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use sonovia_domain::{AudioOutput, TtsError, VoiceId};

    use super::*;

    struct FakeEngine {
        calls: Mutex<usize>,
        failures: usize,
        retryable: bool,
    }

    #[async_trait]
    impl TtsEngine for FakeEngine {
        async fn synthesize(&self, _text: &str, _options: &TtsOptions) -> TtsResult<AudioOutput> {
            let mut calls = self.calls.lock().expect("test mutex is not poisoned");
            *calls += 1;
            let call = *calls;
            drop(calls);

            if call <= self.failures {
                return Err(if self.retryable {
                    TtsError::Network("offline".to_owned())
                } else {
                    TtsError::InvalidConfig {
                        field: "voice",
                        reason: "unknown voice".to_owned(),
                    }
                });
            }
            Ok(AudioOutput {
                audio: vec![1, 2, 3],
                boundaries: vec![],
            })
        }

        fn engine_name(&self) -> &'static str {
            "fake"
        }

        fn supported_languages(&self) -> &'static [Language] {
            &[Language::Spanish]
        }
    }

    fn zero_delay_retries(max_retries: u32) -> RetryConfig {
        RetryConfig {
            max_retries,
            initial_delay: Duration::ZERO,
            max_delay: Duration::ZERO,
        }
    }

    fn options() -> TtsOptions {
        TtsOptions::new(VoiceId::spanish_default())
    }

    fn fake(failures: usize, retryable: bool) -> FakeEngine {
        FakeEngine {
            calls: Mutex::new(0),
            failures,
            retryable,
        }
    }

    #[tokio::test]
    async fn retries_transient_failures_until_success() {
        let engine = fake(2, true);
        let retrying =
            RetryingEngine::new(engine, zero_delay_retries(2)).expect("valid retry policy");
        let output = retrying
            .synthesize("hola", &options())
            .await
            .expect("third call succeeds");
        assert_eq!(output.audio, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn stops_after_the_configured_retries() {
        let retrying =
            RetryingEngine::new(fake(5, true), zero_delay_retries(2)).expect("valid policy");
        let error = retrying
            .synthesize("hola", &options())
            .await
            .expect_err("persistent network failure");
        assert!(matches!(error, TtsError::Network(_)));
    }

    #[tokio::test]
    async fn does_not_retry_configuration_errors() {
        let retrying =
            RetryingEngine::new(fake(5, false), zero_delay_retries(2)).expect("valid policy");
        let error = retrying
            .synthesize("hola", &options())
            .await
            .expect_err("configuration error is permanent");
        assert!(matches!(
            error,
            TtsError::InvalidConfig { field: "voice", .. }
        ));
    }

    #[tokio::test]
    async fn delegates_engine_metadata() {
        let retrying =
            RetryingEngine::new(fake(0, true), zero_delay_retries(1)).expect("valid policy");
        assert_eq!(retrying.engine_name(), "fake");
        assert_eq!(retrying.supported_languages(), [Language::Spanish]);
    }
}
