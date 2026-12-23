// SPDX-License-Identifier: Apache-2.0
//! Retry with exponential backoff and a simple circuit breaker, so a slow
//! government service never blocks clinical work.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            base_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(60),
        }
    }
}

impl RetryPolicy {
    /// Delay before attempt `attempt` (1-based; the first attempt has none).
    pub fn delay_before(&self, attempt: u32) -> Option<Duration> {
        if attempt <= 1 {
            return Some(Duration::ZERO);
        }
        if attempt > self.max_attempts {
            return None;
        }
        let factor = 2u32.saturating_pow(attempt - 2);
        Some(self.base_delay.saturating_mul(factor).min(self.max_delay))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

/// Opens after `failure_threshold` consecutive failures and lets one trial
/// request through after `cool_down`.
#[derive(Debug)]
pub struct CircuitBreaker {
    failure_threshold: u32,
    cool_down: Duration,
    failures: u32,
    opened_at: Option<Instant>,
}

impl CircuitBreaker {
    pub fn new(failure_threshold: u32, cool_down: Duration) -> Self {
        Self {
            failure_threshold,
            cool_down,
            failures: 0,
            opened_at: None,
        }
    }

    pub fn state(&self, now: Instant) -> BreakerState {
        match self.opened_at {
            None => BreakerState::Closed,
            Some(at) if now.duration_since(at) >= self.cool_down => BreakerState::HalfOpen,
            Some(_) => BreakerState::Open,
        }
    }

    pub fn allow(&self, now: Instant) -> bool {
        self.state(now) != BreakerState::Open
    }

    pub fn record_success(&mut self) {
        self.failures = 0;
        self.opened_at = None;
    }

    pub fn record_failure(&mut self, now: Instant) {
        self.failures += 1;
        if self.failures >= self.failure_threshold {
            self.opened_at = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        let p = RetryPolicy::default();
        assert_eq!(p.delay_before(1), Some(Duration::ZERO));
        assert_eq!(p.delay_before(2), Some(Duration::from_millis(500)));
        assert_eq!(p.delay_before(3), Some(Duration::from_secs(1)));
        assert_eq!(p.delay_before(6), None);
        let long = RetryPolicy {
            max_attempts: 30,
            ..p
        };
        assert_eq!(long.delay_before(30), Some(Duration::from_secs(60)));
    }

    #[test]
    fn breaker_opens_and_recovers() {
        let start = Instant::now();
        let mut b = CircuitBreaker::new(3, Duration::from_secs(30));
        for _ in 0..3 {
            b.record_failure(start);
        }
        assert_eq!(b.state(start), BreakerState::Open);
        assert!(!b.allow(start + Duration::from_secs(10)));
        assert_eq!(
            b.state(start + Duration::from_secs(31)),
            BreakerState::HalfOpen
        );
        b.record_success();
        assert_eq!(b.state(start), BreakerState::Closed);
    }
}
