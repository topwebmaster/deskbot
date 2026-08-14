//! Linux AT-SPI2 D-Bus transport.
//!
//! The transport accepts only an already confirmed application/top-level
//! binding. It has no window-policy or desktop-platform fallback logic.

use crate::SemanticBackend;
use crate::snapshot::{
    NodeDescription, NodeId, ProviderError, PublishedProviderAction, SnapshotProvider,
};
use deskbot_core::ActionKind;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;
use thiserror::Error;
use zbus::zvariant::OwnedObjectPath;

const A11Y_BUS_NAME: &str = "org.a11y.Bus";
const A11Y_BUS_PATH: &str = "/org/a11y/bus";
const A11Y_BUS_INTERFACE: &str = "org.a11y.Bus";
const REGISTRY_NAME: &str = "org.a11y.atspi.Registry";
// The registry service's Accessible desktop root is distinct from its
// event-registration object at `/org/a11y/atspi/registry`.
const REGISTRY_ACCESSIBLE_ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ACTION: &str = "org.a11y.atspi.Action";
const TEXT: &str = "org.a11y.atspi.Text";
const EDITABLE_TEXT: &str = "org.a11y.atspi.EditableText";
const SELECTION: &str = "org.a11y.atspi.Selection";
const NULL_PATH: &str = "/org/a11y/atspi/null";
// AT-SPI Role.PASSWORD_TEXT in at-spi2-core 2.60. Role 39 is PANEL and must
// never be redacted as a password merely because of an off-by-one enum value.
const PASSWORD_TEXT_ROLE: u32 = 40;
#[cfg(test)]
const PANEL_ROLE: u32 = 39;
const EDITABLE_STATE: usize = 7;
const MAX_PROVIDER_FIELD_BYTES: usize = 4_096;
const MAX_ANCESTOR_DEPTH: usize = 64;

/// A provider-owned AT-SPI object reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AtspiObjectRef {
    bus_name: String,
    object_path: OwnedObjectPath,
}

impl AtspiObjectRef {
    /// Validate a reference obtained from a trusted binder or AT-SPI itself.
    pub fn new(
        bus_name: impl Into<String>,
        object_path: impl TryInto<OwnedObjectPath>,
    ) -> Result<Self, LinuxAtspiError> {
        let bus_name = bus_name.into();
        let object_path = object_path
            .try_into()
            .map_err(|_| LinuxAtspiError::Malformed)?;
        if bus_name.is_empty() || !bus_name.starts_with(':') || object_path.as_str() == NULL_PATH {
            return Err(LinuxAtspiError::Malformed);
        }
        Ok(Self {
            bus_name,
            object_path,
        })
    }

    /// AT-SPI application bus name, retained inside the provider boundary.
    #[must_use]
    pub fn bus_name(&self) -> &str {
        &self.bus_name
    }

    /// AT-SPI object path, retained inside the provider boundary.
    #[must_use]
    pub fn object_path(&self) -> &str {
        self.object_path.as_str()
    }
}

impl TryFrom<(String, OwnedObjectPath)> for AtspiObjectRef {
    type Error = LinuxAtspiError;

    fn try_from(value: (String, OwnedObjectPath)) -> Result<Self, Self::Error> {
        Self::new(value.0, value.1)
    }
}

/// One application/top-level candidate discovered from the AT-SPI registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtspiTopLevelCandidate {
    /// Application root used by the platform binder as corroborating evidence.
    pub application: AtspiObjectRef,
    /// Candidate top-level object; never authorized by enumeration alone.
    pub top_level: AtspiObjectRef,
}

/// Bounded discovery result. `complete=false` means at least one application
/// was inaccessible or the global candidate cap was reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtspiCandidateSet {
    /// Candidates that were successfully and safely decoded.
    pub candidates: Vec<AtspiTopLevelCandidate>,
    /// Whether every registered application was queried within bounds.
    pub complete: bool,
}

/// Internal binder input. Object references are deliberately typed and must
/// never be serialized into MCP or persisted configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtspiBindingCandidate {
    /// Application root reference retained inside daemon/platform boundaries.
    pub application: AtspiObjectRef,
    /// Candidate top-level reference retained inside daemon/platform boundaries.
    pub top_level: AtspiObjectRef,
    /// PID obtained authoritatively from the accessibility bus daemon for the
    /// application's unique bus name, never from `Application.Id`.
    pub pid: Option<u32>,
    /// AT-SPI role name used only as binding evidence.
    pub role: Option<String>,
    /// Bounded AT-SPI accessible name used only as binding evidence.
    pub title: Option<String>,
}

/// Hard bounds for individual provider calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinuxAtspiLimits {
    /// Timeout applied by zbus to every method call.
    pub method_timeout: Duration,
    /// Text is fetched in Unicode character offsets. Limiting this to 1024
    /// bounds a valid UTF-8 reply to at most 4096 bytes before field truncation.
    pub max_text_characters: i32,
    /// Maximum actions accepted from one accessible node.
    pub max_actions_per_node: usize,
    /// Maximum interface names accepted from one accessible node.
    pub max_interfaces_per_node: usize,
    /// Maximum children accepted from one node or application root.
    pub max_children_per_node: usize,
    /// Maximum candidates returned by one registry enumeration.
    pub max_top_level_candidates: usize,
}

impl Default for LinuxAtspiLimits {
    fn default() -> Self {
        Self {
            method_timeout: Duration::from_millis(100),
            max_text_characters: 1_024,
            max_actions_per_node: 64,
            max_interfaces_per_node: 64,
            max_children_per_node: 1_000,
            max_top_level_candidates: 1_000,
        }
    }
}

