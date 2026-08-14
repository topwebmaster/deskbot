//! Validation and fail-closed matching for application authorization policy.

use std::collections::{BTreeSet, HashSet};
use thiserror::Error;

/// An authority which can be granted to an application alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// Expose authorized window and accessibility state.
    Read,
    /// Perform a published semantic action.
    Act,
    /// Launch the configured desktop entry.
    Launch,
}

/// All configured selectors are conjunctive. Empty fields do not participate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchSelectors {
    pub executable: Option<String>,
    pub desktop_id: Option<String>,
    pub gtk_application_id: Option<String>,
    pub wm_class: Option<String>,
    pub snap: Option<String>,
    pub flatpak_id: Option<String>,
}

impl MatchSelectors {
    fn has_strong_selector(&self) -> bool {
        self.executable.is_some() || self.snap.is_some() || self.flatpak_id.is_some()
    }

    fn is_empty(&self) -> bool {
        self.executable.is_none()
            && self.desktop_id.is_none()
            && self.gtk_application_id.is_none()
            && self.wm_class.is_none()
            && self.snap.is_none()
            && self.flatpak_id.is_none()
    }

    fn matches(&self, evidence: &IdentityEvidence) -> bool {
        matches_optional(self.executable.as_ref(), evidence.executable.as_ref())
            && matches_optional(self.desktop_id.as_ref(), evidence.desktop_id.as_ref())
            && matches_optional(
                self.gtk_application_id.as_ref(),
                evidence.gtk_application_id.as_ref(),
            )
            && matches_optional(self.wm_class.as_ref(), evidence.wm_class.as_ref())
            && matches_optional(self.snap.as_ref(), evidence.snap.as_ref())
            && matches_optional(self.flatpak_id.as_ref(), evidence.flatpak_id.as_ref())
    }
}

fn matches_optional(expected: Option<&String>, actual: Option<&String>) -> bool {
    expected.is_none_or(|expected| actual == Some(expected))
}

/// Normalized process/application evidence supplied by a platform adapter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdentityEvidence {
    pub executable: Option<String>,
    pub desktop_id: Option<String>,
    pub gtk_application_id: Option<String>,
    pub wm_class: Option<String>,
    pub snap: Option<String>,
    pub flatpak_id: Option<String>,
}

/// Programmatic integration hints for an authorized application.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct AppIntegrationHints {
    /// Known APIs for this application (e.g. "Telegram Bot API", "TDLib").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub apis: Vec<String>,
    /// Known local database / storage paths (e.g. "SQLite in ~/.local/share/...").
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub local_storage: Vec<String>,
    /// Known CLI tools or subcommands.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub cli_tools: Vec<String>,
    /// Known D-Bus interfaces.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub dbus_interfaces: Vec<String>,
    /// Recommended fast path guidance for LLM/agents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_fast_path: Option<String>,
}

/// A validated policy candidate before it is inserted into a [`PolicySet`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationPolicy {
    pub alias: String,
    pub selectors: MatchSelectors,
    pub desktop_id_for_launch: Option<String>,
    pub permissions: BTreeSet<Permission>,
    pub integration_hints: Option<AppIntegrationHints>,
}

/// Result deliberately avoids a model-visible `blocked` classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision<'a> {
    /// Exactly one policy matched the complete evidence set.
    Authorized(&'a ApplicationPolicy),
    /// No policy matched. Callers must map this identically to an unknown target.
    Unavailable,
}

/// Configuration or matching failure which closes authorization.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PolicyError {
    #[error("application alias is invalid")]
    InvalidAlias,
    #[error("application alias is duplicated")]
    DuplicateAlias,
    #[error("application policy has no identity selector")]
    MissingSelector,
    #[error("read or act requires executable, snap, or flatpak identity")]
    MissingStrongSelector,
    #[error("act permission requires read permission")]
    ActRequiresRead,
    #[error("launch permission requires a configured desktop id")]
    LaunchRequiresDesktopId,
    #[error("more than one application policy matches the same evidence")]
    AmbiguousMatch,
}

/// An atomically replaceable, fully validated authorization policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySet {
    rules: Vec<ApplicationPolicy>,
}

impl PolicySet {
    /// Validate the complete candidate set. No partially valid set is returned.
    ///
    /// # Errors
    /// Returns a validation error for the first invalid rule or duplicate alias.
    pub fn new(rules: Vec<ApplicationPolicy>) -> Result<Self, PolicyError> {
        let mut aliases = HashSet::with_capacity(rules.len());
        for rule in &rules {
            validate_rule(rule)?;
            if !aliases.insert(rule.alias.as_str()) {
                return Err(PolicyError::DuplicateAlias);
            }
        }
        Ok(Self { rules })
    }

