//! Authorized projection of platform windows into opaque model-plane records.

use deskbot_core::{
    IdentityEvidence as PolicyEvidence, Permission, PolicyDecision, PolicyError, PolicySet,
};
use deskbot_platform::{PlatformError, PlatformWindowHandle, WindowProvider, WindowRecord};
use deskbot_protocol::{ListWindowsOutput, PublicWindow};
use std::{collections::HashMap, fs, os::unix::fs::MetadataExt, sync::Arc};
use thiserror::Error;
use tokio::sync::Mutex;
use uuid::Uuid;

struct ReconnectingGnomeProvider;

#[async_trait::async_trait]
impl WindowProvider for ReconnectingGnomeProvider {
    async fn snapshot(&self) -> Result<deskbot_platform::WindowSet, PlatformError> {
        let api = deskbot_platform_gnome::DbusShellApi::connect().await?;
        deskbot_platform_gnome::GnomeWindowProvider::new(api)
            .snapshot()
            .await
    }

    async fn activate(&self, _handle: &PlatformWindowHandle) -> Result<(), PlatformError> {
        // Focus requires a registry-bound provider instance and audit/idempotency
        // orchestration; it is deliberately not advertised by this read slice.
        Err(PlatformError::Unavailable)
    }
}

#[derive(Debug, Error)]
pub(crate) enum InventoryError {
    #[error("platform window provider is unavailable")]
    Platform(#[from] PlatformError),
    #[error("authorization policy is ambiguous")]
    AmbiguousPolicy,
}

#[derive(Default)]
struct Registry {
    epoch: Option<u64>,
    public_ids: HashMap<PlatformWindowHandle, String>,
}

/// Connects one platform provider to the policy-safe public window model.
pub(crate) struct WindowInventory {
    provider: Arc<dyn WindowProvider>,
    registry: Mutex<Registry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedIdentity {
    policy: PolicyEvidence,
    executable: String,
    start_time: u64,
}

impl WindowInventory {
    pub(crate) fn production() -> Self {
        Self::new(Arc::new(ReconnectingGnomeProvider))
    }

    pub(crate) fn new(provider: Arc<dyn WindowProvider>) -> Self {
        Self {
            provider,
            registry: Mutex::new(Registry::default()),
        }
    }

    /// Read two consistent inventories around process identity collection, then
    /// expose only entries authorized by exactly one policy rule.
    pub(crate) async fn list(
        &self,
        policy: &PolicySet,
    ) -> Result<ListWindowsOutput, InventoryError> {
        let first = self.provider.snapshot().await?;
        let mut identities = HashMap::new();
        for window in &first.windows {
            if let Some(identity) = self.stable_identity(window).await {
                identities.insert(window.handle.clone(), identity);
            }
        }
        let second = self.provider.snapshot().await?;
        if first.provider_epoch != second.provider_epoch {
            return Err(InventoryError::Platform(PlatformError::Unavailable));
        }

        let first_by_handle = first
            .windows
            .iter()
            .map(|window| (&window.handle, window))
            .collect::<HashMap<_, _>>();
        let mut authorized = Vec::new();
        for window in second.windows {
            let Some(first_window) = first_by_handle.get(&window.handle) else {
                continue;
            };
            if first_window.pid != window.pid {
                continue;
            }
            let Some(identity) = identities.get(&window.handle) else {
                continue;
            };
            let Some(current_identity) = self.stable_identity(&window).await else {
                continue;
            };
            if current_identity.executable != identity.executable
                || current_identity.start_time != identity.start_time
            {
                continue;
            }
            let decision = policy
                .decide(&identity.policy)
                .map_err(|error| match error {
                    PolicyError::AmbiguousMatch => InventoryError::AmbiguousPolicy,
                    _ => InventoryError::AmbiguousPolicy,
                })?;
            let PolicyDecision::Authorized(rule) = decision else {
                continue;
            };
            if rule.permissions.contains(&Permission::Read) {
                authorized.push((window, rule.alias.clone()));
            }
        }

        let mut registry = self.registry.lock().await;
        if registry.epoch != Some(second.provider_epoch) {
            registry.epoch = Some(second.provider_epoch);
            registry.public_ids.clear();
        }
        let authorized_handles = authorized
            .iter()
            .map(|(window, _)| window.handle.clone())
            .collect::<std::collections::HashSet<_>>();
        registry
            .public_ids
            .retain(|handle, _| authorized_handles.contains(handle));

        let mut focused_window_id = None;
        let windows = authorized
            .into_iter()
            .map(|(window, alias)| {
                let public_id = registry
                    .public_ids
                    .entry(window.handle)
                    .or_insert_with(|| format!("w_{}", Uuid::new_v4().simple()))
                    .clone();
                if window.focused {
                    focused_window_id = Some(public_id.clone());
                }
                PublicWindow {
                    window_id: public_id,
                    title: window.title,
                    application_alias: alias,
                    backend: window.backend,
                    workspace: window.workspace,
                    minimized: window.minimized,
                    focused: window.focused,
                }
            })
            .collect();
        Ok(ListWindowsOutput {
            windows,
            focused_window_id,
        })
    }

