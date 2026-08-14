use deskbot_atspi::{
    ActionContext, BoundedSnapshotBuilder, NodeDescription, NodeId, PublishedProviderAction,
    SemanticBackend, SemanticExecutor, SemanticRequest, SnapshotLimits, SnapshotProvider,
    TruncatedReason,
};
use deskbot_core::{
    ActionKind, ActionTarget, AuditError, AuditEvent, AuditOutcome, AuditSink, Epochs,
    ReferenceRegistry, SensitiveText, SideEffectKind,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use uuid::Uuid;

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

#[test]
fn session_epoch_change_invalidates_accessibility_action_before_dispatch() {
    let mut references = ReferenceRegistry::default();
    let action_ref = references.issue_action(
        epochs(),
        "opaque-window",
        "provider-node",
        ActionTarget {
            kind: ActionKind::Invoke,
            provider_action_key: Some("provider-default-action".into()),
        },
    );
    let mut after_lock = epochs();
    after_lock.session += 1;
    assert!(matches!(
        references.resolve_action(&action_ref, after_lock, ActionKind::Invoke),
        Err(deskbot_core::ReferenceError::Stale)
    ));
}

struct RecordingSink {
    events: RefCell<Vec<AuditEvent>>,
}

impl AuditSink for RecordingSink {
    fn record_intent(&self, event: &AuditEvent) -> Result<(), AuditError> {
        self.events.borrow_mut().push(event.clone());
        Ok(())
    }

    fn record_outcome(&self, _: &AuditEvent, _: AuditOutcome) -> Result<(), AuditError> {
        Ok(())
    }
}

struct ExactActionBackend {
    invoked_key: RefCell<Option<String>>,
    text: RefCell<Option<String>>,
    calls: Cell<usize>,
}

impl SemanticBackend for ExactActionBackend {
    type Error = ();

    fn invoke(&self, _: &str, provider_action_key: &str) -> Result<(), Self::Error> {
        self.calls.set(self.calls.get() + 1);
        *self.invoked_key.borrow_mut() = Some(provider_action_key.to_owned());
        Ok(())
    }

    fn set_text(&self, _: &str, value: &str) -> Result<(), Self::Error> {
        self.calls.set(self.calls.get() + 1);
        *self.text.borrow_mut() = Some(value.to_owned());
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

#[test]
fn exact_published_provider_action_is_used_and_client_cannot_replace_it() {
    let mut references = ReferenceRegistry::default();
    let action_ref = references.issue_action(
        epochs(),
        "opaque-window",
        "provider-node",
        ActionTarget {
            kind: ActionKind::Invoke,
            provider_action_key: Some("provider-default-action".into()),
        },
    );
    let sink = RecordingSink {
        events: RefCell::new(Vec::new()),
    };
    let backend = ExactActionBackend {
        invoked_key: RefCell::new(None),
        text: RefCell::new(None),
        calls: Cell::new(0),
    };
    let executor = SemanticExecutor {
        references: &references,
        audit: &sink,
    };
    let context = ActionContext {
        request_id: Uuid::nil(),
        operation_id: Uuid::nil(),
        application_alias: "fixture".into(),
        opaque_window_id: "opaque-window".into(),
    };
    executor
        .execute(
            &backend,
            epochs(),
            &context,
            SemanticRequest::Invoke { action_ref },
        )
        .unwrap();

    assert_eq!(
        backend.invoked_key.borrow().as_deref(),
        Some("provider-default-action")
    );
    assert_eq!(sink.events.borrow()[0].effect, SideEffectKind::Invoke);
}

#[test]
fn sensitive_payload_reaches_provider_but_not_audit_event() {
    let mut references = ReferenceRegistry::default();
    let action_ref = references.issue_action(
        epochs(),
        "opaque-window",
        "provider-node",
        ActionTarget {
            kind: ActionKind::SetText,
            provider_action_key: None,
        },
    );
    let sink = RecordingSink {
        events: RefCell::new(Vec::new()),
    };
    let backend = ExactActionBackend {
        invoked_key: RefCell::new(None),
        text: RefCell::new(None),
        calls: Cell::new(0),
    };
    let executor = SemanticExecutor {
        references: &references,
        audit: &sink,
    };
    let context = ActionContext {
        request_id: Uuid::nil(),
        operation_id: Uuid::nil(),
        application_alias: "fixture".into(),
        opaque_window_id: "opaque-window".into(),
    };
    executor
        .execute(
            &backend,
            epochs(),
            &context,
            SemanticRequest::SetText {
                action_ref,
                value: SensitiveText::new("sentinel-private-value".into()),
            },
        )
        .unwrap();

    assert_eq!(
        backend.text.borrow().as_deref(),
        Some("sentinel-private-value")
    );
    let audit_debug = format!("{:?}", sink.events.borrow());
    assert!(!audit_debug.contains("sentinel-private-value"));
    assert!(sink.events.borrow()[0].sensitive);
}

struct CycleFixture;

impl SnapshotProvider for CycleFixture {
    fn describe(
        &self,
        _: &NodeId,
    ) -> Result<NodeDescription, deskbot_atspi::snapshot::ProviderError> {
        Ok(NodeDescription {
            role: "panel".into(),
            name: None,
            states: BTreeSet::new(),
            protected: false,
            actions: vec![PublishedProviderAction {
                provider_key: "press".into(),
                kind: ActionKind::Invoke,
                label: None,
            }],
        })
    }

    fn children(
        &self,
        node: &NodeId,
    ) -> Result<Vec<NodeId>, deskbot_atspi::snapshot::ProviderError> {
        Ok(vec![node.clone()])
    }

    fn read_public_value(
        &self,
        _: &NodeId,
    ) -> Result<Option<String>, deskbot_atspi::snapshot::ProviderError> {
        Ok(None)
    }
}

#[test]
fn provider_cycle_returns_bounded_truthful_partial() {
    let mut references = ReferenceRegistry::default();
    let snapshot = BoundedSnapshotBuilder::new(SnapshotLimits::default()).build(
        &CycleFixture,
        NodeId("cycle".into()),
        "opaque-window",
        epochs(),
        &mut references,
    );
    assert!(!snapshot.complete);
    assert_eq!(snapshot.truncated_reason, Some(TruncatedReason::Cycle));
    assert_eq!(snapshot.nodes.len(), 1);
}
