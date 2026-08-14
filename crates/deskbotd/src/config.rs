//! Secure, fail-closed loading of the operator authorization policy.

use deskbot_core::{
    AppIntegrationHints, ApplicationPolicy, CatalogDisclosure, MatchSelectors, Permission,
    PolicySet,
};
use deskbot_protocol::ControlPermissionRule;
use rustix::process::geteuid;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env, fs, io,
    io::{Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    version: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    disclose_installed_applications: Option<bool>,
    #[serde(default)]
    applications: Vec<ApplicationEntry>,
}

#[derive(Debug, Clone)]
pub(crate) struct LoadedConfig {
    pub(crate) policy: PolicySet,
    pub(crate) disclosure: CatalogDisclosure,
    pub(crate) disclosure_is_explicit: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApplicationEntry {
    alias: String,
    executable: Option<String>,
    desktop_id: Option<String>,
    gtk_application_id: Option<String>,
    wm_class: Option<String>,
    snap: Option<String>,
    flatpak_id: Option<String>,
    launch_desktop_id: Option<String>,
    permissions: BTreeSet<PermissionName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    integrations: Option<AppIntegrationHints>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PermissionName {
    Read,
    Act,
    Launch,
}

/// Resolve the documented per-user configuration path.
pub(crate) fn config_path() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|base| base.join("deskbot/config.toml"))
}

/// Load a complete policy. Missing configuration means a valid empty allowlist.
/// Any unsafe metadata or malformed value rejects the entire file.
pub(crate) fn load_policy(path: Option<&Path>) -> Result<PolicySet, String> {
    load_config(path).map(|config| config.policy)
}

/// Load policy and the separately consented catalog disclosure state from one
/// validated, atomic configuration snapshot.
pub(crate) fn load_config(path: Option<&Path>) -> Result<LoadedConfig, String> {
    let Some(path) = path else {
        return empty_config();
    };
    if !path.exists() {
        return empty_config();
    }
    let bytes = read_secure(path).map_err(|error| error.to_string())?;
    let source = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
    let config: ConfigFile = toml::from_str(source).map_err(|error| error.to_string())?;
    if config.version != 1 {
        return Err("unsupported configuration version".into());
    }
    config.into_loaded()
}

impl ConfigFile {
    fn into_loaded(self) -> Result<LoadedConfig, String> {
        let disclosure_is_explicit = self.disclose_installed_applications.is_some();
        let disclosure = if self.disclose_installed_applications == Some(true) {
            CatalogDisclosure::InstalledInventory
        } else {
            CatalogDisclosure::AuthorizedOnly
        };
        let rules = self
            .applications
            .into_iter()
            .map(|entry| ApplicationPolicy {
                alias: entry.alias,
                selectors: MatchSelectors {
                    executable: entry.executable,
                    desktop_id: entry.desktop_id,
                    gtk_application_id: entry.gtk_application_id,
                    wm_class: entry.wm_class,
                    snap: entry.snap,
                    flatpak_id: entry.flatpak_id,
                },
                desktop_id_for_launch: entry.launch_desktop_id,
                permissions: entry
                    .permissions
                    .into_iter()
                    .map(|permission| match permission {
                        PermissionName::Read => Permission::Read,
                        PermissionName::Act => Permission::Act,
                        PermissionName::Launch => Permission::Launch,
                    })
                    .collect(),
                integration_hints: entry.integrations,
            })
            .collect();
        Ok(LoadedConfig {
            policy: PolicySet::new(rules).map_err(|error| error.to_string())?,
            disclosure,
            disclosure_is_explicit,
        })
    }
}

fn empty_config() -> Result<LoadedConfig, String> {
    Ok(LoadedConfig {
        policy: PolicySet::new(Vec::new()).map_err(|error| error.to_string())?,
        disclosure: CatalogDisclosure::AuthorizedOnly,
        disclosure_is_explicit: false,
    })
}

