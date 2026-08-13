//! Deterministic second adapter used to prove portable contracts.

use async_trait::async_trait;
use deskbot_platform::{
    A11yBinding, A11yCandidate, AppLauncher, BindingQuality, CapabilitySet, DesktopControlProvider,
    DesktopPlatform, IdentityEvidence, PlatformDescriptor, PlatformError, PlatformWindowHandle,
    SessionStateProvider, WindowA11yBinder, WindowProvider, WindowRecord, WindowSet,
};
use deskbot_protocol::SessionState;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct FakePlatform {
    windows: FakeWindows,
    binder: FakeBinder,
    session: FakeSession,
    launcher: FakeLauncher,
    control: FakeControl,
}

#[derive(Debug, Default)]
struct FakeWindows;

#[async_trait]
impl WindowProvider for FakeWindows {
    async fn snapshot(&self) -> Result<WindowSet, PlatformError> {
        Ok(WindowSet {
            provider_epoch: 1,
            revision: 0,
            windows: Vec::new(),
        })
    }

    async fn activate(&self, _handle: &PlatformWindowHandle) -> Result<(), PlatformError> {
        Err(PlatformError::FocusDenied)
    }
}

#[derive(Debug, Default)]
struct FakeBinder;

impl WindowA11yBinder for FakeBinder {
    fn bind(
        &self,
        window: &WindowRecord,
        candidates: &[A11yCandidate],
    ) -> Result<A11yBinding, PlatformError> {
        if candidates.len() != 1 {
            return Err(if candidates.is_empty() {
                PlatformError::UnsupportedBinding
            } else {
                PlatformError::AmbiguousBinding
            });
        }
        let candidate = &candidates[0];
        Ok(A11yBinding {
            provider_epoch: window.provider_epoch,
            window_handle: window.handle.clone(),
            application_bus_name: candidate.bus_name.clone(),
            top_level_object_path: candidate.object_path.clone(),
            evidence: vec![IdentityEvidence {
                kind: "fixture".into(),
                value: "unique".into(),
                source: "fake".into(),
                confidence: 100,
            }],
            quality: BindingQuality::VerifiedFallback,
        })
    }
}

#[derive(Debug, Default)]
struct FakeSession;

#[async_trait]
impl SessionStateProvider for FakeSession {
    async fn state(&self) -> Result<SessionState, PlatformError> {
        Ok(SessionState::Unknown)
    }
}

#[derive(Debug, Default)]
struct FakeLauncher;

#[async_trait]
impl AppLauncher for FakeLauncher {
    async fn launch_desktop_id(&self, _desktop_id: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable)
    }
}

#[derive(Debug, Default)]
struct FakeControl;

#[async_trait]
impl DesktopControlProvider for FakeControl {
    async fn status(&self) -> Result<BTreeMap<String, String>, PlatformError> {
        Ok(BTreeMap::new())
    }
}

impl DesktopPlatform for FakePlatform {
    fn descriptor(&self) -> PlatformDescriptor {
        PlatformDescriptor {
            os: "fixture".into(),
            desktop: "fake".into(),
            adapter_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::default()
    }
    fn windows(&self) -> &dyn WindowProvider {
        &self.windows
    }
    fn binder(&self) -> &dyn WindowA11yBinder {
        &self.binder
    }
    fn session(&self) -> &dyn SessionStateProvider {
        &self.session
    }
    fn launcher(&self) -> &dyn AppLauncher {
        &self.launcher
    }
    fn integration(&self) -> &dyn DesktopControlProvider {
        &self.control
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn starts_fail_closed_without_any_gnome_dependency() {
        let platform = FakePlatform::default();
        assert_eq!(platform.descriptor().desktop, "fake");
        assert_eq!(
            platform.session().state().await.unwrap(),
            SessionState::Unknown
        );
        assert!(
            platform
                .windows()
                .snapshot()
                .await
                .unwrap()
                .windows
                .is_empty()
        );
    }
}
