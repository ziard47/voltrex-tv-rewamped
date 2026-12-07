use crate::models::StreamSource;
use std::time::{Duration, Instant};

/// Categorized stream failure reasons for user diagnostics and recovery policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamFailureKind {
    Network,
    SourceUnavailable,
    DecodeError,
    GeoBlockedOrForbidden,
    UnsupportedFormat,
    Unknown,
}

impl StreamFailureKind {
    pub fn classify(message: &str) -> Self {
        let lower = message.to_ascii_lowercase();
        if lower.contains("403") || lower.contains("forbidden") || lower.contains("geo") {
            Self::GeoBlockedOrForbidden
        } else if lower.contains("404") || lower.contains("not found") || lower.contains("eof") {
            Self::SourceUnavailable
        } else if lower.contains("timeout")
            || lower.contains("connection")
            || lower.contains("network")
            || lower.contains("dns")
            || lower.contains("tls")
            || lower.contains("ssl")
        {
            Self::Network
        } else if lower.contains("decode") || lower.contains("codec") {
            Self::DecodeError
        } else if lower.contains("unsupported") || lower.contains("youtube") {
            Self::UnsupportedFormat
        } else {
            Self::Unknown
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Network | Self::SourceUnavailable | Self::Unknown)
    }

    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Network => "Network error while connecting to stream",
            Self::SourceUnavailable => "Stream source is currently offline or unavailable",
            Self::DecodeError => "Video decoder encountered an error",
            Self::GeoBlockedOrForbidden => "Stream appears geo-blocked or access-restricted (HTTP 403)",
            Self::UnsupportedFormat => "Stream format is not directly playable",
            Self::Unknown => "Playback interrupted unexpectedly",
        }
    }
}

/// Next recovery action decided by [`StreamRecoveryController`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    /// Retry the current source after `delay`.
    RetrySameSource {
        source: StreamSource,
        attempt: u32,
        delay: Duration,
    },
    /// Switch to the next authorized source for the channel.
    SwitchSource {
        source: StreamSource,
        source_index: usize,
    },
    /// Exhausted retries and fallback sources.
    Exhausted {
        kind: StreamFailureKind,
        message: String,
    },
}

/// Manages bounded exponential backoff and multi-source fallback for a channel.
#[derive(Debug, Clone)]
pub struct StreamRecoveryController {
    sources: Vec<StreamSource>,
    current_index: usize,
    attempts_on_current: u32,
    max_attempts_per_source: u32,
    base_backoff: Duration,
    max_backoff: Duration,
    next_retry_at: Option<Instant>,
}

impl StreamRecoveryController {
    pub fn new(sources: Vec<StreamSource>) -> Self {
        Self {
            sources,
            current_index: 0,
            attempts_on_current: 0,
            max_attempts_per_source: 2,
            base_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(8),
            next_retry_at: None,
        }
    }

    pub fn current_source(&self) -> Option<&StreamSource> {
        self.sources.get(self.current_index)
    }

    pub fn current_index(&self) -> usize {
        self.current_index
    }

    pub fn total_sources(&self) -> usize {
        self.sources.len()
    }

    /// Resets retry counter after sustained healthy playback.
    pub fn mark_healthy(&mut self) {
        self.attempts_on_current = 0;
        self.next_retry_at = None;
    }

    pub fn next_retry_deadline(&self) -> Option<Instant> {
        self.next_retry_at
    }

    /// Computes the next recovery step when playback fails.
    pub fn on_failure(&mut self, error_msg: &str) -> RecoveryAction {
        let kind = StreamFailureKind::classify(error_msg);

        if kind.is_retryable() && self.attempts_on_current < self.max_attempts_per_source {
            if let Some(src) = self.sources.get(self.current_index).cloned() {
                let shift = self.attempts_on_current.min(4);
                let delay = (self.base_backoff * (1u32 << shift)).min(self.max_backoff);
                self.attempts_on_current += 1;
                self.next_retry_at = Some(Instant::now() + delay);
                return RecoveryAction::RetrySameSource {
                    source: src,
                    attempt: self.attempts_on_current,
                    delay,
                };
            }
        }

        // Move to next fallback source if available
        if self.current_index + 1 < self.sources.len() {
            self.current_index += 1;
            self.attempts_on_current = 0;
            self.next_retry_at = None;
            let src = self.sources[self.current_index].clone();
            return RecoveryAction::SwitchSource {
                source: src,
                source_index: self.current_index,
            };
        }

        self.next_retry_at = None;
        RecoveryAction::Exhausted {
            message: format!("{}: {}", kind.user_message(), error_msg),
            kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StreamSourceKind;

    #[test]
    fn retries_with_backoff_then_falls_back_to_next_source() {
        let sources = vec![
            StreamSource {
                url: "https://a.example/1.m3u8".into(),
                kind: StreamSourceKind::Hls,
                priority: 0,
                label: "HLS #1".into(),
            },
            StreamSource {
                url: "https://b.example/2.m3u8".into(),
                kind: StreamSourceKind::Hls,
                priority: 1,
                label: "HLS #2".into(),
            },
        ];
        let mut ctrl = StreamRecoveryController::new(sources);

        match ctrl.on_failure("connection timeout") {
            RecoveryAction::RetrySameSource { attempt, delay, .. } => {
                assert_eq!(attempt, 1);
                assert_eq!(delay, Duration::from_secs(1));
            }
            other => panic!("unexpected: {other:?}"),
        }

        match ctrl.on_failure("connection timeout") {
            RecoveryAction::RetrySameSource { attempt, delay, .. } => {
                assert_eq!(attempt, 2);
                assert_eq!(delay, Duration::from_secs(2));
            }
            other => panic!("unexpected: {other:?}"),
        }

        match ctrl.on_failure("connection timeout") {
            RecoveryAction::SwitchSource { source_index, .. } => {
                assert_eq!(source_index, 1);
            }
            other => panic!("unexpected: {other:?}"),
        }

        // Non-retryable 403 immediately exhausts since no more sources remain
        match ctrl.on_failure("HTTP 403 Forbidden") {
            RecoveryAction::Exhausted { kind, .. } => {
                assert_eq!(kind, StreamFailureKind::GeoBlockedOrForbidden);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
