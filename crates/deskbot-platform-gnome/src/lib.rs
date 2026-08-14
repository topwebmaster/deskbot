//! GNOME Shell 50 window provider and window-to-AT-SPI binder.
//!
//! The adapter consumes only the private `dev.deskbot.Shell1` protocol. Native
//! Mutter handles and D-Bus details do not escape as public Deskbot window IDs.

use async_trait::async_trait;
use deskbot_platform::{
    A11yBinding, A11yCandidate, BindingQuality, IdentityEvidence, PlatformError,
    PlatformWindowHandle, WindowA11yBinder, WindowProvider, WindowRecord, WindowSet,
};
use deskbot_protocol::WindowKind;
use serde::Deserialize;
use std::collections::BTreeMap;
use tokio::sync::RwLock;

const SHELL_SERVICE: &str = "dev.deskbot.Shell";
const SHELL_PATH: &str = "/dev/deskbot/Shell";
const SHELL_INTERFACE: &str = "dev.deskbot.Shell1";
const SHELL_PROTOCOL_VERSION: u16 = 1;

/// Minimal transport contract, separated to make provider conformance tests
/// independent of a running GNOME Shell session.
#[async_trait]
pub trait ShellApi: Send + Sync {
    /// Fetch one internally consistent inventory.
    async fn snapshot_json(&self) -> Result<String, PlatformError>;

    /// Ask Shell to activate a current opaque handle and verify focus.
    async fn activate(&self, window_id: &str) -> Result<bool, PlatformError>;

    /// Ask Shell to capture a screenshot of the window and return base64 PNG.
    async fn capture_window(&self, _window_id: &str) -> Result<String, PlatformError> {
        Err(PlatformError::Unavailable)
    }
}

/// Session-bus implementation of [`ShellApi`].
pub struct DbusShellApi {
    connection: zbus::Connection,
}

impl DbusShellApi {
    /// Connect to the current user's session bus.
    pub async fn connect() -> Result<Self, PlatformError> {
        let connection = zbus::Connection::session()
            .await
            .map_err(|_| PlatformError::Unavailable)?;
        verify_shell_owner(&connection).await?;
        Ok(Self { connection })
    }

    async fn proxy(&self) -> Result<zbus::Proxy<'_>, PlatformError> {
        zbus::Proxy::new(&self.connection, SHELL_SERVICE, SHELL_PATH, SHELL_INTERFACE)
            .await
            .map_err(|_| PlatformError::Unavailable)
    }
}

async fn verify_shell_owner(connection: &zbus::Connection) -> Result<String, PlatformError> {
    let proxy = zbus::Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|_| PlatformError::Unavailable)?;
    let provider_owner: String = proxy
        .call("GetNameOwner", &(SHELL_SERVICE,))
        .await
        .map_err(|_| PlatformError::Unavailable)?;
    let shell_owner: String = proxy
        .call("GetNameOwner", &("org.gnome.Shell",))
        .await
        .map_err(|_| PlatformError::Unavailable)?;
    if provider_owner == shell_owner {
        Ok(shell_owner)
    } else {
        Err(PlatformError::Unavailable)
    }
}

#[async_trait]
impl ShellApi for DbusShellApi {
    async fn snapshot_json(&self) -> Result<String, PlatformError> {
        let owner = verify_shell_owner(&self.connection).await?;
        let result = self.proxy().await?.call("GetSnapshot", &()).await;
        let owner_after = verify_shell_owner(&self.connection).await?;
        if owner != owner_after {
            return Err(PlatformError::Unavailable);
        }
        result.map_err(|_| PlatformError::Unavailable)
    }

    async fn activate(&self, window_id: &str) -> Result<bool, PlatformError> {
        let owner = verify_shell_owner(&self.connection).await?;
        let result = self.proxy().await?.call("Activate", &(window_id,)).await;
        let owner_after = verify_shell_owner(&self.connection).await?;
        if owner != owner_after {
            return Err(PlatformError::Unavailable);
        }
        result.map_err(|_| PlatformError::FocusDenied)
    }

    async fn capture_window(&self, window_id: &str) -> Result<String, PlatformError> {
        let owner = verify_shell_owner(&self.connection).await?;
        let result: Result<String, _> = self
            .proxy()
            .await?
            .call("CaptureWindow", &(window_id,))
            .await;
        let owner_after = verify_shell_owner(&self.connection).await?;
        if owner != owner_after {
            return Err(PlatformError::Unavailable);
        }
        result.map_err(|_| PlatformError::Unavailable)
    }
}

