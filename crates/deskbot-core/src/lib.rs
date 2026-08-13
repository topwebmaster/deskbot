//! Security-sensitive, platform-neutral Deskbot runtime primitives.

pub mod audit;
pub mod policy;
pub mod redaction;
pub mod references;

pub use audit::{
    AuditError, AuditEvent, AuditOutcome, AuditRunError, AuditSink, SideEffectKind, run_audited,
};
pub use policy::{
    ApplicationPolicy, IdentityEvidence, MatchSelectors, Permission, PolicyDecision, PolicyError,
    PolicySet,
};
pub use redaction::{PublicValue, SensitiveText};
pub use references::{
    ActionKind, ActionTarget, Epochs, ReferenceError, ReferenceRegistry, ResolvedAction,
    SnapshotReference,
};
