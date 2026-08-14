//! Server-issued snapshot and action references bound to all relevant epochs.

use std::collections::HashMap;
use thiserror::Error;
use uuid::Uuid;

/// Version vector whose every field participates in reference freshness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Epochs {
    pub daemon: Uuid,
    pub platform: u64,
    /// Changes on every lock, unlock, sleep, bus loss, or session transition.
    pub session: u64,
    pub policy: u64,
    pub window_lifetime: u64,
    pub generation: u64,
}

/// Side-effect capability published for a specific node and generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    Invoke,
    SetText,
    Clear,
    Select,
}

/// Exact provider-side semantic target selected while building the snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActionTarget {
    pub kind: ActionKind,
    /// Provider-owned identifier. Required for invoke/select when a node has
    /// multiple published choices; never accepted directly from a client.
    pub provider_action_key: Option<String>,
}

/// Opaque reference sent to model-plane clients.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnapshotReference(String);

impl SnapshotReference {
    /// Borrow the opaque wire token.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReferenceEntry {
    epochs: Epochs,
    window_key: String,
    node_key: String,
    action: Option<ActionTarget>,
}

/// An action resolved only after a registry and epoch check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAction {
    pub window_key: String,
    pub node_key: String,
    pub target: ActionTarget,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ReferenceError {
    #[error("snapshot reference is stale or unknown")]
    Stale,
    #[error("snapshot reference does not publish a semantic action")]
    NotAnAction,
    #[error("published semantic action does not match the request")]
    ActionMismatch,
}

/// In-memory registry prevents clients from constructing valid references.
#[derive(Debug, Default)]
pub struct ReferenceRegistry {
    entries: HashMap<String, ReferenceEntry>,
}

impl ReferenceRegistry {
    pub fn issue_node(
        &mut self,
        epochs: Epochs,
        window_key: impl Into<String>,
        node_key: impl Into<String>,
    ) -> SnapshotReference {
        self.issue(epochs, window_key.into(), node_key.into(), None)
    }

    pub fn issue_action(
        &mut self,
        epochs: Epochs,
        window_key: impl Into<String>,
        node_key: impl Into<String>,
        target: ActionTarget,
    ) -> SnapshotReference {
        self.issue(epochs, window_key.into(), node_key.into(), Some(target))
    }

    fn issue(
        &mut self,
        epochs: Epochs,
        window_key: String,
        node_key: String,
        action: Option<ActionTarget>,
    ) -> SnapshotReference {
        let token = format!("r_{}", Uuid::new_v4().simple());
        self.entries.insert(
            token.clone(),
            ReferenceEntry {
                epochs,
                window_key,
                node_key,
                action,
            },
        );
        SnapshotReference(token)
    }

    /// Resolve a current action capability and verify the requested kind.
    ///
    /// # Errors
    /// Returns an error for unknown/stale refs, node-only refs, or kind changes.
    pub fn resolve_action(
        &self,
        reference: &SnapshotReference,
        current: Epochs,
        requested: ActionKind,
    ) -> Result<ResolvedAction, ReferenceError> {
        let entry = self
            .entries
            .get(reference.as_str())
            .ok_or(ReferenceError::Stale)?;
        if entry.epochs != current {
            return Err(ReferenceError::Stale);
        }
        let published = entry.action.as_ref().ok_or(ReferenceError::NotAnAction)?;
        if published.kind != requested {
            return Err(ReferenceError::ActionMismatch);
        }
        Ok(ResolvedAction {
            window_key: entry.window_key.clone(),
            node_key: entry.node_key.clone(),
            target: published.clone(),
        })
    }

    /// Resolve an opaque wire token without allowing callers to construct a
    /// provider target. The token is still checked against every epoch.
    pub fn resolve_action_token(
        &self,
        token: &str,
        current: Epochs,
        requested: ActionKind,
    ) -> Result<ResolvedAction, ReferenceError> {
        let reference = SnapshotReference(token.to_owned());
        self.resolve_action(&reference, current, requested)
    }

    /// Invalidate all issued capabilities after policy, lock, daemon or backend change.
    pub fn invalidate_all(&mut self) {
        self.entries.clear();
    }

    /// Remove all references for a window that disappeared or changed lifetime.
    pub fn invalidate_window(&mut self, window_key: &str) {
        self.entries
            .retain(|_, entry| entry.window_key != window_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn epochs() -> Epochs {
        Epochs {
            daemon: Uuid::nil(),
            platform: 1,
            session: 1,
            policy: 2,
            window_lifetime: 3,
            generation: 4,
        }
    }

    #[test]
    fn every_epoch_invalidates_an_action_ref() {
        let mut registry = ReferenceRegistry::default();
        let reference = registry.issue_action(
            epochs(),
            "window",
            "node",
            ActionTarget {
                kind: ActionKind::Invoke,
                provider_action_key: Some("press".into()),
            },
        );
        let mut variants = Vec::new();
        let mut value = epochs();
        value.daemon = Uuid::from_u128(1);
        variants.push(value);
        for mutate in [
            |e: &mut Epochs| e.platform += 1,
            |e: &mut Epochs| e.session += 1,
            |e: &mut Epochs| e.policy += 1,
            |e: &mut Epochs| e.window_lifetime += 1,
            |e: &mut Epochs| e.generation += 1,
        ] {
            let mut value = epochs();
            mutate(&mut value);
            variants.push(value);
        }
        for stale in variants {
            assert_eq!(
                registry.resolve_action(&reference, stale, ActionKind::Invoke),
                Err(ReferenceError::Stale)
            );
        }
    }

    #[test]
    fn action_kind_cannot_be_substituted() {
        let mut registry = ReferenceRegistry::default();
        let reference = registry.issue_action(
            epochs(),
            "window",
            "node",
            ActionTarget {
                kind: ActionKind::Invoke,
                provider_action_key: Some("press".into()),
            },
        );
        assert_eq!(
            registry.resolve_action(&reference, epochs(), ActionKind::SetText),
            Err(ReferenceError::ActionMismatch)
        );
    }

    #[test]
    fn invalidation_removes_server_capability() {
        let mut registry = ReferenceRegistry::default();
        let reference = registry.issue_action(
            epochs(),
            "window",
            "node",
            ActionTarget {
                kind: ActionKind::Invoke,
                provider_action_key: Some("press".into()),
            },
        );
        registry.invalidate_all();
        assert_eq!(
            registry.resolve_action(&reference, epochs(), ActionKind::Invoke),
            Err(ReferenceError::Stale)
        );
    }
}
