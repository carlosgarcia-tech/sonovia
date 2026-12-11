use std::time::Duration;

use sonovia_domain::{TtsError, TtsResult};

/// Timeouts used by the Edge adapter.
///
/// Values are validated when the engine is created so a typo in configuration
/// fails before any network request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeConfig {
    /// TCP/TLS connection timeout.
    pub connect_timeout: Duration,
    /// Time to wait for each WebSocket message.
    pub receive_timeout: Duration,
    /// Hard cap for one complete synthesis request.
    pub request_timeout: Duration,
}

impl Default for EdgeConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            receive_timeout: Duration::from_secs(60),
            request_timeout: Duration::from_secs(120),
        }
    }
}

impl EdgeConfig {
    /// Validates timeout ranges.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when a timeout is outside the safe
    /// range.
    pub fn validate(&self) -> TtsResult<()> {
        validate_range(
            "connect_timeout",
            self.connect_timeout,
            Duration::from_millis(100),
            Duration::from_secs(60),
        )?;
        validate_range(
            "receive_timeout",
            self.receive_timeout,
            Duration::from_millis(100),
            Duration::from_secs(300),
        )?;
        validate_range(
            "request_timeout",
            self.request_timeout,
            Duration::from_secs(1),
            Duration::from_secs(600),
        )
    }
}

/// Bounded retry policy for transient engine failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryConfig {
    /// Number of retries after the first attempt.
    pub max_retries: u32,
    /// Delay before the first retry.
    pub initial_delay: Duration,
    /// Upper bound for the exponential backoff.
    pub max_delay: Duration,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 2,
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(5),
        }
    }
}

impl RetryConfig {
    /// Validates the retry policy.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when the retry count or the delays
    /// are outside the safe range.
    pub fn validate(&self) -> TtsResult<()> {
        if self.max_retries > 10 {
            return Err(TtsError::InvalidConfig {
                field: "retries",
                reason: "must not exceed 10".to_owned(),
            });
        }
        if self.max_delay < self.initial_delay {
            return Err(TtsError::InvalidConfig {
                field: "retry_delay",
                reason: "max_delay must be greater than or equal to initial_delay".to_owned(),
            });
        }
        if self.max_delay > Duration::from_secs(60) {
            return Err(TtsError::InvalidConfig {
                field: "retry_delay",
                reason: "must not exceed 60 seconds".to_owned(),
            });
        }
        Ok(())
    }

    /// Exponential backoff capped at [`Self::max_delay`].
    pub fn delay_for(&self, attempt: u32) -> Duration {
        let factor = 1u32.checked_shl(attempt.min(16)).unwrap_or(u32::MAX);
        self.initial_delay
            .saturating_mul(factor)
            .min(self.max_delay)
    }
}

fn validate_range(
    field: &'static str,
    value: Duration,
    minimum: Duration,
    maximum: Duration,
) -> TtsResult<()> {
    if value < minimum || value > maximum {
        return Err(TtsError::InvalidConfig {
            field,
            reason: format!("must be between {minimum:?} and {maximum:?}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe() {
        EdgeConfig::default().validate().expect("valid defaults");
        RetryConfig::default().validate().expect("valid defaults");
        assert_eq!(RetryConfig::default().max_retries, 2);
    }

    #[test]
    fn rejects_out_of_range_timeouts() {
        let config = EdgeConfig {
            connect_timeout: Duration::from_millis(1),
            ..EdgeConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "connect_timeout",
                ..
            })
        ));

        let config = EdgeConfig {
            request_timeout: Duration::from_secs(601),
            ..EdgeConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "request_timeout",
                ..
            })
        ));
    }

    #[test]
    fn rejects_excessive_retries_and_bad_delays() {
        let config = RetryConfig {
            max_retries: 11,
            ..RetryConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "retries",
                ..
            })
        ));

        let config = RetryConfig {
            initial_delay: Duration::from_secs(2),
            max_delay: Duration::from_secs(1),
            ..RetryConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "retry_delay",
                ..
            })
        ));
    }

    #[test]
    fn backoff_grows_and_caps() {
        let config = RetryConfig {
            max_retries: 5,
            initial_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(2),
        };
        assert_eq!(config.delay_for(0), Duration::from_millis(500));
        assert_eq!(config.delay_for(1), Duration::from_secs(1));
        assert_eq!(config.delay_for(2), Duration::from_secs(2));
        assert_eq!(config.delay_for(10), Duration::from_secs(2));
    }
}
