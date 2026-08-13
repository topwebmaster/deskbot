//! Deskbot user-session daemon entrypoint.

use std::{env, io, path::PathBuf};

#[tokio::main]
async fn main() -> io::Result<()> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is required"))?;
    deskbotd::serve(deskbotd::RuntimePaths::from_runtime_dir(&runtime_dir)).await
}