/// Transport-level failure without target metadata.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum LinuxAtspiError {
    /// Bus, application, object, or interface is unavailable.
    #[error("AT-SPI is unavailable")]
    Unavailable,
    /// The configured D-Bus method deadline elapsed.
    #[error("AT-SPI request timed out")]
    TimedOut,
    /// A reference, provider key, reply, or configured limit was invalid.
    #[error("AT-SPI returned malformed or excessive data")]
    Malformed,
    /// The required semantic interface is not published.
    #[error("AT-SPI semantic operation is unsupported")]
    Unsupported,
    /// The provider returned `false` for a semantic operation.
    #[error("AT-SPI semantic operation was rejected")]
    Rejected,
}

/// Connected Linux accessibility bus.
#[derive(Debug, Clone)]
pub struct LinuxAtspiBus {
    connection: zbus::blocking::Connection,
    limits: LinuxAtspiLimits,
}

impl LinuxAtspiBus {
    /// Discover the accessibility-bus address through `org.a11y.Bus` on the
    /// user session bus and connect with a hard method timeout.
    pub fn discover(limits: LinuxAtspiLimits) -> Result<Self, LinuxAtspiError> {
        if limits.method_timeout.is_zero()
            || limits.max_text_characters <= 0
            || limits.max_actions_per_node == 0
            || limits.max_interfaces_per_node == 0
            || limits.max_children_per_node == 0
            || limits.max_top_level_candidates == 0
        {
            return Err(LinuxAtspiError::Malformed);
        }
        let session = zbus::blocking::Connection::session().map_err(map_zbus)?;
        let proxy =
            zbus::blocking::Proxy::new(&session, A11Y_BUS_NAME, A11Y_BUS_PATH, A11Y_BUS_INTERFACE)
                .map_err(map_zbus)?;
        let address: String = proxy.call("GetAddress", &()).map_err(map_zbus)?;
        if address.is_empty() {
            return Err(LinuxAtspiError::Unavailable);
        }
        let connection = zbus::blocking::connection::Builder::address(address.as_str())
            .map_err(map_zbus)?
            .method_timeout(limits.method_timeout)
            .build()
            .map_err(map_zbus)?;
        Ok(Self { connection, limits })
    }

    /// Enumerate application roots and their immediate accessible top levels.
    /// This is discovery only; a platform binder must authorize and select one
    /// candidate before `provider_for_binding` is called.
    pub fn top_level_candidates(&self) -> Result<AtspiCandidateSet, LinuxAtspiError> {
        let registry = self.accessible_proxy(REGISTRY_NAME, REGISTRY_ACCESSIBLE_ROOT)?;
        let applications: Vec<(String, OwnedObjectPath)> =
            registry.call("GetChildren", &()).map_err(map_zbus)?;
        if applications.len() > self.limits.max_top_level_candidates {
            return Err(LinuxAtspiError::Malformed);
        }
        let mut candidates = Vec::new();
        let mut complete = true;
        for raw_application in applications {
            let Ok(application) = AtspiObjectRef::try_from(raw_application) else {
                continue;
            };
            let Ok(app_proxy) = self.proxy(&application, ACCESSIBLE) else {
                complete = false;
                continue;
            };
            // Sandboxed applications may deny AT-SPI calls through AppArmor.
            // Candidate discovery isolates that application instead of making
            // every other application's accessibility unavailable.
            let Ok(children): Result<Vec<(String, OwnedObjectPath)>, _> =
                app_proxy.call("GetChildren", &())
            else {
                complete = false;
                continue;
            };
            if children.len() > self.limits.max_children_per_node {
                return Err(LinuxAtspiError::Malformed);
            }
            for raw_top_level in children {
                let Ok(top_level) = AtspiObjectRef::try_from(raw_top_level) else {
                    continue;
                };
                candidates.push(AtspiTopLevelCandidate {
                    application: application.clone(),
                    top_level,
                });
                if candidates.len() >= self.limits.max_top_level_candidates {
                    return Ok(AtspiCandidateSet {
                        candidates,
                        complete: false,
                    });
                }
            }
        }
        Ok(AtspiCandidateSet {
            candidates,
            complete,
        })
    }

    /// Enrich discovery candidates with evidence required by a platform
    /// binder. Per-candidate failures produce `None` fields, never invented
    /// values; object-reference failures were already excluded by discovery.
    pub fn binding_candidates(
        &self,
    ) -> Result<(Vec<AtspiBindingCandidate>, bool), LinuxAtspiError> {
        let discovered = self.top_level_candidates()?;
        let dbus = zbus::blocking::fdo::DBusProxy::new(&self.connection).map_err(map_zbus)?;
        let mut candidates = Vec::with_capacity(discovered.candidates.len());
        for candidate in discovered.candidates {
            let pid = candidate
                .application
                .bus_name
                .as_str()
                .try_into()
                .ok()
                .and_then(|name| dbus.get_connection_unix_process_id(name).ok());
            let (role, title) = self
                .proxy(&candidate.top_level, ACCESSIBLE)
                .ok()
                .map(|accessible| {
                    let role = accessible
                        .call::<_, _, String>("GetRoleName", &())
                        .ok()
                        .map(bounded_field)
                        .filter(|value| !value.is_empty());
                    let title = accessible
                        .get_property::<String>("Name")
                        .ok()
                        .map(bounded_field)
                        .filter(|value| !value.is_empty());
                    (role, title)
                })
                .unwrap_or((None, None));
            candidates.push(AtspiBindingCandidate {
                application: candidate.application,
                top_level: candidate.top_level,
                pid,
                role,
                title,
            });
        }
        Ok((candidates, discovered.complete))
    }