    /// Match with logical AND across every supplied selector and reject ambiguity.
    ///
    /// # Errors
    /// Returns [`PolicyError::AmbiguousMatch`] when multiple rules match.
    pub fn decide(&self, evidence: &IdentityEvidence) -> Result<PolicyDecision<'_>, PolicyError> {
        let mut matches = self
            .rules
            .iter()
            .filter(|rule| rule.selectors.matches(evidence));
        let first = matches.next();
        if matches.next().is_some() {
            return Err(PolicyError::AmbiguousMatch);
        }
        Ok(first.map_or(PolicyDecision::Unavailable, PolicyDecision::Authorized))
    }

    /// Validated rules, for control-plane presentation only.
    #[must_use]
    pub fn rules(&self) -> &[ApplicationPolicy] {
        &self.rules
    }
}

fn validate_rule(rule: &ApplicationPolicy) -> Result<(), PolicyError> {
    if !valid_alias(&rule.alias) {
        return Err(PolicyError::InvalidAlias);
    }
    if rule.selectors.is_empty() {
        return Err(PolicyError::MissingSelector);
    }
    if (rule.permissions.contains(&Permission::Read) || rule.permissions.contains(&Permission::Act))
        && !rule.selectors.has_strong_selector()
    {
        return Err(PolicyError::MissingStrongSelector);
    }
    if rule.permissions.contains(&Permission::Act) && !rule.permissions.contains(&Permission::Read)
    {
        return Err(PolicyError::ActRequiresRead);
    }
    if rule.permissions.contains(&Permission::Launch)
        && rule
            .desktop_id_for_launch
            .as_deref()
            .is_none_or(str::is_empty)
    {
        return Err(PolicyError::LaunchRequiresDesktopId);
    }
    Ok(())
}

fn valid_alias(alias: &str) -> bool {
    let bytes = alias.as_bytes();
    (1..=64).contains(&bytes.len())
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_rule() -> ApplicationPolicy {
        ApplicationPolicy {
            alias: "calculator".into(),
            selectors: MatchSelectors {
                executable: Some("/usr/bin/gnome-calculator".into()),
                desktop_id: Some("org.gnome.Calculator".into()),
                ..MatchSelectors::default()
            },
            desktop_id_for_launch: None,
            permissions: BTreeSet::from([Permission::Read]),
            integration_hints: None,
        }
    }

    #[test]
    fn all_configured_selectors_must_match() {
        let set = PolicySet::new(vec![read_rule()]).unwrap();
        let evidence = IdentityEvidence {
            executable: Some("/usr/bin/gnome-calculator".into()),
            desktop_id: Some("spoofed.desktop".into()),
            ..IdentityEvidence::default()
        };
        assert_eq!(set.decide(&evidence), Ok(PolicyDecision::Unavailable));
    }

    #[test]
    fn weak_identity_cannot_grant_read() {
        let mut rule = read_rule();
        rule.selectors.executable = None;
        assert_eq!(
            PolicySet::new(vec![rule]),
            Err(PolicyError::MissingStrongSelector)
        );
    }

    #[test]
    fn act_requires_read() {
        let mut rule = read_rule();
        rule.permissions = BTreeSet::from([Permission::Act]);
        assert_eq!(
            PolicySet::new(vec![rule]),
            Err(PolicyError::ActRequiresRead)
        );
    }

    #[test]
    fn duplicate_and_ambiguous_rules_fail_closed() {
        let first = read_rule();
        let mut duplicate = first.clone();
        assert_eq!(
            PolicySet::new(vec![first.clone(), duplicate.clone()]),
            Err(PolicyError::DuplicateAlias)
        );
        duplicate.alias = "calculator_2".into();
        let set = PolicySet::new(vec![first, duplicate]).unwrap();
        let evidence = IdentityEvidence {
            executable: Some("/usr/bin/gnome-calculator".into()),
            desktop_id: Some("org.gnome.Calculator".into()),
            ..IdentityEvidence::default()
        };
        assert_eq!(set.decide(&evidence), Err(PolicyError::AmbiguousMatch));
    }

    #[test]
    fn alias_is_ascii_and_bounded() {
        for alias in ["", "Upper", "space here", "non_ascii_я"] {
            let mut rule = read_rule();
            rule.alias = alias.into();
            assert_eq!(PolicySet::new(vec![rule]), Err(PolicyError::InvalidAlias));
        }
    }
}
