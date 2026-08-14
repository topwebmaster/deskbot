#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deskbot_protocol::{
    ApplicationCatalogScope, ComponentHealth, ComponentHealthState, ConnectionInfo,
    ControlAuditEntry as AuditEntry, ControlPermissionRule as PermissionRule, ControlStatus,
    EnablementResult, IPC_VERSION, InventoryConsentState, IpcRequest, IpcResponse, Plane,
    RequestMeta, framing,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener as StdUnixListener, UnixStream as StdUnixStream},
    },
    path::{Path, PathBuf},
    process::{Command, Output},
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

const INSTANCE_SOCKET_NAME: &str = "deskbot-settings.sock";
const CONTROL_SOCKET_NAME: &str = "deskbot-control.sock";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const GNOME_EXTENSIONS: &str = "/usr/bin/gnome-extensions";
const GSETTINGS: &str = "/usr/bin/gsettings";
const SERVICE: &str = "deskbotd.service";
const EXTENSION_UUID: &str = "deskbot@deskbot";
const EXTENSION_PATH: &str = "/usr/share/gnome-shell/extensions/deskbot@deskbot/metadata.json";

struct TrayAvailability(bool);

fn validate_inventory_consent(
    state: InventoryConsentState,
) -> Result<InventoryConsentState, String> {
    let consistent = matches!(
        (state.enabled, state.scope),
        (false, ApplicationCatalogScope::AuthorizedOnly)
            | (true, ApplicationCatalogScope::InstalledInventory)
    );
    consistent
        .then_some(state)
        .ok_or_else(|| "Deskbot returned an inconsistent inventory-consent state".to_owned())
}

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

async fn control_request(method: &str, params: Value) -> Result<Option<Value>, String> {
    let socket = runtime_dir()?.join(CONTROL_SOCKET_NAME);
    let mut stream = timeout(Duration::from_millis(800), UnixStream::connect(socket))
        .await
        .map_err(|_| "Deskbot service did not answer: control connection timed out".to_owned())?
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => {
                "Deskbot service is not running: control socket is unavailable".to_owned()
            }
            io::ErrorKind::ConnectionRefused => {
                "Deskbot service is not responding: control connection was refused".to_owned()
            }
            io::ErrorKind::PermissionDenied => {
                "Deskbot rejected this control connection".to_owned()
            }
            _ => format!("Cannot connect to the Deskbot control service: {error}"),
        })?;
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
        method: method.to_owned(),
        params,
    };
    timeout(
        Duration::from_millis(1_500),
        framing::write_frame(&mut stream, &request),
    )
    .await
    .map_err(|_| format!("Deskbot control request `{method}` timed out while sending"))?
    .map_err(|error| format!("Cannot send Deskbot control request `{method}`: {error}"))?;
    let response = timeout(
        Duration::from_millis(1_500),
        framing::read_frame::<_, IpcResponse>(&mut stream),
    )
    .await
    .map_err(|_| format!("Deskbot control request `{method}` timed out"))?
    .map_err(|error| format!("Invalid response to Deskbot control request `{method}`: {error}"))?
    .ok_or_else(|| format!("Deskbot closed control request `{method}` without a response"))?;
    if response.request_id != request_id {
        return Err(format!(
            "Deskbot returned a mismatched response to control request `{method}`"
        ));
    }
    if !response.result.ok {
        return Err(response.result.error.map_or_else(
            || format!("Deskbot control request `{method}` failed"),
            |error| {
                format!(
                    "Deskbot control request `{method}` failed: {}",
                    error.message
                )
            },
        ));
    }
    Ok(response.result.data)
}

async fn control_call<T>(method: &str, params: Value) -> Result<T, String>
where
    T: DeserializeOwned,
{
    serde_json::from_value(
        control_request(method, params)
            .await?
            .ok_or_else(|| format!("Deskbot control request `{method}` returned no data"))?,
    )
    .map_err(|error| {
        format!("Deskbot returned invalid data for control request `{method}`: {error}")
    })
}

async fn control_command(method: &str, params: Value) -> Result<(), String> {
    control_request(method, params).await.map(|_| ())
}

fn fixed_command(program: &'static str, args: &[&'static str]) -> Result<Output, String> {
    Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("Cannot run required integration command `{program}`: {error}"))
}

fn command_detail(output: &Output) -> String {
    let source = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    String::from_utf8_lossy(source)
        .trim()
        .chars()
        .take(512)
        .collect()
}

fn command_succeeded(program: &'static str, args: &[&'static str]) -> bool {
    fixed_command(program, args).is_ok_and(|output| output.status.success())
}

fn service_ready() -> bool {
    command_succeeded(SYSTEMCTL, &["--user", "is-enabled", SERVICE])
        && command_succeeded(SYSTEMCTL, &["--user", "is-active", SERVICE])
}

