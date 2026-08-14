//! Local Deskbot IPC listeners and orchestration boundary.

mod accessibility;
mod application_catalog;
mod audit;
mod config;
mod session;
mod window_inventory;

use deskbot_core::{CatalogDisclosure, Permission, PolicySet};
use deskbot_platform_gnome::DbusShellApi;
use deskbot_protocol::{
    ApplicationCatalogScope, ComponentHealth, ComponentHealthState, ConnectionInfo,
    ControlPermissionRule, ControlStatus, DeskbotError, EnablementResult, ErrorCode, IPC_VERSION,
    InteractInput, InventoryConsentState, IpcRequest, IpcResponse, Plane, ResultEnvelope,
    SessionState, StateInput, WaitCondition, WaitInput, WaitOutput, framing,
};
use gio::prelude::SettingsExt;
use rustix::process::geteuid;
use serde_json::Value;
use session::{GnomeSessionObserver, SessionObserver};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering as AtomicOrdering},
};
use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::{RwLock, Semaphore},
    time::{Duration, timeout},
};
use window_inventory::{InventoryError, WindowInventory};

pub const AGENT_SOCKET_NAME: &str = "deskbot.sock";
pub const CONTROL_SOCKET_NAME: &str = "deskbot-control.sock";

#[derive(Debug, Clone)]
pub struct RuntimePaths {
    pub agent_socket: PathBuf,
    pub control_socket: PathBuf,
}

impl RuntimePaths {
    pub fn from_runtime_dir(runtime_dir: &Path) -> Self {
        Self {
            agent_socket: runtime_dir.join(AGENT_SOCKET_NAME),
            control_socket: runtime_dir.join(CONTROL_SOCKET_NAME),
        }
    }
}

pub async fn serve(paths: RuntimePaths) -> io::Result<()> {
    let legacy_disclosure = application_catalog::disclosure_from_operator_value(
        std::env::var(application_catalog::DISCLOSURE_ENV)
            .ok()
            .as_deref(),
    );
    let loaded = config::load_config(config::config_path().as_deref()).ok();
    let disclosure = loaded
        .as_ref()
        .map_or(CatalogDisclosure::AuthorizedOnly, |config| {
            if config.disclosure_is_explicit {
                config.disclosure
            } else {
                legacy_disclosure
            }
        });
    let disclosure_is_explicit = loaded
        .as_ref()
        .is_some_and(|config| config.disclosure_is_explicit);
    let policy = loaded.map(|config| config.policy);
    let session_observer = Arc::new(GnomeSessionObserver::new());
    let accessibility = Arc::new(accessibility::AccessibilityOrchestrator::new());
    session_observer.on_invalidation(accessibility.session_invalidation_hook());
    serve_with_state(
        paths,
        Arc::new(DaemonState {
            policy: RwLock::new(PolicyState {
                set: policy,
                epoch: 1,
                disclosure,
                disclosure_is_explicit,
            }),
            legacy_disclosure,
            session_observer,
            windows: Arc::new(WindowInventory::production()),
            accessibility,
            audit: Arc::new(audit::AuditLog::production()),
            idempotency: tokio::sync::Mutex::new(IdempotencyCache::default()),
            connections: std::sync::Mutex::new(HashMap::new()),
            wait_permits: Arc::new(Semaphore::new(64)),
            rate_limits: std::sync::Mutex::new(RateLimiter::default()),
            launches: tokio::sync::Mutex::new(HashMap::new()),
            cancellations: std::sync::Mutex::new(HashMap::new()),
            refresh_config: true,
            peer_waits: std::sync::Mutex::new(HashMap::new()),
        }),
    )
    .await
}

struct DaemonState {
    policy: RwLock<PolicyState>,
    legacy_disclosure: CatalogDisclosure,
    session_observer: Arc<dyn SessionObserver>,
    windows: Arc<WindowInventory>,
    accessibility: Arc<accessibility::AccessibilityOrchestrator>,
    audit: Arc<audit::AuditLog>,
    idempotency: tokio::sync::Mutex<IdempotencyCache>,
    connections: std::sync::Mutex<HashMap<String, ConnectionInfo>>,
    wait_permits: Arc<Semaphore>,
    rate_limits: std::sync::Mutex<RateLimiter>,
    launches: tokio::sync::Mutex<HashMap<String, Instant>>,
    cancellations: std::sync::Mutex<HashMap<uuid::Uuid, Arc<AtomicBool>>>,
    refresh_config: bool,
    peer_waits: std::sync::Mutex<HashMap<u32, usize>>,
}

#[derive(Clone)]
struct PolicyState {
    set: Option<PolicySet>,
    epoch: u64,
    disclosure: CatalogDisclosure,
    disclosure_is_explicit: bool,
}

#[derive(Default)]
struct IdempotencyCache {
    entries: HashMap<uuid::Uuid, IdempotencyEntry>,
    order: VecDeque<uuid::Uuid>,
}

struct IdempotencyEntry {
    fingerprint: String,
    result: ResultEnvelope<Value>,
    expires: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RateClass {
    Read,
    SideEffect,
    Launch,
}

#[derive(Default)]
struct RateLimiter {
    buckets: HashMap<(u32, RateClass), TokenBucket>,
}

struct TokenBucket {
    tokens: f64,
    last_refill: Instant,
    last_used: Instant,
}

struct PeerWaitGuard<'a> {
    pid: u32,
    waits: &'a std::sync::Mutex<HashMap<u32, usize>>,
}

impl Drop for PeerWaitGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut waits) = self.waits.lock()
            && let Some(count) = waits.get_mut(&self.pid)
        {
            *count = count.saturating_sub(1);
            if *count == 0 {
                waits.remove(&self.pid);
            }
        }
    }
}

struct ConnectionGuard<'a> {
    id: String,
    registry: &'a std::sync::Mutex<HashMap<String, ConnectionInfo>>,
}

impl Drop for ConnectionGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.remove(&self.id);
        }
    }
}

async fn serve_with_state(paths: RuntimePaths, state: Arc<DaemonState>) -> io::Result<()> {
    validate_runtime_dir(
        paths
            .agent_socket
            .parent()
            .ok_or_else(|| io::Error::other("agent socket has no parent"))?,
    )?;
    let expected_uid = geteuid().as_raw();
    let agent = bind_socket(&paths.agent_socket, expected_uid)?;
    let control = bind_socket(&paths.control_socket, expected_uid)?;
    tokio::try_join!(
        accept_loop(agent, Plane::Agent, expected_uid, state.clone()),
        accept_loop(control, Plane::Control, expected_uid, state)
    )?;
    Ok(())
}

fn validate_runtime_dir(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe XDG runtime directory",
        ));
    }
    Ok(())
}

fn bind_socket(path: &Path, expected_uid: u32) -> io::Result<UnixListener> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("socket has no parent"))?;
    if fs::metadata(parent)?.uid() != expected_uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "runtime directory UID mismatch",
        ));
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if !metadata.file_type().is_socket() || metadata.uid() != expected_uid {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "refusing to replace unsafe socket path",
            ));
        }
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

async fn accept_loop(
    listener: UnixListener,
    plane: Plane,
    expected_uid: u32,
    state: Arc<DaemonState>,
) -> io::Result<()> {
    let permits = Arc::new(Semaphore::new(64));
    loop {
        let (stream, _) = listener.accept().await?;
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            drop(stream);
            continue;
        };
        let state = state.clone();
        tokio::spawn(async move {
            let _permit = permit;
            if let Err(error) = handle_connection(stream, plane, expected_uid, &state).await {
                eprintln!("deskbotd: rejected IPC connection: {error}");
            }
        });
    }
}