/// GNOME implementation of the portable window-provider SPI.
pub struct GnomeWindowProvider<T> {
    shell: T,
    observed_epoch: RwLock<Option<String>>,
}

impl<T> GnomeWindowProvider<T> {
    /// Wrap a Shell transport. Production uses [`DbusShellApi`].
    pub fn new(shell: T) -> Self {
        Self {
            shell,
            observed_epoch: RwLock::new(None),
        }
    }
}

#[async_trait]
impl<T: ShellApi> WindowProvider for GnomeWindowProvider<T> {
    async fn snapshot(&self) -> Result<WindowSet, PlatformError> {
        let raw = self.shell.snapshot_json().await?;
        let snapshot = parse_snapshot(&raw)?;
        *self.observed_epoch.write().await = Some(snapshot.provider_epoch.clone());
        convert_snapshot(snapshot)
    }

    async fn activate(&self, handle: &PlatformWindowHandle) -> Result<(), PlatformError> {
        let serialized = serde_json::to_value(handle).map_err(|_| PlatformError::InvalidHandle)?;
        let handle = serialized.as_str().ok_or(PlatformError::InvalidHandle)?;
        let epoch = self.observed_epoch.read().await;
        let epoch = epoch.as_deref().ok_or(PlatformError::Unavailable)?;
        if !handle.starts_with(epoch)
            || !handle
                .as_bytes()
                .get(epoch.len())
                .is_some_and(|byte| *byte == b':')
        {
            return Err(PlatformError::InvalidHandle);
        }
        if self.shell.activate(handle).await? {
            Ok(())
        } else {
            Err(PlatformError::FocusDenied)
        }
    }

    async fn capture(&self, handle: &PlatformWindowHandle) -> Result<String, PlatformError> {
        let serialized = serde_json::to_value(handle).map_err(|_| PlatformError::InvalidHandle)?;
        let handle = serialized.as_str().ok_or(PlatformError::InvalidHandle)?;
        let epoch = self.observed_epoch.read().await;
        let epoch = epoch.as_deref().ok_or(PlatformError::Unavailable)?;
        if !handle.starts_with(epoch)
            || !handle
                .as_bytes()
                .get(epoch.len())
                .is_some_and(|byte| *byte == b':')
        {
            return Err(PlatformError::InvalidHandle);
        }
        self.shell.capture_window(handle).await
    }
}

/// GNOME binding policy. Mutter's complete accessibility hint pair is
/// authoritative; PID plus exact normalized title is the only fallback.
#[derive(Debug, Default, Clone, Copy)]
pub struct GnomeA11yBinder;

impl GnomeA11yBinder {
    /// Bind one authorized window while preserving whether global AT-SPI
    /// candidate discovery was complete.
    ///
    /// Mutter's exact application/object hint pair remains authoritative when
    /// unrelated applications could not be enumerated. The PID/title fallback
    /// is allowed only after complete discovery, because an omitted candidate
    /// could be equally verified and would make the result ambiguous.
    pub fn bind_discovered(
        &self,
        window: &WindowRecord,
        candidates: &[A11yCandidate],
        discovery_complete: bool,
    ) -> Result<A11yBinding, PlatformError> {
        let hinted_bus = window.a11y_hints.get("dbus_name");
        let hinted_path = window.a11y_hints.get("object_path");

        if let (Some(bus), Some(path)) = (hinted_bus, hinted_path) {
            let matches = candidates
                .iter()
                .filter(|candidate| {
                    candidate.bus_name == *bus
                        && candidate.object_path == *path
                        && pid_compatible(window.pid, candidate.pid)
                })
                .collect::<Vec<_>>();
            return binding_from_unique(
                window,
                &matches,
                BindingQuality::Authoritative,
                "mutter_a11y_hint",
            );
        }

        let (Some(pid), Some(title)) = (window.pid, window.title.as_deref()) else {
            return Err(PlatformError::UnsupportedBinding);
        };
        let title = normalize_title(title);
        if title.is_empty() {
            return Err(PlatformError::UnsupportedBinding);
        }
        if !discovery_complete {
            return Err(PlatformError::BindingTemporarilyUnavailable);
        }
        let mut matches = candidates
            .iter()
            .filter(|candidate| {
                candidate.pid == Some(pid)
                    && candidate
                        .title
                        .as_deref()
                        .is_some_and(|candidate_title| normalize_title(candidate_title) == title)
            })
            .collect::<Vec<_>>();
        if matches.is_empty() {
            let pid_matches = candidates
                .iter()
                .filter(|candidate| {
                    candidate.pid == Some(pid)
                        && candidate.title.as_deref().is_none_or(|t| {
                            let norm = normalize_title(t);
                            norm.is_empty() || base_title(&title) == base_title(&norm)
                        })
                })
                .collect::<Vec<_>>();
            if pid_matches.len() == 1 {
                matches = pid_matches;
            }
        }
        binding_from_unique(
            window,
            &matches,
            BindingQuality::VerifiedFallback,
            "pid_and_title",
        )
    }
}

