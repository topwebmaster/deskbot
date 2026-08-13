//! Local Deskbot IPC listeners and orchestration boundary.

use deskbot_protocol::{
    DeskbotError, ErrorCode, IPC_VERSION, IpcRequest, IpcResponse, Plane, ResultEnvelope, framing,
};
use rustix::process::geteuid;
use serde_json::Value;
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
        accept_loop(agent, Plane::Agent, expected_uid),
        accept_loop(control, Plane::Control, expected_uid)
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

async fn accept_loop(listener: UnixListener, plane: Plane, expected_uid: u32) -> io::Result<()> {
    let permits = Arc::new(Semaphore::new(64));
    loop {
        let (stream, _) = listener.accept().await?;
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            drop(stream);
            continue;
        };
        tokio::spawn(async move {
            let _permit = permit;
            if let Err(error) = handle_connection(stream, plane, expected_uid).await {
                eprintln!("deskbotd: rejected IPC connection: {error}");
            }
        });
    }
}

async fn handle_connection(
    mut stream: UnixStream,
    plane: Plane,
    expected_uid: u32,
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
        let response = dispatch(request, plane);
        framing::write_frame(&mut stream, &response)
            .await
            .map_err(io::Error::other)?;
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "IPC request limit exceeded",
    ))
}

fn dispatch(request: IpcRequest, listener_plane: Plane) -> IpcResponse {
    let result = if request.meta.protocol_version != IPC_VERSION || request.plane != listener_plane
    {
        failure(ErrorCode::InternalError, "unsupported IPC contract", false)
    } else if request.meta.deadline_unix_ms <= now_ms() {
        failure(
            ErrorCode::DeadlineExceeded,
            "request deadline elapsed before dispatch",
            false,
        )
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
    use uuid::Uuid;

    #[test]
    fn wrong_plane_is_rejected() {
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
        );
        assert_eq!(response.request_id, request_id);
        assert_eq!(
            response.result.error.unwrap().code,
            ErrorCode::InternalError
        );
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
