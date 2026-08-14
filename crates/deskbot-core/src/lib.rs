//! Security-sensitive, platform-neutral Deskbot runtime primitives.

pub mod application_catalog;
pub mod audit;
pub mod policy;
pub mod redaction;
pub mod references;

pub use application_catalog::{
    CatalogApplication, CatalogCandidate, CatalogDisclosure, CatalogError,
    MAX_APPLICATION_FIELD_BYTES, MAX_PUBLIC_APPLICATIONS, NormalizedCatalog,
    builtin_hints_for_desktop_id, normalize_catalog,
};
pub use audit::{
    AuditError, AuditEvent, AuditOutcome, AuditRunError, AuditSink, SideEffectKind, run_audited,
};
pub use policy::{
    AppIntegrationHints, ApplicationPolicy, IdentityEvidence, MatchSelectors, Permission,
    PolicyDecision, PolicyError, PolicySet,
};
pub use redaction::{PublicValue, SensitiveText};
pub use references::{
    ActionKind, ActionTarget, Epochs, ReferenceError, ReferenceRegistry, ResolvedAction,
    SnapshotReference,
};
