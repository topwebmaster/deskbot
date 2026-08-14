//! Killable process protocol for bounded AT-SPI snapshots.
//!
//! The protocol is private and length-prefixed. It carries only an already
//! confirmed application/top-level binding and hard limits into a fresh
//! process. Public refs and epochs are deliberately issued by the daemon only
//! after a complete, validated worker reply is decoded.

use crate::snapshot::{ProviderError, SnapshotLimits, SnapshotProvider, TruncatedReason};
use crate::{
    AtspiObjectRef, LinuxAtspiBus, LinuxAtspiLimits, PublishedProviderAction, SessionEpochGate,
};
use deskbot_core::{ActionKind, PublicValue};
use std::collections::{BTreeSet, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use thiserror::Error;

const SNAPSHOT_MODE: &str = "--stdio-snapshot-worker-v1";
const MAX_PRIVATE_FIELD: usize = 1 << 20;
const MAX_PRIVATE_REPLY: usize = 1 << 20;
const MAX_PROVIDER_FIELD_BYTES: usize = 4_096;
const MAX_DEPTH: u8 = 20;
const MAX_NODES: usize = 1_000;
const MAX_VALUE_BYTES: usize = 4_096;
const MAX_SERIALIZED_BYTES: usize = 256 * 1_024;
const MAX_DEADLINE: Duration = Duration::from_millis(2_000);

/// Already-authorized input for one isolated snapshot traversal.
#[derive(Debug, Clone)]
pub struct SnapshotWorkerRequest {
    /// Confirmed application root.
    pub application: AtspiObjectRef,
    /// Confirmed top-level accessible.
    pub top_level: AtspiObjectRef,
    /// Hard traversal and output bounds.
    pub limits: SnapshotLimits,
}

/// One bounded provider-private node returned by the isolated worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateSnapshotNode {
    /// Worker-local opaque node token.
    pub node_key: String,
    /// Parent worker-local token; absent only for the root.
    pub parent_key: Option<String>,
    /// Traversal depth.
    pub depth: u8,
    /// Exact provider object used later by the semantic worker.
    pub target: AtspiObjectRef,
    /// Bounded public role name.
    pub role: String,
    /// Bounded public accessible name.
    pub name: Option<String>,
    /// Allowlisted public states.
    pub states: BTreeSet<String>,
    /// Whether value reads are prohibited.
    pub protected: bool,
    /// Bounded value read only for a non-protected node.
    pub value: Option<PublicValue>,
    /// Exact provider-published semantic capabilities.
    pub actions: Vec<PublishedProviderAction>,
}

/// Validated private snapshot output. It contains no public reference, policy,
/// window identity, native window handle, or model-provided locator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateSnapshot {
    /// Materialized safe nodes.
    pub nodes: Vec<PrivateSnapshotNode>,
    /// True only when traversal ended without any limit/provider failure.
    pub complete: bool,
    /// Truthful generic reason for a partial traversal.
    pub truncated_reason: Option<TruncatedReason>,
}

/// Failure of the private snapshot process/protocol.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotProcessError {
    /// Session or policy gate changed while the read-only worker was active.
    #[error("isolated snapshot was cancelled")]
    Cancelled,
    /// Caller or traversal deadline elapsed; worker was killed and reaped.
    #[error("isolated snapshot deadline elapsed")]
    Deadline,
    /// Worker could not be spawned or exited without a valid reply.
    #[error("isolated snapshot worker failed")]
    WorkerFailed,
    /// Request or reply violated a private protocol bound/invariant.
    #[error("isolated snapshot protocol was malformed")]
    Malformed,
}

/// Fresh-process runner for read-only AT-SPI traversal.
#[derive(Debug, Clone)]
pub struct KillableSnapshotRunner {
    worker_path: PathBuf,
}

impl KillableSnapshotRunner {
    /// Create a runner for an explicitly configured installed worker path.
    #[must_use]
    pub fn new(worker_path: impl Into<PathBuf>) -> Self {
        Self {
            worker_path: worker_path.into(),
        }
    }

