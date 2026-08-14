//! Snapshot construction with hard depth, node, value, byte, and time limits.

use deskbot_core::{
    ActionKind, ActionTarget, Epochs, PublicValue, ReferenceRegistry, SnapshotReference,
};
use std::collections::{BTreeSet, HashSet};
use std::time::{Duration, Instant};
use thiserror::Error;

/// Provider-owned identifier never exposed directly to a model-plane client.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub String);

/// Exact semantic action published by a provider for this node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedProviderAction {
    pub provider_key: String,
    pub kind: ActionKind,
    pub label: Option<String>,
}

/// Cheap metadata read before any node value is requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeDescription {
    pub role: String,
    pub name: Option<String>,
    pub states: BTreeSet<String>,
    pub protected: bool,
    pub actions: Vec<PublishedProviderAction>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProviderError {
    #[error("accessibility provider is unavailable")]
    Unavailable,
    #[error("accessibility provider timed out")]
    TimedOut,
    #[error("accessibility provider returned malformed data")]
    Malformed,
}

/// Minimal provider boundary. Implementations are hosted in killable workers.
pub trait SnapshotProvider {
    /// Read cheap metadata without reading a node value.
    ///
    /// # Errors
    /// Returns a bounded provider failure handled as a partial snapshot.
    fn describe(&self, node: &NodeId) -> Result<NodeDescription, ProviderError>;
    /// Read the node's child identifiers.
    ///
    /// # Errors
    /// Returns a bounded provider failure handled as a partial snapshot.
    fn children(&self, node: &NodeId) -> Result<Vec<NodeId>, ProviderError>;
    /// Called only when `NodeDescription.protected == false`.
    ///
    /// # Errors
    /// Returns a bounded provider failure handled as a partial snapshot.
    fn read_public_value(&self, node: &NodeId) -> Result<Option<String>, ProviderError>;
}

/// Hard resource limits, independently enforced for every snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotLimits {
    pub max_depth: u8,
    pub max_nodes: usize,
    pub max_value_bytes: usize,
    pub max_serialized_bytes: usize,
    pub deadline: Duration,
}