impl WindowA11yBinder for GnomeA11yBinder {
    fn bind(
        &self,
        window: &WindowRecord,
        candidates: &[A11yCandidate],
    ) -> Result<A11yBinding, PlatformError> {
        // Portable callers do not carry discovery completeness. They may use
        // this trait method only for a known-complete candidate set. GNOME
        // production orchestration calls `bind_discovered` explicitly.
        self.bind_discovered(window, candidates, true)
    }
}

fn binding_from_unique(
    window: &WindowRecord,
    candidates: &[&A11yCandidate],
    quality: BindingQuality,
    source: &str,
) -> Result<A11yBinding, PlatformError> {
    let candidate = match candidates {
        [] => return Err(PlatformError::BindingTemporarilyUnavailable),
        [candidate] => *candidate,
        _ => return Err(PlatformError::AmbiguousBinding),
    };
    Ok(A11yBinding {
        provider_epoch: window.provider_epoch,
        window_handle: window.handle.clone(),
        application_bus_name: candidate.bus_name.clone(),
        top_level_object_path: candidate.object_path.clone(),
        evidence: vec![IdentityEvidence {
            kind: "window_a11y_binding".into(),
            value: source.into(),
            source: "deskbot-platform-gnome".into(),
            confidence: match quality {
                BindingQuality::Authoritative => 100,
                BindingQuality::VerifiedFallback => 80,
            },
        }],
        quality,
    })
}

fn pid_compatible(window_pid: Option<u32>, candidate_pid: Option<u32>) -> bool {
    match (window_pid, candidate_pid) {
        (Some(window), Some(candidate)) => window == candidate,
        _ => true,
    }
}

fn normalize_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| !c.is_control() && !('\u{200E}'..='\u{206F}').contains(c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn base_title(title: &str) -> &str {
    if let Some(idx) = title.rfind('(') {
        if title[idx..].trim_end().ends_with(')') {
            return title[..idx].trim();
        }
    }
    title.trim()
}

#[derive(Debug, Deserialize)]
struct ShellSnapshot {
    protocol_version: u16,
    provider_epoch: String,
    revision: u64,
    #[allow(dead_code)]
    focused_window_id: Option<String>,
    windows: Vec<ShellWindow>,
}

#[derive(Debug, Deserialize)]
struct ShellWindow {
    window_id: String,
    kind: String,
    backend: String,
    pid: Option<u32>,
    title: Option<String>,
    workspace: Option<i32>,
    minimized: Option<bool>,
    focused: bool,
    desktop_id: Option<String>,
    gtk_application_id: Option<String>,
    wm_class: Option<String>,
    sandboxed_app_id: Option<String>,
    a11y_dbus_name: Option<String>,
    a11y_object_path: Option<String>,
}

fn parse_snapshot(raw: &str) -> Result<ShellSnapshot, PlatformError> {
    let snapshot: ShellSnapshot =
        serde_json::from_str(raw).map_err(|_| PlatformError::Unavailable)?;
    if snapshot.protocol_version != SHELL_PROTOCOL_VERSION || snapshot.provider_epoch.is_empty() {
        return Err(PlatformError::Unavailable);
    }
    Ok(snapshot)
}

fn epoch_u64(epoch: &str) -> Result<u64, PlatformError> {
    let compact = epoch
        .chars()
        .filter(|character| *character != '-')
        .collect::<String>();
    let prefix = compact.get(..16).ok_or(PlatformError::Unavailable)?;
    u64::from_str_radix(prefix, 16).map_err(|_| PlatformError::Unavailable)
}

fn convert_snapshot(snapshot: ShellSnapshot) -> Result<WindowSet, PlatformError> {
    let epoch = epoch_u64(&snapshot.provider_epoch)?;
    let windows = snapshot
        .windows
        .into_iter()
        .map(|window| convert_window(epoch, snapshot.revision, &snapshot.provider_epoch, window))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(WindowSet {
        provider_epoch: epoch,
        revision: snapshot.revision,
        windows,
    })
}

fn convert_window(
    epoch: u64,
    revision: u64,
    raw_epoch: &str,
    window: ShellWindow,
) -> Result<WindowRecord, PlatformError> {
    if !window.window_id.starts_with(raw_epoch)
        || !window
            .window_id
            .as_bytes()
            .get(raw_epoch.len())
            .is_some_and(|byte| *byte == b':')
    {
        return Err(PlatformError::InvalidHandle);
    }
    let mut identity = Vec::new();
    push_evidence(
        &mut identity,
        "desktop_id",
        normalized_desktop_id(window.desktop_id),
        "gnome_window_tracker",
        70,
    );
    push_evidence(
        &mut identity,
        "gtk_application_id",
        window.gtk_application_id,
        "mutter",
        75,
    );
    push_evidence(&mut identity, "wm_class", window.wm_class, "mutter", 30);
    push_evidence(
        &mut identity,
        "sandboxed_app_id",
        window.sandboxed_app_id,
        "mutter",
        85,
    );

    let mut a11y_hints = BTreeMap::new();
    if let Some(value) = window.a11y_dbus_name {
        a11y_hints.insert("dbus_name".into(), value);
    }
    if let Some(value) = window.a11y_object_path {
        a11y_hints.insert("object_path".into(), value);
    }

    Ok(WindowRecord {
        provider_epoch: epoch,
        revision,
        handle: PlatformWindowHandle::new(window.window_id)?,
        kind: match window.kind.as_str() {
            "normal" => WindowKind::Normal,
            "dialog" => WindowKind::Dialog,
            "modal_dialog" => WindowKind::ModalDialog,
            _ => WindowKind::Other,
        },
        backend: window.backend,
        pid: window.pid.filter(|pid| *pid > 0),
        title: window.title,
        workspace: window.workspace,
        minimized: window.minimized,
        focused: window.focused,
        identity,
        a11y_hints,
    })
}

fn normalized_desktop_id(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.starts_with("window:"))
}