    /// Run one snapshot with the request's hard deadline from this call.
    pub fn snapshot(
        &self,
        request: &SnapshotWorkerRequest,
    ) -> Result<PrivateSnapshot, SnapshotProcessError> {
        let deadline = Instant::now()
            .checked_add(request.limits.deadline)
            .unwrap_or_else(Instant::now);
        self.snapshot_until(request, deadline)
    }

    /// Run one snapshot under the earlier of request and caller deadlines.
    pub fn snapshot_until(
        &self,
        request: &SnapshotWorkerRequest,
        caller_deadline: Instant,
    ) -> Result<PrivateSnapshot, SnapshotProcessError> {
        self.snapshot_inner(request, caller_deadline, None)
    }

    /// Run one snapshot while continuously checking a captured session/policy
    /// gate. Invalidation kills and reaps the read-only worker and discards all
    /// bytes received from it.
    pub fn snapshot_until_guarded(
        &self,
        request: &SnapshotWorkerRequest,
        caller_deadline: Instant,
        gate: &SessionEpochGate,
        captured_epoch: u64,
    ) -> Result<PrivateSnapshot, SnapshotProcessError> {
        if !gate.is_current(captured_epoch) {
            return Err(SnapshotProcessError::Cancelled);
        }
        self.snapshot_inner(request, caller_deadline, Some((gate, captured_epoch)))
    }

    fn snapshot_inner(
        &self,
        request: &SnapshotWorkerRequest,
        caller_deadline: Instant,
        guard: Option<(&SessionEpochGate, u64)>,
    ) -> Result<PrivateSnapshot, SnapshotProcessError> {
        validate_request(request)?;
        let request_deadline = Instant::now()
            .checked_add(request.limits.deadline)
            .unwrap_or_else(Instant::now);
        let deadline = caller_deadline.min(request_deadline);
        if Instant::now() >= deadline {
            return Err(SnapshotProcessError::Deadline);
        }
        let mut child = spawn_worker(&self.worker_path)?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or(SnapshotProcessError::WorkerFailed)?;
        let stdout = child
            .stdout
            .take()
            .ok_or(SnapshotProcessError::WorkerFailed)?;
        if write_request(&mut stdin, request).is_err() {
            terminate(&mut child);
            return Err(SnapshotProcessError::WorkerFailed);
        }
        drop(stdin);

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bounded = stdout.take((MAX_PRIVATE_REPLY + 1) as u64);
            let mut bytes = Vec::new();
            let result = bounded.read_to_end(&mut bytes).map(|_| bytes);
            let _ = tx.send(result);
        });
        let bytes = loop {
            if guard.is_some_and(|(gate, captured)| !gate.is_current(captured)) {
                terminate(&mut child);
                return Err(SnapshotProcessError::Cancelled);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                terminate(&mut child);
                return Err(SnapshotProcessError::Deadline);
            }
            match rx.recv_timeout(remaining.min(Duration::from_millis(20))) {
                Ok(Ok(bytes)) => break bytes,
                Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    terminate(&mut child);
                    return Err(SnapshotProcessError::WorkerFailed);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        };
        let status = child
            .wait()
            .map_err(|_| SnapshotProcessError::WorkerFailed)?;
        if !status.success() {
            return Err(SnapshotProcessError::WorkerFailed);
        }
        if bytes.len() > MAX_PRIVATE_REPLY {
            return Err(SnapshotProcessError::Malformed);
        }
        decode_snapshot(&bytes, request)
    }
}

fn spawn_worker(path: &Path) -> Result<Child, SnapshotProcessError> {
    Command::new(path)
        .arg(SNAPSHOT_MODE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| SnapshotProcessError::WorkerFailed)
}

