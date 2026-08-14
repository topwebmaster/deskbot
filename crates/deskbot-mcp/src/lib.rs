//! Minimal MCP stdio adapter with a deliberately pure stdout channel.

use deskbot_protocol::{
    DeskbotError, ErrorCode, IPC_VERSION, IpcRequest, IpcResponse, Plane, RequestMeta,
    ResultEnvelope, framing,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, io,
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
};
use uuid::Uuid;

const MCP_VERSION: &str = "2025-06-18";
const TOOLS: [&str; 8] = [
    "deskbot_list_applications",
    "deskbot_list_windows",
    "deskbot_get_state",
    "deskbot_interact",
    "deskbot_focus_app",
    "deskbot_launch_app",
    "deskbot_wait",
    "deskbot_capture_window",
];

pub async fn serve_stdio() -> io::Result<()> {
    let stdin = tokio::io::stdin();
    let mut lines = BufReader::new(stdin).lines();
    let stdout = Arc::new(tokio::sync::Mutex::new(tokio::io::stdout()));
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(error) => {
                let mut writer = stdout.lock().await;
                write_json(
                    &mut *writer,
                    &rpc_error(Value::Null, -32700, &error.to_string()),
                )
                .await?;
                continue;
            }
        };
        let writer = stdout.clone();
        tokio::spawn(async move {
            if let Some(response) = handle_message(request).await {
                let mut writer = writer.lock().await;
                let _ = write_json(&mut *writer, &response).await;
            }
        });
    }
    Ok(())
}

async fn write_json<W: AsyncWriteExt + Unpin>(writer: &mut W, value: &Value) -> io::Result<()> {
    let mut encoded = serde_json::to_vec(value).map_err(io::Error::other)?;
    encoded.push(b'\n');
    writer.write_all(&encoded).await?;
    writer.flush().await
}

