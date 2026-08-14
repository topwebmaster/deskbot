//! Fail-closed, payload-free JSONL audit persistence.

use deskbot_protocol::ControlAuditEntry;
use rustix::fs::{Mode, OFlags};
use rustix::process::geteuid;
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    io::{BufRead, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Debug)]
pub(crate) struct AuditLog {
    path: Option<PathBuf>,
    lock: Mutex<()>,
    max_bytes: u64,
}

const AUDIT_MAX_BYTES: u64 = 4 * 1024 * 1024;
const AUDIT_ARCHIVES: u8 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AuditRow {
    id: String,
    timestamp: String,
    level: String,
    app_alias: Option<String>,
    operation: String,
    outcome: String,
}

impl AuditLog {
    pub(crate) fn production() -> Self {
        let base = env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")));
        Self {
            path: base.map(|base| base.join("deskbot/audit.jsonl")),
            lock: Mutex::new(()),
            max_bytes: AUDIT_MAX_BYTES,
        }
    }

    pub(crate) fn append(
        &self,
        id: Uuid,
        alias: Option<&str>,
        operation: &str,
        outcome: &str,
    ) -> io::Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| io::Error::other("audit lock poisoned"))?;
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| io::Error::other("audit path unavailable"))?;
        prepare(path)?;
        let row = AuditRow {
            id: id.to_string(),
            timestamp: now_timestamp(),
            level: if outcome == "succeeded" {
                "info"
            } else {
                "warning"
            }
            .into(),
            app_alias: alias.map(str::to_owned),
            operation: operation.to_owned(),
            outcome: outcome.to_owned(),
        };
        let mut encoded = serde_json::to_vec(&row).map_err(io::Error::other)?;
        encoded.push(b'\n');
        rotate_if_needed(path, self.max_bytes, encoded.len() as u64)?;
        let fd = rustix::fs::open(
            path,
            OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?;
        let mut file = fs::File::from(fd);
        validate_open_file(&file)?;
        file.write_all(&encoded)?;
        file.sync_data()
    }

    pub(crate) fn list(&self, limit: u16) -> io::Result<Vec<ControlAuditEntry>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| io::Error::other("audit lock poisoned"))?;
        let Some(path) = self.path.as_deref() else {
            return Ok(Vec::new());
        };
        if !path.exists() {
            return Ok(Vec::new());
        }
        let mut rows = Vec::new();
        for candidate in audit_paths_oldest_first(path)? {
            if !candidate.exists() {
                continue;
            }
            validate_file(&candidate)?;
            let file = fs::File::open(&candidate)?;
            validate_open_file(&file)?;
            for line in io::BufReader::new(file).lines() {
                let line = line?;
                rows.push(
                    serde_json::from_str::<AuditRow>(&line)
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
                );
            }
        }
        let keep = usize::from(limit.min(1000));
        if rows.len() > keep {
            rows.drain(..rows.len() - keep);
        }
        rows.reverse();
        Ok(rows
            .into_iter()
            .map(|row| ControlAuditEntry {
                id: row.id,
                timestamp: row.timestamp,
                level: row.level,
                app_alias: row.app_alias,
                operation: row.operation,
                outcome: row.outcome,
            })
            .collect())
    }
}

fn rotate_if_needed(path: &Path, max_bytes: u64, incoming: u64) -> io::Result<()> {
    let current_size = match fs::symlink_metadata(path) {
        Ok(metadata) => {
            validate_file(path)?;
            metadata.len()
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error),
    };
    if current_size == 0 || current_size.saturating_add(incoming) <= max_bytes {
        return Ok(());
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("audit path has no parent"))?;
    for index in (1..=AUDIT_ARCHIVES).rev() {
        let destination = archive_path(path, index)?;
        if destination.exists() {
            validate_file(&destination)?;
            if index == AUDIT_ARCHIVES {
                fs::remove_file(&destination)?;
            }
        }
        let source = if index == 1 {
            path.to_path_buf()
        } else {
            archive_path(path, index - 1)?
        };
        if source.exists() {
            validate_file(&source)?;
            fs::rename(source, destination)?;
        }
    }
    fs::File::open(parent)?.sync_all()
}

fn archive_path(path: &Path, index: u8) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("audit filename is invalid"))?;
    Ok(path.with_file_name(format!("{name}.{index}")))
}

fn audit_paths_oldest_first(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::with_capacity(usize::from(AUDIT_ARCHIVES) + 1);
    for index in (1..=AUDIT_ARCHIVES).rev() {
        paths.push(archive_path(path, index)?);
    }
    paths.push(path.to_path_buf());
    Ok(paths)
}

fn prepare(path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("audit path has no parent"))?;
    if !parent.exists() {
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    }
    let metadata = fs::symlink_metadata(parent)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_dir()
        || metadata.uid() != geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe audit directory",
        ));
    }
    if path.exists() {
        validate_file(path)?;
    }
    Ok(())
}

fn validate_file(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.uid() != geteuid().as_raw()
        || metadata.mode() & 0o177 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe audit file",
        ));
    }
    Ok(())
}

fn validate_open_file(file: &fs::File) -> io::Result<()> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.uid() != geteuid().as_raw() || metadata.mode() & 0o177 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe opened audit file",
        ));
    }
    Ok(())
}

fn now_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |value| value.as_secs())
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn symlink_audit_target_is_rejected_without_touching_destination() {
        let directory = env::temp_dir().join(format!("deskbot-audit-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let destination = directory.join("destination");
        fs::write(&destination, b"sentinel").unwrap();
        fs::set_permissions(&destination, fs::Permissions::from_mode(0o600)).unwrap();
        let path = directory.join("audit.jsonl");
        symlink(&destination, &path).unwrap();
        let log = AuditLog {
            path: Some(path.clone()),
            lock: Mutex::new(()),
            max_bytes: AUDIT_MAX_BYTES,
        };

        assert!(
            log.append(Uuid::new_v4(), Some("calculator"), "invoke", "intent")
                .is_err()
        );
        assert_eq!(fs::read(&destination).unwrap(), b"sentinel");

        fs::remove_file(path).unwrap();
        fs::remove_file(destination).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn rotation_is_bounded_and_list_rejects_malformed_rows() {
        let directory = env::temp_dir().join(format!("deskbot-audit-{}", Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("audit.jsonl");
        let log = AuditLog {
            path: Some(path.clone()),
            lock: Mutex::new(()),
            max_bytes: 180,
        };
        for _ in 0..12 {
            log.append(Uuid::new_v4(), Some("calculator"), "invoke", "succeeded")
                .unwrap();
        }
        assert!(archive_path(&path, 1).unwrap().exists());
        assert!(!archive_path(&path, AUDIT_ARCHIVES + 1).unwrap().exists());
        assert!(!log.list(100).unwrap().is_empty());

        fs::write(&path, b"not-json\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            log.list(100).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );

        for candidate in audit_paths_oldest_first(&path).unwrap() {
            if candidate.exists() {
                fs::remove_file(candidate).unwrap();
            }
        }
        fs::remove_dir(directory).unwrap();
    }
}