fn terminate(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn validate_request(request: &SnapshotWorkerRequest) -> Result<(), SnapshotProcessError> {
    if request.application.bus_name() != request.top_level.bus_name()
        || request.limits.max_depth > MAX_DEPTH
        || request.limits.max_nodes == 0
        || request.limits.max_nodes > MAX_NODES
        || request.limits.max_value_bytes > MAX_VALUE_BYTES
        || request.limits.max_serialized_bytes == 0
        || request.limits.max_serialized_bytes > MAX_SERIALIZED_BYTES
        || request.limits.deadline.is_zero()
        || request.limits.deadline > MAX_DEADLINE
    {
        return Err(SnapshotProcessError::Malformed);
    }
    Ok(())
}

fn build_private_snapshot(
    provider: &crate::LinuxAtspiProvider,
    limits: SnapshotLimits,
) -> PrivateSnapshot {
    let started = Instant::now();
    let mut stack = vec![(provider.root(), 0_u8, None::<String>)];
    let mut visited = HashSet::new();
    let mut nodes = Vec::new();
    let mut estimated_bytes = 0_usize;
    let mut truncated_reason = None;

    while let Some((node, depth, parent_key)) = stack.pop() {
        if started.elapsed() >= limits.deadline {
            truncated_reason = Some(TruncatedReason::Deadline);
            break;
        }
        if nodes.len() >= limits.max_nodes {
            truncated_reason = Some(TruncatedReason::NodeCount);
            break;
        }
        if !visited.insert(node.clone()) {
            truncated_reason = Some(TruncatedReason::Cycle);
            break;
        }
        if depth > limits.max_depth {
            truncated_reason.get_or_insert(TruncatedReason::Depth);
            continue;
        }
        let description = match provider.describe(&node) {
            Ok(value) => value,
            Err(_) => {
                truncated_reason = Some(TruncatedReason::ProviderFailure);
                break;
            }
        };
        let value = if description.protected {
            None
        } else {
            match provider.read_public_value(&node) {
                Ok(value) => value
                    .as_deref()
                    .map(|value| PublicValue::bounded(value, limits.max_value_bytes)),
                Err(_) => {
                    truncated_reason = Some(TruncatedReason::ProviderFailure);
                    break;
                }
            }
        };
        let estimated = description.role.len()
            + description.name.as_ref().map_or(0, String::len)
            + value.as_ref().map_or(0, |value| value.as_str().len())
            + description.states.iter().map(String::len).sum::<usize>()
            + description
                .actions
                .iter()
                .map(|action| {
                    action.provider_key.len() + action.label.as_ref().map_or(0, String::len) + 16
                })
                .sum::<usize>()
            + 256;
        if estimated_bytes.saturating_add(estimated) > limits.max_serialized_bytes {
            truncated_reason = Some(TruncatedReason::ByteBudget);
            break;
        }
        let target = match provider.worker_target(&node) {
            Ok(value) => value,
            Err(_) => {
                truncated_reason = Some(TruncatedReason::ProviderFailure);
                break;
            }
        };
        let children = match provider.children(&node) {
            Ok(value) => value,
            Err(_) => {
                truncated_reason = Some(TruncatedReason::ProviderFailure);
                break;
            }
        };
        if depth == limits.max_depth && !children.is_empty() {
            truncated_reason.get_or_insert(TruncatedReason::Depth);
        } else {
            for child in children.into_iter().rev() {
                stack.push((child, depth.saturating_add(1), Some(node.0.clone())));
            }
        }
        estimated_bytes += estimated;
        nodes.push(PrivateSnapshotNode {
            node_key: node.0,
            parent_key,
            depth,
            target,
            role: description.role,
            name: description.name,
            states: description.states,
            protected: description.protected,
            value,
            actions: description.actions,
        });
    }
    PrivateSnapshot {
        complete: truncated_reason.is_none() && stack.is_empty(),
        truncated_reason,
        nodes,
    }
}

fn write_request(writer: &mut impl Write, request: &SnapshotWorkerRequest) -> io::Result<()> {
    write_object(writer, &request.application)?;
    write_object(writer, &request.top_level)?;
    writer.write_all(&[request.limits.max_depth])?;
    write_u32(writer, request.limits.max_nodes)?;
    write_u32(writer, request.limits.max_value_bytes)?;
    write_u32(writer, request.limits.max_serialized_bytes)?;
    let millis = u64::try_from(request.limits.deadline.as_millis())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "deadline too large"))?;
    writer.write_all(&millis.to_be_bytes())?;
    writer.flush()
}

