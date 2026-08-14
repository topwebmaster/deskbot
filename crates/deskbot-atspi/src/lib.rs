//! Bounded AT-SPI domain and worker-facing contracts.
//!
//! This crate deliberately exposes no keyboard, pointer, coordinate, or raw
//! action-index operation. A Linux adapter must translate only provider-
//! published semantics into these contracts.

pub mod cache;
pub mod linux;
pub mod process_worker;
pub mod semantic;
pub mod snapshot;
pub mod snapshot_worker;
pub mod worker;

pub use cache::{CacheReconciler, CacheState, SnapshotBarrier};
pub use linux::{
    AtspiBindingCandidate, AtspiCandidateSet, AtspiObjectRef, AtspiTopLevelCandidate,
    LinuxAtspiBus, LinuxAtspiError, LinuxAtspiLimits, LinuxAtspiProvider,
};
pub use process_worker::{
    KillableAtspiRunner, SessionEpochGate, WorkerActionRequest, WorkerProcessError,
    WorkerSemanticOperation,
};
pub use semantic::{
    ActionContext, SemanticBackend, SemanticError, SemanticExecutor, SemanticRequest,
};
pub use snapshot::{
    BoundedSnapshotBuilder, NodeDescription, NodeId, PublishedProviderAction, Snapshot,
    SnapshotLimits, SnapshotNode, SnapshotProvider, TruncatedReason,
};
pub use snapshot_worker::{
    KillableSnapshotRunner, PrivateSnapshot, PrivateSnapshotNode, SnapshotProcessError,
    SnapshotWorkerRequest,
};
pub use worker::{CircuitState, WorkerLimits, WorkerSupervisor};