async fn handle_connection(
    mut stream: UnixStream,
    plane: Plane,
    expected_uid: u32,
    state: &DaemonState,
) -> io::Result<()> {
    let credentials = stream.peer_cred()?;
    if credentials.uid() != expected_uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "peer UID mismatch",
        ));
    }
    let connection_id = format!("c_{}", uuid::Uuid::new_v4().simple());
    let pid = credentials
        .pid()
        .and_then(|pid| u32::try_from(pid).ok())
        .unwrap_or(0);
    let executable = (pid != 0)
        .then(|| fs::read_link(format!("/proc/{pid}/exe")).ok())
        .flatten()
        .and_then(|path| path.to_str().map(str::to_owned))
        .unwrap_or_else(|| "unavailable".into());
    state
        .connections
        .lock()
        .map_err(|_| io::Error::other("connection registry poisoned"))?
        .insert(
            connection_id.clone(),
            ConnectionInfo {
                id: connection_id.clone(),
                kind: match plane {
                    Plane::Agent => "mcp",
                    Plane::Control => "control",
                }
                .into(),
                pid,
                executable,
                connected_at: now_ms().to_string(),
                reported_client: None,
            },
        );
    let _connection_guard = ConnectionGuard {
        id: connection_id,
        registry: &state.connections,
    };
    for _ in 0..128 {
        let Some(request) = timeout(
            Duration::from_secs(5),
            framing::read_frame::<_, IpcRequest>(&mut stream),
        )
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "IPC frame timeout"))?
        .map_err(io::Error::other)?
        else {
            return Ok(());
        };
        let response = dispatch_for_peer(request, plane, state, Some(pid)).await;
        framing::write_frame(&mut stream, &response)
            .await
            .map_err(io::Error::other)?;
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "IPC request limit exceeded",
    ))
}

async fn dispatch(request: IpcRequest, listener_plane: Plane, state: &DaemonState) -> IpcResponse {
    dispatch_for_peer(request, listener_plane, state, None).await
}