fn read_request(reader: &mut impl Read) -> Result<SnapshotWorkerRequest, SnapshotProcessError> {
    let application = read_object(reader)?;
    let top_level = read_object(reader)?;
    let max_depth = read_u8(reader)?;
    let max_nodes = read_u32(reader)?;
    let max_value_bytes = read_u32(reader)?;
    let max_serialized_bytes = read_u32(reader)?;
    let mut raw_deadline = [0_u8; 8];
    reader
        .read_exact(&mut raw_deadline)
        .map_err(|_| SnapshotProcessError::Malformed)?;
    let request = SnapshotWorkerRequest {
        application,
        top_level,
        limits: SnapshotLimits {
            max_depth,
            max_nodes,
            max_value_bytes,
            max_serialized_bytes,
            deadline: Duration::from_millis(u64::from_be_bytes(raw_deadline)),
        },
    };
    validate_request(&request)?;
    Ok(request)
}

fn encode_snapshot(snapshot: &PrivateSnapshot) -> Result<Vec<u8>, SnapshotProcessError> {
    let mut output = Vec::new();
    output.push(u8::from(snapshot.complete));
    output.push(encode_reason(snapshot.truncated_reason));
    write_u32(&mut output, snapshot.nodes.len()).map_err(|_| SnapshotProcessError::Malformed)?;
    for node in &snapshot.nodes {
        write_string(&mut output, &node.node_key).map_err(|_| SnapshotProcessError::Malformed)?;
        write_optional_string(&mut output, node.parent_key.as_deref())?;
        output.push(node.depth);
        write_object(&mut output, &node.target).map_err(|_| SnapshotProcessError::Malformed)?;
        write_string(&mut output, &node.role).map_err(|_| SnapshotProcessError::Malformed)?;
        write_optional_string(&mut output, node.name.as_deref())?;
        write_u32(&mut output, node.states.len()).map_err(|_| SnapshotProcessError::Malformed)?;
        for state in &node.states {
            write_string(&mut output, state).map_err(|_| SnapshotProcessError::Malformed)?;
        }
        output.push(u8::from(node.protected));
        write_optional_string(&mut output, node.value.as_ref().map(PublicValue::as_str))?;
        write_u32(&mut output, node.actions.len()).map_err(|_| SnapshotProcessError::Malformed)?;
        for action in &node.actions {
            write_string(&mut output, &action.provider_key)
                .map_err(|_| SnapshotProcessError::Malformed)?;
            output.push(encode_action(action.kind));
            write_optional_string(&mut output, action.label.as_deref())?;
        }
        if output.len() > MAX_PRIVATE_REPLY {
            return Err(SnapshotProcessError::Malformed);
        }
    }
    Ok(output)
}