fn push_evidence(
    evidence: &mut Vec<IdentityEvidence>,
    kind: &str,
    value: Option<String>,
    source: &str,
    confidence: u8,
) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        evidence.push(IdentityEvidence {
            kind: kind.into(),
            value,
            source: source.into(),
            confidence,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const SNAPSHOT: &str = r#"{
      "protocol_version":1,
      "provider_epoch":"12345678-1234-5678-90ab-cdef12345678",
      "revision":9,
      "focused_window_id":"12345678-1234-5678-90ab-cdef12345678:5",
      "windows":[{
        "window_id":"12345678-1234-5678-90ab-cdef12345678:5",
        "kind":"normal","backend":"wayland","pid":100,"title":"Calc",
        "workspace":0,"minimized":false,"focused":true,
        "desktop_id":"org.gnome.Calculator.desktop","gtk_application_id":null,
        "wm_class":null,"sandboxed_app_id":null,
        "a11y_dbus_name":":1.8","a11y_object_path":"/org/a11y/window/1"
      }]
    }"#;

    struct FakeShell {
        snapshot: &'static str,
        activations: AtomicUsize,
        focus_result: bool,
    }

    #[async_trait]
    impl ShellApi for FakeShell {
        async fn snapshot_json(&self) -> Result<String, PlatformError> {
            Ok(self.snapshot.into())
        }

        async fn activate(&self, _window_id: &str) -> Result<bool, PlatformError> {
            self.activations.fetch_add(1, Ordering::SeqCst);
            Ok(self.focus_result)
        }
    }

    struct MutableShell {
        snapshot: Mutex<&'static str>,
        activations: AtomicUsize,
    }

    #[async_trait]
    impl ShellApi for MutableShell {
        async fn snapshot_json(&self) -> Result<String, PlatformError> {
            Ok((*self.snapshot.lock().unwrap()).into())
        }

        async fn activate(&self, _window_id: &str) -> Result<bool, PlatformError> {
            self.activations.fetch_add(1, Ordering::SeqCst);
            Ok(true)
        }
    }

    fn window(hints: bool) -> WindowRecord {
        WindowRecord {
            provider_epoch: 7,
            revision: 2,
            handle: PlatformWindowHandle::new("epoch:4").unwrap(),
            kind: WindowKind::Normal,
            backend: "wayland".into(),
            pid: Some(42),
            title: Some("Example  Window".into()),
            workspace: Some(0),
            minimized: Some(false),
            focused: true,
            identity: vec![],
            a11y_hints: if hints {
                BTreeMap::from([
                    ("dbus_name".into(), ":1.42".into()),
                    ("object_path".into(), "/org/a11y/window/1".into()),
                ])
            } else {
                BTreeMap::new()
            },
        }
    }

    fn candidate(bus: &str, path: &str, pid: u32, title: &str) -> A11yCandidate {
        A11yCandidate {
            bus_name: bus.into(),
            object_path: path.into(),
            pid: Some(pid),
            role: Some("frame".into()),
            title: Some(title.into()),
        }
    }

    #[test]
    fn parses_snapshot_and_preserves_private_handle() {
        let converted = convert_snapshot(parse_snapshot(SNAPSHOT).unwrap()).unwrap();
        assert_eq!(converted.revision, 9);
        assert_eq!(converted.windows.len(), 1);
        assert_eq!(converted.windows[0].a11y_hints["dbus_name"], ":1.8");
    }

    #[tokio::test]
    async fn provider_rejects_activation_before_snapshot() {
        let provider = GnomeWindowProvider::new(FakeShell {
            snapshot: SNAPSHOT,
            activations: AtomicUsize::new(0),
            focus_result: true,
        });
        let handle = PlatformWindowHandle::new("12345678-1234-5678-90ab-cdef12345678:5").unwrap();
        assert_eq!(
            provider.activate(&handle).await,
            Err(PlatformError::Unavailable)
        );
        assert_eq!(provider.shell.activations.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn provider_rejects_stale_epoch_without_dbus_side_effect() {
        let provider = GnomeWindowProvider::new(FakeShell {
            snapshot: SNAPSHOT,
            activations: AtomicUsize::new(0),
            focus_result: true,
        });
        provider.snapshot().await.unwrap();
        let stale = PlatformWindowHandle::new("aaaaaaaa-1234-5678-90ab-cdef12345678:5").unwrap();
        assert_eq!(
            provider.activate(&stale).await,
            Err(PlatformError::InvalidHandle)
        );
        assert_eq!(provider.shell.activations.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn provider_activates_current_handle_once() {
        let provider = GnomeWindowProvider::new(FakeShell {
            snapshot: SNAPSHOT,
            activations: AtomicUsize::new(0),
            focus_result: true,
        });
        let snapshot = provider.snapshot().await.unwrap();
        provider
            .activate(&snapshot.windows[0].handle)
            .await
            .unwrap();
        assert_eq!(provider.shell.activations.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn provider_reports_focus_denied_after_one_verified_attempt() {
        let provider = GnomeWindowProvider::new(FakeShell {
            snapshot: SNAPSHOT,
            activations: AtomicUsize::new(0),
            focus_result: false,
        });
        let snapshot = provider.snapshot().await.unwrap();
        assert_eq!(
            provider.activate(&snapshot.windows[0].handle).await,
            Err(PlatformError::FocusDenied)
        );
        assert_eq!(provider.shell.activations.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn provider_epoch_replacement_rejects_pre_reload_handle() {
        const RELOADED: &str = r#"{
          "protocol_version":1,
          "provider_epoch":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
          "revision":1,
          "focused_window_id":null,
          "windows":[]
        }"#;
        let provider = GnomeWindowProvider::new(MutableShell {
            snapshot: Mutex::new(SNAPSHOT),
            activations: AtomicUsize::new(0),
        });
        let initial = provider.snapshot().await.unwrap();
        *provider.shell.snapshot.lock().unwrap() = RELOADED;
        provider.snapshot().await.unwrap();

        assert_eq!(
            provider.activate(&initial.windows[0].handle).await,
            Err(PlatformError::InvalidHandle)
        );
        assert_eq!(provider.shell.activations.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn rejects_handle_from_another_epoch() {
        let raw = r#"{
          "protocol_version":1,"provider_epoch":"12345678-1234-5678-90ab-cdef12345678",
          "revision":1,"focused_window_id":null,"windows":[{
            "window_id":"aaaaaaaa-1234-5678-90ab-cdef12345678:5","kind":"normal",
            "backend":"wayland","pid":1,"title":null,"workspace":null,
            "minimized":false,"focused":false,"desktop_id":null,"gtk_application_id":null,
            "wm_class":null,"sandboxed_app_id":null,"a11y_dbus_name":null,"a11y_object_path":null
          }]}
        "#;
        assert_eq!(
            convert_snapshot(parse_snapshot(raw).unwrap()),
            Err(PlatformError::InvalidHandle)
        );
    }

    #[test]
    fn authoritative_hint_wins() {
        let binding = GnomeA11yBinder
            .bind(
                &window(true),
                &[candidate(":1.42", "/org/a11y/window/1", 42, "Other")],
            )
            .unwrap();
        assert_eq!(binding.quality, BindingQuality::Authoritative);
    }

    #[test]
    fn authoritative_pid_mismatch_is_not_accepted() {
        let result = GnomeA11yBinder.bind(
            &window(true),
            &[candidate(
                ":1.42",
                "/org/a11y/window/1",
                99,
                "Example Window",
            )],
        );
        assert_eq!(result, Err(PlatformError::BindingTemporarilyUnavailable));
    }

    #[test]
    fn duplicate_authoritative_candidate_is_ambiguous() {
        let duplicate = candidate(":1.42", "/org/a11y/window/1", 42, "Other");
        let result = GnomeA11yBinder.bind(&window(true), &[duplicate.clone(), duplicate]);
        assert_eq!(result, Err(PlatformError::AmbiguousBinding));
    }

    #[test]
    fn authoritative_hint_accepts_candidate_without_reported_pid() {
        let mut target = candidate(":1.42", "/org/a11y/window/1", 42, "Other");
        target.pid = None;
        let binding = GnomeA11yBinder.bind(&window(true), &[target]).unwrap();
        assert_eq!(binding.quality, BindingQuality::Authoritative);
    }

    #[test]
    fn authoritative_hint_is_safe_with_partial_global_discovery() {
        let binding = GnomeA11yBinder
            .bind_discovered(
                &window(true),
                &[candidate(":1.42", "/org/a11y/window/1", 42, "Other")],
                false,
            )
            .unwrap();
        assert_eq!(binding.quality, BindingQuality::Authoritative);
    }

    #[test]
    fn fallback_requires_unique_pid_and_normalized_title() {
        let binding = GnomeA11yBinder
            .bind(
                &window(false),
                &[candidate(":1.7", "/one", 42, "example window")],
            )
            .unwrap();
        assert_eq!(binding.quality, BindingQuality::VerifiedFallback);
    }

    #[test]
    fn fallback_is_forbidden_when_global_discovery_is_partial() {
        let result = GnomeA11yBinder.bind_discovered(
            &window(false),
            &[candidate(":1.7", "/one", 42, "Example Window")],
            false,
        );
        assert_eq!(result, Err(PlatformError::BindingTemporarilyUnavailable));
    }

    #[test]
    fn partial_discovery_does_not_upgrade_missing_fallback_evidence() {
        let mut target = window(false);
        target.pid = None;
        assert_eq!(
            GnomeA11yBinder.bind_discovered(&target, &[], false),
            Err(PlatformError::UnsupportedBinding)
        );
    }

    #[test]
    fn ambiguous_fallback_fails_closed() {
        let result = GnomeA11yBinder.bind(
            &window(false),
            &[
                candidate(":1.7", "/one", 42, "Example Window"),
                candidate(":1.7", "/two", 42, "Example Window"),
            ],
        );
        assert_eq!(result, Err(PlatformError::AmbiguousBinding));
    }

    #[test]
    fn fallback_rejects_fuzzy_title_and_wrong_pid() {
        let result = GnomeA11yBinder.bind(
            &window(false),
            &[
                candidate(":1.7", "/fuzzy", 42, "Example Window — Document"),
                candidate(":1.8", "/wrong-pid", 99, "Example Window"),
            ],
        );
        assert_eq!(result, Err(PlatformError::BindingTemporarilyUnavailable));
    }

    #[test]
    fn fallback_without_strong_evidence_is_unsupported() {
        let mut target = window(false);
        target.title = None;
        assert_eq!(
            GnomeA11yBinder.bind(&target, &[]),
            Err(PlatformError::UnsupportedBinding)
        );
    }

    #[test]
    fn adapter_discards_transient_shell_desktop_identity() {
        let raw = SNAPSHOT.replace("org.gnome.Calculator.desktop", "window:5");
        let converted = convert_snapshot(parse_snapshot(&raw).unwrap()).unwrap();
        assert!(
            converted.windows[0]
                .identity
                .iter()
                .all(|evidence| evidence.kind != "desktop_id")
        );
    }
}
