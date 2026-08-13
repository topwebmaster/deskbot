//! Per-application worker budgets and circuit-breaker state.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerLimits {
    /// Maximum simultaneously active per-application workers.
    pub max_workers: usize,
    pub call_timeout: Duration,
    pub action_timeout: Duration,
    pub failures_to_open: usize,
    pub failure_window: Duration,
    pub open_duration: Duration,
}

impl Default for WorkerLimits {
    fn default() -> Self {
        Self {
            max_workers: 8,
            call_timeout: Duration::from_millis(100),
            action_timeout: Duration::from_secs(2),
            failures_to_open: 3,
            failure_window: Duration::from_secs(30),
            open_duration: Duration::from_secs(30),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open,
}

/// State owned per accessibility application worker, never globally.
#[derive(Debug)]
pub struct WorkerSupervisor {
    limits: WorkerLimits,
    failures: VecDeque<Instant>,
    opened_at: Option<Instant>,
}

impl WorkerSupervisor {
    /// Create isolated circuit state for one accessibility application.
    #[must_use]
    pub fn new(limits: WorkerLimits) -> Self {
        Self {
            limits,
            failures: VecDeque::new(),
            opened_at: None,
        }
    }

    pub fn state(&mut self, now: Instant) -> CircuitState {
        if let Some(opened_at) = self.opened_at {
            if now.duration_since(opened_at) < self.limits.open_duration {
                return CircuitState::Open;
            }
            self.opened_at = None;
            self.failures.clear();
        }
        CircuitState::Closed
    }

    pub fn record_success(&mut self) {
        self.failures.clear();
        self.opened_at = None;
    }

    /// Record timeout, protocol failure, or worker crash.
    pub fn record_failure(&mut self, now: Instant) {
        while self
            .failures
            .front()
            .is_some_and(|failure| now.duration_since(*failure) > self.limits.failure_window)
        {
            self.failures.pop_front();
        }
        self.failures.push_back(now);
        if self.failures.len() >= self.limits.failures_to_open {
            self.opened_at = Some(now);
        }
    }

    /// Return the configured hard worker limits.
    #[must_use]
    pub fn limits(&self) -> WorkerLimits {
        self.limits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circuit_opens_per_worker_and_recovers_after_cooldown() {
        let limits = WorkerLimits::default();
        let start = Instant::now();
        let mut worker = WorkerSupervisor::new(limits);
        for offset in 0..3 {
            worker.record_failure(start + Duration::from_secs(offset));
        }
        assert_eq!(
            worker.state(start + Duration::from_secs(2)),
            CircuitState::Open
        );
        assert_eq!(
            worker.state(start + Duration::from_secs(33)),
            CircuitState::Closed
        );
    }

    #[test]
    fn old_failures_do_not_open_circuit() {
        let start = Instant::now();
        let mut worker = WorkerSupervisor::new(WorkerLimits::default());
        worker.record_failure(start);
        worker.record_failure(start + Duration::from_secs(31));
        worker.record_failure(start + Duration::from_secs(62));
        assert_eq!(
            worker.state(start + Duration::from_secs(62)),
            CircuitState::Closed
        );
    }
}