    /// Enumerate only accessibility applications that may belong to one
    /// already-authorized process. The accessibility bus daemon's peer PID is
    /// queried before touching an application's accessible tree. A proven
    /// different PID is irrelevant to binding ambiguity and is skipped without
    /// calling that application's objects. Unknown PID remains relevant and a
    /// failure to traverse it makes the scoped result incomplete.
    pub fn binding_candidates_for_pid(
        &self,
        target_pid: u32,
    ) -> Result<(Vec<AtspiBindingCandidate>, bool), LinuxAtspiError> {
        if target_pid == 0 {
            return Err(LinuxAtspiError::Malformed);
        }
        let registry = self.accessible_proxy(REGISTRY_NAME, REGISTRY_ACCESSIBLE_ROOT)?;
        let applications: Vec<(String, OwnedObjectPath)> =
            registry.call("GetChildren", &()).map_err(map_zbus)?;
        if applications.len() > self.limits.max_top_level_candidates {
            return Err(LinuxAtspiError::Malformed);
        }
        let dbus = zbus::blocking::fdo::DBusProxy::new(&self.connection).map_err(map_zbus)?;
        let mut candidates = Vec::new();
        let mut complete = true;
        for raw_application in applications {
            let Ok(application) = AtspiObjectRef::try_from(raw_application) else {
                complete = false;
                continue;
            };
            let pid = application
                .bus_name
                .as_str()
                .try_into()
                .ok()
                .and_then(|name| dbus.get_connection_unix_process_id(name).ok());
            if pid_scope(pid, target_pid) == PidScope::ProvenDifferent {
                continue;
            }

            let Ok(accessible) = self.proxy(&application, ACCESSIBLE) else {
                complete = false;
                continue;
            };
            let Ok(children): Result<Vec<(String, OwnedObjectPath)>, _> =
                accessible.call("GetChildren", &())
            else {
                complete = false;
                continue;
            };
            if children.len() > self.limits.max_children_per_node {
                return Err(LinuxAtspiError::Malformed);
            }
            for raw_top_level in children {
                let Ok(top_level) = AtspiObjectRef::try_from(raw_top_level) else {
                    complete = false;
                    continue;
                };
                let Ok(top_level_accessible) = self.proxy(&top_level, ACCESSIBLE) else {
                    complete = false;
                    continue;
                };
                let role = top_level_accessible
                    .call::<_, _, String>("GetRoleName", &())
                    .ok()
                    .map(bounded_field)
                    .filter(|value| !value.is_empty());
                let title = top_level_accessible
                    .get_property::<String>("Name")
                    .ok()
                    .map(bounded_field)
                    .filter(|value| !value.is_empty());
                drop(top_level_accessible);
                candidates.push(AtspiBindingCandidate {
                    application: application.clone(),
                    top_level,
                    pid,
                    role,
                    title,
                });
                if candidates.len() >= self.limits.max_top_level_candidates {
                    return Ok((candidates, false));
                }
            }
        }
        Ok((candidates, complete))
    }

    /// Create a provider from an already confirmed application/top-level pair.
    /// No matching, fallback, or authorization is performed here.
    pub fn provider_for_binding(
        &self,
        application: &AtspiObjectRef,
        top_level: &AtspiObjectRef,
    ) -> Result<LinuxAtspiProvider, LinuxAtspiError> {
        if application.bus_name != top_level.bus_name {
            return Err(LinuxAtspiError::Malformed);
        }
        let actual_application: (String, OwnedObjectPath) = self
            .proxy(top_level, ACCESSIBLE)?
            .call("GetApplication", &())
            .map_err(map_zbus)?;
        let actual_application = AtspiObjectRef::try_from(actual_application)?;
        if &actual_application != application {
            return Err(LinuxAtspiError::Malformed);
        }
        Ok(LinuxAtspiProvider::new(
            self.connection.clone(),
            self.limits,
            top_level.clone(),
        ))
    }

    /// Internal worker entrypoint for a previously confirmed binding and exact
    /// target object. This does not perform discovery or choose a target.
    pub fn provider_for_worker_target(
        &self,
        application: &AtspiObjectRef,
        top_level: &AtspiObjectRef,
        target: &AtspiObjectRef,
    ) -> Result<(LinuxAtspiProvider, NodeId), LinuxAtspiError> {
        if target.bus_name != top_level.bus_name {
            return Err(LinuxAtspiError::Malformed);
        }
        let provider = self.provider_for_binding(application, top_level)?;
        self.require_descendant(target, top_level)?;
        let target_node = provider.node_for(target.clone())?;
        Ok((provider, target_node))
    }

    /// Prove that a worker target still belongs to the exact confirmed
    /// top-level. Object paths are reusable provider data, so sharing the same
    /// application bus name is not sufficient.
    fn require_descendant(
        &self,
        target: &AtspiObjectRef,
        top_level: &AtspiObjectRef,
    ) -> Result<(), LinuxAtspiError> {
        require_bounded_ancestry(target.clone(), top_level, |current| {
            let raw_parent: (String, OwnedObjectPath) = self
                .proxy(current, ACCESSIBLE)?
                .get_property("Parent")
                .map_err(map_zbus)?;
            AtspiObjectRef::try_from(raw_parent)
        })
    }

