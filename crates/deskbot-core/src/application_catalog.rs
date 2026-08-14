//! Privacy-bounded normalization of desktop application catalog entries.

use crate::{AppIntegrationHints, Permission, PolicySet};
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
    /// Programmatic integration hints (APIs, SDKs, DBs, CLI, D-Bus).
    pub integration_hints: Option<AppIntegrationHints>,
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

/// Built-in programmatic integration hints for well-known desktop applications.
#[must_use]
pub fn builtin_hints_for_desktop_id(desktop_id: &str) -> Option<AppIntegrationHints> {
    let lower = desktop_id.to_ascii_lowercase();
    if lower.contains("telegram") {
        Some(AppIntegrationHints {
            apis: vec![
                "Telegram Bot API".into(),
                "TDLib / MTProto (pyrogram, telethon)".into(),
            ],
            local_storage: vec![
                "SQLite / tdata session storage in ~/.local/share/TelegramDesktop/".into(),
            ],
            cli_tools: vec![],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "For bulk message extraction, contacts export, or channel automation, TDLib or Telegram Bot API is recommended over UI clicking.".into(),
            ),
        })
    } else if lower.contains("thunderbird") {
        Some(AppIntegrationHints {
            apis: vec![
                "IMAP".into(),
                "SMTP".into(),
                "POP3".into(),
                "JMAP".into(),
            ],
            local_storage: vec![
                "Mbox / Maildir / SQLite storage in ~/.thunderbird/".into(),
            ],
            cli_tools: vec![
                "thunderbird -compose ...".into(),
                "thunderbird -mail ...".into(),
            ],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "For reading, searching, or sending emails in bulk, prefer direct IMAP/SMTP protocols or parsing local mail storage over clicking through UI folders.".into(),
            ),
        })
    } else if lower.contains("nautilus") || lower.contains("files") {
        Some(AppIntegrationHints {
            apis: vec![],
            local_storage: vec![],
            cli_tools: vec![
                "gio".into(),
                "coreutils (ls, find, cp, rm, mv)".into(),
            ],
            dbus_interfaces: vec!["org.freedesktop.FileManager1".into()],
            recommended_fast_path: Some(
                "Direct filesystem operations via CLI or POSIX APIs are strongly recommended for file manipulation over clicking UI items.".into(),
            ),
        })
    } else if lower.contains("texteditor") || lower.contains("gedit") {
        Some(AppIntegrationHints {
            apis: vec![],
            local_storage: vec![],
            cli_tools: vec!["cat".into(), "sed".into(), "awk".into()],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "For reading or editing files, prefer direct file I/O over typing into the text editor UI.".into(),
            ),
        })
    } else if lower.contains("calculator") {
        Some(AppIntegrationHints {
            apis: vec![],
            local_storage: vec![],
            cli_tools: vec!["bc".into(), "python3 -c '...'".into()],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "Direct computation via Python or bc is faster and exact compared to clicking calculator buttons.".into(),
            ),
        })
    } else if lower.contains("code") || lower.contains("vscode") {
        Some(AppIntegrationHints {
            apis: vec![
                "Language Server Protocol (LSP)".into(),
                "VS Code Extension API".into(),
            ],
            local_storage: vec![],
            cli_tools: vec!["code".into(), "code --goto ...".into()],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "Use VS Code CLI or direct file editing / LSP for programmatic code modification."
                    .into(),
            ),
        })
    } else if lower.contains("spotify") {
        Some(AppIntegrationHints {
            apis: vec![
                "Spotify Web API".into(),
                "Spotify Connect API".into(),
            ],
            local_storage: vec![],
            cli_tools: vec![],
            dbus_interfaces: vec!["org.mpris.MediaPlayer2.spotify".into()],
            recommended_fast_path: Some(
                "Control playback using MPRIS D-Bus interface (org.mpris.MediaPlayer2.spotify) or Spotify Web API.".into(),
            ),
        })
    } else if lower.contains("firefox") || lower.contains("chrome") || lower.contains("chromium") {
        Some(AppIntegrationHints {
            apis: vec![
                "Chrome DevTools Protocol (CDP)".into(),
                "WebDriver / Playwright / Puppeteer".into(),
            ],
            local_storage: vec![],
            cli_tools: vec![],
            dbus_interfaces: vec![],
            recommended_fast_path: Some(
                "For web automation or scraping, prefer browser automation protocols (CDP/Playwright) or direct HTTP requests.".into(),
            ),
        })
    } else {
        None
    }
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
    let launch_policies = launch_policies(policy)?;
    let mut deduplicated = BTreeMap::<String, CatalogApplication>::new();

    for candidate in candidates {
        let desktop_id = candidate.desktop_id.trim();
        if desktop_id.is_empty() || desktop_id.as_bytes().contains(&0) {
            return Err(CatalogError::InvalidDesktopId);
        }
        let matching_rule = launch_policies.get(desktop_id);
        let launch_alias = matching_rule.map(|(alias, _)| (*alias).to_owned());
        if disclosure == CatalogDisclosure::AuthorizedOnly && launch_alias.is_none() {
            continue;
        }
        let integration_hints = matching_rule
            .and_then(|(_, rule_hints)| rule_hints.clone())
            .or_else(|| builtin_hints_for_desktop_id(desktop_id));
        let name = sanitize_required(&candidate.name)?;
        let application = CatalogApplication {
            name,
            generic_name: sanitize_optional(candidate.generic_name),
            description: sanitize_optional(candidate.description),
            launch_alias,
            integration_hints,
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

fn launch_policies(
    policy: &PolicySet,
) -> Result<BTreeMap<&str, (&str, Option<AppIntegrationHints>)>, CatalogError> {
    let mut map = BTreeMap::new();
    for rule in policy.rules() {
        if !rule.permissions.contains(&Permission::Launch) {
            continue;
        }
        let Some(desktop_id) = rule.desktop_id_for_launch.as_deref() else {
            continue;
        };
        if map
            .insert(
                desktop_id,
                (rule.alias.as_str(), rule.integration_hints.clone()),
            )
            .is_some()
        {
            return Err(CatalogError::AmbiguousLaunchPolicy);
        }
    }
    Ok(map)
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
            integration_hints: None,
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