pub async fn handle_message(request: Value) -> Option<Value> {
    let method = request.get("method").and_then(Value::as_str)?;
    if method == "notifications/cancelled" {
        let request_id = request
            .get("params")
            .and_then(|params| params.get("requestId"))
            .map(rpc_id_key);
        if let Some(request_id) = request_id
            && let Some(daemon_id) = active_calls().lock().await.get(&request_id).copied()
        {
            let _ = cancel_daemon(daemon_id).await;
        }
        return None;
    }
    let id = request.get("id").cloned();
    if id.is_none() {
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": MCP_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "deskbot", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Application inventory is disclosed only when enabled by the user; launch remains restricted to returned policy aliases. Only allowlisted desktop targets are visible. Actions are semantic and may fail closed."
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_descriptors() }),
        "tools/call" => {
            let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(id, -32602, "tools/call requires a tool name"));
            };
            if !TOOLS.contains(&name) {
                return Some(rpc_error(id, -32602, "unknown Deskbot tool"));
            }
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if let Err(message) = validate_arguments(name, &arguments) {
                return Some(rpc_error(id, -32602, message));
            } else {
                let daemon_id = Uuid::new_v4();
                let key = rpc_id_key(&id);
                active_calls().lock().await.insert(key.clone(), daemon_id);
                let envelope = call_daemon_with_id(name, arguments, daemon_id).await;
                active_calls().lock().await.remove(&key);
                tool_result(envelope)
            }
        }
        _ => return Some(rpc_error(id, -32601, "method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn validate_arguments(name: &str, arguments: &Value) -> Result<(), &'static str> {
    let object = arguments
        .as_object()
        .ok_or("tool arguments must be an object")?;
    let allowed: &[&str] = match name {
        "deskbot_list_applications" | "deskbot_list_windows" => &[],
        "deskbot_get_state" => &["window_id", "max_depth", "focused_branch"],
        "deskbot_capture_window" => &["window_id"],
        "deskbot_interact" => &[
            "window_id",
            "generation",
            "ref",
            "operation",
            "idempotency_key",
        ],
        "deskbot_focus_app" => &["window_id", "alias", "idempotency_key"],
        "deskbot_launch_app" => &["alias", "idempotency_key"],
        "deskbot_wait" => &["window_id", "condition", "timeout_ms"],
        _ => return Err("unknown Deskbot tool"),
    };
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err("tool arguments contain an unknown or forbidden field");
    }
    let string = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
    };
    match name {
        "deskbot_list_applications" | "deskbot_list_windows" => {}
        "deskbot_capture_window" => {
            if object.get("window_id").is_some() && string("window_id").is_none() {
                return Err("window_id must be a non-empty string");
            }
        }
        "deskbot_get_state" => {
            if object.get("window_id").is_some() && string("window_id").is_none() {
                return Err("window_id must be a non-empty string");
            }
            if let Some(depth) = object.get("max_depth") {
                if !depth
                    .as_u64()
                    .is_some_and(|depth| (1..=20).contains(&depth))
                {
                    return Err("max_depth must be between 1 and 20");
                }
            }
            if object
                .get("focused_branch")
                .is_some_and(|value| !value.is_boolean())
            {
                return Err("focused_branch must be boolean");
            }
        }
        "deskbot_interact" => {
            if string("window_id").is_none()
                || object.get("generation").and_then(Value::as_u64).is_none()
                || string("ref").is_none()
                || string("idempotency_key").is_none()
            {
                return Err(
                    "interact requires window_id, generation, ref, operation, and idempotency_key",
                );
            }
            let operation = object
                .get("operation")
                .and_then(Value::as_object)
                .ok_or("operation must be a tagged object")?;
            let kind = operation
                .get("type")
                .and_then(Value::as_str)
                .ok_or("operation.type is required")?;
            let operation_allowed: &[&str] = match kind {
                "invoke" | "clear" => &["type"],
                "set_text" => &["type", "text"],
                "select" => &["type", "value"],
                _ => return Err("unsupported semantic operation"),
            };
            if operation
                .keys()
                .any(|key| !operation_allowed.contains(&key.as_str()))
            {
                return Err("operation contains a forbidden field");
            }
            if kind == "set_text"
                && operation
                    .get("text")
                    .and_then(Value::as_str)
                    .is_none_or(|text| text.len() > 4096)
            {
                return Err("set_text requires text of at most 4096 UTF-8 bytes");
            }
            if kind == "select"
                && operation
                    .get("value")
                    .and_then(Value::as_str)
                    .is_none_or(|value| value.len() > 4096)
            {
                return Err("select requires value of at most 4096 UTF-8 bytes");
            }
        }
        "deskbot_focus_app" => {
            if string("idempotency_key").is_none()
                || (string("window_id").is_some() == string("alias").is_some())
            {
                return Err(
                    "focus requires exactly one of window_id or alias plus idempotency_key",
                );
            }
        }
        "deskbot_launch_app" => {
            if string("alias").is_none() || string("idempotency_key").is_none() {
                return Err("launch requires alias and idempotency_key");
            }
        }
        "deskbot_wait" => {
            let Some(condition) = object.get("condition").and_then(Value::as_object) else {
                return Err("wait requires window_id and exactly one condition");
            };
            if string("window_id").is_none() || condition.len() != 1 {
                return Err("wait requires window_id and exactly one condition");
            }
            let (kind, value) = condition.iter().next().expect("one condition checked");
            match kind.as_str() {
                "focused" | "minimized" | "window_unavailable" if value.is_boolean() => {}
                "title_equals"
                    if value
                        .as_str()
                        .is_some_and(|title| !title.is_empty() && title.len() <= 4096) => {}
                _ => return Err("wait condition is unsupported or has the wrong value type"),
            }
            if let Some(timeout) = object.get("timeout_ms") {
                if !timeout
                    .as_u64()
                    .is_some_and(|timeout| (1..=30_000).contains(&timeout))
                {
                    return Err("timeout_ms must be between 1 and 30000");
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn tool_result(envelope: ResultEnvelope<Value>) -> Value {
    let is_error = !envelope.ok;
    let text = serde_json::to_string(&envelope).unwrap_or_else(|_| "{\"ok\":false}".into());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": envelope,
        "isError": is_error
    })
}

async fn call_daemon(method: &str, params: Value) -> ResultEnvelope<Value> {
    call_daemon_with_id(method, params, Uuid::new_v4()).await
}

async fn call_daemon_with_id(
    method: &str,
    params: Value,
    request_id: Uuid,
) -> ResultEnvelope<Value> {
    let Some(socket) = agent_socket() else {
        return ResultEnvelope::failure(error(
            ErrorCode::PlatformUnavailable,
            "XDG_RUNTIME_DIR is unavailable",
            true,
        ));
    };
    let Ok(mut stream) = UnixStream::connect(socket).await else {
        return ResultEnvelope::failure(error(
            ErrorCode::PlatformUnavailable,
            "Deskbot daemon is unavailable",
            true,
        ));
    };
    let deadline_budget = if method == "deskbot_wait" {
        params
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .unwrap_or(deskbot_protocol::MAX_WAIT_MS)
            .min(deskbot_protocol::MAX_WAIT_MS)
            .saturating_add(1_000)
    } else {
        30_000
    };
    let request = IpcRequest {
        meta: RequestMeta {
            request_id,
            protocol_version: IPC_VERSION,
            deadline_unix_ms: now_ms().saturating_add(deadline_budget),
        },
        plane: Plane::Agent,
        method: method.to_owned(),
        params,
    };
    if framing::write_frame(&mut stream, &request).await.is_err() {
        return ResultEnvelope::failure(error(
            ErrorCode::PlatformUnavailable,
            "daemon IPC write failed",
            true,
        ));
    }
    match framing::read_frame::<_, IpcResponse>(&mut stream).await {
        Ok(Some(response)) if response.request_id == request.meta.request_id => response.result,
        _ => ResultEnvelope::failure(error(
            ErrorCode::PlatformUnavailable,
            "daemon IPC response failed",
            true,
        )),
    }
}

async fn cancel_daemon(request_id: Uuid) -> ResultEnvelope<Value> {
    call_daemon("cancel", json!({ "request_id": request_id })).await
}

fn active_calls() -> &'static tokio::sync::Mutex<HashMap<String, Uuid>> {
    static ACTIVE: OnceLock<tokio::sync::Mutex<HashMap<String, Uuid>>> = OnceLock::new();
    ACTIVE.get_or_init(|| tokio::sync::Mutex::new(HashMap::new()))
}

fn rpc_id_key(id: &Value) -> String {
    serde_json::to_string(id).unwrap_or_else(|_| "null".into())
}

fn agent_socket() -> Option<PathBuf> {
    env::var_os("XDG_RUNTIME_DIR").map(|path| PathBuf::from(path).join("deskbot.sock"))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

fn error(code: ErrorCode, message: &str, retryable: bool) -> DeskbotError {
    DeskbotError {
        code,
        message: message.into(),
        retryable,
        retry_after_ms: None,
        operation_id: None,
    }
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
        "required": required
    })
}