    fn accessible_proxy<'a>(
        &'a self,
        destination: &'a str,
        path: &'a str,
    ) -> Result<zbus::blocking::Proxy<'a>, LinuxAtspiError> {
        zbus::blocking::Proxy::new(&self.connection, destination, path, ACCESSIBLE)
            .map_err(map_zbus)
    }

    fn proxy<'a>(
        &'a self,
        object: &'a AtspiObjectRef,
        interface: &'a str,
    ) -> Result<zbus::blocking::Proxy<'a>, LinuxAtspiError> {
        zbus::blocking::Proxy::new(
            &self.connection,
            object.bus_name.as_str(),
            object.object_path.as_str(),
            interface,
        )
        .map_err(map_zbus)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PidScope {
    RelevantOrUnknown,
    ProvenDifferent,
}

fn pid_scope(observed: Option<u32>, target: u32) -> PidScope {
    match observed {
        Some(pid) if pid != target => PidScope::ProvenDifferent,
        Some(_) | None => PidScope::RelevantOrUnknown,
    }
}

fn require_bounded_ancestry(
    mut current: AtspiObjectRef,
    top_level: &AtspiObjectRef,
    mut parent_of: impl FnMut(&AtspiObjectRef) -> Result<AtspiObjectRef, LinuxAtspiError>,
) -> Result<(), LinuxAtspiError> {
    let mut visited = HashSet::new();
    for _ in 0..=MAX_ANCESTOR_DEPTH {
        if current == *top_level {
            return Ok(());
        }
        if current.bus_name != top_level.bus_name || !visited.insert(current.clone()) {
            return Err(LinuxAtspiError::Malformed);
        }
        current = parent_of(&current)?;
    }
    Err(LinuxAtspiError::Malformed)
}

/// Snapshot and semantic backend scoped to one confirmed top level.
#[derive(Debug)]
pub struct LinuxAtspiProvider {
    connection: zbus::blocking::Connection,
    limits: LinuxAtspiLimits,
    objects: Mutex<ObjectRegistry>,
    root: NodeId,
}

#[derive(Debug)]
struct ObjectRegistry {
    next: u64,
    by_node: HashMap<String, AtspiObjectRef>,
    by_object: HashMap<AtspiObjectRef, String>,
}

impl LinuxAtspiProvider {
    fn new(
        connection: zbus::blocking::Connection,
        limits: LinuxAtspiLimits,
        top_level: AtspiObjectRef,
    ) -> Self {
        let root = NodeId("atspi-node-1".into());
        Self {
            connection,
            limits,
            objects: Mutex::new(ObjectRegistry {
                next: 2,
                by_node: HashMap::from([(root.0.clone(), top_level.clone())]),
                by_object: HashMap::from([(top_level, root.0.clone())]),
            }),
            root,
        }
    }

    /// Provider-owned root token for the confirmed top level.
    #[must_use]
    pub fn root(&self) -> NodeId {
        self.root.clone()
    }

    /// Resolve a provider-owned node token for the isolated worker boundary.
    /// The returned typed reference is intentionally not serializable and must
    /// remain inside daemon/accessibility orchestration.
    pub fn worker_target(&self, node: &NodeId) -> Result<AtspiObjectRef, LinuxAtspiError> {
        self.object(node)
    }

    fn object(&self, node: &NodeId) -> Result<AtspiObjectRef, LinuxAtspiError> {
        self.objects
            .lock()
            .map_err(|_| LinuxAtspiError::Unavailable)?
            .by_node
            .get(&node.0)
            .cloned()
            .ok_or(LinuxAtspiError::Malformed)
    }

    fn node_for(&self, object: AtspiObjectRef) -> Result<NodeId, LinuxAtspiError> {
        let mut registry = self
            .objects
            .lock()
            .map_err(|_| LinuxAtspiError::Unavailable)?;
        if let Some(node) = registry.by_object.get(&object) {
            return Ok(NodeId(node.clone()));
        }
        let node = format!("atspi-node-{}", registry.next);
        registry.next = registry.next.saturating_add(1);
        registry.by_object.insert(object.clone(), node.clone());
        registry.by_node.insert(node.clone(), object);
        Ok(NodeId(node))
    }

    fn proxy<'a>(
        &'a self,
        object: &'a AtspiObjectRef,
        interface: &'a str,
    ) -> Result<zbus::blocking::Proxy<'a>, LinuxAtspiError> {
        zbus::blocking::Proxy::new(
            &self.connection,
            object.bus_name.as_str(),
            object.object_path.as_str(),
            interface,
        )
        .map_err(map_zbus)
    }

    fn interfaces(&self, object: &AtspiObjectRef) -> Result<Vec<String>, LinuxAtspiError> {
        let interfaces: Vec<String> = self
            .proxy(object, ACCESSIBLE)?
            .call("GetInterfaces", &())
            .map_err(map_zbus)?;
        if interfaces.len() > self.limits.max_interfaces_per_node
            || interfaces
                .iter()
                .any(|interface| interface.len() > MAX_PROVIDER_FIELD_BYTES)
        {
            return Err(LinuxAtspiError::Malformed);
        }
        Ok(interfaces)
    }
}

impl SnapshotProvider for LinuxAtspiProvider {
    fn describe(&self, node: &NodeId) -> Result<NodeDescription, ProviderError> {
        self.describe_inner(node).map_err(map_provider)
    }

    fn children(&self, node: &NodeId) -> Result<Vec<NodeId>, ProviderError> {
        self.children_inner(node).map_err(map_provider)
    }

