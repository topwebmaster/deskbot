//! GIO-backed, privacy-bounded installed application discovery.

use deskbot_core::{
    CatalogCandidate, CatalogDisclosure, CatalogError, PolicySet, normalize_catalog,
};
use deskbot_protocol::{ApplicationCatalogScope, ListApplicationsOutput, PublicApplication};
use gio::prelude::AppInfoExt;
use std::collections::HashSet;

/// Exact operator opt-in for development until the control-plane setting is wired.
pub const DISCLOSURE_ENV: &str = "DESKBOT_DISCLOSE_INSTALLED_APPLICATIONS";

/// Determine the daemon's immutable disclosure scope from an operator value.
///
/// Only the exact value `1` enables installed inventory. Missing, malformed, or
/// differently cased values fail closed to the authorized-only scope.
#[must_use]
pub fn disclosure_from_operator_value(value: Option<&str>) -> CatalogDisclosure {
    if value == Some("1") {
        CatalogDisclosure::InstalledInventory
    } else {
        CatalogDisclosure::AuthorizedOnly
    }
}

/// Read user-visible application entries from the Linux GIO application registry.
///
/// GIO is the only component that sees desktop-entry IDs. Executable, command,
/// path, icon, URI, environment, and package metadata are never read into the
/// portable catalog candidate.
#[must_use]
pub fn enumerate_gio_candidates() -> Vec<CatalogCandidate> {
    gio::AppInfo::all()
        .into_iter()
        .filter(AppInfoExt::should_show)
        .filter_map(|app| {
            let desktop_id = app.id()?.to_string();
            let name = app.display_name().to_string();
            let generic_name = gio::DesktopAppInfo::new(&desktop_id)
                .and_then(|desktop| desktop.generic_name())
                .map(|value| value.to_string());
            Some(CatalogCandidate {
                desktop_id,
                name,
                generic_name,
                description: app.description().map(|value| value.to_string()),
            })
        })
        .collect()
}

/// Build the wire result using an already selected server-side disclosure scope.
///
/// # Errors
/// Returns a fail-closed normalization error for malformed GIO identity or
/// ambiguous launch policy.
pub fn list_applications(
    policy: &PolicySet,
    disclosure: CatalogDisclosure,
) -> Result<ListApplicationsOutput, CatalogError> {
    list_applications_from_candidates(enumerate_gio_candidates(), policy, disclosure)
}

/// Resolve an exact launch-authorized alias and dispatch its XDG desktop entry
/// through GIO. MCP never supplies a path, command, URI, argv, or environment.
pub fn launch_alias(policy: &PolicySet, alias: &str) -> Result<(), CatalogError> {
    let rule = policy
        .rules()
        .iter()
        .find(|rule| {
            rule.alias == alias && rule.permissions.contains(&deskbot_core::Permission::Launch)
        })
        .ok_or(CatalogError::InvalidDesktopId)?;
    let desktop_id = rule
        .desktop_id_for_launch
        .as_deref()
        .ok_or(CatalogError::InvalidDesktopId)?;
    let visible_ids = gio::AppInfo::all()
        .into_iter()
        .filter(AppInfoExt::should_show)
        .filter_map(|app| app.id().map(|id| id.to_string()))
        .collect::<HashSet<_>>();
    if !visible_ids.contains(desktop_id) {
        return Err(CatalogError::InvalidDesktopId);
    }
    let application = gio::DesktopAppInfo::new(desktop_id).ok_or(CatalogError::InvalidDesktopId)?;
    application
        .launch(&[], None::<&gio::AppLaunchContext>)
        .map_err(|_| CatalogError::InvalidDesktopId)
}

fn map_hints(
    hints: Option<deskbot_core::AppIntegrationHints>,
) -> Option<deskbot_protocol::IntegrationHints> {
    hints.map(|h| deskbot_protocol::IntegrationHints {
        apis: h.apis,
        local_storage: h.local_storage,
        cli_tools: h.cli_tools,
        dbus_interfaces: h.dbus_interfaces,
        recommended_fast_path: h.recommended_fast_path,
    })
}

fn list_applications_from_candidates(
    candidates: impl IntoIterator<Item = CatalogCandidate>,
    policy: &PolicySet,
    disclosure: CatalogDisclosure,
) -> Result<ListApplicationsOutput, CatalogError> {
    let normalized = normalize_catalog(candidates, policy, disclosure)?;
    Ok(ListApplicationsOutput {
        applications: normalized
            .applications
            .into_iter()
            .map(|application| PublicApplication {
                name: application.name,
                generic_name: application.generic_name,
                description: application.description,
                launch_alias: application.launch_alias,
                integration_hints: map_hints(application.integration_hints),
            })
            .collect(),
        scope: match disclosure {
            CatalogDisclosure::AuthorizedOnly => ApplicationCatalogScope::AuthorizedOnly,
            CatalogDisclosure::InstalledInventory => ApplicationCatalogScope::InstalledInventory,
        },
        complete: normalized.complete,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskbot_core::{ApplicationPolicy, MatchSelectors, Permission};
    use std::collections::BTreeSet;

    fn launch_policy() -> PolicySet {
        PolicySet::new(vec![ApplicationPolicy {
            alias: "calculator".into(),
            selectors: MatchSelectors {
                executable: Some("/usr/bin/gnome-calculator".into()),
                ..MatchSelectors::default()
            },
            desktop_id_for_launch: Some("org.gnome.Calculator.desktop".into()),
            permissions: BTreeSet::from([Permission::Launch]),
            integration_hints: None,
        }])
        .unwrap()
    }

    fn candidate(id: &str, name: &str) -> CatalogCandidate {
        CatalogCandidate {
            desktop_id: id.into(),
            name: name.into(),
            generic_name: None,
            description: Some(format!("{name} description")),
        }
    }

    #[test]
    fn operator_opt_in_is_exact_and_fail_closed() {
        assert_eq!(
            disclosure_from_operator_value(Some("1")),
            CatalogDisclosure::InstalledInventory
        );
        for value in [None, Some(""), Some("true"), Some("TRUE"), Some(" 1 ")] {
            assert_eq!(
                disclosure_from_operator_value(value),
                CatalogDisclosure::AuthorizedOnly
            );
        }
    }

    #[test]
    fn wire_output_never_contains_internal_desktop_id() {
        let output = list_applications_from_candidates(
            [candidate("org.gnome.Calculator.desktop", "Calculator")],
            &launch_policy(),
            CatalogDisclosure::AuthorizedOnly,
        )
        .unwrap();
        let encoded = serde_json::to_string(&output).unwrap();
        assert!(!encoded.contains("org.gnome.Calculator.desktop"));
        assert!(!encoded.contains("/usr/bin"));
        assert_eq!(
            output.applications[0].launch_alias.as_deref(),
            Some("calculator")
        );
    }

    #[test]
    fn installed_inventory_does_not_grant_launch() {
        let output = list_applications_from_candidates(
            [candidate("org.gnome.TextEditor.desktop", "Text Editor")],
            &launch_policy(),
            CatalogDisclosure::InstalledInventory,
        )
        .unwrap();
        assert_eq!(output.scope, ApplicationCatalogScope::InstalledInventory);
        assert_eq!(output.applications.len(), 1);
        assert!(output.applications[0].launch_alias.is_none());
    }

    #[test]
    fn live_gio_projection_has_only_usable_identity_and_display_names() {
        for candidate in enumerate_gio_candidates() {
            assert!(!candidate.desktop_id.trim().is_empty());
            assert!(!candidate.name.trim().is_empty());
            assert!(!candidate.desktop_id.as_bytes().contains(&0));
        }
    }
}
