//! Fail-closed reconciliation state for AT-SPI Cache/object event streams.
//!
//! AT-SPI signals do not carry a provider-wide revision. The listener assigns
//! a local monotonic sequence before handing an event to this state machine.
//! A full snapshot may be committed only against the exact listener epoch and
//! sequence captured before traversal. Listener loss, a sequence gap, or a
//! bounded dirty-set overflow invalidates the cache instead of guessing.

use crate::NodeId;
use std::collections::BTreeSet;

/// Listener-local barrier captured immediately before a full traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotBarrier {
    listener_epoch: u64,
    sequence: u64,
}

/// Whether reconciled cache-derived state can be consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheState {
    /// No complete snapshot is known for the active event listener.
    Invalid,
    /// A complete snapshot is known and all subsequent events were contiguous.
    Fresh,
}

/// Bounded event reconciler. It stores only provider-private node tokens, not
/// names, values, actions, object paths, or protected content.
#[derive(Debug)]
pub struct CacheReconciler {
    listener_epoch: u64,
    sequence: u64,
    state: CacheState,
    dirty_nodes: BTreeSet<NodeId>,
    max_dirty_nodes: usize,
}

impl CacheReconciler {
    /// Create an invalid reconciler with a hard dirty-node bound.
    #[must_use]
    pub fn new(max_dirty_nodes: usize) -> Self {
        Self {
            listener_epoch: 0,
            sequence: 0,
            state: CacheState::Invalid,
            dirty_nodes: BTreeSet::new(),
            max_dirty_nodes,
        }
    }

    /// Start or replace an event listener. Cached state is always discarded.
    pub fn start_listener(&mut self, listener_epoch: u64) {
        self.listener_epoch = listener_epoch;
        self.sequence = 0;
        self.invalidate();
    }

    /// Capture the exact listener position before beginning a full snapshot.
    #[must_use]
    pub const fn snapshot_barrier(&self) -> SnapshotBarrier {
        SnapshotBarrier {
            listener_epoch: self.listener_epoch,
            sequence: self.sequence,
        }
    }

    /// Commit a full snapshot only if no event or listener lifecycle change
    /// raced the traversal. A zero epoch is never accepted as live.
    pub fn commit_snapshot(&mut self, barrier: SnapshotBarrier) -> bool {
        let unchanged = barrier.listener_epoch != 0
            && barrier.listener_epoch == self.listener_epoch
            && barrier.sequence == self.sequence;
        if unchanged {
            self.state = CacheState::Fresh;
            self.dirty_nodes.clear();
        } else {
            self.invalidate();
        }
        unchanged
    }

    /// Apply one listener-assigned event. The sequence must be exactly next;
    /// gaps and duplicates both make the current cache untrustworthy.
    pub fn observe_event(&mut self, listener_epoch: u64, sequence: u64, node: NodeId) -> bool {
        if listener_epoch == 0
            || listener_epoch != self.listener_epoch
            || sequence != self.sequence.saturating_add(1)
        {
            self.invalidate();
            return false;
        }
        self.sequence = sequence;
        if self.state != CacheState::Fresh || self.max_dirty_nodes == 0 {
            self.invalidate();
            return false;
        }
        self.dirty_nodes.insert(node);
        if self.dirty_nodes.len() > self.max_dirty_nodes {
            self.invalidate();
            return false;
        }
        true
    }

    /// Invalidate state after listener termination, bus loss, session change,
    /// provider restart, or cache overflow.
    pub fn listener_lost(&mut self) {
        self.listener_epoch = self.listener_epoch.saturating_add(1);
        self.sequence = 0;
        self.invalidate();
    }

    /// Current consumption state.
    #[must_use]
    pub const fn state(&self) -> CacheState {
        self.state
    }

    /// Return bounded provider-private nodes needing reconciliation. Invalid
    /// state returns nothing and requires a new full snapshot.
    #[must_use]
    pub fn dirty_nodes(&self) -> Option<&BTreeSet<NodeId>> {
        (self.state == CacheState::Fresh).then_some(&self.dirty_nodes)
    }

    fn invalidate(&mut self) {
        self.state = CacheState::Invalid;
        self.dirty_nodes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(limit: usize) -> CacheReconciler {
        let mut cache = CacheReconciler::new(limit);
        cache.start_listener(7);
        let barrier = cache.snapshot_barrier();
        assert!(cache.commit_snapshot(barrier));
        cache
    }

    #[test]
    fn contiguous_events_are_bounded_and_provider_private() {
        let mut cache = fresh(2);
        assert!(cache.observe_event(7, 1, NodeId("atspi-node-1".into())));
        assert!(cache.observe_event(7, 2, NodeId("atspi-node-2".into())));
        assert_eq!(cache.state(), CacheState::Fresh);
        assert_eq!(cache.dirty_nodes().unwrap().len(), 2);
        assert!(!cache.observe_event(7, 3, NodeId("atspi-node-3".into())));
        assert_eq!(cache.state(), CacheState::Invalid);
        assert!(cache.dirty_nodes().is_none());
    }

    #[test]
    fn event_racing_snapshot_prevents_commit() {
        let mut cache = CacheReconciler::new(16);
        cache.start_listener(4);
        let barrier = cache.snapshot_barrier();
        // Events observed before a base snapshot remain invalid, but advance
        // the listener sequence so the stale barrier cannot be committed.
        assert!(!cache.observe_event(4, 1, NodeId("atspi-node-1".into())));
        assert!(!cache.commit_snapshot(barrier));
        assert_eq!(cache.state(), CacheState::Invalid);
    }

    #[test]
    fn sequence_gap_or_listener_loss_invalidates_and_clears() {
        let mut cache = fresh(16);
        assert!(cache.observe_event(7, 1, NodeId("atspi-node-1".into())));
        assert!(!cache.observe_event(7, 3, NodeId("atspi-node-2".into())));
        assert!(cache.dirty_nodes().is_none());

        cache.start_listener(8);
        let barrier = cache.snapshot_barrier();
        assert!(cache.commit_snapshot(barrier));
        assert!(cache.observe_event(8, 1, NodeId("atspi-node-3".into())));
        cache.listener_lost();
        assert_eq!(cache.state(), CacheState::Invalid);
        assert!(cache.dirty_nodes().is_none());
    }

    #[test]
    fn old_listener_event_cannot_mutate_new_epoch() {
        let mut cache = fresh(16);
        cache.start_listener(8);
        let barrier = cache.snapshot_barrier();
        assert!(cache.commit_snapshot(barrier));
        assert!(!cache.observe_event(7, 1, NodeId("atspi-node-old".into())));
        assert_eq!(cache.state(), CacheState::Invalid);
    }
}