async fn dispatch_for_peer(
    request: IpcRequest,
    listener_plane: Plane,
    state: &DaemonState,
    peer_pid: Option<u32>,
) -> IpcResponse {
    let valid_contract = request.meta.protocol_version == IPC_VERSION
        && request.plane == listener_plane
        && request.meta.deadline_unix_ms > now_ms();
    // Do not cache a prior Unlocked result. Every agent/model-plane request
    // obtains a fresh answer, and any query failure is Unknown/fail-closed.
    let needs_session_state = (request.plane == Plane::Agent
        && request.method.starts_with("deskbot_"))
        || (request.plane == Plane::Control && request.method == "status");
    let session_state = if valid_contract && needs_session_state {
        state.session_observer.refresh_state().await
    } else {
        SessionState::Unknown
    };
    if state.refresh_config {
        refresh_config_from_disk(state).await;
    }
    // Policy and epoch are one atomic authorization snapshot. A request must
    // never authorize with one policy and mint/dispatch under another epoch.
    let policy_state = state.policy.read().await.clone();
    let policy = policy_state.set.clone();
    let request_fingerprint = format!(
        "{}:{}",
        request.method,
        serde_json::to_string(&request.params).unwrap_or_else(|_| "<invalid>".into())
    );
    let cancellation = if request.plane == Plane::Agent && request.method.starts_with("deskbot_") {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut active) = state.cancellations.lock() {
            active.insert(request.meta.request_id, token.clone());
        }
        Some(token)
    } else {
        None
    };
    let result = if request.meta.protocol_version != IPC_VERSION || request.plane != listener_plane
    {
        failure(ErrorCode::InternalError, "unsupported IPC contract", false)
    } else if request.meta.deadline_unix_ms <= now_ms() {
        failure(
            ErrorCode::DeadlineExceeded,
            "request deadline elapsed before dispatch",
            false,
        )
    } else if request.plane == Plane::Agent && request.method == "cancel" {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct CancelInput {
            request_id: uuid::Uuid,
        }
        match serde_json::from_value::<CancelInput>(request.params) {
            Ok(input) => {
                if let Ok(active) = state.cancellations.lock()
                    && let Some(token) = active.get(&input.request_id)
                {
                    token.store(true, AtomicOrdering::Release);
                    state.accessibility.cancel_in_flight_operations();
                }
                ResultEnvelope::success(Value::Null)
            }
            Err(_) => failure(
                ErrorCode::InternalError,
                "invalid cancellation request",
                false,
            ),
        }
    } else if request.plane == Plane::Agent
        && request.method.starts_with("deskbot_")
        && !session_state.permits_model_plane()
    {
        failure(
            ErrorCode::SessionLocked,
            "desktop session is not confirmed unlocked",
            false,
        )
    } else if request.plane == Plane::Agent
        && request.method.starts_with("deskbot_")
        && policy.is_none()
    {
        failure(
            ErrorCode::ConfigInvalid,
            "Deskbot authorization configuration is invalid",
            false,
        )
    } else if request.plane == Plane::Agent
        && peer_pid.is_some()
        && let Some(retry_after_ms) = state.rate_limits.lock().ok().and_then(|mut limiter| {
            limiter.check(
                peer_pid.expect("peer checked"),
                &request.method,
                Instant::now(),
            )
        })
    {
        rate_failure("request rate limit exceeded", retry_after_ms)
    } else if request.plane == Plane::Control && request.method == "status" {
        serde_json::to_value(control_status(session_state).await).map_or_else(
            |_| failure(ErrorCode::InternalError, "status encoding failed", false),
            ResultEnvelope::success,
        )
    } else if request.plane == Plane::Control && request.method == "list_permissions" {
        match policy.as_ref() {
            Some(policy) => encode_success(config::permission_rules(policy), "permissions"),
            None => failure(
                ErrorCode::ConfigInvalid,
                "Deskbot authorization configuration is invalid",
                false,
            ),
        }
    } else if request.plane == Plane::Control && request.method == "save_permissions" {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SavePermissions {
            rules: Vec<ControlPermissionRule>,
        }
        match serde_json::from_value::<SavePermissions>(request.params) {
            Ok(input) => match config::config_path() {
                Some(path) => match config::save_permission_rules(&path, input.rules) {
                    Ok(new_policy) => {
                        let mut policy = state.policy.write().await;
                        let next_epoch = policy.epoch.saturating_add(1);
                        // Cancel in-flight actions before publishing the new
                        // authority set.
                        state.accessibility.observe_policy_epoch(next_epoch);
                        policy.set = Some(new_policy);
                        policy.epoch = next_epoch;
                        ResultEnvelope::success(Value::Null)
                    }
                    Err(error) => failure(
                        ErrorCode::ConfigInvalid,
                        &format!("authorization rules are invalid or could not be saved: {error}"),
                        false,
                    ),
                },
                None => failure(
                    ErrorCode::ConfigInvalid,
                    "configuration directory is unavailable",
                    false,
                ),
            },
            Err(_) => failure(
                ErrorCode::ConfigInvalid,
                "save_permissions requires a valid rules array",
                false,
            ),
        }
    } else if request.plane == Plane::Control && request.method == "get_inventory_consent" {
        if !request.params.is_null()
            && request
                .params
                .as_object()
                .is_none_or(|parameters| !parameters.is_empty())
        {
            failure(
                ErrorCode::ConfigInvalid,
                "get_inventory_consent does not accept arguments",
                false,
            )
        } else {
            encode_success(
                inventory_consent_state(policy_state.disclosure),
                "inventory consent",
            )
        }
    } else if request.plane == Plane::Control && request.method == "set_inventory_consent" {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SetInventoryConsent {
            enabled: bool,
        }
        match serde_json::from_value::<SetInventoryConsent>(request.params) {
            Ok(input) => match config::config_path() {
                Some(path) => match config::save_inventory_consent(&path, input.enabled) {
                    Ok(loaded) => {
                        let mut current = state.policy.write().await;
                        let next_epoch = current.epoch.saturating_add(1);
                        state.accessibility.observe_policy_epoch(next_epoch);
                        current.set = Some(loaded.policy);
                        current.disclosure = loaded.disclosure;
                        current.disclosure_is_explicit = true;
                        current.epoch = next_epoch;
                        encode_success(
                            inventory_consent_state(current.disclosure),
                            "inventory consent",
                        )
                    }
                    Err(_) => failure(
                        ErrorCode::ConfigInvalid,
                        "inventory consent could not be persisted",
                        false,
                    ),
                },
                None => failure(
                    ErrorCode::ConfigInvalid,
                    "configuration directory is unavailable",
                    false,
                ),
            },
            Err(_) => failure(
                ErrorCode::ConfigInvalid,
                "set_inventory_consent requires an enabled boolean",
                false,
            ),
        }
    } else if request.plane == Plane::Control && request.method == "enable_integration" {
        let enabled = DbusShellApi::connect().await.is_ok() && accessibility_enabled();
        encode_success(
            EnablementResult {
                state: if enabled {
                    "already_enabled".into()
                } else {
                    "manual_steps_required".into()
                },
                detail: if enabled {
                    "Daemon, GNOME extension, and accessibility are already enabled".into()
                } else {
                    "Enable the Deskbot user service, GNOME extension, and desktop accessibility"
                        .into()
                },
            },
            "enablement result",
        )
    } else if request.plane == Plane::Control && request.method == "list_connections" {
        match state.connections.lock() {
            Ok(registry) => encode_success(
                registry.values().cloned().collect::<Vec<_>>(),
                "connection registry",
            ),
            Err(_) => failure(
                ErrorCode::InternalError,
                "connection registry is unavailable",
                true,
            ),
        }
    } else if request.plane == Plane::Control && request.method == "list_audit" {
        let limit = request
            .params
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .min(1000) as u16;
        match state.audit.list(limit) {
            Ok(rows) => encode_success(rows, "audit rows"),
            Err(_) => failure(
                ErrorCode::AuditUnavailable,
                "audit log is unavailable",
                false,
            ),
        }
    } else if request.method == "deskbot_list_applications" {
        if !request.params.is_null()
            && request
                .params
                .as_object()
                .is_none_or(|parameters| !parameters.is_empty())
        {
            failure(
                ErrorCode::InternalError,
                "application catalog does not accept scope or filter arguments",
                false,
            )
        } else {
            match application_catalog::list_applications(
                policy.as_ref().expect("policy checked above"),
                policy_state.disclosure,
            ) {
                Ok(output) => serde_json::to_value(output).map_or_else(
                    |_| failure(ErrorCode::InternalError, "catalog encoding failed", false),
                    ResultEnvelope::success,
                ),
                Err(_) => failure(
                    ErrorCode::InternalError,
                    "application catalog is unavailable",
                    false,
                ),
            }
        }
    } else if request.method == "deskbot_list_windows" {
        if !request.params.is_null()
            && request
                .params
                .as_object()
                .is_none_or(|parameters| !parameters.is_empty())
        {
            failure(
                ErrorCode::InternalError,
                "window inventory does not accept filter arguments",
                false,
            )
        } else {
            match state
                .windows
                .list(policy.as_ref().expect("policy checked above"))
                .await
            {
                Ok(output) => serde_json::to_value(output).map_or_else(
                    |_| failure(ErrorCode::InternalError, "window encoding failed", false),
                    ResultEnvelope::success,
                ),
                Err(InventoryError::Platform(_)) => failure(
                    ErrorCode::PlatformUnavailable,
                    "desktop window provider is unavailable",
                    true,
                ),
                Err(InventoryError::AmbiguousPolicy) => failure(
                    ErrorCode::AmbiguousTarget,
                    "authorization policy matches ambiguously",
                    false,
                ),
                Err(InventoryError::TargetUnavailable | InventoryError::FocusDenied) => {
                    failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                }
            }
        }
    } else if request.method == "deskbot_get_state" {
        match serde_json::from_value::<StateInput>(request.params) {
            Ok(input) if (1..=20).contains(&input.max_depth) => {
                match state
                    .windows
                    .resolve(
                        policy.as_ref().expect("policy checked above"),
                        input.window_id.as_deref(),
                    )
                    .await
                {
                    Ok(target) => {
                        let captured_session = state.session_observer.session_epoch();
                        let captured_policy = policy_state.epoch;
                        match state
                            .accessibility
                            .snapshot(target, input.max_depth, captured_session, captured_policy)
                            .await
                        {
                            Ok(output)
                                if state.session_observer.session_epoch() == captured_session
                                    && state.policy.read().await.epoch == captured_policy
                                    && state
                                        .session_observer
                                        .refresh_state()
                                        .await
                                        .permits_model_plane() =>
                            {
                                encode_success(output, "accessibility snapshot")
                            }
                            Ok(_) => failure(
                                ErrorCode::SessionLocked,
                                "desktop session changed during snapshot",
                                false,
                            ),
                            Err(accessibility::AccessibilityError::Ambiguous) => failure(
                                ErrorCode::A11yMappingAmbiguous,
                                "accessibility mapping is ambiguous",
                                false,
                            ),
                            Err(accessibility::AccessibilityError::Unsupported) => failure(
                                ErrorCode::UnsupportedAccessibility,
                                "accessibility mapping is unsupported",
                                false,
                            ),
                            Err(accessibility::AccessibilityError::Unavailable) => failure(
                                ErrorCode::PlatformUnavailable,
                                "accessibility provider is unavailable",
                                true,
                            ),
                        }
                    }
                    Err(InventoryError::TargetUnavailable) => {
                        failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                    }
                    Err(InventoryError::AmbiguousPolicy) => {
                        failure(ErrorCode::AmbiguousTarget, "target is ambiguous", false)
                    }
                    Err(InventoryError::Platform(_)) => failure(
                        ErrorCode::PlatformUnavailable,
                        "desktop window provider is unavailable",
                        true,
                    ),
                    Err(InventoryError::FocusDenied) => {
                        failure(ErrorCode::InternalError, "unexpected focus result", false)
                    }
                }
            }
            _ => failure(ErrorCode::TargetUnavailable, "target is unavailable", false),
        }
    } else if request.method == "deskbot_interact" {
        match serde_json::from_value::<InteractInput>(request.params) {
            Ok(input)
                if match &input.operation {
                    deskbot_protocol::SemanticOperation::SetText { text } => text.len() <= 4096,
                    deskbot_protocol::SemanticOperation::Select { value } => value.len() <= 4096,
                    _ => true,
                } =>
            {
                let operation_name = match &input.operation {
                    deskbot_protocol::SemanticOperation::Invoke => "invoke",
                    deskbot_protocol::SemanticOperation::SetText { .. } => "set_text",
                    deskbot_protocol::SemanticOperation::Clear => "clear",
                    deskbot_protocol::SemanticOperation::Select { .. } => "select",
                };
                let operation_id = input.idempotency_key;
                run_idempotent(state, operation_id, request_fingerprint.clone(), async {
                if request.meta.deadline_unix_ms <= now_ms() {
                    return failure_operation(
                        ErrorCode::DeadlineExceeded,
                        "request deadline elapsed before semantic dispatch",
                        false,
                        operation_id,
                    );
                }
                match state
                    .windows
                    .resolve(
                        policy.as_ref().expect("policy checked above"),
                        Some(&input.window_id),
                    )
                    .await
                {
                    Ok(target) => {
                        let can_act = policy
                            .as_ref()
                            .expect("policy checked above")
                            .rules()
                            .iter()
                            .any(|rule| {
                                rule.alias == target.alias
                                    && rule.permissions.contains(&Permission::Act)
                            });
                        if !can_act {
                            failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                        } else {
                            if state
                                .audit
                                .append(operation_id, Some(&target.alias), operation_name, "intent")
                                .is_err()
                            {
                                failure_operation(
                                    ErrorCode::AuditUnavailable,
                                    "audit intent could not be persisted",
                                    false,
                                    operation_id,
                                )
                            } else {
                                let session_epoch = state.session_observer.session_epoch();
                                let policy_epoch = policy_state.epoch;
                                let result = state
                                    .accessibility
                                    .interact(
                                        &input.window_id,
                                        input.generation,
                                        &input.r#ref,
                                        input.operation,
                                        session_epoch,
                                        policy_epoch,
                                        request_deadline(request.meta.deadline_unix_ms),
                                    )
                                    .await;
                                let outcome = match result {
                                    Ok(()) => "succeeded",
                                    Err(deskbot_atspi::WorkerProcessError::OutcomeUnknown) => {
                                        "outcome_unknown"
                                    }
                                    Err(_) => "failed",
                                };
                                if state
                                    .audit
                                    .append(
                                        operation_id,
                                        Some(&target.alias),
                                        operation_name,
                                        outcome,
                                    )
                                    .is_err()
                                {
                                    failure_operation(
                                        ErrorCode::AuditUnavailable,
                                        "audit outcome could not be persisted",
                                        false,
                                        operation_id,
                                    )
                                } else {
                                    match result {
                                        Ok(()) => encode_success(
                                            serde_json::json!({ "operation_id": operation_id }),
                                            "interaction result",
                                        ),
                                        Err(deskbot_atspi::WorkerProcessError::CancelledBeforeDispatch) => {
                                            if !state.session_observer.refresh_state().await.permits_model_plane() {
                                                failure_operation(ErrorCode::SessionLocked, "desktop session changed before dispatch", false, operation_id)
                                            } else if state.policy.read().await.epoch != policy_epoch {
                                                failure_operation(ErrorCode::TargetUnavailable, "target is unavailable", false, operation_id)
                                            } else {
                                                failure_operation(ErrorCode::StaleSnapshot, "snapshot reference is stale", false, operation_id)
                                            }
                                        },
                                        Err(deskbot_atspi::WorkerProcessError::DeadlineBeforeDispatch) => failure_operation(ErrorCode::DeadlineExceeded, "action deadline elapsed before dispatch", true, operation_id),
                                        Err(deskbot_atspi::WorkerProcessError::OutcomeUnknown) => failure_operation(ErrorCode::OutcomeUnknown, "action outcome is unknown", false, operation_id),
                                        Err(deskbot_atspi::WorkerProcessError::CircuitOpen) => failure_operation(ErrorCode::CircuitOpen, "application accessibility circuit is open", true, operation_id),
                                        Err(deskbot_atspi::WorkerProcessError::Rejected | deskbot_atspi::WorkerProcessError::Malformed) => failure_operation(ErrorCode::UnsupportedAction, "semantic action was rejected", false, operation_id),
                                        Err(deskbot_atspi::WorkerProcessError::WorkerFailed) => failure_operation(ErrorCode::InternalError, "semantic worker failed", true, operation_id),
                                    }
                                }
                            }
                        }
                    }
                    Err(InventoryError::TargetUnavailable) => {
                        failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                    }
                    Err(InventoryError::AmbiguousPolicy) => {
                        failure(ErrorCode::AmbiguousTarget, "target is ambiguous", false)
                    }
                    Err(InventoryError::Platform(_)) => failure(
                        ErrorCode::PlatformUnavailable,
                        "desktop window provider is unavailable",
                        true,
                    ),
                    Err(InventoryError::FocusDenied) => {
                        failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                    }
                }
                }).await
            }
            Ok(_) | Err(_) => failure(
                ErrorCode::StaleSnapshot,
                "interaction input is invalid",
                false,
            ),
        }
    } else if request.method == "deskbot_focus_app" {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct FocusInput {
            window_id: Option<String>,
            alias: Option<String>,
            idempotency_key: uuid::Uuid,
        }
        match serde_json::from_value::<FocusInput>(request.params) {
            Ok(input) if input.window_id.is_some() != input.alias.is_some() => {
                let operation_id = input.idempotency_key;
                run_idempotent(state, operation_id, request_fingerprint.clone(), async {
                    if request.meta.deadline_unix_ms <= now_ms() {
                        return failure_operation(
                            ErrorCode::DeadlineExceeded,
                            "request deadline elapsed before focus",
                            false,
                            operation_id,
                        );
                    }
                    if !state
                        .session_observer
                        .refresh_state()
                        .await
                        .permits_model_plane()
                    {
                        failure_operation(
                            ErrorCode::SessionLocked,
                            "desktop session changed before focus",
                            false,
                            operation_id,
                        )
                    } else if state.policy.read().await.epoch != policy_state.epoch {
                        failure_operation(
                            ErrorCode::TargetUnavailable,
                            "target is unavailable",
                            false,
                            operation_id,
                        )
                    } else if state
                        .audit
                        .append(operation_id, input.alias.as_deref(), "focus", "intent")
                        .is_err()
                    {
                        failure_operation(
                            ErrorCode::AuditUnavailable,
                            "audit intent could not be persisted",
                            false,
                            operation_id,
                        )
                    } else {
                        let result = match state
                            .windows
                            .activate(
                                policy.as_ref().expect("policy checked above"),
                                input.window_id.as_deref(),
                                input.alias.as_deref(),
                            )
                            .await
                        {
                            Ok(window_id) => encode_success(
                                serde_json::json!({ "window_id": window_id }),
                                "focus result",
                            ),
                            Err(InventoryError::TargetUnavailable) => failure(
                                ErrorCode::TargetUnavailable,
                                "target is unavailable",
                                false,
                            ),
                            Err(InventoryError::FocusDenied) => failure(
                                ErrorCode::FocusDenied,
                                "window focus was not confirmed",
                                false,
                            ),
                            Err(InventoryError::AmbiguousPolicy) => {
                                failure(ErrorCode::AmbiguousTarget, "target is ambiguous", false)
                            }
                            Err(InventoryError::Platform(_)) => failure(
                                ErrorCode::PlatformUnavailable,
                                "desktop window provider is unavailable",
                                true,
                            ),
                        };
                        let outcome = if result.ok { "succeeded" } else { "failed" };
                        if state
                            .audit
                            .append(operation_id, input.alias.as_deref(), "focus", outcome)
                            .is_err()
                        {
                            failure_operation(
                                ErrorCode::AuditUnavailable,
                                "audit outcome could not be persisted",
                                false,
                                operation_id,
                            )
                        } else {
                            result
                        }
                    }
                })
                .await
            }
            _ => failure(ErrorCode::TargetUnavailable, "target is unavailable", false),
        }
    } else if request.method == "deskbot_launch_app" {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct LaunchInput {
            alias: String,
            idempotency_key: uuid::Uuid,
        }
        match serde_json::from_value::<LaunchInput>(request.params) {
            Ok(input) => {
                let operation_id = input.idempotency_key;
                run_idempotent(state, operation_id, request_fingerprint.clone(), async {
                    if request.meta.deadline_unix_ms <= now_ms() {
                        return failure_operation(
                            ErrorCode::DeadlineExceeded,
                            "request deadline elapsed before launch",
                            false,
                            operation_id,
                        );
                    }
                    if !state
                        .session_observer
                        .refresh_state()
                        .await
                        .permits_model_plane()
                    {
                        failure_operation(
                            ErrorCode::SessionLocked,
                            "desktop session changed before launch",
                            false,
                            operation_id,
                        )
                    } else if state.policy.read().await.epoch != policy_state.epoch {
                        failure_operation(
                            ErrorCode::TargetUnavailable,
                            "target is unavailable",
                            false,
                            operation_id,
                        )
                    } else if state
                        .audit
                        .append(operation_id, Some(&input.alias), "launch", "intent")
                        .is_err()
                    {
                        failure_operation(
                            ErrorCode::AuditUnavailable,
                            "audit intent could not be persisted",
                            false,
                            operation_id,
                        )
                    } else {
                        let mut launches = state.launches.lock().await;
                        launches.retain(|_, accepted| {
                            Instant::now().saturating_duration_since(*accepted)
                                < Duration::from_secs(10)
                        });
                        let result = if launches.contains_key(&input.alias) {
                            encode_success(
                                serde_json::json!({ "accepted": true, "coalesced": true }),
                                "launch result",
                            )
                        } else {
                            match application_catalog::launch_alias(
                                policy.as_ref().expect("policy checked above"),
                                &input.alias,
                            ) {
                                Ok(()) => {
                                    launches.insert(input.alias.clone(), Instant::now());
                                    encode_success(
                                        serde_json::json!({ "accepted": true, "coalesced": false }),
                                        "launch result",
                                    )
                                }
                                Err(_) => failure(
                                    ErrorCode::TargetUnavailable,
                                    "target is unavailable",
                                    false,
                                ),
                            }
                        };
                        let outcome = if result.ok { "succeeded" } else { "failed" };
                        if state
                            .audit
                            .append(operation_id, Some(&input.alias), "launch", outcome)
                            .is_err()
                        {
                            failure_operation(
                                ErrorCode::AuditUnavailable,
                                "audit outcome could not be persisted",
                                false,
                                operation_id,
                            )
                        } else {
                            result
                        }
                    }
                })
                .await
            }
            Err(_) => failure(ErrorCode::TargetUnavailable, "target is unavailable", false),
        }
    } else if request.method == "deskbot_wait" {
        match serde_json::from_value::<WaitInput>(request.params) {
            Ok(input)
                if !input.window_id.is_empty()
                    && input.timeout_ms > 0
                    && input.timeout_ms <= deskbot_protocol::MAX_WAIT_MS
                    && !matches!(&input.condition, WaitCondition::TitleEquals(title) if title.is_empty() || title.len() > 4096) =>
            {
                match state.wait_permits.clone().try_acquire_owned() {
                    Ok(_permit) => {
                        let peer_guard = match peer_pid {
                            Some(pid) => acquire_peer_wait(&state.peer_waits, pid),
                            None => None,
                        };
                        if peer_pid.is_some() && peer_guard.is_none() {
                            rate_failure("too many concurrent waits for this connector", 250)
                        } else {
                            let result = wait_for_condition(
                                state,
                                policy.as_ref().expect("policy checked above"),
                                policy_state.epoch,
                                input,
                                request.meta.deadline_unix_ms,
                                cancellation.as_deref(),
                            )
                            .await;
                            drop(peer_guard);
                            result
                        }
                    }
                    Err(_) => rate_failure("too many concurrent waits", 250),
                }
            }
            _ => failure(ErrorCode::TargetUnavailable, "wait input is invalid", false),
        }
    } else if request.method == "deskbot_capture_window" {
        match serde_json::from_value::<deskbot_protocol::CaptureWindowInput>(request.params) {
            Ok(input) => {
                let captured_session = state.session_observer.session_epoch();
                let captured_policy = policy_state.epoch;
                match state
                    .windows
                    .capture(
                        policy.as_ref().expect("policy checked above"),
                        input.window_id.as_deref(),
                    )
                    .await
                {
                    Ok((window_id, image_png_base64))
                        if state.session_observer.session_epoch() == captured_session
                            && state.policy.read().await.epoch == captured_policy
                            && state
                                .session_observer
                                .refresh_state()
                                .await
                                .permits_model_plane() =>
                    {
                        encode_success(
                            deskbot_protocol::CaptureWindowOutput {
                                window_id,
                                image_png_base64,
                            },
                            "window capture",
                        )
                    }
                    Ok(_) => failure(
                        ErrorCode::SessionLocked,
                        "desktop session changed during capture",
                        false,
                    ),
                    Err(InventoryError::TargetUnavailable) => {
                        failure(ErrorCode::TargetUnavailable, "target is unavailable", false)
                    }
                    Err(InventoryError::AmbiguousPolicy) => {
                        failure(ErrorCode::AmbiguousTarget, "target is ambiguous", false)
                    }
                    Err(InventoryError::Platform(_)) => failure(
                        ErrorCode::PlatformUnavailable,
                        "desktop window provider is unavailable",
                        true,
                    ),
                    Err(InventoryError::FocusDenied) => {
                        failure(ErrorCode::InternalError, "unexpected capture result", false)
                    }
                }
            }
            Err(_) => failure(
                ErrorCode::TargetUnavailable,
                "capture input is invalid",
                false,
            ),
        }
    } else {
        // The orchestration components replace this fail-closed default.
        failure(
            ErrorCode::PlatformUnavailable,
            "desktop platform is not ready",
            true,
        )
    };
    if cancellation.is_some()
        && let Ok(mut active) = state.cancellations.lock()
    {
        active.remove(&request.meta.request_id);
    }
    IpcResponse {
        request_id: request.meta.request_id,
        result,
    }
}

