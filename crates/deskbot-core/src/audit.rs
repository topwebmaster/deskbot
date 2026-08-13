//! Fail-closed audit primitives for model-triggered side effects.

use std::fmt;
use thiserror::Error;
use uuid::Uuid;

/// Side-effect categories intentionally exclude payload-bearing variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideEffectKind {
    Invoke,
    SetText,
    Clear,
    Select,
    Focus,
    Launch,
}

/// Audit-safe intent. It cannot contain titles, UI names, or text payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub request_id: Uuid,
    pub operation_id: Uuid,
    pub application_alias: String,
    pub opaque_window_id: String,
    pub opaque_reference: Option<String>,
    pub effect: SideEffectKind,
    pub sensitive: bool,
}

/// Outcome recorded after a permitted side effect returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditOutcome {
    Succeeded,
    Failed,
    OutcomeUnknown,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AuditError {
    #[error("audit sink is unavailable")]
    Unavailable,
    #[error("audit record was rejected")]
    Rejected,
}

/// Identifies whether audit persistence failed before or after dispatch.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AuditRunError {
    /// No side effect was dispatched.
    #[error("audit intent unavailable; side effect was not dispatched")]
    Intent(#[source] AuditError),
    /// The side effect was dispatched and its outcome is not durably recorded.
    #[error("audit outcome unavailable after dispatch for operation {operation_id}")]
    Outcome {
        operation_id: Uuid,
        #[source]
        source: AuditError,
    },
}

/// Persistent sink. Intent must be durable before the side effect closure runs.
pub trait AuditSink {
    /// Persist an intent before dispatch.
    ///
    /// # Errors
    /// Returns an error unless the record is durable enough to authorize dispatch.
    fn record_intent(&self, event: &AuditEvent) -> Result<(), AuditError>;
    /// Persist the best-known result after dispatch.
    ///
    /// # Errors
    /// Returns an error when the result cannot be recorded durably.
    fn record_outcome(&self, event: &AuditEvent, outcome: AuditOutcome) -> Result<(), AuditError>;
}

/// Run a side effect only after its audit intent has been accepted durably.
///
/// # Errors
/// Returns [`AuditError`] if intent or outcome persistence fails. An outcome
/// error can occur after the effect ran and must not be interpreted as rollback.
pub fn run_audited<T, E>(
    sink: &dyn AuditSink,
    event: &AuditEvent,
    effect: impl FnOnce() -> Result<T, E>,
) -> Result<Result<T, E>, AuditRunError> {
    sink.record_intent(event).map_err(AuditRunError::Intent)?;
    let result = effect();
    let outcome = if result.is_ok() {
        AuditOutcome::Succeeded
    } else {
        AuditOutcome::Failed
    };
    sink.record_outcome(event, outcome)
        .map_err(|source| AuditRunError::Outcome {
            operation_id: event.operation_id,
            source,
        })?;
    Ok(result)
}

impl fmt::Display for SideEffectKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Sink {
        fail_intent: bool,
        fail_outcome: bool,
        outcomes: RefCell<Vec<AuditOutcome>>,
    }

    impl AuditSink for Sink {
        fn record_intent(&self, _event: &AuditEvent) -> Result<(), AuditError> {
            if self.fail_intent {
                Err(AuditError::Unavailable)
            } else {
                Ok(())
            }
        }

        fn record_outcome(
            &self,
            _event: &AuditEvent,
            outcome: AuditOutcome,
        ) -> Result<(), AuditError> {
            if self.fail_outcome {
                return Err(AuditError::Unavailable);
            }
            self.outcomes.borrow_mut().push(outcome);
            Ok(())
        }
    }

    fn event() -> AuditEvent {
        AuditEvent {
            request_id: Uuid::nil(),
            operation_id: Uuid::nil(),
            application_alias: "editor".into(),
            opaque_window_id: "w_opaque".into(),
            opaque_reference: Some("r_opaque".into()),
            effect: SideEffectKind::SetText,
            sensitive: true,
        }
    }

    #[test]
    fn failed_audit_intent_prevents_side_effect() {
        let called = Cell::new(false);
        let sink = Sink {
            fail_intent: true,
            fail_outcome: false,
            outcomes: RefCell::new(Vec::new()),
        };
        let result = run_audited(&sink, &event(), || {
            called.set(true);
            Ok::<_, ()>(())
        });
        assert_eq!(result, Err(AuditRunError::Intent(AuditError::Unavailable)));
        assert!(!called.get());
    }

    #[test]
    fn outcome_is_recorded_without_payload() {
        let sink = Sink {
            fail_intent: false,
            fail_outcome: false,
            outcomes: RefCell::new(Vec::new()),
        };
        assert_eq!(run_audited(&sink, &event(), || Ok::<_, ()>(7)), Ok(Ok(7)));
        assert_eq!(*sink.outcomes.borrow(), vec![AuditOutcome::Succeeded]);
        assert!(!format!("{:?}", event()).contains("sentinel"));
    }

    #[test]
    fn outcome_failure_reports_operation_after_effect_ran() {
        let called = Cell::new(false);
        let sink = Sink {
            fail_intent: false,
            fail_outcome: true,
            outcomes: RefCell::new(Vec::new()),
        };
        let event = event();
        let result = run_audited(&sink, &event, || {
            called.set(true);
            Ok::<_, ()>(())
        });
        assert_eq!(
            result,
            Err(AuditRunError::Outcome {
                operation_id: event.operation_id,
                source: AuditError::Unavailable
            })
        );
        assert!(called.get());
    }
}
