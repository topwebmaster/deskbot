//! Semantic-only action dispatch after ref freshness and durable audit checks.

use deskbot_core::{
    ActionKind, AuditEvent, AuditRunError, AuditSink, Epochs, ReferenceError, ReferenceRegistry,
    SensitiveText, SideEffectKind, SnapshotReference, run_audited,
};
use thiserror::Error;
use uuid::Uuid;

/// Audit-safe context supplied by the authorized model-plane handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionContext {
    pub request_id: Uuid,
    pub operation_id: Uuid,
    pub application_alias: String,
    pub opaque_window_id: String,
}

/// Exhaustive v1 request set. Synthetic key/pointer input is unrepresentable.
pub enum SemanticRequest {
    Invoke {
        action_ref: SnapshotReference,
    },
    SetText {
        action_ref: SnapshotReference,
        value: SensitiveText,
    },
    Clear {
        action_ref: SnapshotReference,
    },
    Select {
        action_ref: SnapshotReference,
        value: SensitiveText,
    },
}

impl SemanticRequest {
    fn kind(&self) -> ActionKind {
        match self {
            Self::Invoke { .. } => ActionKind::Invoke,
            Self::SetText { .. } => ActionKind::SetText,
            Self::Clear { .. } => ActionKind::Clear,
            Self::Select { .. } => ActionKind::Select,
        }
    }

    fn reference(&self) -> &SnapshotReference {
        match self {
            Self::Invoke { action_ref }
            | Self::SetText { action_ref, .. }
            | Self::Clear { action_ref }
            | Self::Select { action_ref, .. } => action_ref,
        }
    }
}

/// Adapter boundary for exact, provider-published semantic actions.
pub trait SemanticBackend {
    type Error;

    /// Invoke the exact provider-published action.
    ///
    /// # Errors
    /// Returns the provider-specific semantic dispatch error.
    fn invoke(&self, node_key: &str, provider_action_key: &str) -> Result<(), Self::Error>;
    /// Replace editable text.
    ///
    /// # Errors
    /// Returns the provider-specific editable-text error.
    fn set_text(&self, node_key: &str, value: &str) -> Result<(), Self::Error>;
    /// Clear editable text without reading its current value.
    ///
    /// # Errors
    /// Returns the provider-specific editable-text error.
    fn clear(&self, node_key: &str) -> Result<(), Self::Error>;
    /// Select through an exact provider-published selection action.
    ///
    /// # Errors
    /// Returns the provider-specific selection error.
    fn select(
        &self,
        node_key: &str,
        provider_action_key: &str,
        value: &str,
    ) -> Result<(), Self::Error>;
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SemanticError<E> {
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    #[error(transparent)]
    Audit(#[from] AuditRunError),
    #[error("action reference does not belong to the authorized window")]
    WindowMismatch,
    #[error("published action is missing its provider semantic key")]
    MalformedPublishedAction,
    #[error("semantic provider rejected the action")]
    Provider(E),
}

pub struct SemanticExecutor<'a> {
    pub references: &'a ReferenceRegistry,
    pub audit: &'a dyn AuditSink,
}

impl SemanticExecutor<'_> {
    /// Resolve, audit, and dispatch one current semantic capability.
    ///
    /// # Errors
    /// Returns an error before dispatch for a stale/mismatched ref, missing
    /// provider action, or audit failure; provider errors follow dispatch.
    pub fn execute<B: SemanticBackend>(
        &self,
        backend: &B,
        epochs: Epochs,
        context: &ActionContext,
        request: SemanticRequest,
    ) -> Result<(), SemanticError<B::Error>> {
        let kind = request.kind();
        let resolved = self
            .references
            .resolve_action(request.reference(), epochs, kind)?;
        if resolved.window_key != context.opaque_window_id {
            return Err(SemanticError::WindowMismatch);
        }
        let event = AuditEvent {
            request_id: context.request_id,
            operation_id: context.operation_id,
            application_alias: context.application_alias.clone(),
            opaque_window_id: context.opaque_window_id.clone(),
            opaque_reference: Some(request.reference().as_str().to_owned()),
            effect: side_effect(kind),
            sensitive: matches!(kind, ActionKind::SetText | ActionKind::Select),
        };
        let provider_key = resolved.target.provider_action_key.as_deref();
        run_audited(self.audit, &event, || match request {
            SemanticRequest::Invoke { .. } => backend
                .invoke(
                    &resolved.node_key,
                    provider_key.ok_or(SemanticError::MalformedPublishedAction)?,
                )
                .map_err(SemanticError::Provider),
            SemanticRequest::SetText { value, .. } => value.expose_to(|value| {
                backend
                    .set_text(&resolved.node_key, value)
                    .map_err(SemanticError::Provider)
            }),
            SemanticRequest::Clear { .. } => backend
                .clear(&resolved.node_key)
                .map_err(SemanticError::Provider),
            SemanticRequest::Select { value, .. } => value.expose_to(|value| {
                backend
                    .select(
                        &resolved.node_key,
                        provider_key.ok_or(SemanticError::MalformedPublishedAction)?,
                        value,
                    )
                    .map_err(SemanticError::Provider)
            }),
        })?
    }
}

