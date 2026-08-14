//! Authorization-bound accessibility snapshot orchestration.

use crate::window_inventory::AuthorizedWindow;
use deskbot_atspi::{
    AtspiObjectRef, KillableAtspiRunner, KillableSnapshotRunner, LinuxAtspiBus, LinuxAtspiLimits,
    SessionEpochGate, SnapshotLimits, SnapshotNode, SnapshotProcessError, SnapshotWorkerRequest,
    WorkerActionRequest, WorkerLimits, WorkerProcessError, WorkerSemanticOperation,
};
use deskbot_core::{ActionKind, ActionTarget, Epochs, ReferenceRegistry, SensitiveText};
use deskbot_platform::A11yCandidate;
use deskbot_platform_gnome::GnomeA11yBinder;
use deskbot_protocol::{SafeAction, SafeNode, SemanticOperation, StateOutput};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use thiserror::Error;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Error)]
pub(crate) enum AccessibilityError {
    #[error("accessibility transport unavailable")]
    Unavailable,
    #[error("accessibility mapping ambiguous")]
    Ambiguous,
    #[error("accessibility mapping unsupported")]
    Unsupported,
}

pub(crate) struct AccessibilityOrchestrator {
    daemon_epoch: Uuid,
    generation: AtomicU64,
    references: std::sync::Mutex<ReferenceRegistry>,
    // Provider sessions are retained for the future worker-backed action path.
    sessions: Mutex<HashMap<String, SnapshotSession>>,
    runner: std::sync::Arc<KillableAtspiRunner>,
    snapshot_runner: KillableSnapshotRunner,
    worker_session: SessionEpochGate,
    observed_session: AtomicU64,
    observed_policy: AtomicU64,
}

struct SnapshotSession {
    epochs: Epochs,
    targets: HashMap<String, AtspiObjectRef>,
    application: AtspiObjectRef,
    top_level: AtspiObjectRef,
}

fn resolve_worker_binary() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("DESKBOT_ATSPI_WORKER") {
        return std::path::PathBuf::from(path);
    }
    if let Some(user_home) = std::env::var_os("HOME") {
        let user_path = std::path::PathBuf::from(user_home).join(".local/bin/deskbot-atspi-worker");
        if user_path.exists() {
            return user_path;
        }
    }
    std::path::PathBuf::from("/usr/libexec/deskbot-atspi-worker")
}

impl AccessibilityOrchestrator {
    pub(crate) fn new() -> Self {
        let worker_path = resolve_worker_binary();
        Self {
            daemon_epoch: Uuid::new_v4(),
            generation: AtomicU64::new(0),
            references: std::sync::Mutex::new(ReferenceRegistry::default()),
            sessions: Mutex::new(HashMap::new()),
            runner: std::sync::Arc::new(KillableAtspiRunner::new(
                worker_path.clone(),
                WorkerLimits::default(),
            )),
            snapshot_runner: KillableSnapshotRunner::new(worker_path),
            worker_session: SessionEpochGate::new(1),
            observed_session: AtomicU64::new(0),
            observed_policy: AtomicU64::new(0),
        }
    }

