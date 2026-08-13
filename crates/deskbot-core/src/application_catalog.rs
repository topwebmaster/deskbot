//! Privacy-bounded normalization of desktop application catalog entries.

use crate::{Permission, PolicySet};
use std::collections::BTreeMap;
use thiserror::Error;

/// Maximum applications returned by one model-plane catalog request.
pub const MAX_PUBLIC_APPLICATIONS: usize = 256;
/// Maximum UTF-8 encoded bytes retained for one display field.
pub const MAX_APPLICATION_FIELD_BYTES: usize = 4096;

/// Server-side disclosure decision. Model-plane request arguments never select it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CatalogDisclosure {
    /// Only desktop entries carrying an explicit policy launch grant are disclosed.
    #[default]
    AuthorizedOnly,
    /// User-visible installed entries may be disclosed after explicit consent.
    InstalledInventory,
}

/// Sanitized input from an OS application catalog provider.
///
/// The desktop identifier is an internal join/deduplication key and must never be
/// serialized into model-plane output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogCandidate {
    /// Internal desktop-entry identifier used only for policy joining.
    pub desktop_id: String,
    /// Localized user-visible application name.
    pub name: String,
    /// Optional localized generic class.
    pub generic_name: Option<String>,
    /// Optional localized summary.
    pub description: Option<String>,
}

/// Model-plane-safe application metadata produced by the portable core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogApplication {
    /// Localized user-visible application name.
    pub name: String,
    /// Optional localized generic class.
    pub generic_name: Option<String>,
    /// Optional localized summary.
    pub description: Option<String>,
    /// Launch-authorized policy alias, if any.
    pub launch_alias: Option<String>,
}

/// Result of bounded normalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedCatalog {
    /// Sorted, deduplicated model-plane-safe entries.
    pub applications: Vec<CatalogApplication>,
    /// False when the hard result limit truncated the catalog.
    pub complete: bool,
}

/// Invalid provider metadata closes catalog disclosure.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CatalogError {
    #[error("application catalog contains an invalid desktop identifier")]
    /// A provider supplied no usable internal identity.
    InvalidDesktopId,
    #[error("application catalog contains an empty display name")]
    /// A provider supplied no safe user-visible display name.
    EmptyDisplayName,
    #[error("more than one launch policy maps to the same desktop identifier")]
    /// Multiple aliases would make a launch capability ambiguous.
    AmbiguousLaunchPolicy,
}

/// Normalize, authorize, sort, deduplicate, and bound provider catalog entries.
///
/// Entries are deduplicated by their internal desktop ID. Conflicting duplicates
/// are resolved deterministically after sorting sanitized display metadata. A
/// desktop ID is never copied to the output type.
///
/// # Errors
/// Fails closed for malformed provider identity or ambiguous policy aliases.
pub fn normalize_catalog(
    candidates: impl IntoIterator<Item = CatalogCandidate>,
    policy: &PolicySet,
    disclosure: CatalogDisclosure,
) -> Result<NormalizedCatalog, CatalogError> {
    let launch_aliases = launch_aliases(policy)?;
    let mut deduplicated = BTreeMap::<String, CatalogApplication>::new();

    for candidate in candidates {
        let desktop_id = candidate.desktop_id.trim();
        if desktop_id.is_empty() || desktop_id.as_bytes().contains(&0) {
            return Err(CatalogError::InvalidDesktopId);
        }
        let launch_alias = launch_aliases.get(desktop_id).cloned();
        if disclosure == CatalogDisclosure::AuthorizedOnly && launch_alias.is_none() {
            continue;
        }
        let name = sanitize_required(&candidate.name)?;
        let application = CatalogApplication {
            name,
            generic_name: sanitize_optional(candidate.generic_name),
            description: sanitize_optional(candidate.description),
            launch_alias,
        };
        deduplicated
            .entry(desktop_id.to_owned())
            .and_modify(|existing| {
                if application_sort_key(&application) < application_sort_key(existing) {
                    *existing = application.clone();
                }
            })
            .or_insert(application);
    }

    let mut applications: Vec<_> = deduplicated.into_values().collect();
    applications
        .sort_by(|left, right| application_sort_key(left).cmp(&application_sort_key(right)));
    let complete = applications.len() <= MAX_PUBLIC_APPLICATIONS;
    applications.truncate(MAX_PUBLIC_APPLICATIONS);
    Ok(NormalizedCatalog {
        applications,
        complete,
    })
}

fn launch_aliases(policy: &PolicySet) -> Result<BTreeMap<&str, String>, CatalogError> {
    let mut aliases = BTreeMap::new();
    for rule in policy.rules() {
        if !rule.permissions.contains(&Permission::Launch) {
            continue;
        }
        let Some(desktop_id) = rule.desktop_id_for_launch.as_deref() else {
            continue;
        };
        if aliases.insert(desktop_id, rule.alias.clone()).is_some() {
            return Err(CatalogError::AmbiguousLaunchPolicy);
        }
    }
    Ok(aliases)
}