pub(crate) fn permission_rules(policy: &PolicySet) -> Vec<ControlPermissionRule> {
    policy
        .rules()
        .iter()
        .map(|rule| ControlPermissionRule {
            alias: rule.alias.clone(),
            desktop_id: rule.selectors.desktop_id.clone(),
            executable: rule.selectors.executable.clone(),
            gtk_application_id: rule.selectors.gtk_application_id.clone(),
            wm_class: rule.selectors.wm_class.clone(),
            snap: rule.selectors.snap.clone(),
            flatpak_id: rule.selectors.flatpak_id.clone(),
            launch_desktop_id: rule.desktop_id_for_launch.clone(),
            read: rule.permissions.contains(&Permission::Read),
            act: rule.permissions.contains(&Permission::Act),
            launch: rule.permissions.contains(&Permission::Launch),
        })
        .collect()
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Validate and atomically persist a complete control-panel allowlist.
pub(crate) fn save_permission_rules(
    path: &Path,
    rules: Vec<ControlPermissionRule>,
) -> Result<PolicySet, String> {
    let existing = read_config_file(path)?;
    let applications = rules
        .into_iter()
        .map(|rule| {
            let desktop_id = clean_opt(rule.desktop_id);
            let launch_desktop_id = if rule.launch {
                clean_opt(rule.launch_desktop_id).or_else(|| desktop_id.clone())
            } else {
                None
            };
            let alias = rule.alias.trim().to_string();
            let integrations = existing
                .applications
                .iter()
                .find(|a| a.alias == alias)
                .and_then(|a| a.integrations.clone());
            ApplicationEntry {
                alias,
                executable: clean_opt(rule.executable),
                desktop_id,
                gtk_application_id: clean_opt(rule.gtk_application_id),
                wm_class: clean_opt(rule.wm_class),
                snap: clean_opt(rule.snap),
                flatpak_id: clean_opt(rule.flatpak_id),
                launch_desktop_id,
                permissions: [
                    (rule.read || rule.act).then_some(PermissionName::Read),
                    rule.act.then_some(PermissionName::Act),
                    rule.launch.then_some(PermissionName::Launch),
                ]
                .into_iter()
                .flatten()
                .collect(),
                integrations,
            }
        })
        .collect();
    let config = ConfigFile {
        version: 1,
        disclose_installed_applications: existing.disclose_installed_applications,
        applications,
    };
    let policy = ConfigFile {
        version: config.version,
        disclose_installed_applications: config.disclose_installed_applications,
        applications: config.applications.clone(),
    }
    .into_loaded()?
    .policy;
    let encoded = toml::to_string_pretty(&config).map_err(|error| error.to_string())?;
    atomic_write(path, encoded.as_bytes()).map_err(|error| error.to_string())?;
    Ok(policy)
}

/// Persist explicit application-inventory consent without changing any
/// authorization rule. Returns the complete post-write atomic config state.
pub(crate) fn save_inventory_consent(path: &Path, enabled: bool) -> Result<LoadedConfig, String> {
    let mut config = read_config_file(path)?;
    config.version = 1;
    config.disclose_installed_applications = Some(enabled);
    let loaded = ConfigFile {
        version: config.version,
        disclose_installed_applications: config.disclose_installed_applications,
        applications: config.applications.clone(),
    }
    .into_loaded()?;
    let encoded = toml::to_string_pretty(&config).map_err(|error| error.to_string())?;
    atomic_write(path, encoded.as_bytes()).map_err(|error| error.to_string())?;
    Ok(loaded)
}

fn read_config_file(path: &Path) -> Result<ConfigFile, String> {
    if !path.exists() {
        return Ok(ConfigFile {
            version: 1,
            disclose_installed_applications: None,
            applications: Vec::new(),
        });
    }
    let bytes = read_secure(path).map_err(|error| error.to_string())?;
    let source = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
    let config: ConfigFile = toml::from_str(source).map_err(|error| error.to_string())?;
    if config.version != 1 {
        return Err("unsupported configuration version".into());
    }
    Ok(config)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("configuration has no parent"))?;
    if !parent.exists() {
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    } else {
        let directory = fs::symlink_metadata(parent)?;
        if directory.uid() == geteuid().as_raw()
            && !directory.file_type().is_symlink()
            && directory.is_dir()
        {
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    let directory = fs::symlink_metadata(parent)?;
    if directory.file_type().is_symlink()
        || !directory.is_dir()
        || directory.uid() != geteuid().as_raw()
        || directory.permissions().mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe configuration directory",
        ));
    }
    if path.exists() {
        validate_metadata(path)?;
    }
    let temporary = parent.join(format!(
        ".config.toml.{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))?;
    if let Err(error) = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        fs::File::open(parent)?.sync_all()
    })() {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

fn validate_metadata(path: &Path) -> io::Result<()> {
    let expected_uid = geteuid().as_raw();
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("configuration has no parent"))?;
    let directory = fs::symlink_metadata(parent)?;
    if directory.file_type().is_symlink() || !directory.is_dir() || directory.uid() != expected_uid
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe configuration directory",
        ));
    }
    if directory.permissions().mode() & 0o077 != 0 {
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let directory = fs::symlink_metadata(parent)?;
    if directory.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe configuration directory",
        ));
    }
    let file = fs::symlink_metadata(path)?;
    if file.file_type().is_symlink()
        || !file.is_file()
        || file.uid() != expected_uid
        || file.permissions().mode() & 0o177 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe configuration file",
        ));
    }
    Ok(())
}