    pub(crate) async fn snapshot(
        &self,
        target: AuthorizedWindow,
        requested_depth: u8,
        session_epoch: u64,
        policy_epoch: u64,
    ) -> Result<StateOutput, AccessibilityError> {
        if !self.observe_session_epoch(session_epoch) || !self.observe_policy_epoch(policy_epoch) {
            return Err(AccessibilityError::Unavailable);
        }
        let limits = LinuxAtspiLimits::default();
        let bus = LinuxAtspiBus::discover(limits).map_err(|_| AccessibilityError::Unavailable)?;
        let target_pid = target.record.pid.ok_or(AccessibilityError::Unsupported)?;
        let (internal_candidates, complete_discovery) = bus
            .binding_candidates_for_pid(target_pid)
            .map_err(|_| AccessibilityError::Unavailable)?;
        let candidates = internal_candidates
            .iter()
            .map(|candidate| A11yCandidate {
                bus_name: candidate.application.bus_name().to_owned(),
                object_path: candidate.top_level.object_path().to_owned(),
                pid: candidate.pid,
                role: candidate.role.clone(),
                title: candidate.title.clone(),
            })
            .collect::<Vec<_>>();
        let binding = GnomeA11yBinder
            .bind_discovered(&target.record, &candidates, complete_discovery)
            .map_err(|error| match error {
                deskbot_platform::PlatformError::AmbiguousBinding => AccessibilityError::Ambiguous,
                deskbot_platform::PlatformError::UnsupportedBinding => {
                    AccessibilityError::Unsupported
                }
                _ => AccessibilityError::Unavailable,
            })?;
        let selected = internal_candidates
            .iter()
            .find(|candidate| {
                candidate.application.bus_name() == binding.application_bus_name
                    && candidate.top_level.object_path() == binding.top_level_object_path
            })
            .ok_or(AccessibilityError::Unavailable)?;
        let application = selected.application.clone();
        let top_level = selected.top_level.clone();
        let runner = self.snapshot_runner.clone();
        let gate = self.worker_session.clone();
        let captured = gate.capture();
        let private_snapshot = tokio::task::spawn_blocking(move || {
            let depth = requested_depth.clamp(1, 20);
            let deadline = Duration::from_millis(
                500_u64
                    .saturating_add(u64::from(depth).saturating_mul(60))
                    .min(2_000),
            );
            let request = SnapshotWorkerRequest {
                application,
                top_level,
                limits: SnapshotLimits {
                    max_depth: depth,
                    deadline,
                    ..SnapshotLimits::default()
                },
            };
            let caller_deadline =
                std::time::Instant::now() + request.limits.deadline + Duration::from_millis(250);
            runner.snapshot_until_guarded(&request, caller_deadline, &gate, captured)
        })
        .await
        .map_err(|e| {
            eprintln!("deskbotd: snapshot spawn_blocking join error: {e:?}");
            AccessibilityError::Unavailable
        })?
        .map_err(|error| {
            eprintln!("deskbotd: snapshot runner returned error: {error:?}");
            match error {
                SnapshotProcessError::Deadline
                | SnapshotProcessError::Cancelled
                | SnapshotProcessError::WorkerFailed
                | SnapshotProcessError::Malformed => AccessibilityError::Unavailable,
            }
        })?;
        if self.observed_session.load(Ordering::Acquire) != session_epoch
            || self.observed_policy.load(Ordering::Acquire) != policy_epoch
        {
            return Err(AccessibilityError::Unavailable);
        }
        let generation = self
            .generation
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        let epochs = Epochs {
            daemon: self.daemon_epoch,
            platform: target.record.provider_epoch,
            session: session_epoch,
            policy: policy_epoch,
            window_lifetime: target.lifetime,
            generation,
        };
        let snapshot_complete = private_snapshot.complete;
        let (snapshot_nodes, targets) = {
            let mut references = self
                .references
                .lock()
                .map_err(|_| AccessibilityError::Unavailable)?;
            // A newer snapshot replaces every capability for this window.
            // Old generations must never remain actionable.
            references.invalidate_window(&target.public_id);
            let node_refs = private_snapshot
                .nodes
                .iter()
                .map(|node| {
                    (
                        node.node_key.clone(),
                        references.issue_node(
                            epochs,
                            target.public_id.clone(),
                            node.node_key.clone(),
                        ),
                    )
                })
                .collect::<HashMap<_, _>>();
            let mut targets = HashMap::new();
            let nodes = private_snapshot
                .nodes
                .into_iter()
                .map(|node| {
                    targets.insert(node.node_key.clone(), node.target);
                    let actions = node
                        .actions
                        .into_iter()
                        .map(|action| {
                            let reference = references.issue_action(
                                epochs,
                                target.public_id.clone(),
                                node.node_key.clone(),
                                ActionTarget {
                                    kind: action.kind,
                                    provider_action_key: Some(action.provider_key),
                                },
                            );
                            (action.kind, reference)
                        })
                        .collect();
                    SnapshotNode {
                        node_ref: node_refs
                            .get(&node.node_key)
                            .expect("worker node was indexed")
                            .clone(),
                        parent_ref: node
                            .parent_key
                            .as_ref()
                            .and_then(|parent| node_refs.get(parent).cloned()),
                        depth: node.depth,
                        role: node.role,
                        name: node.name,
                        states: node.states,
                        protected: node.protected,
                        value: node.value,
                        actions,
                    }
                })
                .collect::<Vec<_>>();
            (nodes, targets)
        };
        self.sessions.lock().await.insert(
            target.public_id.clone(),
            SnapshotSession {
                epochs,
                targets,
                application: selected.application.clone(),
                top_level: selected.top_level.clone(),
            },
        );
        let truncated = !snapshot_complete;
        Ok(StateOutput {
            window_id: target.public_id,
            generation,
            complete: snapshot_complete,
            truncated,
            nodes: snapshot_tree(snapshot_nodes),
            integration_hints: target.integration_hints,
        })
    }

    pub(crate) fn observe_session_epoch(&self, epoch: u64) -> bool {
        self.advance_epoch(&self.observed_session, epoch)
    }

    pub(crate) fn session_invalidation_hook(&self) -> std::sync::Arc<dyn Fn() + Send + Sync> {
        let gate = self.worker_session.clone();
        std::sync::Arc::new(move || {
            gate.invalidate();
        })
    }

    pub(crate) fn observe_policy_epoch(&self, epoch: u64) -> bool {
        self.advance_epoch(&self.observed_policy, epoch)
    }

    pub(crate) fn cancel_in_flight_operations(&self) {
        self.worker_session.invalidate();
    }

    fn advance_epoch(&self, observed: &AtomicU64, epoch: u64) -> bool {
        loop {
            let current = observed.load(Ordering::Acquire);
            if epoch < current {
                return false;
            }
            if epoch == current {
                return true;
            }
            if observed
                .compare_exchange(current, epoch, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                self.worker_session.invalidate();
                if let Ok(mut references) = self.references.lock() {
                    references.invalidate_all();
                }
                return true;
            }
        }
    }