    async fn stable_identity(&self, window: &WindowRecord) -> Option<ResolvedIdentity> {
        let pid = window.pid?;
        let process_path = format!("/proc/{pid}");
        let before = process_start_time(pid)?;
        if fs::metadata(&process_path).ok()?.uid() != rustix::process::geteuid().as_raw() {
            return None;
        }
        let executable = fs::read_link(format!("{process_path}/exe"))
            .ok()?
            .to_str()?
            .to_owned();
        let after = process_start_time(pid)?;
        if before != after || executable.is_empty() || executable.ends_with(" (deleted)") {
            return None;
        }
        let mut policy = PolicyEvidence {
            executable: Some(executable.clone()),
            ..PolicyEvidence::default()
        };
        for item in &window.identity {
            match item.kind.as_str() {
                "desktop_id" => policy.desktop_id = Some(item.value.clone()),
                "gtk_application_id" => policy.gtk_application_id = Some(item.value.clone()),
                "wm_class" => policy.wm_class = Some(item.value.clone()),
                _ => {}
            }
        }
        Some(ResolvedIdentity {
            policy,
            executable,
            start_time: after,
        })
    }
}

fn process_start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close = stat.rfind(')')?;
    stat.get(close + 1..)?
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use deskbot_core::{ApplicationPolicy, MatchSelectors};
    use deskbot_platform::{IdentityEvidence, WindowSet};
    use deskbot_protocol::WindowKind;
    use std::collections::{BTreeMap, BTreeSet};

    struct FakeProvider {
        set: WindowSet,
    }

    #[async_trait]
    impl WindowProvider for FakeProvider {
        async fn snapshot(&self) -> Result<WindowSet, PlatformError> {
            Ok(self.set.clone())
        }

        async fn activate(&self, _handle: &PlatformWindowHandle) -> Result<(), PlatformError> {
            Ok(())
        }
    }

    fn current_window() -> WindowRecord {
        WindowRecord {
            provider_epoch: 7,
            revision: 1,
            handle: PlatformWindowHandle::new("native-private:1").unwrap(),
            kind: WindowKind::Normal,
            backend: "wayland".into(),
            pid: Some(std::process::id()),
            title: Some("Allowed title".into()),
            workspace: Some(0),
            minimized: Some(false),
            focused: true,
            identity: vec![IdentityEvidence {
                kind: "desktop_id".into(),
                value: "test.desktop".into(),
                source: "fixture".into(),
                confidence: 100,
            }],
            a11y_hints: BTreeMap::new(),
        }
    }

    fn policy(executable: String, desktop_id: &str) -> PolicySet {
        PolicySet::new(vec![ApplicationPolicy {
            alias: "fixture".into(),
            selectors: MatchSelectors {
                executable: Some(executable),
                desktop_id: Some(desktop_id.into()),
                ..MatchSelectors::default()
            },
            desktop_id_for_launch: None,
            permissions: BTreeSet::from([Permission::Read]),
        }])
        .unwrap()
    }

    #[tokio::test]
    async fn authorized_window_gets_stable_opaque_id() {
        let window = current_window();
        let executable = fs::read_link("/proc/self/exe")
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let inventory = WindowInventory::new(Arc::new(FakeProvider {
            set: WindowSet {
                provider_epoch: 7,
                revision: 1,
                windows: vec![window],
            },
        }));
        let first = inventory
            .list(&policy(executable, "test.desktop"))
            .await
            .unwrap();
        let second = inventory
            .list(&policy(
                fs::read_link("/proc/self/exe")
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                "test.desktop",
            ))
            .await
            .unwrap();
        assert_eq!(first.windows.len(), 1);
        assert!(first.windows[0].window_id.starts_with("w_"));
        assert!(!first.windows[0].window_id.contains("native-private"));
        assert_eq!(first.windows[0].window_id, second.windows[0].window_id);
        assert_eq!(
            first.focused_window_id,
            Some(first.windows[0].window_id.clone())
        );
    }

    #[tokio::test]
    async fn blocked_window_and_focus_are_both_absent() {
        let inventory = WindowInventory::new(Arc::new(FakeProvider {
            set: WindowSet {
                provider_epoch: 7,
                revision: 1,
                windows: vec![current_window()],
            },
        }));
        let output = inventory
            .list(&PolicySet::new(Vec::new()).unwrap())
            .await
            .unwrap();
        assert!(output.windows.is_empty());
        assert!(output.focused_window_id.is_none());
    }

    #[tokio::test]
    #[ignore = "requires the live GNOME Shell provider"]
    async fn live_inventory_reports_authorized_calculator() {
        let policy = crate::config::load_policy(crate::config::config_path().as_deref()).unwrap();
        assert_eq!(policy.rules().len(), 1, "live policy rule count");
        let probe = ReconnectingGnomeProvider;
        let set = probe.snapshot().await.unwrap();
        assert!(set.windows.len() >= 2, "live GNOME window count");
        let inventory = WindowInventory::production();
        let mut stable = Vec::new();
        for window in &set.windows {
            if let Some(identity) = inventory.stable_identity(window).await {
                stable.push(identity);
            }
        }
        assert!(!stable.is_empty(), "stable process identity count");
        assert!(
            stable.iter().any(|identity| matches!(
                policy.decide(&identity.policy),
                Ok(PolicyDecision::Authorized(_))
            )),
            "no live process identity matched policy"
        );
        let output = inventory.list(&policy).await.unwrap();
        assert!(
            output
                .windows
                .iter()
                .any(|window| window.application_alias == "calculator"),
            "authorized Calculator absent from {output:?}"
        );
    }
}