fn accessibility_ready() -> bool {
    fixed_command(
        GSETTINGS,
        &[
            "get",
            "org.gnome.desktop.interface",
            "toolkit-accessibility",
        ],
    )
    .is_ok_and(|output| output.status.success() && output.stdout.trim_ascii() == b"true")
}

fn extension_ready() -> bool {
    fixed_command(GNOME_EXTENSIONS, &["info", EXTENSION_UUID]).is_ok_and(|output| {
        if !output.status.success() {
            return false;
        }
        let info = String::from_utf8_lossy(&output.stdout);
        info.lines().any(|line| line.trim() == "Enabled: Yes")
            && info.lines().any(|line| line.trim() == "State: ACTIVE")
    })
}

fn require_success(
    label: &str,
    program: &'static str,
    args: &[&'static str],
) -> Result<(), String> {
    let output = fixed_command(program, args)?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = command_detail(&output);
        Err(if detail.is_empty() {
            format!("{label} failed with status {}", output.status)
        } else {
            format!("{label} failed: {detail}")
        })
    }
}

fn bootstrap_integration() -> Result<EnablementResult, String> {
    let was_ready = service_ready() && extension_ready() && accessibility_ready();
    if was_ready {
        return Ok(EnablementResult {
            state: "already_enabled".into(),
            detail: "Daemon, GNOME extension, and desktop accessibility are already enabled".into(),
        });
    }

    require_success(
        "Enabling the Deskbot user service",
        SYSTEMCTL,
        &["--user", "enable", "--now", SERVICE],
    )?;
    let extension_enable = fixed_command(GNOME_EXTENSIONS, &["enable", EXTENSION_UUID])?;
    require_success(
        "Enabling desktop accessibility",
        GSETTINGS,
        &[
            "set",
            "org.gnome.desktop.interface",
            "toolkit-accessibility",
            "true",
        ],
    )?;

    if !service_ready() {
        return Err("Deskbot user service was enabled but did not become active".into());
    }
    if !accessibility_ready() {
        return Err("Desktop accessibility setting did not become enabled".into());
    }
    if !extension_enable.status.success() || !extension_ready() {
        let detail = command_detail(&extension_enable);
        if std::path::Path::new(EXTENSION_PATH).is_file() {
            return Ok(EnablementResult {
                state: "requires_restart".into(),
                detail: if detail.is_empty() {
                    "GNOME Shell has not activated the installed Deskbot extension; start a new user session"
                        .into()
                } else {
                    format!(
                        "GNOME Shell has not activated the installed Deskbot extension; start a new user session. {detail}"
                    )
                },
            });
        }
        return Ok(EnablementResult {
            state: "manual_steps_required".into(),
            detail: "The Deskbot GNOME extension is not installed; reinstall the Deskbot package"
                .into(),
        });
    }

    Ok(EnablementResult {
        state: "enabled".into(),
        detail: "Daemon, GNOME extension, and desktop accessibility are enabled".into(),
    })
}

#[tauri::command]
async fn control_status() -> ControlStatus {
    control_call("status", Value::Null)
        .await
        .unwrap_or_else(unavailable_status)
}

#[tauri::command]
async fn control_get_inventory_consent() -> Result<InventoryConsentState, String> {
    validate_inventory_consent(control_call("get_inventory_consent", Value::Null).await?)
}

#[tauri::command]
async fn control_set_inventory_consent(enabled: bool) -> Result<InventoryConsentState, String> {
    validate_inventory_consent(
        control_call(
            "set_inventory_consent",
            serde_json::json!({ "enabled": enabled }),
        )
        .await?,
    )
}

#[tauri::command]
async fn control_list_permissions() -> Result<Vec<PermissionRule>, String> {
    control_call("list_permissions", Value::Null).await
}

#[tauri::command]
async fn control_save_permissions(rules: Vec<PermissionRule>) -> Result<(), String> {
    let params = serde_json::json!({ "rules": rules });
    control_command("save_permissions", params).await
}

#[tauri::command]
async fn control_list_connections() -> Result<Vec<ConnectionInfo>, String> {
    control_call("list_connections", Value::Null).await
}

