#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ComponentHealth {
    state: &'static str,
    detail: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeskbotStatus {
    daemon: ComponentHealth,
    extension: ComponentHealth,
    accessibility: ComponentHealth,
    session: ComponentHealth,
    platform: &'static str,
}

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

// These commands intentionally return unavailable/empty state until the root-owned
// control IPC client is linked. They must not infer system health or mutate settings.
#[tauri::command]
fn control_status() -> DeskbotStatus {
    let unavailable = ComponentHealth {
        state: "unavailable",
        detail: "Control socket adapter is not linked in this build",
    };
    DeskbotStatus {
        daemon: unavailable.clone(),
        extension: unavailable.clone(),
        accessibility: unavailable.clone(),
        session: unavailable,
        platform: "Control adapter unavailable",
    }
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
    tauri::Builder::default()
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "Show Deskbot", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit panel", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new().menu(&menu).build(app)?;
            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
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