fn acquire_peer_wait(
    waits: &std::sync::Mutex<HashMap<u32, usize>>,
    pid: u32,
) -> Option<PeerWaitGuard<'_>> {
    let mut counts = waits.lock().ok()?;
    let count = counts.entry(pid).or_default();
    if *count >= 16 {
        return None;
    }
    *count += 1;
    drop(counts);
    Some(PeerWaitGuard { pid, waits })
}

impl RateLimiter {
    fn check(&mut self, peer_pid: u32, method: &str, now: Instant) -> Option<u64> {
        let (class, refill_per_second, capacity) = match method {
            "deskbot_interact" | "deskbot_focus_app" => (RateClass::SideEffect, 5.0, 10.0),
            "deskbot_launch_app" => (RateClass::Launch, 2.0 / 60.0, 2.0),
            _ => (RateClass::Read, 20.0, 40.0),
        };
        if self.buckets.len() >= 1_024 && !self.buckets.contains_key(&(peer_pid, class)) {
            let idle_cutoff = now.checked_sub(Duration::from_secs(10 * 60));
            self.buckets
                .retain(|_, bucket| idle_cutoff.is_none_or(|cutoff| bucket.last_used >= cutoff));
            if self.buckets.len() >= 1_024 {
                return Some(1_000);
            }
        }
        let bucket = self
            .buckets
            .entry((peer_pid, class))
            .or_insert(TokenBucket {
                tokens: capacity,
                last_refill: now,
                last_used: now,
            });
        let elapsed = now
            .saturating_duration_since(bucket.last_refill)
            .as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * refill_per_second).min(capacity);
        bucket.last_refill = now;
        bucket.last_used = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            None
        } else {
            let seconds = (1.0 - bucket.tokens) / refill_per_second;
            Some((seconds * 1_000.0).ceil().max(1.0) as u64)
        }
    }
}

