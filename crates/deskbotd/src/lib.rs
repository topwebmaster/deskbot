//! Local Deskbot IPC listeners and orchestration boundary.

mod application_catalog;
mod config;
mod session;
mod window_inventory;

use deskbot_core::{CatalogDisclosure, PolicySet};
use deskbot_platform_gnome::DbusShellApi;
use deskbot_protocol::{
    ComponentHealth, ComponentHealthState, ControlStatus, DeskbotError, ErrorCode, IPC_VERSION,
    IpcRequest, IpcResponse, Plane, ResultEnvelope, SessionState, framing,
};
use gio::prelude::SettingsExt;
use rustix::process::geteuid;
use serde_json::Value;
use session::{GnomeSessionObserver, SessionObserver};
use std::sync::Arc;
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::Semaphore,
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
    let disclosure = application_catalog::disclosure_from_operator_value(
        std::env::var(application_catalog::DISCLOSURE_ENV)
            .ok()
            .as_deref(),
    );
    let policy = config::load_policy(config::config_path().as_deref()).ok();
    serve_with_state(
        paths,
        Arc::new(DaemonState {
            policy,
            disclosure,
            session_observer: Arc::new(GnomeSessionObserver::new()),
            windows: Arc::new(WindowInventory::production()),
        }),
    )
    .await
}

struct DaemonState {
    policy: Option<PolicySet>,
    disclosure: CatalogDisclosure,
    session_observer: Arc<dyn SessionObserver>,
    windows: Arc<WindowInventory>,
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
        let response = dispatch(request, plane, state).await;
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
    let result = if request.meta.protocol_version != IPC_VERSION || request.plane != listener_plane
    {
        failure(ErrorCode::InternalError, "unsupported IPC contract", false)
    } else if request.meta.deadline_unix_ms <= now_ms() {
        failure(
            ErrorCode::DeadlineExceeded,
            "request deadline elapsed before dispatch",
            false,
        )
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
        && state.policy.is_none()
    {
        failure(
            ErrorCode::ConfigInvalid,
            "Deskbot authorization configuration is invalid",
            false,
        )
    } else if request.plane == Plane::Control && request.method == "status" {
        serde_json::to_value(control_status(session_state).await).map_or_else(
            |_| failure(ErrorCode::InternalError, "status encoding failed", false),
            ResultEnvelope::success,
        )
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
                state.policy.as_ref().expect("policy checked above"),
                state.disclosure,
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
                .list(state.policy.as_ref().expect("policy checked above"))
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
            }
        }
    } else {
        // The orchestration components replace this fail-closed default.
        failure(
            ErrorCode::PlatformUnavailable,
            "desktop platform is not ready",
            true,
        )
    };
    IpcResponse {
        request_id: request.meta.request_id,
        result,
    }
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
    use uuid::Uuid;

    fn state(disclosure: CatalogDisclosure, session_state: SessionState) -> DaemonState {
        DaemonState {
            policy: Some(PolicySet::new(Vec::new()).unwrap()),
            disclosure,
            session_observer: Arc::new(SequenceObserver::new([session_state])),
            windows: Arc::new(WindowInventory::production()),
        }
    }

    fn state_sequence(
        disclosure: CatalogDisclosure,
        session_states: impl IntoIterator<Item = SessionState>,
    ) -> DaemonState {
        DaemonState {
            policy: Some(PolicySet::new(Vec::new()).unwrap()),
            disclosure,
            session_observer: Arc::new(SequenceObserver::new(session_states)),
            windows: Arc::new(WindowInventory::production()),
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
                "name" | "generic_name" | "description" | "launch_alias"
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
}