    pub(crate) async fn interact(
        &self,
        window_id: &str,
        generation: u64,
        reference: &str,
        operation: SemanticOperation,
        session_epoch: u64,
        policy_epoch: u64,
        deadline: std::time::Instant,
    ) -> Result<(), WorkerProcessError> {
        if !self.observe_session_epoch(session_epoch) || !self.observe_policy_epoch(policy_epoch) {
            return Err(WorkerProcessError::CancelledBeforeDispatch);
        }
        let (kind, worker_operation, select_value) = match operation {
            SemanticOperation::Invoke => (ActionKind::Invoke, None, None),
            SemanticOperation::SetText { text } => (
                ActionKind::SetText,
                Some(WorkerSemanticOperation::SetText {
                    value: SensitiveText::new(text),
                }),
                None,
            ),
            SemanticOperation::Clear => (
                ActionKind::Clear,
                Some(WorkerSemanticOperation::Clear),
                None,
            ),
            SemanticOperation::Select { value } => {
                (ActionKind::Select, None, Some(SensitiveText::new(value)))
            }
        };
        let request = {
            let sessions = self.sessions.lock().await;
            let session = sessions
                .get(window_id)
                .ok_or(WorkerProcessError::CancelledBeforeDispatch)?;
            let current = session.epochs;
            if current.session != session_epoch
                || current.policy != policy_epoch
                || current.generation != generation
            {
                return Err(WorkerProcessError::CancelledBeforeDispatch);
            }
            let resolved = self
                .references
                .lock()
                .map_err(|_| WorkerProcessError::WorkerFailed)?
                .resolve_action_token(reference, current, kind)
                .map_err(|_| WorkerProcessError::CancelledBeforeDispatch)?;
            if resolved.window_key != window_id {
                return Err(WorkerProcessError::CancelledBeforeDispatch);
            }
            let provider_key = resolved
                .target
                .provider_action_key
                .clone()
                .unwrap_or_default();
            let operation = if let Some(value) = select_value {
                WorkerSemanticOperation::SelectValue {
                    provider_key,
                    value,
                }
            } else {
                worker_operation.unwrap_or_else(|| match kind {
                    ActionKind::Invoke => WorkerSemanticOperation::Invoke { provider_key },
                    ActionKind::Select => unreachable!("select value is required"),
                    _ => unreachable!("text operations already constructed"),
                })
            };
            let target = session
                .targets
                .get(&resolved.node_key)
                .cloned()
                .ok_or(WorkerProcessError::CancelledBeforeDispatch)?;
            WorkerActionRequest {
                application: session.application.clone(),
                top_level: session.top_level.clone(),
                target,
                operation,
            }
        };
        let captured = self.worker_session.capture();
        let runner = self.runner.clone();
        let gate = self.worker_session.clone();
        let result = tokio::task::spawn_blocking(move || {
            runner.execute_until(&request, &gate, captured, deadline)
        })
        .await
        .map_err(|_| WorkerProcessError::WorkerFailed)?;
        if let Ok(mut references) = self.references.lock() {
            references.invalidate_window(window_id);
        }
        self.sessions.lock().await.remove(window_id);
        result
    }
}

fn snapshot_tree(flat: Vec<SnapshotNode>) -> Vec<SafeNode> {
    let mut children = HashMap::<String, Vec<String>>::new();
    let mut roots = Vec::new();
    let mut nodes = HashMap::new();
    for node in flat {
        let key = node.node_ref.as_str().to_owned();
        if let Some(parent) = &node.parent_ref {
            children
                .entry(parent.as_str().to_owned())
                .or_default()
                .push(key.clone());
        } else {
            roots.push(key.clone());
        }
        nodes.insert(key, node);
    }
    fn materialize(
        key: &str,
        nodes: &mut HashMap<String, SnapshotNode>,
        children: &HashMap<String, Vec<String>>,
    ) -> Option<SafeNode> {
        let node = nodes.remove(key)?;
        let actions = node
            .actions
            .iter()
            .map(|(kind, reference)| SafeAction {
                operation: action_name(*kind).to_owned(),
                r#ref: reference.as_str().to_owned(),
            })
            .collect::<Vec<_>>();
        Some(SafeNode {
            r#ref: node.node_ref.as_str().to_owned(),
            role: node.role,
            name: node.name,
            states: node.states,
            operations: actions
                .iter()
                .map(|action| action.operation.clone())
                .collect(),
            actions,
            value: node.value.map(|value| value.as_str().to_owned()),
            protected: node.protected,
            children: children
                .get(key)
                .into_iter()
                .flatten()
                .filter_map(|child| materialize(child, nodes, children))
                .collect(),
        })
    }
    roots
        .into_iter()
        .filter_map(|root| materialize(&root, &mut nodes, &children))
        .collect()
}

const fn action_name(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Invoke => "invoke",
        ActionKind::SetText => "set_text",
        ActionKind::Clear => "clear",
        ActionKind::Select => "select",
    }
}