async fn wait_for_condition(
    state: &DaemonState,
    policy: &PolicySet,
    policy_epoch: u64,
    input: WaitInput,
    request_deadline_unix_ms: u64,
    cancellation: Option<&AtomicBool>,
) -> ResultEnvelope<Value> {
    let condition_deadline = now_ms().saturating_add(input.timeout_ms);
    let deadline = condition_deadline.min(request_deadline_unix_ms);
    loop {
        if now_ms() >= deadline {
            return failure(
                ErrorCode::DeadlineExceeded,
                "wait condition was not met before the deadline",
                false,
            );
        }
        if cancellation.is_some_and(|token| token.load(AtomicOrdering::Acquire)) {
            return failure(ErrorCode::DeadlineExceeded, "wait was cancelled", false);
        }
        if !state
            .session_observer
            .refresh_state()
            .await
            .permits_model_plane()
        {
            return failure(
                ErrorCode::SessionLocked,
                "desktop session changed during wait",
                false,
            );
        }
        if state.policy.read().await.epoch != policy_epoch {
            return failure(ErrorCode::TargetUnavailable, "target is unavailable", false);
        }
        match state.windows.list(policy).await {
            Ok(output) => {
                let window = output
                    .windows
                    .iter()
                    .find(|window| window.window_id == input.window_id);
                let matched = match (&input.condition, window) {
                    (WaitCondition::Focused(expected), Some(window)) => window.focused == *expected,
                    (WaitCondition::Minimized(expected), Some(window)) => {
                        window.minimized == Some(*expected)
                    }
                    (WaitCondition::TitleEquals(expected), Some(window)) => {
                        window.title.as_deref() == Some(expected.as_str())
                    }
                    (WaitCondition::WindowUnavailable(expected), window) => {
                        window.is_none() == *expected
                    }
                    _ => false,
                };
                if matched {
                    return encode_success(
                        WaitOutput {
                            window_id: input.window_id,
                            matched: true,
                        },
                        "wait result",
                    );
                }
            }
            Err(InventoryError::Platform(_)) => {
                return failure(
                    ErrorCode::PlatformUnavailable,
                    "desktop window provider is unavailable",
                    true,
                );
            }
            Err(InventoryError::AmbiguousPolicy) => {
                return failure(
                    ErrorCode::AmbiguousTarget,
                    "authorization policy matches ambiguously",
                    false,
                );
            }
            Err(InventoryError::TargetUnavailable | InventoryError::FocusDenied) => {
                return failure(ErrorCode::TargetUnavailable, "target is unavailable", false);
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn refresh_config_from_disk(state: &DaemonState) {
    let loaded = config::load_config(config::config_path().as_deref()).ok();
    let next = loaded.map(|config| {
        let disclosure = if config.disclosure_is_explicit {
            config.disclosure
        } else {
            state.legacy_disclosure
        };
        (config.policy, disclosure, config.disclosure_is_explicit)
    });
    let mut current = state.policy.write().await;
    let changed = match &next {
        Some((policy, disclosure, explicit)) => {
            current.set.as_ref() != Some(policy)
                || current.disclosure != *disclosure
                || current.disclosure_is_explicit != *explicit
        }
        None => current.set.is_some(),
    };
    if changed {
        let next_epoch = current.epoch.saturating_add(1);
        state.accessibility.observe_policy_epoch(next_epoch);
        if let Some((policy, disclosure, explicit)) = next {
            current.set = Some(policy);
            current.disclosure = disclosure;
            current.disclosure_is_explicit = explicit;
        } else {
            current.set = None;
            current.disclosure = CatalogDisclosure::AuthorizedOnly;
            current.disclosure_is_explicit = false;
        }
        current.epoch = next_epoch;
    }
}

fn inventory_consent_state(disclosure: CatalogDisclosure) -> InventoryConsentState {
    InventoryConsentState {
        enabled: disclosure == CatalogDisclosure::InstalledInventory,
        scope: match disclosure {
            CatalogDisclosure::AuthorizedOnly => ApplicationCatalogScope::AuthorizedOnly,
            CatalogDisclosure::InstalledInventory => ApplicationCatalogScope::InstalledInventory,
        },
    }
}

fn encode_success<T: serde::Serialize>(value: T, label: &str) -> ResultEnvelope<Value> {
    serde_json::to_value(value).map_or_else(
        |_| {
            failure(
                ErrorCode::InternalError,
                &format!("{label} encoding failed"),
                false,
            )
        },
        ResultEnvelope::success,
    )
}

async fn run_idempotent<F>(
    state: &DaemonState,
    key: uuid::Uuid,
    fingerprint: String,
    operation: F,
) -> ResultEnvelope<Value>
where
    F: std::future::Future<Output = ResultEnvelope<Value>>,
{
    // Holding the async mutex across the operation deliberately coalesces
    // concurrent retries. Side effects are infrequent and independently
    // bounded by their request deadline.
    let mut cache = state.idempotency.lock().await;
    cache.prune();
    if let Some(entry) = cache.entries.get(&key) {
        return if entry.fingerprint == fingerprint {
            entry.result.clone()
        } else {
            failure_operation(
                ErrorCode::InternalError,
                "idempotency key was reused for a different request",
                false,
                key,
            )
        };
    }
    let result = operation.await;
    cache.insert(key, fingerprint, result.clone());
    result
}

impl IdempotencyCache {
    fn prune(&mut self) {
        let now = Instant::now();
        self.entries.retain(|_, entry| entry.expires > now);
        self.order.retain(|key| self.entries.contains_key(key));
    }

    fn insert(&mut self, key: uuid::Uuid, fingerprint: String, result: ResultEnvelope<Value>) {
        const CAPACITY: usize = 1_024;
        while self.entries.len() >= CAPACITY {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key);
        self.entries.insert(
            key,
            IdempotencyEntry {
                fingerprint,
                result,
                expires: Instant::now() + Duration::from_secs(10 * 60),
            },
        );
    }
}

fn request_deadline(deadline_unix_ms: u64) -> Instant {
    let remaining = deadline_unix_ms.saturating_sub(now_ms());
    Instant::now() + Duration::from_millis(remaining)
}

async fn control_status(session_state: SessionState) -> ControlStatus {
    let extension = if DbusShellApi::connect().await.is_ok() {
        health(ComponentHealthState::Ready, "GNOME extension is connected")
    } else {
        health(
            ComponentHealthState::Unavailable,
            "GNOME extension is not connected",
        )
    };
    let accessibility = if accessibility_enabled() {
        health(
            ComponentHealthState::Ready,
            "Desktop accessibility is enabled",
        )
    } else {
        health(
            ComponentHealthState::Disabled,
            "Desktop accessibility is disabled",
        )
    };
    let session = match session_state {
        SessionState::Unlocked => health(
            ComponentHealthState::Ready,
            "Desktop session is confirmed unlocked",
        ),
        SessionState::Locked => health(
            ComponentHealthState::Disabled,
            "Desktop session is locked; model access is closed",
        ),
        SessionState::Transitioning => health(
            ComponentHealthState::Degraded,
            "Desktop session is changing; model access is closed",
        ),
        SessionState::Unknown => health(
            ComponentHealthState::Unavailable,
            "Desktop session state cannot be confirmed; model access is closed",
        ),
    };
    ControlStatus {
        daemon: health(ComponentHealthState::Ready, "Control socket is responding"),
        extension,
        accessibility,
        session,
        mcp: health(
            ComponentHealthState::Ready,
            "Local MCP agent socket is accepting connections",
        ),
        platform: "Ubuntu 26.04 / GNOME 50 / Wayland".into(),
    }
}

fn accessibility_enabled() -> bool {
    let Some(source) = gio::SettingsSchemaSource::default() else {
        return false;
    };
    let Some(schema) = source.lookup("org.gnome.desktop.interface", true) else {
        return false;
    };
    gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None)
        .boolean("toolkit-accessibility")
}

fn health(state: ComponentHealthState, detail: &str) -> ComponentHealth {
    ComponentHealth {
        state,
        detail: detail.into(),
    }
}

fn failure(code: ErrorCode, message: &str, retryable: bool) -> ResultEnvelope<Value> {
    ResultEnvelope::failure(DeskbotError {
        code,
        message: message.into(),
        retryable,
        retry_after_ms: None,
        operation_id: None,
    })
}

fn rate_failure(message: &str, retry_after_ms: u64) -> ResultEnvelope<Value> {
    ResultEnvelope::failure(DeskbotError {
        code: ErrorCode::RateLimited,
        message: message.into(),
        retryable: true,
        retry_after_ms: Some(retry_after_ms),
        operation_id: None,
    })
}

fn failure_operation(
    code: ErrorCode,
    message: &str,
    retryable: bool,
    operation_id: uuid::Uuid,
) -> ResultEnvelope<Value> {
    ResultEnvelope::failure(DeskbotError {
        code,
        message: message.into(),
        retryable,
        retry_after_ms: None,
        operation_id: Some(operation_id),
    })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskbot_protocol::{IpcRequest, RequestMeta};
    use session::test_support::SequenceObserver;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::AsyncWriteExt;
    use uuid::Uuid;

    fn state(disclosure: CatalogDisclosure, session_state: SessionState) -> DaemonState {
        DaemonState {
            policy: RwLock::new(PolicyState {
                set: Some(PolicySet::new(Vec::new()).unwrap()),
                epoch: 1,
                disclosure,
                disclosure_is_explicit: true,
            }),
            legacy_disclosure: CatalogDisclosure::AuthorizedOnly,
            session_observer: Arc::new(SequenceObserver::new([session_state])),
            windows: Arc::new(WindowInventory::production()),
            accessibility: Arc::new(accessibility::AccessibilityOrchestrator::new()),
            audit: Arc::new(audit::AuditLog::production()),
            idempotency: tokio::sync::Mutex::new(IdempotencyCache::default()),
            connections: std::sync::Mutex::new(HashMap::new()),
            wait_permits: Arc::new(Semaphore::new(64)),
            rate_limits: std::sync::Mutex::new(RateLimiter::default()),
            launches: tokio::sync::Mutex::new(HashMap::new()),
            cancellations: std::sync::Mutex::new(HashMap::new()),
            refresh_config: false,
            peer_waits: std::sync::Mutex::new(HashMap::new()),
        }
    }

    fn state_sequence(
        disclosure: CatalogDisclosure,
        session_states: impl IntoIterator<Item = SessionState>,
    ) -> DaemonState {
        DaemonState {
            policy: RwLock::new(PolicyState {
                set: Some(PolicySet::new(Vec::new()).unwrap()),
                epoch: 1,
                disclosure,
                disclosure_is_explicit: true,
            }),
            legacy_disclosure: CatalogDisclosure::AuthorizedOnly,
            session_observer: Arc::new(SequenceObserver::new(session_states)),
            windows: Arc::new(WindowInventory::production()),
            accessibility: Arc::new(accessibility::AccessibilityOrchestrator::new()),
            audit: Arc::new(audit::AuditLog::production()),
            idempotency: tokio::sync::Mutex::new(IdempotencyCache::default()),
            connections: std::sync::Mutex::new(HashMap::new()),
            wait_permits: Arc::new(Semaphore::new(64)),
            rate_limits: std::sync::Mutex::new(RateLimiter::default()),
            launches: tokio::sync::Mutex::new(HashMap::new()),
            cancellations: std::sync::Mutex::new(HashMap::new()),
            refresh_config: false,
            peer_waits: std::sync::Mutex::new(HashMap::new()),
        }
    }

    fn catalog_request() -> IpcRequest {
        IpcRequest {
            meta: RequestMeta {
                request_id: Uuid::new_v4(),
                protocol_version: IPC_VERSION,
                deadline_unix_ms: u64::MAX,
            },
            plane: Plane::Agent,
            method: "deskbot_list_applications".into(),
            params: serde_json::json!({}),
        }
    }

    #[tokio::test]
    async fn wrong_plane_is_rejected() {
        let request_id = Uuid::new_v4();
        let response = dispatch(
            IpcRequest {
                meta: RequestMeta {
                    request_id,
                    protocol_version: IPC_VERSION,
                    deadline_unix_ms: u64::MAX,
                },
                plane: Plane::Control,
                method: "status".into(),
                params: Value::Null,
            },
            Plane::Agent,
            &state(CatalogDisclosure::AuthorizedOnly, SessionState::Unlocked),
        )
        .await;
        assert_eq!(response.request_id, request_id);
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::InternalError
        );
    }

    #[tokio::test]
    async fn control_status_remains_available_when_model_plane_is_closed() {
        let request_id = Uuid::new_v4();
        let response = dispatch(
            IpcRequest {
                meta: RequestMeta {
                    request_id,
                    protocol_version: IPC_VERSION,
                    deadline_unix_ms: u64::MAX,
                },
                plane: Plane::Control,
                method: "status".into(),
                params: Value::Null,
            },
            Plane::Control,
            &state(CatalogDisclosure::AuthorizedOnly, SessionState::Unknown),
        )
        .await;
        assert!(response.result.ok);
        let status: ControlStatus = serde_json::from_value(response.result.data.unwrap()).unwrap();
        assert_eq!(status.daemon.state, ComponentHealthState::Ready);
        assert_eq!(status.mcp.state, ComponentHealthState::Ready);
        assert_eq!(status.session.state, ComponentHealthState::Unavailable);
    }

    #[tokio::test]
    async fn catalog_scope_cannot_be_selected_by_ipc_arguments() {
        let request_id = Uuid::new_v4();
        let response = dispatch(
            IpcRequest {
                meta: RequestMeta {
                    request_id,
                    protocol_version: IPC_VERSION,
                    deadline_unix_ms: u64::MAX,
                },
                plane: Plane::Agent,
                method: "deskbot_list_applications".into(),
                params: serde_json::json!({"scope": "installed_inventory"}),
            },
            Plane::Agent,
            &state(
                CatalogDisclosure::InstalledInventory,
                SessionState::Unlocked,
            ),
        )
        .await;
        assert_eq!(response.request_id, request_id);
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::InternalError
        );
    }

    #[tokio::test]
    async fn application_catalog_fails_closed_until_session_is_confirmed_unlocked() {
        let unknown = state(CatalogDisclosure::InstalledInventory, SessionState::Unknown);
        let response = dispatch(
            IpcRequest {
                meta: RequestMeta {
                    request_id: Uuid::new_v4(),
                    protocol_version: IPC_VERSION,
                    deadline_unix_ms: u64::MAX,
                },
                plane: Plane::Agent,
                method: "deskbot_list_applications".into(),
                params: serde_json::json!({}),
            },
            Plane::Agent,
            &unknown,
        )
        .await;
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::SessionLocked
        );
    }

    #[tokio::test]
    async fn locked_session_fails_closed() {
        let locked = state(CatalogDisclosure::InstalledInventory, SessionState::Locked);
        let response = dispatch(catalog_request(), Plane::Agent, &locked).await;
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::SessionLocked
        );
    }

    #[tokio::test]
    async fn provider_loss_revokes_a_previously_confirmed_unlocked_state() {
        let observed = state_sequence(
            CatalogDisclosure::InstalledInventory,
            [SessionState::Unlocked, SessionState::Unknown],
        );

        let first = dispatch(catalog_request(), Plane::Agent, &observed).await;
        assert!(first.result.ok, "confirmed unlocked request must proceed");

        let after_loss = dispatch(catalog_request(), Plane::Agent, &observed).await;
        assert_eq!(
            after_loss.result.error.unwrap().code,
            ErrorCode::SessionLocked,
            "provider loss must not reuse the prior unlocked answer"
        );
    }

    #[tokio::test]
    async fn unlocked_inventory_dispatches_the_real_gio_provider() {
        let response = dispatch(
            IpcRequest {
                meta: RequestMeta {
                    request_id: Uuid::new_v4(),
                    protocol_version: IPC_VERSION,
                    deadline_unix_ms: u64::MAX,
                },
                plane: Plane::Agent,
                method: "deskbot_list_applications".into(),
                params: serde_json::json!({}),
            },
            Plane::Agent,
            &state(
                CatalogDisclosure::InstalledInventory,
                SessionState::Unlocked,
            ),
        )
        .await;
        assert!(response.result.ok, "GIO catalog dispatch failed");
        let data = response.result.data.unwrap();
        assert_eq!(data["scope"], "installed_inventory");
        assert!(data["applications"].is_array());
        for application in data["applications"].as_array().unwrap() {
            let object = application.as_object().unwrap();
            assert!(object.keys().all(|key| matches!(
                key.as_str(),
                "name" | "generic_name" | "description" | "launch_alias" | "integration_hints"
            )));
            for forbidden in ["desktop_id", "executable", "command", "argv", "environment"] {
                assert!(
                    !object.contains_key(forbidden),
                    "catalog leaked {forbidden}"
                );
            }
        }
    }

    #[test]
    fn token_buckets_enforce_documented_bursts_independently() {
        // Test ID: DB-PERF-001.
        let now = Instant::now();
        let mut limiter = RateLimiter::default();
        for _ in 0..40 {
            assert_eq!(limiter.check(42, "deskbot_list_windows", now), None);
        }
        assert!(limiter.check(42, "deskbot_list_windows", now).is_some());
        for _ in 0..10 {
            assert_eq!(limiter.check(42, "deskbot_interact", now), None);
        }
        assert!(limiter.check(42, "deskbot_interact", now).is_some());
        assert_eq!(limiter.check(42, "deskbot_launch_app", now), None);
        assert_eq!(limiter.check(42, "deskbot_launch_app", now), None);
        assert!(limiter.check(42, "deskbot_launch_app", now).is_some());
        assert_eq!(limiter.check(43, "deskbot_launch_app", now), None);
    }

    #[tokio::test]
    async fn malformed_and_partial_ipc_frames_are_rejected() {
        // Test IDs: DB-IPC-010, DB-IPC-020.
        for bytes in [[0_u8, 0, 0, 1, b'{'].as_slice(), [0_u8, 0].as_slice()] {
            let (mut client, server) = UnixStream::pair().unwrap();
            let daemon = Arc::new(state(
                CatalogDisclosure::AuthorizedOnly,
                SessionState::Unlocked,
            ));
            let task = tokio::spawn(async move {
                handle_connection(server, Plane::Agent, geteuid().as_raw(), &daemon).await
            });
            client.write_all(bytes).await.unwrap();
            client.shutdown().await.unwrap();
            assert!(task.await.unwrap().is_err());
        }
    }

    #[tokio::test]
    async fn idempotency_replays_result_without_repeating_operation() {
        let daemon = state(CatalogDisclosure::AuthorizedOnly, SessionState::Unlocked);
        let key = Uuid::new_v4();
        let calls = Arc::new(AtomicUsize::new(0));
        let first_calls = calls.clone();
        let first = run_idempotent(&daemon, key, "same".into(), async move {
            first_calls.fetch_add(1, Ordering::SeqCst);
            ResultEnvelope::success(serde_json::json!({"accepted": true}))
        })
        .await;
        let second_calls = calls.clone();
        let second = run_idempotent(&daemon, key, "same".into(), async move {
            second_calls.fetch_add(1, Ordering::SeqCst);
            ResultEnvelope::success(serde_json::json!({"accepted": false}))
        })
        .await;

        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(first, second);
    }

    #[tokio::test]
    async fn idempotency_key_reuse_with_other_request_is_rejected() {
        let daemon = state(CatalogDisclosure::AuthorizedOnly, SessionState::Unlocked);
        let key = Uuid::new_v4();
        let _ = run_idempotent(&daemon, key, "first".into(), async {
            ResultEnvelope::success(Value::Null)
        })
        .await;
        let result = run_idempotent(&daemon, key, "different".into(), async {
            ResultEnvelope::success(Value::Null)
        })
        .await;

        assert_eq!(result.error.unwrap().code, ErrorCode::InternalError);
    }

    #[test]
    fn existing_regular_file_is_never_replaced() {
        let directory = std::env::temp_dir().join(format!("deskbot-test-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        let socket = directory.join(AGENT_SOCKET_NAME);
        fs::write(&socket, b"sentinel").unwrap();
        assert_eq!(
            bind_socket(&socket, geteuid().as_raw()).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&socket).unwrap(), b"sentinel");
        fs::remove_file(socket).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn peer_wait_limit_is_sixteen_and_releases_capacity() {
        // Test ID: DB-WAIT-001.
        let waits = std::sync::Mutex::new(HashMap::new());
        let mut guards = Vec::new();
        for _ in 0..16 {
            guards.push(acquire_peer_wait(&waits, 4242).expect("first sixteen waits"));
        }
        assert!(acquire_peer_wait(&waits, 4242).is_none());
        assert!(acquire_peer_wait(&waits, 4243).is_some());
        guards.pop();
        assert!(acquire_peer_wait(&waits, 4242).is_some());
    }

    #[tokio::test]
    async fn cancelled_wait_stops_before_window_provider_access() {
        // Test ID: DB-WAIT-001.
        let daemon = state(CatalogDisclosure::AuthorizedOnly, SessionState::Unlocked);
        let policy = PolicySet::new(Vec::new()).unwrap();
        let cancelled = AtomicBool::new(true);
        let result = wait_for_condition(
            &daemon,
            &policy,
            1,
            WaitInput {
                window_id: "opaque-never-resolved".into(),
                condition: WaitCondition::Focused(true),
                timeout_ms: 30_000,
            },
            u64::MAX,
            Some(&cancelled),
        )
        .await;
        assert_eq!(result.error.unwrap().code, ErrorCode::DeadlineExceeded);
    }

    #[tokio::test]
    async fn socket_is_mode_0600_and_wrong_uid_peer_is_rejected() {
        // Test IDs: DB-IPC-001, DB-SEC-001.
        let directory = std::env::temp_dir().join(format!("deskbot-test-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        let socket = directory.join(AGENT_SOCKET_NAME);
        let listener = bind_socket(&socket, geteuid().as_raw()).unwrap();
        assert_eq!(
            fs::metadata(&socket).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let client = UnixStream::connect(&socket).await.unwrap();
        let (server, _) = listener.accept().await.unwrap();
        let daemon = state(CatalogDisclosure::AuthorizedOnly, SessionState::Unlocked);
        let wrong_uid = geteuid().as_raw().wrapping_add(1);
        let error = handle_connection(server, Plane::Agent, wrong_uid, &daemon)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        drop(client);
        drop(listener);
        fs::remove_file(socket).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[tokio::test]
    async fn window_capture_fails_closed_when_session_locked() {
        let daemon = state(CatalogDisclosure::AuthorizedOnly, SessionState::Locked);
        let request = IpcRequest {
            meta: RequestMeta {
                request_id: Uuid::new_v4(),
                protocol_version: IPC_VERSION,
                deadline_unix_ms: now_ms() + 5000,
            },
            plane: Plane::Agent,
            method: "deskbot_capture_window".into(),
            params: serde_json::json!({ "window_id": "test-win" }),
        };
        let response = dispatch_for_peer(request, Plane::Agent, &daemon, None).await;
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::SessionLocked
        );
    }
}