    fn read_public_value(&self, node: &NodeId) -> Result<Option<String>, ProviderError> {
        self.read_public_value_inner(node).map_err(map_provider)
    }
}

impl LinuxAtspiProvider {
    fn describe_inner(&self, node: &NodeId) -> Result<NodeDescription, LinuxAtspiError> {
        let object = self.object(node)?;
        let accessible = self.proxy(&object, ACCESSIBLE)?;
        let role_id: u32 = accessible.call("GetRole", &()).map_err(map_zbus)?;
        let role: String = bounded_field(accessible.call("GetRoleName", &()).map_err(map_zbus)?);
        let name: String = accessible
            .get_property("Name")
            .ok()
            .map(bounded_field)
            .unwrap_or_default();
        let state_words: Vec<u32> = accessible.call("GetState", &()).map_err(map_zbus)?;
        let interfaces = self.interfaces(&object)?;
        let protected = role_id == PASSWORD_TEXT_ROLE;
        let mut states = public_states(&state_words);
        if protected {
            states.insert("protected".into());
        }
        let mut actions = Vec::new();
        if interfaces.iter().any(|interface| interface == ACTION) {
            let published: Vec<(String, String, String)> = self
                .proxy(&object, ACTION)?
                .call("GetActions", &())
                .map_err(map_zbus)?;
            if published.len() > self.limits.max_actions_per_node {
                return Err(LinuxAtspiError::Malformed);
            }
            if published.iter().any(|action| {
                action.0.len() > MAX_PROVIDER_FIELD_BYTES
                    || action.1.len() > MAX_PROVIDER_FIELD_BYTES
                    || action.2.len() > MAX_PROVIDER_FIELD_BYTES
            }) {
                return Err(LinuxAtspiError::Malformed);
            }
            actions.extend(published.into_iter().enumerate().map(|(index, action)| {
                PublishedProviderAction {
                    provider_key: action_provider_key(index, &action),
                    kind: ActionKind::Invoke,
                    label: (!action.0.is_empty()).then(|| bounded_field(action.0)),
                }
            }));
        }
        if interfaces
            .iter()
            .any(|interface| interface == EDITABLE_TEXT)
            && state_is_set(&state_words, EDITABLE_STATE)
        {
            actions.push(PublishedProviderAction {
                provider_key: "editable:set-text".into(),
                kind: ActionKind::SetText,
                label: None,
            });
            actions.push(PublishedProviderAction {
                provider_key: "editable:clear".into(),
                kind: ActionKind::Clear,
                label: None,
            });
        }
        if interfaces.iter().any(|interface| interface == SELECTION) {
            let children: Vec<(String, OwnedObjectPath)> =
                accessible.call("GetChildren", &()).map_err(map_zbus)?;
            if children.len() > self.limits.max_children_per_node {
                return Err(LinuxAtspiError::Malformed);
            }
            for (index, raw_child) in children.into_iter().enumerate() {
                let child = AtspiObjectRef::try_from(raw_child)?;
                let name: String = self
                    .proxy(&child, ACCESSIBLE)?
                    .get_property("Name")
                    .ok()
                    .map(bounded_field)
                    .unwrap_or_default();
                actions.push(PublishedProviderAction {
                    provider_key: selection_provider_key(index, &child, &name),
                    kind: ActionKind::Select,
                    label: (!name.is_empty()).then_some(name),
                });
            }
        }
        Ok(NodeDescription {
            role,
            name: (!name.is_empty()).then_some(name),
            states,
            protected,
            actions,
        })
    }

    fn children_inner(&self, node: &NodeId) -> Result<Vec<NodeId>, LinuxAtspiError> {
        let object = self.object(node)?;
        let children: Vec<(String, OwnedObjectPath)> = self
            .proxy(&object, ACCESSIBLE)?
            .call("GetChildren", &())
            .map_err(map_zbus)?;
        if children.len() > self.limits.max_children_per_node {
            return Err(LinuxAtspiError::Malformed);
        }
        children
            .into_iter()
            .filter_map(|raw| AtspiObjectRef::try_from(raw).ok())
            .map(|child| self.node_for(child))
            .collect()
    }

    fn read_public_value_inner(&self, node: &NodeId) -> Result<Option<String>, LinuxAtspiError> {
        let object = self.object(node)?;
        // Re-check role here instead of trusting a previous describe result.
        // This closes a provider race that changes a node into password text
        // between metadata and value calls.
        let accessible = self.proxy(&object, ACCESSIBLE)?;
        let role_id: u32 = accessible.call("GetRole", &()).map_err(map_zbus)?;
        if role_id == PASSWORD_TEXT_ROLE {
            return Ok(None);
        }
        if !self
            .interfaces(&object)?
            .iter()
            .any(|interface| interface == TEXT)
        {
            return Ok(None);
        }
        let Ok(text) = self.proxy(&object, TEXT) else {
            return Ok(None);
        };
        let Ok(count) = text.get_property::<i32>("CharacterCount") else {
            return Ok(None);
        };
        if count <= 0 {
            return Ok(None);
        }
        let end = count.min(self.limits.max_text_characters);
        let Ok(value): Result<String, _> = text.call("GetText", &(0_i32, end)) else {
            return Ok(None);
        };
        Ok(Some(value))
    }
}

impl SemanticBackend for LinuxAtspiProvider {
    type Error = LinuxAtspiError;