fn descriptor(
    name: &str,
    description: &str,
    input_schema: Value,
    read_only: bool,
    idempotent: bool,
) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
        "outputSchema": object(json!({
            "ok": { "type": "boolean" },
            "data": {},
            "error": { "type": "object" }
        }), &["ok"]),
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "idempotentHint": idempotent,
            "openWorldHint": false
        }
    })
}

pub fn tool_descriptors() -> Vec<Value> {
    let uuid = json!({ "type": "string", "format": "uuid" });
    let window_id = json!({ "type": "string", "minLength": 1, "maxLength": 256 });
    vec![
        descriptor(
            "deskbot_list_applications",
            "List user-visible desktop applications within the inventory scope explicitly enabled by the user. Results contain display metadata, programmatic integration hints (known APIs, SDKs, DBs, CLI tools, D-Bus interfaces, and fast path recommendations), and an optional authorized launch alias, never executable paths, commands, argv, URI, environment, native handles, or desktop-entry identifiers.",
            object(json!({}), &[]),
            true,
            true,
        ),
        descriptor(
            "deskbot_list_windows",
            "List only windows authorized for model read access, including window identity and programmatic integration hints.",
            object(json!({}), &[]),
            true,
            true,
        ),
        descriptor(
            "deskbot_get_state",
            "Read a bounded accessibility snapshot and programmatic integration hints for an authorized window.",
            object(
                json!({
                    "window_id": window_id.clone(),
                    "max_depth": { "type": "integer", "minimum": 1, "maximum": 20, "default": 8 },
                    "focused_branch": { "type": "boolean", "default": false }
                }),
                &[],
            ),
            true,
            true,
        ),
        descriptor(
            "deskbot_interact",
            "Perform one advertised semantic operation using a current opaque ref.",
            object(
                json!({
                    "window_id": window_id.clone(), "generation": { "type": "integer", "minimum": 0 },
                    "ref": { "type": "string", "minLength": 1, "maxLength": 2048 },
                    "operation": {
                        "oneOf": [
                            object(json!({ "type": { "const": "invoke" } }), &["type"]),
                            object(json!({
                                "type": { "const": "set_text" },
                                "text": { "type": "string", "maxLength": 4096, "description": "At most 4096 UTF-8 encoded bytes" }
                            }), &["type", "text"]),
                            object(json!({ "type": { "const": "clear" } }), &["type"]),
                            object(json!({
                                "type": { "const": "select" },
                                "value": { "type": "string", "maxLength": 4096, "description": "At most 4096 UTF-8 encoded bytes" }
                            }), &["type", "value"])
                        ]
                    },
                    "idempotency_key": uuid.clone()
                }),
                &[
                    "window_id",
                    "generation",
                    "ref",
                    "operation",
                    "idempotency_key",
                ],
            ),
            false,
            true,
        ),
        descriptor(
            "deskbot_focus_app",
            "Focus an authorized window or application alias and verify actual focus.",
            {
                let mut schema = object(
                    json!({
                        "window_id": window_id.clone(), "alias": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{0,63}$" }, "idempotency_key": uuid.clone()
                    }),
                    &["idempotency_key"],
                );
                schema["oneOf"] = json!([
                    { "required": ["window_id"], "not": { "required": ["alias"] } },
                    { "required": ["alias"], "not": { "required": ["window_id"] } }
                ]);
                schema
            },
            false,
            true,
        ),
        descriptor(
            "deskbot_launch_app",
            "Launch only a configured application alias through its desktop entry.",
            object(
                json!({
                    "alias": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{0,63}$" }, "idempotency_key": uuid.clone()
                }),
                &["alias", "idempotency_key"],
            ),
            false,
            true,
        ),
        descriptor(
            "deskbot_wait",
            "Wait up to 30 seconds for exactly one authorized-window condition: focused, minimized, title_equals, or window_unavailable.",
            object(
                json!({
                    "window_id": window_id,
                    "condition": {
                        "oneOf": [
                            object(json!({ "focused": { "type": "boolean" } }), &["focused"]),
                            object(json!({ "minimized": { "type": "boolean" } }), &["minimized"]),
                            object(json!({ "title_equals": { "type": "string", "minLength": 1, "maxLength": 4096 } }), &["title_equals"]),
                            object(json!({ "window_unavailable": { "type": "boolean" } }), &["window_unavailable"])
                        ]
                    },
                    "timeout_ms": { "type": "integer", "minimum": 1, "maximum": 30000 }
                }),
                &["window_id", "condition"],
            ),
            true,
            true,
        ),
        descriptor(
            "deskbot_capture_window",
            "Capture a base64-encoded PNG screenshot of an authorized window for visual confirmation.",
            object(
                json!({
                    "window_id": window_id
                }),
                &[],
            ),
            true,
            true,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_additive_v1_application_catalog_tool() {
        let tools = tool_descriptors();
        let names: Vec<_> = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, TOOLS);
        assert_eq!(tools.len(), 8);
        assert_eq!(names[0], "deskbot_list_applications");
    }

    #[tokio::test]
    async fn notification_has_no_response() {
        assert!(
            handle_message(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn locator_is_rejected_without_daemon_dispatch() {
        let response = handle_message(json!({
            "jsonrpc":"2.0", "id": 7, "method":"tools/call",
            "params":{"name":"deskbot_interact","arguments":{"locator":"button/save"}}
        }))
        .await
        .unwrap();
        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn invoke_rejects_client_selected_action_and_extra_fields() {
        assert!(
            validate_arguments(
                "deskbot_interact",
                &json!({
                    "window_id":"w", "generation":1, "ref":"r", "idempotency_key":"k",
                    "operation":{"type":"invoke", "action":"press"}
                })
            )
            .is_err()
        );
    }

    #[test]
    fn application_catalog_accepts_no_model_selected_scope_or_native_metadata() {
        assert!(validate_arguments("deskbot_list_applications", &json!({})).is_ok());
        for forbidden in [
            "scope",
            "desktop_id",
            "path",
            "command",
            "argv",
            "uri",
            "environment",
        ] {
            assert!(
                validate_arguments(
                    "deskbot_list_applications",
                    &json!({ forbidden: "attacker-selected" })
                )
                .is_err(),
                "accepted forbidden application catalog argument: {forbidden}"
            );
        }
    }
}