fn decode_snapshot(
    bytes: &[u8],
    request: &SnapshotWorkerRequest,
) -> Result<PrivateSnapshot, SnapshotProcessError> {
    let mut reader = bytes;
    let complete = read_bool(&mut reader)?;
    let truncated_reason = decode_reason(read_u8(&mut reader)?)?;
    if complete == truncated_reason.is_some() {
        return Err(SnapshotProcessError::Malformed);
    }
    let count = read_u32(&mut reader)?;
    if count > request.limits.max_nodes {
        return Err(SnapshotProcessError::Malformed);
    }
    let mut nodes = Vec::with_capacity(count);
    let mut keys = HashSet::new();
    for index in 0..count {
        let node_key = read_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?;
        if node_key.is_empty() || !keys.insert(node_key.clone()) {
            return Err(SnapshotProcessError::Malformed);
        }
        let parent_key = read_optional_string(&mut reader)?;
        let depth = read_u8(&mut reader)?;
        if depth > request.limits.max_depth
            || (index == 0) != parent_key.is_none()
            || parent_key
                .as_ref()
                .is_some_and(|parent| !keys.contains(parent))
        {
            return Err(SnapshotProcessError::Malformed);
        }
        let target = read_object(&mut reader)?;
        if target.bus_name() != request.application.bus_name() {
            return Err(SnapshotProcessError::Malformed);
        }
        let role = read_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?;
        let name = read_optional_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?;
        let state_count = read_u32(&mut reader)?;
        if state_count > 128 {
            return Err(SnapshotProcessError::Malformed);
        }
        let mut states = BTreeSet::new();
        for _ in 0..state_count {
            states.insert(read_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?);
        }
        let protected = read_bool(&mut reader)?;
        let value = read_optional_string(&mut reader)?
            .map(|value| PublicValue::bounded(&value, request.limits.max_value_bytes));
        if protected && value.is_some() {
            return Err(SnapshotProcessError::Malformed);
        }
        let action_count = read_u32(&mut reader)?;
        if action_count > 1_002 {
            return Err(SnapshotProcessError::Malformed);
        }
        let mut actions = Vec::with_capacity(action_count);
        for _ in 0..action_count {
            actions.push(PublishedProviderAction {
                provider_key: read_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?,
                kind: decode_action(read_u8(&mut reader)?)?,
                label: read_optional_bounded_string(&mut reader, MAX_PROVIDER_FIELD_BYTES)?,
            });
        }
        nodes.push(PrivateSnapshotNode {
            node_key,
            parent_key,
            depth,
            target,
            role,
            name,
            states,
            protected,
            value,
            actions,
        });
    }
    if !reader.is_empty() {
        return Err(SnapshotProcessError::Malformed);
    }
    Ok(PrivateSnapshot {
        nodes,
        complete,
        truncated_reason,
    })
}

fn write_object(writer: &mut impl Write, object: &AtspiObjectRef) -> io::Result<()> {
    write_string(writer, object.bus_name())?;
    write_string(writer, object.object_path())
}

fn read_object(reader: &mut impl Read) -> Result<AtspiObjectRef, SnapshotProcessError> {
    AtspiObjectRef::new(read_string(reader)?, read_string(reader)?)
        .map_err(|_| SnapshotProcessError::Malformed)
}

fn write_string(writer: &mut impl Write, value: &str) -> io::Result<()> {
    write_u32(writer, value.len())?;
    writer.write_all(value.as_bytes())
}

fn read_string(reader: &mut impl Read) -> Result<String, SnapshotProcessError> {
    let length = read_u32(reader)?;
    if length > MAX_PRIVATE_FIELD {
        return Err(SnapshotProcessError::Malformed);
    }
    let mut value = vec![0_u8; length];
    reader
        .read_exact(&mut value)
        .map_err(|_| SnapshotProcessError::Malformed)?;
    String::from_utf8(value).map_err(|_| SnapshotProcessError::Malformed)
}

fn read_bounded_string(
    reader: &mut impl Read,
    maximum: usize,
) -> Result<String, SnapshotProcessError> {
    let value = read_string(reader)?;
    (value.len() <= maximum)
        .then_some(value)
        .ok_or(SnapshotProcessError::Malformed)
}

fn write_optional_string(
    writer: &mut impl Write,
    value: Option<&str>,
) -> Result<(), SnapshotProcessError> {
    writer
        .write_all(&[u8::from(value.is_some())])
        .map_err(|_| SnapshotProcessError::WorkerFailed)?;
    if let Some(value) = value {
        write_string(writer, value).map_err(|_| SnapshotProcessError::WorkerFailed)?;
    }
    Ok(())
}

fn read_optional_string(reader: &mut impl Read) -> Result<Option<String>, SnapshotProcessError> {
    match read_u8(reader)? {
        0 => Ok(None),
        1 => read_string(reader).map(Some),
        _ => Err(SnapshotProcessError::Malformed),
    }
}

fn read_optional_bounded_string(
    reader: &mut impl Read,
    maximum: usize,
) -> Result<Option<String>, SnapshotProcessError> {
    match read_u8(reader)? {
        0 => Ok(None),
        1 => read_bounded_string(reader, maximum).map(Some),
        _ => Err(SnapshotProcessError::Malformed),
    }
}

fn write_u32(writer: &mut impl Write, value: usize) -> io::Result<()> {
    let value = u32::try_from(value)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "value too large"))?;
    writer.write_all(&value.to_be_bytes())
}