fn sanitize_required(value: &str) -> Result<String, CatalogError> {
    let value = truncate_utf8(value.trim(), MAX_APPLICATION_FIELD_BYTES);
    if value.is_empty() {
        Err(CatalogError::EmptyDisplayName)
    } else {
        Ok(value.to_owned())
    }
}

fn sanitize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let value = truncate_utf8(value.trim(), MAX_APPLICATION_FIELD_BYTES);
        (!value.is_empty()).then(|| value.to_owned())
    })
}

fn truncate_utf8(value: &str, maximum_bytes: usize) -> &str {
    if value.len() <= maximum_bytes {
        return value;
    }
    let mut boundary = maximum_bytes;
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    &value[..boundary]
}

fn application_sort_key(application: &CatalogApplication) -> (&str, &str, &str, &str) {
    (
        application.name.as_str(),
        application.generic_name.as_deref().unwrap_or_default(),
        application.description.as_deref().unwrap_or_default(),
        application.launch_alias.as_deref().unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ApplicationPolicy, MatchSelectors};
    use std::collections::BTreeSet;

    fn policy() -> PolicySet {
        PolicySet::new(vec![ApplicationPolicy {
            alias: "calculator".into(),
            selectors: MatchSelectors {
                executable: Some("/usr/bin/gnome-calculator".into()),
                ..MatchSelectors::default()
            },
            desktop_id_for_launch: Some("org.gnome.Calculator.desktop".into()),
            permissions: BTreeSet::from([Permission::Launch]),
        }])
        .unwrap()
    }

    fn candidate(id: &str, name: &str) -> CatalogCandidate {
        CatalogCandidate {
            desktop_id: id.into(),
            name: name.into(),
            generic_name: None,
            description: None,
        }
    }

    #[test]
    fn default_scope_only_discloses_launch_authorized_entries() {
        let result = normalize_catalog(
            [
                candidate("org.gnome.TextEditor.desktop", "Text Editor"),
                candidate("org.gnome.Calculator.desktop", "Calculator"),
            ],
            &policy(),
            CatalogDisclosure::default(),
        )
        .unwrap();
        assert_eq!(result.applications.len(), 1);
        assert_eq!(result.applications[0].name, "Calculator");
        assert_eq!(
            result.applications[0].launch_alias.as_deref(),
            Some("calculator")
        );
    }

    #[test]
    fn installed_inventory_is_sorted_deduplicated_and_does_not_invent_aliases() {
        let result = normalize_catalog(
            [
                candidate("z.desktop", "Zulu"),
                candidate("a.desktop", "Alpha"),
                candidate("z.desktop", "Zulu duplicate"),
            ],
            &policy(),
            CatalogDisclosure::InstalledInventory,
        )
        .unwrap();
        assert_eq!(
            result
                .applications
                .iter()
                .map(|app| (app.name.as_str(), app.launch_alias.as_deref()))
                .collect::<Vec<_>>(),
            vec![("Alpha", None), ("Zulu", None)]
        );
    }

    #[test]
    fn output_is_bounded_and_reports_truncation() {
        let candidates = (0..=MAX_PUBLIC_APPLICATIONS)
            .map(|index| candidate(&format!("app-{index}.desktop"), &format!("App {index:03}")));
        let result =
            normalize_catalog(candidates, &policy(), CatalogDisclosure::InstalledInventory)
                .unwrap();
        assert_eq!(result.applications.len(), MAX_PUBLIC_APPLICATIONS);
        assert!(!result.complete);
    }

    #[test]
    fn malformed_identity_and_ambiguous_launch_mapping_fail_closed() {
        assert_eq!(
            normalize_catalog(
                [candidate("", "Hidden")],
                &policy(),
                CatalogDisclosure::InstalledInventory
            ),
            Err(CatalogError::InvalidDesktopId)
        );

        let mut rules = policy().rules().to_vec();
        let mut duplicate = rules[0].clone();
        duplicate.alias = "calculator_2".into();
        rules.push(duplicate);
        let ambiguous = PolicySet::new(rules).unwrap();
        assert_eq!(
            normalize_catalog([], &ambiguous, CatalogDisclosure::AuthorizedOnly),
            Err(CatalogError::AmbiguousLaunchPolicy)
        );
    }

    #[test]
    fn fields_are_trimmed_and_truncated_at_utf8_boundaries() {
        let long = "я".repeat(MAX_APPLICATION_FIELD_BYTES);
        let result = normalize_catalog(
            [CatalogCandidate {
                desktop_id: "safe.desktop".into(),
                name: format!("  {long}  "),
                generic_name: Some("  ".into()),
                description: Some(" summary ".into()),
            }],
            &policy(),
            CatalogDisclosure::InstalledInventory,
        )
        .unwrap();
        assert_eq!(
            result.applications[0].name.len(),
            MAX_APPLICATION_FIELD_BYTES
        );
        assert!(result.applications[0].generic_name.is_none());
        assert_eq!(
            result.applications[0].description.as_deref(),
            Some("summary")
        );
    }
}