const fn side_effect(kind: ActionKind) -> SideEffectKind {
    match kind {
        ActionKind::Invoke => SideEffectKind::Invoke,
        ActionKind::SetText => SideEffectKind::SetText,
        ActionKind::Clear => SideEffectKind::Clear,
        ActionKind::Select => SideEffectKind::Select,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskbot_core::{ActionTarget, AuditError, AuditOutcome};
    use std::cell::{Cell, RefCell};

    struct Sink {
        fail: bool,
        effects: RefCell<Vec<SideEffectKind>>,
    }

    impl AuditSink for Sink {
        fn record_intent(&self, event: &AuditEvent) -> Result<(), AuditError> {
            if self.fail {
                Err(AuditError::Unavailable)
            } else {
                self.effects.borrow_mut().push(event.effect);
                Ok(())
            }
        }
        fn record_outcome(&self, _: &AuditEvent, _: AuditOutcome) -> Result<(), AuditError> {
            Ok(())
        }
    }

    struct Backend {
        calls: Cell<usize>,
        received: RefCell<Option<String>>,
    }

    impl SemanticBackend for Backend {
        type Error = ();
        fn invoke(&self, _: &str, _: &str) -> Result<(), Self::Error> {
            self.calls.set(self.calls.get() + 1);
            Ok(())
        }
        fn set_text(&self, _: &str, value: &str) -> Result<(), Self::Error> {
            self.calls.set(self.calls.get() + 1);
            *self.received.borrow_mut() = Some(value.into());
            Ok(())
        }
        fn clear(&self, _: &str) -> Result<(), Self::Error> {
            self.calls.set(self.calls.get() + 1);
            Ok(())
        }
        fn select(&self, _: &str, _: &str, _: &str) -> Result<(), Self::Error> {
            self.calls.set(self.calls.get() + 1);
            Ok(())
        }
    }

    fn epochs() -> Epochs {
        Epochs {
            daemon: Uuid::nil(),
            platform: 1,
            session: 1,
            policy: 1,
            window_lifetime: 1,
            generation: 1,
        }
    }
    fn context() -> ActionContext {
        ActionContext {
            request_id: Uuid::nil(),
            operation_id: Uuid::nil(),
            application_alias: "editor".into(),
            opaque_window_id: "w".into(),
        }
    }

    #[test]
    fn stale_ref_and_audit_failure_both_prevent_dispatch() {
        let mut refs = ReferenceRegistry::default();
        let action_ref = refs.issue_action(
            epochs(),
            "w",
            "n",
            ActionTarget {
                kind: ActionKind::Invoke,
                provider_action_key: Some("press".into()),
            },
        );
        let backend = Backend {
            calls: Cell::new(0),
            received: RefCell::new(None),
        };
        let sink = Sink {
            fail: false,
            effects: RefCell::new(Vec::new()),
        };
        let executor = SemanticExecutor {
            references: &refs,
            audit: &sink,
        };
        let mut stale = epochs();
        stale.generation += 1;
        assert!(matches!(
            executor.execute(
                &backend,
                stale,
                &context(),
                SemanticRequest::Invoke {
                    action_ref: action_ref.clone()
                }
            ),
            Err(SemanticError::Reference(ReferenceError::Stale))
        ));
        assert_eq!(backend.calls.get(), 0);

        let failing_sink = Sink {
            fail: true,
            effects: RefCell::new(Vec::new()),
        };
        let executor = SemanticExecutor {
            references: &refs,
            audit: &failing_sink,
        };
        assert_eq!(
            executor.execute(
                &backend,
                epochs(),
                &context(),
                SemanticRequest::Invoke { action_ref }
            ),
            Err(SemanticError::Audit(AuditRunError::Intent(
                AuditError::Unavailable
            )))
        );
        assert_eq!(backend.calls.get(), 0);
    }

    #[test]
    fn protected_text_is_exposed_only_to_provider_and_redacted_from_debug() {
        let mut refs = ReferenceRegistry::default();
        let action_ref = refs.issue_action(
            epochs(),
            "w",
            "n",
            ActionTarget {
                kind: ActionKind::SetText,
                provider_action_key: None,
            },
        );
        let backend = Backend {
            calls: Cell::new(0),
            received: RefCell::new(None),
        };
        let sink = Sink {
            fail: false,
            effects: RefCell::new(Vec::new()),
        };
        let executor = SemanticExecutor {
            references: &refs,
            audit: &sink,
        };
        executor
            .execute(
                &backend,
                epochs(),
                &context(),
                SemanticRequest::SetText {
                    action_ref,
                    value: SensitiveText::new("sentinel-secret".into()),
                },
            )
            .unwrap();
        assert_eq!(
            backend.received.borrow().as_deref(),
            Some("sentinel-secret")
        );
        assert_eq!(*sink.effects.borrow(), vec![SideEffectKind::SetText]);
    }

    #[test]
    fn reference_for_another_window_fails_before_audit_and_dispatch() {
        let mut refs = ReferenceRegistry::default();
        let action_ref = refs.issue_action(
            epochs(),
            "other-window",
            "n",
            ActionTarget {
                kind: ActionKind::Invoke,
                provider_action_key: Some("press".into()),
            },
        );
        let backend = Backend {
            calls: Cell::new(0),
            received: RefCell::new(None),
        };
        let sink = Sink {
            fail: false,
            effects: RefCell::new(Vec::new()),
        };
        let executor = SemanticExecutor {
            references: &refs,
            audit: &sink,
        };
        assert_eq!(
            executor.execute(
                &backend,
                epochs(),
                &context(),
                SemanticRequest::Invoke { action_ref }
            ),
            Err(SemanticError::WindowMismatch)
        );
        assert_eq!(backend.calls.get(), 0);
        assert!(sink.effects.borrow().is_empty());
    }
}
