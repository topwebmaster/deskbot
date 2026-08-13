//! Secure, fail-closed loading of the operator authorization policy.

use deskbot_core::{ApplicationPolicy, MatchSelectors, Permission, PolicySet};
use rustix::process::geteuid;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    env, fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    version: u16,
    #[serde(default)]
    applications: Vec<ApplicationEntry>,
}

#[derive(Debug, Deserialize)]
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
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
    let Some(path) = path else {
        return PolicySet::new(Vec::new()).map_err(|error| error.to_string());
    };
    if !path.exists() {
        return PolicySet::new(Vec::new()).map_err(|error| error.to_string());
    }
    validate_metadata(path).map_err(|error| error.to_string())?;
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let source = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
    let config: ConfigFile = toml::from_str(source).map_err(|error| error.to_string())?;
    if config.version != 1 {
        return Err("unsupported configuration version".into());
    }
    let rules = config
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
        })
        .collect();
    PolicySet::new(rules).map_err(|error| error.to_string())
}

fn validate_metadata(path: &Path) -> io::Result<()> {
    let expected_uid = geteuid().as_raw();
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("configuration has no parent"))?;
    let directory = fs::symlink_metadata(parent)?;
    let file = fs::symlink_metadata(path)?;
    if directory.file_type().is_symlink()
        || !directory.is_dir()
        || directory.uid() != expected_uid
        || directory.permissions().mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe configuration directory",
        ));
    }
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
}
