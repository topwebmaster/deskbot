//! Versioned, platform-neutral Deskbot wire contracts.

pub mod framing;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use uuid::Uuid;

/// Agent/control IPC protocol version.
pub const IPC_VERSION: u16 = 1;
/// Maximum encoded IPC frame size.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
/// Maximum wait accepted from model-plane clients.
pub const MAX_WAIT_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    Agent,
    Control,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RequestMeta {
    pub request_id: Uuid,
    pub protocol_version: u16,
    pub deadline_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    TargetUnavailable,
    ConfigInvalid,
    A11yDisabled,
    PlatformUnavailable,
    SessionLocked,
    UnsupportedIdentity,
    A11yMappingAmbiguous,
    UnsupportedAccessibility,
    UnsupportedAction,
    StaleSnapshot,
    FocusDenied,
    AmbiguousTarget,
    RateLimited,
    DeadlineExceeded,
    OutcomeUnknown,
    CircuitOpen,
    AuditUnavailable,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeskbotError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ResultEnvelope<T> {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<DeskbotError>,
}

impl<T> ResultEnvelope<T> {
    pub fn success(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn failure(error: DeskbotError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Unlocked,
    Locked,
    Transitioning,
    Unknown,
}

/// Health states exposed only through the local control plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ComponentHealthState {
    Ready,
    Degraded,
    Disabled,
    Unavailable,
}

/// One operator-visible component of the Deskbot trust chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ComponentHealth {
    pub state: ComponentHealthState,
    pub detail: String,
}

/// Privacy-safe control-panel status. No window or application metadata is
/// included in this response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ControlStatus {
    pub daemon: ComponentHealth,
    pub extension: ComponentHealth,
    pub accessibility: ComponentHealth,
    pub session: ComponentHealth,
    pub mcp: ComponentHealth,
    pub platform: String,
}

impl SessionState {
    #[must_use]
    pub const fn permits_model_plane(self) -> bool {
        matches!(self, Self::Unlocked)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    Normal,
    Dialog,
    ModalDialog,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicWindow {
    pub window_id: String,
    pub title: Option<String>,
    pub application_alias: String,
    pub backend: String,
    pub workspace: Option<i32>,
    pub minimized: Option<bool>,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ListWindowsOutput {
    pub windows: Vec<PublicWindow>,
    pub focused_window_id: Option<String>,
}

/// Amount of the desktop application catalog disclosed to the model plane.
///
/// `InstalledInventory` must only be emitted after the user has explicitly
/// enabled application-inventory disclosure through the control plane.  The
/// fail-closed/default scope is `AuthorizedOnly`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationCatalogScope {
    /// Only applications already represented by model-plane policy are shown.
    AuthorizedOnly,
    /// User-visible installed applications are shown after explicit consent.
    InstalledInventory,
}

/// Privacy-bounded description of a user-visible desktop application.
///
/// This deliberately has no desktop-entry identifier, executable, path,
/// command line, URI, environment, native handle, or package metadata.
/// `launch_alias` is present only when policy permits model-plane launch and is
/// the only value accepted by `deskbot_launch_app`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicApplication {
    /// Localized display name from the desktop application catalog.
    pub name: String,
    /// Optional localized generic application class, such as "Text Editor".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generic_name: Option<String>,
    /// Optional localized, bounded human-readable summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Policy alias accepted by the launch tool, absent without launch grant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_alias: Option<String>,
}

/// Bounded desktop-application catalog returned to the model plane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ListApplicationsOutput {
    /// User-visible applications safe to disclose under `scope`.
    pub applications: Vec<PublicApplication>,
    /// Effective server-side disclosure scope; clients cannot select it.
    pub scope: ApplicationCatalogScope,
    /// False when the platform catalog could not be enumerated completely.
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SemanticOperation {
    Invoke,
    SetText { text: String },
    Clear,
    Select { value: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InteractInput {
    pub window_id: String,
    pub generation: u64,
    pub r#ref: String,
    pub operation: SemanticOperation,
    pub idempotency_key: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StateInput {
    pub window_id: Option<String>,
    #[serde(default = "default_depth")]
    pub max_depth: u8,
    #[serde(default)]
    pub focused_branch: bool,
}

const fn default_depth() -> u8 {
    8
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SafeNode {
    pub r#ref: String,
    pub role: String,
    pub name: Option<String>,
    pub states: BTreeSet<String>,
    pub operations: Vec<String>,
    /// Always absent for protected nodes.
    pub value: Option<String>,
    pub protected: bool,
    pub children: Vec<SafeNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StateOutput {
    pub window_id: String,
    pub generation: u64,
    pub complete: bool,
    pub truncated: bool,
    pub nodes: Vec<SafeNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IpcRequest {
    pub meta: RequestMeta,
    pub plane: Plane,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IpcResponse {
    pub request_id: Uuid,
    pub result: ResultEnvelope<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unlocked_permits_model_plane() {
        assert!(SessionState::Unlocked.permits_model_plane());
        assert!(!SessionState::Locked.permits_model_plane());
        assert!(!SessionState::Transitioning.permits_model_plane());
        assert!(!SessionState::Unknown.permits_model_plane());
    }

    #[test]
    fn failure_envelope_never_has_data() {
        let result = ResultEnvelope::<Value>::failure(DeskbotError {
            code: ErrorCode::TargetUnavailable,
            message: "target is unavailable".into(),
            retryable: false,
            retry_after_ms: None,
            operation_id: None,
        });
        assert!(!result.ok);
        assert!(result.data.is_none());
    }

    #[test]
    fn public_application_never_serializes_native_launch_metadata() {
        let application = PublicApplication {
            name: "Calculator".into(),
            generic_name: Some("Calculator".into()),
            description: None,
            launch_alias: Some("calculator".into()),
        };
        let value = serde_json::to_value(application).unwrap();
        assert_eq!(value["launch_alias"], "calculator");
        for forbidden in [
            "desktop_id",
            "executable",
            "path",
            "command",
            "argv",
            "uri",
            "environment",
            "native_handle",
        ] {
            assert!(value.get(forbidden).is_none(), "leaked field: {forbidden}");
        }
    }
}