impl Default for SnapshotLimits {
    fn default() -> Self {
        Self {
            max_depth: 20,
            max_nodes: 1_000,
            max_value_bytes: 4_096,
            max_serialized_bytes: 256 * 1_024,
            deadline: Duration::from_millis(300),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncatedReason {
    Depth,
    NodeCount,
    ByteBudget,
    Deadline,
    ProviderFailure,
    /// The provider returned a graph cycle instead of a tree.
    Cycle,
}

/// Safe snapshot node with server-issued, generation-bound action references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotNode {
    pub node_ref: SnapshotReference,
    pub parent_ref: Option<SnapshotReference>,
    pub depth: u8,
    pub role: String,
    pub name: Option<String>,
    pub states: BTreeSet<String>,
    pub protected: bool,
    pub value: Option<PublicValue>,
    pub actions: Vec<(ActionKind, SnapshotReference)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub nodes: Vec<SnapshotNode>,
    pub complete: bool,
    pub truncated_reason: Option<TruncatedReason>,
}

/// Iterative bounded walker. It never requests a value for a protected node.
pub struct BoundedSnapshotBuilder {
    limits: SnapshotLimits,
}

impl BoundedSnapshotBuilder {
    /// Create a walker with hard per-snapshot limits.
    #[must_use]
    pub fn new(limits: SnapshotLimits) -> Self {
        Self { limits }
    }

    /// Build a flat, safe snapshot and issue only refs for materialized nodes.
    #[allow(clippy::too_many_lines)]
    pub fn build(
        &self,
        provider: &dyn SnapshotProvider,
        root: NodeId,
        window_key: &str,
        epochs: Epochs,
        references: &mut ReferenceRegistry,
    ) -> Snapshot {
        let started = Instant::now();
        let mut stack = vec![(root, 0_u8, None::<SnapshotReference>)];
        let mut nodes = Vec::new();
        let mut visited = HashSet::new();
        let mut bytes = 0_usize;
        let mut truncated = None;

        while let Some((node_id, depth, parent_ref)) = stack.pop() {
            if started.elapsed() >= self.limits.deadline {
                truncated = Some(TruncatedReason::Deadline);
                break;
            }
            if nodes.len() >= self.limits.max_nodes {
                truncated = Some(TruncatedReason::NodeCount);
                break;
            }
            if !visited.insert(node_id.clone()) {
                truncated = Some(TruncatedReason::Cycle);
                break;
            }
            if depth > self.limits.max_depth {
                truncated.get_or_insert(TruncatedReason::Depth);
                continue;
            }

            let Ok(description) = provider.describe(&node_id) else {
                truncated = Some(TruncatedReason::ProviderFailure);
                break;
            };
            let value = if description.protected {
                None
            } else {
                let Ok(value) = provider.read_public_value(&node_id) else {
                    truncated = Some(TruncatedReason::ProviderFailure);
                    break;
                };
                value
                    .as_deref()
                    .map(|value| PublicValue::bounded(value, self.limits.max_value_bytes))
            };

            let estimated = description.role.len()
                + description.name.as_ref().map_or(0, String::len)
                + value.as_ref().map_or(0, |value| value.as_str().len())
                + description.states.iter().map(String::len).sum::<usize>()
                + 128;
            if bytes.saturating_add(estimated) > self.limits.max_serialized_bytes {
                truncated = Some(TruncatedReason::ByteBudget);
                break;
            }

            let node_ref = references.issue_node(epochs, window_key.to_owned(), node_id.0.clone());
            let actions = description
                .actions
                .iter()
                .map(|action| {
                    let target = ActionTarget {
                        kind: action.kind,
                        provider_action_key: Some(action.provider_key.clone()),
                    };
                    (
                        action.kind,
                        references.issue_action(
                            epochs,
                            window_key.to_owned(),
                            node_id.0.clone(),
                            target,
                        ),
                    )
                })
                .collect();

            let Ok(children) = provider.children(&node_id) else {
                truncated = Some(TruncatedReason::ProviderFailure);
                break;
            };
            if depth == self.limits.max_depth && !children.is_empty() {
                truncated.get_or_insert(TruncatedReason::Depth);
            } else {
                for child in children.into_iter().rev() {
                    stack.push((child, depth.saturating_add(1), Some(node_ref.clone())));
                }
            }

            bytes += estimated;
            nodes.push(SnapshotNode {
                node_ref,
                parent_ref,
                depth,
                role: description.role,
                name: description.name,
                states: description.states,
                protected: description.protected,
                value,
                actions,
            });
        }

        Snapshot {
            complete: truncated.is_none() && stack.is_empty(),
            truncated_reason: truncated,
            nodes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use uuid::Uuid;

    struct ProtectedFixture {
        value_reads: Cell<usize>,
    }

    impl SnapshotProvider for ProtectedFixture {
        fn describe(&self, _node: &NodeId) -> Result<NodeDescription, ProviderError> {
            Ok(NodeDescription {
                role: "password_text".into(),
                name: Some("Password".into()),
                states: BTreeSet::from(["protected".into()]),
                protected: true,
                actions: Vec::new(),
            })
        }

        fn children(&self, _node: &NodeId) -> Result<Vec<NodeId>, ProviderError> {
            Ok(Vec::new())
        }

        fn read_public_value(&self, _node: &NodeId) -> Result<Option<String>, ProviderError> {
            self.value_reads.set(self.value_reads.get() + 1);
            panic!("protected value must not be requested")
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

    #[test]
    fn protected_node_value_is_never_requested() {
        let provider = ProtectedFixture {
            value_reads: Cell::new(0),
        };
        let mut refs = ReferenceRegistry::default();
        let snapshot = BoundedSnapshotBuilder::new(SnapshotLimits::default()).build(
            &provider,
            NodeId("root".into()),
            "window",
            epochs(),
            &mut refs,
        );
        assert!(snapshot.complete);
        assert!(snapshot.nodes[0].protected);
        assert!(snapshot.nodes[0].value.is_none());
        assert_eq!(provider.value_reads.get(), 0);
    }

    struct ChainFixture;

    impl SnapshotProvider for ChainFixture {
        fn describe(&self, _node: &NodeId) -> Result<NodeDescription, ProviderError> {
            Ok(NodeDescription {
                role: "panel".into(),
                name: None,
                states: BTreeSet::new(),
                protected: false,
                actions: Vec::new(),
            })
        }

        fn children(&self, node: &NodeId) -> Result<Vec<NodeId>, ProviderError> {
            let index = node.0.parse::<u8>().unwrap();
            Ok((index < 10)
                .then(|| NodeId((index + 1).to_string()))
                .into_iter()
                .collect())
        }

        fn read_public_value(&self, _node: &NodeId) -> Result<Option<String>, ProviderError> {
            Ok(None)
        }
    }

    #[test]
    fn depth_and_node_limits_return_truthful_partial_snapshot() {
        let mut refs = ReferenceRegistry::default();
        let snapshot = BoundedSnapshotBuilder::new(SnapshotLimits {
            max_depth: 2,
            max_nodes: 100,
            ..SnapshotLimits::default()
        })
        .build(
            &ChainFixture,
            NodeId("0".into()),
            "window",
            epochs(),
            &mut refs,
        );
        assert!(!snapshot.complete);
        assert_eq!(snapshot.truncated_reason, Some(TruncatedReason::Depth));
        assert_eq!(snapshot.nodes.len(), 3);
    }

    #[test]
    fn node_byte_and_deadline_limits_are_hard() {
        for (limits, reason, expected_nodes) in [
            (
                SnapshotLimits {
                    max_nodes: 2,
                    ..SnapshotLimits::default()
                },
                TruncatedReason::NodeCount,
                2,
            ),
            (
                SnapshotLimits {
                    max_serialized_bytes: 1,
                    ..SnapshotLimits::default()
                },
                TruncatedReason::ByteBudget,
                0,
            ),
            (
                SnapshotLimits {
                    deadline: Duration::ZERO,
                    ..SnapshotLimits::default()
                },
                TruncatedReason::Deadline,
                0,
            ),
        ] {
            let mut refs = ReferenceRegistry::default();
            let snapshot = BoundedSnapshotBuilder::new(limits).build(
                &ChainFixture,
                NodeId("0".into()),
                "window",
                epochs(),
                &mut refs,
            );
            assert!(!snapshot.complete);
            assert_eq!(snapshot.truncated_reason, Some(reason));
            assert_eq!(snapshot.nodes.len(), expected_nodes);
        }
    }

    struct ValueFixture;

    impl SnapshotProvider for ValueFixture {
        fn describe(&self, _: &NodeId) -> Result<NodeDescription, ProviderError> {
            Ok(NodeDescription {
                role: "text".into(),
                name: None,
                states: BTreeSet::new(),
                protected: false,
                actions: Vec::new(),
            })
        }

        fn children(&self, _: &NodeId) -> Result<Vec<NodeId>, ProviderError> {
            Ok(Vec::new())
        }

        fn read_public_value(&self, _: &NodeId) -> Result<Option<String>, ProviderError> {
            Ok(Some("a😀private-tail".into()))
        }
    }

    #[test]
    fn public_value_limit_preserves_utf8_boundary() {
        let mut refs = ReferenceRegistry::default();
        let snapshot = BoundedSnapshotBuilder::new(SnapshotLimits {
            max_value_bytes: 5,
            ..SnapshotLimits::default()
        })
        .build(
            &ValueFixture,
            NodeId("root".into()),
            "window",
            epochs(),
            &mut refs,
        );
        assert_eq!(snapshot.nodes[0].value.as_ref().unwrap().as_str(), "a😀");
    }
}