#[tauri::command]
async fn control_list_audit(limit: u16) -> Result<Vec<AuditEntry>, String> {
    control_call("list_audit", serde_json::json!({ "limit": limit })).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApplicationInfo {
    pub desktop_id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    pub executable: Option<String>,
    pub icon: Option<String>,
    pub package_type: String,
}

fn scan_installed_applications() -> Vec<InstalledApplicationInfo> {
    let mut results = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    let mut search_dirs: Vec<(&str, &str)> = Vec::new();
    search_dirs.push(("/usr/share/applications", "deb"));
    search_dirs.push(("/usr/local/share/applications", "deb"));
    search_dirs.push(("/var/lib/snapd/desktop/applications", "snap"));
    search_dirs.push(("/var/lib/flatpak/exports/share/applications", "flatpak"));

    let home = std::env::var("HOME").unwrap_or_default();
    let user_flatpak = format!("{home}/.local/share/flatpak/exports/share/applications");
    let user_apps = format!("{home}/.local/share/applications");
    if !home.is_empty() {
        search_dirs.push((&user_flatpak, "flatpak"));
        search_dirs.push((&user_apps, "user"));
    }

    for (dir_path, default_type) in search_dirs {
        let dir = Path::new(dir_path);
        if !dir.exists() {
            continue;
        }
        scan_directory_recursive(dir, default_type, &mut seen_ids, &mut results);
    }

    results.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    results
}

fn scan_directory_recursive(
    dir: &Path,
    default_type: &str,
    seen_ids: &mut std::collections::HashSet<String>,
    results: &mut Vec<InstalledApplicationInfo>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_directory_recursive(&path, default_type, seen_ids, results);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let desktop_id = file_name.to_string();
        if seen_ids.contains(&desktop_id) {
            continue;
        }

        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };

        if let Some(info) = parse_desktop_file(&desktop_id, &path, &content, default_type) {
            seen_ids.insert(desktop_id);
            results.push(info);
        }
    }
}

fn parse_desktop_file(
    desktop_id: &str,
    path: &Path,
    content: &str,
    default_type: &str,
) -> Option<InstalledApplicationInfo> {
    let mut name = None;
    let mut generic_name = None;
    let mut comment = None;
    let mut exec = None;
    let mut icon = None;
    let mut no_display = false;
    let mut is_application = false;
    let mut in_desktop_entry = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_desktop_entry = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();

        match key {
            "Type" => {
                if value == "Application" {
                    is_application = true;
                }
            }
            "NoDisplay" => {
                if value.eq_ignore_ascii_case("true") {
                    no_display = true;
                }
            }
            "Name" if name.is_none() => {
                name = Some(value.to_string());
            }
            "GenericName" if generic_name.is_none() => {
                generic_name = Some(value.to_string());
            }
            "Comment" if comment.is_none() => {
                comment = Some(value.to_string());
            }
            "Exec" if exec.is_none() => {
                exec = Some(value.to_string());
            }
            "Icon" if icon.is_none() => {
                icon = Some(value.to_string());
            }
            _ => {}
        }
    }

    if !is_application || no_display {
        return None;
    }
    let name = name?;
    let path_str = path.to_string_lossy();

    let package_type = if path_str.contains("/snapd/") || content.contains("snap run") {
        "snap".to_string()
    } else if path_str.contains("/flatpak/") || content.contains("flatpak run") {
        "flatpak".to_string()
    } else if content.contains(".AppImage")
        || content.contains(".appimage")
        || path_str.contains("appimage")
    {
        "appimage".to_string()
    } else if path_str.contains("/wine/")
        || content.contains("wine ")
        || content.contains("WINEPREFIX")
    {
        "wine".to_string()
    } else if default_type == "deb" {
        "deb".to_string()
    } else if default_type == "user" {
        "user".to_string()
    } else {
        default_type.to_string()
    };

    let executable = exec.map(|raw_exec| {
        let parts: Vec<&str> = raw_exec.split_whitespace().collect();
        let mut bin = parts.first().copied().unwrap_or(&raw_exec);
        if bin == "env" && parts.len() > 1 {
            for part in &parts[1..] {
                if !part.contains('=') {
                    bin = part;
                    break;
                }
            }
        }
        bin.trim_matches('"').to_string()
    });

    Some(InstalledApplicationInfo {
        desktop_id: desktop_id.to_string(),
        name,
        generic_name,
        comment,
        executable,
        icon,
        package_type,
    })
}

#[tauri::command]
async fn control_list_installed_applications() -> Result<Vec<InstalledApplicationInfo>, String> {
    tokio::task::spawn_blocking(scan_installed_applications)
        .await
        .map_err(|error| format!("Failed to scan installed applications: {error}"))
}

#[tauri::command]
async fn control_enable_integration() -> Result<EnablementResult, String> {
    if let Ok(result) = control_call::<EnablementResult>("enable_integration", Value::Null).await
        && matches!(result.state.as_str(), "enabled" | "already_enabled")
    {
        return Ok(result);
    }
    tokio::task::spawn_blocking(bootstrap_integration)
        .await
        .map_err(|error| format!("Deskbot integration bootstrap failed: {error}"))?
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
            show_settings(&instance_app);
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
            control_get_inventory_consent,
            control_set_inventory_consent,
            control_list_permissions,
            control_save_permissions,
            control_list_connections,
            control_list_audit,
            control_enable_integration,
            control_list_installed_applications,
        ])
        .run(tauri::generate_context!())
        .expect("Deskbot desktop runtime failed");
}