fn read_secure(path: &Path) -> io::Result<Vec<u8>> {
    validate_metadata(path)?;
    let fd = rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )?;
    let mut file = fs::File::from(fd);
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != geteuid().as_raw()
        || metadata.permissions().mode() & 0o177 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe opened configuration file",
        ));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use uuid::Uuid;

    fn temp_config(source: &str, mode: u32) -> (PathBuf, PathBuf) {
        let directory = env::temp_dir().join(format!("deskbot-config-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("config.toml");
        fs::write(&path, source).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        (directory, path)
    }

    #[test]
    fn valid_config_builds_conjunctive_policy() {
        let (directory, path) = temp_config(
            r#"version = 1
[[applications]]
alias = "calculator"
executable = "/usr/bin/gnome-calculator"
desktop_id = "org.gnome.Calculator.desktop"
launch_desktop_id = "org.gnome.Calculator.desktop"
permissions = ["read", "act", "launch"]
"#,
            0o600,
        );
        let policy = load_policy(Some(&path)).unwrap();
        assert_eq!(policy.rules().len(), 1);
        assert_eq!(policy.rules()[0].alias, "calculator");
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn unsafe_mode_and_unknown_fields_fail_closed() {
        let (directory, path) = temp_config("version = 1\nunknown = true\n", 0o644);
        assert!(load_policy(Some(&path)).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(load_policy(Some(&path)).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn inventory_consent_persists_without_changing_policy() {
        let (directory, path) = temp_config(
            "version = 1\n[[applications]]\nalias = \"calculator\"\nexecutable = \"/usr/bin/gnome-calculator\"\nlaunch_desktop_id = \"org.gnome.Calculator.desktop\"\npermissions = [\"read\", \"launch\"]\n",
            0o600,
        );
        let loaded = save_inventory_consent(&path, true).unwrap();
        assert_eq!(loaded.policy.rules().len(), 1);
        assert_eq!(loaded.disclosure, CatalogDisclosure::InstalledInventory);
        assert!(loaded.disclosure_is_explicit);
        let reloaded = load_config(Some(&path)).unwrap();
        assert_eq!(reloaded.policy.rules(), loaded.policy.rules());
        assert_eq!(reloaded.disclosure, CatalogDisclosure::InstalledInventory);
        assert!(reloaded.disclosure_is_explicit);
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn save_permission_rules_resolves_launch_desktop_id_and_act_implies_read() {
        let directory = env::temp_dir().join(format!("deskbot-config-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("config.toml");

        let rule = ControlPermissionRule {
            alias: "  calc-app  ".into(),
            desktop_id: Some("org.gnome.Calculator.desktop".into()),
            executable: Some("/usr/bin/gnome-calculator".into()),
            gtk_application_id: Some("".into()),
            wm_class: None,
            snap: None,
            flatpak_id: None,
            launch_desktop_id: None, // should fallback to desktop_id when launch is true
            read: false,             // should be implied by act: true
            act: true,
            launch: true,
        };

        let policy = save_permission_rules(&path, vec![rule]).unwrap();
        assert_eq!(policy.rules().len(), 1);
        let saved_rule = &policy.rules()[0];
        assert_eq!(saved_rule.alias, "calc-app");
        assert!(saved_rule.permissions.contains(&Permission::Read));
        assert!(saved_rule.permissions.contains(&Permission::Act));
        assert!(saved_rule.permissions.contains(&Permission::Launch));
        assert_eq!(
            saved_rule.desktop_id_for_launch.as_deref(),
            Some("org.gnome.Calculator.desktop")
        );

        let reloaded = load_policy(Some(&path)).unwrap();
        assert_eq!(reloaded.rules().len(), 1);
        assert_eq!(reloaded.rules()[0].alias, "calc-app");

        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn save_permission_rules_rejects_invalid_alias_and_duplicates() {
        let directory = env::temp_dir().join(format!("deskbot-config-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("config.toml");

        let invalid_rule = ControlPermissionRule {
            alias: "-invalid-lead-hyphen".into(),
            desktop_id: Some("app.desktop".into()),
            executable: Some("/usr/bin/app".into()),
            gtk_application_id: None,
            wm_class: None,
            snap: None,
            flatpak_id: None,
            launch_desktop_id: None,
            read: true,
            act: false,
            launch: false,
        };
        assert!(save_permission_rules(&path, vec![invalid_rule]).is_err());

        let rule1 = ControlPermissionRule {
            alias: "app1".into(),
            desktop_id: None,
            executable: Some("/usr/bin/app1".into()),
            gtk_application_id: None,
            wm_class: None,
            snap: None,
            flatpak_id: None,
            launch_desktop_id: None,
            read: true,
            act: false,
            launch: false,
        };
        let mut rule2 = rule1.clone();
        rule2.alias = "app1".into();
        assert!(save_permission_rules(&path, vec![rule1, rule2]).is_err());

        fs::remove_dir(directory).unwrap();
    }
}