fn read_u32(reader: &mut impl Read) -> Result<usize, SnapshotProcessError> {
    let mut bytes = [0_u8; 4];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| SnapshotProcessError::Malformed)?;
    Ok(u32::from_be_bytes(bytes) as usize)
}

fn read_u8(reader: &mut impl Read) -> Result<u8, SnapshotProcessError> {
    let mut byte = [0_u8; 1];
    reader
        .read_exact(&mut byte)
        .map_err(|_| SnapshotProcessError::Malformed)?;
    Ok(byte[0])
}

fn read_bool(reader: &mut impl Read) -> Result<bool, SnapshotProcessError> {
    match read_u8(reader)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(SnapshotProcessError::Malformed),
    }
}

const fn encode_action(kind: ActionKind) -> u8 {
    match kind {
        ActionKind::Invoke => 1,
        ActionKind::SetText => 2,
        ActionKind::Clear => 3,
        ActionKind::Select => 4,
    }
}

fn decode_action(value: u8) -> Result<ActionKind, SnapshotProcessError> {
    match value {
        1 => Ok(ActionKind::Invoke),
        2 => Ok(ActionKind::SetText),
        3 => Ok(ActionKind::Clear),
        4 => Ok(ActionKind::Select),
        _ => Err(SnapshotProcessError::Malformed),
    }
}

const fn encode_reason(reason: Option<TruncatedReason>) -> u8 {
    match reason {
        None => 0,
        Some(TruncatedReason::Depth) => 1,
        Some(TruncatedReason::NodeCount) => 2,
        Some(TruncatedReason::ByteBudget) => 3,
        Some(TruncatedReason::Deadline) => 4,
        Some(TruncatedReason::ProviderFailure) => 5,
        Some(TruncatedReason::Cycle) => 6,
    }
}

fn decode_reason(value: u8) -> Result<Option<TruncatedReason>, SnapshotProcessError> {
    match value {
        0 => Ok(None),
        1 => Ok(Some(TruncatedReason::Depth)),
        2 => Ok(Some(TruncatedReason::NodeCount)),
        3 => Ok(Some(TruncatedReason::ByteBudget)),
        4 => Ok(Some(TruncatedReason::Deadline)),
        5 => Ok(Some(TruncatedReason::ProviderFailure)),
        6 => Ok(Some(TruncatedReason::Cycle)),
        _ => Err(SnapshotProcessError::Malformed),
    }
}

#[doc(hidden)]
pub fn snapshot_worker_main() -> Result<(), SnapshotProcessError> {
    let request = read_request(&mut io::stdin().lock())?;
    let bus = LinuxAtspiBus::discover(LinuxAtspiLimits::default())
        .map_err(|_| SnapshotProcessError::WorkerFailed)?;
    let provider = bus
        .provider_for_binding(&request.application, &request.top_level)
        .map_err(|_| SnapshotProcessError::WorkerFailed)?;
    let snapshot = build_private_snapshot(&provider, request.limits);
    let encoded = encode_snapshot(&snapshot)?;
    io::stdout()
        .lock()
        .write_all(&encoded)
        .and_then(|()| io::stdout().lock().flush())
        .map_err(|_| SnapshotProcessError::WorkerFailed)
}

