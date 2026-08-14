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
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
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
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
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

/// Editable allowlist rule exposed only to the local control panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ControlPermissionRule {
    pub alias: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gtk_application_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wm_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flatpak_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_desktop_id: Option<String>,
    pub read: bool,
    pub act: bool,
    pub launch: bool,
}

/// Result of explicit integration enablement/reconciliation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnablementResult {
    pub state: String,
    pub detail: String,
}

/// Explicit control-plane consent for the privacy-bounded installed
/// application inventory. This state never grants launch, read, or act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InventoryConsentState {
    pub enabled: bool,
    pub scope: ApplicationCatalogScope,
}

/// Privacy-bounded current IPC connection description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub kind: String,
    pub pid: u32,
    pub executable: String,
    pub connected_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reported_client: Option<String>,
}

/// Redacted control-panel audit row. It never contains UI text payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ControlAuditEntry {
    pub id: String,
    pub timestamp: String,
    pub level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_alias: Option<String>,
    pub operation: String,
    pub outcome: String,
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

/// Privacy-bounded integration hints disclosed to the model plane.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct IntegrationHints {
    /// Known APIs for this application (e.g. "Telegram Bot API", "TDLib / MTProto").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub apis: Vec<String>,
    /// Known local database / storage paths (e.g. "SQLite / tdata in ~/.local/share/TelegramDesktop/").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub local_storage: Vec<String>,
    /// Known CLI tools or subcommands (e.g. "gio", "code", "git").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub cli_tools: Vec<String>,
    /// Known D-Bus interfaces (e.g. "org.mpris.MediaPlayer2.*", "org.freedesktop.FileManager1").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub dbus_interfaces: Vec<String>,
    /// Recommended fast path guidance for LLM/agents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_fast_path: Option<String>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration_hints: Option<IntegrationHints>,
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
    /// Optional programmatic integration hints (APIs, SDKs, DBs, CLI, D-Bus).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration_hints: Option<IntegrationHints>,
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

/// One exact semantic capability advertised for a snapshot node.
///
/// A separate opaque reference is issued for every operation so a client can
/// never choose an AT-SPI action name or index and multi-action nodes remain
/// unambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SafeAction {
    pub operation: String,
    pub r#ref: String,
}

const fn default_depth() -> u8 {
    8
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SafeNode {
    /// Node identity reference. It is not accepted by `deskbot_interact`.
    pub r#ref: String,
    pub role: String,
    pub name: Option<String>,
    pub states: BTreeSet<String>,
    pub operations: Vec<String>,
    /// Exact operation-bound references accepted by `deskbot_interact`.
    #[serde(default)]
    pub actions: Vec<SafeAction>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration_hints: Option<IntegrationHints>,
}

/// One server-observable condition for `deskbot_wait`.
///
/// The externally-tagged one-key representation prevents clients from
/// combining contradictory predicates in one request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitCondition {
    /// Wait until actual focus equals the requested value.
    Focused(bool),
    /// Wait until the provider-reported minimized state equals the value.
    Minimized(bool),
    /// Wait until the authorized window's title exactly equals the value.
    TitleEquals(String),
    /// Wait until the previously authorized window is no longer available.
    WindowUnavailable(bool),
}

/// Input for the bounded, read-only wait operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WaitInput {
    pub window_id: String,
    pub condition: WaitCondition,
    #[serde(default = "default_wait_ms")]
    pub timeout_ms: u64,
}

const fn default_wait_ms() -> u64 {
    MAX_WAIT_MS
}

/// Successful wait result. A timeout is returned as `DEADLINE_EXCEEDED`, not
/// as `matched: false`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WaitOutput {
    pub window_id: String,
    pub matched: bool,
}

/// Input for capturing an authorized window screenshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CaptureWindowInput {
    pub window_id: Option<String>,
}

/// Output containing base64-encoded PNG screenshot of the authorized window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CaptureWindowOutput {
    pub window_id: String,
    pub image_png_base64: String,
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
        assert_eq!(
            serde_json::to_value(&result).unwrap()["error"]["code"],
            "TARGET_UNAVAILABLE"
        );
    }

    #[test]
    fn public_application_never_serializes_native_launch_metadata() {
        let application = PublicApplication {
            name: "Calculator".into(),
            generic_name: Some("Calculator".into()),
            description: None,
            launch_alias: Some("calculator".into()),
            integration_hints: Some(IntegrationHints {
                apis: vec!["Test API".into()],
                local_storage: vec![],
                cli_tools: vec!["bc".into()],
                dbus_interfaces: vec![],
                recommended_fast_path: Some("Use bc for fast calculations".into()),
            }),
        };
        let value = serde_json::to_value(application).unwrap();
        assert_eq!(value["launch_alias"], "calculator");
        assert_eq!(
            value["integration_hints"]["recommended_fast_path"],
            "Use bc for fast calculations"
        );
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
