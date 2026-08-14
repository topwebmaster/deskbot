//! Source-level SPI implemented by desktop environment adapters.

use async_trait::async_trait;
use deskbot_protocol::{SessionState, WindowKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformDescriptor {
    pub os: String,
    pub desktop: String,
    pub adapter_version: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySet(pub BTreeMap<String, CapabilityStatus>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    Supported,
    Partial,
    Experimental,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlatformWindowHandle(String);

impl PlatformWindowHandle {
    pub fn new(value: impl Into<String>) -> Result<Self, PlatformError> {
        let value = value.into();
        if value.is_empty() {
            return Err(PlatformError::InvalidHandle);
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityEvidence {
    pub kind: String,
    pub value: String,
    pub source: String,
    pub confidence: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRecord {
    pub provider_epoch: u64,
    pub revision: u64,
    pub handle: PlatformWindowHandle,
    pub kind: WindowKind,
    pub backend: String,
    pub pid: Option<u32>,
    pub title: Option<String>,
    pub workspace: Option<i32>,
    pub minimized: Option<bool>,
    pub focused: bool,
    pub identity: Vec<IdentityEvidence>,
    pub a11y_hints: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSet {
    pub provider_epoch: u64,
    pub revision: u64,
    pub windows: Vec<WindowRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yCandidate {
    pub bus_name: String,
    pub object_path: String,
    pub pid: Option<u32>,
    pub role: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingQuality {
    Authoritative,
    VerifiedFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yBinding {
    pub provider_epoch: u64,
    pub window_handle: PlatformWindowHandle,
    pub application_bus_name: String,
    pub top_level_object_path: String,
    pub evidence: Vec<IdentityEvidence>,
    pub quality: BindingQuality,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlatformError {
    #[error("platform backend is unavailable")]
    Unavailable,
    #[error("window handle is invalid")]
    InvalidHandle,
    #[error("accessibility mapping is ambiguous")]
    AmbiguousBinding,
    #[error("accessibility mapping is unsupported")]
    UnsupportedBinding,
    #[error("accessibility mapping is temporarily unavailable")]
    BindingTemporarilyUnavailable,
    #[error("focus could not be verified")]
    FocusDenied,
}

#[async_trait]
pub trait WindowProvider: Send + Sync {
    async fn snapshot(&self) -> Result<WindowSet, PlatformError>;
    async fn activate(&self, handle: &PlatformWindowHandle) -> Result<(), PlatformError>;
    async fn capture(&self, handle: &PlatformWindowHandle) -> Result<String, PlatformError> {
        let _ = handle;
        Err(PlatformError::Unavailable)
    }
}

pub trait WindowA11yBinder: Send + Sync {
    fn bind(
        &self,
        window: &WindowRecord,
        candidates: &[A11yCandidate],
    ) -> Result<A11yBinding, PlatformError>;
}

#[async_trait]
pub trait SessionStateProvider: Send + Sync {
    async fn state(&self) -> Result<SessionState, PlatformError>;
}

#[async_trait]
pub trait AppLauncher: Send + Sync {
    async fn launch_desktop_id(&self, desktop_id: &str) -> Result<(), PlatformError>;
}

#[async_trait]
pub trait DesktopControlProvider: Send + Sync {
    async fn status(&self) -> Result<BTreeMap<String, String>, PlatformError>;
}

pub trait DesktopPlatform: Send + Sync {
    fn descriptor(&self) -> PlatformDescriptor;
    fn capabilities(&self) -> CapabilitySet;
    fn windows(&self) -> &dyn WindowProvider;
    fn binder(&self) -> &dyn WindowA11yBinder;
    fn session(&self) -> &dyn SessionStateProvider;
    fn launcher(&self) -> &dyn AppLauncher;
    fn integration(&self) -> &dyn DesktopControlProvider;
}
