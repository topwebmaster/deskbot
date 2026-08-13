#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deskbot_protocol::{
    ComponentHealth, ComponentHealthState, ControlStatus, IPC_VERSION, IpcRequest, IpcResponse,
    Plane, RequestMeta, framing,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener as StdUnixListener, UnixStream as StdUnixStream},
    },
    path::PathBuf,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::{net::UnixStream, time::timeout};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PermissionRule {
    alias: String,
    desktop_id: Option<String>,
    executable: Option<String>,
    snap: Option<String>,
    flatpak_id: Option<String>,
    read: bool,
    act: bool,
    launch: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EnablementResult {
    state: &'static str,
    detail: &'static str,
}

const INSTANCE_SOCKET_NAME: &str = "deskbot-settings.sock";
const CONTROL_SOCKET_NAME: &str = "deskbot-control.sock";

struct TrayAvailability(bool);

struct InstanceGuard {
    path: PathBuf,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

struct PrimaryInstance {
    listener: StdUnixListener,
    guard: InstanceGuard,
}

enum InstanceClaim {
    Primary(PrimaryInstance),
    Secondary,
}

fn runtime_dir() -> Result<PathBuf, String> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| "XDG_RUNTIME_DIR is unavailable".to_owned())?;
    let metadata = fs::symlink_metadata(&runtime).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() || metadata.uid() != current_uid() {
        return Err("XDG_RUNTIME_DIR is not a safe current-user directory".to_owned());
    }
    Ok(runtime)
}

fn current_uid() -> u32 {
    // SAFETY: no unsafe or FFI is used; /proc/self is kernel-owned and the UID
    // field is stable for the lifetime of this process.
    fs::metadata("/proc/self")
        .map(|metadata| metadata.uid())
        .unwrap_or(u32::MAX)
}

fn claim_instance() -> Result<InstanceClaim, String> {
    let path = runtime_dir()?.join(INSTANCE_SOCKET_NAME);
    match StdUnixStream::connect(&path) {
        Ok(mut stream) => {
            let _ = stream.write_all(b"show\n");
            return Ok(InstanceClaim::Secondary);
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            let metadata = fs::symlink_metadata(&path).map_err(|cause| cause.to_string())?;
            if !metadata.file_type().is_socket() || metadata.uid() != current_uid() {
                return Err("refusing to replace unsafe settings socket".to_owned());
            }
            fs::remove_file(&path).map_err(|cause| cause.to_string())?;
        }
        Err(error) => return Err(format!("cannot contact existing settings window: {error}")),
    }
    let listener = StdUnixListener::bind(&path).map_err(|error| error.to_string())?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|error| error.to_string())?;
    Ok(InstanceClaim::Primary(PrimaryInstance {
        listener,
        guard: InstanceGuard { path },
    }))
}

fn show_settings(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn unavailable_status(detail: String) -> ControlStatus {
    let unavailable = ComponentHealth {
        state: ComponentHealthState::Unavailable,
        detail,
    };
    ControlStatus {
        daemon: unavailable.clone(),
        extension: unavailable.clone(),
        accessibility: unavailable.clone(),
        session: unavailable.clone(),
        mcp: unavailable,
        platform: "Control socket unavailable".to_owned(),
    }
}

async fn query_control_status() -> Result<ControlStatus, String> {
    let socket = runtime_dir()?.join(CONTROL_SOCKET_NAME);
    let mut stream = timeout(Duration::from_millis(800), UnixStream::connect(socket))
        .await
        .map_err(|_| "timed out connecting to the Deskbot control socket".to_owned())?
        .map_err(|error| format!("cannot connect to the Deskbot control socket: {error}"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis() as u64;
    let request_id = Uuid::new_v4();
    let request = IpcRequest {
        meta: RequestMeta {
            request_id,
            protocol_version: IPC_VERSION,
            deadline_unix_ms: now.saturating_add(1_500),
        },
        plane: Plane::Control,
        method: "status".to_owned(),
        params: Value::Null,
    };
    timeout(
        Duration::from_millis(1_500),
        framing::write_frame(&mut stream, &request),
    )
    .await
    .map_err(|_| "timed out sending the control status request".to_owned())?
    .map_err(|error| error.to_string())?;
    let response = timeout(
        Duration::from_millis(1_500),
        framing::read_frame::<_, IpcResponse>(&mut stream),
    )
    .await
    .map_err(|_| "timed out waiting for control status".to_owned())?
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "control socket closed without a response".to_owned())?;
    if response.request_id != request_id {
        return Err("control response request ID mismatch".to_owned());
    }
    if !response.result.ok {
        return Err(response
            .result
            .error
            .map_or_else(|| "control status failed".to_owned(), |error| error.message));
    }
    serde_json::from_value(
        response
            .result
            .data
            .ok_or_else(|| "control response has no status payload".to_owned())?,
    )
    .map_err(|error| format!("invalid control status payload: {error}"))
}

// Read-only status is backed by versioned control IPC. The remaining commands
// stay fail-closed until their root-owned daemon contracts exist.
#[tauri::command]
async fn control_status() -> ControlStatus {
    query_control_status()
        .await
        .unwrap_or_else(unavailable_status)
}

#[tauri::command]
fn control_list_permissions() -> Vec<PermissionRule> {
    Vec::new()
}

#[tauri::command]
fn control_save_permissions(_rules: Vec<PermissionRule>) -> Result<(), &'static str> {
    Err("Control socket adapter is not linked in this build")
}

#[tauri::command]
fn control_list_connections() -> Vec<serde_json::Value> {
    Vec::new()
}

#[tauri::command]
fn control_list_audit(_limit: u16) -> Vec<serde_json::Value> {
    Vec::new()
}

#[tauri::command]
fn control_enable_integration() -> EnablementResult {
    EnablementResult {
        state: "manual_steps_required",
        detail: "Control socket adapter is not linked; no system setting was changed",
    }
}

fn main() {
    let primary = match claim_instance() {
        Ok(InstanceClaim::Primary(primary)) => primary,
        Ok(InstanceClaim::Secondary) => return,
        Err(error) => {
            eprintln!("Deskbot settings could not start: {error}");
            return;
        }
    };
    let PrimaryInstance { listener, guard } = primary;
    tauri::Builder::default()
        .setup(move |app| {
            app.manage(guard);
            let instance_app = app.handle().clone();
            thread::spawn(move || {
                for connection in listener.incoming() {
                    let Ok(mut connection) = connection else {
                        break;
                    };
                    let _ = connection.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut command = [0_u8; 5];
                    if connection.read_exact(&mut command).is_ok() && command == *b"show\n" {
                        show_settings(&instance_app);
                    }
                }
            });

            let show = MenuItem::with_id(app, "show", "Open settings", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Deskbot settings", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::with_id("deskbot")
                .menu(&menu)
                .tooltip("Deskbot settings")
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    ) {
                        show_settings(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            let tray_available = tray.build(app).is_ok();
            app.manage(TrayAvailability(tray_available));
            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                show_settings(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<TrayAvailability>().0 {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            control_status,
            control_list_permissions,
            control_save_permissions,
            control_list_connections,
            control_list_audit,
            control_enable_integration,
        ])
        .run(tauri::generate_context!())
        .expect("Deskbot desktop runtime failed");
}