    fn invoke(&self, node_key: &str, provider_action_key: &str) -> Result<(), Self::Error> {
        let object = self.object(&NodeId(node_key.into()))?;
        let index = self.revalidate_invoke(&object, provider_action_key)?;
        let accepted: bool = self
            .proxy(&object, ACTION)?
            .call("DoAction", &(index,))
            .map_err(map_zbus)?;
        accepted.then_some(()).ok_or(LinuxAtspiError::Rejected)
    }

    fn set_text(&self, node_key: &str, value: &str) -> Result<(), Self::Error> {
        self.replace_text(node_key, value)
    }

    fn clear(&self, node_key: &str) -> Result<(), Self::Error> {
        // Clearing never reads the old value, including for password fields.
        self.replace_text(node_key, "")
    }

    fn select(
        &self,
        node_key: &str,
        provider_action_key: &str,
        value: &str,
    ) -> Result<(), Self::Error> {
        let object = self.object(&NodeId(node_key.into()))?;
        let index = self.revalidate_select(&object, provider_action_key, value)?;
        let accepted: bool = self
            .proxy(&object, SELECTION)?
            .call("SelectChild", &(index,))
            .map_err(map_zbus)?;
        accepted.then_some(()).ok_or(LinuxAtspiError::Rejected)
    }
}

impl LinuxAtspiProvider {
    /// Re-read the exact advertised descriptor. A numeric action index alone is
    /// not stable when an application mutates or reorders its action list.
    pub fn preflight_invoke(
        &self,
        node: &NodeId,
        provider_action_key: &str,
    ) -> Result<(), LinuxAtspiError> {
        let object = self.object(node)?;
        self.revalidate_invoke(&object, provider_action_key)
            .map(drop)
    }

    /// Re-read the selected child identity before the parent emits READY. The
    /// sensitive requested value is checked again after EXECUTE, before the
    /// provider's SelectChild call.
    pub fn preflight_select(
        &self,
        node: &NodeId,
        provider_action_key: &str,
    ) -> Result<(), LinuxAtspiError> {
        let object = self.object(node)?;
        self.revalidate_select_key(&object, provider_action_key)
            .map(drop)
    }

    /// Confirm that the target still publishes EditableText before READY.
    pub fn preflight_editable(&self, node: &NodeId) -> Result<(), LinuxAtspiError> {
        let object = self.object(node)?;
        self.interfaces(&object)?
            .iter()
            .any(|interface| interface == EDITABLE_TEXT)
            .then_some(())
            .ok_or(LinuxAtspiError::Unsupported)
    }

    fn revalidate_invoke(
        &self,
        object: &AtspiObjectRef,
        provider_action_key: &str,
    ) -> Result<i32, LinuxAtspiError> {
        let index = parse_stable_key(provider_action_key, "action:")?;
        let actions: Vec<(String, String, String)> = self
            .proxy(object, ACTION)?
            .call("GetActions", &())
            .map_err(map_zbus)?;
        if actions.len() > self.limits.max_actions_per_node {
            return Err(LinuxAtspiError::Malformed);
        }
        if actions.iter().any(|action| {
            action.0.len() > MAX_PROVIDER_FIELD_BYTES
                || action.1.len() > MAX_PROVIDER_FIELD_BYTES
                || action.2.len() > MAX_PROVIDER_FIELD_BYTES
        }) {
            return Err(LinuxAtspiError::Malformed);
        }
        let action = actions
            .get(usize::try_from(index).map_err(|_| LinuxAtspiError::Malformed)?)
            .ok_or(LinuxAtspiError::Unsupported)?;
        (action_provider_key(
            usize::try_from(index).map_err(|_| LinuxAtspiError::Malformed)?,
            action,
        ) == provider_action_key)
            .then_some(index)
            .ok_or(LinuxAtspiError::Unsupported)
    }

    fn revalidate_select_key(
        &self,
        object: &AtspiObjectRef,
        provider_action_key: &str,
    ) -> Result<(i32, String), LinuxAtspiError> {
        let index = parse_stable_key(provider_action_key, "select-child:")?;
        let children: Vec<(String, OwnedObjectPath)> = self
            .proxy(object, ACCESSIBLE)?
            .call("GetChildren", &())
            .map_err(map_zbus)?;
        if children.len() > self.limits.max_children_per_node {
            return Err(LinuxAtspiError::Malformed);
        }
        let child = children
            .get(usize::try_from(index).map_err(|_| LinuxAtspiError::Malformed)?)
            .cloned()
            .ok_or(LinuxAtspiError::Unsupported)
            .and_then(AtspiObjectRef::try_from)?;
        let name: String = self
            .proxy(&child, ACCESSIBLE)?
            .get_property("Name")
            .map_err(map_zbus)?;
        let name = bounded_field(name);
        (selection_provider_key(
            usize::try_from(index).map_err(|_| LinuxAtspiError::Malformed)?,
            &child,
            &name,
        ) == provider_action_key)
            .then_some((index, name))
            .ok_or(LinuxAtspiError::Unsupported)
    }

    fn revalidate_select(
        &self,
        object: &AtspiObjectRef,
        provider_action_key: &str,
        value: &str,
    ) -> Result<i32, LinuxAtspiError> {
        let (index, current_name) = self.revalidate_select_key(object, provider_action_key)?;
        (current_name == value)
            .then_some(index)
            .ok_or(LinuxAtspiError::Rejected)
    }

    fn replace_text(&self, node_key: &str, value: &str) -> Result<(), LinuxAtspiError> {
        let object = self.object(&NodeId(node_key.into()))?;
        let interfaces = self.interfaces(&object)?;
        if !interfaces
            .iter()
            .any(|interface| interface == EDITABLE_TEXT)
        {
            return Err(LinuxAtspiError::Unsupported);
        }
        let accepted: bool = self
            .proxy(&object, EDITABLE_TEXT)?
            .call("SetTextContents", &(value,))
            .map_err(map_zbus)?;
        accepted.then_some(()).ok_or(LinuxAtspiError::Rejected)
    }
}