impl From<ProviderError> for SnapshotProcessError {
    fn from(_: ProviderError) -> Self {
        Self::WorkerFailed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn request() -> SnapshotWorkerRequest {
        SnapshotWorkerRequest {
            application: AtspiObjectRef::new(":1.2", "/app").unwrap(),
            top_level: AtspiObjectRef::new(":1.2", "/top").unwrap(),
            limits: SnapshotLimits::default(),
        }
    }

    fn fixture_snapshot() -> PrivateSnapshot {
        PrivateSnapshot {
            complete: true,
            truncated_reason: None,
            nodes: vec![PrivateSnapshotNode {
                node_key: "atspi-node-1".into(),
                parent_key: None,
                depth: 0,
                target: AtspiObjectRef::new(":1.2", "/top").unwrap(),
                role: "window".into(),
                name: Some("Fixture".into()),
                states: BTreeSet::from(["enabled".into()]),
                protected: false,
                value: Some(PublicValue::bounded("public", 4_096)),
                actions: vec![PublishedProviderAction {
                    provider_key: "action:0:0123456789abcdef".into(),
                    kind: ActionKind::Invoke,
                    label: Some("press".into()),
                }],
            }],
        }
    }

    fn fixture_worker(body: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "deskbot-snapshot-fixture-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    #[test]
    fn private_snapshot_round_trip_is_exact_and_bounded() {
        let fixture = fixture_snapshot();
        let encoded = encode_snapshot(&fixture).unwrap();
        assert_eq!(decode_snapshot(&encoded, &request()).unwrap(), fixture);
        assert!(encoded.len() < MAX_PRIVATE_REPLY);
    }

    #[test]
    fn protected_value_and_wrong_application_are_rejected() {
        let mut fixture = fixture_snapshot();
        fixture.nodes[0].protected = true;
        let encoded = encode_snapshot(&fixture).unwrap();
        assert_eq!(
            decode_snapshot(&encoded, &request()),
            Err(SnapshotProcessError::Malformed)
        );

        let mut fixture = fixture_snapshot();
        fixture.nodes[0].target = AtspiObjectRef::new(":1.3", "/top").unwrap();
        let encoded = encode_snapshot(&fixture).unwrap();
        assert_eq!(
            decode_snapshot(&encoded, &request()),
            Err(SnapshotProcessError::Malformed)
        );
    }

    #[test]
    fn malformed_tree_and_trailing_bytes_are_rejected() {
        let mut fixture = fixture_snapshot();
        fixture.nodes[0].parent_key = Some("missing".into());
        let encoded = encode_snapshot(&fixture).unwrap();
        assert_eq!(
            decode_snapshot(&encoded, &request()),
            Err(SnapshotProcessError::Malformed)
        );

        let mut encoded = encode_snapshot(&fixture_snapshot()).unwrap();
        encoded.push(0);
        assert_eq!(
            decode_snapshot(&encoded, &request()),
            Err(SnapshotProcessError::Malformed)
        );
    }

    #[test]
    fn invalid_limits_fail_before_spawn() {
        let runner = KillableSnapshotRunner::new("/definitely/not/a/worker");
        let mut invalid = request();
        invalid.limits.max_nodes = MAX_NODES + 1;
        assert_eq!(
            runner.snapshot(&invalid),
            Err(SnapshotProcessError::Malformed)
        );
    }

    #[test]
    fn hung_snapshot_worker_is_killed_at_deadline() {
        let worker = fixture_worker("cat > /dev/null; exec sleep 30");
        let runner = KillableSnapshotRunner::new(&worker);
        let mut bounded = request();
        bounded.limits.deadline = Duration::from_millis(50);
        let started = Instant::now();
        assert_eq!(
            runner.snapshot(&bounded),
            Err(SnapshotProcessError::Deadline)
        );
        assert!(started.elapsed() < Duration::from_secs(1));
        fs::remove_file(worker).unwrap();
    }

    #[test]
    fn oversized_worker_reply_is_rejected() {
        let worker = fixture_worker("cat > /dev/null; head -c 1048577 /dev/zero");
        let runner = KillableSnapshotRunner::new(&worker);
        assert_eq!(
            runner.snapshot(&request()),
            Err(SnapshotProcessError::Malformed)
        );
        fs::remove_file(worker).unwrap();
    }

    #[test]
    fn invalidated_gate_kills_snapshot_worker_and_discards_reply() {
        let worker = fixture_worker("cat > /dev/null; exec sleep 30");
        let runner = KillableSnapshotRunner::new(&worker);
        let gate = SessionEpochGate::new(1);
        let captured = gate.capture();
        let invalidator = gate.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            invalidator.invalidate();
        });
        assert_eq!(
            runner.snapshot_until_guarded(
                &request(),
                Instant::now() + Duration::from_secs(1),
                &gate,
                captured,
            ),
            Err(SnapshotProcessError::Cancelled)
        );
        fs::remove_file(worker).unwrap();
    }
}
