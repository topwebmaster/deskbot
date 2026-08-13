//! Bounded AT-SPI domain and worker-facing contracts.
//!
//! This crate deliberately exposes no keyboard, pointer, coordinate, or raw
//! action-index operation. A Linux adapter must translate only provider-
//! published semantics into these contracts.

pub mod semantic;
pub mod snapshot;
pub mod worker;

pub use semantic::{
    ActionContext, SemanticBackend, SemanticError, SemanticExecutor, SemanticRequest,
};
pub use snapshot::{
    BoundedSnapshotBuilder, NodeDescription, NodeId, PublishedProviderAction, Snapshot,
    SnapshotLimits, SnapshotNode, SnapshotProvider, TruncatedReason,
};
pub use worker::{CircuitState, WorkerLimits, WorkerSupervisor};