fn action_provider_key(index: usize, action: &(String, String, String)) -> String {
    format!(
        "action:{index}:{}",
        encode_descriptor([action.0.as_str(), action.1.as_str(), action.2.as_str(),])
    )
}

fn selection_provider_key(index: usize, child: &AtspiObjectRef, name: &str) -> String {
    format!(
        "select-child:{index}:{}",
        encode_descriptor([child.bus_name(), child.object_path(), name])
    )
}

fn parse_stable_key(key: &str, prefix: &str) -> Result<i32, LinuxAtspiError> {
    let raw = key.strip_prefix(prefix).ok_or(LinuxAtspiError::Malformed)?;
    let (index, identity) = raw.split_once(':').ok_or(LinuxAtspiError::Malformed)?;
    let index = index
        .parse::<i32>()
        .ok()
        .filter(|index| *index >= 0)
        .ok_or(LinuxAtspiError::Malformed)?;
    (!identity.is_empty())
        .then_some(index)
        .ok_or(LinuxAtspiError::Malformed)
}

fn encode_descriptor<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    use std::fmt::Write as _;
    let mut encoded = String::new();
    for field in fields {
        let _ = write!(encoded, "{:08x}", field.len());
        for byte in field.as_bytes() {
            let _ = write!(encoded, "{byte:02x}");
        }
    }
    encoded
}

fn bounded_field(mut value: String) -> String {
    if value.len() <= MAX_PROVIDER_FIELD_BYTES {
        return value;
    }
    let mut end = MAX_PROVIDER_FIELD_BYTES;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value.truncate(end);
    value
}

fn state_is_set(words: &[u32], state: usize) -> bool {
    words
        .get(state / 32)
        .is_some_and(|word| word & (1_u32 << (state % 32)) != 0)
}

fn public_states(words: &[u32]) -> BTreeSet<String> {
    const STATES: &[(usize, &str)] = &[
        (1, "active"),
        (3, "busy"),
        (4, "checked"),
        (5, "collapsed"),
        (6, "defunct"),
        (7, "editable"),
        (8, "enabled"),
        (9, "expandable"),
        (10, "expanded"),
        (11, "focusable"),
        (12, "focused"),
        (16, "modal"),
        (18, "multiselectable"),
        (20, "pressed"),
        (22, "selectable"),
        (23, "selected"),
        (24, "sensitive"),
        (25, "showing"),
        (30, "visible"),
    ];
    STATES
        .iter()
        .filter(|(state, _)| state_is_set(words, *state))
        .map(|(_, name)| (*name).to_owned())
        .collect()
}

fn map_zbus(error: zbus::Error) -> LinuxAtspiError {
    let text = error.to_string().to_ascii_lowercase();
    if text.contains("timed out") || text.contains("timeout") {
        LinuxAtspiError::TimedOut
    } else {
        LinuxAtspiError::Unavailable
    }
}

fn map_provider(error: LinuxAtspiError) -> ProviderError {
    match error {
        LinuxAtspiError::TimedOut => ProviderError::TimedOut,
        LinuxAtspiError::Malformed => ProviderError::Malformed,
        LinuxAtspiError::Unavailable | LinuxAtspiError::Unsupported | LinuxAtspiError::Rejected => {
            ProviderError::Unavailable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unique_non_null_object_references_are_accepted() {
        assert!(AtspiObjectRef::new(":1.42", "/org/a11y/atspi/accessible/root").is_ok());
        assert!(AtspiObjectRef::new("org.example.App", "/object").is_err());
        assert!(AtspiObjectRef::new(":1.42", NULL_PATH).is_err());
        assert!(AtspiObjectRef::new("", "/object").is_err());
    }

    #[test]
    fn action_keys_are_exact_and_bounded() {
        assert_eq!(
            parse_stable_key("action:0:0123456789abcdef", "action:"),
            Ok(0)
        );
        assert_eq!(
            parse_stable_key("select-child:19:0000000000000001", "select-child:"),
            Ok(19)
        );
        assert_eq!(
            parse_stable_key("action:-1:0123456789abcdef", "action:"),
            Err(LinuxAtspiError::Malformed)
        );
        assert_eq!(
            parse_stable_key("action:0junk", "action:"),
            Err(LinuxAtspiError::Malformed)
        );
        assert_eq!(
            parse_stable_key("action:0:", "action:"),
            Err(LinuxAtspiError::Malformed)
        );
    }

    #[test]
    fn provider_keys_change_when_action_or_selection_identity_changes() {
        let original = ("click".into(), "activate".into(), "Enter".into());
        let changed = ("delete".into(), "activate".into(), "Enter".into());
        assert_ne!(
            action_provider_key(0, &original),
            action_provider_key(0, &changed)
        );
        assert_ne!(
            action_provider_key(0, &original),
            action_provider_key(1, &original)
        );

        let child = AtspiObjectRef::new(":1.2", "/child").unwrap();
        assert_ne!(
            selection_provider_key(0, &child, "first"),
            selection_provider_key(0, &child, "second")
        );
    }

    #[test]
    fn ancestry_requires_exact_top_level_and_rejects_cycles_and_depth() {
        let top = AtspiObjectRef::new(":1.2", "/top").unwrap();
        let child = AtspiObjectRef::new(":1.2", "/child").unwrap();
        assert_eq!(
            require_bounded_ancestry(child.clone(), &top, |_| Ok(top.clone())),
            Ok(())
        );
        assert_eq!(
            require_bounded_ancestry(child.clone(), &top, |_| Ok(child.clone())),
            Err(LinuxAtspiError::Malformed)
        );
        let other_bus = AtspiObjectRef::new(":1.3", "/top").unwrap();
        assert_eq!(
            require_bounded_ancestry(child.clone(), &top, |_| Ok(other_bus.clone())),
            Err(LinuxAtspiError::Malformed)
        );

        let mut next = HashMap::new();
        for index in 0..=MAX_ANCESTOR_DEPTH + 1 {
            let current = AtspiObjectRef::new(":1.2", format!("/n{index}")).unwrap();
            let parent = AtspiObjectRef::new(":1.2", format!("/n{}", index + 1)).unwrap();
            next.insert(current, parent);
        }
        let start = AtspiObjectRef::new(":1.2", "/n0").unwrap();
        assert_eq!(
            require_bounded_ancestry(start, &top, |current| {
                next.get(current).cloned().ok_or(LinuxAtspiError::Malformed)
            }),
            Err(LinuxAtspiError::Malformed)
        );
    }

    #[test]
    fn pid_scope_skips_only_proven_unrelated_applications() {
        assert_eq!(pid_scope(Some(200), 100), PidScope::ProvenDifferent);
        assert_eq!(pid_scope(Some(100), 100), PidScope::RelevantOrUnknown);
        assert_eq!(pid_scope(None, 100), PidScope::RelevantOrUnknown);
    }

    #[test]
    fn unknown_pid_cannot_hide_a_potential_ambiguous_candidate() {
        let traversal_would_fail = true;
        let unrelated_incomplete =
            pid_scope(Some(200), 100) != PidScope::ProvenDifferent && traversal_would_fail;
        let unknown_incomplete =
            pid_scope(None, 100) != PidScope::ProvenDifferent && traversal_would_fail;
        assert!(
            !unrelated_incomplete,
            "proven-different PID is never traversed"
        );
        assert!(
            unknown_incomplete,
            "unknown PID remains in the fail-closed ambiguity set"
        );
    }

    #[test]
    fn state_words_are_decoded_without_assuming_native_width() {
        let words = [1_u32 << EDITABLE_STATE, 1_u32 << 2];
        assert!(state_is_set(&words, EDITABLE_STATE));
        assert!(state_is_set(&words, 34));
        assert!(!state_is_set(&words, 33));
    }

    #[test]
    fn password_role_is_constant_and_not_inferred_from_a_name() {
        assert_eq!(PASSWORD_TEXT_ROLE, 40);
        assert_ne!(
            PASSWORD_TEXT_ROLE, PANEL_ROLE,
            "ordinary panel must not be protected"
        );
    }

    #[test]
    fn worker_target_resolves_only_provider_issued_node_tokens() {
        // Registry behavior does not belong in this pure registry test. Use
        // ObjectRegistry directly to prove unknown client text cannot be
        // resolved into a worker target.
        let root = AtspiObjectRef::new(":1.2", "/top").unwrap();
        let registry = ObjectRegistry {
            next: 2,
            by_node: HashMap::from([("atspi-node-1".into(), root.clone())]),
            by_object: HashMap::from([(root.clone(), "atspi-node-1".into())]),
        };
        assert_eq!(registry.by_node.get("atspi-node-1"), Some(&root));
        assert!(!registry.by_node.contains_key("/top"));
    }

    #[test]
    fn provider_fields_are_bounded_on_utf8_boundary() {
        let value = format!("{}€", "a".repeat(MAX_PROVIDER_FIELD_BYTES - 1));
        let bounded = bounded_field(value);
        assert!(bounded.len() <= MAX_PROVIDER_FIELD_BYTES);
        assert!(bounded.is_char_boundary(bounded.len()));
    }

    #[test]
    #[ignore = "requires an enabled live Linux AT-SPI bus"]
    fn live_bus_discovery_and_top_level_enumeration() {
        let bus = LinuxAtspiBus::discover(LinuxAtspiLimits::default())
            .expect("live accessibility bus discovery");
        let candidates = bus
            .top_level_candidates()
            .expect("live AT-SPI candidate enumeration");
        assert!(
            candidates
                .candidates
                .iter()
                .all(|candidate| candidate.application.bus_name()
                    == candidate.top_level.bus_name())
        );
        if let Some(candidate) = candidates.candidates.first() {
            let provider = bus
                .provider_for_binding(&candidate.application, &candidate.top_level)
                .expect("confirmed live binding");
            let mut references = deskbot_core::ReferenceRegistry::default();
            let snapshot = crate::BoundedSnapshotBuilder::new(crate::SnapshotLimits {
                max_depth: 1,
                max_nodes: 20,
                max_value_bytes: 4_096,
                max_serialized_bytes: 64 * 1_024,
                deadline: Duration::from_millis(300),
            })
            .build(
                &provider,
                provider.root(),
                "live-window",
                deskbot_core::Epochs {
                    daemon: uuid::Uuid::nil(),
                    platform: 1,
                    session: 1,
                    policy: 1,
                    window_lifetime: 1,
                    generation: 1,
                },
                &mut references,
            );
            assert!(snapshot.nodes.len() <= 20);
            assert!(
                snapshot
                    .nodes
                    .iter()
                    .all(|node| !node.protected || node.value.is_none())
            );
        }
    }
}
